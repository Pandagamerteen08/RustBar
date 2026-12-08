# RustBar — personal VS Code guide

> This is **your** guide for the RustBar workspace at `D:\MyApps\rust-taskbar-settings`.
> It is updated after every build. Everything below was verified on this machine unless it is
> explicitly marked *not yet verified*.

---

## 1. Target baseline (verified on this machine)

| Item | Value |
|---|---|
| OS | Windows 11, version 26H2, build 26300.10075 |
| Compiler | `rustc 1.100.1 (20ddd0171 2026-11-25)`, LLVM 23.1.5 |
| Cargo | `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| Host / target | `x86_64-pc-windows-msvc` |
| Edition | 2024 |

**Toolchain note (verified 2026-12-08):** this PC has MSVC 14.52 (VS 18 Community), but its Windows
SDK install has only `Catalogs` and `References` — no `Lib\um\x64\kernel32.lib`, so `link.exe`
reports `LNK1181: cannot open input file 'kernel32.lib'`. `winget install
Microsoft.WindowsSDK.10.0.26100` did not finish here (three `winsdksetup.exe` processes left the
`Lib` folder empty). The import libraries for the verified build came from the NuGet package
`microsoft.windows.sdk.cpp.x64` 10.0.28000.3231, extracted to `/tmp/sdkcpp`:

```bash
SDK=/tmp/sdkcpp/c
MSVC="/c/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.52.37025"
export PATH="$MSVC/bin/Hostx64/x64:$PATH"
export LIB="$(cygpath -w $SDK/um/x64);$(cygpath -w $SDK/ucrt/x64);$(cygpath -w "$MSVC/lib/x64")"
cargo build --release --workspace
```

`scripts\build.ps1` prepends `%ProgramFiles(x86)%\Windows Kits\10\Lib\<newest>\{um,ucrt}\x64` when
those directories exist, which is the normal case on a machine with a complete SDK.

Git Bash also ships a GNU `link` that shadows MSVC's `link.exe`. Always build through
`scripts\build.ps1` or a Developer PowerShell; otherwise you get
`link: extra operand '…rcgu.o'`.

---

## 2. Binaries

Built with:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Release
```

| Binary | Path | Role |
|---|---|---|
| `RustBar.exe` | `dist\RustBar.exe` | Coordinator: starts the bar + notch, watchdog, `\\.\pipe\RustBar`, `Ctrl+Alt+Shift+R` |
| `RustBar-bar.exe` | `dist\RustBar-bar.exe` | The taskbar/topbar: Direct2D, AppBar reservation, launcher, flyouts, hover previews |
| `RustBar-settings.exe` | `dist\RustBar-settings.exe` | Custom Rust Settings & Control Hub |
| `RustBar-notch.exe` | `dist\RustBar-notch.exe` | Optional notch / Dynamic Island |

`dist\*.exe.sha256` holds the SHA-256 of each binary.

Verified release build, 2026-12-08 (`cargo build --release --workspace`, 1m 30s):

| Binary | Size | SHA-256 |
|---|---|---|
| `RustBar.exe` | 350,208 B | `3ed1a0bf708dd825db15c08bd379b04fad5ce3057f796b3a6317f8380f876904` |
| `RustBar-bar.exe` | 461,824 B | `fcd69db43e035756e9ee668c4967892c9bf2ec45d097dcdddfbd5b664a20c70f` |
| `RustBar-settings.exe` | 489,472 B | `285ee7c6b89cc0940d8a0582c00f551c8f8910e6712985c5540e2a9a7c5b0bea` |
| `RustBar-notch.exe` | 241,152 B | `d1710d2208d836cf6b3974c00612ba739691831924c0b87caec1078942abd7d8` |

Status: **see section 7** for exactly what is compiled and working right now.

---

## 3. Launch and test (safe order)

1. **Read-only test first — no shell changes:**

   ```powershell
   .\dist\RustBar-bar.exe --no-shell-hide
   ```

   The bar draws above the Windows taskbar; nothing is hidden. If the bar does not appear, check the
   console output — it prints a Direct2D or window-creation error.

2. **Settings hub:**

   ```powershell
   .\dist\RustBar-settings.exe
   .\dist\RustBar-settings.exe theme
   ```

3. **Real run (hides the stock taskbar):**

   ```powershell
   .\dist\RustBar.exe
   ```

   `RustBar.exe` starts `RustBar-bar.exe` next to it, then (if enabled) `RustBar-notch.exe`.

4. **Stop and restore:**

   * Right-click the RustBar tray icon → *Restore the Windows taskbar*.
   * Or press **`Ctrl + Alt + Shift + R`** (works from anywhere).
   * Or run `.\dist\RustBar.exe --restore-taskbar`.
   * Closing the coordinator (`WM_CLOSE`) also restores everything.

**Never** kill only `RustBar-bar.exe` expecting the taskbar to stay hidden: the watchdog restores the
stock taskbar when the bar exits.

---

## 4. Customize

| What | Where |
|---|---|
| Position (bottom/top/left/right), floating island, thickness, icon scale, grouping, thumbnails, monitor | `RustBar-settings.exe` → **Taskbar & Topbar Studio** |
| Theme preset, corner radius, specular edge, blur, font scale | **Theme & Liquid Glass Studio** (writes `%APPDATA%\RustBar\themes\active.json`) |
| Notch mode (off / compact pill / expanded hub) | **Notch / Dynamic Island** |
| Clock 12h/24h and seconds | Follows Windows by default; overrides live in `settings.json` → `clock` |
| Autostart | **Startup & Default Apps** (writes `HKCU\…\Run\RustBar`) |
| Restore-point granularity | **Recovery & Restore Center** |

Hand-editing settings:

```powershell
notepad "$env:APPDATA\RustBar\settings.json"
```

The bar re-reads the theme file on its own; `settings.json` changes take effect when the bar
restarts (exit the coordinator, then start it again).

Directories:

| Path | Contents |
|---|---|
| `%APPDATA%\RustBar\settings.json` | All settings |
| `%APPDATA%\RustBar\themes\active.json` | Live theme |
| `%LOCALAPPDATA%\RustBar\Recovery-Vault\` | `restore_manifest.json`, `RESTORE_POINTS_INDEX.md`, `registry\*.reg` |
| `C:\System Volume Information` | Where **Windows** stores native restore points (OS-protected, cannot be moved) |

---

## 5. Rollback — three independent ways

1. **Hotkey:** `Ctrl + Alt + Shift + R` → stock taskbar back immediately, bar and notch stopped.
2. **One button:** `RustBar-settings.exe` → *Recovery & Restore Center* →
   **Revert all RustBar changes and restore the Windows taskbar**. This re-imports every `.reg`
   snapshot in the vault, removes the autostart value, and shows the stock taskbar.
3. **Windows itself:** *Recovery & Restore Center* → **Open Windows System Restore** (`rstrui.exe`),
   or Settings → System → Recovery. Pick the `RustBar-Initial-Backup-*` point.

Manual emergency restore, if RustBar cannot start at all:

```powershell
.\dist\RustBar.exe --restore-taskbar
```

or, from Task Manager → Run new task:

```powershell
powershell -Command "& { Add-Type -Name U -Namespace W -MemberDefinition '[DllImport(\"user32.dll\")] public static extern bool ShowWindow(IntPtr h, int c);'; [W.U]::ShowWindow((Get-Process explorer).MainWindowHandle, 5) }"
```

`explorer.exe` is never killed or renamed by RustBar, so File Explorer, file dialogs and shell
plumbing keep working throughout.

---

## 6. Build, test, verify

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Release
```

Release profile: `opt-level = "s"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`,
`strip = "symbols"`.

### Verified results, 2026-12-08

| Check | Result |
|---|---|
| `cargo build --workspace` | Pass, no warnings |
| `cargo fmt --all -- --check` | Pass after `cargo fmt` |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass, no warnings |
| `cargo test --workspace` | Pass: 23 tests (core-theme 13, core-win32 4, core-restore 6) |
| `cargo build --release --workspace` | Pass in 1m 30s, four `.exe` staged in `dist\` |
| `RustBar.exe --version`, `RustBar-settings.exe --version` | Both print `0.1.0`, exit 0 |

**Not verified:** the bar, settings window and notch were never opened interactively in this build,
so rendering, AppBar reservation, thumbnails and the notch pill are compiled but not seen running.

---

## 7. Implementation checklist

| Area | State |
|---|---|
| Cargo workspace, 7 crates, 4 binaries | Implemented |
| Stock taskbar hide/restore (`Shell_TrayWnd`, `Shell_SecondaryTrayWnd`) | Implemented |
| AppBar reservation (`ABM_NEW` / `ABM_SETPOS` / `ABM_REMOVE`) | Implemented |
| Direct2D + DirectWrite bar rendering, DPI-aware | Implemented |
| Bar edges bottom/top/left/right, docked/floating, 28–64 px | Implemented (edge change applies on bar restart) |
| Grouped/app windows, click to focus or cycle | Implemented |
| DWM hover thumbnails (`DwmRegisterThumbnail`) | Implemented |
| Launcher: start-menu scan, fuzzy search, settings pages, power actions | Implemented |
| Quick Settings flyout: master volume, mute, per-app mute via Core Audio | Implemented |
| Calendar flyout | Implemented |
| Clock matching Windows 12/24h + seconds | Implemented |
| Live theme presets + JSON hot reload | Implemented |
| Notch / Dynamic Island with SMTC metadata + transport + fullscreen hide | Implemented |
| Settings hub: 14 pages, search, native toggles/sliders, MS handler fallbacks | Implemented |
| Recovery Vault, manifest, index, `.reg` snapshots, rollback | Implemented |
| System Restore point creation via `Checkpoint-Computer` | Implemented (needs elevation) |
| Coordinator watchdog + `\\.\pipe\RustBar` + `Ctrl+Alt+Shift+R` | Implemented |
| Third-party tray icon capture | **Not implemented** (own tray icon only) |
| Jump lists / right-click app menus | **Not implemented** |
| `Win + I` interception | **Not implemented** (deliberate) |
| Multi-monitor bar windows | **Partial** (same-monitor only; setting stored) |
| RAM benchmark | **Not measured yet** |

*Last updated after the v0.1.0 build. See `CHANGELOG.md` for history.*
