//! The bar's application core: window lifecycle, layout, painting, input and
//! the guarantee that the stock taskbar always comes back.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use core_theme::{BarGeometry, Settings, ThemeEngine, bar_bounds};
use core_win32::Bounds;
use core_win32::appbar::{AppBar, Edge};
use core_win32::audio::EndpointVolume;
use core_win32::gfx::{Renderer, TextAlign, mix};
use core_win32::ui::{Input, Palette, Ui};
use core_win32::window::{
    self, Handler, WM_APP, WM_CHAR, WM_DISPLAYCHANGE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_TIMER, Window, WindowBuilder,
};
use core_win32::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use core_win32::windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use core_win32::windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SW_HIDE, SW_SHOW, SetTimer, ShowWindow, WM_CLOSE, WM_DESTROY, WM_QUIT,
    WM_SETTINGCHANGE,
};

use crate::clock::{self, ClockText};
use crate::launcher::{Launcher, open_settings_page};
use crate::popup::{Mode, Popup};
use crate::preview::PreviewWindow;
use crate::wins::{self, AppGroup};

const TIMER_ID: usize = 1;
const APPBAR_CALLBACK: u32 = WM_APP + 10;
const TRAY_CALLBACK: u32 = WM_APP + 2;
const ABN_POSCHANGED: usize = 1;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut borrow = cell.try_borrow_mut().ok()?;
        borrow.as_mut().map(f)
    })
}

/// Per-chip drawing data.
struct ChipView {
    monogram: String,
    active: bool,
    count: usize,
}

/// Everything one bar frame needs, copied so painting borrows nothing else.
struct BarModel {
    palette: Palette,
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    chips: Vec<ChipView>,
    clock: ClockText,
    show_launcher: bool,
    show_status: bool,
    show_clock: bool,
    volume: f32,
    muted: bool,
    battery: Option<u8>,
    online: bool,
    hovered: Option<usize>,
    floating: bool,
    corner: f32,
}

/// Hit regions for one layout, shared by painting and clicks.
struct BarHit {
    launcher: Bounds,
    chips: Vec<Bounds>,
    status: Bounds,
    clock: Bounds,
}

fn layout(model: &BarModel) -> BarHit {
    let pad = 8.0 * model.scale;
    if model.edge.is_horizontal() {
        let chip =
            (model.height - 10.0 * model.scale).clamp(24.0 * model.scale, 42.0 * model.scale);
        let top = (model.height - chip) / 2.0;
        let mut x = pad;
        let launcher = Bounds::new(x, top, chip, chip);
        if model.show_launcher {
            x += chip + 8.0 * model.scale;
        }
        let mut chips = Vec::with_capacity(model.chips.len());
        for _ in &model.chips {
            chips.push(Bounds::new(x, top, chip, chip));
            x += chip + 4.0 * model.scale;
        }
        let clock_width = 104.0 * model.scale;
        let clock = Bounds::new(
            model.width - pad - clock_width,
            0.0,
            clock_width,
            model.height,
        );
        let status_width = 78.0 * model.scale;
        let status = Bounds::new(clock.x - status_width, 0.0, status_width, model.height);
        BarHit {
            launcher,
            chips,
            status,
            clock,
        }
    } else {
        let width = model.width;
        let chip = (width - 12.0 * model.scale).clamp(24.0, 44.0);
        let left = (width - chip) / 2.0;
        let mut y = 10.0 * model.scale;
        let launcher = Bounds::new(left, y, chip, chip);
        if model.show_launcher {
            y += chip + 8.0 * model.scale;
        }
        let mut chips = Vec::with_capacity(model.chips.len());
        for _ in &model.chips {
            chips.push(Bounds::new(left, y, chip, chip));
            y += chip + 4.0 * model.scale;
        }
        let clock = Bounds::new(
            0.0,
            model.height - 58.0 * model.scale,
            width,
            52.0 * model.scale,
        );
        let status = Bounds::new(0.0, clock.y - 34.0 * model.scale, width, 30.0 * model.scale);
        BarHit {
            launcher,
            chips,
            status,
            clock,
        }
    }
}

/// The bar process state. Lives on the UI thread only.
struct App {
    settings: Settings,
    theme: ThemeEngine,
    palette: Palette,
    bar: Window,
    bar_renderer: Option<Renderer>,
    appbar: Option<AppBar>,
    ui: Ui,
    groups: Vec<AppGroup>,
    clock: ClockText,
    hovered: Option<usize>,
    preview: Option<PreviewWindow>,
    launcher: Option<Launcher>,
    popup: Option<Popup>,
    volume: f32,
    muted: bool,
    endpoint: Option<EndpointVolume>,
    scale: f32,
    events: Receiver<core_win32::events::ShellEvent>,
    _hook: core_win32::events::ShellEventHook,
    tray: Option<core_win32::tray::TrayIcon>,
    monitor: Bounds,
    geometry: BarGeometry,
    ticks: u64,
    hidden_stock: bool,
}

impl App {
    fn model(&self) -> BarModel {
        let (width, height) = self
            .bar_renderer
            .as_ref()
            .map(|r| (r.size().0 as f32, r.size().1 as f32))
            .unwrap_or((self.geometry.bounds.w, self.geometry.bounds.h));
        let foreground = wins::foreground();
        let chips = self
            .groups
            .iter()
            .map(|group| ChipView {
                monogram: wins::monogram(group),
                active: group.is_active(foreground),
                count: group.windows.len(),
            })
            .collect();
        BarModel {
            palette: self.palette.clone(),
            edge: self.settings.bar.edge_enum(),
            width,
            height,
            scale: self.scale,
            chips,
            clock: self.clock.clone(),
            show_launcher: self.settings.bar.show_launcher_button,
            show_status: self.settings.bar.show_status_cluster,
            show_clock: self.settings.bar.show_clock,
            volume: self.volume,
            muted: self.muted,
            battery: battery_percent(),
            online: network_online(),
            hovered: self.hovered,
            floating: self.settings.bar.floating,
            corner: self.palette.radius,
        }
    }

    fn refresh_groups(&mut self) {
        self.groups = if self.settings.bar.grouped {
            wins::running_groups()
        } else {
            wins::running_windows()
                .into_iter()
                .map(|window| AppGroup {
                    label: window.title.clone(),
                    exe: window.exe.clone(),
                    windows: vec![window],
                })
                .collect()
        };
    }

    fn refresh_audio(&mut self) {
        if self.endpoint.is_none() {
            self.endpoint = EndpointVolume::new().ok();
        }
        if let Some(endpoint) = &self.endpoint {
            if let Some(volume) = endpoint.volume() {
                self.volume = volume;
            }
            self.muted = endpoint.muted();
        }
    }

    fn ensure_bar_renderer(&mut self) -> bool {
        if self.bar_renderer.is_some() {
            return true;
        }
        let (w, h) = self.bar.client_size();
        if w == 0 || h == 0 {
            return false;
        }
        match Renderer::new(self.bar.hwnd(), w, h, 96.0 * self.scale) {
            Ok(mut renderer) => {
                renderer.set_font_family(self.theme.active().font_family.clone());
                self.bar_renderer = Some(renderer);
                true
            }
            Err(err) => {
                eprintln!("RustBar-bar: Direct2D unavailable ({err})");
                false
            }
        }
    }

    fn open_launcher(&mut self) {
        if self.launcher.is_none() {
            self.launcher = Launcher::new(self.scale);
        }
        if let Some(launcher) = &mut self.launcher {
            if launcher.is_visible() {
                launcher.close();
            } else {
                let handler: Handler = Arc::new(|hwnd, msg, wp, lp| {
                    with_app(|app| app.handle(hwnd, msg, wp, lp)).flatten()
                });
                window::set_handler(launcher.hwnd(), handler);
                launcher.open(self.geometry.bounds, self.monitor, self.scale);
            }
        }
        if let Some(popup) = &mut self.popup {
            popup.close();
        }
    }

    fn toggle_popup(&mut self, mode: Mode) {
        if self.popup.is_none() {
            self.popup = Popup::new(self.scale);
            if let Some(popup) = &self.popup {
                let handler: Handler = Arc::new(|hwnd, msg, wp, lp| {
                    with_app(|app| app.handle(hwnd, msg, wp, lp)).flatten()
                });
                window::set_handler(popup.hwnd(), handler);
            }
        }
        if let Some(launcher) = &mut self.launcher {
            launcher.close();
        }
        if let Some(popup) = &mut self.popup {
            popup.toggle(mode, self.geometry.bounds, self.scale);
        }
    }

    fn close_overlays(&mut self) {
        if let Some(launcher) = &mut self.launcher {
            launcher.close();
        }
        if let Some(popup) = &mut self.popup {
            popup.close();
        }
        if let Some(preview) = &mut self.preview {
            preview.release();
        }
        self.hovered = None;
    }

    fn hide_stock_taskbar(&mut self) {
        if !self.settings.bar.hide_stock_taskbar {
            return;
        }
        let hidden = core_win32::shell::hide_taskbars();
        self.hidden_stock = hidden > 0;
        if hidden == 0 {
            eprintln!("RustBar-bar: no stock taskbar window found (is explorer.exe running?)");
        }
    }

    fn relayout(&mut self) {
        let scale = core_win32::dpi::scale_for_window(self.bar.hwnd());
        self.scale = if scale > 0.0 { scale } else { 1.0 };
        self.monitor = chosen_monitor(&self.settings);
        self.geometry = bar_bounds(
            self.monitor,
            self.settings.bar.edge_enum(),
            self.settings.bar.thickness * self.scale,
            self.settings.bar.floating,
            10.0 * self.scale,
        );
        self.bar.set_bounds(self.geometry.bounds);
        if let Some(appbar) = &mut self.appbar {
            appbar.set_edge(self.settings.bar.edge_enum());
            appbar.set_position(self.geometry.reserved.to_rect());
        }
        if let Some(renderer) = &mut self.bar_renderer {
            let (w, h) = self.bar.client_size();
            renderer.resize(w, h);
        }
    }

    fn paint_bar(&mut self) {
        if !self.ensure_bar_renderer() {
            return;
        }
        let model = self.model();
        let hit = layout(&model);
        let Some(renderer) = self.bar_renderer.as_mut() else {
            return;
        };
        let palette = model.palette.clone();
        self.ui.palette = palette.clone();
        self.ui.begin(Input {
            x: -1.0,
            y: -1.0,
            ..Default::default()
        });
        renderer.begin();
        renderer.clear(palette.background);

        if model.floating {
            let frame = Bounds::new(0.5, 0.5, model.width - 1.0, model.height - 1.0);
            renderer.stroke_round_rect(frame, model.corner, palette.stroke, 1.0);
            // Specular top edge, the Liquid Glass signature.
            renderer.fill_round_rect(
                Bounds::new(model.corner, 0.0, model.width - model.corner * 2.0, 1.0),
                model.corner,
                mix(palette.text, palette.background, 0.55),
            );
        }

        // Launcher button.
        if model.show_launcher {
            let radius = hit.launcher.h / 2.0;
            renderer.fill_round_rect(hit.launcher, radius, palette.accent);
            renderer.text(
                "R",
                hit.launcher,
                15.0 * model.scale,
                palette.accent_text,
                TextAlign::Center,
            );
        }

        // Running / pinned apps.
        for (index, chip) in model.chips.iter().enumerate() {
            let Some(rect) = hit.chips.get(index) else {
                continue;
            };
            let hovered = model.hovered == Some(index);
            let fill = if chip.active {
                mix(palette.accent, palette.background, 0.45)
            } else if hovered {
                palette.surface_hover
            } else {
                palette.surface
            };
            renderer.fill_round_rect(*rect, rect.h * 0.28, fill);
            renderer.text(
                &chip.monogram,
                *rect,
                15.0 * model.scale,
                if chip.active {
                    palette.accent_text
                } else {
                    palette.text
                },
                TextAlign::Center,
            );
            if chip.active {
                let indicator = if model.edge.is_horizontal() {
                    Bounds::new(
                        rect.x + rect.w * 0.3,
                        rect.bottom() - 3.0 * model.scale,
                        rect.w * 0.4,
                        2.5 * model.scale,
                    )
                } else {
                    Bounds::new(
                        rect.right() - 3.0 * model.scale,
                        rect.y + rect.h * 0.3,
                        2.5 * model.scale,
                        rect.h * 0.4,
                    )
                };
                renderer.fill_round_rect(indicator, 1.5 * model.scale, palette.accent);
            }
            if chip.count > 1 {
                renderer.text(
                    &format!("{}", chip.count),
                    Bounds::new(
                        rect.right() - 13.0 * model.scale,
                        rect.y,
                        13.0 * model.scale,
                        12.0 * model.scale,
                    ),
                    9.0 * model.scale,
                    palette.text_dim,
                    TextAlign::Right,
                );
            }
        }

        // Status cluster: audio + battery + connectivity dot.
        if model.show_status {
            let status = hit.status;
            let center_y = status.y + status.h / 2.0;
            // Speaker body and cone.
            renderer.fill_rect(
                Bounds::new(
                    status.x + 10.0 * model.scale,
                    center_y - 3.0 * model.scale,
                    4.0 * model.scale,
                    6.0 * model.scale,
                ),
                palette.text_dim,
            );
            renderer.fill_round_rect(
                Bounds::new(
                    status.x + 13.0 * model.scale,
                    center_y - 6.0 * model.scale,
                    4.0 * model.scale,
                    12.0 * model.scale,
                ),
                1.5 * model.scale,
                palette.text_dim,
            );
            let bar_count = (model.volume * 3.0).ceil().max(0.0) as usize;
            for bar in 0..3 {
                let height = (3.0 + bar as f32 * 2.5) * model.scale;
                let color = if model.muted || bar >= bar_count {
                    palette.surface_hover
                } else {
                    palette.text
                };
                renderer.fill_round_rect(
                    Bounds::new(
                        status.x + 20.0 * model.scale + bar as f32 * 3.5 * model.scale,
                        center_y - height / 2.0,
                        2.0 * model.scale,
                        height,
                    ),
                    1.0,
                    color,
                );
            }
            // Battery.
            if let Some(percent) = model.battery {
                let outline = Bounds::new(
                    status.x + 38.0 * model.scale,
                    center_y - 6.0 * model.scale,
                    24.0 * model.scale,
                    12.0 * model.scale,
                );
                renderer.stroke_round_rect(outline, 2.5 * model.scale, palette.text_dim, 1.0);
                renderer.fill_rect(
                    Bounds::new(
                        outline.right() + 1.0,
                        center_y - 2.0 * model.scale,
                        2.0 * model.scale,
                        4.0 * model.scale,
                    ),
                    palette.text_dim,
                );
                let fill_width = (outline.w - 4.0) * (percent as f32 / 100.0);
                let color = if percent <= 20 {
                    0xFFFF6B6B
                } else {
                    palette.text
                };
                renderer.fill_round_rect(
                    Bounds::new(
                        outline.x + 2.0,
                        outline.y + 2.0,
                        fill_width.max(0.0),
                        outline.h - 4.0,
                    ),
                    1.5,
                    color,
                );
            }
            // Connectivity dot.
            let dot = Bounds::new(
                status.right() - 14.0 * model.scale,
                center_y - 3.0 * model.scale,
                6.0 * model.scale,
                6.0 * model.scale,
            );
            renderer.fill_round_rect(
                dot,
                3.0 * model.scale,
                if model.online {
                    0xFF4ADE80
                } else {
                    palette.text_dim
                },
            );
        }

        // Clock.
        if model.show_clock {
            let clock = hit.clock;
            if model.edge.is_horizontal() {
                renderer.text(
                    &model.clock.time,
                    Bounds::new(clock.x, clock.y + clock.h * 0.12, clock.w, clock.h * 0.5),
                    14.0 * model.scale,
                    palette.text,
                    TextAlign::Right,
                );
                renderer.text(
                    &model.clock.date,
                    Bounds::new(clock.x, clock.y + clock.h * 0.5, clock.w, clock.h * 0.38),
                    11.0 * model.scale,
                    palette.text_dim,
                    TextAlign::Right,
                );
            } else {
                renderer.text(
                    &model.clock.time,
                    Bounds::new(
                        clock.x,
                        clock.y + 4.0 * model.scale,
                        clock.w,
                        24.0 * model.scale,
                    ),
                    13.0 * model.scale,
                    palette.text,
                    TextAlign::Center,
                );
                renderer.text(
                    &model.clock.date,
                    Bounds::new(
                        clock.x,
                        clock.y + 26.0 * model.scale,
                        clock.w,
                        20.0 * model.scale,
                    ),
                    10.0 * model.scale,
                    palette.text_dim,
                    TextAlign::Center,
                );
            }
        }

        renderer.end();
        self.ui.end();
    }

    fn bar_click(&mut self, x: f32, y: f32) {
        let model = self.model();
        let hit = layout(&model);

        if model.show_launcher && hit.launcher.contains(x, y) {
            self.open_launcher();
            self.bar.invalidate();
            return;
        }
        for (index, rect) in hit.chips.iter().enumerate() {
            if rect.contains(x, y) {
                if let Some(group) = self.groups.get(index)
                    && let Some(target) = wins::cycle(group)
                {
                    wins::activate(target);
                }
                self.close_overlays();
                self.bar.invalidate();
                return;
            }
        }
        if model.show_clock && hit.clock.contains(x, y) {
            self.toggle_popup(Mode::Calendar);
            return;
        }
        if model.show_status && hit.status.contains(x, y) {
            self.toggle_popup(Mode::QuickSettings);
            return;
        }
        self.close_overlays();
        self.bar.invalidate();
    }

    fn update_hover(&mut self, x: f32, y: f32) {
        let model = self.model();
        let hit = layout(&model);
        let hovered = hit.chips.iter().position(|rect| rect.contains(x, y));
        if hovered == self.hovered {
            return;
        }
        self.hovered = hovered;
        if !self.settings.bar.thumbnails {
            return;
        }
        match hovered.and_then(|index| {
            let group = self.groups.get(index)?;
            let chip = *hit.chips.get(index)?;
            Some((group.windows.first()?.hwnd, group.label.clone(), chip))
        }) {
            Some((hwnd, label, chip)) => {
                if self.preview.is_none() {
                    self.preview = PreviewWindow::new(self.scale);
                }
                if let Some(preview) = &mut self.preview {
                    let above = self.settings.bar.edge_enum() == Edge::Bottom;
                    preview.show_for(hwnd, &label, chip, above, self.scale);
                }
            }
            None => {
                if let Some(preview) = &mut self.preview {
                    preview.release();
                }
            }
        }
        self.bar.invalidate();
    }

    fn handle(
        &mut self,
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        let bar_hwnd = self.bar.hwnd();
        if hwnd == bar_hwnd {
            return self.handle_bar(message, wparam, lparam);
        }
        if self.launcher.as_ref().map(|l| l.hwnd()) == Some(hwnd) {
            return self.handle_launcher(message, wparam, lparam);
        }
        if self.popup.as_ref().map(|p| p.hwnd()) == Some(hwnd) {
            return self.handle_popup(message, wparam, lparam);
        }
        if self.preview.as_ref().map(|p| p.hwnd()) == Some(hwnd) {
            return self.handle_preview(message);
        }
        None
    }

    fn handle_bar(&mut self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(self.bar.hwnd(), &mut ps);
                }
                self.paint_bar();
                unsafe {
                    let _ = EndPaint(self.bar.hwnd(), &ps);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                let (x, y) = window::mouse_position(lparam);
                self.update_hover(x, y);
                None
            }
            WM_LBUTTONUP => {
                let (x, y) = window::mouse_position(lparam);
                self.bar_click(x, y);
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                let delta = window::wheel_delta(wparam) / 120.0;
                self.volume = (self.volume + delta * 0.02).clamp(0.0, 1.0);
                if let Some(endpoint) = &self.endpoint {
                    endpoint.set_volume(self.volume);
                }
                self.bar.invalidate();
                Some(LRESULT(0))
            }
            WM_TIMER => {
                self.tick();
                None
            }
            WM_SETTINGCHANGE => {
                self.clock = clock::now(&self.settings.clock);
                self.bar.invalidate();
                None
            }
            WM_DISPLAYCHANGE => {
                self.relayout();
                self.bar.invalidate();
                None
            }
            APPBAR_CALLBACK => {
                if wparam.0 == ABN_POSCHANGED {
                    self.relayout();
                    self.bar.invalidate();
                }
                None
            }
            TRAY_CALLBACK => {
                let (event, _id) = core_win32::tray::decode(wparam.0, lparam.0);
                match event {
                    0x0400 | 0x0202 => open_settings_page("home"),
                    0x007B | 0x0205 => {
                        // Emergency escape hatch: bring the stock taskbar back.
                        core_win32::shell::show_taskbars();
                        self.hidden_stock = false;
                    }
                    _ => {}
                }
                None
            }
            WM_CLOSE => {
                unsafe {
                    let _ = core_win32::windows::Win32::UI::WindowsAndMessaging::DestroyWindow(
                        self.bar.hwnd(),
                    );
                }
                Some(LRESULT(0))
            }
            WM_DESTROY => {
                core_win32::shell::show_taskbars();
                if let Some(appbar) = &mut self.appbar {
                    appbar.remove();
                }
                unsafe {
                    PostMessageW(None, WM_QUIT, WPARAM(0), LPARAM(0)).ok();
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn handle_launcher(&mut self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT => {
                let hwnd = self.launcher.as_ref().map(|l| l.hwnd())?;
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(hwnd, &mut ps);
                }
                let input = Input {
                    x: -1.0,
                    y: -1.0,
                    ..Default::default()
                };
                let scale = self.scale;
                if let Some(launcher) = &mut self.launcher {
                    launcher.paint(scale, &mut self.ui, input);
                }
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
                Some(LRESULT(0))
            }
            WM_CHAR | WM_KEYDOWN => {
                let scale = self.scale;
                let mut closed = false;
                if let Some(launcher) = &mut self.launcher {
                    launcher.key(message, wparam);
                    closed = !launcher.is_visible();
                    launcher.paint(scale, &mut self.ui, Input::default());
                }
                if closed {
                    self.bar.invalidate();
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let (x, y) = window::mouse_position(lparam);
                let scale = self.scale;
                if let Some(launcher) = &mut self.launcher {
                    launcher.paint(
                        scale,
                        &mut self.ui,
                        Input {
                            x,
                            y,
                            clicked: true,
                            ..Default::default()
                        },
                    );
                }
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                if let Some(launcher) = &mut self.launcher {
                    launcher.close();
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn handle_popup(&mut self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT => {
                let hwnd = self.popup.as_ref().map(|p| p.hwnd())?;
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(hwnd, &mut ps);
                }
                let scale = self.scale;
                if let Some(popup) = &mut self.popup {
                    popup.paint(scale, &mut self.ui);
                }
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let (x, y) = window::mouse_position(lparam);
                let scale = self.scale;
                if let Some(popup) = &mut self.popup {
                    popup.mouse(message, x, y, scale);
                    popup.paint(scale, &mut self.ui);
                }
                let _ = wparam;
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                if let Some(popup) = &mut self.popup {
                    popup.close();
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn handle_preview(&mut self, message: u32) -> Option<LRESULT> {
        if message == WM_PAINT {
            let hwnd = self.preview.as_ref().map(|p| p.hwnd())?;
            let mut ps = PAINTSTRUCT::default();
            unsafe {
                let _ = BeginPaint(hwnd, &mut ps);
            }
            let scale = self.scale;
            if let Some(preview) = &mut self.preview {
                preview.paint(scale);
            }
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            return Some(LRESULT(0));
        }
        None
    }

    fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        self.clock = clock::now(&self.settings.clock);
        while self.events.try_recv().is_ok() {
            // Any shell event invalidates the window list; the next tick
            // rebuilds it. Draining keeps the channel from growing.
        }
        if self.ticks.is_multiple_of(4) {
            self.refresh_groups();
        }
        if self.ticks.is_multiple_of(8) {
            self.refresh_audio();
        }
        if self.ticks.is_multiple_of(20) && self.theme.poll() {
            self.palette = self.theme.active().palette();
            crate::set_theme_palette(self.palette.clone());
            if let Some(renderer) = &mut self.bar_renderer {
                renderer.set_font_family(self.theme.active().font_family.clone());
            }
        }
        if let Some(popup) = &mut self.popup
            && popup.is_visible() {
                popup.tick();
            }
        self.bar.invalidate();
    }
}

fn chosen_monitor(settings: &Settings) -> Bounds {
    let monitors = core_win32::monitors::all();
    if let Some(handle) = settings.bar.monitor
        && let Some(monitor) = monitors.iter().find(|m| m.handle == handle)
    {
        return Bounds::from_rect(monitor.rect);
    }
    monitors
        .iter()
        .find(|m| m.primary)
        .or(monitors.first())
        .map(|m| Bounds::from_rect(m.rect))
        .unwrap_or_else(|| Bounds::from_rect(core_win32::monitors::primary_work_area()))
}

fn battery_percent() -> Option<u8> {
    use core_win32::windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.BatteryLifePercent <= 100 {
        Some(status.BatteryLifePercent)
    } else {
        None
    }
}

fn network_online() -> bool {
    use core_win32::windows::Networking::Connectivity::NetworkInformation;
    NetworkInformation::GetInternetConnectionProfile().is_ok()
}

/// Start the bar and run until the window closes.
pub fn run(settings: Settings, test_mode: bool) -> i32 {
    let theme = ThemeEngine::load_or_default();
    let palette = theme.active().palette();
    crate::set_theme_palette(palette.clone());

    let (sender, receiver) = channel();
    let hook = core_win32::events::subscribe(move |event| {
        let _ = sender.send(event);
    });

    let scale = core_win32::dpi::system_scale();
    let monitor = chosen_monitor(&settings);
    let geometry = bar_bounds(
        monitor,
        settings.bar.edge_enum(),
        settings.bar.thickness * scale,
        settings.bar.floating,
        10.0 * scale,
    );

    let window = match WindowBuilder::new("RustBarBarWindow", "RustBar")
        .bounds(geometry.bounds)
        .topmost(true)
        .acrylic(theme.active().blur_radius > 0.0)
        .create()
    {
        Ok(window) => window,
        Err(err) => {
            eprintln!("RustBar-bar: could not create the bar window ({err})");
            return 1;
        }
    };

    let mut appbar = AppBar::register(window.hwnd(), settings.bar.edge_enum(), APPBAR_CALLBACK);
    if let Some(appbar) = &mut appbar {
        appbar.set_position(geometry.reserved.to_rect());
    } else {
        eprintln!("RustBar-bar: SHAppBarMessage(ABM_NEW) failed; work area will not be reserved");
    }

    let clock = clock::now(&settings.clock);
    let ui = Ui::new(palette.clone());
    let mut app = App {
        palette,
        theme,
        settings,
        bar: window,
        bar_renderer: None,
        appbar,
        ui,
        groups: Vec::new(),
        clock,
        hovered: None,
        preview: None,
        launcher: None,
        popup: None,
        volume: 0.6,
        muted: false,
        endpoint: None,
        scale: if scale > 0.0 { scale } else { 1.0 },
        events: receiver,
        _hook: hook,
        tray: None,
        monitor,
        geometry,
        ticks: 0,
        hidden_stock: false,
    };

    app.refresh_groups();
    app.refresh_audio();
    let handler: Handler =
        Arc::new(|hwnd, msg, wp, lp| with_app(|app| app.handle(hwnd, msg, wp, lp)).flatten());
    window::set_handler(app.bar.hwnd(), handler);

    app.tray = core_win32::tray::TrayIcon::add(
        app.bar.hwnd(),
        1,
        TRAY_CALLBACK,
        "RustBar - left click for settings, right click to restore the Windows taskbar",
    );

    if !test_mode {
        app.hide_stock_taskbar();
    }

    let hwnd = app.bar.hwnd();
    APP.with(|cell| {
        *cell.borrow_mut() = Some(app);
    });

    // Show the bar without stealing focus from the user's work.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = PostMessageW(Some(hwnd), WM_PAINT, WPARAM(0), LPARAM(0));
    }
    let timer = unsafe { SetTimer(Some(hwnd), TIMER_ID, 250, None) };
    if timer == 0 {
        eprintln!("RustBar-bar: SetTimer failed; the clock will not refresh on its own");
    }
    let _ = SW_HIDE;

    let exit_code = window::run_message_loop();

    // Whatever happened, put Windows back the way it was.
    core_win32::shell::show_taskbars();
    APP.with(|cell| {
        if let Some(app) = cell.borrow_mut().as_mut()
            && let Some(appbar) = &mut app.appbar
        {
            appbar.remove();
        }
        *cell.borrow_mut() = None;
    });
    exit_code
}
