//! Standalone out-of-process taskbar & appbar recovery guardian for Lucent Safe Edition.
//!
//! Waits on the parent `lucent-safe.exe` process handle (verified by full image path to defeat
//! Windows PID reuse). If the parent terminates abnormally or leaves `taskbar_state.json` behind,
//! immediately removes persisted appbars (validating HWND class) and restores the native taskbar.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use serde::Deserialize;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_REMOVE, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetClassNameW, IsWindow, SW_SHOWNA, ShowWindow,
};
use windows::core::{PWSTR, w};

#[derive(Deserialize)]
struct PersistedTaskbar {
    original_state: u32,
}

fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("lucent-safe")
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn find_taskbars() -> Vec<HWND> {
    let mut out = Vec::new();
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if !primary.is_invalid() {
                out.push(primary);
            }
        }
        let mut after: Option<HWND> = None;
        for _ in 0..64 {
            match FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) {
                Ok(hwnd) if !hwnd.is_invalid() => {
                    out.push(hwnd);
                    after = Some(hwnd);
                }
                _ => break,
            }
        }
    }
    out
}

fn restore_appbars(dir: &PathBuf) {
    let path = dir.join("appbars.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let hwnds = serde_json::from_str::<Vec<isize>>(&text).unwrap_or_default();
    for raw in hwnds {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        if hwnd.is_invalid() {
            continue;
        }
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                continue;
            }
            // Defeat HWND recycling: only remove windows matching our registered AppBar class.
            let mut class_buf = [0u16; 128];
            let len = GetClassNameW(hwnd, &mut class_buf);
            if len <= 0 {
                continue;
            }
            let class_name = from_wide(&class_buf[..len as usize]);
            if class_name == "LucentAppBarWindow" {
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: hwnd,
                    ..Default::default()
                };
                SHAppBarMessage(ABM_REMOVE, &mut abd);
            }
        }
    }
    let _ = std::fs::remove_file(path);
}

fn restore_taskbar(dir: &PathBuf) {
    let state_path = dir.join("taskbar_state.json");
    let previous = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|t| serde_json::from_str::<PersistedTaskbar>(&t).ok())
        .map(|p| p.original_state);

    let Some(original_state) = previous else {
        return;
    };

    let bars = find_taskbars();
    for &hwnd in &bars {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNA);
        }
    }

    if let Some(&primary) = bars.first() {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: primary,
            uCallbackMessage: 0,
            uEdge: 0,
            rc: RECT::default(),
            lParam: LPARAM(0),
        };
        let current = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32 };
        if current & ABS_AUTOHIDE != original_state & ABS_AUTOHIDE {
            abd.lParam = LPARAM((original_state & (ABS_AUTOHIDE | ABS_ALWAYSONTOP)) as isize);
            unsafe {
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
            }
        }
        // Only remove state file if shell is alive to receive ABM_SETSTATE.
        let _ = std::fs::remove_file(state_path);
    }
}

fn append_log(dir: &PathBuf, msg: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("exit.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "guardian: {msg}");
    }
}

fn matches_parent_binary(handle: windows::Win32::Foundation::HANDLE) -> bool {
    let Ok(guardian_exe) = std::env::current_exe() else {
        return false;
    };
    let Some(guardian_dir) = guardian_exe.parent() else {
        return false;
    };
    let expected = guardian_dir.join("lucent-safe.exe");
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
    if ok.is_err() || len == 0 {
        return false;
    }
    let actual = String::from_utf16_lossy(&buf[..len as usize]);
    let expected_str = expected.to_string_lossy();
    if expected.exists() {
        actual.eq_ignore_ascii_case(&expected_str)
    } else {
        // Dev fallback: accept `lucent-safe.exe` or `lucent.exe` only when matching the target binary name.
        PathBuf::from(&actual)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("lucent-safe.exe"))
    }
}

fn main() {
    let Some(pid) = std::env::args().nth(1).and_then(|a| a.parse::<u32>().ok()) else {
        return;
    };
    let dir = data_dir();
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            restore_appbars(&dir);
            restore_taskbar(&dir);
            return;
        };
        if !matches_parent_binary(handle) {
            let _ = CloseHandle(handle);
            append_log(&dir, &format!("refused pid {pid}: image path mismatch (possible PID reuse)"));
            return;
        }
        let waited = WaitForSingleObject(handle, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(handle, &mut code);
        let _ = CloseHandle(handle);
        if waited == WAIT_OBJECT_0 {
            let had_state = dir.join("taskbar_state.json").exists() || dir.join("appbars.json").exists();
            if code != 0 || had_state {
                append_log(&dir, &format!("parent pid {pid} exited code={code:#x} had_state={had_state}; repairing"));
                restore_appbars(&dir);
                restore_taskbar(&dir);
            }
        }
    }
}
