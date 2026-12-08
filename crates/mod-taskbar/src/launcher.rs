//! The RustBar launcher: an instant fuzzy search over installed apps, the
//! RustBar settings pages, and power actions.
//!
//! The start-menu index is scanned once into memory (a few hundred to a few
//! thousand `.lnk` entries) and filtered per keystroke, so results appear
//! within a frame. Nothing is shelled out until the user presses Enter.

use std::path::PathBuf;
use std::process::Command;

use core_win32::Bounds;
use core_win32::gfx::{Renderer, TextAlign};
use core_win32::ui::{Input, Ui};
use core_win32::window::{WM_CHAR, WM_KEYDOWN, Window, WindowBuilder};
#[allow(unused_imports)]
use core_win32::windows::Win32::Foundation::HWND as _;
use core_win32::windows::Win32::Foundation::{HWND, WPARAM};
use core_win32::windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_BACK, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use core_win32::windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

use crate::theme_palette;

const WIDTH: f32 = 660.0;
const HEIGHT: f32 = 470.0;
const ROW_HEIGHT: f32 = 38.0;
const MAX_ROWS: usize = 8;

/// What happens when a result is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Shell-execute a path or URI (`.lnk`, `ms-settings:...`, `https://...`).
    Open(String),
    /// Spawn a program with arguments.
    Command(String, Vec<String>),
    /// Open a RustBar-settings.exe page.
    Settings(String),
}

/// One launcher result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    pub detail: String,
    pub action: Action,
}

fn start_menu_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(program_data) = std::env::var_os("ProgramData") {
        roots.push(PathBuf::from(program_data).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    roots
}

fn collect_shortcuts(dir: &std::path::Path, out: &mut Vec<Entry>, depth: usize) {
    if depth > 4 || out.len() > 4000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcuts(&path, out, depth + 1);
            continue;
        }
        let is_shortcut = path
            .extension()
            .map(|ext| ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"))
            .unwrap_or(false);
        if !is_shortcut {
            continue;
        }
        let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        if stem.to_lowercase().contains("uninstall") {
            continue;
        }
        let detail = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push(Entry {
            label: stem,
            detail,
            action: Action::Open(path.display().to_string()),
        });
    }
}

/// Built-in RustBar pages plus power actions.
fn builtin_entries() -> Vec<Entry> {
    let page = |label: &str, detail: &str, page: &str| Entry {
        label: label.to_string(),
        detail: detail.to_string(),
        action: Action::Settings(page.to_string()),
    };
    vec![
        page(
            "RustBar Settings",
            "Taskbar, theme, notch, recovery",
            "home",
        ),
        page(
            "Taskbar & Topbar Studio",
            "Position, thickness, grouping",
            "taskbar",
        ),
        page(
            "Theme & Liquid Glass Studio",
            "Presets, colours, glass",
            "theme",
        ),
        page(
            "Notch / Dynamic Island",
            "Pill, hub, fullscreen auto-hide",
            "notch",
        ),
        page(
            "Launcher & Flyouts",
            "Search, quick settings, mixer",
            "launcher",
        ),
        page(
            "Display & Graphics",
            "Resolution, refresh, night light",
            "display",
        ),
        page("Sound & Mixer", "Output device, per-app volume", "sound"),
        page("Network & Internet", "Wi-Fi, DNS, VPN status", "network"),
        page("Bluetooth & Devices", "Paired devices, input", "bluetooth"),
        page(
            "Personalization",
            "Wallpaper, dark mode, accent",
            "personalization",
        ),
        page(
            "Startup & Default Apps",
            "Autostart entries, handlers",
            "startup",
        ),
        page("Power & Battery", "Power mode, screen timeouts", "power"),
        page("System & About", "OS build, hardware, RustBar", "about"),
        page(
            "Recovery & Restore Center",
            "Restore points, rollback",
            "recovery",
        ),
        Entry {
            label: "Lock".to_string(),
            detail: "Power".to_string(),
            action: Action::Command(
                "rundll32.exe".to_string(),
                vec!["user32.dll,LockWorkStation".to_string()],
            ),
        },
        Entry {
            label: "Sleep".to_string(),
            detail: "Power".to_string(),
            action: Action::Command(
                "rundll32.exe".to_string(),
                vec![
                    "powrprof.dll,SetSuspendState".to_string(),
                    "0,1,0".to_string(),
                ],
            ),
        },
        Entry {
            label: "Restart".to_string(),
            detail: "Power".to_string(),
            action: Action::Command(
                "shutdown.exe".to_string(),
                vec!["/r".to_string(), "/t".to_string(), "0".to_string()],
            ),
        },
        Entry {
            label: "Shut down".to_string(),
            detail: "Power".to_string(),
            action: Action::Command(
                "shutdown.exe".to_string(),
                vec!["/s".to_string(), "/t".to_string(), "0".to_string()],
            ),
        },
        Entry {
            label: "Sign out".to_string(),
            detail: "Power".to_string(),
            action: Action::Command("shutdown.exe".to_string(), vec!["/l".to_string()]),
        },
    ]
}

fn score(label: &str, query: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let label_lower = label.to_lowercase();
    let query_lower = query.to_lowercase();
    if label_lower.starts_with(&query_lower) {
        return Some(120);
    }
    if let Some(position) = label_lower.find(&query_lower) {
        return Some(90 - position as i32);
    }
    // Subsequence match ("vsc" -> "Visual Studio Code").
    let mut matched = 0;
    let mut gaps = 0;
    let query_chars: Vec<char> = query_lower.chars().collect();
    for ch in label_lower.chars() {
        if matched < query_chars.len() && ch == query_chars[matched] {
            matched += 1;
        } else {
            gaps += 1;
        }
    }
    if matched == query_chars.len() {
        Some(40 - gaps / 3)
    } else {
        None
    }
}

/// The launcher window and its search state.
pub struct Launcher {
    window: Window,
    renderer: Option<Renderer>,
    index: Vec<Entry>,
    query: String,
    results: Vec<Entry>,
    selected: usize,
    visible: bool,
    scroll: f32,
}

impl Launcher {
    pub fn new(scale: f32) -> Option<Self> {
        let window = WindowBuilder::new("RustBarLauncher", "RustBar Launcher")
            .bounds(Bounds::new(0.0, 0.0, WIDTH * scale, HEIGHT * scale))
            .topmost(true)
            .acrylic(true)
            .create()
            .ok()?;
        let mut index = builtin_entries();
        for root in start_menu_roots() {
            collect_shortcuts(&root, &mut index, 0);
        }
        index.sort_by_key(|a| a.label.to_lowercase());
        index.dedup_by(|a, b| a.label.eq_ignore_ascii_case(&b.label));
        let results = index.iter().take(MAX_ROWS).cloned().collect();
        Some(Self {
            window,
            renderer: None,
            index,
            query: String::new(),
            results,
            selected: 0,
            visible: false,
            scroll: 0.0,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn index_size(&self) -> usize {
        self.index.len()
    }

    /// Open centred above the bar and take keyboard focus.
    pub fn open(&mut self, anchor: Bounds, monitor: Bounds, scale: f32) {
        let width = WIDTH * scale;
        let height = HEIGHT * scale;
        let x = (monitor.x + (monitor.w - width) / 2.0).max(monitor.x);
        let y = (anchor.y - height - 10.0 * scale).max(monitor.y + 10.0 * scale);
        self.window.set_bounds(Bounds::new(x, y, width, height));
        self.query.clear();
        self.selected = 0;
        self.refresh();
        self.window.show();
        unsafe {
            let _ = SetForegroundWindow(self.window.hwnd());
        }
        self.visible = true;
        self.window.invalidate();
    }

    pub fn close(&mut self) {
        self.window.hide();
        self.visible = false;
    }

    fn refresh(&mut self) {
        let query = self.query.trim().to_string();
        let mut scored: Vec<(i32, Entry)> = self
            .index
            .iter()
            .filter_map(|entry| {
                let by_label = score(&entry.label, &query);
                let by_detail = score(&entry.detail, &query).map(|s| s - 20);
                let best = match (by_label, by_detail) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                };
                best.map(|s| (s, entry.clone()))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
        self.results = scored.into_iter().take(MAX_ROWS).map(|(_, e)| e).collect();
        if self.selected >= self.results.len() {
            self.selected = 0;
        }
    }

    /// Run the selected entry and close the launcher.
    pub fn launch_selected(&mut self) {
        if let Some(entry) = self.results.get(self.selected).cloned() {
            match entry.action {
                Action::Open(target) => {
                    core_win32::shell::open_uri(&target);
                }
                Action::Command(program, args) => {
                    let _ = Command::new(program).args(args).spawn();
                }
                Action::Settings(page) => {
                    if let Some(exe) = settings_executable() {
                        let _ = Command::new(exe).arg(page).spawn();
                    }
                }
            }
        }
        self.close();
    }

    pub fn key(&mut self, message: u32, wparam: WPARAM) -> bool {
        match message {
            WM_CHAR => {
                let code = wparam.0 as u32;
                if let Some(ch) = char::from_u32(code)
                    && !ch.is_control()
                    && self.query.len() < 64
                {
                    self.query.push(ch);
                    self.refresh();
                    self.window.invalidate();
                    return true;
                }
                false
            }
            WM_KEYDOWN => {
                let key = wparam.0 as u32;
                match key {
                    k if k == VK_BACK.0 as u32 => {
                        self.query.pop();
                        self.refresh();
                        self.window.invalidate();
                        true
                    }
                    k if k == VK_ESCAPE.0 as u32 => {
                        self.close();
                        true
                    }
                    k if k == VK_RETURN.0 as u32 => {
                        self.launch_selected();
                        true
                    }
                    k if k == VK_DOWN.0 as u32 => {
                        if !self.results.is_empty() {
                            self.selected = (self.selected + 1) % self.results.len();
                            self.window.invalidate();
                        }
                        true
                    }
                    k if k == VK_UP.0 as u32 => {
                        if !self.results.is_empty() {
                            self.selected =
                                (self.selected + self.results.len() - 1) % self.results.len();
                            self.window.invalidate();
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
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

    /// Paint one frame.
    pub fn paint(&mut self, scale: f32, ui: &mut Ui, input: Input) {
        if !self.visible || !self.ensure_renderer(scale) {
            return;
        }
        let palette = theme_palette();
        ui.palette = palette.clone();
        ui.begin(input);
        let indexed = self.index_size();
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let (w, h) = renderer.size();
        renderer.begin();
        renderer.clear(palette.background);

        let search = Bounds::new(
            16.0 * scale,
            16.0 * scale,
            w as f32 - 32.0 * scale,
            44.0 * scale,
        );
        ui.paint(renderer, search, palette.surface, 12.0 * scale);
        let shown = if self.query.is_empty() {
            "Search apps, settings and power".to_string()
        } else {
            self.query.clone()
        };
        let color = if self.query.is_empty() {
            palette.text_dim
        } else {
            palette.text
        };
        renderer.text(
            &shown,
            search.inset(14.0 * scale),
            17.0 * scale,
            color,
            TextAlign::Left,
        );

        let mut launch = false;
        let mut y = search.bottom() + 10.0 * scale;
        for (index, entry) in self.results.iter().take(MAX_ROWS).enumerate() {
            let row = Bounds::new(16.0 * scale, y, w as f32 - 32.0 * scale, ROW_HEIGHT * scale);
            let selected = index == self.selected;
            if selected {
                ui.paint(renderer, row, palette.surface_active, 10.0 * scale);
            } else if row.contains(input.x, input.y) {
                ui.paint(renderer, row, palette.surface_hover, 10.0 * scale);
            }
            renderer.text(
                &entry.label,
                Bounds::new(row.x + 12.0 * scale, row.y, row.w * 0.62, row.h),
                15.0 * scale,
                palette.text,
                TextAlign::Left,
            );
            if !entry.detail.is_empty() {
                renderer.text(
                    &entry.detail,
                    Bounds::new(row.x + row.w * 0.64, row.y, row.w * 0.34, row.h),
                    12.0 * scale,
                    palette.text_dim,
                    TextAlign::Right,
                );
            }
            if row.contains(input.x, input.y) && index != self.selected {
                self.selected = index;
            }
            if input.clicked && row.contains(input.x, input.y) {
                launch = true;
                break;
            }
            y += ROW_HEIGHT * scale + 4.0 * scale;
        }

        if self.results.is_empty() {
            renderer.text(
                "No matches",
                Bounds::new(16.0 * scale, y, w as f32 - 32.0 * scale, 40.0 * scale),
                14.0 * scale,
                palette.text_dim,
                TextAlign::Left,
            );
        }

        let footer = format!("{indexed} apps indexed  ·  Enter to run  ·  Esc to close");
        renderer.text(
            &footer,
            Bounds::new(
                20.0 * scale,
                h as f32 - 34.0 * scale,
                w as f32 - 40.0 * scale,
                22.0 * scale,
            ),
            12.0 * scale,
            palette.text_dim,
            TextAlign::Left,
        );
        renderer.end();
        ui.end();
        let _ = self.scroll;
        if launch {
            self.launch_selected();
        }
    }
}

/// Path to `RustBar-settings.exe` next to the current binary.
pub fn settings_executable() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidate = dir.join("RustBar-settings.exe");
    if candidate.exists() {
        Some(candidate)
    } else {
        Some(dir.join("RustBar-settings.exe"))
    }
}

/// Launch a settings page in a fresh RustBar-settings.exe.
pub fn open_settings_page(page: &str) {
    if let Some(exe) = settings_executable() {
        let _ = Command::new(exe).arg(page).spawn();
    } else {
        core_win32::shell::open_uri("ms-settings:");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_matching_prefers_prefix() {
        assert!(score("Calculator", "calc").unwrap() > score("Photocalc", "calc").unwrap());
    }

    #[test]
    fn subsequence_matches() {
        assert!(score("Visual Studio Code", "vsc").is_some());
        assert!(score("Visual Studio Code", "zzz").is_none());
    }

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(score("Anything", ""), Some(0));
    }
}
