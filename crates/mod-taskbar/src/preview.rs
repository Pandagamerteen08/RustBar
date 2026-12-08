//! Live window preview popup: a small topmost window with a DWM thumbnail of
//! the hovered app and its window title.
//!
//! DWM composites the live window contents into the preview, so hovering costs
//! one thumbnail registration and no CPU pixel work.

use core_win32::Bounds;
use core_win32::gfx::{Renderer, TextAlign};
use core_win32::thumbnails::LivePreview;
use core_win32::window::{Window, WindowBuilder};
use core_win32::windows::Win32::Foundation::HWND;

use crate::theme_palette;

pub const PREVIEW_WIDTH: f32 = 340.0;
pub const PREVIEW_HEIGHT: f32 = 226.0;
const TITLE_HEIGHT: f32 = 30.0;

/// The hover preview window.
pub struct PreviewWindow {
    window: Window,
    renderer: Option<Renderer>,
    thumbnail: Option<LivePreview>,
    title: String,
    visible: bool,
}

impl PreviewWindow {
    pub fn new(scale: f32) -> Option<Self> {
        let width = PREVIEW_WIDTH * scale;
        let height = PREVIEW_HEIGHT * scale;
        let window = WindowBuilder::new("RustBarPreview", "RustBarBarPreview")
            .bounds(Bounds::new(-32000.0, -32000.0, width, height))
            .topmost(true)
            .no_activate(true)
            .acrylic(true)
            .create()
            .ok()?;
        Some(Self {
            window,
            renderer: None,
            thumbnail: None,
            title: String::new(),
            visible: false,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    /// Show a live preview of `source`, anchored above (or below) the bar.
    pub fn show_for(&mut self, source: HWND, title: &str, anchor: Bounds, above: bool, scale: f32) {
        let width = PREVIEW_WIDTH * scale;
        let height = PREVIEW_HEIGHT * scale;
        let x = anchor.x + anchor.w / 2.0 - width / 2.0;
        let y = if above {
            anchor.y - height - 8.0
        } else {
            anchor.bottom() + 8.0
        };
        self.window.set_bounds(Bounds::new(x, y, width, height));

        match &self.thumbnail {
            Some(existing) if existing.source() == source => {}
            _ => {
                // Unregister first so DWM does not keep a stale entry.
                self.thumbnail = LivePreview::new(self.window.hwnd(), source);
            }
        }
        if let Some(thumbnail) = &self.thumbnail {
            let margin = 10.0 * scale;
            thumbnail.set_destination(core_win32::windows::Win32::Foundation::RECT {
                left: margin as i32,
                top: (TITLE_HEIGHT * scale) as i32,
                right: (width - margin) as i32,
                bottom: (height - margin) as i32,
            });
            thumbnail.set_opacity(1.0);
        }
        self.title = title.to_string();
        self.window.show_inactive();
        self.visible = true;
        self.paint(scale);
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        if let Some(thumbnail) = &self.thumbnail {
            thumbnail.set_visible(false);
        }
        self.window.hide();
        self.visible = false;
    }

    /// Release the DWM thumbnail entirely (hover ended).
    pub fn release(&mut self) {
        self.thumbnail = None;
        self.hide();
    }

    fn ensure_renderer(&mut self, scale: f32) -> bool {
        if self.renderer.is_some() {
            return true;
        }
        let (w, h) = self.window.client_size();
        if w == 0 || h == 0 {
            return false;
        }
        match Renderer::new(self.window.hwnd(), w, h, 96.0 * scale) {
            Ok(renderer) => {
                self.renderer = Some(renderer);
                true
            }
            Err(_) => false,
        }
    }

    pub fn paint(&mut self, scale: f32) {
        if !self.visible || !self.ensure_renderer(scale) {
            return;
        }
        let palette = theme_palette();
        let (w, h) = self.renderer.as_ref().map(|r| r.size()).unwrap_or((0, 0));
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        renderer.begin();
        renderer.clear(palette.background);
        let title_bounds = Bounds::new(
            10.0 * scale,
            0.0,
            w as f32 - 20.0 * scale,
            TITLE_HEIGHT * scale,
        );
        renderer.text(
            &self.title,
            title_bounds,
            12.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );
        renderer.end();
        let _ = h;
    }
}
