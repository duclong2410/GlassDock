//! Out-of-process taskbar guardian launcher & liveness tracking.
//!
//! Runs as an independent companion executable (`lucent-safe-guardian.exe`) so:
//! 1. Defender / Restart Manager / `taskkill /IM lucent-safe.exe` never mistake the guardian for the UI host.
//! 2. `taskbar::apply` refuses to hide the native Windows taskbar unless the guardian sidecar is alive.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, DETACHED_PROCESS};

static GUARDIAN_CHILD: Lazy<Mutex<Option<Child>>> = Lazy::new(|| Mutex::new(None));

fn guardian_exe_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    // Installed Tauri externalBin sits right beside lucent-safe.exe as lucent-safe-guardian.exe.
    let sibling = dir.join("lucent-safe-guardian.exe");
    if sibling.is_file() {
        return Some(sibling);
    }
    // Cargo target dev layout fallback: binaries/lucent-safe-guardian-x86_64-pc-windows-msvc.exe
    let target_triple = dir.join("lucent-safe-guardian-x86_64-pc-windows-msvc.exe");
    if target_triple.is_file() {
        return Some(target_triple);
    }
    None
}

/// Launch `lucent-safe-guardian.exe <pid>`. Failure is logged; `is_alive()` will report `false` so
/// `taskbar::apply` refuses to hide the native taskbar.
pub fn spawn() {
    let Some(guardian) = guardian_exe_path() else {
        super::exit_log("guardian: lucent-safe-guardian.exe not found next to lucent-safe.exe; taskbar hiding will stay locked to native");
        return;
    };
    let pid = std::process::id().to_string();
    let result = Command::new(&guardian)
        .arg(&pid)
        .creation_flags(CREATE_NO_WINDOW.0 | DETACHED_PROCESS.0)
        .spawn();
    match result {
        Ok(child) => {
            *GUARDIAN_CHILD.lock() = Some(child);
        }
        Err(err) => {
            super::exit_log(&format!("guardian: could not spawn {}: {err}", guardian.display()));
        }
    }
}

/// True only when our companion `lucent-safe-guardian.exe` child process is running.
pub fn is_alive() -> bool {
    let mut guard = GUARDIAN_CHILD.lock();
    let Some(child) = guard.as_mut() else {
        return false;
    };
    match child.try_wait() {
        Ok(None) => true,
        Ok(Some(_)) | Err(_) => {
            *guard = None;
            false
        }
    }
}
