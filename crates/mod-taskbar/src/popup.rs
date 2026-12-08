//! The bar's flyouts: Quick Settings (with the per-app volume mixer) and the
//! calendar.
//!
//! Quick Settings uses Core Audio directly: the master slider drives
//! `IAudioEndpointVolume`, and each app row mutes that process's
//! `ISimpleAudioVolume` sessions. Buttons that need an OS-locked subsystem
//! (Wi-Fi list, Bluetooth pairing) open the exact `ms-settings:` page instead
//! of faking a control RustBar cannot own.

use core_win32::Bounds;
use core_win32::audio::{AudioSession, EndpointVolume, sessions};
use core_win32::gfx::{Renderer, TextAlign};
use core_win32::ui::{Input, Ui};
use core_win32::window::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, Window, WindowBuilder};
use core_win32::windows::Win32::Foundation::HWND;

use crate::clock;
use crate::launcher::open_settings_page;
use crate::theme_palette;

const WIDTH: f32 = 380.0;
const QUICK_HEIGHT: f32 = 520.0;
const CALENDAR_HEIGHT: f32 = 420.0;

/// Which flyout is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    QuickSettings,
    Calendar,
}

/// A flyout window.
pub struct Popup {
    window: Window,
    renderer: Option<Renderer>,
    mode: Mode,
    visible: bool,
    input: Input,
    volume: f32,
    muted: bool,
    endpoint: Option<EndpointVolume>,
    sessions: Vec<AudioSession>,
    tick: u32,
}

impl Popup {
    pub fn new(scale: f32) -> Option<Self> {
        let window = WindowBuilder::new("RustBarFlyout", "RustBarFlyout")
            .bounds(Bounds::new(0.0, 0.0, WIDTH * scale, QUICK_HEIGHT * scale))
            .topmost(true)
            .acrylic(true)
            .create()
            .ok()?;
        let mut popup = Self {
            window,
            renderer: None,
            mode: Mode::QuickSettings,
            visible: false,
            input: Input::default(),
            volume: 0.5,
            muted: false,
            endpoint: None,
            sessions: Vec::new(),
            tick: 0,
        };
        popup.refresh();
        Some(popup)
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn close(&mut self) {
        self.window.hide();
        self.visible = false;
    }

    pub fn toggle(&mut self, mode: Mode, anchor: Bounds, scale: f32) {
        if self.visible && self.mode == mode {
            self.close();
            return;
        }
        self.open(mode, anchor, scale);
    }

    pub fn open(&mut self, mode: Mode, anchor: Bounds, scale: f32) {
        self.mode = mode;
        let height = match mode {
            Mode::QuickSettings => QUICK_HEIGHT,
            Mode::Calendar => CALENDAR_HEIGHT,
        } * scale;
        let width = WIDTH * scale;
        let x = (anchor.right() - width).clamp(0.0, 10000.0);
        let y = if anchor.y > 200.0 * scale {
            anchor.y - height - 8.0 * scale
        } else {
            anchor.bottom() + 8.0 * scale
        };
        self.window.set_bounds(Bounds::new(x, y, width, height));
        self.refresh();
        self.window.show_inactive();
        self.visible = true;
        self.window.invalidate();
    }

    /// Refresh audio state; called every timer tick while visible.
    pub fn refresh(&mut self) {
        if self.endpoint.is_none() {
            self.endpoint = EndpointVolume::new().ok();
        }
        if let Some(endpoint) = &self.endpoint {
            if let Some(volume) = endpoint.volume() {
                self.volume = volume;
            }
            self.muted = endpoint.muted();
        }
        if self.mode == Mode::QuickSettings && self.visible {
            self.sessions = sessions();
        }
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if self.tick.is_multiple_of(4) {
            self.refresh();
            self.window.invalidate();
        }
    }

    pub fn mouse(&mut self, message: u32, x: f32, y: f32, scale: f32) {
        match message {
            WM_MOUSEMOVE => {
                self.input.x = x;
                self.input.y = y;
            }
            WM_LBUTTONDOWN => {
                self.input.x = x;
                self.input.y = y;
                self.input.down = true;
                self.input.clicked = true;
                self.window.invalidate();
            }
            WM_LBUTTONUP => {
                self.input.x = x;
                self.input.y = y;
                self.input.down = false;
                self.input.clicked = true;
                self.window.invalidate();
            }
            _ => {}
        }
        let _ = scale;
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

    pub fn paint(&mut self, scale: f32, ui: &mut Ui) {
        if !self.visible || !self.ensure_renderer(scale) {
            return;
        }
        let palette = theme_palette();
        ui.palette = palette.clone();
        let input = self.input;
        ui.begin(input);
        // Take the renderer out so the per-mode painters can borrow `self`.
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        let (w, h) = renderer.size();
        let (w, h) = (w as f32, h as f32);
        renderer.begin();
        renderer.clear(palette.background);
        renderer.stroke_round_rect(
            Bounds::new(0.5, 0.5, w - 1.0, h - 1.0),
            palette.radius * 1.4,
            palette.stroke,
            1.0,
        );

        match self.mode {
            Mode::QuickSettings => self.paint_quick(&mut renderer, ui, w, h, scale),
            Mode::Calendar => self.paint_calendar(&mut renderer, w, h, scale),
        }

        renderer.end();
        ui.end();
        self.renderer = Some(renderer);
        // Consume the click so it is not applied twice on the next repaint.
        self.input.clicked = false;
    }

    fn paint_quick(&mut self, renderer: &mut Renderer, ui: &mut Ui, w: f32, _h: f32, scale: f32) {
        let palette = theme_palette();
        let mut y = 18.0 * scale;
        renderer.text(
            "Quick settings",
            Bounds::new(20.0 * scale, y, w - 40.0 * scale, 26.0 * scale),
            18.0 * scale,
            palette.text,
            TextAlign::Left,
        );
        y += 36.0 * scale;

        // Master volume row.
        let label = format!("Output  {:>3}%", (self.volume * 100.0).round() as i32);
        renderer.text(
            &label,
            Bounds::new(20.0 * scale, y, w * 0.6, 22.0 * scale),
            13.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );
        let mute_label = if self.muted { "Unmute" } else { "Mute" };
        let mute_button = Bounds::new(
            w - 100.0 * scale,
            y - 4.0 * scale,
            80.0 * scale,
            28.0 * scale,
        );
        if ui.button(renderer, 1, mute_button, mute_label)
            && let Some(endpoint) = &self.endpoint
        {
            self.muted = endpoint.toggle_mute();
        }
        y += 30.0 * scale;

        let mut volume = self.volume;
        let slider = Bounds::new(20.0 * scale, y, w - 40.0 * scale, 26.0 * scale);
        if ui.slider(renderer, 2, slider, &mut volume, 0.0, 1.0) {
            self.volume = volume;
            if let Some(endpoint) = &self.endpoint {
                endpoint.set_volume(volume);
            }
        }
        y += 42.0 * scale;

        // OS-locked subsystems: open the real Windows handler.
        let tiles = [
            ("Wi-Fi", "ms-settings:network-wifi"),
            ("Bluetooth", "ms-settings:bluetooth"),
            ("Display", "ms-settings:display"),
            ("Night light", "ms-settings:nightlight"),
        ];
        let tile_w = (w - 40.0 * scale - 10.0 * scale) / 2.0;
        for (index, (label, uri)) in tiles.iter().enumerate() {
            let col = index % 2;
            let row = index / 2;
            let bounds = Bounds::new(
                20.0 * scale + col as f32 * (tile_w + 10.0 * scale),
                y + row as f32 * (40.0 * scale + 8.0 * scale),
                tile_w,
                40.0 * scale,
            );
            if ui.button(renderer, 10 + index as u64, bounds, label) {
                core_win32::shell::open_uri(uri);
            }
        }
        y += 2.0 * 48.0 * scale + 12.0 * scale;

        renderer.text(
            "App volume",
            Bounds::new(20.0 * scale, y, w - 40.0 * scale, 22.0 * scale),
            13.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );
        y += 26.0 * scale;

        let mut mute_pid: Option<u32> = None;
        let mut next_muted = true;
        for (index, session) in self.sessions.iter().take(6).enumerate() {
            let row = Bounds::new(20.0 * scale, y, w - 40.0 * scale, 34.0 * scale);
            if row.contains(self.input.x, self.input.y) {
                renderer.fill_round_rect(row, 8.0 * scale, palette.surface);
            }
            renderer.text(
                &session.process,
                Bounds::new(row.x + 10.0 * scale, row.y, row.w * 0.55, row.h),
                13.0 * scale,
                palette.text,
                TextAlign::Left,
            );
            let state = if session.muted { "Muted" } else { "Sound" };
            renderer.text(
                state,
                Bounds::new(row.x + row.w * 0.6, row.y, row.w * 0.22, row.h),
                12.0 * scale,
                palette.text_dim,
                TextAlign::Right,
            );
            let toggle = Bounds::new(
                row.right() - 66.0 * scale,
                row.y + 6.0 * scale,
                56.0 * scale,
                22.0 * scale,
            );
            if ui.button(
                renderer,
                100 + index as u64,
                toggle,
                if session.muted { "On" } else { "Off" },
            ) {
                mute_pid = Some(session.pid);
                next_muted = !session.muted;
            }
            y += 36.0 * scale;
        }
        if let Some(pid) = mute_pid {
            core_win32::audio::set_process_muted(pid, next_muted);
            self.refresh();
        }
        if self.sessions.is_empty() {
            renderer.text(
                "No apps are playing audio",
                Bounds::new(20.0 * scale, y, w - 40.0 * scale, 30.0 * scale),
                12.0 * scale,
                palette.text_dim,
                TextAlign::Left,
            );
        }

        let footer = "Wi-Fi, Bluetooth and Night light open the Windows settings page";
        renderer.text(
            footer,
            Bounds::new(20.0 * scale, 484.0 * scale, w - 40.0 * scale, 22.0 * scale),
            11.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );
    }

    fn paint_calendar(&mut self, renderer: &mut Renderer, w: f32, _h: f32, scale: f32) {
        let palette = theme_palette();
        let (year, month, today) = clock::today();
        let month_name = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ]
        .get((month as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");

        renderer.text(
            &format!("{month_name} {year}"),
            Bounds::new(20.0 * scale, 16.0 * scale, w - 40.0 * scale, 32.0 * scale),
            20.0 * scale,
            palette.text,
            TextAlign::Left,
        );
        let clock_text = clock::now(&core_theme::ClockSettings::default());
        renderer.text(
            &clock_text.long_date,
            Bounds::new(20.0 * scale, 48.0 * scale, w - 40.0 * scale, 22.0 * scale),
            12.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );

        let weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let cell_w = (w - 40.0 * scale) / 7.0;
        let mut y = 82.0 * scale;
        for (index, day) in weekdays.iter().enumerate() {
            renderer.text(
                day,
                Bounds::new(
                    20.0 * scale + index as f32 * cell_w,
                    y,
                    cell_w,
                    20.0 * scale,
                ),
                11.0 * scale,
                palette.text_dim,
                TextAlign::Center,
            );
        }
        y += 24.0 * scale;

        let (mut leading, days) = clock::month_grid(year, month);
        // month_grid returns Sunday-based; the grid is Monday-first.
        leading = (leading + 6) % 7;
        let mut column = leading;
        let mut row = 0;
        for day in 1..=days {
            let x = 20.0 * scale + column as f32 * cell_w;
            let cell = Bounds::new(x, y + row as f32 * 34.0 * scale, cell_w, 30.0 * scale);
            if day == today as u32 {
                renderer.fill_round_rect(cell.inset(2.0), 8.0 * scale, palette.accent);
                renderer.text(
                    &day.to_string(),
                    cell,
                    13.0 * scale,
                    palette.accent_text,
                    TextAlign::Center,
                );
            } else {
                renderer.text(
                    &day.to_string(),
                    cell,
                    13.0 * scale,
                    palette.text,
                    TextAlign::Center,
                );
            }
            column += 1;
            if column == 7 {
                column = 0;
                row += 1;
            }
        }

        renderer.text(
            "Notification history stays in the Windows notification center",
            Bounds::new(20.0 * scale, 356.0 * scale, w - 40.0 * scale, 22.0 * scale),
            11.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );
        let settings_button = Bounds::new(20.0 * scale, 380.0 * scale, 160.0 * scale, 28.0 * scale);
        let mut ui = Ui::new(palette.clone());
        let input = self.input;
        ui.begin(input);
        if ui.button(renderer, 900, settings_button, "RustBar settings") {
            open_settings_page("home");
        }
        ui.end();
    }
}
