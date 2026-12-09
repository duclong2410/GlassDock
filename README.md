# Lucent Safe Edition

> **Personal Hardened Build Notice**: This is a personal hardened, offline-first customization (`Lucent Safe Edition`) derived from [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) `v2.1.5` under the MIT License (`LICENSE`, `CREDITS.md`). It is **not** an official upstream release, removes cloud providers, credential readers, telemetry trackers, global low-level hooks, updater, and screen capture, and isolates all data to `%APPDATA%\lucent-safe`.

## What Changed in Safe Edition

- **Privacy & Security**: Removed AI usage credential readers, DPAPI secret storage, cloud/revenue/social/weather/prayer pollers, Screen Time, Clipboard History, Recent Files, File Shelf, auto-updater, remote URL/Bing fallbacks, custom CSS, and admin elevation / process kill / external uninstaller actions.
- **Safe Aesthetics**: Defaults to non-capture `Frosted` appearance; opt-in `Liquid Glass` / `Matte Liquid Glass` uses local static desktop wallpaper refraction (`win32/wallpaper.rs`) instead of DXGI screen capture, and opt-in `Genie` window animations (`win32/window_anim.rs`, off by default) use pure DWM compositor thumbnails on dock clicks without `WH_MOUSE_LL` or `PrintWindow`.
- **Windows Safety & Isolation**: Separate binary `lucent-safe.exe`, identifier `com.local.lucent-safe`, isolated data folder `%APPDATA%\lucent-safe`, per-user NSIS installer, standalone `lucent-safe-guardian.exe` sidecar, native taskbar default (`taskbar_mode = "native"`), autostart disabled (`launch_at_login = false`), and `Ctrl + Alt + Shift + R` emergency taskbar recovery.

## Build & Verify (Isolated Windows VM)

Requirements: Windows 10/11 x64, Node 20+, Rust stable (MSVC), Windows SDK, WebView2.

```powershell
pwsh -File scripts/safe-build.ps1
```

Press **Ctrl + Alt + Shift + R** at any time (or run `scripts/emergency-restore-taskbar.ps1`) to restore the native Windows taskbar immediately.

## Sensitive System APIs Used by Safe Edition

| API | Why | When |
|---|---|---|
| `SetWinEventHook` (out of process) | Detect foreground/fullscreen apps for auto-hide. | Always while dock runs |
| `DwmRegisterThumbnail` / `DwmUpdateThumbnailProperties` | Live taskbar hover previews and opt-in dock-click window animations. | Hover previews / opt-in animation |
| `SHAppBarMessage` + standalone `lucent-safe-guardian.exe` | Appbar desktop reservation and guaranteed taskbar restore on crash/exit. | When user enables hidden taskbar mode |
| Registry `NotifyIconSettings` / `TrayNotify\IconStreams` | List hidden notification-area icons. | When the `^` tray chevron opens |
| SetupAPI, `DeviceIoControl`, `CM_Request_Device_EjectW` | List USB drives and safely eject hardware. | When USB Eject widget is used |
