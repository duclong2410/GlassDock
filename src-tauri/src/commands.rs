//! Hardened Tauri command surface for Lucent Safe Edition.
//! Every command validates window origin (`require_window`), local path safety (`is_safe_local_path`),
//! payload bounds, and uses allowlisted OS invocations only.

use std::collections::HashSet;
use std::path::Path;

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use windows::Win32::Foundation::HWND;

use crate::AppState;
use crate::storage::db::Todo;
use crate::storage::settings::Settings;
use crate::win32::app_search::{self, AppHit, PathHit};
use crate::win32::apps_enum::{self, AppEntry};
use crate::win32::audio::{self, AppAudio, AudioState};
use crate::win32::brightness::{self, Display};
use crate::win32::media_smtc::{self, MediaCommand, MediaState};
use crate::win32::taskbar::{self, TaskbarMode};
use crate::win32::telemetry;
use crate::win32::tray_icons::{self, TrayIcon};
use crate::win32::wallpaper::{self, WallpaperInfo};
use crate::win32::window_manager::{self, DockLayout, HitRect};
use crate::win32::{is_safe_local_path, window_anim};

/// Program paths explicitly selected by the user via the native Windows FileOpenDialog (`pick_program`),
/// native OS drag-and-drop onto a dock window, or recently unpinned from the dock (bounded LRU-style cap).
static USER_PICKED_PATHS: Lazy<Mutex<HashSet<String>>> = Lazy::new(|| Mutex::new(HashSet::new()));
const MAX_USER_PICKED_PATHS: usize = 64;

fn remember_user_path(raw: &str) {
    let key = raw.to_ascii_lowercase();
    let mut set = USER_PICKED_PATHS.lock();
    if set.len() >= MAX_USER_PICKED_PATHS && !set.contains(&key) {
        if let Some(evict) = set.iter().next().cloned() {
            set.remove(&evict);
        }
    }
    set.insert(key);
}

pub fn record_user_dropped_paths(paths: &[std::path::PathBuf]) {
    for p in paths.iter().take(16) {
        let Some(raw) = p.to_str() else { continue };
        if !is_safe_local_path(raw) {
            continue;
        }
        let lower = raw.to_ascii_lowercase();
        if !(lower.ends_with(".exe") || lower.ends_with(".lnk")) || has_disallowed_ext(raw) || !p.is_file() {
            continue;
        }
        if lower.ends_with(".lnk") {
            match apps_enum::inspect_shortcut_target(raw) {
                apps_enum::ShortcutCheck::LocalTarget(resolved) => {
                    if !is_safe_local_path(&resolved) || has_disallowed_ext(&resolved) {
                        continue;
                    }
                }
                apps_enum::ShortcutCheck::PackagedOrAdvertised => {}
                apps_enum::ShortcutCheck::Unsafe => continue,
            }
        }
        remember_user_path(raw);
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Enforce window-level IPC authorization (`"dock-*"` matches pattern `"dock-*"`).
pub fn is_window_allowed(label: &str, allowed: &[&str]) -> bool {
    allowed.iter().any(|pat| {
        if let Some(prefix) = pat.strip_suffix('*') {
            label.starts_with(prefix)
        } else {
            label == *pat
        }
    })
}

fn require_window(window: &WebviewWindow, allowed: &[&str]) -> Result<(), String> {
    let label = window.label();
    if is_window_allowed(label, allowed) {
        Ok(())
    } else {
        Err(format!("window '{label}' is not authorized for this command"))
    }
}

const INTERACTIVE_WINDOWS: &[&str] = &["dock", "dock-*", "picker", "settings", "setup", "mini-player"];
const DOCK_OR_SETTINGS: &[&str] = &["dock", "dock-*", "settings"];
const DOCK_ONLY: &[&str] = &["dock", "dock-*"];
const DOCK_SETTINGS_SETUP: &[&str] = &["dock", "dock-*", "settings", "setup"];
const OVERLAY_WINDOWS: &[&str] = &["dock", "dock-*", "toast"];
const ALL_WINDOWS: &[&str] = &["dock", "dock-*", "picker", "settings", "setup", "mini-player", "toast"];

// ---------------------------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------------------------

#[tauri::command]
pub fn get_settings(window: WebviewWindow, state: State<'_, AppState>) -> Result<Settings, String> {
    require_window(&window, ALL_WINDOWS)?;
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub fn update_settings(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: Settings,
) -> Result<Settings, String> {
    require_window(&window, DOCK_SETTINGS_SETUP)?;
    settings.sanitize();
    let previous = state.settings.read().clone();
    settings.save(&state.db)?;
    *state.settings.write() = settings.clone();
    crate::diagnostics::settings_saved(&previous, &settings);

    if previous.taskbar_mode != settings.taskbar_mode {
        taskbar::apply(TaskbarMode::parse(&settings.taskbar_mode));
    }
    if previous.position != settings.position
        || previous.size != settings.size
        || previous.monitor != settings.monitor
        || previous.dock_all_monitors != settings.dock_all_monitors
        || previous.dock_offset != settings.dock_offset
        || previous.full_width != settings.full_width
        || previous.reserves_space() != settings.reserves_space()
    {
        window_manager::relayout_and_broadcast(&app);
    }
    if previous.search_hotkey != settings.search_hotkey {
        crate::win32::sentinel::set_search_hotkey(settings.search_hotkey);
    }
    if previous.launch_at_login != settings.launch_at_login {
        let build_output = std::env::current_exe()
            .map(|p| {
                p.components()
                    .any(|c| c.as_os_str().eq_ignore_ascii_case("target") || c.as_os_str().eq_ignore_ascii_case("debug"))
            })
            .unwrap_or(true);
        if !build_output || !settings.launch_at_login {
            crate::win32::set_launch_at_login(settings.launch_at_login)?;
        }
    }
    if previous.theme != settings.theme {
        crate::app_icon::apply(&app);
    }
    if previous.language != settings.language {
        crate::refresh_tray_language(&app, &settings.language);
    }
    window_anim::set_config(
        settings.window_animation_enabled,
        &settings.window_animation_style,
        &settings.window_animation_speed,
    );
    crate::win32::os::set_eco_setting(settings.eco_mode);
    app.emit("settings:changed", &settings).map_err(|e| e.to_string())?;
    Ok(settings)
}

// ---------------------------------------------------------------------------------------------
// Dock geometry, windows & static wallpaper refraction
// ---------------------------------------------------------------------------------------------

#[tauri::command]
pub fn get_dock_layout(window: WebviewWindow, app: AppHandle) -> Result<DockLayout, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    window_manager::layout_windows(&app).ok_or_else(|| "no monitor available".to_string())
}

#[tauri::command]
pub fn set_hit_regions(window: WebviewWindow, rects: Vec<HitRect>, capture_all: bool, hold: bool, css_width: f64) -> Result<(), String> {
    require_window(&window, ALL_WINDOWS)?;
    let bounded = rects.into_iter().take(256).collect();
    window_manager::set_hit_regions(window, bounded, capture_all, hold, css_width);
    Ok(())
}

#[tauri::command]
pub fn search_hotkey_status(window: WebviewWindow) -> Result<&'static str, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    Ok(crate::win32::sentinel::search_hotkey_status())
}

#[tauri::command]
pub fn overlay_ready(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require_window(&window, OVERLAY_WINDOWS)?;
    let label = window.label().to_string();
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        window_manager::mark_overlay_ready(&h, &label);
        // Apply persisted taskbar mode strictly AFTER dock reports ready AND guardian is alive.
        if label == "dock" && window_manager::first_dock_report() {
            let mode = h.state::<AppState>().settings.read().taskbar_mode.clone();
            taskbar::apply(TaskbarMode::parse(&mode));
        }
    });
    Ok(())
}

#[tauri::command]
pub fn snap_dock_to_cursor(window: WebviewWindow, app: AppHandle) -> Result<String, String> {
    require_window(&window, DOCK_ONLY)?;
    window_manager::snap_to_cursor(&app)
        .map(|edge| edge.as_str().to_string())
        .ok_or_else(|| "cursor is not over a monitor".to_string())
}

#[tauri::command]
pub fn set_dock_position(window: WebviewWindow, app: AppHandle, state: State<'_, AppState>, position: String) -> Result<(), String> {
    require_window(&window, DOCK_OR_SETTINGS)?;
    if !["top", "bottom", "left", "right"].contains(&position.as_str()) {
        return Err(format!("invalid dock position '{position}'"));
    }
    let settings = {
        let mut settings = state.settings.write();
        settings.position = position;
        settings.save(&state.db)?;
        settings.clone()
    };
    window_manager::relayout_and_broadcast(&app);
    app.emit("settings:changed", &settings).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_taskbar_mode(window: WebviewWindow, app: AppHandle, state: State<'_, AppState>, mode: String) -> Result<(), String> {
    require_window(&window, DOCK_SETTINGS_SETUP)?;
    let normalized = match mode.as_str() {
        "native" | "auto_hide" | "completely_hidden" => mode,
        _ => return Err(format!("invalid taskbar mode '{mode}'")),
    };
    let parsed = TaskbarMode::parse(&normalized);
    taskbar::apply(parsed);
    let actual = if parsed != TaskbarMode::Native && (!window_manager::dock_reported() || !crate::win32::guardian::is_alive()) {
        "native".to_string()
    } else {
        normalized
    };
    let settings = {
        let mut settings = state.settings.write();
        settings.taskbar_mode = actual;
        settings.save(&state.db)?;
        settings.clone()
    };
    app.emit("settings:changed", &settings).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn restore_taskbar_and_quit(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    require_window(&window, DOCK_OR_SETTINGS)?;
    crate::restore_and_quit(&app, "Restore taskbar and quit (dock menu / tray)");
    Ok(())
}

#[tauri::command]
pub async fn open_window(window: WebviewWindow, app: AppHandle, label: String, tab: Option<String>) -> Result<(), String> {
    require_window(&window, ALL_WINDOWS)?;
    window_manager::open_modal(&app, &label, tab.as_deref())
}

#[tauri::command]
pub async fn close_window(window: WebviewWindow, app: AppHandle, label: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    window_manager::close_modal(&app, &label)
}

#[tauri::command]
pub async fn push_toast(window: WebviewWindow, app: AppHandle, spec: serde_json::Value) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    window_manager::push_toast(&app, spec);
    Ok(())
}

#[tauri::command]
pub fn toast_take_pending(window: WebviewWindow) -> Result<Vec<serde_json::Value>, String> {
    require_window(&window, &["toast"])?;
    Ok(window_manager::toast_take_pending())
}

#[tauri::command]
pub fn set_telemetry_demand(window: WebviewWindow, wanted: bool) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    telemetry::set_demand(window.label(), wanted);
    Ok(())
}

#[tauri::command]
pub async fn toast_idle(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    require_window(&window, &["toast"])?;
    window_manager::toast_idle(&app);
    Ok(())
}

#[tauri::command]
pub async fn get_wallpaper_info(window: WebviewWindow) -> Result<WallpaperInfo, String> {
    require_window(&window, DOCK_ONLY)?;
    Ok(wallpaper::info(&window))
}

#[tauri::command]
pub async fn get_wallpaper_image(window: WebviewWindow) -> Result<tauri::ipc::Response, String> {
    require_window(&window, DOCK_ONLY)?;
    let bytes = blocking(wallpaper::image_bytes).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub fn user_display_name(window: WebviewWindow) -> Result<String, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let ok = unsafe { GetUserNameExW(NameDisplay, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len) };
    if ok && len > 0 {
        return Ok(String::from_utf16_lossy(&buf[..len as usize]));
    }
    Ok(std::env::var("USERNAME").unwrap_or_default())
}

// ---------------------------------------------------------------------------------------------
// Apps & Safe Path Launch Hardening (SEC-01 / SEC-06 / SEC-15 / SEC-22)
// ---------------------------------------------------------------------------------------------

const DISALLOWED_TARGET_EXTS: &[&str] = &[
    "url", "bat", "cmd", "ps1", "psm1", "psd1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "py", "pyw",
    "msi", "msp", "reg", "scr", "cpl", "msc", "pif", "jar", "chm", "hta", "com", "inf", "scf", "sct",
    "iso", "vhd", "vhdx", "diagcab", "application", "appref-ms", "docm", "xlsm", "pptm",
];

fn has_disallowed_ext(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    DISALLOWED_TARGET_EXTS.contains(&lower.as_str())
}

fn is_valid_aumid(aumid: &str) -> bool {
    !aumid.is_empty()
        && aumid.chars().count() <= 500
        && !aumid.starts_with('\\')
        && !aumid.contains("..")
        && !aumid.contains('/')
        && !aumid.chars().any(|c| c.is_control())
}

fn is_user_picked(path: &str) -> bool {
    USER_PICKED_PATHS.lock().contains(&path.to_ascii_lowercase())
}

fn is_pinned_or_picked(path: &str) -> bool {
    let pinned = apps_enum::pins().into_iter().any(|p| p.target.eq_ignore_ascii_case(path));
    if pinned {
        return true;
    }
    is_user_picked(path) || apps_enum::is_in_pinned_dir(path)
}

fn is_running_dock_app(path: &str) -> bool {
    apps_enum::list_apps().into_iter().any(|a| {
        a.launch_path.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(path))
            || a.exe_path.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(path))
            || (path.starts_with(app_search::APPS_FOLDER_PREFIX) && a.icon_key.eq_ignore_ascii_case(path))
    })
}

fn check_target_with_shortcut(
    path: &str,
    indexed: impl Fn(&str) -> bool,
    web_app: impl Fn(&str) -> bool,
    pinned_or_picked: impl Fn(&str) -> bool,
    running: impl Fn(&str) -> bool,
    shortcut_check: impl Fn(&str) -> apps_enum::ShortcutCheck,
) -> Result<(), String> {
    if path.is_empty() || path.chars().count() > 520 || path.chars().any(|c| c.is_control()) {
        return Err("invalid application target".into());
    }
    if let Some(aumid) = path.strip_prefix(app_search::APPS_FOLDER_PREFIX) {
        if !is_valid_aumid(aumid) {
            return Err("invalid packaged app id".into());
        }
        if !(indexed(path) || web_app(aumid) || pinned_or_picked(path) || running(path)) {
            return Err("this app is not in the verified app list".into());
        }
        return Ok(());
    }
    if !is_safe_local_path(path) {
        return Err("remote, UNC, or unsafe device paths are forbidden".into());
    }
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".exe") || lower.ends_with(".lnk")) || has_disallowed_ext(path) {
        return Err("only local .exe or .lnk programs can be launched".into());
    }
    if !Path::new(path).is_file() {
        return Err("target program does not exist on local disk".into());
    }
    if !(indexed(path) || pinned_or_picked(path) || running(path)) {
        return Err("target program is not indexed, pinned, or user-picked".into());
    }
    if lower.ends_with(".lnk") {
        match shortcut_check(path) {
            apps_enum::ShortcutCheck::LocalTarget(resolved) => {
                if !is_safe_local_path(&resolved) || has_disallowed_ext(&resolved) {
                    return Err("shortcut points to an unsafe or non-local target".into());
                }
            }
            apps_enum::ShortcutCheck::PackagedOrAdvertised => {}
            apps_enum::ShortcutCheck::Unsafe => {
                return Err("shortcut target is invalid or points off-machine".into());
            }
        }
    }
    Ok(())
}

fn check_target_inner(
    path: &str,
    indexed: impl Fn(&str) -> bool,
    web_app: impl Fn(&str) -> bool,
    pinned_or_picked: impl Fn(&str) -> bool,
    running: impl Fn(&str) -> bool,
) -> Result<(), String> {
    check_target_with_shortcut(path, indexed, web_app, pinned_or_picked, running, apps_enum::inspect_shortcut_target)
}

fn check_target(path: &str) -> Result<(), String> {
    check_target_inner(
        path,
        app_search::is_indexed,
        apps_enum::web_app_in_start,
        is_pinned_or_picked,
        is_running_dock_app,
    )
}

#[tauri::command]
pub async fn list_apps(app: AppHandle, window: WebviewWindow) -> Result<Vec<AppEntry>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let only_monitor = app.state::<AppState>().settings.read().apps_scope == "monitor";
    let dock_window = if window_manager::is_dock_label(window.label()) {
        Some(window)
    } else {
        app.get_webview_window("dock")
    };
    let dock = if only_monitor {
        dock_window.and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize)
    } else {
        None
    };
    blocking(move || {
        let mut apps = apps_enum::list_apps();
        if let Some(dock) = dock {
            use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
            let on = |h: isize| unsafe { MonitorFromWindow(HWND(h as *mut core::ffi::c_void), MONITOR_DEFAULTTONEAREST) };
            let target = on(dock);
            for a in apps.iter_mut() {
                a.windows.retain(|w| on(w.hwnd as isize) == target);
                a.is_active = a.windows.iter().any(|w| w.is_active);
            }
            apps.retain(|a| a.pinned_path.is_some() || !a.windows.is_empty());
        }
        Ok(apps)
    })
    .await
}

fn save_pins(app: &AppHandle, state: &AppState, pins: Vec<apps_enum::Pin>) -> Result<(), String> {
    let json = serde_json::to_string(&pins).map_err(|e| e.to_string())?;
    state.db.kv_set("pinned_apps", &json).map_err(|e| e.to_string())?;
    apps_enum::set_pins(pins);
    let _ = window_manager::emit_to_docks(app, "pins:changed", ());
    Ok(())
}

fn is_valid_hwnd_icon_key(key: &str) -> bool {
    key.strip_prefix("hwnd:")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

#[tauri::command]
pub async fn pin_app(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    target: String,
    name: String,
    icon_key: String,
) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    if target.chars().count() > 520 || icon_key.chars().count() > 520 || name.chars().count() > 160 {
        return Err("pin metadata exceeds maximum length".into());
    }
    if !icon_key.is_empty()
        && !icon_key.starts_with(app_search::APPS_FOLDER_PREFIX)
        && !is_valid_hwnd_icon_key(&icon_key)
        && !is_safe_local_path(&icon_key)
    {
        return Err("icon key must be a safe local path".into());
    }
    let verify_target = target.clone();
    blocking(move || {
        check_target_inner(
            &verify_target,
            app_search::is_indexed,
            apps_enum::web_app_in_start,
            |p| is_user_picked(p) || apps_enum::is_in_pinned_dir(p),
            is_running_dock_app,
        )
    })
    .await?;
    let lookup = target.clone();
    let exe = blocking(move || Ok(apps_enum::target_exe(&lookup))).await?;
    let mut pins = apps_enum::pins();
    if pins.len() >= 128 {
        return Err("maximum number of pinned apps reached".into());
    }
    let same = |p: &apps_enum::Pin| {
        p.target.eq_ignore_ascii_case(&target)
            || matches!((&p.exe, &exe), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b))
    };
    if !pins.iter().any(same) {
        pins.push(apps_enum::Pin {
            target,
            name: name.chars().filter(|c| !c.is_control()).take(120).collect(),
            icon_key,
            exe,
        });
    }
    save_pins(&app, &state, pins)
}

#[tauri::command]
pub async fn pin_paths(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<usize, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let mut added = 0;
    for path in paths.into_iter().take(16) {
        if !is_safe_local_path(&path) {
            continue;
        }
        let p = Path::new(&path);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !(ext == "exe" || ext == "lnk") || !p.is_file() {
            continue;
        }
        if ext == "lnk" {
            match apps_enum::inspect_shortcut_target(&path) {
                apps_enum::ShortcutCheck::LocalTarget(resolved) => {
                    if !is_safe_local_path(&resolved) || has_disallowed_ext(&resolved) {
                        continue;
                    }
                }
                apps_enum::ShortcutCheck::PackagedOrAdvertised => {}
                apps_enum::ShortcutCheck::Unsafe => continue,
            }
        }
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("App").to_string();
        if pin_app(window.clone(), app.clone(), state.clone(), path.clone(), name, path).await.is_ok() {
            added += 1;
        }
    }
    if added == 0 {
        Err("not a safe local program (.exe or .lnk)".into())
    } else {
        Ok(added)
    }
}

#[tauri::command]
pub async fn pick_program(window: WebviewWindow) -> Result<Option<String>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let picked = blocking(crate::win32::file_drag::pick_program).await?;
    if let Some(ref path) = picked {
        if !is_safe_local_path(path) || has_disallowed_ext(path) {
            return Err("selected path is on a network share or is not allowed".into());
        }
        remember_user_path(path);
    }
    Ok(picked)
}

#[tauri::command]
pub fn unpin_app(window: WebviewWindow, app: AppHandle, state: State<'_, AppState>, target: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let mut pins = apps_enum::pins();
    if pins.iter().any(|p| p.target.eq_ignore_ascii_case(&target)) {
        if target.starts_with(app_search::APPS_FOLDER_PREFIX) || is_safe_local_path(&target) {
            remember_user_path(&target);
        }
    }
    pins.retain(|p| !p.target.eq_ignore_ascii_case(&target));
    save_pins(&app, &state, pins)
}

#[tauri::command]
pub async fn get_app_icon(window: WebviewWindow, key: String) -> Result<Option<String>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || Ok(apps_enum::icon_data_url(&key))).await
}

#[tauri::command]
pub fn activate_window(window: WebviewWindow, hwnd: i64, icon: Option<[i32; 4]>) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    apps_enum::activate_window(hwnd, icon)
}

#[tauri::command]
pub fn set_dock_icon_rects(
    window: WebviewWindow,
    rects: Vec<(i64, [i32; 4])>,
    fallback: Option<[i32; 4]>,
) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    let valid = rects
        .into_iter()
        .take(64)
        .filter_map(|(h, r)| window_anim::validate_icon_rect(r).map(|rect| (h as isize, rect)));
    let fb = fallback.and_then(window_anim::validate_icon_rect);
    window_anim::set_icon_rects(valid, fb);
    Ok(())
}

#[tauri::command]
pub async fn launch_app(window: WebviewWindow, path: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || {
        check_target(&path)?;
        apps_enum::launch(&path)
    })
    .await
}

#[tauri::command]
pub async fn open_files_with(window: WebviewWindow, path: String, files: Vec<String>) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    blocking(move || {
        check_target(&path)?;
        if files.is_empty() || files.len() > 32 {
            return Err("drop between 1 and 32 local files".into());
        }
        for f in &files {
            if !is_safe_local_path(f) || !Path::new(f).exists() {
                return Err("only existing safe local files can be opened".into());
            }
        }
        apps_enum::open_files_with(&path, files)
    })
    .await
}

#[tauri::command]
pub async fn launch_new_window(window: WebviewWindow, path: String) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    blocking(move || {
        check_target(&path)?;
        apps_enum::launch_new_window(&path)
    })
    .await
}

const ALLOWED_LOCAL_URIS: &[&str] = &[
    "outlookcal:",
    "ms-clock:",
    "ms-settings:",
    "ms-settings:network-wifi",
    "ms-settings:network-ethernet",
    "ms-settings:bluetooth",
    "ms-settings:sound",
    "ms-settings:display",
    "ms-settings:batterysaver",
    "ms-settings:powersleep",
    "ms-settings:storagesense",
    "ms-settings:dateandtime",
    "ms-settings:regionlanguage",
    "ms-settings:windowsupdate",
    "ms-settings:personalization-taskbar",
    "ms-settings:privacy-microphone",
    "ms-settings:privacy-location",
    "ms-settings:appsfeatures",
    "ms-settings:yourinfo",
    "ms-settings:about",
];

fn validate_open_target(target: &str) -> Result<(&'static str, Option<&'static str>), String> {
    let explorer = "explorer.exe";
    match target {
        "downloads" => Ok((explorer, Some("shell:Downloads"))),
        "screenshots" => Ok((explorer, Some("shell:Screenshots"))),
        "recent" => Ok((explorer, Some("shell:Recent"))),
        "recycle-bin" => Ok((explorer, Some("shell:RecycleBinFolder"))),
        "documents" => Ok((explorer, Some("shell:Personal"))),
        "desktop" => Ok((explorer, Some("shell:Desktop"))),
        "calendar-app" => Ok(("outlookcal:", None)),
        t if ALLOWED_LOCAL_URIS.contains(&t) => {
            let static_uri = *ALLOWED_LOCAL_URIS.iter().find(|&&u| u == t).unwrap();
            Ok((static_uri, None))
        }
        _ => Err(format!("target '{target}' is not allowed in offline Safe Edition")),
    }
}

#[tauri::command]
pub fn open_target(window: WebviewWindow, target: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let (file, arg) = validate_open_target(&target)?;
    if file == "explorer.exe" {
        let exe = apps_enum::windows_exe("explorer.exe");
        apps_enum::shell_open(&exe, arg)
    } else {
        apps_enum::shell_open(file, arg)
    }
}

#[tauri::command]
pub async fn search_installed_apps(window: WebviewWindow, query: String) -> Result<Vec<AppHit>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let q: String = query.chars().take(128).collect();
    blocking(move || Ok(app_search::search(&q))).await
}

#[tauri::command]
pub async fn complete_path(window: WebviewWindow, query: String) -> Result<Vec<PathHit>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let q: String = query.chars().take(520).collect();
    blocking(move || Ok(app_search::complete_path(&q))).await
}

#[tauri::command]
pub async fn open_path(window: WebviewWindow, path: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || app_search::open_path(&path)).await
}

// ---------------------------------------------------------------------------------------------
// Display brightness & Audio
// ---------------------------------------------------------------------------------------------

#[tauri::command]
pub async fn get_brightness(window: WebviewWindow) -> Result<Vec<Display>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(brightness::list())).await
}

#[tauri::command]
pub async fn set_brightness(window: WebviewWindow, id: String, percent: u32) -> Result<Display, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || brightness::set(&id, percent.min(100))).await
}

#[tauri::command]
pub fn audio_state(window: WebviewWindow) -> Result<AudioState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    Ok(audio::latest())
}

#[tauri::command]
pub async fn audio_set_volume(window: WebviewWindow, volume: u32) -> Result<AudioState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || audio::set_volume(volume)).await
}

#[tauri::command]
pub async fn audio_step(window: WebviewWindow, delta: i32) -> Result<AudioState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || audio::step(delta)).await
}

#[tauri::command]
pub async fn audio_set_mute(window: WebviewWindow, muted: Option<bool>) -> Result<AudioState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || audio::set_mute(muted)).await
}

#[tauri::command]
pub async fn audio_set_device(window: WebviewWindow, id: String) -> Result<AudioState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || audio::set_default_device(id)).await
}

#[tauri::command]
pub async fn get_audio_sessions(window: WebviewWindow) -> Result<Vec<AppAudio>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(audio::sessions).await
}

#[tauri::command]
pub async fn set_app_volume(window: WebviewWindow, pid: u32, volume: u8) -> Result<Vec<AppAudio>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || audio::set_app_volume(pid, u32::from(volume))).await
}

#[tauri::command]
pub async fn set_app_mute(window: WebviewWindow, pid: u32, muted: bool) -> Result<Vec<AppAudio>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || audio::set_app_mute(pid, muted)).await
}

// ---------------------------------------------------------------------------------------------
// Tray icons & Media SMTC
// ---------------------------------------------------------------------------------------------

#[tauri::command]
pub async fn get_tray_icons(window: WebviewWindow) -> Result<Vec<TrayIcon>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(tray_icons::list())).await
}

#[tauri::command]
pub async fn tray_icon_action(window: WebviewWindow, id: String, action: String) -> Result<tray_icons::Outcome, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let action = tray_icons::Action::parse(&action).ok_or_else(|| format!("unknown action '{action}'"))?;
    blocking(move || tray_icons::act(&id, action)).await
}

#[tauri::command]
pub fn media_state(window: WebviewWindow) -> Result<MediaState, String> {
    require_window(&window, ALL_WINDOWS)?;
    Ok(media_smtc::latest())
}

#[tauri::command]
pub async fn media_command(window: WebviewWindow, action: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let command = match action.as_str() {
        "toggle" => MediaCommand::TogglePlayPause,
        "pause" => MediaCommand::Pause,
        "play" => MediaCommand::Play,
        "next" => MediaCommand::Next,
        "previous" => MediaCommand::Previous,
        _ => return Err(format!("unknown media action '{action}'")),
    };
    blocking(move || media_smtc::send(command)).await
}

#[tauri::command]
pub async fn media_pause(window: WebviewWindow) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| media_smtc::send(MediaCommand::Pause)).await
}

#[tauri::command]
pub async fn media_seek(window: WebviewWindow, position_ms: i64) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || media_smtc::seek(position_ms)).await
}

// ---------------------------------------------------------------------------------------------
// Telemetry, Power, Win+X, Window Previews, Keyboard
// ---------------------------------------------------------------------------------------------

#[tauri::command]
pub async fn set_radio(window: WebviewWindow, kind: String, on: bool) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || telemetry::set_radio(&kind, on)).await
}

#[tauri::command]
pub async fn set_hotspot(window: WebviewWindow, on: bool) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || telemetry::set_hotspot(on)).await
}

#[tauri::command]
pub async fn power_action(window: WebviewWindow, action: String) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    let action = crate::win32::power::PowerAction::parse(&action).ok_or_else(|| format!("unknown power action '{action}'"))?;
    blocking(move || crate::win32::power::run(action)).await
}

fn resolve_terminal_exe() -> String {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let wt = Path::new(&local).join(r"Microsoft\WindowsApps\wt.exe");
        if wt.is_file() {
            return wt.to_string_lossy().into_owned();
        }
    }
    crate::win32::system32_exe(r"WindowsPowerShell\v1.0\powershell.exe")
}

#[tauri::command]
pub async fn open_winx_item(window: WebviewWindow, id: String) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
    if id == "search" {
        return win_combo(0x53);
    }
    let sys32 = |name: &str| crate::win32::system32_exe(name);
    let win_root = |name: &str| apps_enum::windows_exe(name);
    let (target, args, show): (String, Option<&'static str>, _) = match id.as_str() {
        "apps" => ("ms-settings:appsfeatures".into(), None, SW_SHOWNORMAL),
        "power-options" => (sys32("control.exe"), Some("powercfg.cpl"), SW_SHOWNORMAL),
        "eventvwr" => (sys32("mmc.exe"), Some("eventvwr.msc"), SW_SHOWNORMAL),
        "system" => ("ms-settings:about".into(), None, SW_SHOWNORMAL),
        "devmgmt" => (sys32("mmc.exe"), Some("devmgmt.msc"), SW_SHOWNORMAL),
        "network" => (sys32("control.exe"), Some("ncpa.cpl"), SW_SHOWNORMAL),
        "diskmgmt" => (sys32("mmc.exe"), Some("diskmgmt.msc"), SW_SHOWNORMAL),
        "compmgmt" => (sys32("mmc.exe"), Some("compmgmt.msc"), SW_SHOWNORMAL),
        "terminal" => (resolve_terminal_exe(), None, SW_SHOWNORMAL),
        "taskmgr" => (sys32("taskmgr.exe"), None, SW_SHOWNORMAL),
        "settings" => ("ms-settings:".into(), None, SW_SHOWNORMAL),
        "explorer" => (win_root("explorer.exe"), None, SW_SHOWNORMAL),
        "run" => (sys32("rundll32.exe"), Some("shell32.dll,#61"), SW_SHOWNORMAL),
        "signout" => (sys32("shutdown.exe"), Some("/l"), SW_HIDE),
        "desktop" => (win_root("explorer.exe"), Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"), SW_SHOWNORMAL),
        _ => return Err(format!("unknown Win+X item '{id}'")),
    };
    blocking(move || apps_enum::shell_open_show(target, args, show)).await
}

fn win_combo(vk: u16) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LWIN,
    };
    let key = |k: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let none = KEYBD_EVENT_FLAGS(0);
    let inputs = [
        key(VK_LWIN, none),
        key(VIRTUAL_KEY(vk), none),
        key(VIRTUAL_KEY(vk), KEYEVENTF_KEYUP),
        key(VK_LWIN, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("the key combination could not be sent".into())
    }
}

#[tauri::command]
pub async fn get_app_window_previews(
    window: WebviewWindow,
    app_id: String,
) -> Result<Vec<crate::win32::window_previews::WindowPreview>, String> {
    require_window(&window, DOCK_ONLY)?;
    blocking(move || Ok(crate::win32::window_previews::previews(&app_id))).await
}

#[tauri::command]
pub async fn focus_app_window(window: WebviewWindow, hwnd: i64) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    blocking(move || crate::win32::window_previews::focus(hwnd)).await
}

#[tauri::command]
pub async fn close_app_window(window: WebviewWindow, hwnd: i64) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    blocking(move || crate::win32::window_previews::close(hwnd)).await
}

#[tauri::command]
pub fn keyboard_layouts(window: WebviewWindow) -> Result<Vec<telemetry::KeyboardLayoutEntry>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    Ok(telemetry::keyboard_layouts())
}

#[tauri::command]
pub fn set_keyboard_layout(window: WebviewWindow, hkl: i64) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    telemetry::set_keyboard_layout(hkl)
}

// ---------------------------------------------------------------------------------------------
// Offline Local Calendar, Notifications, Layout, Notes, Todos
// ---------------------------------------------------------------------------------------------

fn load_local_events(db: &crate::storage::db::Db) -> Vec<Value> {
    db.kv_get("local_events")
        .and_then(|j| serde_json::from_str::<Vec<Value>>(&j).ok())
        .unwrap_or_default()
}

fn save_local_events(db: &crate::storage::db::Db, events: &[Value]) -> Result<(), String> {
    let json = serde_json::to_string(events).map_err(|e| e.to_string())?;
    db.kv_set("local_events", &json).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_local_events(window: WebviewWindow, state: State<'_, AppState>) -> Result<Vec<Value>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    Ok(load_local_events(&state.db))
}

#[tauri::command]
pub async fn add_local_event(
    window: WebviewWindow,
    app: AppHandle,
    title: String,
    start: String,
    end: String,
) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err("invalid event title".into());
    }
    let parse = |s: &str| chrono::DateTime::parse_from_rfc3339(s).map_err(|_| format!("invalid date '{s}'"));
    let (from, to) = (parse(&start)?, parse(&end)?);
    if to <= from {
        return Err("the event must end after it starts".into());
    }
    {
        let db = &app.state::<AppState>().db;
        let mut events = load_local_events(db);
        events.push(serde_json::json!({
            "uid": format!("local-{}", chrono::Utc::now().timestamp_millis()),
            "title": title,
            "start": from.to_rfc3339(),
            "end": to.to_rfc3339(),
            "allDay": false,
            "location": null,
            "url": null,
            "calendar": "GlassDock",
            "local": true,
        }));
        let cutoff = chrono::Utc::now() - chrono::Duration::days(30);
        events.retain(|e| {
            e["end"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .is_some_and(|d| d > cutoff)
        });
        if events.len() > 500 {
            let excess = events.len() - 500;
            events.drain(0..excess);
        }
        save_local_events(db, &events)?;
    }
    let _ = app.emit("calendar:changed", ());
    Ok(())
}

#[tauri::command]
pub async fn delete_local_event(window: WebviewWindow, app: AppHandle, uid: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    {
        let db = &app.state::<AppState>().db;
        let mut events = load_local_events(db);
        events.retain(|e| e["uid"].as_str() != Some(uid.as_str()));
        save_local_events(db, &events)?;
    }
    let _ = app.emit("calendar:changed", ());
    Ok(())
}

#[tauri::command]
pub fn notify_native(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    body: String,
) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    use tauri_plugin_notification::NotificationExt;
    if state.settings.read().do_not_disturb {
        return Ok(());
    }
    let title: String = title.chars().take(120).collect();
    let body: String = body.chars().take(300).collect();
    app.notification().builder().title(title).body(body).show().map_err(|e| e.to_string())
}

const LAYOUT_MIGRATIONS: &[(&str, &str, &str, &[&str])] = &[
    ("layout_migration_volume", "volume", "1x1", &["clock"]),
    ("layout_migration_hidden_tray", "hidden-tray", "auto", &["clock"]),
];

const LAYOUT_REMOVALS: &[(&str, &str)] = &[("layout_remove_quick_toggles", "quick-toggles")];

pub fn remove_widget(layout: &mut Vec<Value>, widget_id: &str) -> bool {
    let before = layout.len();
    layout.retain(|i| i.get("widgetId").and_then(|w| w.as_str()) != Some(widget_id));
    layout.len() != before
}

const LAYOUT_MOVES: &[(&str, &str, &str)] = &[("layout_move_hidden_tray_by_clock", "hidden-tray", "clock")];

pub fn move_widget_before(layout: &mut Vec<Value>, widget_id: &str, anchor: &str) -> bool {
    let pos = |l: &Vec<Value>, id: &str| l.iter().position(|i| i.get("widgetId").and_then(|w| w.as_str()) == Some(id));
    let (Some(from), Some(to)) = (pos(layout, widget_id), pos(layout, anchor)) else { return false };
    if from + 1 == to {
        return false;
    }
    let item = layout.remove(from);
    let to = pos(layout, anchor).unwrap_or(layout.len());
    layout.insert(to, item);
    true
}

/// Removed / disabled widgets dropped cleanly from any stored layout.
const RETIRED_WIDGETS: &[&str] = &[
    "open-apps",
    "system-tray",
    "claude-usage",
    "chatgpt-usage",
    "gemini-usage",
    "grok-usage",
    "deepseek-usage",
    "glm-usage",
    "stripe-revenue",
    "polar-revenue",
    "dodopayments-revenue",
    "datafast-revenue",
    "gmail-unread",
    "x-stats",
    "youtube-stats",
    "instagram-stats",
    "tiktok-stats",
    "github-streak",
    "leetcode-streak",
    "api-counter",
    "weather",
    "prayer-times",
    "screen-time",
    "clipboard",
    "media-frame",
    "recent-files",
    "file-shelf",
];

pub fn drop_retired(layout: &mut Vec<Value>) -> bool {
    let before = layout.len();
    layout.retain(|i| !i.get("widgetId").and_then(|w| w.as_str()).is_some_and(|w| RETIRED_WIDGETS.contains(&w)));
    layout.len() != before
}

pub fn add_widget_once(layout: &mut Vec<Value>, widget_id: &str, span: &str, anchors: &[&str]) -> bool {
    if layout.iter().any(|item| item.get("widgetId").and_then(|w| w.as_str()) == Some(widget_id)) {
        return false;
    }
    let item = serde_json::json!({ "instanceId": format!("{widget_id}-default"), "widgetId": widget_id, "span": span });
    let id_of = |i: &Value| i.get("widgetId").and_then(|w| w.as_str()).map(str::to_string);
    let at = anchors
        .iter()
        .find_map(|a| layout.iter().position(|i| id_of(i).as_deref() == Some(*a)))
        .unwrap_or(layout.len());
    layout.insert(at, item);
    true
}

#[tauri::command]
pub fn get_layout(window: WebviewWindow, state: State<'_, AppState>) -> Result<Option<Value>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let Some(mut layout): Option<Value> = state.db.kv_get("layout").and_then(|json| serde_json::from_str(&json).ok()) else {
        return Ok(None);
    };
    if let Some(items) = layout.as_array_mut() {
        let mut changed = drop_retired(items);
        for (flag, widget) in LAYOUT_REMOVALS {
            if state.db.kv_get(flag).is_none() {
                changed |= remove_widget(items, widget);
                let _ = state.db.kv_set(flag, "1");
            }
        }
        for (flag, widget, span, anchors) in LAYOUT_MIGRATIONS {
            if state.db.kv_get(flag).is_none() {
                changed |= add_widget_once(items, widget, span, anchors);
                let _ = state.db.kv_set(flag, "1");
            }
        }
        for (flag, widget, anchor) in LAYOUT_MOVES {
            if state.db.kv_get(flag).is_none() {
                changed |= move_widget_before(items, widget, anchor);
                let _ = state.db.kv_set(flag, "1");
            }
        }
        if changed {
            if let Ok(json) = serde_json::to_string(&layout) {
                let _ = state.db.kv_set("layout", &json);
            }
        }
    }
    Ok(Some(layout))
}

#[tauri::command]
pub fn save_layout(app: AppHandle, window: WebviewWindow, state: State<'_, AppState>, layout: Value) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    if !layout.is_array() {
        return Err("layout must be an array".into());
    }
    let json = serde_json::to_string(&layout).map_err(|e| e.to_string())?;
    if json.len() > 128 * 1024 {
        return Err("layout payload exceeds 128 KB limit".into());
    }
    state.db.kv_set("layout", &json).map_err(|e| e.to_string())?;
    app.emit("layout:changed", serde_json::json!({ "source": window.label(), "layout": layout }))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_note(window: WebviewWindow, state: State<'_, AppState>, id: String) -> Result<String, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    if id.len() > 64 {
        return Err("invalid note id".into());
    }
    Ok(state.db.get_note(&id))
}

#[tauri::command]
pub fn save_note(window: WebviewWindow, state: State<'_, AppState>, id: String, content: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    if id.len() > 64 || content.len() > 64 * 1024 {
        return Err("note exceeds 64 KB limit".into());
    }
    state.db.save_note(&id, &content).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_todos(window: WebviewWindow, state: State<'_, AppState>, list: String) -> Result<Vec<Todo>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    if list.len() > 64 {
        return Err("invalid list id".into());
    }
    state.db.list_todos(&list).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_todo(window: WebviewWindow, state: State<'_, AppState>, list: String, text: String) -> Result<Vec<Todo>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 500 || list.len() > 64 {
        return Err("todo text is empty or too long".into());
    }
    state.db.add_todo(&list, text).map_err(|e| e.to_string())?;
    state.db.list_todos(&list).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_todo_done(window: WebviewWindow, state: State<'_, AppState>, list: String, id: i64, done: bool) -> Result<Vec<Todo>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    state.db.set_todo_done(id, done).map_err(|e| e.to_string())?;
    state.db.list_todos(&list).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_todo(window: WebviewWindow, state: State<'_, AppState>, list: String, id: i64) -> Result<Vec<Todo>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    state.db.delete_todo(id).map_err(|e| e.to_string())?;
    state.db.list_todos(&list).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_done_todos(window: WebviewWindow, state: State<'_, AppState>, list: String) -> Result<Vec<Todo>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    state.db.clear_done_todos(&list).map_err(|e| e.to_string())?;
    state.db.list_todos(&list).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// System Details, Mic, Top Processes, Sun Times, USB, Wifi/BT, Desktops, Window Cmds, Recipes, Diagnostics
// ---------------------------------------------------------------------------------------------

#[tauri::command]
pub async fn system_details(window: WebviewWindow) -> Result<telemetry::SystemDetails, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(telemetry::details())).await
}

#[tauri::command]
pub async fn mic_state(window: WebviewWindow) -> Result<crate::win32::microphone::MicState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(crate::win32::microphone::state())).await
}

#[tauri::command]
pub async fn mic_set_mute(window: WebviewWindow, muted: bool) -> Result<crate::win32::microphone::MicState, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || crate::win32::microphone::set_mute(muted)).await
}

#[tauri::command]
pub async fn top_processes(window: WebviewWindow) -> Result<telemetry::TopProcesses, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(telemetry::top_processes(5))).await
}

#[tauri::command]
pub fn sun_times(window: WebviewWindow, state: State<'_, AppState>) -> Result<crate::providers::sun::SunTimes, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    let (lat, lon) = {
        let s = state.settings.read();
        (s.sun_latitude, s.sun_longitude)
    };
    Ok(crate::providers::sun::sun_times(lat, lon, chrono::Local::now().date_naive()))
}

#[tauri::command]
pub async fn usb_drives(window: WebviewWindow) -> Result<Vec<crate::win32::usb::UsbDrive>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(crate::win32::usb::list())).await
}

#[tauri::command]
pub async fn usb_eject(window: WebviewWindow, id: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || crate::win32::usb::eject(&id)).await
}

#[tauri::command]
pub async fn wifi_networks(window: WebviewWindow, rescan: bool) -> Result<Vec<crate::win32::wifi::WifiNetwork>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || crate::win32::wifi::list(rescan)).await
}

#[tauri::command]
pub async fn wifi_connect(window: WebviewWindow, ssid: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || crate::win32::wifi::connect(&ssid)).await
}

#[tauri::command]
pub async fn wifi_disconnect(window: WebviewWindow) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(crate::win32::wifi::disconnect).await
}

#[tauri::command]
pub async fn bluetooth_devices(window: WebviewWindow) -> Result<Vec<crate::win32::bluetooth::BtDevice>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(crate::win32::bluetooth::devices).await
}

#[tauri::command]
pub async fn bluetooth_nearby(window: WebviewWindow) -> Result<Vec<crate::win32::bluetooth::BtDevice>, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(crate::win32::bluetooth::nearby).await
}

#[tauri::command]
pub async fn bluetooth_pair(window: WebviewWindow, id: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || crate::win32::bluetooth::pair(&id)).await
}

#[tauri::command]
pub async fn virtual_desktops(window: WebviewWindow) -> Result<crate::win32::desktops::Desktops, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(|| Ok(crate::win32::desktops::list())).await
}

#[tauri::command]
pub async fn switch_desktop(
    window: WebviewWindow,
    index: Option<usize>,
    step: Option<i32>,
) -> Result<crate::win32::desktops::Desktops, String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    blocking(move || match (index, step) {
        (Some(i), _) => crate::win32::desktops::switch_to(i),
        (None, Some(d)) => crate::win32::desktops::step(d),
        (None, None) => crate::win32::desktops::create().map(|()| crate::win32::desktops::list()),
    })
    .await
}

#[tauri::command]
pub async fn app_window_command(window: WebviewWindow, hwnd: i64, action: String) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    blocking(move || crate::win32::window_previews::window_command(hwnd, &action)).await
}

#[tauri::command]
pub fn set_live_thumbnails(window: WebviewWindow, items: Vec<(i64, [f64; 4])>, css_width: f64) -> Result<(), String> {
    require_window(&window, DOCK_ONLY)?;
    let dest = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    crate::win32::window_previews::set_live(dest, css_width, items)
}

#[tauri::command]
pub async fn bug_report_snapshot(window: WebviewWindow, app: AppHandle) -> Result<Value, String> {
    require_window(&window, DOCK_OR_SETTINGS)?;
    blocking(move || Ok(crate::diagnostics::snapshot_for_page(&app, "settings"))).await
}

#[tauri::command]
pub async fn save_bug_report(window: WebviewWindow, report: String) -> Result<String, String> {
    require_window(&window, DOCK_OR_SETTINGS)?;
    if report.len() > 2_000_000 {
        return Err("report too large".into());
    }
    blocking(move || crate::diagnostics::save(&report)).await
}

#[tauri::command]
pub fn report_client_error(window: WebviewWindow, level: String, message: String) -> Result<(), String> {
    require_window(&window, ALL_WINDOWS)?;
    let level = if level == "warn" { "warn" } else { "error" };
    crate::diagnostics::note(window.label(), level, &message);
    Ok(())
}

#[tauri::command]
pub fn report_action(window: WebviewWindow, what: String) -> Result<(), String> {
    require_window(&window, INTERACTIVE_WINDOWS)?;
    crate::diagnostics::action(window.label(), &what);
    Ok(())
}

pub fn recipe_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(60)
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "recipe".into()
    } else {
        clean.to_string()
    }
}

#[tauri::command]
pub async fn export_recipe(window: WebviewWindow, name: String, recipe: Value) -> Result<String, String> {
    require_window(&window, &["settings"])?;
    blocking(move || {
        if !recipe.is_object() {
            return Err("a recipe is a JSON object".into());
        }
        let text = serde_json::to_string_pretty(&recipe).map_err(|e| e.to_string())?;
        if text.len() > 256 * 1024 {
            return Err("this recipe is too large".into());
        }
        let dir = crate::storage::db::data_dir().join("recipes");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{}.lucent-recipe.json", recipe_file_name(&name)));
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        let shown = path.to_string_lossy().to_string();
        let explorer = apps_enum::windows_exe("explorer.exe");
        let _ = apps_enum::shell_open(&explorer, Some(&format!("/select,{}", apps_enum::quote_win32_arg(&shown))));
        Ok(shown)
    })
    .await
}

#[cfg(test)]
mod upgrade_tests {
    use super::*;

    #[test]
    fn recipe_names_become_safe_file_names() {
        assert_eq!(recipe_file_name("My Setup!"), "My Setup");
        assert_eq!(recipe_file_name("..\\..\\evil"), "evil");
        assert_eq!(recipe_file_name("   "), "recipe");
        assert_eq!(recipe_file_name(&"x".repeat(80)).chars().count(), 60);
    }

    #[test]
    fn window_authorization_denies_toast_from_privileged_commands() {
        assert!(is_window_allowed("dock", DOCK_ONLY));
        assert!(is_window_allowed("dock-1", DOCK_ONLY));
        assert!(is_window_allowed("settings", INTERACTIVE_WINDOWS));
        assert!(!is_window_allowed("toast", DOCK_ONLY));
        assert!(!is_window_allowed("toast", INTERACTIVE_WINDOWS));
        assert!(!is_window_allowed("toast", DOCK_OR_SETTINGS));

        assert!(is_window_allowed("dock", OVERLAY_WINDOWS));
        assert!(is_window_allowed("dock-1", OVERLAY_WINDOWS));
        assert!(is_window_allowed("toast", OVERLAY_WINDOWS));
        assert!(!is_window_allowed("settings", OVERLAY_WINDOWS));

        assert!(is_window_allowed("toast", ALL_WINDOWS));
        assert!(!is_window_allowed("", ALL_WINDOWS));
        assert!(!is_window_allowed("unknown", ALL_WINDOWS));
        assert!(!is_window_allowed("dock2", ALL_WINDOWS));
    }

    #[test]
    fn every_tauri_command_enforces_require_window() {
        let src = include_str!("commands.rs").replace("\r\n", "\n");
        let prod = src.split("#[cfg(test)]").next().expect("test module marker");
        let blocks: Vec<&str> = prod.split("#[tauri::command]").skip(1).collect();
        assert_eq!(blocks.len(), 94, "expected 94 #[tauri::command] handlers");
        for (idx, block) in blocks.iter().enumerate() {
            assert!(
                block.contains("require_window("),
                "command #{idx} missing require_window(): {}",
                block.lines().take(6).collect::<Vec<_>>().join(" ")
            );
        }
    }

    #[test]
    fn check_target_rejects_unc_unindexed_exe_and_scripts() {
        assert!(check_target_inner(r"\\attacker\share\evil.exe", |_| true, |_| false, |_| false, |_| false).is_err());
        assert!(check_target_inner(r"C:\Windows\notepad.exe", |_| false, |_| false, |_| false, |_| false).is_err());
        assert!(check_target_inner(r"C:\Temp\evil.bat", |_| true, |_| false, |_| true, |_| false).is_err());
        assert!(check_target_inner(r"C:\Temp\evil.py", |_| true, |_| false, |_| true, |_| false).is_err());
        assert!(check_target_inner(r"C:\Temp\site.url", |_| true, |_| false, |_| true, |_| false).is_err());
    }

    #[test]
    fn check_target_handles_packaged_and_unsafe_shortcuts() {
        let fake_lnk = std::env::temp_dir().join("glassdock-test-shortcut.lnk");
        let _ = std::fs::write(&fake_lnk, b"");
        let lnk_str = fake_lnk.to_string_lossy().to_string();

        let advertised = check_target_with_shortcut(
            &lnk_str,
            |_| true,
            |_| false,
            |_| false,
            |_| false,
            |_| apps_enum::ShortcutCheck::PackagedOrAdvertised,
        );
        let unc_target = check_target_with_shortcut(
            &lnk_str,
            |_| true,
            |_| false,
            |_| false,
            |_| false,
            |_| apps_enum::ShortcutCheck::LocalTarget(r"\\attacker\share\evil.exe".into()),
        );
        let unsafe_lnk = check_target_with_shortcut(
            &lnk_str,
            |_| true,
            |_| false,
            |_| false,
            |_| false,
            |_| apps_enum::ShortcutCheck::Unsafe,
        );
        let _ = std::fs::remove_file(&fake_lnk);

        assert!(advertised.is_ok(), "Packaged/MSI advertised .lnk must be launchable when verified");
        assert!(unc_target.is_err(), "Shortcut resolving to UNC path must be blocked");
        assert!(unsafe_lnk.is_err(), "Unsafe shortcut target must be blocked");
    }

    #[test]
    fn unpin_remember_and_repin_roundtrip() {
        let sample = r"C:\Windows\System32\notepad.exe";
        remember_user_path(sample);
        assert!(is_user_picked(sample));
        assert!(is_user_picked(r"c:\windows\system32\NOTEPAD.EXE"));
        assert!(is_valid_hwnd_icon_key("hwnd:123456"));
        assert!(!is_valid_hwnd_icon_key("hwnd:abc"));
    }

    #[test]
    fn open_target_blocks_remote_urls_and_arbitrary_ms_settings() {
        assert!(validate_open_target("https://evil.example").is_err());
        assert!(validate_open_target("http://localhost:8080").is_err());
        assert!(validate_open_target("ms-settings:developers").is_err());
        assert!(validate_open_target("ms-settings:network-wifi").is_ok());
        assert!(validate_open_target("ms-settings:privacy-location").is_ok());
        assert!(validate_open_target("ms-settings:yourinfo").is_ok());
        assert!(validate_open_target("downloads").is_ok());
    }

    #[test]
    fn retired_widgets_are_dropped_from_stored_layouts() {
        let mut layout: Vec<Value> = serde_json::from_str(
            r#"[{"widgetId":"apps"},{"widgetId":"claude-usage"},{"widgetId":"clipboard"},{"widgetId":"volume"}]"#,
        )
        .unwrap();
        assert!(drop_retired(&mut layout));
        let ids: Vec<&str> = layout.iter().filter_map(|i| i["widgetId"].as_str()).collect();
        assert_eq!(ids, ["apps", "volume"]);
    }
}
