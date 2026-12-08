//! # RustBar-settings
//!
//! The Custom Rust Settings & Control Hub: a single fast, searchable window that
//! configures RustBar (taskbar, theme, notch, launcher) and drives the common
//! Windows 11 controls directly, with explicit `ms-settings:` hand-offs for the
//! subsystems Windows owns.

mod pages;
mod system;

use std::cell::RefCell;
use std::process::Command;
use std::sync::Arc;

use core_restore::{ChangeRecord, RecoveryVault, utc_now_iso};
use core_theme::{Granularity, MultiMonitor, NotchMode, Preset, Settings, Theme, ThemeEngine};
use core_win32::Bounds;
use core_win32::gfx::{Renderer, TextAlign, mix};
use core_win32::ui::{Input, Palette, Ui};
use core_win32::window::{
    self, Handler, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_PAINT, WM_SETTINGCHANGE, Window, WindowBuilder,
};
use core_win32::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use core_win32::windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use core_win32::windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_RETURN};
use core_win32::windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, HTCAPTION, HTCLIENT, PostMessageW, SW_SHOW, ShowWindow, WM_CLOSE, WM_DESTROY,
    WM_NCHITTEST, WM_QUIT,
};

use pages::{Act, PAGES, RecoveryView, Row};

const WIDTH: f32 = 1120.0;
const HEIGHT: f32 = 720.0;
const SIDEBAR: f32 = 244.0;
const HEADER: f32 = 60.0;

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
    theme: ThemeEngine,
    vault: RecoveryVault,
    recovery: RecoveryView,
    page: usize,
    query: String,
    search_focused: bool,
    scroll: f32,
    input: Input,
    scale: f32,
    sys: system::SystemInfo,
    status: String,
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
            Ok(mut renderer) => {
                renderer.set_font_family(self.settings.theme.font_family.clone());
                self.renderer = Some(renderer);
                true
            }
            Err(err) => {
                eprintln!("RustBar-settings: Direct2D unavailable ({err})");
                false
            }
        }
    }

    fn save(&mut self) {
        if let Err(err) = self.settings.save_standard() {
            self.status = format!("Could not save settings.json: {err}");
        }
    }

    fn open_page(&mut self, id: &str) {
        if let Some(index) = PAGES.iter().position(|page| page.id == id) {
            self.page = index;
            self.scroll = 0.0;
            self.query.clear();
            self.refresh_recovery_if_needed();
        }
    }

    fn refresh_recovery_if_needed(&mut self) {
        if PAGES[self.page].id == "recovery" {
            self.recovery = RecoveryView::load(&self.vault, &self.status);
        }
    }

    fn apply(&mut self, act: Act, value: Option<f32>) {
        match act {
            Act::CycleEdge => {
                self.settings.bar.edge = match self.settings.bar.edge.as_str() {
                    "bottom" => "top".to_string(),
                    "top" => "left".to_string(),
                    "left" => "right".to_string(),
                    _ => "bottom".to_string(),
                };
                self.save();
                self.status =
                    "Bar edge saved. Restart RustBar.exe (or the bar) to re-dock.".to_string();
            }
            Act::ToggleFloating => {
                self.settings.bar.floating = !self.settings.bar.floating;
                self.save();
            }
            Act::Thickness => {
                if let Some(value) = value {
                    self.settings.bar.thickness = value;
                    self.settings.bar.sanitize();
                    self.save();
                }
            }
            Act::IconScale => {
                if let Some(value) = value {
                    self.settings.bar.icon_scale = value;
                    self.settings.bar.sanitize();
                    self.save();
                }
            }
            Act::Padding => {
                if let Some(value) = value {
                    self.settings.bar.padding = value;
                    self.settings.bar.sanitize();
                    self.save();
                }
            }
            Act::ToggleGrouped => {
                self.settings.bar.grouped = !self.settings.bar.grouped;
                self.save();
            }
            Act::ToggleThumbnails => {
                self.settings.bar.thumbnails = !self.settings.bar.thumbnails;
                self.save();
            }
            Act::ToggleHideStock => {
                self.settings.bar.hide_stock_taskbar = !self.settings.bar.hide_stock_taskbar;
                self.save();
                self.status = "Applies the next time RustBar-bar.exe starts.".to_string();
            }
            Act::ToggleAutoHide => {
                self.settings.bar.auto_hide = !self.settings.bar.auto_hide;
                self.save();
            }
            Act::ToggleShowClock => {
                self.settings.bar.show_clock = !self.settings.bar.show_clock;
                self.save();
            }
            Act::ToggleShowStatus => {
                self.settings.bar.show_status_cluster = !self.settings.bar.show_status_cluster;
                self.save();
            }
            Act::ToggleShowTray => {
                self.settings.bar.show_tray = !self.settings.bar.show_tray;
                self.save();
            }
            Act::ToggleShowLauncher => {
                self.settings.bar.show_launcher_button = !self.settings.bar.show_launcher_button;
                self.save();
            }
            Act::CycleMultiMonitor => {
                self.settings.bar.multi_monitor = match self.settings.bar.multi_monitor {
                    MultiMonitor::PrimaryOnly => MultiMonitor::AllDisplays,
                    MultiMonitor::AllDisplays => MultiMonitor::PerDisplayWindows,
                    MultiMonitor::PerDisplayWindows => MultiMonitor::PrimaryOnly,
                };
                self.save();
            }
            Act::PickMonitor => {
                let monitors = core_win32::monitors::all();
                let current = self.settings.bar.monitor;
                let next = match current {
                    None => monitors.first().map(|m| m.handle),
                    Some(handle) => {
                        let index = monitors.iter().position(|m| m.handle == handle);
                        match index {
                            Some(index) if index + 1 < monitors.len() => {
                                monitors.get(index + 1).map(|m| m.handle)
                            }
                            _ => None,
                        }
                    }
                };
                self.settings.bar.monitor = next;
                self.save();
            }
            Act::PickMonitorPrimary => {
                self.settings.bar.monitor = None;
                self.save();
                self.status = "The bar will use the Windows primary display.".to_string();
            }
            Act::CycleClockMode => {
                self.settings.clock.use_24h = match self.settings.clock.use_24h {
                    None => Some(true),
                    Some(true) => Some(false),
                    Some(false) => None,
                };
                self.save();
            }
            Act::CycleSeconds => {
                self.settings.clock.show_seconds = match self.settings.clock.show_seconds {
                    None => Some(true),
                    Some(true) => Some(false),
                    Some(false) => None,
                };
                self.save();
            }
            Act::ToggleWeekday => {
                self.settings.clock.show_weekday = !self.settings.clock.show_weekday;
                self.save();
            }
            Act::CyclePreset => {
                let next = match self.settings.theme.preset {
                    Preset::LiquidGlass => Preset::Windows11Native,
                    Preset::Windows11Native => Preset::ObsidianAcrylic,
                    Preset::ObsidianAcrylic => Preset::CompactPro,
                    Preset::CompactPro | Preset::Custom => Preset::LiquidGlass,
                };
                self.apply_preset(next);
            }
            Act::Corner => {
                if let Some(value) = value {
                    self.settings.theme.corner_radius = value;
                    self.persist_theme();
                }
            }
            Act::Specular => {
                if let Some(value) = value {
                    self.settings.theme.specular = value;
                    self.persist_theme();
                }
            }
            Act::Blur => {
                if let Some(value) = value {
                    self.settings.theme.blur_radius = value;
                    self.persist_theme();
                }
            }
            Act::FontScale => {
                if let Some(value) = value {
                    self.settings.theme.font_scale = value;
                    self.persist_theme();
                }
            }
            Act::ToggleTelemetry => {
                self.settings.theme.compact = !self.settings.theme.compact;
                self.persist_theme();
            }
            Act::CycleNotchMode => {
                self.settings.notch.mode = match self.settings.notch.mode {
                    NotchMode::Off => NotchMode::CompactPill,
                    NotchMode::CompactPill => NotchMode::ExpandedHub,
                    NotchMode::ExpandedHub => NotchMode::Off,
                };
                self.save();
                self.status =
                    "Restart RustBar.exe so RustBar-notch.exe picks up the new mode.".to_string();
            }
            Act::ToggleNotchFullscreen => {
                self.settings.notch.hide_on_fullscreen = !self.settings.notch.hide_on_fullscreen;
                self.save();
            }
            Act::ToggleNotchMedia => {
                self.settings.notch.show_media = !self.settings.notch.show_media;
                self.save();
            }
            Act::ToggleNotchHud => {
                self.settings.notch.show_hud = !self.settings.notch.show_hud;
                self.save();
            }
            Act::ToggleIntercept => {
                self.settings.launcher_search_hotkey = !self.settings.launcher_search_hotkey;
                self.save();
            }
            Act::ToggleWinKey => {
                self.settings.win_key_opens_launcher = !self.settings.win_key_opens_launcher;
                self.save();
            }
            Act::ToggleStartAtLogin => {
                self.settings.start_at_login = !self.settings.start_at_login;
                self.save();
                if self.settings.start_at_login {
                    let exe = std::env::current_exe().unwrap_or_default();
                    let coordinator = exe
                        .parent()
                        .map(|dir| dir.join("RustBar.exe"))
                        .unwrap_or(exe);
                    let _ = self.vault.snapshot_key(
                        "run-key",
                        &format!("HKCU\\{}", core_win32::registry::RUN_KEY),
                    );
                    let written = core_win32::registry::write(
                        core_win32::registry::RUN_KEY,
                        core_win32::registry::RUN_VALUE,
                        &core_win32::registry::Value::Sz(format!("\"{}\"", coordinator.display())),
                    );
                    self.vault.record_change(ChangeRecord {
                        description: "RustBar autostart entry".to_string(),
                        applied_utc: utc_now_iso(),
                        registry_backup: Some("registry/run-key.reg".to_string()),
                        after_restore_point: None,
                        reversed: false,
                    });
                    self.status = if written {
                        "Autostart enabled.".to_string()
                    } else {
                        "Could not write the autostart value.".to_string()
                    };
                } else {
                    core_win32::registry::delete_value(
                        core_win32::registry::RUN_KEY,
                        core_win32::registry::RUN_VALUE,
                    );
                    self.status = "Autostart disabled.".to_string();
                }
            }
            Act::CycleGranularity => {
                self.settings.restore_granularity = match self.settings.restore_granularity {
                    Granularity::SingleInitial => Granularity::PerSection,
                    Granularity::PerSection => Granularity::PerStep,
                    Granularity::PerStep => Granularity::SingleInitial,
                };
                self.save();
            }
            Act::CreateRestorePoint => {
                let name = format!("RustBar-Manual-{}", core_restore::utc_stamp());
                self.status = match self.vault.create_restore_point(&name) {
                    Ok(point) => format!(
                        "Restore point created (sequence {}).",
                        point
                            .sequence
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| "unknown".to_string())
                    ),
                    Err(err) => format!("Restore point not created: {err}"),
                };
                self.refresh_recovery_if_needed();
            }
            Act::RevertAll => {
                let log = self.vault.revert_all();
                self.status = format!("Rollback: {}", log.join("; "));
                self.refresh_recovery_if_needed();
            }
            Act::OpenVault => {
                let path = self.vault.root().display().to_string();
                let _ = Command::new("explorer.exe").arg(path).spawn();
            }
            Act::OpenSystemRestore => {
                let _ = Command::new("rstrui.exe").spawn();
            }
            Act::ToggleDarkMode => {
                let path = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
                let _ = self
                    .vault
                    .snapshot_key("personalize", &format!("HKCU\\{path}"));
                let light = if self.sys.dark_mode { 1 } else { 0 };
                let ok = core_win32::registry::write(
                    path,
                    "AppsUseLightTheme",
                    &core_win32::registry::Value::Dword(light),
                );
                let _ = core_win32::registry::write(
                    path,
                    "SystemUsesLightTheme",
                    &core_win32::registry::Value::Dword(light),
                );
                self.vault.record_change(ChangeRecord {
                    description: "Windows app theme (AppsUseLightTheme)".to_string(),
                    applied_utc: utc_now_iso(),
                    registry_backup: Some("registry/personalize.reg".to_string()),
                    after_restore_point: None,
                    reversed: false,
                });
                self.status = if ok {
                    "Windows app theme updated.".to_string()
                } else {
                    "Could not update the Windows theme value.".to_string()
                };
            }
            Act::Open(uri) => {
                core_win32::shell::open_uri(uri);
            }
            Act::OpenPage(id) => {
                if PAGES.iter().any(|page| page.id == id) {
                    self.open_page(id);
                } else if let Some(exe) = std::env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().map(|dir| dir.join("RustBar-settings.exe")))
                {
                    let _ = Command::new(exe).arg(id).spawn();
                }
            }
            Act::Quit => unsafe {
                let _ = DestroyWindow(self.window.hwnd());
            },
        }
        self.refresh_recovery_if_needed();
    }

    fn apply_preset(&mut self, preset: Preset) {
        self.settings.theme = Theme::from_preset(preset);
        self.theme.apply(self.settings.theme.clone());
        self.palette = self.settings.theme.palette();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_font_family(self.settings.theme.font_family.clone());
        }
        self.persist_theme();
        self.save();
        self.status = format!("{} applied.", preset.label());
    }

    fn persist_theme(&mut self) {
        self.theme.apply(self.settings.theme.clone());
        self.palette = self.settings.theme.palette();
        let _ = self.theme.persist();
        self.save();
    }

    fn paint(&mut self) {
        if !self.ensure_renderer() {
            return;
        }
        let rows = pages::rows(
            PAGES[self.page].id,
            &self.settings,
            &self.sys,
            &self.recovery,
        );
        let palette = self.palette.clone();
        let mut ui = std::mem::replace(&mut self.ui, Ui::new(palette.clone()));
        ui.begin(self.input);
        let mut pending: Vec<(Act, Option<f32>)> = Vec::new();
        let page_index = self.page;
        let query = self.query.clone();
        let scroll = self.scroll;
        let input = self.input;
        let status = self.status.clone();
        {
            let Some(renderer) = self.renderer.as_mut() else {
                return;
            };
            let (w, h) = renderer.size();
            let (w, h) = (w as f32, h as f32);
            let scale = self.scale;
            renderer.begin();
            renderer.clear(palette.background);

            // Header.
            renderer.text(
                "RustBar Settings",
                Bounds::new(24.0 * scale, 0.0, 300.0 * scale, HEADER * scale),
                19.0 * scale,
                palette.text,
                TextAlign::Left,
            );
            let search = Bounds::new(w - 380.0 * scale, 14.0 * scale, 300.0 * scale, 32.0 * scale);
            ui.paint(renderer, search, palette.surface, 10.0 * scale);
            let search_text = if query.is_empty() {
                "Search settings".to_string()
            } else {
                query.clone()
            };
            renderer.text(
                &search_text,
                search.inset(10.0 * scale),
                13.0 * scale,
                if query.is_empty() {
                    palette.text_dim
                } else {
                    palette.text
                },
                TextAlign::Left,
            );
            if ui.clicked(search) {
                self.search_focused = true;
            }
            let close = Bounds::new(w - 48.0 * scale, 14.0 * scale, 32.0 * scale, 32.0 * scale);
            if ui.button(renderer, 1, close, "X") {
                unsafe {
                    let _ = DestroyWindow(self.window.hwnd());
                }
            }

            // Sidebar.
            let mut y = HEADER * scale + 8.0 * scale;
            for (index, page) in PAGES.iter().enumerate() {
                let row = Bounds::new(
                    12.0 * scale,
                    y,
                    SIDEBAR * scale - 24.0 * scale,
                    40.0 * scale,
                );
                let selected = index == page_index;
                ui.selectable_row(renderer, row, selected, 0x14FFFFFF);
                renderer.text(
                    page.title,
                    Bounds::new(row.x + 12.0 * scale, row.y, row.w - 20.0 * scale, row.h),
                    13.0 * scale,
                    if selected {
                        palette.text
                    } else {
                        palette.text_dim
                    },
                    TextAlign::Left,
                );
                if ui.clicked(row) {
                    self.page = index;
                    self.scroll = 0.0;
                    self.query.clear();
                }
                y += 42.0 * scale;
            }

            let content_x = SIDEBAR * scale + 20.0 * scale;
            let content_w = (w - content_x - 24.0 * scale).max(200.0);
            // Page header.
            renderer.text(
                PAGES[page_index].title,
                Bounds::new(
                    content_x,
                    HEADER * scale + 4.0 * scale,
                    content_w,
                    30.0 * scale,
                ),
                20.0 * scale,
                palette.text,
                TextAlign::Left,
            );
            renderer.text(
                PAGES[page_index].subtitle,
                Bounds::new(
                    content_x,
                    HEADER * scale + 34.0 * scale,
                    content_w,
                    20.0 * scale,
                ),
                12.0 * scale,
                palette.text_dim,
                TextAlign::Left,
            );

            let list_top = HEADER * scale + 64.0 * scale;

            if !query.is_empty() {
                // Search results: matching pages.
                let mut ry = list_top;
                let matches: Vec<&pages::PageDef> = PAGES
                    .iter()
                    .filter(|page| {
                        let needle = query.to_lowercase();
                        page.title.to_lowercase().contains(&needle)
                            || page.id.contains(&needle)
                            || page.subtitle.to_lowercase().contains(&needle)
                    })
                    .collect();
                if matches.is_empty() {
                    renderer.text(
                        "No matching settings",
                        Bounds::new(content_x, ry, content_w, 30.0 * scale),
                        13.0 * scale,
                        palette.text_dim,
                        TextAlign::Left,
                    );
                }
                for page in matches {
                    let row = Bounds::new(content_x, ry, content_w, 44.0 * scale);
                    if ui.button(renderer, 500 + ry as u64, row, page.title)
                        && let Some(index) = PAGES.iter().position(|p| p.id == page.id)
                    {
                        self.page = index;
                        self.scroll = 0.0;
                        self.query.clear();
                    }
                    ry += 48.0 * scale;
                }
                renderer.end();
                ui.end();
                self.ui = ui;
                return;
            }

            let mut y = list_top - scroll;
            let mut id = 100u64;
            let mut content_height = 0.0;
            for row in &rows {
                match row {
                    Row::Section(title) => {
                        renderer.text(
                            title,
                            Bounds::new(content_x, y + 8.0 * scale, content_w, 24.0 * scale),
                            12.0 * scale,
                            palette.accent,
                            TextAlign::Left,
                        );
                        y += 36.0 * scale;
                        content_height += 36.0 * scale;
                    }
                    Row::Toggle {
                        label,
                        help,
                        value,
                        act,
                    } => {
                        let row_bounds = Bounds::new(content_x, y, content_w, 54.0 * scale);
                        ui.selectable_row(renderer, row_bounds, false, 0x0AFFFFFF);
                        renderer.text(
                            label,
                            Bounds::new(
                                row_bounds.x + 10.0 * scale,
                                y + 6.0 * scale,
                                content_w * 0.7,
                                22.0 * scale,
                            ),
                            13.0 * scale,
                            palette.text,
                            TextAlign::Left,
                        );
                        renderer.text(
                            help,
                            Bounds::new(
                                row_bounds.x + 10.0 * scale,
                                y + 26.0 * scale,
                                content_w * 0.72,
                                22.0 * scale,
                            ),
                            11.0 * scale,
                            palette.text_dim,
                            TextAlign::Left,
                        );
                        let toggle = Bounds::new(
                            row_bounds.right() - 56.0 * scale,
                            y + 14.0 * scale,
                            44.0 * scale,
                            26.0 * scale,
                        );
                        if ui.toggle(renderer, toggle, *value) {
                            pending.push((act.clone(), None));
                        }
                        y += 58.0 * scale;
                        content_height += 58.0 * scale;
                    }
                    Row::Choice { label, value, act } => {
                        let row_bounds = Bounds::new(content_x, y, content_w, 50.0 * scale);
                        if ui.button(renderer, id, row_bounds, "") {
                            pending.push((act.clone(), None));
                        }
                        id += 1;
                        renderer.text(
                            label,
                            Bounds::new(
                                row_bounds.x + 10.0 * scale,
                                y,
                                content_w * 0.5,
                                50.0 * scale,
                            ),
                            13.0 * scale,
                            palette.text,
                            TextAlign::Left,
                        );
                        renderer.text(
                            value,
                            Bounds::new(
                                row_bounds.x + content_w * 0.45,
                                y,
                                content_w * 0.52,
                                50.0 * scale,
                            ),
                            12.0 * scale,
                            palette.text_dim,
                            TextAlign::Right,
                        );
                        y += 54.0 * scale;
                        content_height += 54.0 * scale;
                    }
                    Row::Slider {
                        label,
                        value,
                        min,
                        max,
                        act,
                    } => {
                        let row_bounds = Bounds::new(content_x, y, content_w, 50.0 * scale);
                        renderer.text(
                            label,
                            Bounds::new(
                                row_bounds.x + 10.0 * scale,
                                y,
                                content_w * 0.42,
                                50.0 * scale,
                            ),
                            13.0 * scale,
                            palette.text,
                            TextAlign::Left,
                        );
                        let mut current = *value;
                        let slider = Bounds::new(
                            row_bounds.x + content_w * 0.46,
                            y + 10.0 * scale,
                            content_w * 0.44,
                            30.0 * scale,
                        );
                        if ui.slider(renderer, id, slider, &mut current, *min, *max) {
                            pending.push((act.clone(), Some(current)));
                        }
                        id += 1;
                        renderer.text(
                            &format!("{:.1}", current),
                            Bounds::new(
                                row_bounds.right() - 46.0 * scale,
                                y,
                                44.0 * scale,
                                50.0 * scale,
                            ),
                            12.0 * scale,
                            palette.text_dim,
                            TextAlign::Right,
                        );
                        y += 54.0 * scale;
                        content_height += 54.0 * scale;
                    }
                    Row::Button { label, act } => {
                        let row_bounds = Bounds::new(content_x, y, content_w, 42.0 * scale);
                        if ui.button(renderer, id, row_bounds, label) {
                            pending.push((act.clone(), None));
                        }
                        id += 1;
                        y += 46.0 * scale;
                        content_height += 46.0 * scale;
                    }
                    Row::Info { label, value } => {
                        renderer.text(
                            label,
                            Bounds::new(
                                content_x + 10.0 * scale,
                                y,
                                content_w * 0.42,
                                30.0 * scale,
                            ),
                            12.0 * scale,
                            palette.text_dim,
                            TextAlign::Left,
                        );
                        renderer.text(
                            value,
                            Bounds::new(
                                content_x + content_w * 0.44,
                                y,
                                content_w * 0.52,
                                30.0 * scale,
                            ),
                            12.0 * scale,
                            palette.text,
                            TextAlign::Right,
                        );
                        y += 32.0 * scale;
                        content_height += 32.0 * scale;
                    }
                    Row::Note(text) => {
                        renderer.fill_round_rect(
                            Bounds::new(content_x, y, content_w, 36.0 * scale),
                            8.0 * scale,
                            mix(palette.accent, palette.background, 0.82),
                        );
                        renderer.text(
                            text,
                            Bounds::new(
                                content_x + 10.0 * scale,
                                y,
                                content_w - 20.0 * scale,
                                36.0 * scale,
                            ),
                            11.0 * scale,
                            palette.text_dim,
                            TextAlign::Left,
                        );
                        y += 40.0 * scale;
                        content_height += 40.0 * scale;
                    }
                }
            }

            // Status footer.
            if !status.is_empty() {
                renderer.text(
                    &status,
                    Bounds::new(content_x, h - 30.0 * scale, content_w, 22.0 * scale),
                    11.0 * scale,
                    palette.text_dim,
                    TextAlign::Left,
                );
            }

            // Scroll clamping is applied after drawing so the wheel feels right
            // on the very next frame.
            let viewport = h - list_top - 34.0 * scale;
            let max_scroll = (content_height - viewport).max(0.0);
            let wheel = input.wheel * 42.0 * scale;
            self.scroll = (scroll - wheel).clamp(0.0, max_scroll);

            renderer.end();
        }
        ui.end();
        self.ui = ui;
        // A click and a wheel step apply to exactly one frame.
        self.input.clicked = false;
        self.input.wheel = 0.0;
        for (act, value) in pending {
            self.apply(act, value);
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
                let (x, y) = window::mouse_position(lparam);
                self.input.x = x;
                self.input.y = y;
                self.input.clicked = false;
                self.window.invalidate();
                None
            }
            WM_LBUTTONDOWN => {
                let (x, y) = window::mouse_position(lparam);
                self.input.x = x;
                self.input.y = y;
                self.input.down = true;
                self.input.clicked = true;
                self.window.invalidate();
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let (x, y) = window::mouse_position(lparam);
                self.input.x = x;
                self.input.y = y;
                self.input.down = false;
                self.input.clicked = false;
                self.window.invalidate();
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                self.input.wheel = window::wheel_delta(wparam) / 120.0;
                self.window.invalidate();
                // Reset after one frame so the scroll does not repeat.
                let this = self as *mut App;
                let _ = this;
                Some(LRESULT(0))
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(wparam.0 as u32)
                    && !ch.is_control()
                    && self.query.len() < 48
                {
                    self.query.push(ch);
                    self.search_focused = true;
                    self.window.invalidate();
                }
                Some(LRESULT(0))
            }
            WM_KEYDOWN => {
                let key = wparam.0 as u32;
                if key == VK_BACK.0 as u32 {
                    self.query.pop();
                    self.window.invalidate();
                } else if key == VK_ESCAPE.0 as u32 {
                    if self.query.is_empty() {
                        unsafe {
                            let _ = DestroyWindow(self.window.hwnd());
                        }
                    } else {
                        self.query.clear();
                        self.window.invalidate();
                    }
                } else if key == VK_RETURN.0 as u32 {
                    let needle = self.query.to_lowercase();
                    if let Some(index) = PAGES
                        .iter()
                        .position(|page| page.title.to_lowercase().contains(&needle))
                    {
                        self.page = index;
                        self.query.clear();
                        self.window.invalidate();
                    }
                }
                Some(LRESULT(0))
            }
            WM_NCHITTEST => {
                let (x, y) = window::mouse_position(lparam);
                let (w, _h) = self.window.client_size();
                let draggable = y < HEADER * self.scale && x < w as f32 - 400.0 * self.scale;
                Some(LRESULT(if draggable {
                    HTCAPTION as isize
                } else {
                    HTCLIENT as isize
                }))
            }
            WM_SETTINGCHANGE => {
                self.sys = system::capture();
                self.window.invalidate();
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

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--version") {
        println!("RustBar-settings {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let requested_page = args
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "home".to_string());
    let _instance = core_win32::process::single_instance("Local\\RustBar-settings");

    let (settings, warning) = Settings::load();
    if let Some(message) = &warning {
        eprintln!("{message}");
    }
    let theme = ThemeEngine::load_or_default();
    let palette = settings.theme.palette();
    let vault = RecoveryVault::open();
    let recovery = RecoveryView::load(&vault, "");

    let scale = core_win32::dpi::system_scale();
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let window = match WindowBuilder::new("RustBarSettingsWindow", "RustBar Settings")
        .bounds(Bounds::new(120.0, 90.0, WIDTH * scale, HEIGHT * scale))
        .acrylic(true)
        .create()
    {
        Ok(window) => window,
        Err(err) => {
            eprintln!("RustBar-settings: could not create the window ({err})");
            return;
        }
    };

    let page_index = PAGES
        .iter()
        .position(|page| page.id == requested_page)
        .unwrap_or(0);

    let mut app = App {
        window,
        renderer: None,
        ui: Ui::new(palette.clone()),
        palette,
        settings,
        theme,
        vault,
        recovery,
        page: page_index,
        query: String::new(),
        search_focused: false,
        scroll: 0.0,
        input: Input::default(),
        scale,
        sys: system::capture(),
        status: warning.unwrap_or_default(),
    };
    app.refresh_recovery_if_needed();

    let hwnd = app.window.hwnd();
    let handler: Handler =
        Arc::new(|_hwnd, msg, wp, lp| with_app(|app| app.handle(msg, wp, lp)).flatten());
    window::set_handler(hwnd, handler);
    APP.with(|cell| {
        *cell.borrow_mut() = Some(app);
    });
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = PostMessageW(Some(hwnd), WM_PAINT, WPARAM(0), LPARAM(0));
    }
    window::run_message_loop();
    APP.with(|cell| {
        *cell.borrow_mut() = None;
    });
    let _ = HWND::default();
}
