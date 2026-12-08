//! Per-monitor DPI helpers.
//!
//! RustBar opts into `PER_MONITOR_AWARE_V2` before creating any window so that
//! a 150% laptop panel and a 100% external display both get crisp geometry and
//! no DWM bitmap stretching.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};

/// 96 DPI is the Windows 100% baseline.
pub const BASE_DPI: f32 = 96.0;

/// Best-effort process-wide DPI awareness. Safe to call more than once; a
/// second call fails harmlessly once awareness is already set.
pub fn enable_per_monitor_v2() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// DPI of the monitor a window is currently on (96 when the call fails).
pub fn dpi_for_window(hwnd: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 96 } else { dpi }
}

/// Scale factor (1.0 at 100%, 1.5 at 150%) for the monitor a window is on.
pub fn scale_for_window(hwnd: HWND) -> f32 {
    dpi_for_window(hwnd) as f32 / BASE_DPI
}

/// DPI of the primary display.
pub fn system_dpi() -> u32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 { 96 } else { dpi }
}

/// Primary-display scale factor.
pub fn system_scale() -> f32 {
    system_dpi() as f32 / BASE_DPI
}

/// Convert a DPI-independent design unit into physical pixels.
pub fn dip(value: f32, scale: f32) -> f32 {
    value * scale
}
