//! Receiver-initiated file transfer. History holds references, never file snapshots.
use crate::{
    lan::{Channel, Lan},
    models::{Block, FileRef},
    store::{digest, err, now, Result, Store},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex,
    },
    time::{Instant, UNIX_EPOCH},
};

pub const CACHE_BUDGET: u64 = 2 * 1024 * 1024 * 1024;
const MAX_TRANSFER: u64 = 16 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;
const CHUNK: usize = 59_999; // One extra plaintext byte tags each streamed frame.

#[derive(Clone, Default)]
pub(crate) struct Control {
    state: Arc<AtomicU8>, // 0: cancellable, 1: cancelled, 2: committing
    socket: Arc<Mutex<Option<TcpStream>>>,
}
impl Control {
    pub(crate) fn check(&self) -> Result<()> {
        if self.state.load(Ordering::SeqCst) == 1 {
            Err("Transfer cancelled.".into())
        } else {
            Ok(())
        }
    }
    pub(crate) fn socket(&self, stream: &TcpStream) -> Result<()> {
        *self.socket.lock().map_err(err)? = Some(stream.try_clone().map_err(err)?);
        if self.check().is_err() {
            self.cancel();
        }
        self.check()
    }
    fn cancel(&self) {
        if self
            .state
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        if let Ok(socket) = self.socket.lock() {
            if let Some(socket) = socket.as_ref() {
                let _ = socket.shutdown(Shutdown::Both);
            }
        }
    }
    fn commit(&self) -> Result<()> {
        self.state
            .compare_exchange(0, 2, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| ())
            .map_err(|_| "Transfer cancelled.".into())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    root: usize,
    path: Vec<String>,
    directory: bool,
    size: u64,
    modified: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Manifest {
    version: u8,
    id: String,
    origin: String,
    roots: Vec<FileRef>,
    entries: Vec<Entry>,
    total: u64,
}
#[derive(Serialize, Deserialize)]
struct Receipt {
    manifest: Manifest,
    hashes: Vec<String>,
    used: i64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub job: String,
    pub id: String,
    pub phase: String,
    pub received: u64,
    pub total: u64,
    pub name: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub directory: String,
    pub files: Vec<FileRef>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    pub cached: bool,
    pub local: bool,
    pub message: String,
}

fn modified(meta: &Metadata) -> Option<u64> {
    meta.modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}
fn link(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        } // Any reparse point, including junctions.
    }
    false
}
fn metadata(path: &Path) -> Result<Metadata> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("Missing or unavailable: {} ({e})", path.display()))?;
    if link(&meta) || (!meta.is_file() && !meta.is_dir()) {
        return Err(format!(
            "Links and special files are not supported: {}",
            path.display()
        ));
    }
    Ok(meta)
}
// Check ancestors as well: a normal-looking file can live beneath a junction.
fn checked_path(path: &Path) -> Result<Metadata> {
    if !path.is_absolute() {
        return Err("Only absolute existing file paths can be transferred.".into());
    }
    for ancestor in path.ancestors() {
        metadata(ancestor)?;
    }
    metadata(path)
}
fn safe_name(name: &str) -> Result<()> {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.len() > 240
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
        || matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
        || stem.starts_with("COM¹")
        || stem.starts_with("COM²")
        || stem.starts_with("COM³")
        || stem.starts_with("LPT¹")
        || stem.starts_with("LPT²")
        || stem.starts_with("LPT³")
    {
        return Err(format!("Unsupported destination name: {name}"));
    }
    Ok(())
}
fn root_names(roots: &[FileRef]) -> Result<Vec<String>> {
    let mut used = HashSet::new();
    roots
        .iter()
        .map(|root| {
            safe_name(&root.name)?;
            let mut name = root.name.clone();
            let mut n = 1;
            while !used.insert(name.to_lowercase()) {
                n += 1;
                name = format!("{} ({n})", root.name);
                safe_name(&name)?;
            }
            Ok(name)
        })
        .collect()
}
fn relative(entry: &Entry, roots: &[String]) -> PathBuf {
    let mut path = PathBuf::from(&roots[entry.root]);
    for part in &entry.path {
        path.push(part);
    }
    path
}
fn same_roots(a: &[FileRef], b: &[FileRef]) -> bool {
    serde_json::to_vec(a).ok() == serde_json::to_vec(b).ok()
}
fn validate(manifest: &Manifest, block: &Block) -> Result<Vec<String>> {
    if manifest.version != 1
        || manifest.id != block.id
        || manifest.origin != block.origin_device
        || !same_roots(&manifest.roots, &block.files)
        || manifest.roots.is_empty()
        || manifest.roots.len() > 256
        || manifest.entries.len() > MAX_ENTRIES
        || manifest.total > MAX_TRANSFER
    {
        return Err("Invalid file transfer manifest.".into());
    }
    let names = root_names(&manifest.roots)?;
    let mut seen = HashMap::new();
    let mut total = 0u64;
    let mut roots = HashSet::new();
    for entry in &manifest.entries {
        if entry.root >= names.len()
            || entry.path.len() > 128
            || (entry.directory && entry.size != 0)
        {
            return Err("Invalid folder entry.".into());
        }
        for part in &entry.path {
            safe_name(part)?;
        }
        let path = relative(entry, &names);
        if path.to_string_lossy().len() > 2048 {
            return Err("Folder path is too long.".into());
        }
        let key = path.to_string_lossy().to_lowercase();
        if seen.contains_key(&key) {
            return Err("Folder names collide on the destination filesystem.".into());
        }
        if entry.path.is_empty() {
            if manifest.roots[entry.root].directory != entry.directory {
                return Err("Root type mismatch.".into());
            }
            roots.insert(entry.root);
        } else if !path
            .parent()
            .is_some_and(|p| seen.get(&p.to_string_lossy().to_lowercase()) == Some(&true))
        {
            return Err("Folder entry has no valid parent directory.".into());
        }
        seen.insert(key, entry.directory);
        total = total
            .checked_add(entry.size)
            .filter(|n| *n <= MAX_TRANSFER)
            .ok_or("Transfer exceeds 16 GiB.")?;
    }
    if roots.len() != names.len() || total != manifest.total {
        return Err("Incomplete file manifest.".into());
    }
    Ok(names)
}
fn same_metadata(meta: &Metadata, entry: &Entry) -> bool {
    meta.is_dir() == entry.directory
        && (entry.directory || meta.len() == entry.size)
        && modified(meta) == entry.modified
}
fn source_path(manifest: &Manifest, entry: &Entry) -> PathBuf {
    let mut path = PathBuf::from(&manifest.roots[entry.root].path);
    for part in &entry.path {
        path.push(part);
    }
    path
}
pub(crate) fn check_recovery_files(block: &Block) -> Result<()> {
    if block.files.is_empty() || block.files.len() > 256 {
        return Err("Choose a clip with at most 256 file/folder roots.".into());
    }
    root_names(&block.files)?;
    for root in &block.files {
        let meta = checked_path(Path::new(&root.path))?;
        if meta.is_dir() != root.directory
            || (!root.directory && root.size.is_some_and(|n| n != meta.len()))
            || root.modified.is_some_and(|n| Some(n) != modified(&meta))
        {
            return Err(format!(
                "Changed: {}. Copy it again in File Explorer.",
                root.name
            ));
        }
    }
    Ok(())
}
fn make_manifest(
    store: &Store,
    id: &str,
    check: &impl Fn() -> Result<()>,
) -> Result<(Block, Manifest)> {
    build_manifest(store, id, check, true)
}
fn build_manifest(
    store: &Store,
    id: &str,
    check: &impl Fn() -> Result<()>,
    shared: bool,
) -> Result<(Block, Manifest)> {
    check()?;
    let block = store.block(id)?;
    if !store.owns_files(&block)? || (shared && !store.share_allowed(id)?) || block.files.is_empty()
    {
        return Err("This clip is not an available shared file on the source device.".into());
    }
    if block.files.len() > 256 {
        return Err("A transfer supports at most 256 selected roots.".into());
    }
    root_names(&block.files)?;
    let mut manifest = Manifest {
        version: 1,
        id: id.into(),
        origin: block.origin_device.clone(),
        roots: block.files.clone(),
        entries: vec![],
        total: 0,
    };
    for (i, root) in block.files.iter().enumerate() {
        let path = PathBuf::from(&root.path);
        let meta = checked_path(&path)?;
        if meta.is_dir() != root.directory
            || (!root.directory && root.size.is_some_and(|n| n != meta.len()))
            || root.modified.is_some_and(|n| Some(n) != modified(&meta))
        {
            return Err(format!(
                "Changed: {}. Copy it again on the source device and sync its new clip.",
                root.name
            ));
        }
        walk(&path, i, vec![], &mut manifest, &|| {
            check()?;
            if !shared || store.share_allowed(id)? {
                Ok(())
            } else {
                Err("Clip is no longer available for sharing.".into())
            }
        })?;
    }
    validate(&manifest, &block)?;
    Ok((block, manifest))
}
fn walk(
    path: &Path,
    root: usize,
    parts: Vec<String>,
    manifest: &mut Manifest,
    check: &impl Fn() -> Result<()>,
) -> Result<()> {
    check()?;
    if manifest.entries.len() >= MAX_ENTRIES || parts.len() > 128 {
        return Err("Folder exceeds 100,000 entries or 128 levels.".into());
    }
    let meta = metadata(path)?;
    let size = if meta.is_file() { meta.len() } else { 0 };
    manifest.total = manifest
        .total
        .checked_add(size)
        .filter(|n| *n <= MAX_TRANSFER)
        .ok_or("Transfer exceeds 16 GiB.")?;
    manifest.entries.push(Entry {
        root,
        path: parts.clone(),
        directory: meta.is_dir(),
        size,
        modified: modified(&meta),
    });
    if meta.is_dir() {
        let mut children = vec![];
        for child in fs::read_dir(path).map_err(err)? {
            check()?;
            let child = child.map_err(err)?;
            let name = child
                .file_name()
                .into_string()
                .map_err(|_| "Non-Unicode file names are not supported.")?;
            safe_name(&name)?;
            children.push((name, child.path()));
            if children.len() + manifest.entries.len() > MAX_ENTRIES {
                return Err("Folder exceeds 100,000 entries.".into());
            }
        }
        children.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, path) in children {
            let mut child = parts.clone();
            child.push(name);
            walk(&path, root, child, manifest, check)?;
        }
    }
    Ok(())
}

pub(crate) fn serve(store: &Store, channel: &mut Channel) -> Result<()> {
    channel.file_source = true;
    let request: Request = channel.read_json()?;
    channel.sharing = Some(request.id.clone());
    let (_, manifest) = make_manifest(store, &request.id, &|| channel.check())?;
    channel.send_answer(&manifest)?;
    let accept: bool = channel.read_json()?;
    if !accept {
        return Err("Transfer declined.".into());
    }
    // After acceptance, typed frames distinguish bytes, checksums, completion and
    // source errors. A changed file must not look like an empty or corrupt file.
    if let Err(error) = send_files(store, channel, &request.id, &manifest) {
        let mut message = vec![3];
        message.extend(error.as_bytes().iter().take(CHUNK));
        channel.send(&message)?;
    }
    Ok(())
}
fn send_files(store: &Store, channel: &mut Channel, id: &str, manifest: &Manifest) -> Result<()> {
    let mut buffer = vec![0; CHUNK];
    for entry in &manifest.entries {
        if entry.directory {
            continue;
        }
        let path = source_path(&manifest, entry);
        if !same_metadata(&checked_path(&path)?, entry) {
            return Err("Changed: source changed during transfer.".into());
        }
        let mut file = File::open(&path).map_err(err)?;
        if !same_metadata(&file.metadata().map_err(err)?, entry) {
            return Err("Changed: source changed during transfer.".into());
        }
        let mut remaining = entry.size;
        let mut hash = Sha256::new();
        while remaining > 0 {
            channel.check()?;
            let length = buffer.len().min(remaining as usize);
            file.read_exact(&mut buffer[..length])
                .map_err(|e| format!("Changed or unavailable source: {e}"))?;
            hash.update(&buffer[..length]);
            let mut frame = vec![0];
            frame.extend_from_slice(&buffer[..length]);
            channel.send(&frame)?;
            remaining -= length as u64;
        }
        if !same_metadata(&file.metadata().map_err(err)?, entry)
            || !same_metadata(&checked_path(&path)?, entry)
        {
            return Err("Changed: source changed during transfer.".into());
        }
        let mut frame = vec![1];
        frame.extend_from_slice(format!("{:x}", hash.finalize()).as_bytes());
        channel.send(&frame)?;
    }
    let (_, current) = make_manifest(store, id, &|| channel.check())?;
    if current.entries != manifest.entries {
        return Err("Changed: folder changed during transfer.".into());
    }
    channel.send(&[2])
}

struct Stage {
    path: PathBuf,
}
impl Stage {
    fn new(parent: &Path, owner: &str) -> Result<Self> {
        checked_path(parent)?;
        let path = parent.join(format!(".superclipboard-{}.part", uuid::Uuid::new_v4()));
        fs::create_dir(&path).map_err(err)?;
        let stage = Self { path };
        atomic_json(&stage.path.join("owner.json"), &owner)?;
        fs::create_dir(stage.path.join("content")).map_err(err)?;
        Ok(stage)
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty() {
            let _ = remove_owned(&self.path);
        }
    }
}
fn remove_owned(path: &Path) -> Result<()> {
    // Caller supplies only generated immediate children of a checked parent.
    let parent = path.parent().ok_or("Invalid transfer directory.")?;
    checked_path(parent)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid transfer directory.")?;
    let part = name
        .strip_prefix(".superclipboard-")
        .and_then(|s| s.strip_suffix(".part"));
    if !cache_name(name) && !part.is_some_and(|s| uuid::Uuid::parse_str(s).is_ok()) {
        return Err("Refusing to remove an unowned transfer directory.".into());
    }
    let meta = metadata(path)?;
    if !meta.is_dir() {
        return Err("Invalid transfer directory.".into());
    }
    if fs::canonicalize(path).map_err(err)?.parent()
        != Some(fs::canonicalize(parent).map_err(err)?.as_path())
    {
        return Err("Transfer directory escaped its intended parent.".into());
    }
    fs::remove_dir_all(path).map_err(err)
}
fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    checked_path(path.parent().ok_or("Invalid cache path.")?)?;
    let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec(value).map_err(err)?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Transfer metadata exceeds 32 MiB.".into());
    }
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(err)?;
        file.write_all(&bytes).map_err(err)?;
        file.sync_all().map_err(err)?;
        fs::rename(&temp, path).map_err(err)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let meta = checked_path(path)?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return Err("Invalid transfer metadata.".into());
    }
    serde_json::from_reader(File::open(path).map_err(err)?).map_err(err)
}
fn key(block: &Block) -> Result<String> {
    Ok(digest(
        "SuperClipboard file cache 1",
        &serde_json::to_vec(&(&block.id, &block.origin_device, &block.files)).map_err(err)?,
    ))
}
fn cache_name(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|c| c.is_ascii_hexdigit())
}
fn local_refs(content: &Path, manifest: &Manifest) -> Result<Vec<FileRef>> {
    let names = root_names(&manifest.roots)?;
    names
        .iter()
        .map(|name| {
            let path = content.join(name);
            let meta = checked_path(&path)?;
            Ok(FileRef {
                path: display_path(&path),
                name: name.clone(),
                directory: meta.is_dir(),
                size: if meta.is_file() {
                    Some(meta.len())
                } else {
                    None
                },
                modified: modified(&meta),
            })
        })
        .collect()
}
fn display_path(path: &Path) -> String {
    let value = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(rest) = value.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{rest}");
        }
        if let Some(rest) = value.strip_prefix(r"\\?\") {
            if rest.as_bytes().get(1) == Some(&b':') {
                return rest.into();
            }
        }
    }
    value.into_owned()
}

pub struct Transfers {
    store: Arc<Store>,
    lan: Result<Arc<Lan>>,
    cache: PathBuf,
    budget: u64,
    operation: Mutex<()>,
    jobs: Mutex<Jobs>,
    progress: Arc<dyn Fn(Progress) + Send + Sync>,
}
#[derive(Default)]
struct Jobs {
    active: Option<(String, Control)>,
    cancelled: HashMap<String, i64>,
}
impl Transfers {
    pub fn new(
        store: Arc<Store>,
        lan: Result<Arc<Lan>>,
        cache: PathBuf,
        progress: impl Fn(Progress) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            store,
            lan,
            cache,
            budget: CACHE_BUDGET,
            operation: Mutex::new(()),
            jobs: Mutex::new(Jobs::default()),
            progress: Arc::new(progress),
        })
    }
    fn cache_dir(&self) -> Result<()> {
        checked_path(self.cache.parent().ok_or("Invalid cache directory.")?)?;
        if !self.cache.exists() {
            fs::create_dir(&self.cache).map_err(err)?;
        }
        checked_path(&self.cache)?;
        Ok(())
    }
    pub fn cancel(&self, job: &str) -> Result<()> {
        uuid::Uuid::parse_str(job).map_err(|_| "Invalid transfer job.")?;
        let mut jobs = self.jobs.lock().map_err(err)?;
        if let Some((active, control)) = jobs.active.as_ref() {
            if active == job {
                control.cancel();
                return Ok(());
            }
        }
        // IPC cancellation can arrive before spawn_blocking starts the job.
        // Remember that exact ID briefly; never cancel a different active job.
        jobs.cancelled.retain(|_, expires| *expires > now());
        if jobs.cancelled.len() >= 128 {
            if let Some(oldest) = jobs
                .cancelled
                .iter()
                .min_by_key(|(_, expires)| *expires)
                .map(|(id, _)| id.clone())
            {
                jobs.cancelled.remove(&oldest);
            }
        }
        jobs.cancelled.insert(job.into(), now() + 60_000);
        Ok(())
    }
    fn run<T>(
        &self,
        block: &Block,
        job: &str,
        task: impl FnOnce(&Control) -> Result<T>,
    ) -> Result<T> {
        uuid::Uuid::parse_str(job).map_err(|_| "Invalid transfer job.")?;
        let _operation = self
            .operation
            .try_lock()
            .map_err(|_| "Another file transfer is running. Wait or cancel it first.")?;
        let control = Control::default();
        {
            let mut jobs = self.jobs.lock().map_err(err)?;
            jobs.cancelled.retain(|_, expires| *expires > now());
            jobs.active = Some((job.into(), control.clone()));
            if jobs.cancelled.remove(job).is_some() {
                control.cancel();
            }
        }
        self.report(block, job, "checking", 0, 0, "");
        let result = control.check().and_then(|_| task(&control));
        let result = if control.check().is_err() {
            Err("Transfer cancelled.".into())
        } else {
            result
        };
        self.jobs.lock().map_err(err)?.active = None;
        self.report(
            block,
            job,
            if result.is_ok() { "complete" } else { "failed" },
            0,
            0,
            "",
        );
        result
    }
    fn report(&self, block: &Block, job: &str, phase: &str, received: u64, total: u64, name: &str) {
        (self.progress)(Progress {
            job: job.into(),
            id: block.id.clone(),
            phase: phase.into(),
            received,
            total,
            name: name.into(),
        });
    }
    fn protected(&self) -> Result<HashSet<String>> {
        let path = self.cache.join("protected.json");
        if !path.exists() {
            return Ok(HashSet::new());
        }
        let names: HashSet<String> = read_json(&path)?;
        if names.iter().any(|n| !cache_name(n)) {
            return Err("Cache protection metadata is damaged.".into());
        }
        Ok(names)
    }
    fn protect(&self, names: &HashSet<String>) -> Result<()> {
        atomic_json(&self.cache.join("protected.json"), names)
    }
    // Known completed cache entries only. In-flight and clipboard-published data are never evicted.
    fn cleanup_parts(&self, parent: &Path) -> Result<()> {
        for entry in fs::read_dir(parent).map_err(err)? {
            let entry = entry.map_err(err)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let part = name
                .strip_prefix(".superclipboard-")
                .and_then(|s| s.strip_suffix(".part"));
            if part.is_some_and(|s| uuid::Uuid::parse_str(s).is_ok())
                && read_json::<String>(&entry.path().join("owner.json"))
                    .ok()
                    .as_ref()
                    == Some(&self.store.device)
            {
                remove_owned(&entry.path())?;
            }
        }
        Ok(())
    }
    fn reserve(&self, incoming: u64, incoming_nodes: usize, keep: &str) -> Result<()> {
        if incoming > self.budget {
            return Err("Copy cache is limited to 2 GiB. Use Download to save this item.".into());
        }
        self.cache_dir()?;
        let protected = self.protected()?;
        let mut entries = vec![];
        let mut used = 0u64;
        let mut nodes = 0usize;
        for entry in fs::read_dir(&self.cache).map_err(err)? {
            let entry = entry.map_err(err)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !cache_name(&name) {
                continue;
            }
            let receipt: Receipt = read_json(&entry.path().join("receipt.json"))?;
            if read_json::<String>(&entry.path().join("owner.json"))? != self.store.device {
                return Err("Cache entry belongs to another installation.".into());
            }
            nodes = nodes
                .checked_add(receipt.manifest.entries.len())
                .ok_or("Cache entry count overflow.")?;
            used = used
                .checked_add(receipt.manifest.total)
                .ok_or("Cache size overflow.")?;
            entries.push((
                receipt.used,
                name,
                entry.path(),
                receipt.manifest.total,
                receipt.manifest.entries.len(),
            ));
        }
        entries.sort_by_key(|e| e.0);
        for (_, name, path, bytes, count) in entries {
            if used.saturating_add(incoming) <= self.budget
                && nodes.saturating_add(incoming_nodes) <= MAX_ENTRIES
            {
                break;
            }
            if name != keep && !protected.contains(&name) {
                remove_owned(&path)?;
                used -= bytes;
                nodes -= count;
            }
        }
        if used.saturating_add(incoming) > self.budget
            || nodes.saturating_add(incoming_nodes) > MAX_ENTRIES
        {
            return Err("Copy cache is full of clipboard-protected files. Copy another clip first, or use Download.".into());
        }
        Ok(())
    }
    fn cached(&self, block: &Block, control: &Control, job: &str) -> Result<Option<Receipt>> {
        let path = self.cache.join(key(block)?);
        if !path.exists() {
            return Ok(None);
        }
        let mut receipt: Receipt = read_json(&path.join("receipt.json"))?;
        let names = validate(&receipt.manifest, block)?;
        if receipt.hashes.len() != receipt.manifest.entries.len() {
            return Err("Cached files are damaged. Download a fresh copy.".into());
        }
        self.report(block, job, "verifying", 0, receipt.manifest.total, "");
        verify_tree(
            &path.join("content"),
            &receipt,
            &names,
            control,
            |received, total, name| self.report(block, job, "verifying", received, total, name),
        )?;
        receipt.used = now();
        atomic_json(&path.join("receipt.json"), &receipt)?;
        Ok(Some(receipt))
    }
    pub fn status(&self, id: &str) -> Result<FileStatus> {
        let block = self.store.block(id)?;
        if self.store.owns_files(&block)? {
            return Ok(FileStatus {
                cached: false,
                local: true,
                message: "Available on this computer · checked when used".into(),
            });
        }
        let path = self.cache.join(key(&block)?).join("receipt.json");
        // This is a hint, not permission to publish: full integrity is checked on use.
        let cached = read_json::<Receipt>(&path)
            .ok()
            .is_some_and(|r| validate(&r.manifest, &block).is_ok());
        Ok(FileStatus {
            cached,
            local: false,
            message: if cached {
                "Cached locally · verified when used"
            } else {
                "Remote · source must be online for the first transfer"
            }
            .into(),
        })
    }
    fn receive(
        &self,
        block: &Block,
        stage: &Stage,
        control: &Control,
        job: &str,
        cache: bool,
    ) -> Result<Receipt> {
        self.lan
            .as_ref()
            .map_err(Clone::clone)?
            .with_files(block, control, |channel| {
                channel.send_json(&Request {
                    id: block.id.clone(),
                })?;
                let manifest: Manifest = channel.answer().map_err(|error| if error == "Unsupported LAN operation." {
                    "The source build does not support file transfers. Update it to a build with Download and remote Copy.".into()
                } else { error })?;
                let names = validate(&manifest, block)?;
                if cache {
                    if let Err(error) = self.reserve(manifest.total, manifest.entries.len(), &key(block)?) {
                        // Explicit decline lets the source release its operation
                        // before a user retries after freeing cache space.
                        let _ = channel.send_json(&false);
                        let _ = channel.answer::<bool>();
                        return Err(error);
                    }
                }
                self.report(block, job, "downloading", 0, manifest.total, "");
                control.check()?;
                channel.send_json(&true)?;
                receive_into(
                    block,
                    channel,
                    stage,
                    manifest,
                    &names,
                    control,
                    |received, total, name| {
                        self.report(block, job, "downloading", received, total, name)
                    },
                )
            })
    }
    fn remote(&self, id: &str) -> Result<Block> {
        let block = self.store.block(id)?;
        if block.origin_device == self.store.device || block.files.is_empty() {
            return Err("Choose a remote file or folder clip.".into());
        }
        Ok(block)
    }
    pub fn copy(
        &self,
        id: &str,
        job: &str,
        publish: impl FnOnce(Vec<FileRef>) -> Result<()>,
    ) -> Result<()> {
        let block = self.remote(id)?;
        self.run(&block, job, |control| {
            self.cache_dir()?;
            self.cleanup_parts(&self.cache)?;
            let name = key(&block)?;
            let receipt = match self.cached(&block, control, job)? {
                Some(receipt) => receipt,
                None => {
                    let mut stage = Stage::new(&self.cache, &self.store.device)?;
                    let receipt = self.receive(&block, &stage, control, job, true)?;
                    atomic_json(&stage.path.join("receipt.json"), &receipt)?;
                    control.check()?;
                    fs::rename(&stage.path, self.cache.join(&name)).map_err(err)?;
                    stage.path = PathBuf::new();
                    receipt
                }
            };
            control.check()?;
            self.store.block(id)?;
            let files = local_refs(&self.cache.join(&name).join("content"), &receipt.manifest)?;
            let previous = self.protected()?;
            control.commit()?;
            let mut protected = previous.clone();
            protected.insert(name.clone());
            self.protect(&protected)?;
            // Protect both the old and new publication across a crash in the clipboard API.
            self.report(
                &block,
                job,
                "publishing",
                receipt.manifest.total,
                receipt.manifest.total,
                "",
            );
            match publish(files) {
                // Once the OS clipboard changed, a protection-write failure must not
                // report a failed publication. The earlier conservative union is safe.
                Ok(()) => {
                    protected.clear();
                    protected.insert(name);
                    let _ = self.protect(&protected);
                    Ok(())
                }
                Err(error) => {
                    // A clipboard API can fail after writing some formats, or its
                    // caller can time out while the worker is still publishing.
                    // Keep both entries protected until a known successful copy.
                    Err(error)
                }
            }
        })
    }
    pub fn clipboard_replaced(&self) {
        // Called only after a successful local/plain/path clipboard publication. If a
        // transfer holds the lock, retaining protection is the conservative fallback.
        if let Ok(_operation) = self.operation.try_lock() {
            if self.cache.exists() {
                let _ = self.protect(&HashSet::new());
            }
        }
    }
    pub fn download(&self, id: &str, destination: &Path, job: &str) -> Result<DownloadResult> {
        let block = self.remote(id)?;
        let destination = fs::canonicalize(destination).map_err(err)?;
        if !checked_path(&destination)?.is_dir() {
            return Err("Choose an existing destination folder.".into());
        }
        // Durable downloads must not become cache entries that can be evicted.
        if destination.starts_with(&self.cache) {
            return Err("Choose a download folder outside the temporary file cache.".into());
        }
        self.run(&block, job, |control| {
            self.cleanup_parts(&destination)?;
            let stage = Stage::new(&destination, &self.store.device)?;
            let receipt = if self.store.owns_files(&block)? {
                self.receive_local(&block, &stage, control, job)?
            } else if let Some(receipt) = self.cached(&block, control, job).unwrap_or(None) {
                let names = validate(&receipt.manifest, &block)?;
                copy_cached(
                    &self.cache.join(key(&block)?).join("content"),
                    &stage.path.join("content"),
                    &receipt,
                    &names,
                    control,
                    |received, total, name| {
                        self.report(&block, job, "saving", received, total, name)
                    },
                )?;
                receipt
            } else {
                self.receive(&block, &stage, control, job, false)?
            };
            control.check()?;
            self.store.block(id)?;
            control.commit()?;
            let final_path =
                destination.join(format!("SuperClipboard-{}-{}", now(), uuid::Uuid::new_v4()));
            fs::rename(stage.path.join("content"), &final_path).map_err(err)?;
            let files = local_refs(&final_path, &receipt.manifest)?;
            Ok(DownloadResult {
                directory: display_path(&final_path),
                files,
            })
        })
    }
    fn receive_local(
        &self,
        block: &Block,
        stage: &Stage,
        control: &Control,
        job: &str,
    ) -> Result<Receipt> {
        let check = || {
            control.check()?;
            if !self.store.owns_files(block)? {
                return Err("Recovered files are no longer available for this operation.".into());
            }
            Ok(())
        };
        let (_, manifest) = build_manifest(&self.store, &block.id, &check, false)?;
        let names = validate(&manifest, block)?;
        let mut hashes = vec![];
        let mut received = 0;
        for entry in &manifest.entries {
            check()?;
            let target = stage.path.join("content").join(relative(entry, &names));
            checked_path(target.parent().ok_or("Invalid destination path.")?)?;
            if entry.directory {
                fs::create_dir(&target).map_err(err)?;
                hashes.push(String::new());
                continue;
            }
            let source = source_path(&manifest, entry);
            checked_path(&source)?;
            let mut input = File::open(&source).map_err(err)?;
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
                .map_err(err)?;
            let mut hash = Sha256::new();
            let mut length = 0;
            let mut buffer = vec![0; CHUNK];
            loop {
                check()?;
                let n = input.read(&mut buffer).map_err(err)?;
                if n == 0 {
                    break;
                }
                length += n as u64;
                if length > entry.size {
                    return Err("Source changed during Download.".into());
                }
                output.write_all(&buffer[..n]).map_err(err)?;
                hash.update(&buffer[..n]);
                received += n as u64;
                self.report(
                    block,
                    job,
                    "saving",
                    received,
                    manifest.total,
                    &target.file_name().unwrap_or_default().to_string_lossy(),
                );
            }
            if length != entry.size {
                return Err("Source changed during Download.".into());
            }
            output.sync_all().map_err(err)?;
            hashes.push(format!("{:x}", hash.finalize()));
        }
        let (_, after) = build_manifest(&self.store, &block.id, &check, false)?;
        if serde_json::to_vec(&manifest).map_err(err)? != serde_json::to_vec(&after).map_err(err)? {
            return Err("Source changed during Download. Copy it again and retry.".into());
        }
        Ok(Receipt {
            manifest,
            hashes,
            used: now(),
        })
    }
}

fn read_stream(channel: &mut Channel) -> Result<Vec<u8>> {
    let bytes = channel.read().map_err(|e| format!("Transfer interrupted: the source went offline or sharing changed. Retry or sync. ({e})"))?;
    if bytes.first() == Some(&3) {
        return Err(String::from_utf8(bytes[1..].to_vec()).map_err(err)?);
    }
    Ok(bytes)
}
fn receive_into(
    _block: &Block,
    channel: &mut Channel,
    stage: &Stage,
    manifest: Manifest,
    names: &[String],
    control: &Control,
    progress: impl Fn(u64, u64, &str),
) -> Result<Receipt> {
    let mut received = 0u64;
    let mut hashes = vec![];
    let mut last = Instant::now();
    for entry in &manifest.entries {
        control.check()?;
        let relative = relative(entry, names);
        let path = stage.path.join("content").join(&relative);
        checked_path(path.parent().ok_or("Invalid destination path.")?)?;
        if entry.directory {
            fs::create_dir(&path).map_err(err)?;
            hashes.push(String::new());
            continue;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| format!("Cannot save {}: {e}", relative.display()))?;
        let mut remaining = entry.size;
        let mut hash = Sha256::new();
        while remaining > 0 {
            control.check()?;
            let frame = read_stream(channel)?;
            if frame.first() != Some(&0) {
                return Err("Invalid streamed file frame.".into());
            }
            let bytes = &frame[1..];
            if bytes.is_empty() || bytes.len() > CHUNK || bytes.len() as u64 > remaining {
                return Err("Invalid streamed file length.".into());
            }
            file.write_all(&bytes)
                .map_err(|e| format!("Cannot save file (check disk space and permissions): {e}"))?;
            hash.update(&bytes);
            remaining -= bytes.len() as u64;
            received += bytes.len() as u64;
            if last.elapsed().as_millis() >= 100 {
                progress(received, manifest.total, &relative.to_string_lossy());
                last = Instant::now();
            }
        }
        let frame = read_stream(channel)?;
        if frame.first() != Some(&1) {
            return Err("Missing streamed file checksum.".into());
        }
        let expected = String::from_utf8(frame[1..].to_vec()).map_err(err)?;
        let actual = format!("{:x}", hash.finalize());
        if expected != actual {
            return Err("File integrity verification failed. Retry the transfer.".into());
        }
        file.sync_all().map_err(err)?;
        hashes.push(actual);
        progress(received, manifest.total, &relative.to_string_lossy());
    }
    if read_stream(channel)? != [2] {
        return Err("Source did not complete the transfer.".into());
    }
    control.check()?;
    Ok(Receipt {
        manifest,
        hashes,
        used: now(),
    })
}
fn verify_tree(
    content: &Path,
    receipt: &Receipt,
    names: &[String],
    control: &Control,
    progress: impl Fn(u64, u64, &str),
) -> Result<()> {
    checked_path(content)?;
    let expected: HashSet<PathBuf> = receipt
        .manifest
        .entries
        .iter()
        .map(|e| relative(e, names))
        .collect();
    let mut pending = vec![content.to_path_buf()];
    let mut seen = 0;
    while let Some(directory) = pending.pop() {
        control.check()?;
        for entry in fs::read_dir(&directory).map_err(err)? {
            let path = entry.map_err(err)?.path();
            let meta = metadata(&path)?;
            let relative = path.strip_prefix(content).map_err(err)?;
            if !expected.contains(relative) {
                return Err("Cached folder was modified. Use Download for editable files.".into());
            }
            seen += 1;
            if meta.is_dir() {
                pending.push(path);
            }
        }
    }
    if seen != expected.len() {
        return Err("Cached files are missing. Download a fresh copy.".into());
    }
    let mut received = 0u64;
    let mut last = Instant::now();
    for (entry, expected) in receipt.manifest.entries.iter().zip(&receipt.hashes) {
        control.check()?;
        let path = content.join(relative(entry, names));
        let meta = checked_path(&path)?;
        if meta.is_dir() != entry.directory || (!entry.directory && meta.len() != entry.size) {
            return Err("Cached files were modified.".into());
        }
        if !entry.directory {
            let name = relative(entry, names).to_string_lossy().into_owned();
            let hash = hash_file(&path, control, |n| {
                received += n;
                if last.elapsed().as_millis() >= 100 {
                    progress(received, receipt.manifest.total, &name);
                    last = Instant::now();
                }
            })?;
            if hash != *expected {
                return Err("Cached file integrity check failed. Download a fresh copy.".into());
            }
            progress(received, receipt.manifest.total, &name);
        }
    }
    Ok(())
}
fn hash_file(path: &Path, control: &Control, mut progress: impl FnMut(u64)) -> Result<String> {
    let mut file = File::open(path).map_err(err)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; CHUNK];
    loop {
        control.check()?;
        let n = file.read(&mut buffer).map_err(err)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        progress(n as u64);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn copy_cached(
    source: &Path,
    target: &Path,
    receipt: &Receipt,
    names: &[String],
    control: &Control,
    progress: impl Fn(u64, u64, &str),
) -> Result<()> {
    let mut received = 0u64;
    let mut last = Instant::now();
    progress(0, receipt.manifest.total, "");
    for (entry, expected) in receipt.manifest.entries.iter().zip(&receipt.hashes) {
        control.check()?;
        let relative = relative(entry, names);
        let name = relative.to_string_lossy().into_owned();
        let source = source.join(&relative);
        let target = target.join(&relative);
        checked_path(target.parent().ok_or("Invalid destination path.")?)?;
        if entry.directory {
            fs::create_dir(&target).map_err(err)?;
            continue;
        }
        checked_path(&source)?;
        let mut input = File::open(&source).map_err(err)?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(err)?;
        let mut buffer = vec![0; CHUNK];
        let mut hash = Sha256::new();
        let mut size = 0u64;
        loop {
            control.check()?;
            let n = input.read(&mut buffer).map_err(err)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            if size > entry.size {
                return Err("Cached file changed during save.".into());
            }
            hash.update(&buffer[..n]);
            output.write_all(&buffer[..n]).map_err(err)?;
            received += n as u64;
            if last.elapsed().as_millis() >= 100 {
                progress(received, receipt.manifest.total, &name);
                last = Instant::now();
            }
        }
        if size != entry.size || format!("{:x}", hash.finalize()) != *expected {
            return Err("Cached file changed during save.".into());
        }
        output.sync_all().map_err(err)?;
        progress(received, receipt.manifest.total, &name);
    }
    Ok(())
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
