#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Steam Auto Status — desktop shell (Tauri v2)
//!
//! Responsibilities:
//! - System tray icon with context menu and dynamic tooltip.
//! - Panel window (WebView2), created on demand and destroyed on close
//!   to free resources (the app lives in the tray).
//! - Bridge between the panel and the Rust core (schedule, logs, Steam client control).
//! - Plugins: single instance, autostart, notifications, opener, clipboard.
//!
//! The core lives in `src-tauri/src/core.rs`; there is no Node sidecar anymore.

mod config;
mod core;
mod logging;
mod schedule;
mod steam;
mod steam_profile;
mod updates;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::{json, Value};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Listener, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
#[cfg(not(windows))]
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use core::{Core, ManualControls};
use steam::Persona;

/// Tray handles to update the visual state from core events. The menu itself is rebuilt
/// whenever the UI language changes, so its handles live behind a mutex too.
struct TrayUi {
    menu: Mutex<TrayMenuHandles>,
    revision: AtomicU64,
    /// Last presence shown by the tray icon (`Some(true)` = online). The icon is only
    /// replaced when it changes: re-setting the same image on every tick is needless
    /// work and can make the tray icon flicker on Windows.
    online: Mutex<Option<bool>>,
}

/// Menu items whose state is refreshed from core events.
struct TrayMenuHandles {
    language: String,
    online: MenuItem<tauri::Wry>,
    invisible: MenuItem<tauri::Wry>,
    return_to_schedule: MenuItem<tauri::Wry>,
    pause: MenuItem<tauri::Wry>,
}

/// Last suspension state applied to the panel. Windows emits several `WM_SIZE` events per
/// resize, so the WebView2 controller and the UI are only notified when the state changes.
#[derive(Default)]
struct WindowSuspension(Mutex<Option<bool>>);

/// Tray menu labels per UI language. The tooltip comes from the core (which knows the
/// next transition); the menu is composed here because it belongs to the shell.
struct TrayLabels {
    home: &'static str,
    settings: &'static str,
    online: &'static str,
    invisible: &'static str,
    return_to_schedule: &'static str,
    pause: &'static str,
    resume: &'static str,
    quit: &'static str,
}

impl TrayLabels {
    fn for_language(lang: &str) -> Self {
        if lang == "en" {
            Self {
                home: "Home",
                settings: "Settings",
                online: "Online",
                invisible: "Invisible",
                return_to_schedule: "Return to schedule",
                pause: "Pause schedule",
                resume: "Resume schedule",
                quit: "Exit",
            }
        } else {
            Self {
                home: "Inicio",
                settings: "Ajustes",
                online: "Conectado",
                invisible: "Invisible",
                return_to_schedule: "Volver al horario",
                pause: "Pausar horario",
                resume: "Reanudar horario",
                quit: "Salir",
            }
        }
    }

    fn schedule_action(&self, paused: bool) -> &'static str {
        if paused {
            self.resume
        } else {
            self.pause
        }
    }
}

fn data_dir(app: &AppHandle) -> std::path::PathBuf {
    let base = app
        .path()
        .document_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("steam-auto-status");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Logs a shell-level message through the core (log file + panel); before the core exists
/// (very early setup) it falls back to stderr.
fn shell_log(app: &AppHandle, message: String) {
    if let Some(core) = app.try_state::<Arc<Core>>() {
        core.log(&message);
    } else {
        eprintln!("{message}");
    }
}

/// Side effects for the events the Rust core emits: tray icon/menu and notifications.
/// The panel listens to the same `sidecar-message` event for its own state.
fn handle_core_message(app: &AppHandle, value: &Value) {
    if value.get("type").and_then(Value::as_str) != Some("event") {
        return;
    }
    let event = value.get("event").and_then(Value::as_str).unwrap_or("");
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    match event {
        "state" => dispatch_tray_update(app, data),
        "notify" => {
            let title = data
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Steam Auto Status")
                .to_string();
            let body = data
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            show_notification(app, &title, &body);
        }
        _ => {}
    }
}

/// Shows a toast notification. On Windows this goes through notify-rust directly with the
/// app AUMID: the notification plugin omits `app_id` when the executable lives under
/// `target\debug`/`target\release`, and notify-rust then falls back to the PowerShell
/// AUMID, so dev builds would attribute the toast to Windows PowerShell.
#[cfg(windows)]
fn show_notification(app: &AppHandle, title: &str, body: &str) {
    // Off the listener thread: the core emits `notify` while holding its state mutex,
    // and a slow WinRT call must not stall state updates behind it.
    let app = app.clone();
    let title = title.to_owned();
    let body = body.to_owned();
    let identifier = app.config().identifier.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let mut notification = notify_rust::Notification::new();
        notification.summary(&title).body(&body).app_id(&identifier);
        if let Err(error) = notification.show() {
            shell_log(&app, format!("Could not show the notification: {error}"));
        }
    });
}

#[cfg(not(windows))]
fn show_notification(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Registers this app's AppUserModelID under HKCU (name + icon) so Windows attributes
/// toasts — live and in the notification center — to Steam Auto Status. The key is left
/// in place on exit: historical toasts need it to keep their identity. Best effort: a
/// failure is logged and startup continues (without the registration Windows may show
/// no name/icon for the AUMID, or the toast send itself may fail).
#[cfg(windows)]
fn register_notification_identity(app: &AppHandle) {
    let identifier = app.config().identifier.clone();
    let display_name = app
        .config()
        .product_name
        .clone()
        .unwrap_or_else(|| "Steam Auto Status".to_string());

    // Process-level identity (taskbar grouping). Best effort: the toast path passes the
    // AUMID explicitly and does not depend on this call.
    let wide: Vec<u16> = identifier
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let hr = unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(wide.as_ptr())
    };
    if hr < 0 {
        shell_log(
            app,
            format!("Could not set the process AppUserModelID (0x{hr:08X})"),
        );
    }

    let register = || -> Result<(), String> {
        let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let icon_path = dir.join("notification-icon.png");
        std::fs::write(&icon_path, include_bytes!("../icons/128x128.png"))
            .map_err(|e| e.to_string())?;
        let icon_uri = icon_path.to_string_lossy().into_owned();

        let key = windows_registry::CURRENT_USER
            .create(format!(r"SOFTWARE\Classes\AppUserModelId\{identifier}"))
            .map_err(|e| e.to_string())?;
        key.set_string("DisplayName", &display_name)
            .map_err(|e| e.to_string())?;
        key.set_string("IconUri", &icon_uri)
            .map_err(|e| e.to_string())?;
        key.set_string("IconBackgroundColor", "0")
            .map_err(|e| e.to_string())
    };
    if let Err(error) = register() {
        shell_log(
            app,
            format!("Could not register the notification identity: {error}"),
        );
    }
}

#[cfg(not(windows))]
fn register_notification_identity(_app: &AppHandle) {}

/// Tray icon for a presence. The state is carried by the top-right dot of the mark:
/// green when online, slate when invisible. The PNGs are the small-size variants of the
/// logo (sources: `assets/icon-tray-online.svg` / `assets/icon-tray-invisible.svg`).
fn tray_state_icon(online: bool) -> Option<Image<'static>> {
    let bytes: &'static [u8] = if online {
        include_bytes!("../icons/tray/online.png")
    } else {
        include_bytes!("../icons/tray/invisible.png")
    };
    Image::from_bytes(bytes).ok()
}

fn dispatch_tray_update(app: &AppHandle, state: Value) {
    let Some(ui) = app.try_state::<TrayUi>() else {
        return;
    };
    let revision = ui.revision.fetch_add(1, Ordering::Relaxed) + 1;
    let handle = app.clone();
    // Queue work from timer threads to avoid blocking the core on native menu calls.
    // Dispatches made on the main thread run immediately and can overtake queued
    // updates, so only apply the latest revision.
    let _ = app.run_on_main_thread(move || {
        if handle.state::<TrayUi>().revision.load(Ordering::Relaxed) == revision {
            update_tray(&handle, &state);
        }
    });
}

fn update_tray(app: &AppHandle, state: &Value) {
    if let Some(tray) = app.tray_by_id("main") {
        if let Some(tooltip) = state.get("tooltip").and_then(|t| t.as_str()) {
            let _ = tray.set_tooltip(Some(tooltip));
        }
        // The client must be running for the presence to mean anything; without it the
        // tray stays grey even if the last sent state was Online.
        let online = state
            .get("steamRunning")
            .and_then(|r| r.as_bool())
            .unwrap_or(false)
            && state.get("persona").and_then(|p| p.as_str()) == Some("online");
        let changed = match app.try_state::<TrayUi>() {
            Some(ui) => {
                let mut last = ui.online.lock().unwrap();
                let changed = *last != Some(online);
                *last = Some(online);
                changed
            }
            None => true,
        };
        if changed {
            if let Some(icon) = tray_state_icon(online) {
                let _ = tray.set_icon(Some(icon));
            }
        }
    }

    let Some(ui) = app.try_state::<TrayUi>() else {
        return;
    };
    let language = tray_language(state);
    let mut menu = ui.menu.lock().unwrap();
    if menu.language != language {
        if let Some(tray) = app.tray_by_id("main") {
            if let Ok((new_menu, handles)) = build_tray_menu(app, state) {
                if tray.set_menu(Some(new_menu)).is_ok() {
                    *menu = handles;
                    return;
                }
            }
        }
    }

    let manual = ManualControls::deserialize(&state["manualControls"]).unwrap_or_default();
    let paused = state["paused"].as_bool().unwrap_or_default();
    let _ = menu.online.set_enabled(manual.can_set(Persona::Online));
    let _ = menu
        .invisible
        .set_enabled(manual.can_set(Persona::Invisible));
    let _ = menu.return_to_schedule.set_enabled(manual.can_return);
    let _ = menu
        .pause
        .set_text(TrayLabels::for_language(&menu.language).schedule_action(paused));
}

/// Applies a suspension state to the panel: WebView2 stops painting and the UI receives the
/// event that pauses its timers. The last value is kept so a resize does not touch the
/// controller on every `WM_SIZE`.
fn set_window_suspended(app: &AppHandle, suspended: bool) {
    let Some(state) = app.try_state::<WindowSuspension>() else {
        return;
    };
    {
        let mut last = state.0.lock().unwrap();
        if *last == Some(suspended) {
            return;
        }
        *last = Some(suspended);
    }

    // Tell the UI first: hiding the controller can make Chromium treat the page as hidden,
    // and the panel must pause its own timers before that happens.
    let _ = app.emit("window-suspended", suspended);
    if let Some(updates) = app.try_state::<updates::UpdateService>() {
        updates.set_window_visible(app, !suspended);
    }

    // WebView2 does not detect that its host window was minimized: without this the browser
    // keeps producing frames (and burning GPU/CPU) behind a minimized or hidden window.
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.with_webview(move |webview| unsafe {
            let _ = webview.controller().SetIsVisible(!suspended);
        });
    }
}

/// Reads the real window state and suspends the panel while it is minimized or hidden.
fn sync_window_suspension(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let suspended = window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true);
    set_window_suspended(app, suspended);
}

fn attach_window_events(window: &tauri::WebviewWindow) {
    let w = window.clone();
    window.on_window_event(move |event| match event {
        // Closing the window does NOT quit the app: it is destroyed to free WebView2.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if w.destroy().is_ok() {
                set_window_suspended(w.app_handle(), true);
            }
        }
        // Windows sends `WM_SIZE` when the window is minimized, restored or resized; that is
        // the moment to tell WebView2 whether it should keep painting.
        WindowEvent::Resized(_) => sync_window_suspension(w.app_handle()),
        _ => {}
    });
}

fn show_window(app: &AppHandle) {
    show_window_at(app, None);
}

fn show_window_at(app: &AppHandle, route: Option<&str>) {
    if let Some(w) = app.get_webview_window("main") {
        // Wake the panel before restoring the window: the controller is shown first, so the
        // first visible frame is already painted (no blank flash), and `show` alone would
        // leave a minimized window iconified.
        set_window_suspended(app, false);
        if let Some(route) = route {
            if let Err(error) = w.eval(format!("window.location.hash = {}", json!(route))) {
                shell_log(app, format!("Could not navigate the window: {error}"));
            }
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let url = route.map_or_else(
        || "index.html".into(),
        |route| format!("index.html#{route}"),
    );
    match WebviewWindowBuilder::new(app, "main", WebviewUrl::App(url.into()))
        .title("Steam Auto Status")
        .inner_size(1013.0, 691.0)
        .min_inner_size(720.0, 520.0)
        .center()
        .decorations(false)
        // Matches `shadow: true` in tauri.conf.json: keep rounded corners and the native
        // shadow when the window is recreated after being closed.
        .shadow(true)
        .visible(true)
        .build()
    {
        Ok(w) => {
            attach_window_events(&w);
            set_window_suspended(app, false);
        }
        Err(e) => shell_log(app, format!("Could not create the window: {e}")),
    }
}

// ---------------------------------------------------------------- commands exposed to the UI

#[tauri::command]
fn get_cached_state(core: tauri::State<'_, Arc<Core>>) -> Value {
    core.snapshot()
}

#[tauri::command]
async fn get_steam_profile() -> Option<steam_profile::SteamProfile> {
    tauri::async_runtime::spawn_blocking(steam_profile::read)
        .await
        .ok()
        .flatten()
}

/// Command bridge kept under its old name; the UI does not change.
#[tauri::command]
fn sidecar_command(
    core: tauri::State<'_, Arc<Core>>,
    method: String,
    params: Option<Value>,
) -> Result<(), String> {
    core.handle_command(&method, params.unwrap_or_else(|| json!({})))
}

#[tauri::command]
fn show_main_window(app: AppHandle) {
    show_window(&app);
}

/// true if the app was launched with --hidden (Windows auto-start)
#[tauri::command]
fn launch_hidden() -> bool {
    std::env::args().any(|a| a == "--hidden")
}

/// true while the panel is minimized or hidden (the UI pauses its timers then).
///
/// The tracked value wins over the raw window state: `show`/`unminimize` are queued on the
/// event loop, so a window command that was just issued may not be reflected by
/// `is_visible()` yet. Falling back to the real state covers the first call before any sync.
#[tauri::command]
fn window_suspended(app: AppHandle) -> bool {
    if let Some(state) = app.try_state::<WindowSuspension>() {
        if let Some(suspended) = *state.0.lock().unwrap() {
            return suspended;
        }
    }
    app.get_webview_window("main")
        .map(|window| {
            window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true)
        })
        .unwrap_or(false)
}

#[tauri::command]
fn set_autostart(
    app: AppHandle,
    core: tauri::State<'_, Arc<Core>>,
    enable: bool,
) -> Result<(), String> {
    let manager = app.autolaunch();
    let update_registration = |enabled| {
        if enabled {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(|e| e.to_string())
    };
    let result = core.set_start_with_windows(enable, || {
        #[cfg(windows)]
        let rollback = autostart_rollback(&app.package_info().name)?;
        #[cfg(not(windows))]
        let rollback = {
            let was_enabled = manager.is_enabled().map_err(|e| e.to_string())?;
            move || update_registration(was_enabled)
        };
        apply_autostart_registration(|| update_registration(enable), rollback)
    });
    if let Err(error) = &result {
        core.log(&format!("Could not change Windows autostart: {error}"));
    }
    result
}

fn apply_autostart_registration<R>(
    update: impl FnOnce() -> Result<(), String>,
    rollback: R,
) -> Result<R, String>
where
    R: FnOnce() -> Result<(), String>,
{
    match update() {
        Ok(()) => Ok(rollback),
        Err(error) => match rollback() {
            Ok(()) => Err(error),
            Err(rollback_error) => Err(format!(
                "{error}; could not restore the autostart registry values: {rollback_error}"
            )),
        },
    }
}

#[cfg(windows)]
const AUTOSTART_RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const AUTOSTART_APPROVED: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

#[cfg(windows)]
fn read_autostart_value(
    root: &windows_registry::Key,
    path: &str,
    name: &str,
) -> Result<Option<windows_registry::Value>, std::io::Error> {
    match root.open(path).and_then(|key| key.get_value(name)) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            let error = std::io::Error::from(error);
            if error.kind() == std::io::ErrorKind::NotFound {
                Ok(None)
            } else {
                Err(error)
            }
        }
    }
}

#[cfg(windows)]
fn autostart_rollback(name: &str) -> Result<impl FnOnce() -> Result<(), String> + '_, String> {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

    // The plugin can use either hive, and writes Run before StartupApproved.
    // Keep the actual values, including any disable set by Task Manager.
    let mut values = Vec::new();
    for root in [LOCAL_MACHINE, CURRENT_USER] {
        for path in [AUTOSTART_RUN, AUTOSTART_APPROVED] {
            let before = read_autostart_value(root, path, name).map_err(|e| e.to_string())?;
            values.push((root, path, before));
        }
    }

    Ok(move || {
        let mut errors = Vec::new();
        for (root, path, before) in values {
            let result = read_autostart_value(root, path, name).and_then(|current| {
                if current == before {
                    return Ok(());
                }
                match before {
                    Some(value) => root.create(path)?.set_value(name, &value),
                    None => root.options().write().open(path)?.remove_value(name),
                }
                .map_err(std::io::Error::from)
            });
            if let Err(error) = result {
                errors.push(format!("{path}: {error}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    })
}

/// True when the stored command launches exactly this executable: the path must appear
/// at the start of the command (optionally quoted) and be followed by the end of the
/// string, a closing quote or a space before `--hidden`. This rejects both stale
/// lookalikes (`steam-auto-status.exe.old`) and commands that merely pass the install
/// path as an argument to another program. An empty `exe_path` never matches, so the
/// caller falls back to re-registering.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn command_launches_exe(command: &str, exe_path: &str) -> bool {
    if exe_path.is_empty() {
        return false;
    }
    let command = command.to_lowercase();
    let exe_path = exe_path.to_lowercase();
    command.match_indices(&exe_path).any(|(start, matched)| {
        let before_ok = command[..start].chars().last().is_none_or(|c| c == '"');
        let after_ok = command[start + matched.len()..]
            .chars()
            .next()
            .is_none_or(|c| c == '"' || c == ' ');
        before_ok && after_ok
    })
}

/// Task Manager keeps its own enable/disable state in `StartupApproved\Run`: first
/// byte 0x02 = enabled, 0x03 = disabled (followed by a timestamp). Only an explicit
/// 0x03 counts as a user disable that reconciliation must respect.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn task_manager_disabled(approved: Option<&[u8]>) -> bool {
    approved.is_some_and(|bytes| bytes.first() == Some(&0x03))
}

/// Pure decision for startup reconciliation: the stored `Run` command is re-registered
/// when the user wants autostart but the entry is missing or points at another
/// executable (the NSIS uninstaller deletes the entry on upgrades, and a moved install
/// leaves a stale path). A stored command that already launches the current executable
/// is left untouched, and a disable applied in Task Manager is respected even when the
/// upgrade deleted the entry (`enable()` would also overwrite `StartupApproved`).
/// Only called from the release-only reconciliation; debug builds exercise it via tests.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn autostart_needs_reregister(
    want_enabled: bool,
    stored: Option<&str>,
    exe_path: &str,
    tm_disabled: bool,
) -> bool {
    if !want_enabled || tm_disabled {
        return false;
    }
    match stored {
        None => true,
        Some(command) => !command_launches_exe(command, exe_path),
    }
}

/// Current `Run` command for this app on Windows, if registered.
#[cfg(all(windows, not(debug_assertions)))]
fn stored_autostart_command(app_name: &str) -> Option<String> {
    let key = windows_registry::CURRENT_USER.open(AUTOSTART_RUN).ok()?;
    key.get_string(app_name).ok()
}

/// Task Manager approval bytes for this app on Windows, if present.
#[cfg(all(windows, not(debug_assertions)))]
fn stored_startup_approved(app_name: &str) -> Option<Vec<u8>> {
    let key = windows_registry::CURRENT_USER
        .open(AUTOSTART_APPROVED)
        .ok()?;
    let value = key.get_value(app_name).ok()?;
    Some(value.as_ref().to_owned())
}

/// Re-applies the saved autostart preference at startup (release builds only, so a
/// `tauri dev` launch never registers the debug executable): the NSIS upgrade flow
/// deletes the `Run` entry while the preference in config.json survives, so without
/// this the app would show autostart on yet never launch with Windows.
fn reconcile_autostart(app: &AppHandle, want_enabled: bool) {
    #[cfg(not(debug_assertions))]
    {
        let exe_path = std::env::current_exe()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        #[cfg(windows)]
        let (stored, approved) = {
            let app_name = app
                .config()
                .product_name
                .clone()
                .unwrap_or_else(|| app.package_info().name.clone());
            (
                stored_autostart_command(&app_name),
                stored_startup_approved(&app_name),
            )
        };
        #[cfg(not(windows))]
        let (stored, approved): (Option<String>, Option<Vec<u8>>) = (None, None);
        let tm_disabled = task_manager_disabled(approved.as_deref());
        if autostart_needs_reregister(want_enabled, stored.as_deref(), &exe_path, tm_disabled) {
            match app.autolaunch().enable() {
                Ok(()) => shell_log(
                    app,
                    "Re-registered the Windows autostart entry (missing or outdated)".into(),
                ),
                Err(error) => shell_log(
                    app,
                    format!("Could not re-register the Windows autostart entry: {error}"),
                ),
            }
        }
    }
    #[cfg(debug_assertions)]
    let _ = (app, want_enabled);
}

/// Opens the app data folder (config, logs) in the system file manager.
#[tauri::command]
fn open_data_folder(app: AppHandle) -> Result<(), String> {
    let dir = data_dir(&app);
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Opens the Steam client (or focuses it if it is already running).
///
/// `steam://open/main` goes through the registered protocol handler; the app itself never
/// signs in. `ShellExecuteW` dispatches the URL with no `cmd` wrapper and no console flash.
#[tauri::command]
fn open_steam() -> Result<(), String> {
    steam::open_main()
}

/// Opens an external link with the default browser (http/https only).
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Only http/https links are allowed".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Copies text to the system clipboard (settings › copy diagnostics).
#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    core::request_quit();
    app.exit(0);
}

// ---------------------------------------------------------------- tray

/// Builds the tray menu for a language, with the given check states. Returns the menu plus
/// the handles that later state events need to refresh.
fn tray_language(state: &Value) -> &str {
    state["config"]["language"].as_str().unwrap_or("es")
}

fn build_tray_menu(
    app: &AppHandle,
    state: &Value,
) -> tauri::Result<(Menu<tauri::Wry>, TrayMenuHandles)> {
    let language = tray_language(state);
    let labels = TrayLabels::for_language(language);
    let manual = ManualControls::deserialize(&state["manualControls"]).unwrap_or_default();
    let paused = state["paused"].as_bool().unwrap_or_default();

    let home = MenuItem::with_id(app, "home", labels.home, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", labels.settings, true, None::<&str>)?;
    let navigation_separator = PredefinedMenuItem::separator(app)?;
    let online = MenuItem::with_id(
        app,
        "online",
        labels.online,
        manual.can_set(Persona::Online),
        None::<&str>,
    )?;
    let invisible = MenuItem::with_id(
        app,
        "invisible",
        labels.invisible,
        manual.can_set(Persona::Invisible),
        None::<&str>,
    )?;
    let return_to_schedule = MenuItem::with_id(
        app,
        "return-to-schedule",
        labels.return_to_schedule,
        manual.can_return,
        None::<&str>,
    )?;
    let pause = MenuItem::with_id(
        app,
        "pause",
        labels.schedule_action(paused),
        true,
        None::<&str>,
    )?;
    let quit_separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &home,
            &settings,
            &navigation_separator,
            &online,
            &invisible,
            &return_to_schedule,
            &pause,
            &quit_separator,
            &quit,
        ],
    )?;
    Ok((
        menu,
        TrayMenuHandles {
            language: language.to_string(),
            online,
            invisible,
            return_to_schedule,
            pause,
        },
    ))
}

fn with_core<F: FnOnce(&Core)>(app: &AppHandle, action: F) {
    if let Some(core) = app.try_state::<Arc<Core>>() {
        action(&core);
    }
}

fn set_tray_presence(app: &AppHandle, persona: Option<Persona>) {
    with_core(app, |core| {
        if let Err(error) = core.handle_command("setManualPresence", json!({ "state": persona })) {
            core.log(&format!(
                "Could not change manual presence from the tray: {error}"
            ));
        }
    });
}

fn build_tray(app: &AppHandle, state: &Value) -> tauri::Result<()> {
    let (menu, handles) = build_tray_menu(app, state)?;

    app.manage(TrayUi {
        menu: Mutex::new(handles),
        revision: AtomicU64::new(0),
        online: Mutex::new(Some(false)),
    });

    // Start with the "invisible" tray icon: it is the presence until the core reports
    // otherwise, so the tray never shows a stale state on launch.
    let icon = match tray_state_icon(false) {
        Some(icon) => icon,
        None => app
            .default_window_icon()
            .cloned()
            .ok_or_else(|| tauri::Error::AssetNotFound("default icon not available".into()))?,
    };

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("Steam Auto Status")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "home" => show_window_at(app, Some("/")),
            "settings" => show_window_at(app, Some("/settings")),
            "online" => set_tray_presence(app, Some(Persona::Online)),
            "invisible" => set_tray_presence(app, Some(Persona::Invisible)),
            "return-to-schedule" => set_tray_presence(app, None),
            "pause" => with_core(app, |core| {
                let paused_now = core
                    .snapshot()
                    .get("paused")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let method = if paused_now { "resume" } else { "pause" };
                let _ = core.handle_command(method, json!({}));
            }),
            "quit" => {
                core::request_quit();
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

// ---------------------------------------------------------------- main

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_cached_state,
            get_steam_profile,
            sidecar_command,
            show_main_window,
            launch_hidden,
            window_suspended,
            set_autostart,
            open_data_folder,
            open_steam,
            open_url,
            copy_text,
            updates::get_update_state,
            updates::check_for_updates,
            updates::dismiss_update,
            updates::install_update,
            quit_app
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            // Tracks whether the panel is currently suspended (see `window-suspended`).
            app.manage(WindowSuspension::default());

            // One side-effect listener for the events the core emits: it updates the tray
            // icon/menu and shows Windows notifications. The panel listens to the same
            // `sidecar-message` event for its own state.
            let listener_handle = handle.clone();
            let _ = app.listen("sidecar-message", move |event| {
                if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
                    handle_core_message(&listener_handle, &value);
                }
            });

            let core = Core::new(handle.clone(), data_dir(&handle));
            app.manage(core.clone());
            let initial_state = core.snapshot();
            // An upgrade may have deleted the Run entry while the preference survived.
            let want_autostart = initial_state
                .get("config")
                .and_then(|c| c.get("startWithWindows"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            reconcile_autostart(&handle, want_autostart);

            build_tray(&handle, &initial_state)?;
            // Before the core starts emitting events (and thus notifications), register
            // the AUMID Windows uses to attribute our toasts.
            register_notification_identity(&handle);
            core.start();
            app.manage(updates::UpdateService::new(&handle));

            if let Some(window) = app.get_webview_window("main") {
                attach_window_events(&window);
            }

            // The panel starts hidden (normal launch shows it from the UI; `--hidden` keeps
            // it in the tray): suspend it right away so WebView2 does not paint behind a
            // hidden window, then `show_window` resumes it.
            sync_window_suspension(&handle);
            updates::UpdateService::start(handle);

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application")
        .run(|app, event| {
            if let RunEvent::ExitRequested { api, code, .. } = &event {
                if code.is_none() && !core::is_quitting() {
                    api.prevent_exit();
                }
            }
            let _ = app;
        });
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{
        apply_autostart_registration, autostart_needs_reregister, command_launches_exe,
        task_manager_disabled,
    };

    const CURRENT: &str = r"C:\Users\Juanky\AppData\Local\Steam Auto Status\steam-auto-status.exe";

    #[test]
    fn autostart_rolls_back_a_partial_registry_write() {
        let run = Cell::new(None);
        let before = run.get();
        let result = apply_autostart_registration(
            || {
                run.set(Some(CURRENT));
                Err("Could not write StartupApproved".into())
            },
            || {
                run.set(before);
                Ok(())
            },
        );

        assert_eq!(
            result.err().as_deref(),
            Some("Could not write StartupApproved")
        );
        assert_eq!(run.get(), None);
    }

    #[test]
    fn autostart_reregisters_when_missing() {
        assert!(autostart_needs_reregister(true, None, CURRENT, false));
    }

    #[test]
    fn autostart_keeps_entry_pointing_at_current_exe() {
        let stored = format!("{CURRENT} --hidden");
        assert!(!autostart_needs_reregister(
            true,
            Some(&stored),
            CURRENT,
            false
        ));
        let quoted = format!("\"{CURRENT}\" --hidden");
        assert!(!autostart_needs_reregister(
            true,
            Some(&quoted),
            CURRENT,
            false
        ));
        let bare = CURRENT.to_string();
        assert!(!autostart_needs_reregister(
            true,
            Some(&bare),
            CURRENT,
            false
        ));
        let other_case = format!("{} --hidden", CURRENT.to_uppercase());
        assert!(!autostart_needs_reregister(
            true,
            Some(&other_case),
            CURRENT,
            false
        ));
    }

    #[test]
    fn autostart_reregisters_when_entry_points_elsewhere() {
        let stale = r"C:\Old Folder\steam-auto-status.exe --hidden";
        assert!(autostart_needs_reregister(
            true,
            Some(stale),
            CURRENT,
            false
        ));
    }

    #[test]
    fn autostart_rejects_lookalike_paths() {
        // Same path with a suffix is a different executable.
        let renamed = format!("{CURRENT}.old --hidden");
        assert!(autostart_needs_reregister(
            true,
            Some(&renamed),
            CURRENT,
            false
        ));
        // The install path passed as an argument to another program does not count.
        let wrapper = format!(r"C:\Tools\launcher.exe {CURRENT} --hidden");
        assert!(autostart_needs_reregister(
            true,
            Some(&wrapper),
            CURRENT,
            false
        ));
        assert!(!command_launches_exe(&renamed, CURRENT));
        assert!(!command_launches_exe(&wrapper, CURRENT));
        assert!(command_launches_exe(
            &format!("\"{CURRENT}\" --hidden"),
            CURRENT
        ));
        // An unknown current path falls back to re-registering.
        assert!(!command_launches_exe(CURRENT, ""));
        assert!(autostart_needs_reregister(true, Some(CURRENT), "", false));
    }

    #[test]
    fn autostart_never_reregisters_when_preference_is_off() {
        assert!(!autostart_needs_reregister(false, None, CURRENT, false));
        assert!(!autostart_needs_reregister(
            false,
            Some(r"C:\Old Folder\steam-auto-status.exe --hidden"),
            CURRENT,
            false
        ));
    }

    #[test]
    fn autostart_respects_task_manager_disable() {
        assert!(task_manager_disabled(Some(&[
            0x03, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ])));
        assert!(!task_manager_disabled(Some(&[
            0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ])));
        assert!(!task_manager_disabled(None));
        assert!(!task_manager_disabled(Some(&[])));
        // Even with the entry deleted by an upgrade, a Task Manager disable wins.
        assert!(!autostart_needs_reregister(true, None, CURRENT, true));
        assert!(!autostart_needs_reregister(
            true,
            Some(r"C:\Old Folder\steam-auto-status.exe --hidden"),
            CURRENT,
            true
        ));
    }
}
