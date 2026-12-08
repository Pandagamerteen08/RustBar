//! Minimal window host: class registration, a global message-handler table,
//! DWM backdrop/rounding, and the message pump.
//!
//! Handlers are looked up by window key in a `Mutex<HashMap<..>>`; the lock is
//! released before a handler runs, so a handler may safely create or destroy
//! windows without deadlocking.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect,
    GetMessageW, GetWindowRect, IDC_ARROW, LoadCursorW, MSG, PostQuitMessage, RegisterClassExW,
    SW_HIDE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_NCCREATE, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::{Bounds, hwnd_key, wide};

/// Window messages the binaries need to match on, re-exported so they do not
/// have to import `windows` themselves.
pub use windows::Win32::UI::WindowsAndMessaging::{WM_CLOSE, WM_DESTROY};

/// First application-private message id.
pub const WM_APP: u32 = 0x8000;

/// Handler signature: return `Some(lresult)` to mark the message handled.
pub type Handler = Arc<dyn Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT> + Send + Sync>;

fn handlers() -> &'static Mutex<HashMap<isize, Handler>> {
    static HANDLERS: OnceLock<Mutex<HashMap<isize, Handler>>> = OnceLock::new();
    HANDLERS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Attach (or replace) the handler for a window.
pub fn set_handler(hwnd: HWND, handler: Handler) {
    if let Ok(mut map) = handlers().lock() {
        map.insert(hwnd_key(hwnd), handler);
    }
}

/// Detach the handler for a window.
pub fn clear_handler(hwnd: HWND) {
    if let Ok(mut map) = handlers().lock() {
        map.remove(&hwnd_key(hwnd));
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let handler = handlers()
        .lock()
        .ok()
        .and_then(|map| map.get(&hwnd_key(hwnd)).cloned());
    if let Some(handler) = handler
        && let Some(result) = handler(hwnd, msg, wparam, lparam)
    {
        return result;
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn ensure_class(class: &str) -> windows::core::Result<()> {
    static CLASSES: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut registered = CLASSES
        .lock()
        .map_err(|_| windows::core::Error::from_thread())?;
    if registered.iter().any(|c| c == class) {
        return Ok(());
    }
    let class_name = wide(class);
    let module = unsafe { GetModuleHandleW(None)? };
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW)? };
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        hInstance: HINSTANCE(module.0),
        hCursor: cursor,
        lpszClassName: windows::core::PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    let atom = unsafe { RegisterClassExW(&wc) };
    if atom == 0 {
        // ERROR_CLASS_ALREADY_EXISTS means another RustBar binary in this
        // process registered it first, which is fine.
        let err = windows::core::Error::from_thread();
        if err.code().0 as u32 != 0x8007_0582 {
            return Err(err);
        }
    }
    registered.push(class.to_string());
    Ok(())
}

/// Builder for a RustBar window.
pub struct WindowBuilder {
    class: String,
    title: String,
    ex_style: WINDOW_EX_STYLE,
    style: WINDOW_STYLE,
    bounds: Bounds,
    topmost: bool,
    tool_window: bool,
    no_activate: bool,
    dark: bool,
    rounded: bool,
    backdrop: bool,
}

impl WindowBuilder {
    pub fn new(class: &str, title: &str) -> Self {
        Self {
            class: class.to_string(),
            title: title.to_string(),
            ex_style: WINDOW_EX_STYLE(0),
            style: WS_POPUP,
            bounds: Bounds::new(0.0, 0.0, 640.0, 48.0),
            topmost: false,
            tool_window: true,
            no_activate: false,
            dark: true,
            rounded: true,
            backdrop: false,
        }
    }

    pub fn bounds(mut self, bounds: Bounds) -> Self {
        self.bounds = bounds;
        self
    }

    pub fn topmost(mut self, topmost: bool) -> Self {
        self.topmost = topmost;
        self
    }

    /// Keep the window out of Alt+Tab and the taskbar.
    pub fn tool_window(mut self, tool_window: bool) -> Self {
        self.tool_window = tool_window;
        self
    }

    /// Show without stealing focus (flyouts, notch).
    pub fn no_activate(mut self, no_activate: bool) -> Self {
        self.no_activate = no_activate;
        self
    }

    /// Follow the Windows app theme.
    pub fn dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }

    /// Request a Windows 11 acrylic/mica backdrop from the compositor.
    pub fn acrylic(mut self, backdrop: bool) -> Self {
        self.backdrop = backdrop;
        self
    }

    pub fn create(self) -> windows::core::Result<Window> {
        ensure_class(&self.class)?;
        let mut ex_style = self.ex_style;
        if self.tool_window {
            ex_style |= WS_EX_TOOLWINDOW;
        }
        if self.topmost {
            ex_style |= WS_EX_TOPMOST;
        }
        if self.no_activate {
            ex_style |= WS_EX_NOACTIVATE;
        }
        let class_name = wide(&self.class);
        let title = wide(&self.title);
        let module = unsafe { GetModuleHandleW(None)? };
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                windows::core::PCWSTR(class_name.as_ptr()),
                windows::core::PCWSTR(title.as_ptr()),
                self.style,
                self.bounds.x as i32,
                self.bounds.y as i32,
                self.bounds.w as i32,
                self.bounds.h as i32,
                None,
                None,
                Some(HINSTANCE(module.0)),
                None,
            )?
        };
        let window = Window { hwnd };
        unsafe {
            if self.dark {
                let enabled: u32 = 1;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &enabled as *const u32 as *const _,
                    std::mem::size_of::<u32>() as u32,
                );
            }
            if self.rounded {
                let preference = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &preference as *const _ as *const _,
                    std::mem::size_of_val(&preference) as u32,
                );
            }
            if self.backdrop {
                let backdrop = DWMSBT_TRANSIENTWINDOW;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop as *const _ as *const _,
                    std::mem::size_of_val(&backdrop) as u32,
                );
            }
        }
        Ok(window)
    }
}

/// A created window handle.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    hwnd: HWND,
}

impl Window {
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn key(&self) -> isize {
        hwnd_key(self.hwnd)
    }

    /// Show normally and activate.
    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
        }
    }

    /// Show without taking focus.
    pub fn show_inactive(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.hwnd) }.as_bool()
    }

    pub fn bounds(&self) -> Bounds {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(self.hwnd, &mut rect) }.is_err() {
            return Bounds::default();
        }
        Bounds::from_rect(rect)
    }

    pub fn client_size(&self) -> (u32, u32) {
        let mut rect = RECT::default();
        if unsafe { GetClientRect(self.hwnd, &mut rect) }.is_err() {
            return (0, 0);
        }
        (
            (rect.right - rect.left).max(0) as u32,
            (rect.bottom - rect.top).max(0) as u32,
        )
    }

    /// Move and resize in screen coordinates.
    pub fn set_bounds(&self, bounds: Bounds) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                bounds.x as i32,
                bounds.y as i32,
                bounds.w as i32,
                bounds.h as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }

    pub fn set_topmost(&self, topmost: bool) {
        let insert_after = if topmost {
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST)
        } else {
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST)
        };
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn destroy(&self) {
        clear_handler(self.hwnd);
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(self.hwnd);
        }
    }

    /// Ask the current thread's message loop to exit.
    pub fn quit(code: i32) {
        unsafe {
            PostQuitMessage(code);
        }
    }
}

/// Convert a message to a client-space mouse position.
pub fn mouse_position(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 as u32 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

/// Convert a message to a signed wheel delta.
pub fn wheel_delta(wparam: WPARAM) -> f32 {
    ((wparam.0 as u32 >> 16) & 0xFFFF) as i16 as f32
}

/// Handles to the messages the bar and flyouts care about.
pub const WM_PAINT: u32 = 0x000F;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_DISPLAYCHANGE: u32 = 0x007E;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_RETURN: u32 = 0x0D;
pub const WM_DESTROY_MSG: u32 = WM_DESTROY;
pub const WM_NCCREATE_MSG: u32 = WM_NCCREATE;

/// Pump messages until `WM_QUIT`; returns the quit code.
pub fn run_message_loop() -> i32 {
    let mut msg = MSG::default();
    loop {
        let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if ret.0 <= 0 {
            break;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    msg.wParam.0 as i32
}

/// Pump messages until `should_stop()` returns true, without blocking
/// indefinitely: `PeekMessage` keeps the coordinator responsive to child
/// process exits. Returns the number of messages dispatched.
pub fn pump_once() -> usize {
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW};
    let mut count = 0;
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
            return count;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        count += 1;
    }
    count
}
