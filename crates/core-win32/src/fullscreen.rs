//! Fullscreen detection for the notch / Dynamic Island auto-retract.
//!
//! Two independent signals are combined, because either one alone has blind
//! spots: the shell's own user-notification state (catches exclusive
//! Direct3D games and presentation mode) and a foreground-window geometry
//! test (catches borderless fullscreen video that Windows does not classify).

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, IsWindowVisible,
};

use crate::monitors;

/// True when Windows itself reports a fullscreen / presentation state.
pub fn notification_state_is_fullscreen() -> bool {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => {
            state.0 == QUNS_RUNNING_D3D_FULL_SCREEN.0
                || state.0 == QUNS_PRESENTATION_MODE.0
                || state.0 == QUNS_BUSY.0
        }
        Err(_) => false,
    }
}

/// True when the foreground window's bounds cover a whole monitor.
pub fn foreground_covers_monitor() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }
    let Some(monitor) = monitors::for_window(hwnd) else {
        return false;
    };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    monitors::covers_monitor(rect, &monitor)
}

/// Combined signal: should the notch hide right now?
pub fn should_hide_overlay() -> bool {
    notification_state_is_fullscreen() || foreground_covers_monitor()
}
