//! `Shell_NotifyIcon` tray host.
//!
//! RustBar registers its own notification-area icon here so the bar itself is
//! always reachable (restore the stock taskbar, open settings, quit). Third
//! party tray icons belong to explorer.exe's toolbar and are a separate,
//! cross-process feature; this module deliberately does not inject anything.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONDATAW_0, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{IDI_APPLICATION, LoadIconW};

/// Tray callback event: left click released.
pub const TRAY_LEFT_CLICK: u32 = 0x0202;
/// Tray callback event: right click released.
pub const TRAY_RIGHT_CLICK: u32 = 0x0205;
/// Tray callback event: pointer entered the icon (v4).
pub const TRAY_MOUSE_ENTER: u32 = 0x0400 + 1;

/// One registered tray icon.
pub struct TrayIcon {
    hwnd: HWND,
    id: u32,
    callback_message: u32,
    added: bool,
}

impl TrayIcon {
    /// Add an icon with the stock application icon and a tooltip.
    pub fn add(hwnd: HWND, id: u32, callback_message: u32, tooltip: &str) -> Option<Self> {
        let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.ok();
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: id,
            uFlags: NIF_MESSAGE
                | NIF_TIP
                | if icon.is_some() {
                    NIF_ICON
                } else {
                    NIF_MESSAGE
                },
            uCallbackMessage: callback_message,
            hIcon: icon.unwrap_or_default(),
            ..Default::default()
        };
        let tip = crate::wide(tooltip);
        let copy = tip.len().min(data.szTip.len());
        data.szTip[..copy].copy_from_slice(&tip[..copy]);

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool();
        if !added {
            return None;
        }
        // Opt into NOTIFYICON_VERSION_4 so the callback carries screen
        // coordinates and a stable icon id.
        unsafe {
            data.Anonymous = NOTIFYICONDATAW_0 {
                uVersion: NOTIFYICON_VERSION_4,
            };
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
        Some(Self {
            hwnd,
            id,
            callback_message,
            added: true,
        })
    }

    /// Update the hover tooltip.
    pub fn set_tooltip(&mut self, tooltip: &str) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            uFlags: NIF_TIP,
            uCallbackMessage: self.callback_message,
            ..Default::default()
        };
        let tip = crate::wide(tooltip);
        let copy = tip.len().min(data.szTip.len());
        data.szTip[..copy].copy_from_slice(&tip[..copy]);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
    }

    /// Remove the icon. Safe to call more than once.
    pub fn remove(&mut self) {
        if !self.added {
            return;
        }
        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
        self.added = false;
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Decode a `NOTIFYICON_VERSION_4` callback into `(event, icon id)`.
pub fn decode(wparam: usize, lparam: isize) -> (u32, u32) {
    let raw = lparam as u32;
    let event = raw & 0xFFFF;
    let id = (raw >> 16) & 0xFFFF;
    let _ = wparam;
    (event, id)
}
