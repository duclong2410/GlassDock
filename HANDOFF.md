# HANDOFF.md — GlassDock v1.0.0 (Phase 1 -> Phase 2)

- **Product**: GlassDock `v1.0.0` (*Your desktop. Your glass. Your privacy.*)
- **Platform**: Windows 11 x64 (`com.glassdock.app`, `%APPDATA%\glassdock\glassdock.db`)
- **Upstream Baseline**: `Ayoub-Yone/Lucent` `v2.1.5` (`bdf9e913df1f36c84f0d464f64036f033c696cfd`)
- **Branch State**: `safe-edition` & `main` fast-forwarded to current verified baseline on top of upstream history (MIT License & `CREDITS.md` preserved).

---

## 1. Phase 1 Summary (Completed)

1. **Security & Privacy Hardening (`3b99015`, `6a77562`, `83332b9`, `2aad0cf`, `862b50a`)**:
   - Deleted 19 risky/telemetry Rust modules and 15 frontend widget/automation/cloud modules (`screen_time`, `accounts`, `dpapi`, `secrets`, `api_poller`, `dxgi_capture`, `win_key`, `genie_funnel`, `updater`, `reqwest`, Weather/Social/AI/Clipboard/Recent/Shelf, etc.).
   - Applied strict non-null CSP, split capabilities (`default.json`/`toast.json`), `require_window` authorization across `94` IPC commands, `Settings::sanitize()`, explicit `System32` paths, `Local\GlassDockSingleInstanceMutex`, and standalone `glassdock-guardian` sidecar.
   - Patched dependencies (`cookie 0.18.2 -> 0.18.3` for `RUSTSEC-2026-0594`, `serde_json 1.0.157`, `url 2.5.9`).
2. **P0 Functional Fixes (`c3462ac`)**:
   - Fixed App Execution Alias (`IO_REPARSE_TAG_APPEXECLINK`) and protected `WindowsApps` local-path checks while retaining strict UNC/device/symlink blocks.
   - Handled packaged/advertised `.lnk` shortcuts (`GetIDList` UNC validation via `SHGetNameFromIDList`), fixed Store/MSIX `list_apps()` `launch_path` (`shell:AppsFolder\<aumid>`), raised `LAUNCH_TIMEOUT` to `5s`, wired OS `DragDrop` allowlist recording, and fixed case-insensitive unpin -> repin roundtrips + `"pins:changed"` events.
3. **240 Hz Animations & Liquid Glass Polish (`4438bd1`)**:
   - Adaptive DWM Genie strip budget (`16..=32` strips; `27` strips on 240 Hz), `RESTORE_EASE`, `hold_and_fade(70ms, 80ms)` DWM opacity ramp (zero pixel capture).
   - Dedicated `SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART..END)` (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`) for native window minimize animations + `set_dock_icon_rects` Dock icon target sync + animated `WindowPreviewCard` minimize/restore.
   - Released temporary 2D `getImageData` canvas storage in `LiquidGlassCanvas.tsx`.
4. **Rebranding, Migration & Installation (`c74eb11`, `b3f7573`)**:
   - Full GlassDock v1.0.0 branding, `glassdock.exe`, `glassdock-guardian.exe`, `com.glassdock.app`, `%APPDATA%\glassdock\glassdock.db`, copy-only one-time `migrate_from_lucent_safe()`, modal-safe NSIS hooks.
   - Uninstalled prior `Lucent Safe Edition` per-user build, installed `GlassDock v1.0.0` per-user with daily settings preserved (`completely_hidden`, `launchAtLogin: true`, `liquid-glass`, `genie`, `ecoMode: true`, `windowOverlap: "reserve"`, 10 widgets, 12 pins), and registered `HKCU\...\Run\GlassDock`.
5. **Reproducible Benchmarks (`24d4584` + [`PERFORMANCE.md`](PERFORMANCE.md))**:
   - Measured warm startup (`584.3 ms` avg), `0` app TCP sockets, Working Set `~171 MB` (Frosted) / `~201 MB` (Liquid Glass), `0.132%` idle CPU, `0.019%` idle PDH GPU, zero leak across 60s stability run (note higher WebView2 GPU Private Memory commit `~352–389 MB` when Liquid Glass WebGL2 is active).

---

## 2. Verification Ledger

### Passed & Verified Locally (Host Windows 11 Home `26300`, Defender + VBS `2` Active)
- `npm ci --ignore-scripts`: **PASS** (52 packages, `0` vulnerabilities).
- `npx tsc --noEmit` & `npx vite build`: **PASS** (`2,150` modules at `c74eb11`; no code changes to `src/` after).
- `cargo test --manifest-path src-tauri/Cargo.toml --lib --locked`: **PASS** (`148 passed; 0 failed; 8 ignored`).
- Safe subset of `#[ignore]` hardware tests (5 run): **4 PASS** (`live_window_aumids`, `nearby_scan_returns_in_time`, `live_keyboard_layouts`, `live_pdh_sample`).
- `cargo clippy --all-targets -- -W clippy::all`: **PASS** (exit `0`, 0 errors; non-fatal warnings).
- `cargo audit`: **PASS** (`0` vulnerabilities in `src-tauri/Cargo.lock` and `src-tauri/guardian/Cargo.lock`; `10` allowed unmaintained/unsound/yanked warnings retained for non-Windows transitive crates / `chrono`).
- Release Build + NSIS Installer + Binary Diff + Windows Defender (`MpCmdRun.exe -Scan -ScanType 3`): **PASS** (`0` threats on `glassdock.exe`, `glassdock-guardian.exe`, `GlassDock_1.0.0_x64-setup.exe`, and installed `%LOCALAPPDATA%\GlassDock\*.exe`; installed `glassdock.exe` differs from unbundled binary only by the standard 3-byte `__TAURI_BUNDLE_TYPE_VAR_NSS` marker).
- Guardian Crash Recovery & Network Separation (post-install smoke test on temporary `native` profile): **PASS** (`2` app procs + `6` WebView2 procs, `0` app TCP sockets, force-killing `glassdock.exe` caused `glassdock-guardian.exe` to repair and exit cleanly).

### Unfinished, Blocked, or Environment-Limited Checks (Important for Phase 2)
1. **Isolated Execution Desktop (`WinSta0\exebox`) Limitation**: Automated runs could not render or observe `WinSta0\Default` directly (`Shell_TrayWnd` visibility, live DPI/multi-monitor/fullscreen switching, real Genie frame pacing on physical 240 Hz OLED/IPS panel, Start Menu / tray context menu interactions, `Ctrl+Alt+Shift+R` hotkey). Physical-desktop manual acceptance is still pending.
2. **`live_packaged_aumid` (`#[ignore]`)**: **FAILED** in `exebox` (`no packaged window open`) because no Store/MSIX app window is open inside the isolated headless desktop.
3. **3 Skipped `#[ignore]` Tests**: Intentionally skipped because they mutate desktop/taskbar state or require interactive `Shell_TrayWnd`/`Progman` (`the_desktop_layout_round_trips`, `live_desktop_icons_survive_an_auto_hide_flip`, `open_and_quit_act_on_the_app_never_on_the_shell`).
4. **`scripts/verify-e2e.mjs`**: Not executed in Phase 1.
5. **Final `scripts/check-*.mjs` Re-Run Post-`24d4584`**: A glob run of `scripts\*.mjs` inadvertently launched `scripts/dev-isolated.mjs` (`tauri dev`) and had to be cancelled (the dev process + `.dev-data` were cleaned up without touching the installed release). All `6` unit check scripts previously passed **6/6** on commit `c74eb11` (no JS/TS source changes since `c74eb11`).
6. **Independent Subagent Review Scope**: Formal static review by independent subagent completed at `2aad0cf`; subsequent commits (`862b50a` through `HEAD`) were verified via compiler, tests, `cargo audit`, Clippy, Defender, runtime checks, and self-review.

---

## 3. Known Limitations & Residual Risks

- **`SEC-18` (Accepted Local Risk)**: Local `notes`, `todos`, and `local_events` reside in plaintext `%APPDATA%\glassdock\glassdock.db` protected by Windows per-user ACLs.
- **`SEC-23` (Accepted Local Risk)**: Self-built personal binaries/installer have no commercial Authenticode certificate (verified via SHA-256 + Windows Defender).
- **`SEC-30` (Accepted Dependency Risk)**: `chrono@0.4.45` (`RUSTSEC-2026-0543` unmaintained warning) remains for local time formatting (`cargo audit` exits `0`).
- **Liquid Glass Virtual Memory Commit**: WebView2 ANGLE D3D11 buffers raise committed Private Memory (`352–389 MB` avg, `478 MB` startup peak) while Working Set stays `~201 MB` (Frosted stays lower at `171 MB` WS / `230 MB` PM).

---

## 4. Phase 2 Suggested Focus for Codex

1. **Branding & Visual Assets**: Integrate final GlassDock custom logo, tray icon, taskbar/dock icon assets, installer wizard/header bitmaps, and Store/manifest visual polish (replacing any generic/placeholder icons).
2. **Physical Desktop Polish & Testing**:
   - Run `live_packaged_aumid` with a Store/MSIX app open on `WinSta0\Default`.
   - Independently execute the 6 `scripts/check-*.mjs` scripts and evaluate `scripts/verify-e2e.mjs`.
   - Tune WebGL2 shader / Genie timing if user feedback on 240 Hz physical display shows stutter, without exceeding `PERFORMANCE.md` memory/CPU budgets or weakening security invariants.
3. **Phase 2 Regression Checks**: Re-run `npx tsc --noEmit`, `cargo test --lib --locked`, `cargo clippy`, `cargo audit`, and `scripts/safe-build.ps1` after every change.
