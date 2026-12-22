# Desktop Manager (v1.0.0)

A lightweight, native Windows desktop application built in Rust (`eframe`/`egui` + Win32 APIs) for managing every aspect of a multi-monitor setup in a minimal, frameless dark interface.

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
  - One-click **Sync Brightness Across All Displays**.
- **Blue Light Filter**
  - Smooth blackbody color temperature curve (1200K–6500K) with an interactive 24-hour solar graph and hover scrubbing.
  - NOAA solar sunrise/sunset calculation (25 built-in city presets + custom coordinates), Manual Hours, and Fixed Kelvin modes.
  - Bedtime warmth ramp relative to wake time, Fast (20s) / Slow (60m) transitions, and 24-hour fast-forward preview.
  - **Movie Mode**, **Darkroom Mode**, temporary pauses (1 hour / until sunrise), fullscreen auto-pause, per-app `.exe` exclusions, and per-monitor targeting.
- **ICC Color Profiles**
  - Parses `.icc`/`.icm` metadata headers and integrates with Windows Color System (`mscms.dll`) to inspect, associate, set default, disassociate, and import profiles per monitor.
- **Saved Profiles & System Tray**
  - Save and quick-switch named profiles covering any combination of layout, mode/Hz, brightness, blue light filter, and ICC color profiles.
  - Runs quietly in the Windows system tray with quick profile switching, blue light controls, minimize-to-tray on close, gamma restoration on exit, and optional start-with-Windows toggle.

## Building & Testing

Requires Rust (stable MSVC toolchain) on Windows 10/11:

```powershell
# Run unit and read-only display enumeration tests
cargo test

# Build optimized release binary
cargo build --release
```

The compiled executable is written to `target\release\desktop-manager.exe`.
