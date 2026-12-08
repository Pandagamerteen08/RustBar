## What changed

<!-- One paragraph. Link the issue: Closes #123 -->

## Crate(s) touched

- [ ] `core-win32`
- [ ] `core-theme`
- [ ] `core-restore`
- [ ] `mod-taskbar` (`RustBar-bar.exe`)
- [ ] `mod-notch` (`RustBar-notch.exe`)
- [ ] `rust-settings` (`RustBar-settings.exe`)
- [ ] `suite-coordinator` (`RustBar.exe`)
- [ ] repository / CI / docs only

## Safety checklist (required)

- [ ] I did not modify, rename, hook or delete `explorer.exe` or `taskmgr.exe`
- [ ] I did not add a Task Manager module, a File Explorer replacement, or any debloating
- [ ] Every new path that hides `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` restores it on
      clean exit, panic, `Ctrl + Alt + Shift + R`, and watchdog recovery
- [ ] New registry writes are limited to `HKCU\Software\RustBar` (or the `RustBar` Run
      value) and are snapshotted before being applied
- [ ] No new elevation requirement for normal operation
- [ ] No new network listener, telemetry, or outbound connection
- [ ] `unsafe` additions are minimal and carry a `// SAFETY:` comment

## Verification

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo build --release --target x86_64-pc-windows-msvc`

Manually tested on:

| Field | Value |
| --- | --- |
| Windows build | <!-- winver --> |
| Monitor setup | |
| Theme preset | |
| Stock taskbar restored after test? | <!-- yes / no --> |

## Screenshots / recording

<!-- For visual changes. -->

## Notes for reviewers

<!-- Trade-offs, known limitations, follow-up work. -->
