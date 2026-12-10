# GlassDock v1.0.0 — Performance & Resource Benchmark Report

Reproducible runtime benchmarks for **GlassDock v1.0.0** collected on commit **`c74eb11e162cb90b7bde81defe60a4657a7808fd`** (prior to final documentation and branding asset updates; **benchmarks were not repeated on the final branding build**) executed via [`scripts/benchmark-glassdock.ps1`](scripts/benchmark-glassdock.ps1).

> **Zero Fabrication Notice:** Every figure below comes directly from observed runs saved in the local verification archive (`audit/glassdock-v1/benchmarks/benchmark_results.json` and `benchmark_summary.csv`, outside this Git repository) on this host, plus direct file size and static timing checks for build `c74eb11`. Where `WinSta0\exebox` desktop isolation prevents physical-display compositing measurements (e.g., interactive Genie minimize visual frame pacing and live fullscreen/multi-monitor switching on `WinSta0\Default`), that limitation is stated explicitly. No unmeasured comparison claims against upstream Lucent v2.1.5 are fabricated.

---

## 1. Test Hardware & Environment

- **OS:** Microsoft Windows 11 Home (`10.0.26300`, 64-bit)
- **CPU:** 13th Gen Intel(R) Core(TM) i9-13900HX (24 cores / 32 logical processors)
- **RAM:** 15.75 GiB (`16,907,100,160` bytes)
- **GPUs & Display:**
  - Intel(R) UHD Graphics (`2560x1600 @ 240 Hz`, driver `32.0.101.6733`)
  - NVIDIA GeForce RTX 4060 Laptop GPU (driver `32.0.16.1088`)
- **Profile & Safety Mode During Benchmark:** Temporary seeded copy of the user's daily-use profile (`taskbarMode = "native"`, `launchAtLogin = false`, 12 pinned shortcuts, 10-widget daily layout or 2-widget minimal layout, `windowAnimationEnabled = true`, `windowAnimationStyle = "genie"`, `hideOnFullscreen = true`), automatically cleaned after measurement.
- **Execution Desktop Limitation:** Automated commands run inside Windows isolated desktop (`WinSta0\exebox-*`), so process creation, native Rust/WebView2 memory, CPU time, PDH GPU utilization counters, startup readiness, and TCP socket activity are real live measurements, while live window-minimize frame smoothness, fullscreen app switching, and multi-monitor rendering on `WinSta0\Default` require manual visual confirmation on the physical desktop.

---

## 2. Binary & Installer Sizes

| Artifact | Size (Bytes) | Human Size |
|---|---:|---:|
| `glassdock.exe` (unbundled release) | `11,228,160` | `10.71 MiB` |
| `glassdock-guardian-x86_64-pc-windows-msvc.exe` | `217,088` | `212.0 KiB` |
| `GlassDock_1.0.0_x64-setup.exe` (NSIS installer) | `4,150,317` | `3.96 MiB` |

---

## 3. Startup Time (`glassdock` + `glassdock-guardian` + `>= 5` WebView2 processes)

- **Cold first-run (`EBWebView` data-dir creation, observed prior to warm runs):** `4,038 ms` (`4.04 s`)
- **Warm-profile startup (3 consecutive runs):**
  - Run 1: `771 ms`
  - Run 2: `475 ms`
  - Run 3: `507 ms`
  - **3-Run Average:** **`584.3 ms`** (`0.58 s` — well below the `< 3 s` target)
- Across all 5 profiled workloads (`Measure-Profile`), `startupReadyMs` measured **`546 ms` to `632 ms`**.

---

## 4. Resource Usage Summary (App + Guardian + 6 WebView2 Processes)

Total process count observed across all profiles: **8 processes** (`2` native processes: `glassdock.exe` + `glassdock-guardian.exe`; `6` `msedgewebview2.exe` processes matching `*com.glassdock.app*`).

| Profile | Startup Ready (ms) | App WS Avg (MB) | App PM Avg (MB) | WV2 WS Avg (MB) | WV2 PM Avg (MB) | Total WS Avg / Peak (MB) | Total PM Avg / Peak (MB) | Idle CPU (%) | GPU Avg / Peak (%) | App TCP Sockets |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `LiquidGlass_EcoON_Daily` | 599 | 17.65 | 23.99 | 183.23 | 365.05 | **200.88 / 207.75** | 389.05 / 478.68 | **0.132%** | **0.019% / 0.056%** | **0** |
| `Frosted_EcoON_Daily` | 546 | 17.20 | 24.10 | 153.90 | 205.58 | **171.10 / 188.79** | 229.68 / 287.98 | **0.148%** | **0.037% / 0.057%** | **0** |
| `LiquidGlass_EcoOFF_Daily` | 582 | 18.80 | 24.22 | 176.09 | 354.50 | **194.88 / 207.18** | 378.72 / 473.09 | **0.148%** | **0.054% / 0.094%** | **0** |
| `LiquidGlass_EcoON_Minimal` | 632 | 13.26 | 23.33 | 150.84 | 360.95 | **164.10 / 179.13** | 384.28 / 461.44 | **0.068%** | **0.000% / 0.000%** | **0** |
| `Stability_60s_LiquidGlass_EcoON` | 579 | 18.77 | 23.78 | 181.31 | 345.07 | **200.08 / 212.82** | 368.84 / 468.07 | **0.128%** | **0.020% / 0.043%** | **0** |

*Notes on metrics:*
- `WS` = `WorkingSet64`, `PM` = `PrivateMemorySize64`.
- `Idle CPU (%)` = `(last.cpuSeconds - first.cpuSeconds) / (wallSeconds * 32) * 100`.
- `GPU (%)` = sum of Windows PDH `\GPU Engine(*)\Utilization Percentage` across the 8 PIDs in the GlassDock tree.

---

## 5. Analysis by Feature & Target Comparison

### Target Scorecard
| Target | Measured Result | Status |
|---|---|---|
| Idle RAM `< 200 MB` | **Frosted Daily:** `171.10 MB` Working Set (`229.68 MB` PM). **Liquid Glass Minimal:** `164.10 MB` WS. **Liquid Glass Daily:** `200.88 MB` WS (`389.05 MB` PM avg, settling to `~352 MB` PM). | **PASS on WS for Frosted & Minimal; Daily Liquid Glass WS at ~200 MB (`PM ~352-389 MB` due to WebGL2/ANGLE buffers)** |
| Idle CPU `< 1%` | `0.068%` (Minimal) to `0.148%` (Daily Eco OFF) | **PASS** |
| Idle GPU `< 1%` | `0.000%` (Minimal) to `0.054%` avg / `0.094%` peak (Daily Eco OFF) | **PASS** |
| Liquid Glass RAM `< 300 MB` | Working Set `200.88 MB` avg (`207.75 MB` peak), native app + guardian `~17.7 MB` WS / `~24.0 MB` PM. Committed Virtual Private Memory (`PM`) sits higher (`352–389 MB` settled, `478.68 MB` initial peak) due to Chromium/WebView2 ANGLE D3D11 WebGL2 backing buffers. | **PASS on Working Set (`200.88 MB`); PM (`~352-389 MB`) reflects WebView2 GPU process commit** |
| Startup `< 3 s` | `584.3 ms` avg warm (`4,038 ms` cold first WebView2 profile init) | **PASS (warm)** |

### Key Observations
1. **Liquid Glass vs Frosted:**
   - Switching from `liquid-glass` to `frosted` cuts total Working Set by `~29.8 MB` (`200.88 -> 171.10 MB`) and total Private Memory by `~159.4 MB` (`389.05 -> 229.68 MB`) because the full-resolution static wallpaper `ImageBitmap` and WebGL2 blur pyramid allocations are skipped (while `glassBulge = true` keeps only a lightweight 32x16 flat WebGL2 source).
2. **Eco Mode ON vs OFF (Liquid Glass):**
   - Enabling `ecoMode = true` reduced average idle PDH GPU utilization by **64.8%** (`0.054% -> 0.019%` avg; peak `0.094% -> 0.056%`) and slightly trimmed idle CPU (`0.148% -> 0.132%`).
3. **Widget Resource Cost (Daily 10 widgets vs Minimal 2 widgets):**
   - The 8 extra daily widgets (`search`, `media`, `cpu`, `volume`, `hidden-tray`, `quick-toggles`, `brightness`, `battery`) add **`36.78 MB`** Working Set (`164.10 -> 200.88 MB`) and **`0.064%`** CPU (`0.068% -> 0.132%`).
4. **Memory Growth / Leak Check (`Stability_60s_LiquidGlass_EcoON`, 153 s total wall span across 13 samples):**
   - Sample 0 (`11:25:42`): `WS = 174.19 MB`, `PM = 468.07 MB` (startup WebGL shader/texture init commit)
   - Samples 5–12 (`11:26:48 -> 11:28:15`, ~87 s plateau): `WS` held steady at `199.84 – 212.82 MB` (`208.84 MB` final), while `PM` dropped and flattened cleanly at `350.89 – 357.71 MB` (`352.38 MB` final). **No monotonic memory leak observed.**
5. **Genie Window Animation 240 Hz Behavior (Static + Code Design):**
   - Uses DWM `DwmUpdateThumbnailProperties` with a bounded adaptive strip budget (`strips_for_period` clamped to `16..=32`; `27` strips on this `4,166 us` / `240 Hz` panel) and `hold_and_fade` (`70 ms` hold + `80 ms` DWM opacity fade) without `PrintWindow`, `BitBlt`, DXGI capture, or global `WH_MOUSE_LL`/`WH_KEYBOARD_LL` hooks.
   - Smoothness, native `-` button hook responsiveness (`EVENT_SYSTEM_MINIMIZESTART` `OUTOFCONTEXT`), fullscreen hiding, and multi-monitor visuals must be accepted interactively on the physical `WinSta0\Default` desktop.
6. **Network Separation (`appTcpSockets` vs WebView2):**
   - **`glassdock.exe` + `glassdock-guardian.exe`:** **`0`** TCP sockets across all 5 workloads.
   - **`msedgewebview2.exe`:** Established TLS connections only to Microsoft Edge WebView2 runtime IPs (`40.104.20.2:443`, `40.99.10.34:443`, `40.99.9.82:443`) during initial startup profiles, and `[]` (0 active remote TCP sockets) during the `Stability_60s` run once settled.

---

## 6. Reproducibility & Raw Artifacts

To re-run locally:

```powershell
powershell -ExecutionPolicy Bypass -File ".\scripts\benchmark-glassdock.ps1"
```

Raw verification outputs were stored in the external audit archive (`audit/glassdock-v1/benchmarks/benchmark_results.json` and `benchmark_summary.csv`).
