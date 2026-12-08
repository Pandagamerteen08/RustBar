//! Process identity helpers: PID to executable path, elevation state and the
//! single-instance mutex used by every RustBar binary.

use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// PID that owns a window.
pub fn pid_for_window(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

/// Full executable path for a PID, or `None` for protected / exited processes.
pub fn exe_path_for_pid(pid: u32) -> Option<PathBuf> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(
            &buf[..size as usize],
        )))
    }
}

/// Executable file stem for a PID, e.g. `chrome`.
pub fn exe_stem_for_pid(pid: u32) -> String {
    exe_path_for_pid(pid)
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| format!("pid{pid}"))
}

/// Whether the current process runs elevated. RustBar never needs this for
/// normal operation; only `Checkpoint-Computer` and HKLM snapshots do.
pub fn is_elevated() -> bool {
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

/// Held for the lifetime of the process. `None` means another RustBar instance
/// already owns the name.
pub struct InstanceGuard {
    _handle: HANDLE,
}

/// Acquire a named single-instance mutex (e.g. `Local\\RustBar-bar`).
pub fn single_instance(name: &str) -> Option<InstanceGuard> {
    let wide = crate::wide(name);
    unsafe {
        let handle = windows::Win32::System::Threading::CreateMutexW(
            None,
            false,
            windows::core::PCWSTR(wide.as_ptr()),
        )
        .ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            None
        } else {
            Some(InstanceGuard { _handle: handle })
        }
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self._handle);
        }
    }
}
