//! The stock Windows 11 26H2 taskbar: find it, hide it, always put it back.
//!
//! `explorer.exe` is never touched, renamed or killed. RustBar only calls
//! `ShowWindow(SW_HIDE)` on the two shell taskbar window classes, so every
//! piece of Windows shell plumbing that depends on explorer.exe - file
//! dialogs, UWP activation, the notification area host, `IFileOpenDialog` -
//! keeps working exactly as before.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, IsWindowVisible, SW_HIDE, SW_SHOW, ShowWindow,
};
use windows::core::BOOL;

/// Primary taskbar window class on the main display.
pub const PRIMARY_CLASS: &str = "Shell_TrayWnd";
/// Per-monitor taskbar window class on every secondary display.
pub const SECONDARY_CLASS: &str = "Shell_SecondaryTrayWnd";

/// Window class of the notification area host inside the tray.
pub const TRAY_NOTIFY_CLASS: &str = "TrayNotifyWnd";

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

unsafe extern "system" fn collect_proc(hwnd: HWND, data: LPARAM) -> BOOL {
    let out = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    out.push(hwnd);
    BOOL(1)
}

fn top_level_windows() -> Vec<HWND> {
    let mut out: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_proc), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

/// The primary stock taskbar, if explorer.exe is running as the shell.
pub fn primary_taskbar() -> Option<HWND> {
    unsafe {
        FindWindowW(
            windows::core::w!("Shell_TrayWnd"),
            windows::core::PCWSTR::null(),
        )
        .ok()
    }
}

/// Every stock taskbar window, primary and secondary.
pub fn all_taskbars() -> Vec<HWND> {
    top_level_windows()
        .into_iter()
        .filter(|hwnd| {
            let class = class_of(*hwnd);
            class == PRIMARY_CLASS || class == SECONDARY_CLASS
        })
        .collect()
}

/// Hide the primary and every secondary stock taskbar. Returns how many
/// windows were hidden.
pub fn hide_taskbars() -> usize {
    let mut hidden = 0;
    for hwnd in all_taskbars() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        hidden += 1;
    }
    hidden
}

/// Restore the primary and every secondary stock taskbar.
pub fn show_taskbars() -> usize {
    let mut shown = 0;
    for hwnd in all_taskbars() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        shown += 1;
    }
    shown
}

/// True when at least one stock taskbar window is visible.
pub fn taskbars_visible() -> bool {
    all_taskbars()
        .into_iter()
        .any(|hwnd| unsafe { IsWindowVisible(hwnd) }.as_bool())
}

/// Hide only the secondary taskbars, which is what "primary monitor only"
/// mode needs.
pub fn hide_secondary_taskbars() -> usize {
    let mut hidden = 0;
    for hwnd in all_taskbars() {
        if class_of(hwnd) == SECONDARY_CLASS {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            hidden += 1;
        }
    }
    hidden
}

/// True when explorer.exe has a primary taskbar - i.e. the Windows shell is
/// alive and RustBar can safely sit in front of it.
pub fn shell_is_running() -> bool {
    primary_taskbar().is_some()
}

/// Open a `ms-settings:` page (or any URI / path) with the user's default
/// handler. Used for the explicit "Opens Windows System Handler" fallbacks.
pub fn open_uri(uri: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = crate::wide(uri);
    let operation = crate::wide("open");
    unsafe {
        let handle = windows::Win32::UI::Shell::ShellExecuteW(
            None,
            windows::core::PCWSTR(operation.as_ptr()),
            windows::core::PCWSTR(wide.as_ptr()),
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        handle.0 as isize > 32
    }
}
