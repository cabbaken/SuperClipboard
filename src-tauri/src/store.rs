use crate::models::*;
use rusqlite::{params, Connection, OpenFlags, Row};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

const SCHEMA: &str = include_str!("../../src/domain/schema.sql");
pub(crate) const COLUMNS: &str = "id,origin_device,captured_at,observed_at,provenance,source_id,source_name,attribution,kind,preview,search_text,text_hash,image_hash,html_hash,rtf_hash,files_json,pinned,local_only,updated_at";
const INSERT: &str = "INSERT INTO events(id,origin_device,captured_at,observed_at,provenance,source_id,source_name,attribution,kind,preview,search_text,text_hash,image_hash,html_hash,rtf_hash,files_json,pinned,local_only,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)";
pub const MAX_ITEM_BYTES: usize = 32 * 1024 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
pub type Result<T> = std::result::Result<T, String>;
pub(crate) fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
pub fn digest(mime: &str, bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(mime.as_bytes());
    hasher.update([0]);
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}
fn preview(text: &str) -> String {
    text.chars().take(480).collect()
}
pub(crate) fn from_row(row: &Row<'_>) -> rusqlite::Result<Block> {
    let files: String = row.get(15)?;
    let files = serde_json::from_str(&files).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(15, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(Block {
        id: row.get(0)?,
        origin_device: row.get(1)?,
        captured_at: row.get(2)?,
        observed_at: row.get(3)?,
        provenance: row.get(4)?,
        source_id: row.get(5)?,
        source_name: row.get(6)?,
        attribution: row.get(7)?,
        kind: row.get(8)?,
        preview: row.get(9)?,
        text_hash: row.get(11)?,
        image_hash: row.get(12)?,
        image_size: None,
        html_hash: row.get(13)?,
        rtf_hash: row.get(14)?,
        files,
        pinned: row.get(16)?,
        local_only: row.get(17)?,
        updated_at: row.get(18)?,
    })
}
fn from_display_row(row: &Row<'_>) -> rusqlite::Result<Block> {
    let mut block = from_row(row)?;
    block.image_size = row.get(19)?;
    Ok(block)
}
pub(crate) fn insert_event(conn: &Connection, block: &Block, search: &str) -> Result<()> {
    conn.execute(
        INSERT,
        params![
            block.id,
            block.origin_device,
            block.captured_at,
            block.observed_at,
            block.provenance,
            block.source_id,
            block.source_name,
            block.attribution,
            block.kind,
            block.preview,
            search,
            block.text_hash,
            block.image_hash,
            block.html_hash,
            block.rtf_hash,
            serde_json::to_string(&block.files).map_err(err)?,
            block.pinned,
            block.local_only,
            block.updated_at
        ],
    )
    .map_err(err)?;
    Ok(())
}
pub(crate) fn search_text(text: &str, files: &[FileRef]) -> String {
    format!(
        "{}\n{}",
        text,
        files
            .iter()
            .map(|f| format!("{}\n{}", f.name, f.path))
            .collect::<Vec<_>>()
            .join("\n")
    )
    .to_lowercase()
}
pub(crate) fn collect(conn: &Connection) -> Result<()> {
    crate::sync::prune_unshared(conn)?;
    conn.execute("DELETE FROM payloads WHERE hash NOT IN (SELECT text_hash FROM events WHERE text_hash IS NOT NULL UNION SELECT image_hash FROM events WHERE image_hash IS NOT NULL UNION SELECT html_hash FROM events WHERE html_hash IS NOT NULL UNION SELECT rtf_hash FROM events WHERE rtf_hash IS NOT NULL)", []).map_err(err)?;
    Ok(())
}
fn settings(conn: &Connection) -> Result<Settings> {
    let value = conn.query_row(
        "SELECT value FROM settings WHERE key='preferences'",
        [],
        |row| row.get::<_, String>(0),
    );
    match value {
        Ok(value) => serde_json::from_str(&value).map_err(err),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Settings::default()),
        Err(error) => Err(err(error)),
    }
}
pub(crate) fn retain(conn: &Connection) -> Result<()> {
    let retention = settings(conn)?.retention;
    if retention > 0 {
        conn.execute("DELETE FROM events WHERE pinned=0 AND id IN (SELECT id FROM events WHERE pinned=0 ORDER BY COALESCE(captured_at,observed_at) DESC,id DESC LIMIT -1 OFFSET ?1)", [retention]).map_err(err)?;
    }
    collect(conn)
}
pub(crate) fn validate_files(files: &[FileRef]) -> Result<()> {
    if files.len() > 10000
        || files.iter().any(|file| {
            file.path.len() > 131072 || file.name.len() > 16384 || file.path.contains('\0')
        })
    {
        return Err("Invalid file references.".into());
    }
    Ok(())
}
fn check_format(conn: &Connection) -> Result<()> {
    let mut statement = conn
        .prepare("SELECT type,name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'")
        .map_err(err)?;
    let objects = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    let expected = [
        ("meta", "table"),
        ("payloads", "table"),
        ("events", "table"),
        ("settings", "table"),
        ("events_order", "index"),
        ("events_source", "index"),
        ("events_kind", "index"),
    ];
    if objects.iter().any(|(kind, name)| {
        !expected
            .iter()
            .any(|(expected_name, expected_kind)| name == expected_name && kind == expected_kind)
    }) || ["meta", "payloads", "events", "settings"]
        .iter()
        .any(|name| {
            !objects
                .iter()
                .any(|(kind, actual)| kind == "table" && actual == name)
        })
    {
        return Err("This is not a supported SuperClipboard archive schema.".into());
    }
    let format: String = conn
        .query_row("SELECT value FROM meta WHERE key='format'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    let version: String = conn
        .query_row("SELECT value FROM meta WHERE key='version'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    if format != "superclipboard" || version != "1" {
        return Err("This is not a supported SuperClipboard archive (schema 1).".into());
    }
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(err)?;
    if check != "ok" {
        return Err("The archive is damaged.".into());
    }
    Ok(())
}
pub struct Store {
    conn: Mutex<Connection>,
    pub(crate) changes: Arc<crate::live_sync::Changes>,
    pub device: String,
    pub path: PathBuf,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(err)?;
        }
        let exists = path.exists();
        let mut conn = Connection::open(path).map_err(err)?;
        if exists {
            check_format(&conn)?;
        }
        conn.execute_batch(SCHEMA).map_err(err)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=5000;",
        )
        .map_err(err)?;
        if let Err(error) = crate::recovery::apply_pending(&mut conn) {
            crate::recovery::failed_pending(&mut conn, &error)?;
        }
        let device: String = conn
            .query_row("SELECT value FROM meta WHERE key='device'", [], |r| {
                r.get(0)
            })
            .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string());
        conn.execute("INSERT OR IGNORE INTO meta VALUES ('device',?1)", [&device])
            .map_err(err)?;
        crate::sync::seed(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            changes: Arc::default(),
            device,
            path: path.into(),
        })
    }
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| "History database lock is unavailable.".into())
    }
    pub fn owns_files(&self, block: &Block) -> Result<bool> {
        crate::recovery::owns(self, block)
    }
    pub fn settings(&self) -> Result<Settings> {
        settings(&*self.lock()?)
    }
    pub fn save_settings(&self, value: &Settings) -> Result<()> {
        if value.retention > 100000
            || !["system", "light", "dark"].contains(&value.theme.as_str())
            || value.background.len() > 10 * 1024 * 1024
        {
            return Err("Invalid preferences.".into());
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES ('preferences',?1)",
            [serde_json::to_string(value).map_err(err)?],
        )
        .map_err(err)?;
        retain(&tx)?;
        tx.commit().map_err(err)
    }
    pub fn capture(&self, input: Capture) -> Result<bool> {
        let preferences = self.settings()?;
        if preferences.paused || preferences.excluded_apps.contains(&input.source_id) {
            return Ok(false);
        }
        if !["live", "startup", "manual"].contains(&input.provenance.as_str())
            || !["confirmed", "inferred", "unknown"].contains(&input.attribution.as_str())
        {
            return Err("Invalid capture metadata.".into());
        }
        let files = input.files.unwrap_or_default();
        validate_files(&files)?;
        let payloads = [
            (
                "text/plain",
                input.text.as_ref().map(|s| s.as_bytes().to_vec()),
            ),
            ("image/png", input.image),
            ("text/html", input.html.map(String::into_bytes)),
            ("text/rtf", input.rtf.map(String::into_bytes)),
        ];
        if payloads
            .iter()
            .any(|(_, bytes)| bytes.as_ref().is_some_and(|b| b.len() > MAX_ITEM_BYTES))
        {
            return Err("Content exceeds the 32 MB capture limit. Nothing was truncated.".into());
        }
        if payloads.iter().all(|(_, b)| b.is_none()) && files.is_empty() {
            return Ok(false);
        }
        if let Some(bytes) = &payloads[1].1 {
            validate_image(bytes)?;
        }
        let hashes: Vec<Option<String>> = payloads
            .iter()
            .map(|(mime, bytes)| bytes.as_ref().map(|b| digest(mime, b)))
            .collect();
        let kind = if !files.is_empty() {
            "files"
        } else if hashes[1].is_some() {
            "image"
        } else {
            "text"
        };
        let text = input.text.unwrap_or_default();
        let label = if kind == "files" {
            files
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        } else if kind == "image" {
            "Saved image".into()
        } else {
            text.clone()
        };
        let timestamp = now();
        let event = Block {
            id: uuid::Uuid::new_v4().to_string(),
            origin_device: self.device.clone(),
            captured_at: if input.provenance == "startup" {
                None
            } else {
                Some(timestamp)
            },
            observed_at: timestamp,
            provenance: input.provenance,
            source_id: input.source_id,
            source_name: input.source_name,
            attribution: input.attribution,
            kind: kind.into(),
            preview: preview(&label),
            text_hash: hashes[0].clone(),
            image_hash: hashes[1].clone(),
            image_size: None,
            html_hash: hashes[2].clone(),
            rtf_hash: hashes[3].clone(),
            files,
            pinned: false,
            local_only: false,
            updated_at: timestamp,
        };
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        // Settings may have changed while payloads were validated and hashed.
        let preferences = settings(&tx)?;
        if preferences.paused || preferences.excluded_apps.contains(&event.source_id) {
            return Ok(false);
        }
        for (mime, bytes) in payloads {
            if let Some(bytes) = bytes {
                tx.execute(
                    "INSERT OR IGNORE INTO payloads VALUES (?1,?2,?3)",
                    params![digest(mime, &bytes), mime, bytes],
                )
                .map_err(err)?;
            }
        }
        insert_event(&tx, &event, &search_text(&text, &event.files))?;
        crate::sync::record_local(&tx, &event.id, &self.device, "live")?;
        retain(&tx)?;
        tx.commit().map_err(err)?;
        drop(conn);
        self.changes.changed();
        Ok(true)
    }
    pub fn query(&self, query: &Query) -> Result<Page> {
        let conn = self.lock()?;
        let filter = "WHERE (?1='' OR instr(search_text,?1)>0) AND (?2='' OR source_id=?2) AND (?3='' OR kind=?3) AND (?4=0 OR pinned=1)";
        let total = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM events {filter}"),
                params![
                    query.text.to_lowercase(),
                    query.source,
                    query.kind,
                    query.pinned
                ],
                |r| r.get(0),
            )
            .map_err(err)?;
        let display_columns = COLUMNS.replace("search_text", "'' AS search_text");
        let mut stmt = conn.prepare(&format!("SELECT {display_columns},(SELECT length(bytes) FROM payloads WHERE hash=events.image_hash) AS image_size FROM events {filter} ORDER BY COALESCE(captured_at,observed_at) DESC,id DESC LIMIT ?5 OFFSET ?6")).map_err(err)?;
        let blocks = stmt
            .query_map(
                params![
                    query.text.to_lowercase(),
                    query.source,
                    query.kind,
                    query.pinned,
                    query.limit.clamp(1, 100),
                    query.offset
                ],
                from_display_row,
            )
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(Page { blocks, total })
    }
    pub fn block(&self, id: &str) -> Result<Block> {
        self.lock()?
            .query_row(
                &format!(
                    "SELECT {},(SELECT length(bytes) FROM payloads WHERE hash=events.image_hash) AS image_size FROM events WHERE id=?1",
                    COLUMNS.replace("search_text", "'' AS search_text")
                ),
                [id],
                from_display_row,
            )
            .map_err(err)
    }
    pub fn payload(&self, hash: &str) -> Result<Vec<u8>> {
        self.lock()?
            .query_row("SELECT bytes FROM payloads WHERE hash=?1", [hash], |r| {
                r.get(0)
            })
            .map_err(err)
    }
    pub fn stats(&self) -> Result<Stats> {
        let conn = self.lock()?;
        let mut result = Stats::default();
        let mut stmt = conn
            .prepare("SELECT kind,COUNT(*),SUM(pinned) FROM events GROUP BY kind")
            .map_err(err)?;
        let mut rows = stmt.query([]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            let kind: String = row.get(0).map_err(err)?;
            let count: i64 = row.get(1).map_err(err)?;
            result.total += count;
            result.pinned += row.get::<_, i64>(2).map_err(err)?;
            match kind.as_str() {
                "text" => result.text = count,
                "image" => result.image = count,
                "files" => result.files = count,
                _ => {}
            }
        }
        result.bytes = conn
            .query_row(
                "SELECT COALESCE(SUM(length(bytes)),0) FROM payloads",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut stmt = conn.prepare("SELECT source_id,source_name,COUNT(*) FROM events GROUP BY source_id ORDER BY source_name").map_err(err)?;
        result.sources = stmt
            .query_map([], |r| {
                Ok(Source {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    count: r.get(2)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(result)
    }
    pub fn update(&self, id: &str, pinned: bool, local_only: bool) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.query_row("SELECT local_only FROM events WHERE id=?1", [id], |r| {
            r.get::<_, bool>(0)
        })
        .map_err(err)?;
        tx.execute(
            "UPDATE events SET pinned=?1,local_only=?2,updated_at=?3 WHERE id=?4",
            params![pinned, local_only, now(), id],
        )
        .map_err(err)?;
        crate::sync::record_local(
            &tx,
            id,
            &self.device,
            if local_only { "withdrawn" } else { "live" },
        )?;
        retain(&tx)?;
        tx.commit().map_err(err)?;
        drop(conn);
        self.changes.changed();
        Ok(())
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM events WHERE id=?1", [id])
            .map_err(err)?;
        collect(&tx)?;
        tx.commit().map_err(err)
    }
    pub fn clear(&self) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM events WHERE pinned=0", [])
            .map_err(err)?;
        collect(&tx)?;
        tx.commit().map_err(err)
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        if path == self.path {
            return Err("Choose a different file from the active history database.".into());
        }
        let parent = path.parent().ok_or("Invalid export location.")?;
        let temporary = parent.join(format!(".superclipboard-{}.tmp", uuid::Uuid::new_v4()));
        let result = (|| {
            let conn = self.lock()?;
            let mut output = Connection::open(&temporary).map_err(err)?;
            {
                let backup = rusqlite::backup::Backup::new(&conn, &mut output).map_err(err)?;
                backup
                    .run_to_completion(100, std::time::Duration::from_millis(1), None)
                    .map_err(err)?;
            }
            output.execute_batch("DELETE FROM settings; DELETE FROM meta WHERE key NOT IN ('format','version'); PRAGMA journal_mode=DELETE; VACUUM;").map_err(err)?;
            output.close().map_err(|(_, error)| err(error))?;
            fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&temporary)
                .map_err(err)?
                .sync_all()
                .map_err(err)?;
            // Never remove an existing destination before a completed archive exists.
            if path.exists() {
                return Err(
                    "An archive already exists at that location. Choose a new filename.".into(),
                );
            }
            fs::rename(&temporary, path).map_err(err)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
    pub fn import(&self, path: &Path) -> Result<ImportResult> {
        if fs::metadata(path).map_err(err)?.len() > MAX_ARCHIVE_BYTES {
            return Err("Archive exceeds the 256 MB import limit.".into());
        }
        let incoming =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
        check_format(&incoming)?;
        let count: i64 = incoming
            .query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0))
            .map_err(err)?;
        let payload_count: i64 = incoming
            .query_row("SELECT COUNT(*) FROM payloads", [], |r| r.get(0))
            .map_err(err)?;
        if count > 100000 || payload_count > 400000 {
            return Err("The archive has too many records.".into());
        }
        let mut payloads: HashMap<String, (String, Vec<u8>)> = HashMap::new();
        {
            let mut stmt = incoming
                .prepare("SELECT hash,mime,bytes FROM payloads")
                .map_err(err)?;
            let mut rows = stmt.query([]).map_err(err)?;
            while let Some(row) = rows.next().map_err(err)? {
                let hash: String = row.get(0).map_err(err)?;
                let mime: String = row.get(1).map_err(err)?;
                let bytes: Vec<u8> = row.get(2).map_err(err)?;
                if bytes.len() > MAX_ITEM_BYTES
                    || !["text/plain", "text/html", "text/rtf", "image/png"]
                        .contains(&mime.as_str())
                    || digest(&mime, &bytes) != hash
                {
                    return Err("Archive content integrity check failed.".into());
                }
                if mime == "image/png" {
                    validate_image(&bytes)?;
                } else {
                    std::str::from_utf8(&bytes).map_err(err)?;
                }
                payloads.insert(hash, (mime, bytes));
            }
        }
        let mut events = {
            let mut stmt = incoming
                .prepare(&format!("SELECT {COLUMNS} FROM events"))
                .map_err(err)?;
            let result = stmt
                .query_map([], from_row)
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            result
        };
        for event in &mut events {
            if [
                &event.id,
                &event.origin_device,
                &event.source_id,
                &event.source_name,
            ]
            .iter()
            .any(|s| s.len() > 16384)
                || event.observed_at < 0
                || event.updated_at < 0
                || event.captured_at.is_some_and(|t| t < 0)
                || !["live", "startup", "manual"].contains(&event.provenance.as_str())
                || !["confirmed", "inferred", "unknown"].contains(&event.attribution.as_str())
                || !["text", "image", "files"].contains(&event.kind.as_str())
            {
                return Err("Invalid event metadata.".into());
            }
            validate_files(&event.files)?;
            if (event.kind == "image" && event.image_hash.is_none())
                || (event.kind == "files" && event.files.is_empty())
                || (event.kind == "text"
                    && event.text_hash.is_none()
                    && event.html_hash.is_none()
                    && event.rtf_hash.is_none())
            {
                return Err("Event content does not match its type.".into());
            }
            for (hash, mime) in [
                (&event.text_hash, "text/plain"),
                (&event.image_hash, "image/png"),
                (&event.html_hash, "text/html"),
                (&event.rtf_hash, "text/rtf"),
            ] {
                if let Some(hash) = hash {
                    if payloads.get(hash).is_none_or(|p| p.0 != mime) {
                        return Err("An event references missing or invalid content.".into());
                    }
                }
            }
            let text = event
                .text_hash
                .as_ref()
                .and_then(|hash| payloads.get(hash))
                .map(|p| std::str::from_utf8(&p.1))
                .transpose()
                .map_err(err)?
                .unwrap_or_default();
            event.preview = preview(&if event.kind == "files" {
                event
                    .files
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else if event.kind == "image" {
                "Saved image".into()
            } else {
                text.into()
            });
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        let mut result = ImportResult {
            added: 0,
            existing: 0,
        };
        for (hash, (mime, bytes)) in &payloads {
            tx.execute(
                "INSERT OR IGNORE INTO payloads VALUES (?1,?2,?3)",
                params![hash, mime, bytes],
            )
            .map_err(err)?;
        }
        for event in &events {
            if crate::sync::is_deleted(&tx, &event.id)? {
                result.existing += 1;
                continue;
            }
            let exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM events WHERE id=?1)",
                    [&event.id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if exists {
                result.existing += 1;
                continue;
            }
            let text = event
                .text_hash
                .as_ref()
                .and_then(|hash| payloads.get(hash))
                .map(|p| std::str::from_utf8(&p.1))
                .transpose()
                .map_err(err)?
                .unwrap_or_default();
            insert_event(&tx, event, &search_text(text, &event.files))?;
            result.added += 1;
        }
        crate::sync::seed(&tx)?;
        retain(&tx)?;
        tx.commit().map_err(err)?;
        drop(conn);
        if result.added > 0 {
            self.changes.changed();
        }
        Ok(result)
    }
}
pub(crate) fn validate_image(bytes: &[u8]) -> Result<()> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(err)?;
    if reader.format() != Some(image::ImageFormat::Png) {
        return Err("Only PNG image payloads are supported.".into());
    }
    let (width, height) = reader.into_dimensions().map_err(err)?;
    if u64::from(width) * u64::from(height) > 50_000_000 {
        return Err("Image dimensions exceed the 50 megapixel limit.".into());
    }
    Ok(())
}
