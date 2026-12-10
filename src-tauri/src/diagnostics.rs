//! Local-only diagnostic report (`Downloads\glassdock-bug-report-*.md`) with secret redaction.
//! Never connects to the network and never opens a browser.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::win32::{apps_enum, os, telemetry, window_anim, window_manager};

const RING: usize = 50;
const MASK: &str = "***REDACTED***";
const HOTKEY_SNAPSHOT_FRESH: Duration = Duration::from_secs(120);

static ERRORS: Lazy<Mutex<VecDeque<Value>>> = Lazy::new(|| Mutex::new(VecDeque::with_capacity(RING)));
static ACTIVITY: Lazy<Mutex<VecDeque<Value>>> = Lazy::new(|| Mutex::new(VecDeque::with_capacity(RING)));
static HOTKEY_SNAPSHOT: Lazy<Mutex<Option<(Instant, Value)>>> = Lazy::new(|| Mutex::new(None));
static STARTED: Lazy<Instant> = Lazy::new(Instant::now);

pub fn mark_start() {
    Lazy::force(&STARTED);
}

pub fn note(source: &str, level: &str, message: &str) {
    let message: String = message.chars().take(600).collect();
    let mut ring = ERRORS.lock();
    if ring.back().is_some_and(|last| last["message"] == message.as_str() && last["source"] == source) {
        return;
    }
    if ring.len() == RING {
        ring.pop_front();
    }
    ring.push_back(json!({
        "at": chrono::Local::now().format("%H:%M:%S").to_string(),
        "source": source,
        "level": level,
        "message": message
    }));
}

pub fn action(source: &str, what: &str) {
    let what: String = what.chars().take(240).collect();
    let at = chrono::Local::now().format("%H:%M:%S").to_string();
    let mut ring = ACTIVITY.lock();
    if let Some(last) = ring.back_mut().filter(|last| last["what"] == what.as_str() && last["source"] == source) {
        last["times"] = json!(last["times"].as_u64().unwrap_or(1) + 1);
        last["at"] = json!(at);
        return;
    }
    if ring.len() == RING {
        ring.pop_front();
    }
    ring.push_back(json!({ "at": at, "source": source, "what": what, "times": 1 }));
}

pub fn settings_changes(before: &Value, after: &Value) -> Option<String> {
    let (Some(before), Some(after)) = (before.as_object(), after.as_object()) else { return None };
    let mut parts: Vec<String> = after
        .iter()
        .filter(|(key, value)| before.get(*key) != Some(*value))
        .map(|(key, value)| match before.get(key) {
            Some(old) if SETTINGS_KEYS.contains(&key.as_str()) => format!("{key} {old} -> {value}"),
            _ => key.clone(),
        })
        .collect();
    parts.sort();
    (!parts.is_empty()).then(|| format!("settings changed: {}", parts.join(", ")))
}

pub fn settings_saved<T: serde::Serialize>(before: &T, after: &T) {
    if let (Ok(before), Ok(after)) = (serde_json::to_value(before), serde_json::to_value(after)) {
        if let Some(what) = settings_changes(&before, &after) {
            action("settings", &what);
        }
    }
}

/// Mask user profile path, username, credentials, auth headers and opaque tokens (SEC-24 Unicode-safe).
pub fn sanitize(text: &str, profile: Option<&str>, user: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(profile) = profile.filter(|p| p.chars().count() > 3) {
        out = replace_ci_chars(&out, profile, "%USERPROFILE%");
        out = replace_ci_chars(&out, &profile.replace('\\', "/"), "%USERPROFILE%");
    }
    if let Some(user) = user.filter(|u| u.chars().count() >= 3) {
        out = replace_ci_chars(&out, user, "<user>");
    }
    mask_secrets(&out)
}

/// Unicode-safe case-insensitive replacement operating on character slices (avoids byte-offset shifts).
fn replace_ci_chars(text: &str, needle: &str, with: &str) -> String {
    let needle_chars: Vec<char> = needle.chars().map(|c| c.to_ascii_lowercase()).collect();
    if needle_chars.is_empty() {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if i + needle_chars.len() <= chars.len() && lower[i..i + needle_chars.len()] == needle_chars[..] {
            out.push_str(with);
            i += needle_chars.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '_' | '=' | '-' | '.' | '~')
}

/// Mask `key=value`, `Authorization: Bearer|Basic <val>`, `sessionKey=...`, `cookie=...`, and long opaque tokens.
fn mask_secrets(text: &str) -> String {
    const WORDS: [&str; 13] = [
        "api_key",
        "apikey",
        "api-key",
        "x-api-key",
        "token",
        "secret",
        "password",
        "passwd",
        "authorization",
        "bearer",
        "basic",
        "sessionkey",
        "cookie",
    ];
    let chars: Vec<char> = text.chars().collect();
    // Always 1:1 with `chars` length regardless of non-ASCII characters (fixes SEC-24 Unicode bypass).
    let lower: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    let words: Vec<Vec<char>> = WORDS.iter().map(|w| w.chars().collect()).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let boundary_before = i == 0 || !chars[i - 1].is_ascii_alphanumeric();
        let word = if boundary_before {
            words.iter().find(|w| lower[i..].starts_with(w))
        } else {
            None
        };
        if let Some(word) = word {
            let end = i + word.len();
            let mut start = end;
            while start < chars.len() && matches!(chars[start], ' ' | ':' | '=' | '"' | '\'') {
                start += 1;
            }
            let mut k = start;
            while k < chars.len() && !chars[k].is_whitespace() && !matches!(chars[k], '"' | '\'' | ',' | ';' | '&' | '}') {
                k += 1;
            }
            let value: String = lower[start..k].iter().collect();
            // `Authorization: Bearer <val>` or `Authorization: Basic <val>`: pass prefix keyword, mask next token.
            if start > end && WORDS.contains(&value.as_str()) {
                out.extend(&chars[i..start]);
                i = start;
                continue;
            }
            if start > end && k > start {
                out.extend(&chars[i..start]);
                out.push_str(MASK);
                i = k;
                continue;
            }
        }
        if token_char(chars[i]) {
            let start = i;
            while i < chars.len() && token_char(chars[i]) {
                i += 1;
            }
            let run = &chars[start..i];
            let letters = run.iter().any(|c| c.is_ascii_alphabetic());
            let digits = run.iter().any(|c| c.is_ascii_digit());
            if run.len() >= 32 && letters && digits {
                out.push_str(MASK);
            } else {
                out.extend(run);
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn sanitize_value(value: &mut Value, profile: Option<&str>, user: Option<&str>) {
    match value {
        Value::String(s) => *s = sanitize(s, profile, user),
        Value::Array(items) => items.iter_mut().for_each(|v| sanitize_value(v, profile, user)),
        Value::Object(map) => map.values_mut().for_each(|v| sanitize_value(v, profile, user)),
        _ => {}
    }
}

const SETTINGS_KEYS: [&str; 36] = [
    "theme",
    "size",
    "position",
    "monitorPinned",
    "taskbarMode",
    "hideOnFullscreen",
    "desktopOnly",
    "fullscreenDwellReveal",
    "autoHideDock",
    "dockAllMonitors",
    "windowAnimationEnabled",
    "windowAnimationStyle",
    "windowAnimationSpeed",
    "glassTint",
    "doNotDisturb",
    "launchAtLogin",
    "ecoMode",
    "language",
    "glassFrostLevel",
    "clearMode",
    "musicAmbiance",
    "glassBulge",
    "disabledModules",
    "appsScope",
    "searchHotkey",
    "windowOverlap",
    "dockOffset",
    "fullWidth",
    "barOutline",
    "timeFormat",
    "startButtonWidth",
    "dockRadius",
    "glassRefraction",
    "pomodoroFocusMinutes",
    "pomodoroBreakMinutes",
    "schema",
];

fn monitors() -> Vec<Value> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, HDC, HMONITOR,
        MONITORINFOEXW,
    };
    use windows::core::{BOOL, PCWSTR};
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Vec<Value>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut _) }.as_bool() {
            let mut mode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            let hz = unsafe { EnumDisplaySettingsW(PCWSTR(info.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) }
                .as_bool()
                .then_some(mode.dmDisplayFrequency);
            let (m, w) = (info.monitorInfo.rcMonitor, info.monitorInfo.rcWork);
            out.push(json!({
                "device": crate::win32::from_wide(&info.szDevice),
                "primary": info.monitorInfo.dwFlags & 1 != 0,
                "rect": [m.left, m.top, m.right - m.left, m.bottom - m.top],
                "workArea": [w.left, w.top, w.right - w.left, w.bottom - w.top],
                "refreshHz": hz,
            }));
        }
        true.into()
    }
    let mut out: Vec<Value> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut out as *mut Vec<Value> as isize));
    }
    out
}

fn exit_log_tail(lines: usize) -> Vec<String> {
    let path = crate::storage::db::data_dir().join("exit.log");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].iter().map(|l| l.to_string()).collect()
}

pub fn capture(app: &AppHandle, trigger: &str) -> Value {
    let state = app.state::<AppState>();
    let settings = serde_json::to_value(&*state.settings.read()).unwrap_or(Value::Null);
    let mut picked = serde_json::Map::new();
    for key in SETTINGS_KEYS {
        if let Some(v) = settings.get(key) {
            picked.insert(key.to_string(), v.clone());
        }
    }
    let layout: Vec<Value> = state
        .db
        .kv_get("layout")
        .and_then(|j| serde_json::from_str::<Vec<Value>>(&j).ok())
        .unwrap_or_default()
        .iter()
        .map(|i| json!({ "widget": i["widgetId"], "span": i["span"] }))
        .collect();
    let v = os::version();
    let (used, total, load) = telemetry::memory();
    let mut snapshot = json!({
        "capturedAt": chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z").to_string(),
        "trigger": trigger,
        "lucent": {
            "edition": "GlassDock",
            "derivativeOf": "Lucent v2.1.5 (MIT)",
            "version": app.package_info().version.to_string(),
            "build": if cfg!(debug_assertions) { "debug" } else { "release" },
            "arch": std::env::consts::ARCH,
            "uptimeSeconds": STARTED.elapsed().as_secs(),
        },
        "system": {
            "windows": format!("{} {}.{} build {}", v.name(), v.major, v.minor, v.build),
            "webview2": tauri::webview_version().unwrap_or_else(|e| format!("unknown ({e})")),
            "logicalProcessors": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
            "memoryGiB": { "used": (used * 10.0).round() / 10.0, "total": (total * 10.0).round() / 10.0, "loadPercent": load },
            "gpu": telemetry::gpu_adapter().map(|g| g.0),
            "monitors": monitors(),
        },
        "state": window_manager::diagnostics(app),
        "hooks": {
            "winKeyHook": false,
            "mouseHook": false,
            "windowAnimEnabled": window_anim::is_enabled(),
            "windowAnimRunning": window_anim::busy(),
            "guardianAlive": crate::win32::guardian::is_alive(),
        },
        "glass": "static-wallpaper-only (dxgi-removed)",
        "settings": picked,
        "dockWidgets": layout,
        "recentActivity": ACTIVITY.lock().iter().cloned().collect::<Vec<_>>(),
        "recentErrors": ERRORS.lock().iter().cloned().collect::<Vec<_>>(),
        "exitLog": exit_log_tail(20),
    });
    let profile = std::env::var("USERPROFILE").ok();
    let user = std::env::var("USERNAME").ok();
    sanitize_value(&mut snapshot, profile.as_deref(), user.as_deref());
    snapshot
}

pub fn snapshot_for_page(app: &AppHandle, trigger: &str) -> Value {
    if let Some((at, snapshot)) = HOTKEY_SNAPSHOT.lock().take() {
        if at.elapsed() < HOTKEY_SNAPSHOT_FRESH {
            return snapshot;
        }
    }
    capture(app, trigger)
}

/// Writes the sanitized Markdown report locally to Downloads and selects it in Explorer.
pub fn save(report: &str) -> Result<String, String> {
    let dir = dirs_downloads().ok_or("no Downloads folder")?;
    let path = dir.join(format!(
        "glassdock-bug-report-{}.md",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    let profile = std::env::var("USERPROFILE").ok();
    let user = std::env::var("USERNAME").ok();
    std::fs::write(&path, sanitize(report, profile.as_deref(), user.as_deref())).map_err(|e| e.to_string())?;
    let shown = path.to_string_lossy().to_string();
    let explorer = apps_enum::windows_exe("explorer.exe");
    let _ = apps_enum::shell_open(&explorer, Some(&format!("/select,{}", apps_enum::quote_win32_arg(&shown))));
    Ok(shown)
}

fn dirs_downloads() -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
        s.map(std::path::PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_paths_and_the_user_name_are_masked() {
        let profile = Some(r"C:\Users\Ayoub");
        let user = Some("Ayoub");
        assert_eq!(sanitize(r"open c:\users\ayoub\AppData\x.log failed", profile, user), r"open %USERPROFILE%\AppData\x.log failed");
        assert_eq!(sanitize("C:/Users/Ayoub/Desktop", profile, user), "%USERPROFILE%/Desktop");
        assert_eq!(sanitize("signed in as ayoub", profile, user), "signed in as <user>");
        assert_eq!(sanitize("a bc", None, Some("bc")), "a bc");
    }

    #[test]
    fn keys_tokens_basic_and_unicode_lines_are_redacted() {
        assert_eq!(sanitize("Authorization: Bearer abc123def456", None, None), "Authorization: Bearer ***REDACTED***");
        assert_eq!(sanitize("Authorization: Basic dXNlcjpwYXNz", None, None), "Authorization: Basic ***REDACTED***");
        assert_eq!(sanitize("sessionKey=xyz123; token=abc", None, None), "sessionKey=***REDACTED***; token=***REDACTED***");
        // Turkish İ or accented Unicode alongside token must still redact cleanly (SEC-24).
        assert_eq!(sanitize("İ token=secretValue99 end", None, None), "İ token=***REDACTED*** end");
        assert_eq!(sanitize("WebView2 158.0.4370.45 Chrome_WidgetWin_1 build 26200", None, None), "WebView2 158.0.4370.45 Chrome_WidgetWin_1 build 26200");
    }

    #[test]
    fn settings_changes_show_whitelisted_values_and_only_names_otherwise() {
        let before = json!({ "theme": "rose", "barOutline": true, "monitor": "DISPLAY1", "size": "large" });
        let after = json!({ "theme": "white", "barOutline": false, "monitor": "DISPLAY2", "size": "large" });
        assert_eq!(
            settings_changes(&before, &after).unwrap(),
            r#"settings changed: barOutline true -> false, monitor, theme "rose" -> "white""#
        );
        assert_eq!(settings_changes(&before, &before), None);
    }
}
