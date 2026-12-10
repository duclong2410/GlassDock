<p align="center">
  <img src="assets/branding/glassdock-banner.png" alt="GlassDock — Your desktop. Your glass. Your privacy." width="100%" />
</p>

<p align="center">
  <img src="assets/branding/glassdock-logo-512.png" alt="GlassDock logo" width="88" />
</p>

<p align="center">
  <strong>Your desktop. Your glass. Your privacy.</strong><br/>
  A privacy-focused, macOS-inspired floating dock for Windows 11.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-7C3AED.svg?style=flat-square" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2011%20x64-1D4ED8.svg?style=flat-square" alt="Platform: Windows 11 x64" />
  <a href="https://github.com/duclong2410/GlassDock/actions/workflows/ci.yml"><img src="https://github.com/duclong2410/GlassDock/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI Status" /></a>
  <a href="https://github.com/duclong2410/GlassDock/releases/tag/v1.0.1"><img src="https://img.shields.io/badge/Release-v1.0.1-4F46E5.svg?style=flat-square" alt="Release: v1.0.1" /></a>
</p>

---

**GlassDock** is an independent, unofficial privacy-hardened derivative of [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5`) built for Windows 11 using Tauri v2, Rust, React, TypeScript, and WebGL2.

All upstream cloud pollers, credential readers, telemetry hooks, desktop pixel capture, global low-level input hooks, and auto-updaters were removed at the source and dependency levels. What remains is a crisp, customizable glass dock focused on local desktop productivity and Windows taskbar safety.

> **Project Status:** GlassDock (`v1.0.1`, following the initial `v1.0.0` release) is published as a completed personal portfolio project rather than an actively maintained long-term product.

---

## Verified Features

- **Floating Glass Dock & Taskbar Replacement**
  - Pinned applications, running windows, Start menu launcher, and reserved desktop work area (`windowOverlap: reserve`) alongside `completely_hidden`, `autohide`, and `native` Windows taskbar modes.
  - Application launching, pinning, unpinning, and re-pinning via the Dock context menu, Search widget, or file picker, including support for Windows 11 App Execution Aliases (`IO_REPARSE_TAG_APPEXECLINK`) and Microsoft Store (`shell:AppsFolder\<AUMID>`) entries.
- **Liquid Glass & Themes**
  - 10 built-in color themes with matching vector/PNG tray icons, icon magnification, auto-hide, desktop-only mode, fullscreen hiding, and opt-in **Liquid Glass** refraction backed by local static wallpaper reading (`win32/wallpaper.rs`) plus manual **Glass Tint**, frost, corner radius, and specular refraction sliders.
- **Local Widgets & System Controls**
  - Search & inline Calculator, SMTC Media Player & Mini Player, Audio Volume & Per-App Mixer, Display Brightness, Battery status, CPU / GPU / RAM / Storage / Local Network telemetry, Microphone mute & peak meter (no audio capture), Wi-Fi & Bluetooth panels, Virtual Desktops switcher, USB Eject, Clock, Local Offline Calendar, Timer, Stopwatch, Pomodoro, World Clocks, Todos, Notes, Quick Folders, and System Tray overflow.
- **Windows Safety & Instant Recovery**
  - Standalone watchdog sidecar (`glassdock-guardian.exe`) that automatically repairs the native Windows taskbar and reserved AppBar space if `glassdock.exe` exits unexpectedly.
  - Global emergency restore hotkey (`Ctrl + Alt + Shift + R`), tray **Restore & Quit** action, and standalone [`scripts/emergency-restore-taskbar.ps1`](scripts/emergency-restore-taskbar.ps1).

---

## Screenshots

<p align="center">
  <img src="docs/screenshots/glassdock-desktop.png" alt="GlassDock floating Liquid Glass dock running on Windows 11 with pinned applications, Search, Media, CPU, Volume, Quick Toggles, Brightness, Battery, and Clock widgets" width="100%" />
  <br />
  <sub><em>GlassDock running on Windows 11 with the Liquid Glass dock, native taskbar hidden, application launcher, Search, Media, system telemetry, Quick Toggles, Brightness, Battery, and Clock widgets.</em></sub>
</p>

---

## Download & Installation

1. Open the [**GlassDock v1.0.1 Release**](https://github.com/duclong2410/GlassDock/releases/tag/v1.0.1) page.
2. Download `GlassDock_1.0.1_x64-setup.exe` and `SHA256SUMS.txt`.
3. Verify the installer SHA-256 checksum in PowerShell before running:
   ```powershell
   Get-FileHash .\GlassDock_1.0.1_x64-setup.exe -Algorithm SHA256
   ```
   Confirm the output hash matches the entry in `SHA256SUMS.txt`.
4. Run `GlassDock_1.0.1_x64-setup.exe` as your **standard Windows user** (per-user install into `%LOCALAPPDATA%\GlassDock`; Administrator privileges are not required).

> **Important Unsigned Binary & Provenance Disclosure:** Both the installer and application binaries are self-built without a commercial Authenticode code-signing certificate, so Windows SmartScreen may display an *"Unknown publisher"* warning. Release page assets (`GlassDock_1.0.1_x64-setup.exe` and `SHA256SUMS.txt`, as well as prior `v1.0.0`) were compiled locally via `scripts/safe-build.ps1` and scanned with Windows Defender prior to upload; GitHub Actions `release.yml` also produces independent unsigned CI workflow artifacts (`glassdock-windows-x64`) whose hashes correspond to their respective workflow run manifest. Always verify the SHA-256 checksum before executing.

---

## Usage & Customization

- **Safe First-Run Defaults:** Fresh installs start in `taskbarMode: "native"`, `launchAtLogin: false`, `theme: "frosted"`, `windowAnimationEnabled: false`, `ecoMode: true`, and `language: "en"` so your native taskbar stays visible until you choose to hide it.
- **Customizing Appearance:** Right-click the Dock background or tray icon → **Settings** to configure Dock theme, manual **Glass Tint**, frost level, icon magnification, auto-hide, fullscreen hiding, and screen space reservation (`windowOverlap`).
- **Managing Widgets & Pins:** Right-click a Dock slot → **Add Widgets** (`picker`), or right-click any app icon / Search result to **Pin** or **Unpin** applications.

---

## Emergency Taskbar Recovery

If the native Windows taskbar ever remains hidden:

1. **Emergency Hotkey (Recommended):** Press **`Ctrl + Alt + Shift + R`** — restores the native taskbar immediately and resets `taskbarMode` to `"native"`.
2. **System Tray Menu:** Right-click the GlassDock tray icon → **Restore Windows Taskbar** or **Restore & Quit**.
3. **Standalone PowerShell Recovery Script:**
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\emergency-restore-taskbar.ps1
   ```

---

## Uninstallation

1. Quit GlassDock via tray → **Restore & Quit** (this automatically restores the Windows taskbar).
2. Open **Windows Settings → Apps → Installed apps → GlassDock → Uninstall** (or run `"%LOCALAPPDATA%\GlassDock\uninstall.exe"`).
3. The NSIS uninstaller removes `%LOCALAPPDATA%\GlassDock\`, the Start Menu shortcut, and only GlassDock's own `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\GlassDock` startup entry without touching any other application or upstream Lucent/WinGlass data.
4. *(Optional)* To remove local settings, pins, notes, todos, and WebView2 cache, delete `%APPDATA%\glassdock` and `%LOCALAPPDATA%\com.glassdock.app`.

---

## System Requirements

- **OS:** Windows 11 x64 (tested on Windows 11 Home Build `26300`)
- **Runtime:** Microsoft Edge WebView2 Runtime (preinstalled on Windows 11)
- **Privileges:** Standard per-user account (no Administrator elevation required)

---

## Architecture & Tech Stack

- **Frontend:** React 18, TypeScript, Tailwind CSS, Vite, WebGL2 (`LiquidGlassCanvas`)
- **Backend & Shell:** Tauri v2, Rust, `windows-rs` (Win32, DWM, SMTC, WASAPI, PDH, WinRT Wi-Fi/Bluetooth), SQLite (`rusqlite`)
- **Recovery Sidecar:** Standalone Rust binary `glassdock-guardian.exe` spawned via Tauri `externalBin`

```mermaid
flowchart LR
  UI["React / TypeScript / WebGL2 UI\nStrict Non-Null CSP"] -->|"Least-Privilege Capabilities\n& 94/94 require_window() Guard"| Core["Rust / Tauri Core\ncommands.rs & AppState"]
  Core --> Win32["Win32 Native Layer\ntaskbar · sentinel · wallpaper · apps_enum"]
  Core --> DB[("SQLite Store\n%APPDATA%\\glassdock\\glassdock.db")]
  Core -->|"Monitors Parent PID"| Guardian["glassdock-guardian.exe\nIndependent Taskbar Recovery"]
  Sentinel["Hidden Sentinel Thread\nCtrl+Alt+Shift+R · WM_ENDSESSION"] --> Win32
```

---

## Benchmarks & Methodology

Observed measurements collected via [`scripts/benchmark-glassdock.ps1`](scripts/benchmark-glassdock.ps1) on commit **`c74eb11`** (Windows 11 Home `26300`, Intel Core i9-13900HX 24C/32T, 15.75 GiB RAM, Intel UHD 2560x1600 @ 240 Hz + NVIDIA RTX 4060 Laptop GPU; `taskbarMode = "native"`, `launchAtLogin = false`):

| Metric | Observed Measurement (`c74eb11`) | Notes |
|---|---:|---|
| **Warm Startup (3-run average)** | **584.3 ms** | `771 ms`, `475 ms`, `507 ms` (cold first-run WebView2 cache init was `4,038 ms`) |
| **Frosted Daily Working Set** | **171.10 MB** | 8-process tree total (App + Guardian + 6 WebView2 procs); Private Memory avg `229.68 MB` |
| **Liquid Glass Daily Working Set (`Eco ON`)** | **200.88 MB** | Peak `207.75 MB`; Private Memory avg `389.05 MB` settling to `~352 MB` (WebView2 ANGLE D3D11 buffers) |
| **Idle CPU (`LiquidGlass_EcoON_Daily`)** | **0.132%** | `0.068%` minimal layout; `0.148%` with Eco OFF |
| **Idle GPU (`LiquidGlass_EcoON_Daily`)** | **0.019%** | Sum of PDH `\GPU Engine(*)\Utilization Percentage`; reduced 64.8% vs Eco OFF (`0.054%`) |

> **Scope Disclaimer:** Full details and CSV/JSON methodology are documented in [`PERFORMANCE.md`](PERFORMANCE.md). These benchmarks were **not repeated** after the final branding, documentation, and `v1.0.1` IPC guard updates, were collected on an isolated Windows execution desktop (`WinSta0\exebox`), and no comparative superiority claim against upstream Lucent is made.

---

## Privacy & Security Design

See [`SECURITY.md`](SECURITY.md) and [`PRIVACY.md`](PRIVACY.md) for full details:

- **Hardened Attack Surface:** Zero AI CLI credential readers, zero DPAPI secret stores, zero `reqwest` HTTP clients (`cargo tree -i reqwest --locked` is empty on Windows), zero auto-updater, zero Screen Time/Clipboard/File-Shelf tracking, zero DXGI/`PrintWindow`/`BitBlt` screen pixel capture, zero `WH_KEYBOARD_LL`/`WH_MOUSE_LL` hooks, strict non-null Content Security Policy, and `94/94` IPC commands enforcing `require_window()`.
- **Path & Launch Validation:** Unindexed remote/UNC (`\\`), device (`\??\`), mapped network drives, and script extensions (`.bat`, `.ps1`, `.py`, `.vbs`, etc.) are blocked prior to Shell invocation while supporting Windows App Execution Aliases and Store AUMIDs.
- **Network Activity:** Across all benchmark and smoke test runs, `glassdock.exe` and `glassdock-guardian.exe` opened **`0` TCP sockets**. Standard Microsoft Edge `msedgewebview2.exe` runtime background connections (`:443` to Microsoft runtime endpoints) were observed separately at the WebView2 runtime layer, so GlassDock does **not** claim OS/runtime-wide zero packet activity.

---

## Known Limitations

- **Genie Window Animation Disabled & Deferred:** `windowAnimationEnabled` is disabled (`false`) in default installs and in the reference configuration; `capabilities/default.json` intentionally omits `core:window:allow-inner-position` / `allow-inner-size` used by per-icon screen rect sync, and Genie minimize/restore polish was deferred out of v1.0.0 scope.
- **Drag-to-Pin Deferred:** Dragging Explorer `.exe`/`.lnk` shortcuts over Dock icons to pin is deferred; use the Dock **Add application…** menu, Dock icon right-click, or Search widget to pin/unpin reliably.
- **Manual Glass Tint Only:** Automatic desktop wallpaper color adaptation and Windows Energy Saver integration were deferred. Customizing **Glass Tint** manually in Settings works cleanly.
- **Desktop Testing Limitations:** Automated tests inside `WinSta0\exebox` cannot inspect physical monitor rendering (`WinSta0\Default`), caused `live_packaged_aumid` to fail (`no packaged window open`), and skipped 3 destructive desktop/taskbar `#[ignore]` tests. See [`HANDOFF.md`](HANDOFF.md) for the exact verification ledger.
- **Unsigned Binaries:** Personal release builds carry no commercial Authenticode signature; verify SHA-256 checksums before running.

---

## Building from Source

**Prerequisites:** Windows 11 x64, Node.js 22+, Rust stable (MSVC toolchain), Windows SDK (`10.0.26100.0`+), NSIS 3.x, WebView2.

```powershell
git clone https://github.com/duclong2410/GlassDock.git
cd GlassDock

# Run frontend and security checks
npm ci --ignore-scripts
npx tsc --noEmit
npm run build

# Run Rust tests & Clippy
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -W clippy::all

# Full release & NSIS installer pipeline (requires cargo-audit and NSIS)
powershell -ExecutionPolicy Bypass -File .\scripts\safe-build.ps1
```

---

## Upstream Attribution & License

GlassDock is licensed under the **MIT License** ([`LICENSE`](LICENSE)).  
Copyright (c) 2026 Ayoub-Yone (upstream [Lucent](https://github.com/Ayoub-Yone/Lucent)), with GlassDock modifications preserving original copyright notices, Git commit history (`bdf9e913` baseline), and third-party notices in [`CREDITS.md`](CREDITS.md).
