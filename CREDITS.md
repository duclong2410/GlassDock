# Credits & Attributions

## Upstream Project

**GlassDock** (`v1.0.0`) is an independent, unofficial privacy-hardened derivative of **[Lucent](https://github.com/Ayoub-Yone/Lucent)** (`v2.1.5`, commit `bdf9e913df1f36c84f0d464f64036f033c696cfd`) by **Ayoub-Yone**, distributed under the **MIT License** ([`LICENSE`](LICENSE)).

Original MIT copyright notices (`Copyright (c) 2026 Ayoub-Yone`) and full upstream Git commit history are preserved throughout the repository.

---

## Original GlassDock Visual Identity

All SVG marks, theme icon packs (`public/app-icons/*`, `src-tauri/icons/*`), banner graphics, and social preview imagery in `assets/branding/` were created originally for GlassDock under the MIT License without using Apple, macOS, or upstream Lucent logo assets.

---

## Architectural Concepts (Orchard Core)

Upstream Lucent's widget architecture adapted structural ideas (not code or assets) from [Orchard Core](https://github.com/OrchardCMS/OrchardCore) by the .NET Foundation and contributors, licensed under the BSD 3-Clause License ([LICENSE.txt](https://github.com/OrchardCMS/OrchardCore/blob/main/LICENSE.txt)):

- **Modular features** (`disabledModules` in `src/widgets/WidgetRegistry.ts`)
- **Configuration recipes** (`.lucent-recipe.json` import/export in `src/lib/recipes.ts`)
- **Capability declarations** (per-widget permission badges shown in Settings)

No Orchard Core source code or binary assets are included.

---

## Open-Source Libraries

Runtime and build dependencies retain their respective open-source licenses declared in [`package.json`](package.json), [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml), and [`src-tauri/guardian/Cargo.toml`](src-tauri/guardian/Cargo.toml) (including Tauri v2, React, Lucide Icons, Tailwind CSS, `windows-rs`, `rusqlite`, `image`, and `parking_lot`).
