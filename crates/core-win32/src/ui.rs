//! Immediate-mode UI toolkit shared by the bar's flyouts, the launcher, the
//! notch hub and the settings hub.
//!
//! One frame is: begin -> primitives -> end. Widgets take stable ids so hover
//! and drag state survive across frames; there is no retained widget tree and
//! no allocation per widget.

use std::collections::HashMap;

use crate::Bounds;
use crate::gfx::{Renderer, TextAlign};

/// Colours and metrics for a themed surface.
#[derive(Clone, Debug)]
pub struct Palette {
    pub background: u32,
    pub surface: u32,
    pub surface_hover: u32,
    pub surface_active: u32,
    pub stroke: u32,
    pub text: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub accent_text: u32,
    pub danger: u32,
    pub radius: f32,
    pub font_px: f32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: 0xE6141218,
            surface: 0x40FFFFFF,
            surface_hover: 0x66FFFFFF,
            surface_active: 0x99FFFFFF,
            stroke: 0x33FFFFFF,
            text: 0xFFF2F1F7,
            text_dim: 0xB3F2F1F7,
            accent: 0xFF7C6BFF,
            accent_text: 0xFFFFFFFF,
            danger: 0xFFFF6B6B,
            radius: 12.0,
            font_px: 14.0,
        }
    }
}

/// Pointer state for one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    /// Left button currently held down.
    pub down: bool,
    /// Left button went down this frame.
    pub clicked: bool,
    pub wheel: f32,
}

/// Per-frame UI state.
pub struct Ui {
    pub input: Input,
    hovered: Option<u64>,
    active: Option<u64>,
    consumed_click: bool,
    pub palette: Palette,
    /// Vertical scroll offset applied by the caller's own list logic.
    pub scroll: f32,
    hover_counts: HashMap<u64, u32>,
}

impl Ui {
    pub fn new(palette: Palette) -> Self {
        Self {
            input: Input::default(),
            hovered: None,
            active: None,
            consumed_click: false,
            palette,
            scroll: 0.0,
            hover_counts: HashMap::new(),
        }
    }

    pub fn begin(&mut self, input: Input) {
        self.input = input;
        self.hovered = None;
        self.hover_counts.clear();
        self.consumed_click = false;
        if !input.down {
            self.active = None;
        }
    }

    pub fn end(&mut self) {
        // Per-frame state only; persistent drag state lives in `active`.
    }

    pub fn hovering(&self, bounds: Bounds) -> bool {
        bounds.contains(self.input.x, self.input.y)
    }

    pub fn clicked_on(&self, bounds: Bounds) -> bool {
        !self.consumed_click && self.input.clicked && self.hovering(bounds)
    }

    pub fn paint(&mut self, renderer: &mut Renderer, bounds: Bounds, color: u32, radius: f32) {
        if radius > 0.5 {
            renderer.fill_round_rect(bounds, radius, color);
        } else {
            renderer.fill_rect(bounds, color);
        }
    }

    pub fn label(
        &mut self,
        renderer: &mut Renderer,
        text: &str,
        bounds: Bounds,
        size: f32,
        color: u32,
        align: TextAlign,
    ) {
        renderer.text(text, bounds, size, color, align);
    }

    /// Text button. Returns true on click.
    pub fn button(
        &mut self,
        renderer: &mut Renderer,
        _id: u64,
        bounds: Bounds,
        label: &str,
    ) -> bool {
        let hover = self.hovering(bounds);
        let fill = if hover {
            self.palette.surface_hover
        } else {
            self.palette.surface
        };
        self.paint(
            renderer,
            bounds,
            fill,
            self.palette.radius.min(bounds.h / 2.0),
        );
        renderer.text(
            label,
            bounds,
            self.palette.font_px,
            self.palette.text,
            TextAlign::Center,
        );
        let clicked = self.clicked_on(bounds);
        if clicked {
            self.consumed_click = true;
        }
        clicked
    }

    /// Primary (accent) button.
    pub fn accent_button(&mut self, renderer: &mut Renderer, bounds: Bounds, label: &str) -> bool {
        let hover = self.hovering(bounds);
        let fill = if hover {
            crate::gfx::mix(self.palette.accent, 0xFFFFFFFF, 0.12)
        } else {
            self.palette.accent
        };
        self.paint(
            renderer,
            bounds,
            fill,
            self.palette.radius.min(bounds.h / 2.0),
        );
        renderer.text(
            label,
            bounds,
            self.palette.font_px,
            self.palette.accent_text,
            TextAlign::Center,
        );
        let clicked = self.clicked_on(bounds);
        if clicked {
            self.consumed_click = true;
        }
        clicked
    }

    /// On/off switch with an animated-looking knob.
    pub fn toggle(&mut self, renderer: &mut Renderer, bounds: Bounds, on: bool) -> bool {
        let hover = self.hovering(bounds);
        let track = Bounds::new(bounds.x, bounds.y + (bounds.h - 22.0) / 2.0, 42.0, 22.0);
        let track_fill = if on {
            self.palette.accent
        } else if hover {
            crate::gfx::mix(self.palette.surface, 0xFFFFFFFF, 0.18)
        } else {
            self.palette.surface
        };
        self.paint(renderer, track, track_fill, track.h / 2.0);
        let knob_x = if on {
            track.right() - 19.0
        } else {
            track.x + 3.0
        };
        self.paint(
            renderer,
            Bounds::new(knob_x, track.y + 3.0, 16.0, 16.0),
            0xFFFDFDFF,
            8.0,
        );
        // Widen the hit target to the whole row.
        let clicked = self.clicked_on(bounds);
        if clicked {
            self.consumed_click = true;
        }
        clicked
    }

    /// Horizontal slider. Returns true while the value changes.
    pub fn slider(
        &mut self,
        renderer: &mut Renderer,
        id: u64,
        bounds: Bounds,
        value: &mut f32,
        min: f32,
        max: f32,
    ) -> bool {
        let hover = self.hovering(bounds);
        if hover && self.input.clicked {
            self.active = Some(id);
        }
        let mut changed = false;
        if self.active == Some(id) && self.input.down {
            let t = ((self.input.x - bounds.x) / bounds.w.max(1.0)).clamp(0.0, 1.0);
            let next = min + t * (max - min);
            if (next - *value).abs() > f32::EPSILON {
                *value = next;
                changed = true;
            }
        }
        if !self.input.down && self.active == Some(id) {
            self.active = None;
        }
        let track = Bounds::new(bounds.x, bounds.y + bounds.h / 2.0 - 2.0, bounds.w, 4.0);
        self.paint(renderer, track, self.palette.surface, 2.0);
        let t = ((*value - min) / (max - min).max(f32::EPSILON)).clamp(0.0, 1.0);
        self.paint(
            renderer,
            Bounds::new(track.x, track.y, track.w * t, track.h),
            self.palette.accent,
            2.0,
        );
        let knob = Bounds::new(track.x + track.w * t - 8.0, track.y - 6.0, 16.0, 16.0);
        let knob_fill = if hover || self.active == Some(id) {
            0xFFFFFFFF
        } else {
            0xFFE4E2EE
        };
        self.paint(renderer, knob, knob_fill, 8.0);
        if self.active == Some(id) {
            self.consumed_click = true;
        }
        changed
    }

    /// A row highlight for selectable list entries.
    pub fn selectable_row(
        &mut self,
        renderer: &mut Renderer,
        bounds: Bounds,
        selected: bool,
        hover_tint: u32,
    ) {
        let hover = self.hovering(bounds);
        if selected {
            self.paint(
                renderer,
                bounds,
                self.palette.surface_hover,
                self.palette.radius,
            );
        } else if hover {
            self.paint(renderer, bounds, hover_tint, self.palette.radius);
        }
    }

    /// Click detection for an arbitrary region (rows, tabs, chips).
    pub fn clicked(&mut self, bounds: Bounds) -> bool {
        let clicked = self.clicked_on(bounds);
        if clicked {
            self.consumed_click = true;
        }
        clicked
    }

    /// Vertical wheel scrolling with clamping.
    pub fn scroll_by(&mut self, content_height: f32, viewport_height: f32) {
        let max = (content_height - viewport_height).max(0.0);
        self.scroll = (self.scroll - self.input.wheel).clamp(-max, 0.0);
    }
}
