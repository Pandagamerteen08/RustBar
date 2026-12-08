//! Monitor enumeration, work areas and per-monitor geometry.
//!
//! The bar asks this module where to live; it never assumes a resolution.

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MONITORINFOF_PRIMARY, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::BOOL;

/// A monitor plus the two rectangles RustBar cares about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorInfo {
    /// Handle value, usable as a map key across threads.
    pub handle: isize,
    /// Full monitor bounds in virtual-screen coordinates.
    pub rect: RECT,
    /// Bounds excluding the stock taskbar and other reserved appbars.
    pub work: RECT,
    /// Whether this is the Windows primary display.
    pub primary: bool,
}

impl MonitorInfo {
    pub fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }

    pub fn height(&self) -> i32 {
        self.rect.bottom - self.rect.top
    }

    pub fn work_width(&self) -> i32 {
        self.work.right - self.work.left
    }

    pub fn work_height(&self) -> i32 {
        self.work.bottom - self.work.top
    }
}

fn info_from(hmonitor: HMONITOR) -> Option<MonitorInfo> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(hmonitor, &mut info) }.as_bool() {
        return None;
    }
    Some(MonitorInfo {
        handle: hmonitor.0 as isize,
        rect: info.rcMonitor,
        work: info.rcWork,
        primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

unsafe extern "system" fn monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let out = unsafe { &mut *(data.0 as *mut Vec<MonitorInfo>) };
    if let Some(info) = info_from(hmonitor) {
        out.push(info);
    }
    BOOL(1)
}

/// Every attached display, primary first.
pub fn all() -> Vec<MonitorInfo> {
    let mut out: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_proc),
            LPARAM(&mut out as *mut _ as isize),
        );
    }
    out.sort_by_key(|m| !m.primary);
    out
}

/// The Windows primary display.
pub fn primary() -> Option<MonitorInfo> {
    let all = all();
    all.iter()
        .copied()
        .find(|m| m.primary)
        .or_else(|| all.first().copied())
}

/// The monitor with the given handle value.
pub fn by_handle(handle: isize) -> Option<MonitorInfo> {
    all().into_iter().find(|m| m.handle == handle)
}

/// The monitor a window is nearest to.
pub fn for_window(hwnd: HWND) -> Option<MonitorInfo> {
    let hmonitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    info_from(hmonitor)
}

/// The monitor that contains a point, falling back to the nearest one.
pub fn for_point(x: i32, y: i32) -> Option<MonitorInfo> {
    unsafe {
        info_from(windows::Win32::Graphics::Gdi::MonitorFromPoint(
            windows::Win32::Foundation::POINT { x, y },
            MONITOR_DEFAULTTONEAREST,
        ))
    }
}

/// The physical work area of the primary display without going through a
/// monitor handle (`SPI_GETWORKAREA`).
pub fn primary_work_area() -> RECT {
    let mut rect = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    rect
}

/// True when `rect` covers (almost) the whole monitor, i.e. a fullscreen
/// window rather than a maximised one.
pub fn covers_monitor(rect: RECT, monitor: &MonitorInfo) -> bool {
    let tol = 2;
    rect.left <= monitor.rect.left + tol
        && rect.top <= monitor.rect.top + tol
        && rect.right >= monitor.rect.right - tol
        && rect.bottom >= monitor.rect.bottom - tol
}
