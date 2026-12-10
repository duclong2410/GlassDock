# Changelog

All notable changes in **GlassDock** relative to upstream [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5` @ `bdf9e913df1f36c84f0d464f64036f033c696cfd`).

---

## [1.0.1] — 2026-12-10

### Security & Verification
- Closed privilege-separation gaps identified during independent IPC review of all `94` handlers in `src-tauri/src/commands.rs`: added explicit `require_window()` authorization to all `13` previously unguarded commands so **`94/94`** commands enforce caller-window origin checks (`INTERACTIVE_WINDOWS`, `OVERLAY_WINDOWS`, `ALL_WINDOWS`, in addition to `DOCK_ONLY`, `DOCK_OR_SETTINGS`, `DOCK_SETTINGS_SETUP`, and `toast`).
- Restricted `get_dock_layout`, `get_app_icon`, `get_layout`, `set_telemetry_demand`, `audio_state`, `search_hotkey_status`, `sun_times`, and `report_action` to `INTERACTIVE_WINDOWS`, blocking the minimal `toast` overlay window from probing icons/HWNDs, triggering layout AppBar recalculations, mutating SQLite migration state, or enabling background PDH polling.
- Added static Rust unit test `every_tauri_command_enforces_require_window` and expanded boundary coverage in `window_authorization_denies_toast_from_privileged_commands`.
- Updated `SECURITY.md`, `README.md`, `CHANGELOG.md`, and `HANDOFF.md` to document all `6` IPC scope constants and distinguish locally built/Defender-scanned GitHub Release binaries from reproducible CI-generated workflow artifacts.

---

## [1.0.0] — 2026-12-10

### Added & Rebranded
- Rebranded application as **GlassDock v1.0.0** (*Your desktop. Your glass. Your privacy.*), binary `glassdock.exe`, standalone sidecar `glassdock-guardian.exe`, identifier `com.glassdock.app`, session-local mutex `Local\GlassDockSingleInstanceMutex`, and isolated data directory `%APPDATA%\glassdock\glassdock.db`.
- Created original dark-blue, violet, silver, and translucent Liquid Glass visual identity (SVG/PNG logo, README banner, GitHub social preview, multi-resolution `icon.ico`, and 10 matching theme icon packs in `public/app-icons/` and `src-tauri/icons/themes/`).
- Added one-time copy-only migration (`migrate_from_lucent_safe`) for prior personal `%APPDATA%\lucent-safe` profiles without modifying or deleting upstream Lucent, WinGlass, or WinGloss data.
- Added GitHub Actions CI (`ci.yml`) and tag-based NSIS release packaging (`release.yml`), plus full documentation (`README.md`, `SECURITY.md`, `PRIVACY.md`, `PERFORMANCE.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `CREDITS.md`, `AGENTS.md`, `HANDOFF.md`).

### Security & Privacy Hardening
- Deleted 19 Rust modules and 15 frontend widget/service modules (`accounts.rs`, `secrets.rs`, `dpapi.rs`, `api_poller.rs`, `dxgi_capture.rs`, `screen_time.rs`, `clipboard.rs`, `recent.rs`, `win_key.rs`, `genie.rs`, `genie_funnel.rs`, `updater.rs`, `tasks.rs`, `uninstall.rs`, `prayer_times.rs`, `ical_parser.rs`, `liner.rs`, `media.rs`, and corresponding UI widgets/engines).
- Removed `reqwest`, `tauri-plugin-updater`, `ical`, `chrono-tz`, `@tauri-apps/plugin-opener`, and `@tauri-apps/plugin-updater`; patched `cookie` to `0.18.3`, `serde_json` to `1.0.157`, and `url` to `2.5.9`.
- Enforced strict non-null Tauri CSP, split `default.json` vs `toast.json` capabilities, initial per-window IPC origin enforcement (`require_window` directly on `81/94` commands, completed to `94/94` in `v1.0.1`), `Settings::sanitize()`, explicit `System32` executable paths, and secret redaction in local diagnostics.
- Validated local paths with `is_safe_local_path()` (blocking UNC, device paths, mapped remote drives, dangling symlinks, and script extensions) while preserving Windows 11 App Execution Aliases (`IO_REPARSE_TAG_APPEXECLINK`), `GetIDList` PIDL UNC/URI checks on `.lnk` targets, and `shell:AppsFolder\<AUMID>` launching.

### Stability, Core Fixes & Deferred Scope
- Fixed AppExecLink / protected `WindowsApps` path checks, packaged MSIX unpinned `launch_path`, case-insensitive pin/unpin/re-pin state synchronization (`pins:changed`), and `WindowPreviewCard` pure-DWM compositor thumbnails (with per-destination multi-monitor tracking).
- Fixed non-capture **Liquid Glass** via local static wallpaper refraction (`win32/wallpaper.rs` + WebGL2 shader) with manual **Glass Tint** customization, `WM_SYSCOLORCHANGE`/`WM_SETTINGCHANGE` handling, and Reset Defaults support.
- Improved **Guardian** recovery stability, NSIS preinstall/preuninstall modal-close retries, `next_vblank_ticks` O(1) zero-guard in `window_anim.rs`, and safe defaults (`taskbarMode: "native"`, `launchAtLogin: false`, `theme: "frosted"`, `windowAnimationEnabled: false`).
- **Known Scope / Deferred in v1.0.0:** Genie window animations (disabled in installed config; `innerPosition`/`innerSize` permissions intentionally omitted from `default.json` in this baseline), drag-to-pin Explorer shortcuts directly onto Dock icons, automatic wallpaper color adaptation, Windows Energy Saver integration, and commercial Authenticode binary signing.
