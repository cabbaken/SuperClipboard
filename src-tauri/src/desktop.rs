use crate::{
    caret::editing_caret,
    lan::{Config as LanConfig, Discovered, Lan, PairResult, Status as LanStatus, SyncResult},
    models::*,
    native::Native,
    panel_layout::{side_layout, SideAnchor},
    store::{Result, Store},
    transfer::{DownloadResult, FileStatus, Transfers},
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, State,
};
#[cfg(not(windows))]
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub struct Backend {
    store: Arc<Store>,
    native: Arc<Native>,
    shortcut_error: Mutex<Option<String>>,
    lan: Result<Arc<Lan>>,
    transfers: Arc<Transfers>,
}
#[tauri::command]
async fn lan_status(state: State<'_, Backend>) -> Result<LanStatus> {
    let lan = state.lan.clone()?;
    blocking(move || lan.status()).await
}
#[tauri::command]
async fn recovery_preview_identity(
    state: State<'_, Backend>,
    path: String,
) -> Result<crate::recovery::IdentityPreview> {
    let store = state.store.clone();
    blocking(move || crate::recovery::preview_identity(&store, &PathBuf::from(path))).await
}
#[tauri::command]
async fn recovery_stage_identity(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    path: String,
    id: String,
    public_key: String,
) -> Result<()> {
    let store = state.store.clone();
    blocking(move || {
        crate::recovery::stage_identity(&store, &PathBuf::from(path), &id, &public_key)
    })
    .await?;
    let _ = app.emit("lan-changed", ());
    Ok(())
}
#[tauri::command]
async fn recovery_cancel_identity(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<()> {
    crate::recovery::cancel_identity(&state.store)?;
    let _ = app.emit("lan-changed", ());
    Ok(())
}
#[tauri::command]
async fn recovery_restart(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<()> {
    if !crate::recovery::status(&state.store)?.restart_required {
        return Err("No identity recovery is awaiting restart.".into());
    }
    app.restart()
}
#[tauri::command]
async fn recovery_preview_files(
    state: State<'_, Backend>,
    origin: String,
    offset: usize,
) -> Result<crate::recovery::FilePreview> {
    let store = state.store.clone();
    blocking(move || crate::recovery::preview_file_page(&store, &origin, offset)).await
}
#[tauri::command]
async fn recovery_files(
    state: State<'_, Backend>,
    origin: String,
    selected: Vec<String>,
    fingerprint: String,
    offset: usize,
) -> Result<crate::recovery::Offer> {
    let lan = state.lan.clone()?;
    blocking(move || lan.recover_files(&origin, &selected, &fingerprint, offset)).await
}
#[tauri::command]
async fn recovery_stop_claim(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    origin: String,
) -> Result<()> {
    crate::recovery::stop_claim(&state.store, &origin)?;
    let _ = app.emit("lan-changed", ());
    Ok(())
}
#[tauri::command]
async fn recovery_approve(
    state: State<'_, Backend>,
    source: String,
    key: String,
    origin: String,
    version: String,
) -> Result<()> {
    let lan = state.lan.clone()?;
    blocking(move || lan.approve_recovery(&source, &key, &origin, &version)).await
}
#[tauri::command]
async fn recovery_reject(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    source: String,
    origin: String,
    version: String,
) -> Result<()> {
    crate::recovery::reject(&state.store, &source, &origin, &version)?;
    let _ = app.emit("lan-changed", ());
    Ok(())
}
#[tauri::command]
async fn recovery_remove_route(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    origin: String,
) -> Result<()> {
    crate::recovery::remove_route(&state.store, &origin)?;
    let _ = app.emit("lan-changed", ());
    Ok(())
}
#[tauri::command]
async fn lan_configure(state: State<'_, Backend>, config: LanConfig) -> Result<()> {
    let lan = state.lan.clone()?;
    blocking(move || lan.configure(config)).await
}
#[tauri::command]
async fn lan_discover(state: State<'_, Backend>) -> Result<Vec<Discovered>> {
    let lan = state.lan.clone()?;
    blocking(move || lan.discover()).await
}
#[tauri::command]
async fn lan_invite(state: State<'_, Backend>, address: String) -> Result<String> {
    let lan = state.lan.clone()?;
    blocking(move || lan.invite(&address)).await
}
#[tauri::command]
async fn lan_pair(state: State<'_, Backend>, code: String, address: String) -> Result<PairResult> {
    let lan = state.lan.clone()?;
    blocking(move || lan.pair(&code, &address)).await
}
#[tauri::command]
async fn lan_approve(state: State<'_, Backend>, id: String, key: String) -> Result<()> {
    let lan = state.lan.clone()?;
    blocking(move || lan.approve(&id, &key)).await
}
#[tauri::command]
async fn lan_reject(state: State<'_, Backend>, id: String) -> Result<()> {
    let lan = state.lan.clone()?;
    blocking(move || lan.reject(&id)).await
}
#[tauri::command]
async fn lan_forget(state: State<'_, Backend>, id: String) -> Result<()> {
    let lan = state.lan.clone()?;
    blocking(move || lan.forget(&id)).await
}
#[tauri::command]
async fn lan_address(state: State<'_, Backend>, id: String, address: String) -> Result<()> {
    let lan = state.lan.clone()?;
    blocking(move || lan.set_address(&id, &address)).await
}
#[tauri::command]
async fn lan_sync(state: State<'_, Backend>, id: String) -> Result<SyncResult> {
    let lan = state.lan.clone()?;
    blocking(move || lan.sync_peer(&id)).await
}
#[tauri::command]
async fn delete_shared_block(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    id: String,
) -> Result<()> {
    let store = state.store.clone();
    blocking(move || store.delete_shared(&id)).await?;
    changed(&app);
    Ok(())
}
fn changed(app: &tauri::AppHandle) {
    let _ = app.emit("history-changed", ());
}
async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn query_history(state: State<'_, Backend>, query: Query) -> Result<Page> {
    let store = state.store.clone();
    blocking(move || store.query(&query)).await
}
#[tauri::command]
async fn history_stats(state: State<'_, Backend>) -> Result<Stats> {
    let store = state.store.clone();
    blocking(move || store.stats()).await
}
#[tauri::command]
async fn read_payload(state: State<'_, Backend>, hash: String) -> Result<Vec<u8>> {
    let store = state.store.clone();
    blocking(move || store.payload(&hash)).await
}
#[tauri::command]
async fn capture_content(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    capture: Capture,
) -> Result<()> {
    let store = state.store.clone();
    blocking(move || store.capture(capture)).await?;
    changed(&app);
    Ok(())
}
#[tauri::command]
async fn update_block(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    id: String,
    pinned: bool,
    local_only: bool,
) -> Result<()> {
    let store = state.store.clone();
    blocking(move || store.update(&id, pinned, local_only)).await?;
    changed(&app);
    Ok(())
}
#[tauri::command]
async fn delete_block(app: tauri::AppHandle, state: State<'_, Backend>, id: String) -> Result<()> {
    let store = state.store.clone();
    blocking(move || store.delete(&id)).await?;
    changed(&app);
    Ok(())
}
#[tauri::command]
async fn clear_unpinned(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<()> {
    let store = state.store.clone();
    blocking(move || store.clear()).await?;
    changed(&app);
    Ok(())
}
#[tauri::command]
async fn get_settings(state: State<'_, Backend>) -> Result<Settings> {
    let store = state.store.clone();
    blocking(move || store.settings()).await
}
#[tauri::command]
async fn startup_enabled(app: tauri::AppHandle) -> Result<bool> {
    #[cfg(windows)]
    {
        let _ = app;
        crate::startup::windows::WindowsRegistration::default().enabled()
    }
    #[cfg(not(windows))]
    app.autolaunch()
        .is_enabled()
        .map_err(|error| error.to_string())
}
#[tauri::command]
async fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    settings: Settings,
    start_at_login: Option<bool>,
) -> Result<()> {
    let old = state.store.settings()?;
    let previous = old.shortcut.parse::<Shortcut>().ok();
    let shortcut = settings
        .shortcut
        .parse::<Shortcut>()
        .map_err(|error| format!("Choose a valid global shortcut: {error}"))?;
    let already_registered = app.global_shortcut().is_registered(shortcut);
    let replacing = previous.map(|previous| previous.id()) != Some(shortcut.id());
    let newly_registered = if already_registered {
        false
    } else {
        match app.global_shortcut().register(shortcut) {
            Ok(()) => true,
            // A failed startup shortcut must not prevent saving unrelated preferences.
            Err(_) if !replacing => false,
            Err(error) => {
                return Err(format!("Shortcut could not be registered. It may be used by another app or the system. Choose another combination. ({error})"));
            }
        }
    };
    let store = state.store.clone();
    let preferences = settings.clone();
    let startup_app = app.clone();
    if let Err(error) = blocking(move || {
        #[cfg(windows)]
        let registration = &crate::startup::windows::WindowsRegistration::default();
        #[cfg(windows)]
        let _ = startup_app;
        #[cfg(not(windows))]
        let registration = startup_app.autolaunch();
        #[cfg(not(windows))]
        let registration = &*registration;
        crate::startup::save(registration, start_at_login, || {
            store.save_settings(&preferences)
        })
    })
    .await
    {
        if newly_registered {
            let _ = app.global_shortcut().unregister(shortcut);
        }
        return Err(error);
    }
    if let Some(previous) = previous.filter(|previous| previous.id() != shortcut.id()) {
        let _ = app.global_shortcut().unregister(previous);
    }
    if already_registered || newly_registered {
        *state.shortcut_error.lock().map_err(|e| e.to_string())? = None;
    }
    changed(&app);
    Ok(())
}
#[tauri::command]
async fn export_archive(state: State<'_, Backend>, path: String) -> Result<()> {
    let store = state.store.clone();
    blocking(move || store.export(&PathBuf::from(path))).await
}
#[tauri::command]
async fn import_archive(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    path: String,
) -> Result<ImportResult> {
    let store = state.store.clone();
    let result = blocking(move || store.import(&PathBuf::from(path))).await?;
    changed(&app);
    Ok(result)
}
#[tauri::command]
async fn copy_block(
    state: State<'_, Backend>,
    id: String,
    plain: bool,
    path: bool,
    job: Option<String>,
) -> Result<()> {
    let native = state.native.clone();
    let store = state.store.clone();
    let transfers = state.transfers.clone();
    blocking(move || {
        let block = store.block(&id)?;
        if !plain && !path && !block.files.is_empty() && !store.owns_files(&block)? {
            let job = job.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            transfers.copy(&id, &job, |files| {
                native.copy(id.clone(), false, false, Some(files))
            })
        } else {
            native.copy(id, plain, path, None)?;
            transfers.clipboard_replaced();
            Ok(())
        }
    })
    .await
}
#[tauri::command]
async fn download_block(
    state: State<'_, Backend>,
    id: String,
    directory: String,
    job: String,
) -> Result<DownloadResult> {
    let transfers = state.transfers.clone();
    blocking(move || transfers.download(&id, &PathBuf::from(directory), &job)).await
}
#[tauri::command]
fn cancel_transfer(state: State<'_, Backend>, job: String) -> Result<()> {
    state.transfers.cancel(&job)
}
#[tauri::command]
async fn file_status(state: State<'_, Backend>, id: String) -> Result<FileStatus> {
    let transfers = state.transfers.clone();
    blocking(move || transfers.status(&id)).await
}
#[tauri::command]
async fn capture_now(state: State<'_, Backend>) -> Result<()> {
    let native = state.native.clone();
    blocking(move || native.capture_now()).await
}
#[tauri::command]
fn capture_status(state: State<'_, Backend>) -> Result<String> {
    let capture = state
        .native
        .status
        .lock()
        .map(|value| value.clone())
        .map_err(|e| e.to_string())?;
    let shortcut = state.shortcut_error.lock().map_err(|e| e.to_string())?;
    Ok(match &*shortcut {
        Some(error) => format!("{capture} · {error}"),
        None => capture,
    })
}
fn show_main(app: &tauri::AppHandle) -> Result<()> {
    let window = app
        .get_webview_window("main")
        .ok_or("Main panel is unavailable")?;
    if let Some(side) = app.get_webview_window("side") {
        let _ = side.hide();
    }
    window.show().map_err(|e| e.to_string())?;
    window.unminimize().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    app.emit_to("main", "panel-opened", ())
        .map_err(|e| e.to_string())
}
fn show_side(app: &tauri::AppHandle, toggle: bool) -> Result<()> {
    let window = app
        .get_webview_window("side")
        .ok_or("Side panel is unavailable")?;
    if toggle && window.is_focused().unwrap_or(false) {
        return window.hide().map_err(|e| e.to_string());
    }
    let anchor = editing_caret().or_else(|| {
        app.cursor_position()
            .ok()
            .map(|point| SideAnchor::point(point.x as i32, point.y as i32))
    });
    let monitor = anchor
        .and_then(|point| {
            app.monitor_from_point(f64::from(point.x), f64::from(point.top))
                .ok()
                .flatten()
        })
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let area = monitor.work_area();
        let layout = side_layout(
            area.position.x,
            area.position.y,
            area.size.width,
            area.size.height,
            monitor.scale_factor(),
            anchor,
        );
        window
            .set_position(tauri::PhysicalPosition::new(layout.x, layout.y))
            .map_err(|e| e.to_string())?;
        window
            .set_size(tauri::PhysicalSize::new(layout.width, layout.height))
            .map_err(|e| e.to_string())?;
    }
    window.show().map_err(|e| e.to_string())?;
    window.unminimize().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    app.emit_to("side", "side-panel-opened", ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn open_main_panel(app: tauri::AppHandle) -> Result<()> {
    show_main(&app)
}
#[tauri::command]
fn open_side_panel(app: tauri::AppHandle) -> Result<()> {
    show_side(&app, false)
}
pub fn run() {
    let mut context = tauri::generate_context!();
    if crate::startup::from_login(std::env::args_os())
        || std::env::var_os("SUPERCLIPBOARD_START_HIDDEN").is_some()
    {
        for window in &mut context.config_mut().app.windows {
            window.visible = false;
        }
    }
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !crate::startup::from_login(args) {
                let _ = show_main(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        let _ = show_side(app, true);
                    }
                })
                .build(),
        );
    #[cfg(not(windows))]
    let builder = builder.plugin(
        tauri_plugin_autostart::Builder::new()
            .app_name("SuperClipboard")
            .arg(crate::startup::ARGUMENT)
            .build(),
    );
    builder
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let portable = std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(PathBuf::from))
                .filter(|path| path.join("portable.flag").exists())
                .map(|path| path.join("data"));
            let data = std::env::var_os("SUPERCLIPBOARD_DATA_DIR")
                .map(PathBuf::from)
                .or(portable)
                .unwrap_or(app.path().app_data_dir()?);
            let store = Arc::new(
                Store::open(&data.join("history.sqlite3")).map_err(std::io::Error::other)?,
            );
            let shortcut = store.settings().map_err(std::io::Error::other)?.shortcut;
            let native = Arc::new(Native::start(app.handle().clone(), store.clone()));
            let handle = app.handle().clone();
            let lan = Lan::new(store.clone(), move || {
                let _ = handle.emit("lan-changed", ());
                changed(&handle);
            });
            if let Ok(lan) = &lan {
                if let Err(error) = lan.start() {
                    lan.report_error(error);
                }
            }
            let transfer_handle = app.handle().clone();
            let cache = std::fs::canonicalize(&data)?.join("file-cache");
            let transfers = Transfers::new(store.clone(), lan.clone(), cache, move |progress| {
                let _ = transfer_handle.emit("file-transfer-progress", progress);
            });
            let shortcut_error = app
                .global_shortcut()
                .register(shortcut.as_str())
                .err()
                .map(|error| format!("Shortcut unavailable: {error}. Use the tray."));
            app.manage(Backend {
                store,
                native,
                lan,
                transfers,
                shortcut_error: Mutex::new(shortcut_error),
            });
            let open = MenuItem::with_id(app, "open", "Open main panel", true, None::<&str>)?;
            let side = MenuItem::with_id(app, "side", "Open side panel", true, None::<&str>)?;
            let pause =
                MenuItem::with_id(app, "pause", "Pause / resume capture", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&side, &open, &pause, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("SuperClipboard")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        let _ = show_main(app);
                    }
                    "side" => {
                        let _ = show_side(app, false);
                    }
                    "quit" => app.exit(0),
                    "pause" => {
                        let backend = app.state::<Backend>();
                        if let Ok(mut value) = backend.store.settings() {
                            value.paused = !value.paused;
                            let _ = backend.store.save_settings(&value);
                            changed(app);
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let _ = show_main(tray.app_handle());
                    }
                });
            #[cfg(target_os = "macos")]
            {
                let (rgba, width, height) =
                    crate::tray_icon::macos_template_rgba().map_err(std::io::Error::other)?;
                tray = tray
                    .icon(tauri::image::Image::new_owned(rgba, width, height))
                    .icon_as_template(true);
            }
            #[cfg(not(target_os = "macos"))]
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
            if window.label() == "side" && matches!(event, tauri::WindowEvent::Focused(false)) {
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            query_history,
            history_stats,
            read_payload,
            capture_content,
            update_block,
            delete_block,
            clear_unpinned,
            get_settings,
            startup_enabled,
            save_settings,
            export_archive,
            import_archive,
            copy_block,
            download_block,
            cancel_transfer,
            file_status,
            capture_now,
            capture_status,
            open_main_panel,
            open_side_panel,
            lan_status,
            recovery_preview_identity,
            recovery_stage_identity,
            recovery_cancel_identity,
            recovery_restart,
            recovery_preview_files,
            recovery_files,
            recovery_stop_claim,
            recovery_approve,
            recovery_reject,
            recovery_remove_route,
            lan_configure,
            lan_discover,
            lan_invite,
            lan_pair,
            lan_approve,
            lan_reject,
            lan_forget,
            lan_address,
            lan_sync,
            delete_shared_block
        ])
        .run(context)
        .expect("SuperClipboard failed to start");
}
