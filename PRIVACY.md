# Privacy Policy & Data Handling

**GlassDock** (`v1.0.0`) is designed to run **offline-first** on Windows 11 with zero telemetry, zero analytics, zero crash-report uploads, and zero third-party API integrations.

---

## 1. What Was Explicitly Removed from Upstream Lucent

To eliminate background data collection and credential access, GlassDock removed all of the following upstream modules from both the compiled Rust binary and TypeScript frontend:

- **AI CLI & Account Credential Readers:** Removed Codex CLI, Gemini CLI, Claude Code token/OAuth readers, DPAPI secret stores, and account login flows (`accounts.rs`, `secrets.rs`, `dpapi.rs`).
- **Activity & Content Tracking:** Removed 24/7 UI Automation window-title and browser-URL tracking (`screen_time.rs`), Clipboard History recording (`clipboard.rs`), Recent Files (`recent.rs`), and File Shelf.
- **Screen Pixel Capture & Global Input Hooks:** Removed DXGI `DuplicateOutput` desktop capture (`dxgi_capture.rs`), `PrintWindow`/`BitBlt` thumbnail bitmaps, `PanelBackdrop` capture, `WH_KEYBOARD_LL` Windows-key hook (`win_key.rs`), and `WH_MOUSE_LL` (`genie_funnel.rs`).
- **External Network Integrations & Auto-Updater:** Removed `reqwest`, Open-Meteo weather polling, GitHub/Dev/Social/Gmail/Revenue widgets, ICS URL fetching, remote media frames (`wgmedia://`), Bing web-search fallback, and `tauri-plugin-updater`.

---

## 2. Local Data Stored on Your PC

All persistent state is stored strictly per-user inside Windows-ACL-protected directories:

| Location | Contents | Purpose |
|---|---|---|
| `%APPDATA%\glassdock\glassdock.db` | Settings JSON, widget layout, pinned shortcuts, local app index, local notes, todos, and offline calendar events | Application configuration & local widgets |
| `%APPDATA%\glassdock\icon_cache\` | Cached extracted PNG app icons (capped at 200 files) | Fast dock icon rendering without repeated Shell lookups |
| `%APPDATA%\glassdock\taskbar_state.json`, `appbars.json`, `exit.log` | Temporary taskbar visibility & AppBar restoration metadata and local exit diagnostics (`64 KB` cap; secrets redacted in diagnostics) | Crash recovery via `glassdock-guardian.exe` |
| `%LOCALAPPDATA%\com.glassdock.app\EBWebView\` | Standard Microsoft Edge WebView2 user-data directory | Rendering GlassDock's local UI |

**Profile Isolation & Migration:** GlassDock does **not** touch, migrate from, or uninstall upstream `Lucent`, `WinGlass`, or `WinGloss` installations. One-time copy-only migration (`migrate_from_lucent_safe`) applies only if a personal `%APPDATA%\lucent-safe\lucent-safe.db` profile already exists and `%APPDATA%\glassdock\glassdock.db` does not.

---

## 3. Hardware Sensors & Read-Only System APIs

GlassDock reads local OS hardware/system status strictly for on-screen Dock widgets (never transmitted off the device):

- **Microphone Widget (`win32/microphone.rs`):** Queries WASAPI mute state and audio peak meter level only (`IAudioCaptureClient` recording is not used; no audio samples are recorded or stored).
- **System Telemetry (`win32/telemetry.rs`):** Queries local CPU, PDH GPU/VRAM counters, RAM, storage, battery percentage, Wi-Fi/Bluetooth adapter state, and local network interface throughput bytes via Win32/WinRT APIs.
- **Liquid Glass Wallpaper Refraction (`win32/wallpaper.rs`):** Reads the static local wallpaper file path configured in Windows (local disk path check `<= 20 MB`, strict image magic-byte check) rather than capturing live screen pixels.

---

## 4. Network Behavior & WebView2 Distinction

- **GlassDock Binaries (`glassdock.exe`, `glassdock-guardian.exe`):** Opened **`0` outbound TCP sockets** during reproducible startup, idle, theme, and 60-second stability checks on build `c74eb11`.
- **Microsoft WebView2 (`msedgewebview2.exe`):** Because GlassDock renders inside Microsoft's Edge WebView2 runtime, the OS WebView2 subprocesses may establish background HTTPS (`:443`) runtime connections to Microsoft infrastructure endpoints during initialization. Accordingly, GlassDock classifies itself as **application-level offline** rather than claiming system-wide zero OS/WebView2 traffic.
