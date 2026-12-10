# HANDOFF.md — GlassDock v1.0.0 (Development Complete)

- **Status**: **Development Complete (`v1.0.0` Portfolio Baseline)**
- **Product**: GlassDock `v1.0.0` — *Your desktop. Your glass. Your privacy.*
- **Platform**: Windows 11 x64 (`com.glassdock.app`, `%APPDATA%\glassdock\glassdock.db`)
- **Upstream Baseline**: `Ayoub-Yone/Lucent` `v2.1.5` (`bdf9e913df1f36c84f0d464f64036f033c696cfd`, MIT License & `CREDITS.md` preserved)
- **Verified Code & Release Baseline**: Base hardening & logic frozen at `dabb314a15eea1023474da473cbc328ca5cf8193`; final `v1.0.0` release rebuilt only to embed original GlassDock branding icons into the application & NSIS installer (no runtime code changes after `dabb314`).

---

## 1. Completed Scope Summary

1. **Security & Privacy Hardening (`3b99015`, `6a77562`, `83332b9`, `2aad0cf`, `862b50a`)**:
   - Deleted 19 telemetry/credential/capture/hook Rust modules and 15 external/tracker frontend modules (`screen_time`, `accounts`, `dpapi`, `secrets`, `api_poller`, `dxgi_capture`, `win_key`, `genie_funnel`, `updater`, `reqwest`, Weather/Social/AI/Clipboard/Recent/Shelf, etc.).
   - Enforced non-null CSP, split capabilities (`default.json` vs `toast.json`), `require_window` authorization across `94` IPC commands, `Settings::sanitize()`, explicit `System32` paths, `Local\GlassDockSingleInstanceMutex`, and standalone `glassdock-guardian` sidecar.
   - Patched dependencies (`cookie 0.18.3`, `serde_json 1.0.157`, `url 2.5.9`); `cargo audit` exits `0` (`0` vulnerabilities).
2. **Core App Launching, Pinning & Unpinning (`c3462ac`)**:
   - Fixed App Execution Alias (`IO_REPARSE_TAG_APPEXECLINK`) and protected `WindowsApps` local-path handling while retaining strict UNC/device/symlink blocks.
   - Handled packaged/advertised `.lnk` targets (`GetIDList` UNC validation), Store/MSIX `shell:AppsFolder\<aumid>` `launch_path`, raised `LAUNCH_TIMEOUT` to `5s`, wired OS `DragDrop` path recording, and fixed case-insensitive pin/unpin/re-pin state + `"pins:changed"` events.
3. **240 Hz Animations & Liquid Glass Hardening (`4438bd1`, `dabb314`)**:
   - Added pure DWM compositor thumbnail animation engine (`win32/window_anim.rs`) with `16..=32` strip budget, O(1) `next_vblank_ticks` zero-guard, `RESTORE_EASE`, and `hold_and_fade`.
   - Added static local wallpaper refraction (`win32/wallpaper.rs` + `LiquidGlassCanvas.tsx` WebGL2 shader with manual `Glass Tint` customization), `WM_SYSCOLORCHANGE`/`WM_SETTINGCHANGE` listeners, and Settings `glassTint: "clear"` reset.
4. **Rebranding, Migration & Reproducible Benchmarks (`c74eb11`, `b3f7573`, `24d4584`, `PERFORMANCE.md`)**:
   - Full GlassDock branding, copy-only `%APPDATA%\lucent-safe` -> `%APPDATA%\glassdock\glassdock.db` migration, modal-safe NSIS hooks, and `PERFORMANCE.md` benchmarks (`584.3 ms` warm startup avg, `0` app TCP sockets, `~171 MB` Frosted / `~201 MB` Liquid Glass Working Set, `0.132%` idle CPU, `0.019%` idle GPU, zero leak across 60s stability run).

---

## 2. Final Acceptance & Verification Results

### Verified Passed
- **Physical Desktop Acceptance (Confirmed by User)**: Pinning and unpinning confirmed working correctly, alongside app launching, Liquid Glass with manual Glass Tint customization, Battery & local system widgets, settings migration, startup persistence, taskbar hiding (`completely_hidden`) + reserve work area, and Guardian crash recovery.
- **Automated Checks at Code Baseline `dabb314`**:
  - Explicit JS checks (`6/6`): `check-ambient.mjs`, `check-calc.mjs`, `check-dock-apps.mjs`, `check-glass.mjs`, `check-recipes.mjs`, `check-search.mjs` — **PASS**.
  - Frontend & Supply Chain: `npm ci --ignore-scripts` (`52` pkgs, `0` vulns); `tsc --noEmit` & `vite build` (`2,150` modules).
  - Rust Unit Tests (`cargo test --lib --locked`): **`151 passed; 0 failed; 8 ignored`** (`5.37s`).
  - Safe `#[ignore]` Hardware Subset (`4` run explicitly): `live_window_aumids` PASS, `nearby_scan_returns_in_time` PASS (`0` nearby / `6` paired; note 1 transient WinRT `CO_E_SERVER_STOPPING` occurred once during <1s back-to-back restarts), `live_keyboard_layouts` PASS, `live_pdh_sample` PASS.
  - Clippy & Audit: `cargo clippy --all-targets -- -W clippy::all` (`0` errors); `cargo audit` (`0` vulnerabilities in `src-tauri` & `guardian`).
  - Release Installer, Diff & Windows Defender: Final branding build produced `glassdock.exe` (`11,489,280` B, SHA-256 `BCF8C94361A3264E9E1B16D6CC8A81C6CBBC7F2325806970AB8C65C91124B9E6`), `glassdock-guardian.exe` (`217,088` B, SHA-256 `5930CC79521503911ED69B086B2842FA1916E8BE7CD404F60554F70F4425E3D8`), and `GlassDock_1.0.0_x64-setup.exe` (`4,346,974` B, SHA-256 `CBE55F133F23DFB83C931B857AA95E0120647E13287F4A1F72C4A11EE9D692D2`); `MpCmdRun.exe -Scan -ScanType 3` found **0 threats** on all final binaries (`RT/BM/IOAV = True`, `VBSStatus = 2`).
  - Installed Config & Recovery Smoke Test (on `dabb314` build): `0` app TCP sockets on live process tree; Guardian repaired cleanly on simulated parent crash (installed binary differs from unbundled `dabb314` binary only at the 3-byte `__TAURI_BUNDLE_TYPE_VAR_NSS` marker); `windowAnimationEnabled` set to `false` in installed `%APPDATA%\glassdock\glassdock.db`.

---

## 3. Remaining Known Limitations & Deferred Features

1. **Genie Window Animation (Disabled & Deferred)**: Window minimize/restore animations are disabled in the installed user configuration (`windowAnimationEnabled = false`) and removed from v1.0.0 release requirements (the least-privilege `capabilities/default.json` at `dabb314` omits `core:window:allow-inner-position` / `allow-inner-size` used by `PinnedRunningApps.tsx::screenOrigin()`).
2. **Drag-to-Pin `.exe`/`.lnk` onto Dock (Deferred)**: Dragging Explorer shortcuts directly over Dock icons to pin is deferred; pinning/unpinning works reliably via Dock context menu, Search, and `Add application...`.
3. **Automatic Wallpaper Color Adaptation (Deferred)**: Dynamic background-color adaptation is deferred as a non-requirement; manual **Glass Tint** customization works.
4. **Test Environment & Coverage Notes**:
   - `live_packaged_aumid` (`#[ignore]`) failed inside isolated `exebox` (`no packaged window open`) where no interactive Store/MSIX app window was open.
   - `3` destructive/shell-mutating `#[ignore]` tests (`the_desktop_layout_round_trips`, `live_desktop_icons_survive_an_auto_hide_flip`, `open_and_quit_act_on_the_app_never_on_the_shell`) were skipped intentionally.
   - `scripts/verify-e2e.mjs` was not executed; benchmarks were not repeated after `24d4584`.
   - Independent reviews covered `2aad0cf` (`14a70255`) and `2aad0cf..04d9aaa` (`05d05fef`); `dabb314` remediations were verified via new unit tests, explicit `check-*.mjs`, `safe-build.ps1`, Defender scan, and Guardian smoke test.
5. **Accepted Security Residual Risks**:
   - `SEC-18`: Local `notes`, `todos`, and `local_events` stay plaintext in `%APPDATA%\glassdock\glassdock.db` under per-user Windows ACLs.
   - `SEC-23`: Self-built personal binaries have no commercial Authenticode signature (verified via SHA-256 & Windows Defender).
   - `SEC-30`: `chrono@0.4.45` (`RUSTSEC-2026-0543` unmaintained warning; `cargo audit` exits `0`).
   - Liquid Glass WebView2 ANGLE D3D11 surfaces increase committed Virtual Private Memory (`~352–389 MB`) while Working Set remains `~201 MB` (`Frosted`: `~171 MB` WS / `~230 MB` PM).
