//! Hardware-accelerated drawing: Direct2D (`ID2D1HwndRenderTarget`) plus
//! DirectWrite text.
//!
//! Everything is drawn in physical pixels at the window's DPI, so a 200%
//! display needs no separate code path. The renderer caches solid brushes and
//! text formats by value, which keeps per-frame allocation to zero in steady
//! state.

use std::collections::HashMap;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::Bounds;

/// Horizontal text alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Colour helper: `0xAARRGGBB` to a premultiplied Direct2D colour.
pub fn argb(value: u32) -> D2D1_COLOR_F {
    let a = ((value >> 24) & 0xFF) as f32 / 255.0;
    let r = ((value >> 16) & 0xFF) as f32 / 255.0;
    let g = ((value >> 8) & 0xFF) as f32 / 255.0;
    let b = (value & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F {
        r: r * a,
        g: g * a,
        b: b * a,
        a,
    }
}

/// Blend two `0xAARRGGBB` colours.
pub fn mix(from: u32, to: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let a = ((from >> shift) & 0xFF) as f32;
        let b = ((to >> shift) & 0xFF) as f32;
        ((a + (b - a) * t).round() as u32) & 0xFF
    };
    (channel(24) << 24) | (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

/// A Direct2D renderer bound to one window.
pub struct Renderer {
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    target: ID2D1HwndRenderTarget,
    brushes: HashMap<u32, ID2D1SolidColorBrush>,
    formats: HashMap<(u32, u8, u8), IDWriteTextFormat>,
    font_family: String,
    width: u32,
    height: u32,
    dpi: f32,
}

impl Renderer {
    pub fn new(hwnd: HWND, width: u32, height: u32, dpi: f32) -> windows::core::Result<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let target = create_target(&factory, hwnd, width, height, dpi)?;
        Ok(Self {
            factory,
            dwrite,
            target,
            brushes: HashMap::new(),
            formats: HashMap::new(),
            font_family: "Segoe UI Variable Text".to_string(),
            width,
            height,
            dpi,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn dpi(&self) -> f32 {
        self.dpi
    }

    /// Switch the typeface used by subsequent text (theme font changes).
    pub fn set_font_family(&mut self, family: impl Into<String>) {
        self.font_family = family.into();
        self.formats.clear();
    }

    /// Resize the swap target after the window changed size.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
        unsafe {
            let _ = self.target.Resize(&D2D_SIZE_U { width, height });
        }
    }

    /// Rebuild the render target (after `D2DERR_RECREATE_TARGET`).
    pub fn recreate(&mut self, hwnd: HWND) -> windows::core::Result<()> {
        self.brushes.clear();
        self.formats.clear();
        self.target = create_target(&self.factory, hwnd, self.width, self.height, self.dpi)?;
        Ok(())
    }

    pub fn begin(&self) {
        unsafe {
            self.target.BeginDraw();
        }
    }

    /// End the frame; `false` means the target must be recreated.
    pub fn end(&mut self) -> bool {
        unsafe {
            match self.target.EndDraw(None, None) {
                Ok(()) => true,
                Err(err) => {
                    self.brushes.clear();
                    err.code().0 as u32 != 0x8899_0020 // D2DERR_RECREATE_TARGET
                }
            }
        }
    }

    pub fn clear(&self, color: u32) {
        let value = argb(color);
        unsafe {
            self.target.Clear(Some(&value));
        }
    }

    fn brush(&mut self, color: u32) -> Option<ID2D1SolidColorBrush> {
        if let Some(existing) = self.brushes.get(&color) {
            return Some(existing.clone());
        }
        let brush = unsafe { self.target.CreateSolidColorBrush(&argb(color), None).ok()? };
        self.brushes.insert(color, brush.clone());
        Some(brush)
    }

    /// Fill a rectangle.
    pub fn fill_rect(&mut self, bounds: Bounds, color: u32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rect = D2D_RECT_F {
            left: bounds.x,
            top: bounds.y,
            right: bounds.right(),
            bottom: bounds.bottom(),
        };
        unsafe {
            self.target.FillRectangle(&rect, &brush);
        }
    }

    /// Fill a rounded rectangle.
    pub fn fill_round_rect(&mut self, bounds: Bounds, radius: f32, color: u32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rounded = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: bounds.x,
                top: bounds.y,
                right: bounds.right(),
                bottom: bounds.bottom(),
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.target.FillRoundedRectangle(&rounded, &brush);
        }
    }

    /// Stroke a rounded rectangle (glass edge highlight, focus rings).
    pub fn stroke_round_rect(&mut self, bounds: Bounds, radius: f32, color: u32, width: f32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rounded = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: bounds.x,
                top: bounds.y,
                right: bounds.right(),
                bottom: bounds.bottom(),
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.target
                .DrawRoundedRectangle(&rounded, &brush, width, None::<&ID2D1StrokeStyle>);
        }
    }

    /// Vertical linear-ish sheen: a stack of translucent bands. Cheap and
    /// visually close to a specular glass gradient without a gradient brush.
    pub fn sheen(&mut self, bounds: Bounds, color: u32, radius: f32) {
        let bands = 6;
        for i in 0..bands {
            let t = i as f32 / bands as f32;
            let band = Bounds::new(
                bounds.x,
                bounds.y + bounds.h * t,
                bounds.w,
                (bounds.h / bands as f32) + 1.0,
            );
            let alpha = ((color >> 24) & 0xFF) as f32 * (1.0 - t) / bands as f32;
            let band_color = (color & 0x00FF_FFFF) | ((alpha.max(0.0) as u32) << 24);
            self.fill_rect(band.inset(0.0), band_color);
        }
        let _ = radius;
    }

    fn format(&mut self, size: f32, align: TextAlign) -> Option<IDWriteTextFormat> {
        let bucket = size.round().max(6.0) as u32;
        let align_id = match align {
            TextAlign::Left => 0,
            TextAlign::Center => 1,
            TextAlign::Right => 2,
        };
        let key = (bucket, align_id, 0);
        if let Some(existing) = self.formats.get(&key) {
            return Some(existing.clone());
        }
        let family = windows::core::HSTRING::from(self.font_family.as_str());
        let locale = windows::core::HSTRING::from("en-us");
        let format = unsafe {
            self.dwrite
                .CreateTextFormat(
                    &family,
                    None::<&IDWriteFontCollection>,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &locale,
                )
                .ok()?
        };
        let alignment = match align {
            TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        unsafe {
            let _ = format.SetTextAlignment(alignment);
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        }
        self.formats.insert(key, format.clone());
        Some(format)
    }

    /// Draw a single line of text centred vertically inside `bounds`.
    pub fn text(&mut self, text: &str, bounds: Bounds, size: f32, color: u32, align: TextAlign) {
        if text.is_empty() {
            return;
        }
        let Some(format) = self.format(size, align) else {
            return;
        };
        let Some(brush) = self.brush(color) else {
            return;
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let rect = D2D_RECT_F {
            left: bounds.x,
            top: bounds.y,
            right: bounds.right(),
            bottom: bounds.bottom(),
        };
        unsafe {
            self.target.DrawText(
                &units,
                &format,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

fn create_target(
    factory: &ID2D1Factory,
    hwnd: HWND,
    width: u32,
    height: u32,
    dpi: f32,
) -> windows::core::Result<ID2D1HwndRenderTarget> {
    let target_props = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi,
        dpiY: dpi,
        usage: D2D1_RENDER_TARGET_USAGE_NONE,
        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
    };
    let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
        hwnd,
        pixelSize: D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        },
        presentOptions: D2D1_PRESENT_OPTIONS_NONE,
    };
    unsafe { factory.CreateHwndRenderTarget(&target_props, &hwnd_props) }
}
