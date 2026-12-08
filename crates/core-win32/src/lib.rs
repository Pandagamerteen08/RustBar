//! # core-win32
//!
//! Safe, idiomatic Rust abstractions over the Win32 surfaces RustBar needs:
//! AppBar work-area reservation, stock-taskbar hiding, WinEvent lifecycle and
//! foreground tracking, DWM live thumbnails, the Shell_NotifyIcon tray host,
//! Core Audio endpoint/session volume, SMTC media transport, fullscreen
//! detection, DPI and monitor geometry, Direct2D + DirectWrite drawing.
//!
//! Every wrapper is deliberately small, because RustBar hides a live Windows
//! shell and must always be able to put it back (see [`shell`]).

/// Re-export of the official Microsoft `windows` crate, so every RustBar
/// binary uses exactly the same bindings and types.
pub use windows;

pub mod appbar;
pub mod audio;
pub mod dpi;
pub mod events;
pub mod fullscreen;
pub mod gfx;
pub mod hotkey;
pub mod mft;
pub mod monitors;
pub mod paths;
pub mod process;
pub mod raw;
pub mod registry;
pub mod shell;
pub mod thumbnails;
pub mod tray;
pub mod ui;
pub mod window;

use windows::core::PCWSTR;

/// A DPI-independent rectangle. RustBar lays out in physical pixels, so every
/// value here is already scaled by the owning window's DPI factor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Bounds {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Shrink on every side.
    pub fn inset(&self, amount: f32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w: (self.w - amount * 2.0).max(0.0),
            h: (self.h - amount * 2.0).max(0.0),
        }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    pub fn from_rect(rect: windows::Win32::Foundation::RECT) -> Self {
        Self {
            x: rect.left as f32,
            y: rect.top as f32,
            w: (rect.right - rect.left) as f32,
            h: (rect.bottom - rect.top) as f32,
        }
    }

    pub fn to_rect(&self) -> windows::Win32::Foundation::RECT {
        windows::Win32::Foundation::RECT {
            left: self.x as i32,
            top: self.y as i32,
            right: self.right() as i32,
            bottom: self.bottom() as i32,
        }
    }
}

/// Encode a Rust string as a NUL-terminated UTF-16 buffer for `*W` APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Borrow an already NUL-terminated UTF-16 buffer as a `PCWSTR`.
///
/// The caller must keep `buf` alive for as long as the returned pointer is used.
pub fn pcw(buf: &[u16]) -> PCWSTR {
    PCWSTR(buf.as_ptr())
}

/// Decode a fixed-size UTF-16 buffer up to its first NUL.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Numeric key for a window handle, suitable for maps and channel messages.
///
/// Values cross thread boundaries as `isize`, never as `HWND`, so nothing in
/// RustBar has to make raw handles `Send`.
pub fn hwnd_key(hwnd: windows::Win32::Foundation::HWND) -> isize {
    hwnd.0 as isize
}
