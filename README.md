# GlassDock

**Your desktop. Your glass. Your privacy.**

GlassDock (`v1.0.0`) is a privacy-hardened, offline-first floating glass dock for **Windows 11**, derived from [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5`) under the **MIT License** ([LICENSE](LICENSE), [CREDITS.md](CREDITS.md)).

## Key Characteristics

- **Privacy & Security Hardened**: Removes AI CLI credential readers, DPAPI secret storage, cloud/weather/social/revenue pollers, Screen Time, Clipboard History, Recent Files, File Shelf, auto-updater, external URL/Bing fallbacks, custom CSS, global low-level keyboard/mouse hooks, and elevation/process-kill actions.
- **Smooth Glass & Animations**: Defaults to non-capture themes (`Frosted`), with opt-in **Liquid Glass** using safe local static-wallpaper refraction (`win32/wallpaper.rs`) and opt-in **macOS Genie** minimize/restore animations (`win32/window_anim.rs`) via pure DWM compositor thumbnails (zero pixel capture, zero global input hooks).
- **Windows Taskbar Safety**: Runs `glassdock.exe` alongside standalone `glassdock-guardian.exe`, isolates local data in `%APPDATA%\glassdock\glassdock.db` (copy-only one-time migration from prior `%APPDATA%\lucent-safe`), and restores the native taskbar automatically on exit, crash, or `Ctrl + Alt + Shift + R` (or `scripts/emergency-restore-taskbar.ps1`).

## Build

Requirements: Windows 11 x64, Node.js, Rust stable (MSVC), Windows SDK, NSIS, WebView2.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\safe-build.ps1
```
