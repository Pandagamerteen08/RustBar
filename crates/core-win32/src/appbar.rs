//! `SHAppBarMessage` wrapper.
//!
//! Without this, maximised windows would slide under the RustBar and leave
//! dead gaps over the stock taskbar's reserved strip. Registering an appbar
//! with `ABM_NEW` and setting its position with `ABM_SETPOS` makes Windows
//! treat RustBar exactly like a real shell bar for work-area purposes.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    APPBARDATA, SHAppBarMessage,
};

/// Screen edge a bar is docked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

impl Edge {
    /// Raw `ABE_*` value.
    pub fn abe(self) -> u32 {
        match self {
            Edge::Left => ABE_LEFT,
            Edge::Top => ABE_TOP,
            Edge::Right => ABE_RIGHT,
            Edge::Bottom => ABE_BOTTOM,
        }
    }

    /// Parse the settings-file spelling.
    pub fn parse(s: &str) -> Edge {
        match s.to_ascii_lowercase().as_str() {
            "top" => Edge::Top,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => Edge::Bottom,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Edge::Left => "left",
            Edge::Top => "top",
            Edge::Right => "right",
            Edge::Bottom => "bottom",
        }
    }

    /// True when the bar spans horizontally (top/bottom).
    pub fn is_horizontal(self) -> bool {
        matches!(self, Edge::Top | Edge::Bottom)
    }
}

/// A registered appbar owned by one window.
pub struct AppBar {
    hwnd: HWND,
    edge: Edge,
    callback_message: u32,
    registered: bool,
}

impl AppBar {
    /// Register `hwnd` as a new appbar. `callback_message` receives
    /// `ABN_*` notifications in the window's message loop.
    pub fn register(hwnd: HWND, edge: Edge, callback_message: u32) -> Option<Self> {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: callback_message,
            uEdge: edge.abe(),
            ..Default::default()
        };
        let ok = unsafe { SHAppBarMessage(ABM_NEW, &mut data) } != 0;
        ok.then_some(Self {
            hwnd,
            edge,
            callback_message,
            registered: true,
        })
    }

    pub fn edge(&self) -> Edge {
        self.edge
    }

    /// Move the reserved strip. Returns the rectangle Windows actually
    /// granted after `ABM_QUERYPOS` negotiation, which is what the bar must
    /// draw into.
    pub fn set_position(&mut self, mut rect: RECT) -> RECT {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uCallbackMessage: self.callback_message,
            uEdge: self.edge.abe(),
            rc: rect,
            ..Default::default()
        };
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            rect = data.rc;
            // Windows may shrink the requested strip; re-anchor the edge the
            // bar owns so we never float one pixel away from the screen edge.
            match self.edge {
                Edge::Bottom => rect.top = rect.bottom - (data.rc.bottom - data.rc.top),
                Edge::Top => rect.bottom = rect.top + (data.rc.bottom - data.rc.top),
                Edge::Right => rect.left = rect.right - (data.rc.right - data.rc.left),
                Edge::Left => rect.right = rect.left + (data.rc.right - data.rc.left),
            }
            data.rc = rect;
            SHAppBarMessage(ABM_SETPOS, &mut data);
            data.rc
        }
    }

    /// Change the docked edge without re-registering.
    pub fn set_edge(&mut self, edge: Edge) {
        self.edge = edge;
    }

    /// Remove the reservation and unregister. Safe to call twice.
    pub fn remove(&mut self) {
        if !self.registered {
            return;
        }
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uCallbackMessage: self.callback_message,
            uEdge: self.edge.abe(),
            ..Default::default()
        };
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut data);
        }
        self.registered = false;
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        self.remove();
    }
}
