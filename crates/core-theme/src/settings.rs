//! The single persisted settings document (`%APPDATA%\RustBar\settings.json`).
//!
//! Defaults follow the Phase 0 answers: bottom bar, grouped icons with DWM
//! thumbnails, primary monitor only, and a clock that mirrors whatever the
//! Windows clock is configured to show (24h / seconds) rather than forcing a
//! format on the user.

use core_win32::appbar::Edge;
use core_win32::registry;
use serde::{Deserialize, Serialize};

use crate::theme::Theme;

/// Which display the bar lives on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum MultiMonitor {
    /// Only the user-selected (default: Windows primary) display.
    #[default]
    PrimaryOnly,
    /// Mirror the bar on every display.
    AllDisplays,
    /// Each display's bar lists only that display's windows.
    PerDisplayWindows,
}


/// Where the bar is docked. Strings keep the JSON readable and stable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarSettings {
    pub edge: String,
    /// Inset floating island instead of an edge-to-edge slab.
    pub floating: bool,
    /// 28..=64 logical pixels.
    pub thickness: f32,
    pub icon_scale: f32,
    pub padding: f32,
    /// Monitor handle value to pin to, or `None` for the Windows primary.
    pub monitor: Option<isize>,
    pub multi_monitor: MultiMonitor,
    /// Bar hides itself when no window is maximised (opt-in).
    pub auto_hide: bool,
    pub show_clock: bool,
    pub show_secondary_clock: bool,
    pub show_status_cluster: bool,
    pub show_tray: bool,
    pub show_launcher_button: bool,
    /// Group windows by executable, the default.
    pub grouped: bool,
    pub thumbnails: bool,
    /// Executable paths pinned to the bar, in order.
    pub pinned: Vec<String>,
    /// Hide the stock Windows taskbar while RustBar-bar runs.
    pub hide_stock_taskbar: bool,
}

impl Default for BarSettings {
    fn default() -> Self {
        Self {
            edge: "bottom".to_string(),
            floating: false,
            thickness: 48.0,
            icon_scale: 1.0,
            padding: 10.0,
            monitor: None,
            multi_monitor: MultiMonitor::PrimaryOnly,
            auto_hide: false,
            show_clock: true,
            show_secondary_clock: false,
            show_status_cluster: true,
            show_tray: true,
            show_launcher_button: true,
            grouped: true,
            thumbnails: true,
            pinned: Vec::new(),
            hide_stock_taskbar: true,
        }
    }
}

impl BarSettings {
    pub fn edge_enum(&self) -> Edge {
        Edge::parse(&self.edge)
    }

    /// Clamp user-editable numbers into supported ranges.
    pub fn sanitize(&mut self) {
        self.thickness = self.thickness.clamp(28.0, 64.0);
        self.icon_scale = self.icon_scale.clamp(0.7, 1.6);
        self.padding = self.padding.clamp(0.0, 32.0);
    }
}

/// Clock formatting. `None` means "match Windows".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockSettings {
    /// `None` follows `HKCU\Control Panel\International\iTime`.
    pub use_24h: Option<bool>,
    /// `None` follows the Windows "Show seconds in system tray clock" toggle.
    pub show_seconds: Option<bool>,
    /// `strftime`-like pattern; empty means the built-in format.
    pub format: String,
    /// Show the day of week before the date.
    pub show_weekday: bool,
}

impl Default for ClockSettings {
    fn default() -> Self {
        Self {
            use_24h: None,
            show_seconds: None,
            format: String::new(),
            show_weekday: true,
        }
    }
}

impl ClockSettings {
    /// Whether Windows itself shows seconds in its own clock.
    pub fn windows_shows_seconds() -> bool {
        registry::read_dword(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
            "ShowSecondsInSystemClock",
            0,
        ) != 0
    }

    /// Whether Windows is configured for a 24-hour clock.
    pub fn windows_uses_24h() -> bool {
        let pattern = registry::read_string("Control Panel\\International", "iTime");
        // 24-hour locales use an uppercase H ("H:mm" / "HH:mm").
        pattern.contains('H')
    }

    pub fn resolved_24h(&self) -> bool {
        self.use_24h.unwrap_or_else(Self::windows_uses_24h)
    }

    pub fn resolved_seconds(&self) -> bool {
        self.show_seconds
            .unwrap_or_else(Self::windows_shows_seconds)
    }
}

/// Notch / Dynamic Island behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum NotchMode {
    #[default]
    Off,
    CompactPill,
    ExpandedHub,
}


#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotchSettings {
    pub mode: NotchMode,
    /// Retract when a fullscreen app or presentation is active.
    pub hide_on_fullscreen: bool,
    /// Show current media title/artist in the pill.
    pub show_media: bool,
    /// Show volume / brightness style HUD feedback.
    pub show_hud: bool,
}

impl Default for NotchSettings {
    fn default() -> Self {
        Self {
            mode: NotchMode::Off,
            hide_on_fullscreen: true,
            show_media: true,
            show_hud: true,
        }
    }
}

/// How many Windows System Restore Points RustBar creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum Granularity {
    /// One checkpoint before any change is applied.
    #[default]
    SingleInitial,
    /// One checkpoint per settings section changed.
    PerSection,
    /// One checkpoint per individual change.
    PerStep,
}


impl Granularity {
    pub fn label(self) -> &'static str {
        match self {
            Granularity::SingleInitial => "Single initial restore point (recommended)",
            Granularity::PerSection => "Per-section restore points",
            Granularity::PerStep => "Per-step restore points",
        }
    }

    pub fn warning(self) -> Option<&'static str> {
        match self {
            Granularity::SingleInitial => None,
            Granularity::PerSection | Granularity::PerStep => Some(
                "Windows limits how often restore points can be created and each checkpoint uses disk space. \
                 Windows enforces the frequency limit in SystemRestorePointCreationFrequency, so extra points may be skipped.",
            ),
        }
    }
}

/// The whole settings document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub bar: BarSettings,
    pub clock: ClockSettings,
    pub theme: Theme,
    pub notch: NotchSettings,
    pub restore_granularity: Granularity,
    /// Route `Win + I` and `ms-settings:` to RustBar-settings.exe when possible.
    pub intercept_windows_settings: bool,
    /// Start RustBar.exe at sign-in.
    pub start_at_login: bool,
    /// Let the `Win` key open the RustBar launcher.
    pub win_key_opens_launcher: bool,
    /// Have the launcher own `Win + S` style search.
    pub launcher_search_hotkey: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            bar: BarSettings::default(),
            clock: ClockSettings::default(),
            theme: Theme::liquid_glass(),
            notch: NotchSettings::default(),
            restore_granularity: Granularity::SingleInitial,
            intercept_windows_settings: false,
            start_at_login: false,
            win_key_opens_launcher: false,
            launcher_search_hotkey: false,
        }
    }
}

impl Settings {
    /// Load from disk, repairing anything out of range. Missing or corrupt
    /// files fall back to defaults rather than failing to start the shell.
    pub fn load_or_default(path: &std::path::Path) -> (Self, Option<String>) {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(mut settings) => {
                    settings.bar.sanitize();
                    (settings, None)
                }
                Err(err) => (
                    Settings::default(),
                    Some(format!(
                        "settings.json could not be parsed ({err}); using defaults"
                    )),
                ),
            },
            Err(_) => (Settings::default(), None),
        }
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        std::fs::write(path, text)
    }

    /// Convenience: load from the standard location.
    pub fn load() -> (Self, Option<String>) {
        Self::load_or_default(&core_win32::paths::settings_file())
    }

    /// Convenience: save to the standard location.
    pub fn save_standard(&self) -> std::io::Result<()> {
        self.save(&core_win32::paths::settings_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_phase_zero_answers() {
        let settings = Settings::default();
        assert_eq!(settings.bar.edge_enum(), Edge::Bottom);
        assert!(settings.bar.grouped);
        assert!(settings.bar.thumbnails);
        assert_eq!(settings.bar.multi_monitor, MultiMonitor::PrimaryOnly);
        assert_eq!(
            settings.clock.use_24h, None,
            "clock follows Windows by default"
        );
        assert_eq!(settings.restore_granularity, Granularity::SingleInitial);
    }

    #[test]
    fn round_trips_through_json() {
        let settings = Settings::default();
        let text = serde_json::to_string(&settings).expect("serialize");
        let parsed: Settings = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(settings, parsed);
    }

    #[test]
    fn partial_json_keeps_defaults() {
        let parsed: Settings = serde_json::from_str(r#"{"bar":{"edge":"top"}}"#).expect("partial");
        assert_eq!(parsed.bar.edge_enum(), Edge::Top);
        assert_eq!(parsed.bar.thickness, 48.0);
    }

    #[test]
    fn sanitize_clamps_thickness() {
        let mut bar = BarSettings {
            thickness: 900.0,
            ..Default::default()
        };
        bar.sanitize();
        assert_eq!(bar.thickness, 64.0);
    }
}
