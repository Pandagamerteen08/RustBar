//! DWM live window previews.
//!
//! `DwmRegisterThumbnail` renders the live contents of another window inside a
//! destination window without capturing pixels on the CPU, which is why the
//! bar's hover previews cost almost nothing.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties,
};

/// One registered live thumbnail. Dropping it unregisters the preview.
pub struct LivePreview {
    id: isize,
    destination: HWND,
    source: HWND,
}

impl LivePreview {
    /// Register `source` so its live contents render inside `destination`.
    pub fn new(destination: HWND, source: HWND) -> Option<Self> {
        let id = unsafe { DwmRegisterThumbnail(destination, source) }.ok()?;
        Some(Self {
            id,
            destination,
            source,
        })
    }

    pub fn source(&self) -> HWND {
        self.source
    }

    pub fn destination(&self) -> HWND {
        self.destination
    }

    /// Position the live preview inside the destination window's client area.
    pub fn set_destination(&self, rect: RECT) -> bool {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_VISIBLE
                | DWM_TNP_OPACITY
                | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: rect,
            rcSource: RECT::default(),
            opacity: 255,
            fVisible: true.into(),
            fSourceClientAreaOnly: true.into(),
        };
        unsafe { DwmUpdateThumbnailProperties(self.id, &props) }.is_ok()
    }

    /// Set opacity in the 0.0..=1.0 range (used for fade-in of previews).
    pub fn set_opacity(&self, opacity: f32) -> bool {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_OPACITY,
            rcDestination: RECT::default(),
            rcSource: RECT::default(),
            opacity: (opacity.clamp(0.0, 1.0) * 255.0) as u8,
            fVisible: true.into(),
            fSourceClientAreaOnly: true.into(),
        };
        unsafe { DwmUpdateThumbnailProperties(self.id, &props) }.is_ok()
    }

    /// Hide the preview without unregistering it.
    pub fn set_visible(&self, visible: bool) -> bool {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE,
            rcDestination: RECT::default(),
            rcSource: RECT::default(),
            opacity: 255,
            fVisible: visible.into(),
            fSourceClientAreaOnly: true.into(),
        };
        unsafe { DwmUpdateThumbnailProperties(self.id, &props) }.is_ok()
    }
}

impl Drop for LivePreview {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}
