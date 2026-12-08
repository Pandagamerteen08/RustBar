# RustBar

**A taskbar replacement and settings hub for Windows 11, written 100% in pure Rust.**

RustBar replaces the Windows 11 taskbar with a hardware-accelerated bar you can move to any
screen edge, switch between Liquid Glass and native looks live, and control from a single fast
settings window. It hides the stock taskbar without ever touching `explorer.exe`, and it can always
put Windows back — by hotkey, by button, or by System Restore.

```
RustBar.exe            suite coordinator, watchdog, IPC, emergency hotkey
RustBar-bar.exe        the taskbar / topbar itself
RustBar-settings.exe   Custom Rust Settings & Control Hub
RustBar-notch.exe      optional top-centre notch / Dynamic Island
```

> **Status: v0.1.0.** This is the first working scaffold: the bar, launcher, flyouts, notch,
> settings hub and recovery engine are implemented and build to native `.exe` files. The
> "not shipped yet" section below is explicit about what is still missing, so nothing here
> overstates what the code does.

---

## Why RustBar

| | Stock Windows 11 26H2 taskbar | RustBar |
|---|---|---|
| Language / runtime | C++ shell component, owned by explorer | Pure Rust, no C++, no .NET, no web view |
| Rendering | DWM composition of explorer-owned windows | Direct2D + DirectWrite into a native window |
| Position | Bottom only | Bottom, top, left, right — live setting |
| Shape | Edge-to-edge slab | Docked slab or floating island |
| Look | Two Windows themes | Four presets + JSON theme editor, hot-reloaded |
| Work area | Reserved by explorer | Reserved by RustBar through `SHAppBarMessage` |
| App search | Start menu | Rust launcher: start-menu scan + settings pages + power |
| Audio | Volume flyout | Quick Settings flyout with per-app Core Audio sessions |
| Settings app | UWP `SystemSettings.exe` | `RustBar-settings.exe` (native Rust, searchable) |
| Rollback | Restore points, manual | 1-click vault rollback + System Restore points |
| Emergency exit | N/A | `Ctrl + Alt + Shift + R` restores the stock taskbar |
| RAM | — | Not yet benchmarked. RustBar does not publish a number it has not measured. |

RustBar does **not** include a Task Manager, does **not** hook or replace `taskmgr.exe`, does
**not** replace File Explorer, and does **not** debloat Windows. Those are deliberate scope
boundaries, not missing features.

---

## Architecture

```
                      ┌──────────────────────────────┐
                      │  RustBar.exe                 │
                      │  coordinator + watchdog      │
                      │  \\.\pipe\RustBar            │
                      │  Ctrl+Alt+Shift+R            │
                      └───────┬──────────────┬───────┘
                              │ spawns       │ spawns
                  ┌───────────▼──────┐   ┌───▼────────────────┐
                  │ RustBar-bar.exe  │   │ RustBar-notch.exe  │
                  │ Direct2D bar     │   │ SMTC pill / hub    │
                  │ AppBar reserve   │   │ fullscreen hide    │
                  └───────────┬──────┘   └───┬────────────────┘
                              │              │
        ┌─────────────────────┴──────────────┴─────────────────────┐
        │                       crates                            │
        │  core-win32   AppBar, shell hide/restore, WinEvent,     │
        │               DWM thumbnails, tray, Core Audio, SMTC,   │
        │               Direct2D/DWrite, immediate-mode UI         │
        │  core-theme   presets, JSON hot reload, spring physics,  │
        │               DPI-aware layout, settings document         │
        │  core-restore System Restore points, registry snapshots,  │
        │               Recovery Vault manifest + rollback         │
        └──────────────────────────────────────────────────────────┘
                                          ▲
                             ┌────────────┴─────────────┐
                             │ RustBar-settings.exe     │
                             │ searchable control hub   │
                             └──────────────────────────┘
```

Dependency rule: `core-*` never depend on a UI crate; only `suite-coordinator` spawns processes;
every shell-hiding path has a matching restore path.

### How the stock taskbar is hidden (and restored)

1. `FindWindowW("Shell_TrayWnd")` plus an `EnumWindows` sweep for `Shell_SecondaryTrayWnd`.
2. `ShowWindow(SW_HIDE)` on those windows only.
3. `SHAppBarMessage(ABM_NEW)` + `ABM_SETPOS` reserves RustBar's strip so maximised windows stop at
   the bar instead of sliding under it.
4. On clean exit, `WM_DESTROY`, panic (panic hook), coordinator watchdog, tray right-click, or
   `Ctrl + Alt + Shift + R`: `ShowWindow(SW_SHOW)` and `ABM_REMOVE`.

`explorer.exe` keeps running the whole time. File dialogs, UWP activation, and shell plumbing are
untouched. Nothing is injected into another process; the `SetWinEventHook` callback is
out-of-context and runs on RustBar's own message loop.

---

## Install and run (from source)

Requirements:

* Windows 11 (developed against 26H2, build 26300.10075)
* Rust 1.100.1+, `x86_64-pc-windows-msvc`
* MSVC C++ tools **and** the Windows 11 SDK (the SDK supplies `kernel32.lib`; without it no
  MSVC link can succeed)

```powershell
# From a Developer PowerShell for VS, or use the helper script:
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Release

# Then:
.\dist\RustBar.exe
```

Debug build, without hiding the stock taskbar (safe for development):

```powershell
cargo build
.\target\debug\RustBar-bar.exe --no-shell-hide
```

Useful flags:

| Flag | Binary | Effect |
|---|---|---|
| `--no-shell-hide` | `RustBar-bar.exe` | Draw the bar but leave the Windows taskbar visible |
| `--restore-taskbar` | any | Show `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` and exit |
| `--settings` | `RustBar.exe` | Start the coordinator and open the settings hub |
| `<page>` | `RustBar-settings.exe` | Open a page directly (`taskbar`, `theme`, `recovery`, …) |

## Configuration

| Path | Contents |
|---|---|
| `%APPDATA%\RustBar\settings.json` | Everything the settings hub edits |
| `%APPDATA%\RustBar\themes\active.json` | Live theme; edits hot-reload within seconds |
| `%LOCALAPPDATA%\RustBar\Recovery-Vault\` | Registry snapshots, `restore_manifest.json`, `RESTORE_POINTS_INDEX.md` |
| `HKCU\Software\RustBar` | RustBar's only settings key |
| `HKCU\...\CurrentVersion\Run\RustBar` | Optional autostart entry |

Defaults follow the product brief: **bottom** bar, **grouped** window chips with **DWM hover
thumbnails**, **primary monitor only** (any monitor can be pinned in settings), 48 px, and a clock
that mirrors whatever Windows is configured to show — 24h/12h from `iTime`, seconds from the
Windows "show seconds" toggle.

## Themes

| Preset | Intent |
|---|---|
| **Liquid Glass** (default) | Translucent tint, specular top edge, large radius, floating geometry |
| **Windows 11 Native** | Flat, unadorned, native proportions |
| **Obsidian Acrylic Dark** | Smoked glass with a neon accent edge |
| **Compact Pro Telemetry** | Small type, tight spacing, optional telemetry sparklines |

Themes are plain JSON: `{"name": "...", "tint": 3081610268, ...}`. Edit
`%APPDATA%\RustBar\themes\active.json` while the bar runs and it reloads itself.

## Safety and rollback

* **One System Restore Point** is created before RustBar applies shell, registry, startup or hotkey
  changes (configurable to per-section or per-step, with the Windows frequency limit explained in
  the UI). Windows stores these inside the OS-protected `C:\System Volume Information`; RustBar
  never writes there and that folder cannot be relocated.
* Every registry value RustBar writes is exported to the **Recovery Vault** first, so a change can be
  reverted instantly without a reboot.
* **Revert All Changes & Restore Windows Taskbar** is one button in
  *Recovery & Restore Center*, and `Ctrl + Alt + Shift + R` does the same thing from anywhere.
* Creating a restore point needs elevation (`Checkpoint-Computer`); the settings hub reports that
  requirement instead of failing silently.

## Known limitations (v0.1.0)

These are honest gaps, not hidden ones:

* **Third-party tray icons** are not captured yet. RustBar registers and drives its *own* tray icon;
  reading explorer's `ToolbarWindow32` button data cross-process is a separate feature.
* **Jump lists and per-app context menus** (pin / new window / run as admin) are not drawn yet;
  clicking a grouped chip cycles its windows.
* **`Win + I` interception** is not implemented. Re-routing the system `ms-settings:` handler is
  deliberately deferred rather than risk breaking Windows Settings; RustBar's hub opens from the
  bar, the launcher and `RustBar-settings.exe`.
* **Wallpaper, Wi-Fi list, Bluetooth pairing and HDR** open the exact `ms-settings:` page. Those
  subsystems are OS-owned and are marked *Opens Windows System Handler* in the UI.
* **Per-monitor bars** are selectable (primary, mirrored, per-display lists) but only one bar window
  is drawn in this version.
* **Live theme reload** covers colours, radius, blur and typography, not the whole compositor tree.

## Build, test, verify

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Release   # also writes dist\*.sha256
```

The release profile is tuned for size and idle memory: `lto = "fat"`, `codegen-units = 1`,
`opt-level = "s"`, `panic = "abort"`, symbols stripped.

Verified on 2026-12-08: the debug build, `cargo fmt --check`, `cargo clippy -D warnings` and all 23
unit tests are clean, and the four release binaries build and report their version:

| Binary | Size | SHA-256 (first 16) |
|---|---|---|
| `RustBar.exe` | 350,208 B | `3ed1a0bf708dd825` |
| `RustBar-bar.exe` | 461,824 B | `fcd69db43e035756` |
| `RustBar-settings.exe` | 489,472 B | `285ee7c6b89cc094` |
| `RustBar-notch.exe` | 241,152 B | `d1710d2208d836cf` |

Full hashes are in `dist\*.exe.sha256`. The windows themselves were not opened in this build, so
rendering and shell behaviour are compiled but not visually verified.

## Troubleshooting

| Symptom | Fix |
|---|---|
| Windows taskbar disappeared but no RustBar bar | Press `Ctrl + Alt + Shift + R`, or run any RustBar binary with `--restore-taskbar` |
| Maximised windows overlap the bar | Another appbar owns the edge; move RustBar's edge in settings, or restart the coordinator |
| Bar shows but no apps | The window list only includes visible, titled, non-tool windows; check with `--no-shell-hide` first |
| No battery percentage | Desktop systems report no battery; the cluster hides it |
| "Restore point not created" | Run elevated, enable System Restore, or wait out the restore-point frequency limit |
| Empty bar after a crash loop | The coordinator stops restarting after two attempts and restores the Windows taskbar; check `%LOCALAPPDATA%\RustBar` and launch `RustBar-bar.exe` directly to see the error |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Every change must keep the guarantee that the stock taskbar
comes back, and `cargo clippy -- -D warnings` must stay clean.

## License

MIT — see [LICENSE](LICENSE). Third-party attribution in
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
