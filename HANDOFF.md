# HANDOFF.md — GlassDock v1.0.0 (Phase 2 Stabilization & Release Readiness)

- **Product**: GlassDock `v1.0.0` (*Your desktop. Your glass. Your privacy.*)
- **Platform**: Windows 11 x64 (`com.glassdock.app`, `%APPDATA%\glassdock\glassdock.db`)
- **Upstream Baseline**: `Ayoub-Yone/Lucent` `v2.1.5` (`bdf9e913df1f36c84f0d464f64036f033c696cfd`, MIT License & `CREDITS.md` preserved)

---

## 1. Completed Work Summary (Phase 1 + Phase 2 Stabilization)

1. **Security & Privacy Hardening (`3b99015`, `6a77562`, `83332b9`, `2aad0cf`, `862b50a`)**:
   - Deleted 19 telemetry/credential/capture/hook Rust modules and 15 external/tracker frontend modules (`screen_time`, `accounts`, `dpapi`, `secrets`, `api_poller`, `dxgi_capture`, `win_key`, `genie_funnel`, `updater`, `reqwest`, Weather/Social/AI/Clipboard/Recent/Shelf, etc.).
   - Applied strict non-null CSP, split capabilities (`default.json`/`toast.json`), `require_window` authorization across `94` IPC commands, `Settings::sanitize()`, explicit `System32` paths, `Local\GlassDockSingleInstanceMutex`, and standalone `glassdock-guardian` sidecar.
   - Patched dependencies (`cookie 0.18.2 -> 0.18.3` for `RUSTSEC-2026-0594`, `serde_json 1.0.157`, `url 2.5.9`).
2. **Core App Launching, Pinning & Re-Pinning (`c3462ac`)**:
   - Fixed App Execution Alias (`IO_REPARSE_TAG_APPEXECLINK = 0x8000001B`) and protected `WindowsApps` local-path handling while retaining strict UNC/device/symlink blocks.
   - Handled packaged/advertised `.lnk` shortcuts (`GetIDList` validation), fixed Store/MSIX `shell:AppsFolder\<aumid>` `launch_path`, raised `LAUNCH_TIMEOUT` to `5s`, wired OS `DragDrop` path recording, and fixed case-insensitive unpin -> repin roundtrips + `"pins:changed"` sync.
3. **240 Hz Animations & Liquid Glass (`4438bd1`)**:
   - Adaptive DWM Genie strip budget (`16..=32` strips; `27` strips @ 240 Hz), `RESTORE_EASE`, `hold_and_fade(70ms, 80ms)` DWM opacity ramp (zero pixel capture), out-of-context minimize hook (`EVENT_SYSTEM_MINIMIZESTART..END`), Dock icon rect sync, animated `WindowPreviewCard`, and `LiquidGlassCanvas` 2D buffer cleanup.
4. **Rebranding, Migration & Benchmarking (`c74eb11`, `b3f7573`, `24d4584`, `PERFORMANCE.md`)**:
   - Full GlassDock v1.0.0 branding, copy-only `%APPDATA%\lucent-safe` -> `%APPDATA%\glassdock\glassdock.db` migration, modal-safe NSIS hooks, and reproducible `PERFORMANCE.md` benchmarks (`584.3 ms` warm startup avg, `0` app TCP sockets, `~171 MB` Frosted / `~201 MB` Liquid Glass Working Set, `0.132%` idle CPU, `0.019%` idle GPU, zero leak across 60s stability run).
5. **Phase 2 Targeted Independent Review & Fixes (Current Release)**:
   - **[BLOCKER-1 Fixed] `window_anim.rs::next_vblank_ticks`**: Guarded `freq <= 0 || period <= 0 || vblank <= 0` and replaced unbounded QPC loop with O(1) arithmetic to prevent animation freeze if DWM reports `qpcVBlank == 0`.
   - **[BLOCKER-2 Fixed] `sentinel.rs` + `LiquidGlassCanvas.tsx`**: Added `WM_SYSCOLORCHANGE` (`0x0015`) and `WM_SETTINGCHANGE` (`Control Panel\Desktop`, `Control Panel\Colors`, `ImmersiveColorSet`) wallpaper change dispatch plus `350 ms` follow-up and `450 ms` retry-on-race (up to 2 attempts) so Solid Color / Style / Slideshow / Spotlight transitions refresh reliably.
   - **[Polish Fixed]**: Live `visible_bounds` prioritized over cached bounds on non-iconic external minimize (`window_anim.rs`); per-destination `(dest, hwnd, thumb)` live thumbnail tracking for multi-monitor previews (`window_previews.rs`); `is_safe_pidl_parsing_name` rejecting `http(s)://` / `file://` / unsafe drive paths (`apps_enum.rs`); `launchPath` fallback on file-drop onto running MSIX apps (`PinnedRunningApps.tsx`); `glassTint: "clear"` included in Reset Defaults (`SettingsModal.tsx`); clarified Frosted WebGL2 memory savings in `PERFORMANCE.md`.

---

## 2. Verification Ledger (Post-Fix Build & Install)

### Verified PASS
- **Explicit Self-Verification Scripts (`6/6`)**: `check-ambient.mjs`, `check-calc.mjs`, `check-dock-apps.mjs`, `check-glass.mjs`, `check-recipes.mjs`, `check-search.mjs` — all **PASS**.
- **Frontend & Dependency Supply Chain**: `npm ci --ignore-scripts` (`52` packages, `0` vulnerabilities); `tsc --noEmit` & `vite build` (`2,150` modules in `1.70s` inside Tauri build).
- **Rust Unit Tests (`cargo test --lib --locked`)**: **`151 passed; 0 failed; 8 ignored`** (`5.37s`), including 3 new regression tests (`next_vblank_ticks_guards_zero_and_computes_o1`, `wallpaper_setting_change_matches_desktop_and_colors`, `pidl_parsing_name_rejects_unc_urls_and_allows_shell_aumid`).
- **Safe `#[ignore]` Hardware Subset (`4` run)**: `live_window_aumids` PASS, `nearby_scan_returns_in_time` PASS (`0` nearby / `6` paired; note 1 transient WinRT `CO_E_SERVER_STOPPING` occurred once during rapid back-to-back test process restarts), `live_keyboard_layouts` PASS, `live_pdh_sample` PASS.
- **Clippy & Dependency Audit**: `cargo clippy --all-targets -- -W clippy::all` (`0` errors, non-fatal warnings only); `cargo audit` (`0` vulnerabilities in `src-tauri` & `guardian`; `10` allowed unmaintained/unsound/yanked warnings).
- **Release Build, Installer, Diff & Windows Defender**: `glassdock.exe` (`11,229,184` B), `glassdock-guardian.exe` (`217,088` B), `GlassDock_1.0.0_x64-setup.exe` (`4,150,071` B); installed `glassdock.exe` differs from unbundled binary only by the standard 3-byte `__TAURI_BUNDLE_TYPE_VAR_NSS` marker; `MpCmdRun.exe -Scan -ScanType 3` found **0 threats** on all release and installed artifacts (`RT/BM/IOAV = True`, `VBSStatus = 2`).
- **Install, Migration & Guardian Crash Recovery**: Silent per-user install (`%LOCALAPPDATA%\GlassDock`), `0` app TCP sockets, Guardian cleanly repaired and exited on parent `Stop-Process -Force` (`exit.log`), daily profile (`completely_hidden`, `launchAtLogin: true`, `liquid-glass`, `glassTint: "clear"`, `genie`, `ecoMode: true`, `windowOverlap: "reserve"`, `10` widgets, `12` pins) and `HKCU\...\Run\GlassDock` verified intact, `StuckRects3[8] = 0x02`, rollback backup preserved under `%APPDATA%\lucent-safe\`.

### Untested / Environment-Limited Items
1. **Physical Desktop Interactive Acceptance (`WinSta0\Default`)**: Visual appearance on physical `2560x1600 @ 240 Hz` monitor (Liquid Glass wallpaper/tint/refresh on OS wallpaper change, Genie smoothness & native `-` button animations, launching Store/classic pinned shortcuts & unpin/repin from live UI, battery widget live readouts, fullscreen hiding, `completely_hidden` taskbar behavior, tray menu, `Ctrl+Alt+Shift+R`) awaits manual user acceptance on `WinSta0\Default` (automated commands run inside `WinSta0\exebox`).
2. **`live_packaged_aumid` (`#[ignore]`)**: Previously failed in `exebox` (`no packaged window open`); requires an open Store/MSIX app window on the interactive desktop.
3. **3 Mutating `#[ignore]` Tests**: Intentionally skipped to protect live desktop icons / taskbar state (`the_desktop_layout_round_trips`, `live_desktop_icons_survive_an_auto_hide_flip`, `open_and_quit_act_on_the_app_never_on_the_shell`).
4. **`scripts/verify-e2e.mjs` & Re-Benchmark**: `verify-e2e.mjs` was not executed; `PERFORMANCE.md` benchmarks from `24d4584` were validated against raw `benchmark_results.json` and not repeated (no architectural changes to polling/WebGL loops in Phase 2).
5. **Post-Fix Review Scope**: Independent reviewer (`05d05fef`) audited `2aad0cf..04d9aaa`; the minimal Phase 2 blocker/polish diff itself was verified directly via new unit tests, explicit `check-*.mjs`, full `safe-build.ps1`, Defender scan, and Guardian smoke test.
