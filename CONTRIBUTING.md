# Contributing to RustBar

Thanks for taking the time to contribute. RustBar is a pure-Rust Windows 11 shell
replacement, so a change that looks harmless in a test can hide the user's taskbar on
real hardware. Read the safety rules below before opening a pull request.

## 1. Toolchain

RustBar targets **Windows 11 26H2 (build 26300.10075)** and is built only for the
**x86_64-pc-windows-msvc** ABI.

| Requirement | Version |
| --- | --- |
| Rust | **1.100.1 or newer** (stable, edition 2024) |
| Host / target | `x86_64-pc-windows-msvc` |
| Linker | MSVC (Visual Studio Build Tools, "Desktop development with C++") |
| Optional | Windows SDK 10.0.26100 or newer |

```powershell
rustup update stable
rustup default stable-x86_64-pc-windows-msvc
rustup target add x86_64-pc-windows-msvc
```

Verify:

```powershell
rustc --version   # rustc 1.100.1 (or newer)
cargo --version
```

No C++, .NET, WinUI 3, Electron, Tauri/WebView2, Chromium, Node.js or Python may be
introduced at build time or runtime. Every window, tray host and flyout is native Rust
built on the official `windows` / `windows-sys` crates.

## 2. Build, format, lint, test

```powershell
cargo build --release --target x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

All four commands must pass. CI runs exactly these, in that spirit; a pull request that
only passes locally because of a `#[allow(...)]` added to silence a lint will be
rejected. Fix the cause instead of suppressing the warning. If a suppression is genuinely
required (for example an FFI signature dictated by the Win32 ABI), add a comment that
names the API and the reason.

Release binaries produced by `cargo build --release` are:

| Crate | Output |
| --- | --- |
| `suite-coordinator` | `RustBar.exe` |
| `mod-taskbar` | `RustBar-bar.exe` |
| `rust-settings` | `RustBar-settings.exe` |
| `mod-notch` | `RustBar-notch.exe` |

Checksums are generated for every release artifact (`certutil -hashfile <exe> SHA256` or
`Get-FileHash`). `Cargo.lock` is committed so binary builds are reproducible.

## 3. Crate architecture boundaries

The workspace is layered. Dependencies must point **downward only**:

```
suite-coordinator ──► mod-taskbar ──► core-theme
        │                 │              │
        │                 ├──► core-win32
        │                 └──► core-restore
        ├──► rust-settings ──► core-theme, core-win32, core-restore
        └──► mod-notch ──► core-theme, core-win32
```

Rules:

* `core-win32`, `core-theme` and `core-restore` **must not** depend on `mod-taskbar`,
  `mod-notch`, `rust-settings` or `suite-coordinator`. They are libraries, not shells.
* UI/process crates (`mod-taskbar`, `mod-notch`, `rust-settings`) may depend on the
  `core-*` crates. They must not depend on each other.
* Only `suite-coordinator` spawns child processes, owns the named-pipe IPC server, and
  registers the global recovery hotkey. Other crates expose functionality through
  library calls; they do not launch `RustBar.exe` themselves.
* No crate may reach into another crate's `mod` internals; only the public API is used.
* `unsafe` is confined to `core-win32` (and the thin window/COM glue in UI crates).
  Prefer a safe wrapper over documenting an unsafe invariant in a UI crate.

## 4. Safety rules (non-negotiable)

1. **Never** delete, rename, replace or hook `explorer.exe` or `taskmgr.exe`, and never
   create `IFEO`/AppInit entries for them. `explorer.exe` stays alive for shell plumbing
   and `IFileOpenDialog`.
2. **No Task Manager module.** RustBar does not report, kill or manage processes as a
   Task Manager replacement.
3. **No debloating.** Do not remove, unregister or disable Windows packages, capabilities
   or services.
4. Every code path that hides `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` must have a
   matching restore path: clean exit, panic hook, `Ctrl + Alt + Shift + R`, and watchdog
   restart in `RustBar.exe`. A PR that can hide the stock taskbar without restoring it is
   not mergeable.
5. No privilege elevation during normal operation. Elevation is only used for
   `Checkpoint-Computer` (System Restore Point creation) and HKLM registry snapshots, and
   only after explicit user consent.
6. No network listeners, no telemetry, no auto-update downloads. IPC is localhost named
   pipes under `\\.\pipe\` only.
7. Registry writes belong to `HKCU\Software\RustBar` and, when the user enables it, the
   `HKCU\...\Run` value `RustBar`. Nothing else, ever, without a snapshot.

## 5. Coding style

* `cargo fmt` with the repository `rustfmt.toml` (stable-only options, max width 100).
* Public items documented with `///`; crate-level `//!` docs explaining the module's role.
* Errors: `Result<T, E>` with a project error type; no `unwrap()`/`expect()` on paths that
  can fail at runtime (window creation, registry, COM). `expect("...")` is acceptable only
  for genuinely impossible invariants and must explain why.
* Theme/config fields are `serde`-serialized with `#[serde(default)]` so old
  `%APPDATA%\RustBar\settings.json` files keep loading after a schema addition.
* Keep `unsafe` blocks small, with a `// SAFETY:` comment naming the Win32 contract.

## 6. Commit style and sign-off

Conventional Commits, imperative mood, one logical change per commit:

```
feat(mod-taskbar): add per-monitor geometry for secondary bars
fix(core-win32): restore Shell_SecondaryTrayWnd on panic
docs(guide): document Ctrl + Alt + Shift + R recovery
```

Add a sign-off line to certify you wrote the change or have the right to submit it
(Developer Certificate of Origin 1.1):

```powershell
git commit -s -m "fix(core-win32): restore stock taskbar on AppBar removal failure"
```

## 7. Pull requests

1. Branch from `main`; keep the branch focused.
2. Fill in `.github/PULL_REQUEST_TEMPLATE.md`, including the safety checklist.
3. Link the issue it closes.
4. Describe how you tested on Windows 11 26H2, and how you recovered the stock taskbar.
5. CI must be green; a maintainer reviews for safety first, then performance.
6. Screenshots or a short screen recording are welcome for visual changes.

## 8. Reporting bugs and security issues

* Functional bugs: `.github/ISSUE_TEMPLATE/bug_report.md`, with `winver` output and the
  exact RustBar version from `RustBar-settings.exe` → System & About.
* Security issues: see [SECURITY.md](SECURITY.md). Do not open a public issue for a
  privilege or shell-integrity problem.
* Conduct issues: see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
