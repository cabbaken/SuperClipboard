use crate::{
    capture_guard::{self, PublishedCopy, RecentCopy},
    models::{Capture, FileRef},
    publication::{formats_for_retry, mark_publication, publication_formats, MARKER},
    store::{Result, Store, MAX_ITEM_BYTES},
};
use clipboard_rs::{
    common::{RustImage, RustImageData},
    Clipboard, ClipboardContent, ClipboardContext, ClipboardHandler, ClipboardWatcher,
    ClipboardWatcherContext,
};
use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Sender, SyncSender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};
use tauri::AppHandle;

enum Request {
    Capture {
        provenance: String,
        reply: Option<Sender<Result<()>>>,
    },
    Copy {
        id: String,
        plain: bool,
        path: bool,
        files: Option<Vec<FileRef>>,
        reply: Sender<Result<()>>,
    },
}
pub struct Native {
    sender: SyncSender<Request>,
    pub status: Arc<Mutex<String>>,
}
impl Native {
    pub fn start(app: AppHandle, store: Arc<Store>) -> Self {
        let (sender, receiver) = mpsc::sync_channel(32);
        let status = Arc::new(Mutex::new("Preparing clipboard capture".into()));
        let worker_status = status.clone();
        let worker_app = app.clone();
        thread::spawn(move || {
            let ctx = match ClipboardContext::new() {
                Ok(ctx) => ctx,
                Err(error) => {
                    set_status(
                        &worker_status,
                        &worker_app,
                        &format!("Clipboard unavailable: {error}"),
                    );
                    return;
                }
            };
            let mut last_sequence = None;
            let mut recent_copy = None;
            for request in receiver {
                match request {
                    Request::Capture { provenance, reply } => {
                        let explicit = reply.is_some();
                        let result = capture(
                            &ctx,
                            &store,
                            &worker_app,
                            &provenance,
                            explicit,
                            &mut recent_copy,
                            &mut last_sequence,
                        );
                        match &result {
                            Ok(_) => set_status(
                                &worker_status,
                                &worker_app,
                                "Desktop capture · clipboard notifications",
                            ),
                            Err(error) => set_status(&worker_status, &worker_app, error),
                        }
                        if let Some(reply) = reply {
                            let _ = reply.send(result);
                        }
                    }
                    Request::Copy {
                        id,
                        plain,
                        path,
                        files,
                        reply,
                    } => {
                        recent_copy = None;
                        let result =
                            publish(&ctx, &store, &id, plain, path, files).map(|publication| {
                                last_sequence = clipboard_sequence();
                                recent_copy = Some(RecentCopy::new(publication, Instant::now()));
                            });
                        // Keep the immediate self-notification fast path. Forwarded
                        // rewrites change the sequence; capture checks their content.
                        let _ = reply.send(result);
                    }
                }
            }
        });
        let _ = sender.try_send(Request::Capture {
            provenance: "startup".into(),
            reply: None,
        });
        let watcher_sender = sender.clone();
        let watcher_status = status.clone();
        thread::spawn(move || match ClipboardWatcherContext::new() {
            Ok(mut watcher) => {
                watcher.add_handler(Notifier {
                    sender: watcher_sender,
                    status: watcher_status,
                    app,
                });
                watcher.start_watch();
            }
            Err(error) => set_status(
                &watcher_status,
                &app,
                &format!("Automatic capture unavailable: {error}. Use Read clipboard."),
            ),
        });
        Self { sender, status }
    }
    pub fn capture_now(&self) -> Result<()> {
        let (sender, receiver) = mpsc::channel();
        self.sender
            .send(Request::Capture {
                provenance: "manual".into(),
                reply: Some(sender),
            })
            .map_err(|_| "Clipboard worker unavailable.")?;
        receiver
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| "Clipboard read timed out.")?
    }
    pub fn copy(
        &self,
        id: String,
        plain: bool,
        path: bool,
        files: Option<Vec<FileRef>>,
    ) -> Result<()> {
        let (sender, receiver) = mpsc::channel();
        self.sender
            .send(Request::Copy {
                id,
                plain,
                path,
                files,
                reply: sender,
            })
            .map_err(|_| "Clipboard worker unavailable.")?;
        receiver
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| "Clipboard write timed out.")?
    }
}
struct Notifier {
    sender: SyncSender<Request>,
    status: Arc<Mutex<String>>,
    app: AppHandle,
}
impl ClipboardHandler for Notifier {
    fn on_clipboard_change(&mut self) {
        if self
            .sender
            .try_send(Request::Capture {
                provenance: "live".into(),
                reply: None,
            })
            .is_err()
        {
            set_status(
                &self.status,
                &self.app,
                "Capture queue busy; an update may have been skipped.",
            );
        }
    }
}
fn set_status(status: &Mutex<String>, app: &AppHandle, value: &str) {
    if let Ok(mut status) = status.lock() {
        if *status != value {
            *status = value.into();
            crate::desktop::emit_visible(app, "history-changed", ());
        }
    }
}
fn capture(
    ctx: &ClipboardContext,
    store: &Store,
    app: &AppHandle,
    provenance: &str,
    explicit: bool,
    recent_copy: &mut Option<RecentCopy>,
    last_sequence: &mut Option<u32>,
) -> Result<()> {
    let preferences = store.settings()?;
    if preferences.paused {
        return if explicit {
            Err("Capture is paused. Resume capture first.".into())
        } else {
            Ok(())
        };
    }
    // Include privacy markers and source metadata in the same sequence window as payloads.
    let sequence = clipboard_sequence();
    if !explicit && sequence.is_some() && sequence == *last_sequence {
        return Ok(());
    }
    let marker = if explicit {
        None
    } else {
        ctx.get_buffer(MARKER).ok()
    };
    // Retain startup compatibility with older two-line publication markers.
    // New markers also validate content, including plain/path/cache variants.
    if provenance == "startup" && !explicit {
        if let Some(marker) = marker
            .as_deref()
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
        {
            if let Some((device, id)) = marker.trim_end_matches('\0').split_once('\n') {
                if !id.contains('\n')
                    && device == store.device
                    && store.block(id).is_ok()
                    && clipboard_sequence() == sequence
                {
                    *last_sequence = sequence;
                    return Ok(());
                }
            }
        }
    }
    if sensitive(ctx) {
        return if explicit {
            Err("The source marked this clipboard content as excluded from history.".into())
        } else {
            Ok(())
        };
    }
    let (source_id, source_name, attribution) = source_app();
    if preferences.excluded_apps.contains(&source_id) {
        return if explicit {
            Err("The source app is excluded from capture.".into())
        } else {
            Ok(())
        };
    }
    let text = ctx.get_text().ok();
    if text
        .as_ref()
        .is_some_and(|value| value.len() > MAX_ITEM_BYTES)
    {
        return Err("Text exceeds the 32 MB capture limit. Nothing was truncated.".into());
    }
    let html = ctx.get_html().ok().filter(|s| !s.is_empty());
    let rtf = ctx.get_rich_text().ok().filter(|s| !s.is_empty());
    let files = ctx
        .get_files()
        .ok()
        .map(|files| files.into_iter().map(file_ref).collect::<Vec<_>>())
        .filter(|f| !f.is_empty());
    let image = match ctx.get_image() {
        Ok(image) if !image.is_empty() => {
            let (width, height) = image.get_size();
            if u64::from(width) * u64::from(height) > 50_000_000 {
                return Err("Image dimensions exceed the 50 megapixel limit.".into());
            }
            Some(
                image
                    .to_png()
                    .map_err(|e| e.to_string())?
                    .get_bytes()
                    .to_vec(),
            )
        }
        _ => None,
    };
    if clipboard_sequence() != sequence {
        return Err("Clipboard changed during capture. Copy the content again.".into());
    }
    let mut input = Capture {
        text,
        html,
        rtf,
        image,
        files,
        source_id,
        source_name,
        attribution,
        provenance: provenance.into(),
    };
    // A clipboard forwarder may strip custom formats and change attribution.
    // Match only a recent history Copy, never arbitrary identical history items.
    if capture_guard::ignore_copy(
        explicit,
        marker.as_deref(),
        &store.device,
        &input,
        recent_copy.as_ref(),
        Instant::now(),
    ) {
        *last_sequence = sequence;
        return Ok(());
    }
    if input.text.is_none() && input.html.is_some() {
        input.text = input.html.clone();
    }
    let captured = store.capture(input)?;
    *last_sequence = sequence;
    if captured {
        *recent_copy = None;
        crate::desktop::emit_visible(app, "history-changed", ());
    } else if explicit {
        return Err("The clipboard contains no supported content.".into());
    }
    Ok(())
}
fn file_ref(value: String) -> FileRef {
    let path = if value.starts_with("file:") {
        url::Url::parse(&value)
            .ok()
            .and_then(|url| url.to_file_path().ok())
            .unwrap_or_else(|| PathBuf::from(&value))
    } else {
        PathBuf::from(&value)
    };
    let metadata = std::fs::metadata(&path).ok();
    FileRef {
        path: path.to_string_lossy().into(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into()),
        directory: metadata.as_ref().is_some_and(|m| m.is_dir()),
        size: metadata.as_ref().map(|m| m.len()),
        modified: metadata
            .and_then(|m| m.modified().ok())
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64),
    }
}
fn publish(
    ctx: &ClipboardContext,
    store: &Store,
    id: &str,
    plain: bool,
    path: bool,
    received: Option<Vec<FileRef>>,
) -> Result<PublishedCopy> {
    let block = store.block(id)?;
    let mut formats = Vec::new();
    if path && !block.files.is_empty() {
        formats.push(ClipboardContent::Text(
            block
                .files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        ));
    } else if plain {
        let hash = block
            .text_hash
            .as_ref()
            .ok_or("This block has no plain text representation.")?;
        formats.push(ClipboardContent::Text(
            String::from_utf8(store.payload(hash)?).map_err(|e| e.to_string())?,
        ));
    } else {
        if !block.files.is_empty() {
            if !store.owns_files(&block)? && received.is_none() {
                return Err("Remote files must complete their transfer before copying.".into());
            }
            let local_files = received.as_ref().unwrap_or(&block.files);
            for file in local_files {
                let metadata = std::fs::metadata(&file.path).map_err(|_| {
                    format!("{} is missing or unavailable on this computer.", file.name)
                })?;
                if metadata.is_dir() != file.directory
                    || (!file.directory && file.size.is_some_and(|size| metadata.len() != size))
                {
                    return Err(format!("{} has changed since it was copied.", file.name));
                }
                if file.modified.is_some_and(|original| {
                    metadata
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .is_some_and(|t| t.as_millis() as u64 != original)
                }) {
                    return Err(format!(
                        "{} has changed since it was copied. Copy it again from the source.",
                        file.name
                    ));
                }
            }
            let files = local_files
                .iter()
                .map(|file| {
                    #[cfg(target_os = "linux")]
                    {
                        // clipboard-rs prefixes bare paths without escaping URI characters.
                        url::Url::from_file_path(&file.path)
                            .map(|url| url.to_string())
                            .map_err(|_| format!("{} has an invalid local file path.", file.name))
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        Ok(file.path.clone())
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            formats.push(ClipboardContent::Files(files));
        }
        for (hash, mime) in [
            (&block.text_hash, "text"),
            (&block.html_hash, "html"),
            (&block.rtf_hash, "rtf"),
        ] {
            if let Some(hash) = hash {
                let text = String::from_utf8(store.payload(hash)?).map_err(|e| e.to_string())?;
                formats.push(match mime {
                    "html" => ClipboardContent::Html(text),
                    "rtf" => ClipboardContent::Rtf(text),
                    _ => ClipboardContent::Text(text),
                });
            }
        }
        if let Some(hash) = &block.image_hash {
            formats.push(ClipboardContent::Image(
                RustImageData::from_bytes(&store.payload(hash)?).map_err(|e| e.to_string())?,
            ));
        }
    }
    if formats.is_empty() {
        return Err("This block contains no supported representation.".into());
    }
    let mut formats = publication_formats(formats)?;
    let publication = mark_publication(&store.device, id, &mut formats)?;
    let expected_files = formats.iter().find_map(|content| match content {
        ClipboardContent::Files(files) => Some(files),
        _ => None,
    });
    for attempt in 0..3 {
        match ctx.set(formats_for_retry(&formats)?) {
            Ok(()) => {
                if let Some(expected) = expected_files {
                    let actual = ctx.get_files().map_err(|e| {
                        format!("Clipboard file references could not be verified: {e}")
                    })?;
                    if &actual != expected {
                        return Err("Clipboard file references were not published completely. Try Copy again.".into());
                    }
                }
                return Ok(publication);
            }
            Err(error) => {
                if attempt == 2 {
                    return Err(format!("Clipboard write failed: {error}"));
                }
                thread::sleep(Duration::from_millis(40));
            }
        }
    }
    Ok(publication)
}
fn sensitive(ctx: &ClipboardContext) -> bool {
    ctx.get_buffer("ExcludeClipboardContentFromMonitorProcessing")
        .is_ok()
        || ctx
            .get_buffer("CanIncludeInClipboardHistory")
            .ok()
            .is_some_and(|bytes| bytes.get(..4).is_some_and(|bytes| bytes == [0, 0, 0, 0]))
}
#[cfg(windows)]
fn clipboard_sequence() -> Option<u32> {
    Some(unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() })
}
#[cfg(not(windows))]
fn clipboard_sequence() -> Option<u32> {
    None
}
#[cfg(windows)]
fn source_app() -> (String, String, String) {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::{
            DataExchange::GetClipboardOwner,
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    };
    unsafe {
        let owner = GetClipboardOwner();
        let mut pid = 0;
        if !owner.is_null() {
            GetWindowThreadProcessId(owner, &mut pid);
        }
        if pid != 0 {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !process.is_null() {
                let mut buffer = vec![0u16; 32768];
                let mut len = buffer.len() as u32;
                let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut len);
                CloseHandle(process);
                if ok != 0 {
                    let full = String::from_utf16_lossy(&buffer[..len as usize]);
                    if let Some(name) = std::path::Path::new(&full)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                    {
                        return (
                            name.to_lowercase(),
                            name.trim_end_matches(".exe").into(),
                            "confirmed".into(),
                        );
                    }
                }
            }
        }
    }
    ("unknown".into(), "Unknown".into(), "unknown".into())
}
#[cfg(not(windows))]
fn source_app() -> (String, String, String) {
    ("unknown".into(), "Unknown".into(), "unknown".into())
}
