# Desktop Manager (v1.1.0)

A lightweight, native Windows desktop application built in Rust (`eframe`/`egui` + Win32 APIs) for managing every aspect of a multi-monitor setup in a **Calm Obsidian Studio** (Fluent 2 Dark Native) frameless interface.

## What's New in v1.1.0

- **Fluent 2 Dark Native Redesign**:
  - Unified `tokens.rs` design system with a strict 4px/8px spacing grid, 6-step semantic typography ramp (`Segoe UI Semibold` / `Segoe UI` / `Cascadia Mono`), and deliberate Obsidian-Graphite tonal surface elevation with zero harsh white lines.
  - State-aware custom controls (galley-measured Fluent 2 buttons with high-contrast ink, `40×20px` animated toggle switches, filled-track sliders, rounded-end Kelvin spectrum gradient bar, unified `60px` monitor selector strip).
  - Responsive `48px` frameless title/command bar (capped profile chips + concise status pill + caption controls), responsive `208px`/`232px` sidebar with bottom-anchored Settings & elevated Live Status card, and `1200px` wide-screen content cap.
  - Full-viewport backdrop scrims on modals, dedicated stage footer strip in the Monitor Arrangement canvas, anti-collision solar curve plot bands with dynamic hover tooltips, and bounded activity log scrolling.
- **Lightweight Efficiency & Size Optimization**:
  - Replaced `chrono`, `rfd`, `directories`, `log`, and `env_logger` with minimal native Win32/stdlib helpers (`GetLocalTime`, `GetTimeZoneInformation`, `GetOpenFileNameW`, `%APPDATA%`).
  - Stripped `eframe`/`egui`/`tray-icon` default bloat (`accesskit`, embedded `epaint_default_fonts`) and enabled `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, and `panic = "abort"`.
  - Event-driven system tray (zero polling thread), `Condvar`-driven blue light engine (256 KB worker stacks), streaming `< 4 KB` ICC metadata parsing, `AtomicU64` DDC change tracking, minimal GPU buffers, adaptive idle repaint cadence (`2000 ms`), and working-set trimming when hidden to tray.

## Features

- **Multi-Monitor Layout & Arrangement**
  - Interactive 2D drag-and-drop display stage with magnetic edge/corner snapping and alignment guides.
  - Overlap and gap detection with one-click **Auto-Align**.
  - **Identify Monitors** overlays centered on each physical display.
  - **15-second safety revert countdown** whenever display changes are applied.
- **Resolution, Refresh Rate & Orientation**
  - Per-monitor resolution selector with native resolution tagging.
  - Dynamic refresh rate (Hz) dropdown filtered to modes supported at the chosen resolution.
  - Landscape/portrait/flipped orientation and primary display switching.
- **Brightness & Contrast**
  - Hardware DDC/CI brightness & contrast control via a non-blocking background worker thread.
  - Automatic or manual fallback to software gamma dimming per monitor.
  - One-click **Sync All Displays**.
- **Blue Light Filter**
  - Smooth blackbody color temperature curve (1200K–6500K) with an interactive 24-hour solar graph and hover scrubbing.
  - NOAA solar sunrise/sunset calculation (25 built-in city presets + custom coordinates), Manual Hours, and Fixed Kelvin modes.
  - Bedtime warmth ramp relative to wake time, Fast (20s) / Slow (60m) transitions, and 24-hour fast-forward preview.
  - **Movie Mode**, **Darkroom Mode**, temporary pauses (1 hour / until sunrise), fullscreen auto-pause, per-app `.exe` exclusions, and per-monitor targeting.
- **ICC Color Profiles**
  - Streaming `.icc`/`.icm` metadata parser integrated with Windows Color System (`mscms.dll`) to inspect, associate, set default, disassociate, and import profiles per monitor.
- **Saved Profiles & System Tray**
  - Save and quick-switch named profiles covering any combination of layout, mode/Hz, brightness, blue light filter, and ICC color profiles.
  - Runs quietly in the Windows system tray with quick profile switching, blue light controls, minimize-to-tray on close, gamma restoration on exit, and optional start-with-Windows toggle.

## Benchmark (v1.1.0 vs v1.0.0)

Measured on Windows 10/11 x64 with 3 active monitors (release build, 3s–8s idle window):

| Metric | v1.0.0 | v1.1.0 (Visible) | v1.1.0 (`--minimized` Tray) |
| --- | ---: | ---: | ---: |
| Release EXE size | 7.15 MB (`7,502,336` B) | **2.03 MB** (`2,124,288` B, **-71.7%**) | 2.03 MB |
| Working Set (RAM, steady-state) | 84.29 MB | **7.62–9.50 MB** (post-trim) | **16.54 MB** |
| Peak Working Set | 86.97 MB | 87.95 MB | **62.58 MB** |
| Private Commit | 139.80 MB | 149.42 MB | **130.77 MB** |
| Idle CPU (5s delta) | 0.00% | **0.00%** | **0.00%** |
| Threads / Handles | 10 / 391 | 16 / 397 | 16 / 396 |

> Private commit and peak working set are dominated by the Windows OpenGL driver context across 3 monitors; the `v1.1.0` build ships as a standalone 2.03 MB binary importing only standard Windows system DLLs and sleeps at 0% idle CPU both when visible and when hidden in the system tray.

## Building & Packaging

Requires Rust on Windows 10/11 (MSVC or GNU MinGW-w64) and [Inno Setup 6](https://jrsoftware.org/isinfo.php) for building the installer:

```powershell
# Run unit and read-only display enumeration tests
cargo test

# Build optimized release binary
cargo build --release

# Build installer, portable ZIP, standalone EXE, and SHA256SUMS.txt into dist\
powershell -ExecutionPolicy Bypass -File .\scripts\build-installer.ps1
```

### Installer & In-App Upgrades

- **Installer (`DesktopManager-Setup-<version>.exe`)**: Per-user install by default (`%LOCALAPPDATA%\Programs\DesktopManager`, no UAC required) with optional All-Users mode, Start Menu & optional Desktop shortcuts, automatic Windows startup registration, full Apps & Features uninstaller, and graceful `--quit` shutdown during upgrades and uninstalls.
- **In-App Auto-Updater**: Checks GitHub Releases via native Windows `WinHTTP` (TLS 1.3 + system proxy, zero extra crate dependencies), verifies downloads against `SHA256SUMS.txt` using Windows `BCrypt` SHA-256, and upgrades cleanly in place (silent Inno Setup upgrade for installed builds; atomic `.old`-backed swap for portable builds).
- **CLI Flags**:
  - `--minimized` — start hidden in the system tray.
  - `--quick-menu` — start minimized and immediately open the tray Quick Access flyout.
  - `--quit` — signal a running instance to restore gamma and exit gracefully.

The compiled executable is written to `target\release\desktop-manager.exe` and packaged release artifacts to `dist\`.
