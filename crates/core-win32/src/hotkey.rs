//! Global hotkeys via `RegisterHotKey`.
//!
//! RustBar registers exactly one: `Ctrl + Alt + Shift + R`, the emergency
//! restore that brings the stock Windows taskbar back even if the bar itself
//! is wedged.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_R,
};

/// `WM_HOTKEY`.
pub const WM_HOTKEY: u32 = 0x0312;
/// Identifier of the emergency restore hotkey.
pub const EMERGENCY_RESTORE_ID: i32 = 0x5B01;

/// Register `Ctrl + Alt + Shift + R` against `hwnd`.
pub fn register_emergency_restore(hwnd: Option<HWND>) -> bool {
    unsafe {
        RegisterHotKey(
            hwnd,
            EMERGENCY_RESTORE_ID,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | HOT_KEY_MODIFIERS(0x4000), // MOD_NOREPEAT
            VK_R.0 as u32,
        )
        .is_ok()
    }
}

/// Release the emergency restore hotkey.
pub fn unregister_emergency_restore(hwnd: Option<HWND>) {
    unsafe {
        let _ = UnregisterHotKey(hwnd, EMERGENCY_RESTORE_ID);
    }
}
