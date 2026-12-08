//! # RustBar-notch
//!
//! The optional top-centre notch / Dynamic Island.
//!
//! Modes come from `settings.json` (`off`, `compact_pill`, `expanded_hub`).
//! The pill shows the current SMTC media title and artist, expands into
//! transport controls on click, and retracts automatically whenever
//! [`core_win32::fullscreen::should_hide_overlay`] reports a fullscreen app,
//! game or presentation.

use std::cell::RefCell;

use core_theme::{NotchMode, Settings};
use core_win32::Bounds;
use core_win32::gfx::{Renderer, TextAlign};
use core_win32::mft::{self, NowPlaying};
use core_win32::ui::{Input, Palette, Ui};
use core_win32::window::{
    Handler, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, Window,
    WindowBuilder, run_message_loop, set_handler,
};
use core_win32::windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use core_win32::windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use core_win32::windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, PostMessageW, SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, ShowWindow, WM_QUIT,
};

const TIMER_ID: usize = 3;
const COMPACT_WIDTH: f32 = 320.0;
const COMPACT_HEIGHT: f32 = 36.0;
const EXPANDED_WIDTH: f32 = 520.0;
const EXPANDED_HEIGHT: f32 = 168.0;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut borrow = cell.try_borrow_mut().ok()?;
        borrow.as_mut().map(f)
    })
}

struct App {
    window: Window,
    renderer: Option<Renderer>,
    ui: Ui,
    palette: Palette,
    settings: Settings,
    mode: NotchMode,
    expanded: bool,
    media: Option<NowPlaying>,
    scale: f32,
    monitor: Bounds,
    ticks: u64,
    hidden_for_fullscreen: bool,
    input: Input,
}

impl App {
    fn ensure_renderer(&mut self) -> bool {
        if self.renderer.is_some() {
            return true;
        }
        let (w, h) = self.window.client_size();
        if w == 0 || h == 0 {
            return false;
        }
        match Renderer::new(self.window.hwnd(), w, h, 96.0 * self.scale) {
            Ok(renderer) => {
                self.renderer = Some(renderer);
                true
            }
            Err(_) => false,
        }
    }

    fn apply_mode(&mut self) {
        let (width, height) = if self.expanded {
            (EXPANDED_WIDTH, EXPANDED_HEIGHT)
        } else {
            (COMPACT_WIDTH, COMPACT_HEIGHT)
        };
        let width = width * self.scale;
        let height = height * self.scale;
        let x = self.monitor.x + (self.monitor.w - width) / 2.0;
        let y = self.monitor.y + 6.0 * self.scale;
        self.window.set_bounds(Bounds::new(x, y, width, height));
        if let Some(renderer) = &mut self.renderer {
            renderer.resize(width as u32, height as u32);
        }
        self.window.invalidate();
    }

    fn paint(&mut self) {
        if !self.ensure_renderer() {
            return;
        }
        let palette = self.palette.clone();
        self.ui.palette = palette.clone();
        self.ui.begin(self.input);
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let (w, h) = renderer.size();
        let (w, h) = (w as f32, h as f32);
        renderer.begin();
        renderer.clear(0x00000000);

        let pill = Bounds::new(0.0, 0.0, w, h);
        renderer.fill_round_rect(pill, (h / 2.0).min(28.0 * self.scale), palette.background);
        renderer.stroke_round_rect(
            Bounds::new(0.5, 0.5, w - 1.0, h - 1.0),
            (h / 2.0).min(28.0 * self.scale),
            palette.stroke,
            1.0,
        );

        let title = self
            .media
            .as_ref()
            .map(|media| media.title.clone())
            .unwrap_or_else(|| "Nothing playing".to_string());
        let artist = self
            .media
            .as_ref()
            .map(|media| media.artist.clone())
            .unwrap_or_default();
        let mut action = 0u8;

        if !self.expanded {
            renderer.text(
                &title,
                Bounds::new(18.0 * self.scale, 0.0, w - 110.0 * self.scale, h),
                12.0 * self.scale,
                palette.text,
                TextAlign::Left,
            );
            let state = self
                .media
                .as_ref()
                .map(|media| if media.playing { "Playing" } else { "Paused" })
                .unwrap_or("Idle");
            renderer.text(
                state,
                Bounds::new(w - 96.0 * self.scale, 0.0, 78.0 * self.scale, h),
                11.0 * self.scale,
                palette.text_dim,
                TextAlign::Right,
            );
        } else {
            renderer.text(
                &title,
                Bounds::new(
                    20.0 * self.scale,
                    14.0 * self.scale,
                    w - 40.0 * self.scale,
                    30.0 * self.scale,
                ),
                17.0 * self.scale,
                palette.text,
                TextAlign::Left,
            );
            renderer.text(
                &artist,
                Bounds::new(
                    20.0 * self.scale,
                    46.0 * self.scale,
                    w - 40.0 * self.scale,
                    22.0 * self.scale,
                ),
                12.0 * self.scale,
                palette.text_dim,
                TextAlign::Left,
            );
            let label = self
                .media
                .as_ref()
                .map(|media| media.app.clone())
                .unwrap_or_default();
            renderer.text(
                &label,
                Bounds::new(
                    20.0 * self.scale,
                    68.0 * self.scale,
                    w - 40.0 * self.scale,
                    18.0 * self.scale,
                ),
                10.0 * self.scale,
                palette.text_dim,
                TextAlign::Left,
            );

            let controls = Bounds::new(
                20.0 * self.scale,
                104.0 * self.scale,
                w - 40.0 * self.scale,
                44.0 * self.scale,
            );
            let button_w = 90.0 * self.scale;
            let gap = 10.0 * self.scale;
            let total = button_w * 3.0 + gap * 2.0;
            let start = controls.x + (controls.w - total) / 2.0;
            let prev = Bounds::new(start, controls.y, button_w, controls.h);
            let play = Bounds::new(start + button_w + gap, controls.y, button_w, controls.h);
            let next = Bounds::new(
                start + (button_w + gap) * 2.0,
                controls.y,
                button_w,
                controls.h,
            );
            let play_label = if self.media.as_ref().map(|m| m.playing).unwrap_or(false) {
                "Pause"
            } else {
                "Play"
            };
            if self.ui.button(renderer, 1, prev, "Previous") {
                action = 1;
            }
            if self.ui.button(renderer, 2, play, play_label) {
                action = 2;
            }
            if self.ui.button(renderer, 3, next, "Next") {
                action = 3;
            }
        }

        renderer.end();
        self.ui.end();

        // Transport calls need `&mut self`, so they run once the renderer
        // borrow has ended.
        match action {
            1 => {
                mft::previous();
                self.refresh();
            }
            2 => {
                mft::toggle_play_pause();
                self.refresh();
            }
            3 => {
                mft::next();
                self.refresh();
            }
            _ => {}
        }
    }

    fn refresh(&mut self) {
        self.media = mft::now_playing();
        self.window.invalidate();
    }

    fn update_visibility(&mut self) {
        if !self.settings.notch.hide_on_fullscreen {
            if self.hidden_for_fullscreen {
                self.window.show_inactive();
                self.hidden_for_fullscreen = false;
            }
            return;
        }
        let fullscreen = core_win32::fullscreen::should_hide_overlay();
        if fullscreen && !self.hidden_for_fullscreen {
            self.window.hide();
            self.hidden_for_fullscreen = true;
        } else if !fullscreen && self.hidden_for_fullscreen {
            self.window.show_inactive();
            self.hidden_for_fullscreen = false;
        }
    }

    fn handle(&mut self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(self.window.hwnd(), &mut ps);
                }
                self.paint();
                unsafe {
                    let _ = EndPaint(self.window.hwnd(), &ps);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                let (x, y) = core_win32::window::mouse_position(lparam);
                self.input.x = x;
                self.input.y = y;
                self.input.clicked = false;
                None
            }
            WM_LBUTTONUP => {
                let (x, y) = core_win32::window::mouse_position(lparam);
                self.input.x = x;
                self.input.y = y;
                self.input.clicked = true;
                // Clicking the pill (outside the transport rows) expands it.
                if !self.expanded {
                    self.expanded = true;
                    self.input.clicked = false;
                    self.apply_mode();
                }
                self.paint();
                self.input.clicked = false;
                Some(LRESULT(0))
            }
            WM_TIMER => {
                self.ticks = self.ticks.wrapping_add(1);
                if self.ticks.is_multiple_of(2) {
                    self.media = mft::now_playing();
                }
                self.update_visibility();
                self.window.invalidate();
                let _ = wparam;
                None
            }
            WM_CLOSE => {
                unsafe {
                    let _ = DestroyWindow(self.window.hwnd());
                }
                Some(LRESULT(0))
            }
            WM_DESTROY => {
                unsafe {
                    let _ = PostMessageW(None, WM_QUIT, WPARAM(0), LPARAM(0));
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }
}

fn main() {
    core_win32::dpi::enable_per_monitor_v2();
    let _com = core_win32::audio::ComApartment::init();
    let Some(_instance) = core_win32::process::single_instance("Local\\RustBar-notch") else {
        eprintln!("RustBar-notch is already running");
        return;
    };

    let (settings, _warning) = Settings::load();
    if settings.notch.mode == NotchMode::Off {
        println!("RustBar-notch: notch is disabled in settings.json (mode = off)");
        return;
    }

    let scale = core_win32::dpi::system_scale();
    let monitor = core_win32::monitors::primary()
        .map(|m| Bounds::from_rect(m.rect))
        .unwrap_or_else(|| Bounds::from_rect(core_win32::monitors::primary_work_area()));
    let width = if settings.notch.mode == NotchMode::ExpandedHub {
        EXPANDED_WIDTH
    } else {
        COMPACT_WIDTH
    } * scale;
    let height = if settings.notch.mode == NotchMode::ExpandedHub {
        EXPANDED_HEIGHT
    } else {
        COMPACT_HEIGHT
    } * scale;

    let window = match WindowBuilder::new("RustBarNotchWindow", "RustBar Notch")
        .bounds(Bounds::new(
            monitor.x + (monitor.w - width) / 2.0,
            monitor.y + 6.0 * scale,
            width,
            height,
        ))
        .topmost(true)
        .no_activate(true)
        .acrylic(true)
        .create()
    {
        Ok(window) => window,
        Err(err) => {
            eprintln!("RustBar-notch: could not create the notch window ({err})");
            return;
        }
    };

    let palette = core_theme::Theme::load(&core_win32::paths::themes_dir().join("active.json"))
        .map(|theme| theme.palette())
        .unwrap_or_else(|_| core_theme::Theme::liquid_glass().palette());

    let mut app = App {
        window,
        renderer: None,
        ui: Ui::new(palette.clone()),
        palette,
        expanded: false,
        mode: settings.notch.mode,
        settings,
        media: mft::now_playing(),

        scale: if scale > 0.0 { scale } else { 1.0 },
        monitor,
        ticks: 0,
        hidden_for_fullscreen: false,
        input: Input::default(),
    };
    if app.mode == NotchMode::ExpandedHub {
        app.expanded = true;
        app.apply_mode();
    }

    let hwnd = app.window.hwnd();
    let handler: Handler =
        std::sync::Arc::new(|_hwnd, msg, wp, lp| with_app(|app| app.handle(msg, wp, lp)).flatten());
    set_handler(hwnd, handler);
    let _ = WM_APP;

    APP.with(|cell| {
        *cell.borrow_mut() = Some(app);
    });

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = PostMessageW(Some(hwnd), WM_PAINT, WPARAM(0), LPARAM(0));
        let _ = SetTimer(Some(hwnd), TIMER_ID, 500, None);
        let _ = SW_HIDE;
    }

    run_message_loop();
    APP.with(|cell| {
        *cell.borrow_mut() = None;
    });
}
