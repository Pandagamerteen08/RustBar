//! Thin `windows-sys` (raw FFI) helpers.
//!
//! The rest of the crate uses the `windows` crate for its friendlier `Result`
//! based bindings. A few leaf calls are cheaper and clearer through
//! `windows-sys`, where they are plain C signatures with no wrappers, so those
//! live here and are re-exported as ordinary Rust values.

/// PID of this process, via `windows-sys` `GetCurrentProcessId`.
pub fn current_process_id() -> u32 {
    unsafe { windows_sys::Win32::System::Threading::GetCurrentProcessId() }
}
