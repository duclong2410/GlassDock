# Security Policy

## Scope & Portfolio Maintenance Notice

GlassDock (`v1.0.0`) is published as a completed personal portfolio derivative of [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5`) under the MIT License and is not actively maintained as a commercial security-supported product. Still, security issues discovered in the repository can be documented responsibly.

---

## Security Architecture Summary

GlassDock applies defense-in-depth hardening over its upstream baseline (`v2.1.5` @ `bdf9e913`):

1. **Strict Content Security Policy & Isolated Capabilities**
   - Non-null CSP enforced in [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) (`default-src 'self'`, `script-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'`).
   - Least-privilege Tauri v2 capabilities split across [`default.json`](src-tauri/capabilities/default.json) and [`toast.json`](src-tauri/capabilities/toast.json).
   - Every IPC command enforces window-origin authorization via `require_window()` in [`src-tauri/src/commands.rs`](src-tauri/src/commands.rs) (`DOCK_ONLY`, `DOCK_OR_SETTINGS`, `DOCK_SETTINGS_SETUP`, `INTERACTIVE_WINDOWS`).

2. **Path Validation & Launch Allowlists (`SEC-01`, `SEC-06`, `SEC-15`)**
   - Removed elevation (`launch_app_admin` / `runas`), external app uninstallers (`uninstall.rs`), and process-termination tools (`tasks.rs`).
   - All target launches, pins, shortcut resolutions, and wallpaper paths are checked via `is_safe_local_path()` (`src-tauri/src/win32/mod.rs`), rejecting UNC shares (`\\`, `//`), extended UNC/device paths (`\??\`, `\\?\UNC\`), mapped network drives (`DRIVE_REMOTE`), dangling symlinks, and dangerous script/installer extensions while safely allowing Windows 11 App Execution Aliases (`IO_REPARSE_TAG_APPEXECLINK`) and Microsoft Store AUMIDs (`shell:AppsFolder\<AUMID>`).
   - `IShellLinkW::GetIDList` parsing names are additionally checked by `is_safe_pidl_parsing_name()` to reject UNC or URI targets on MSI-advertised / Store `.lnk` shortcuts.

3. **Zero Removed Attack Surfaces**
   - Deleted 19 Rust modules and 15 frontend widget/service modules covering AI CLI credential parsing, DPAPI secret storage, `reqwest` external HTTP polling, `tauri-plugin-updater`, UIA Screen Time, Clipboard History, Recent Files, DXGI desktop capture, `PrintWindow`/`BitBlt` previews, `WH_KEYBOARD_LL`, `WH_MOUSE_LL`, and Custom CSS injection.

4. **Windows Process & Taskbar Safety**
   - Session-local single-instance mutex (`Local\GlassDockSingleInstanceMutex` instead of `Global\`).
   - Standalone `glassdock-guardian.exe` sidecar repairs taskbar visibility (`Shell_TrayWnd`, `Secondary Tray`, `StuckRects3`) and work-area AppBars if the main binary terminates unexpectedly.
   - System executables (`explorer.exe`, `shutdown.exe`, `wt.exe`) resolve via explicit `%SystemRoot%\System32` / `%LOCALAPPDATA%\Microsoft\WindowsApps` paths.

---

## Known Accepted Residual Risks & Binary Signing Disclosure

- **Unsigned Binaries (`SEC-23`):** Release binaries (`glassdock.exe`, `glassdock-guardian.exe`, `GlassDock_1.0.0_x64-setup.exe`) are **not** Authenticode-signed. Always verify SHA-256 hashes from `SHA256SUMS.txt` on the GitHub Release before running.
- **Local SQLite Storage (`SEC-18`):** User preferences, pinned apps, notes, todos, and offline calendar events are stored in plaintext SQLite at `%APPDATA%\glassdock\glassdock.db`, protected solely by standard Windows per-user filesystem ACLs.
- **Transitive Dependency Advisories (`SEC-30`):** `cargo audit` passes with **0 vulnerabilities** (`cookie` patched to `0.18.3` for `RUSTSEC-2026-0594`, `serde_json` `1.0.157`, `url` `2.5.9`). `10` non-vulnerability `cargo-audit` warnings remain allowed (primarily `chrono@0.4.45` `RUSTSEC-2026-0543` unmaintained warning and non-Windows transitive Linux crates in `Cargo.lock`).

---

## Reporting a Security Concern

Because this repository is an archived portfolio release rather than a serviced product, do not share active exploit payloads publicly if avoidable; please open a minimal issue summary on [GitHub Issues](https://github.com/duclong2410/GlassDock/issues) referencing the affected file and version (`v1.0.0`).
