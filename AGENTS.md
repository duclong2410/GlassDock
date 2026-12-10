# AGENTS.md — Coding & Security Guide for GlassDock

> **GlassDock (`v1.0.0`)** — *Your desktop. Your glass. Your privacy.*  
> Privacy-hardened, offline-first floating glass dock for Windows 11, derived from [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5`, commit `bdf9e913df1f36c84f0d464f64036f033c696cfd`) under the **MIT License**.

---

## 1. Repository Architecture

- **Frontend (`src/`)**: React + TypeScript + Tailwind + Vite + WebGL2 (`src/components/LiquidGlassCanvas.tsx`, `DockContainer.tsx`, `SettingsModal.tsx`, `SetupWizard.tsx`, `SystemMenu.tsx`, `WindowPreviewCard.tsx`, `src/widgets/*`, `src/lib/ipc.ts`).
- **Tauri Backend (`src-tauri/src/`)**: Rust application core (`lib.rs`, `commands.rs`, `diagnostics.rs`, `i18n.rs`, `storage/{db.rs, settings.rs}`, `win32/*`).
- **Standalone Recovery Sidecar (`src-tauri/guardian/`)**: `glassdock-guardian` binary packaged via `tauri.conf.json` `bundle.externalBin` (`binaries/glassdock-guardian-x86_64-pc-windows-msvc.exe`). Repairs hidden taskbar (`Shell_TrayWnd`, `Secondary Tray`, `StuckRects3`) and AppBar reservations if `glassdock.exe` exits abnormally.
- **Branding & Installer/Build Tooling (`assets/branding/`, `src-tauri/windows/installer-hooks.nsh`, `scripts/`)**: Original SVG/PNG/ICO brand assets & generator (`scripts/generate-branding.mjs`), per-user NSIS lifecycle hooks, `scripts/safe-build.ps1`, `scripts/emergency-restore-taskbar.ps1`, `scripts/benchmark-glassdock.ps1`, and explicit check scripts (`scripts/check-*.mjs`).

---

## 2. Non-Negotiable Security & Privacy Invariants

Do **not** reintroduce removed attack surfaces or weaken hardening implemented in Phase 1:

1. **Zero Removed Privacy/Cloud/Credential Modules**:
   - Never re-add AI CLI credential readers, OAuth/DPAPI secret storage, external HTTP/API pollers (`reqwest`), `tauri-plugin-updater`, Screen Time UIA tracking, Clipboard History, Recent Files, File Shelf, Weather, Social/Revenue/Dev/Gmail/Prayer widgets, Automation Engine, Custom CSS injection, `wgmedia://`, external search fallbacks (`bing.com`), elevation (`runas`), external app uninstallers, or process killers.
2. **Safe Visuals Only (Zero Pixel Capture & Zero Global LL Input Hooks)**:
   - **Liquid Glass**: Static wallpaper refraction only (`src-tauri/src/win32/wallpaper.rs` + WebGL2 shader in `LiquidGlassCanvas.tsx`). Do not add DXGI `DuplicateOutput`, `PrintWindow`, `BitBlt`, `GetDIBits`, or `WDA_EXCLUDEFROMCAPTURE`.
   - **Genie Window Animations**: Pure DWM compositor thumbnails (`win32/window_anim.rs`, bounded `16..=32` strips + `hold_and_fade`, `windowAnimationEnabled = false` in `v1.0.0` defaults & installed config) triggered via Dock actions or `EVENT_SYSTEM_MINIMIZESTART..END` (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS` in `win32/sentinel.rs`). Never add `WH_KEYBOARD_LL` or `WH_MOUSE_LL`.
3. **Strict CSP & Capability Isolation**:
   - Keep `app.security.csp` strictly non-null in `src-tauri/tauri.conf.json`.
   - Keep split capabilities (`src-tauri/capabilities/default.json` vs `toast.json`) and per-window authorization (`require_window` in `src-tauri/src/commands.rs`) synced across frontend (`src/lib/ipc.ts`) and backend (`94` IPC commands).
4. **Filesystem, Path & Launch Safety**:
   - Validate all user/shortcut/icon paths with `is_safe_local_path()` (`src-tauri/src/win32/mod.rs`), blocking UNC (`\\server\share`), device paths (`\\?\`, `\\.\`), remote/network drives, symlinks (`reparse`), and dangerous script/installer extensions while explicitly supporting valid Windows App Execution Aliases (`IO_REPARSE_TAG_APPEXECLINK = 0x8000001B`) and Store `shell:AppsFolder\<aumid>` launches (`src-tauri/src/win32/apps_enum.rs`).
   - Check `IShellLinkW::GetIDList` (`SIGDN_DESKTOPABSOLUTEPARSING`) in `inspect_shortcut_target()` whenever `GetPath` is empty so Store/advertised shortcuts cannot smuggle UNC targets.
   - Restrict launches and pins to indexed apps, running apps, explicitly dropped (`DragDrop`) or dialog-picked/unpinned paths (`USER_PICKED_PATHS`).
5. **Windows Stability & Isolation**:
   - Preserve `Local\GlassDockSingleInstanceMutex` (session-local, never `Global\`).
   - Never hide native Taskbar until Dock & Guardian are active; preserve `Ctrl + Alt + Shift + R` Emergency Restore, atomic `taskbar_state.json`, and `glassdock-guardian.exe`.
   - Store local user data in `%APPDATA%\glassdock\glassdock.db`. `migrate_from_lucent_safe()` is strictly copy-only from `%APPDATA%\lucent-safe` and must never touch upstream `Lucent`, `WinGlass`, or `WinGloss` data or installations.
   - Keep `Settings::sanitize()` active (`src-tauri/src/storage/settings.rs`) and resolve system tools via explicit System32/`WindowsApps` paths (`open_target` / `power.rs`).

---

## 3. Build, Verification & Known Script Pitfalls

```powershell
# Frontend checks
npm ci --ignore-scripts
npx tsc --noEmit
npx vite build

# Rust & Guardian checks (offline lockfiles enforced)
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -W clippy::all
cargo audit --file src-tauri/Cargo.lock
cargo audit --file src-tauri/guardian/Cargo.lock

# Full signed-lock build + guardian sidecar + NSIS installer
powershell -ExecutionPolicy Bypass -File scripts\safe-build.ps1
```

### Critical Pitfalls
- **NEVER glob `scripts/*.mjs` blindly**: `scripts/dev-isolated.mjs` launches `tauri dev` indefinitely and compiles `src-tauri\target\debug\glassdock.exe`. Run only the six unit check scripts explicitly (`check-ambient.mjs`, `check-calc.mjs`, `check-dock-apps.mjs`, `check-glass.mjs`, `check-recipes.mjs`, `check-search.mjs`).
- **`#[ignore]` Rust Tests (`8` total)**: Several require an active interactive desktop (`Shell_TrayWnd`), open packaged UWP windows, Bluetooth radio/paired device, or mutate taskbar/desktop icons. Never run destructive `#[ignore]` taskbar/desktop-layout tests unattended without `scripts/emergency-restore-taskbar.ps1` ready.
- **Single-Instance & Taskbar Safety**: Always ensure no `glassdock.exe` debug/dev process is left holding `Local\GlassDockSingleInstanceMutex` or altering `HKCU\...\Explorer\StuckRects3` after tests.
- **Performance Targets**: See [`PERFORMANCE.md`](PERFORMANCE.md) before altering WebGL shaders, polling timers, or Eco Mode throttling.

---

## 4. Attribution, Licensing & Secrets Hygiene

- **Always preserve [`LICENSE`](LICENSE) (`MIT License`, `Copyright (c) 2026 Ayoub-Yone`), [`CREDITS.md`](CREDITS.md), upstream attribution to `Ayoub-Yone/Lucent`, and full Git history.**
- Never commit build artifacts (`src-tauri/target/`, `*.exe`, `*.db`), `.dev-data/`, credentials, tokens, or machine-specific user paths (`C:\Users\<user>\...`).
