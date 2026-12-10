# Contributing to GlassDock

Thank you for your interest in **GlassDock**!  
Please note that GlassDock `v1.0.0` is published primarily as a **completed personal portfolio project** derived from [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (`v2.1.5`) under the MIT License, and is not actively triaging feature roadmaps. Bug reports or forks adhering to the project's security and privacy model are still welcome.

---

## Core Design Invariants (Required for Any Fork or PR)

Changes **must not** compromise the security or privacy hardening established in `v1.0.0`:

1. **No Telemetry, Credential Readers, or External HTTP Fetchers:** Do not reintroduce CLI credential readers (`accounts.rs`, `secrets.rs`, `dpapi.rs`), Screen Time, Clipboard History, Recent Files, `reqwest` external polling, external media URLs, web-search fallbacks, or auto-updaters.
2. **No Screen Pixel Capture or Global Low-Level Hooks:** Do not add DXGI desktop capture, `PrintWindow`/`BitBlt` bitmap grabs, `WH_KEYBOARD_LL`, or `WH_MOUSE_LL`.
3. **Strict CSP & Capability Boundaries:** Keep `app.security.csp` non-null in [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json), keep `toast` excluded from [`src-tauri/capabilities/default.json`](src-tauri/capabilities/default.json), and guard new IPC commands with `require_window()` in [`src-tauri/src/commands.rs`](src-tauri/src/commands.rs).
4. **Local Path & Launch Safety:** Route any filesystem/shortcut/icon paths through `is_safe_local_path()` / `is_existing_safe_local_file()` (`src-tauri/src/win32/mod.rs`).
5. **Preserve Attribution & License:** Keep [`LICENSE`](LICENSE) (`MIT License`, `Copyright (c) 2026 Ayoub-Yone`), [`CREDITS.md`](CREDITS.md), and Git history intact.

---

## Development Setup & Verification

```powershell
# 1. Install JS dependencies without running untrusted postinstall lifecycle scripts
npm ci --ignore-scripts

# 2. Frontend type-check, bundle, and explicit unit scripts (NEVER glob scripts/*.mjs)
npx tsc --noEmit
npm run build
node scripts/check-ambient.mjs
node scripts/check-calc.mjs
node scripts/check-dock-apps.mjs
node scripts/check-glass.mjs
node scripts/check-recipes.mjs
node scripts/check-search.mjs

# 3. Backend tests, Clippy, and Cargo vulnerability audit
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -W clippy::all
cargo audit --file src-tauri/Cargo.lock
cargo audit --file src-tauri/guardian/Cargo.lock
```

> **Warning:** Never execute `scripts/*.mjs` with a wildcard. `scripts/dev-isolated.mjs` spawns `tauri dev` indefinitely for interactive development.

See [`AGENTS.md`](AGENTS.md) for the complete module map and safety invariants.
