# Changelog

All notable changes in **GlassDock v1.0.0** relative to upstream [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5` @ `bdf9e913df1f36c84f0d464f64036f033c696cfd`).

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
- Enforced strict non-null Tauri CSP, split `default.json` vs `toast.json` capabilities, per-window IPC origin enforcement (`require_window` across 94 commands), `Settings::sanitize()`, explicit `System32` executable paths, and secret redaction in local diagnostics.
- Validated local paths with `is_safe_local_path()` (blocking UNC, device paths, mapped remote drives, dangling symlinks, and script extensions) while preserving Windows 11 App Execution Aliases (`IO_REPARSE_TAG_APPEXECLINK`), `GetIDList` PIDL UNC/URI checks on `.lnk` targets, and `shell:AppsFolder\<AUMID>` launching.

### Stability, Core Fixes & Deferred Scope
- Fixed AppExecLink / protected `WindowsApps` path checks, packaged MSIX unpinned `launch_path`, case-insensitive pin/unpin/re-pin state synchronization (`pins:changed`), and `WindowPreviewCard` pure-DWM compositor thumbnails (with per-destination multi-monitor tracking).
- Fixed non-capture **Liquid Glass** via local static wallpaper refraction (`win32/wallpaper.rs` + WebGL2 shader) with manual **Glass Tint** customization, `WM_SYSCOLORCHANGE`/`WM_SETTINGCHANGE` handling, and Reset Defaults support.
- Improved **Guardian** recovery stability, NSIS preinstall/preuninstall modal-close retries, `next_vblank_ticks` O(1) zero-guard in `window_anim.rs`, and safe defaults (`taskbarMode: "native"`, `launchAtLogin: false`, `theme: "frosted"`, `windowAnimationEnabled: false`).
- **Known Scope / Deferred in v1.0.0:** Genie window animations (disabled in installed config; `innerPosition`/`innerSize` permissions intentionally omitted from `default.json` in this baseline), drag-to-pin Explorer shortcuts directly onto Dock icons, automatic wallpaper color adaptation, Windows Energy Saver integration, and commercial Authenticode binary signing.
