# Changelog

All notable changes to RustBar are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Nothing yet.

### Changed

- Nothing yet.

### Fixed

- Nothing yet.

## [0.1.0] - 2026-12-08

First public scaffold. Target: Windows 11 26H2 (build 26300.10075),
`x86_64-pc-windows-msvc`, Rust 1.100.1+, edition 2024.

### Added

- Cargo workspace with layered crates:
  - `core-win32` — safe wrappers over `SHAppBarMessage` work-area reservation,
    `FindWindowW`/`ShowWindow` for `Shell_TrayWnd` and `Shell_SecondaryTrayWnd`,
    `SetWinEventHook` window lifecycle tracking, `DwmRegisterThumbnail` previews,
    `Shell_NotifyIconW` tray hosting, Core Audio per-app volume, SMTC media transport,
    and `SHQueryUserNotificationState` fullscreen detection.
  - `core-theme` — live theme engine with JSON hot-reload, Liquid Glass / Windows 11
    Native / Obsidian Acrylic / Compact Pro presets, DPI and bar geometry helpers.
  - `core-restore` — System Restore Point engine, registry snapshot/revert, and the
    `%LOCALAPPDATA%\RustBar\Recovery-Vault\` manifest writer.
  - `mod-taskbar` — `RustBar-bar.exe`, the taskbar/topbar shell window.
  - `mod-notch` — `RustBar-notch.exe`, the optional top notch / Dynamic Island overlay.
  - `rust-settings` — `RustBar-settings.exe`, the Custom Rust Settings & Control Hub.
  - `suite-coordinator` — `RustBar.exe`, startup, named-pipe IPC, watchdog, and the
    `Ctrl + Alt + Shift + R` stock-taskbar recovery hotkey.
- Repository governance: `README.md`, `LICENSE` (MIT), `THIRD_PARTY_LICENSES.md`,
  `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), `SECURITY.md`,
  and this changelog.
- GitHub Actions CI (`ci-release.yml`): format, clippy, tests, optimized release build,
  SHA-256 checksums, and tagged GitHub Releases with the four `.exe` artifacts.
- `RUST_TASKBAR_VSCODE_GUIDE.md`, the personal VS Code guide for building, running,
  customizing and rolling back RustBar on Windows 11 26H2.

### Safety

- Non-destructive shell hiding: `explorer.exe` is never modified, and the stock taskbar
  is restored on clean exit, panic, watchdog recovery, and the emergency hotkey.
- No Task Manager module, no File Explorer replacement, no Windows debloating.
- Registry footprint limited to `HKCU\Software\RustBar` and the `HKCU\...\Run` value
  `RustBar`; every change is snapshotted before it is applied.

[Unreleased]: https://github.com/Pandagamerteen08/RustBar/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Pandagamerteen08/RustBar/releases/tag/v0.1.0
