pub mod app_search;
pub mod appbar;
pub mod apps_enum;
pub mod audio;
pub mod bluetooth;
pub mod brightness;
pub mod compositor;
pub mod desktop_icons;
pub mod desktops;
pub mod file_drag;
pub mod guardian;
pub mod media_smtc;
pub mod memory;
pub mod microphone;
pub mod os;
pub mod power;
pub mod sentinel;
pub mod taskbar;
pub mod telemetry;
pub mod tray_icons;
pub mod usb;
pub mod wallpaper;
pub mod wifi;
pub mod window_anim;
pub mod window_manager;
pub mod window_previews;

use std::path::Path;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FindClose, FindFirstFileW, GetDriveTypeW, WIN32_FIND_DATAW,
};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::{BOOL, PCWSTR, w};

/// Maximum accepted filesystem path length (chars).
const MAX_SAFE_PATH_CHARS: usize = 520;
const DRIVE_UNKNOWN: u32 = 0;
const DRIVE_NO_ROOT_DIR: u32 = 1;
const DRIVE_REMOTE: u32 = 4;

fn drive_is_local(letter: u8) -> bool {
    if !letter.is_ascii_alphabetic() {
        return false;
    }
    let root = wide(&format!("{}:\\", letter as char));
    let dtype = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    !matches!(dtype, DRIVE_UNKNOWN | DRIVE_NO_ROOT_DIR | DRIVE_REMOTE)
}

const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;

/// Check whether `path` is an App Execution Alias (`IO_REPARSE_TAG_APPEXECLINK`) via FindFirstFileW.
fn is_app_exec_link(norm_path: &str) -> bool {
    let w = wide(norm_path);
    let mut data = WIN32_FIND_DATAW::default();
    let Ok(handle) = (unsafe { FindFirstFileW(PCWSTR(w.as_ptr()), &mut data) }) else {
        return false;
    };
    unsafe {
        let _ = FindClose(handle);
    }
    (data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0 && data.dwReserved0 == IO_REPARSE_TAG_APPEXECLINK
}

fn is_protected_windows_apps_path(norm_path: &str) -> bool {
    let lower = norm_path.to_ascii_lowercase();
    for root in [
        std::env::var("ProgramFiles").ok().map(|r| format!("{}\\windowsapps\\", r.to_ascii_lowercase())),
        std::env::var("LOCALAPPDATA").ok().map(|r| format!("{}\\microsoft\\windowsapps\\", r.to_ascii_lowercase())),
    ]
    .into_iter()
    .flatten()
    {
        if lower.starts_with(&root) {
            return true;
        }
    }
    false
}

/// Strictly validates that canonicalized `canon_str` stays on a local non-remote drive (`X:\...`).
fn is_safe_canonical_str(canon_str: &str) -> bool {
    let stripped = match canon_str.strip_prefix(r"\\?\") {
        Some(rest) => {
            if rest.len() >= 3 && rest.as_bytes()[0].is_ascii_alphabetic() && rest.as_bytes()[1] == b':' {
                rest
            } else {
                // Reject \\?\UNC\... or \\?\Volume{...} or device targets resolved via reparse point.
                return false;
            }
        }
        None => {
            if canon_str.starts_with(r"\\") {
                return false;
            }
            canon_str
        }
    };
    let sb = stripped.as_bytes();
    if sb.len() < 3 || !sb[0].is_ascii_alphabetic() || sb[1] != b':' || sb[2] != b'\\' {
        return false;
    }
    drive_is_local(sb[0])
}

/// Strictly validates that `raw` is a local absolute drive path (`X:\...`):
/// - Rejects empty/control/overlong paths
/// - Rejects UNC (`\\`, `//`), extended UNC (`\\?\UNC\`), device (`\\.\`, `\??\`), and relative paths
/// - Rejects mapped/unknown/non-existent drives (`GetDriveTypeW == DRIVE_REMOTE`) BEFORE FS/Shell calls
/// - Canonicalizes existing paths to detect reparse points/junctions/symlinks pointing to network shares,
///   except Windows 11 App Execution Aliases (`IO_REPARSE_TAG_APPEXECLINK`) and protected `WindowsApps`
///   subpaths whose parent directory canonicalizes to a local non-remote drive.
pub fn is_safe_local_path(raw: &str) -> bool {
    if raw.is_empty() || raw.chars().count() > MAX_SAFE_PATH_CHARS || raw.chars().any(|c| c.is_control()) {
        return false;
    }
    let norm = raw.replace('/', "\\");
    if norm.starts_with(r"\\") || norm.starts_with(r"\??\") {
        return false;
    }
    let bytes = norm.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
        return false;
    }
    if !drive_is_local(bytes[0]) {
        return false;
    }
    let p = Path::new(&norm);
    match std::fs::canonicalize(p) {
        Ok(canon) => return is_safe_canonical_str(&canon.to_string_lossy()),
        Err(err) => {
            let link_meta_missing = std::fs::symlink_metadata(p).is_err();
            if err.kind() == std::io::ErrorKind::NotFound && link_meta_missing && !is_app_exec_link(&norm) {
                return true;
            }
            let allow_parent_check = is_app_exec_link(&norm)
                || (err.raw_os_error() == Some(5) && is_protected_windows_apps_path(&norm));
            if allow_parent_check {
                if let Some(parent) = p.parent() {
                    if let Ok(canon_parent) = std::fs::canonicalize(parent) {
                        return is_safe_canonical_str(&canon_parent.to_string_lossy());
                    }
                }
            }
        }
    }
    false
}

/// Resolve an executable in `%SystemRoot%\System32` (never relying on bare binary names in PATH/CWD).
pub fn system32_exe(name: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    Path::new(&root).join("System32").join(name).to_string_lossy().into_owned()
}

/// Keeps the named mutex handle alive for the lifetime of the process.
pub struct SingleInstanceGuard(#[allow(dead_code)] HANDLE);

// The handle is only held, never used across threads.
unsafe impl Send for SingleInstanceGuard {}
unsafe impl Sync for SingleInstanceGuard {}

/// Acquire session-local `Local\LucentSafeEditionSingleInstanceMutex` (SEC-26: avoids Global\ multi-user DoS
/// and remains completely isolated from upstream Lucent / WinGlass / WinGloss).
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    unsafe {
        let handle = CreateMutexW(None, true, w!("Local\\LucentSafeEditionSingleInstanceMutex")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

/// Why Lucent Safe Edition is exiting, appended to `%APPDATA%\lucent-safe\exit.log` (local only, capped at 64 KB).
pub fn exit_log(reason: &str) {
    use std::io::Write;
    let dir = crate::storage::db::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("exit.log");
    if std::fs::metadata(&path).map(|m| m.len() > 64 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(
            f,
            "{} pid={} {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            std::process::id(),
            reason.replace(|c: char| c.is_control(), " ")
        );
    }
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    exit_log(&format!("console control event {ctrl_type}"));
    taskbar::restore();
    // FALSE: let the default handler terminate the process after we restored.
    BOOL(0)
}

/// Install every crash-path restore hook that does not depend on Tauri.
pub fn install_crash_guards() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        exit_log(&format!("panic on thread {}: {info}", thread.name().unwrap_or("?")));
        taskbar::restore();
        previous(info);
    }));
    unsafe {
        if let Err(err) = SetConsoleCtrlHandler(Some(console_ctrl_handler), true) {
            eprintln!("[lucent-safe] SetConsoleCtrlHandler failed: {err}");
        }
    }
}

static EXIT_WATCHDOG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const EXIT_GRACE: std::time::Duration = std::time::Duration::from_secs(3);

/// Called once exit restoration begins: if WebView2 / COM teardown stalls, end the process after `EXIT_GRACE`.
pub fn arm_exit_watchdog() {
    use std::sync::atomic::Ordering;
    if EXIT_WATCHDOG.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("lucent-safe-exit-watchdog".into()).spawn(|| {
        std::thread::sleep(EXIT_GRACE);
        taskbar::restore();
        unsafe {
            let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0);
        }
    });
}

/// Add/remove Lucent Safe Edition from `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
/// Touches ONLY `LucentSafeEdition` (never removes or modifies any other app's Run entry).
pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = wide("LucentSafeEdition");
    unsafe {
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let command = wide(&format!("\"{}\"", exe.display()));
            let err = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                PCWSTR(value_name.as_ptr()),
                REG_SZ.0,
                Some(command.as_ptr() as *const core::ffi::c_void),
                (command.len() * 2) as u32,
            );
            if err.is_err() {
                return Err(format!("RegSetKeyValueW failed: {err:?}"));
            }
        } else {
            let err = RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                PCWSTR(value_name.as_ptr()),
            );
            if err.is_err() && err != ERROR_FILE_NOT_FOUND {
                return Err(format!("RegDeleteKeyValueW failed: {err:?}"));
            }
        }
    }
    Ok(())
}

/// UTF-16, NUL-terminated.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decode a NUL-terminated (or full) UTF-16 buffer.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(test)]
mod path_safety_tests {
    use super::is_safe_local_path;

    #[test]
    fn rejects_unc_device_and_allows_local_app_exec_aliases() {
        assert!(!is_safe_local_path(r"\\server\share\app.exe"));
        assert!(!is_safe_local_path(r"//server/share/app.exe"));
        assert!(!is_safe_local_path(r"\\?\UNC\server\share\app.exe"));
        assert!(!is_safe_local_path(r"\??\C:\Windows\System32\notepad.exe"));
        assert!(is_safe_local_path(r"C:\Windows\System32\notepad.exe"));

        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let dir = std::path::Path::new(&local).join("Microsoft").join("WindowsApps");
            if let Ok(entries) = std::fs::read_dir(&dir) {
                if let Some(first) = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
                {
                    let s = first.to_string_lossy().to_string();
                    assert!(is_safe_local_path(&s), "WindowsApps alias must pass local safety: {s}");
                }
            }
        }
    }
}
