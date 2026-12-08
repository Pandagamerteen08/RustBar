//! Theme data, the five built-in presets, and a hot-reloading theme engine.
//!
//! A theme is pure data (colours, radii, blur, specular strength, font), which
//! is why switching presets at runtime costs nothing and custom themes survive
//! upgrades.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use core_win32::ui::Palette;
use serde::{Deserialize, Serialize};

/// Preset identity. `Custom` is used for imported or hand-edited themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    LiquidGlass,
    Windows11Native,
    ObsidianAcrylic,
    CompactPro,
    Custom,
}

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Preset::LiquidGlass => "Liquid Glass",
            Preset::Windows11Native => "Windows 11 Native",
            Preset::ObsidianAcrylic => "Obsidian Acrylic Dark",
            Preset::CompactPro => "Compact Pro Telemetry",
            Preset::Custom => "Custom Theme Studio",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Preset::LiquidGlass => "liquid_glass",
            Preset::Windows11Native => "windows11_native",
            Preset::ObsidianAcrylic => "obsidian_acrylic",
            Preset::CompactPro => "compact_pro",
            Preset::Custom => "custom",
        }
    }
}

/// All built-in presets, in menu order.
pub const PRESETS: [Preset; 4] = [
    Preset::LiquidGlass,
    Preset::Windows11Native,
    Preset::ObsidianAcrylic,
    Preset::CompactPro,
];

/// A complete visual theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub preset: Preset,
    /// Main surface tint, `0xAARRGGBB`.
    pub tint: u32,
    /// Secondary surface (flyouts, hovered chips).
    pub tint_alt: u32,
    pub text: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub accent_text: u32,
    /// Hairline border / specular edge.
    pub stroke: u32,
    /// Compositor backdrop strength in DIPs (0 = none).
    pub blur_radius: f32,
    /// Specular top-edge highlight, 0.0 ..= 1.0.
    pub specular: f32,
    pub corner_radius: f32,
    /// Shadow softness in DIPs.
    pub shadow_depth: f32,
    pub font_family: String,
    /// Multiplier over the base type sizes.
    pub font_scale: f32,
    /// Tighter paddings and no secondary text.
    pub compact: bool,
    /// Optional inline CPU/RAM/network sparklines.
    pub telemetry: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self::liquid_glass()
    }
}

impl Theme {
    /// iPhone-inspired translucent glass, RustBar's default.
    pub fn liquid_glass() -> Self {
        Self {
            name: "Liquid Glass".to_string(),
            preset: Preset::LiquidGlass,
            tint: 0xB816151C,
            tint_alt: 0xCC1E1C26,
            text: 0xFFF5F4FA,
            text_dim: 0xB8F5F4FA,
            accent: 0xFF7C6BFF,
            accent_text: 0xFFFFFFFF,
            stroke: 0x3DFFFFFF,
            blur_radius: 32.0,
            specular: 0.9,
            corner_radius: 22.0,
            shadow_depth: 24.0,
            font_family: "Segoe UI Variable Text".to_string(),
            font_scale: 1.0,
            compact: false,
            telemetry: false,
        }
    }

    /// A faithful, unadorned Windows 11 taskbar look.
    pub fn windows11_native() -> Self {
        Self {
            name: "Windows 11 Native".to_string(),
            preset: Preset::Windows11Native,
            tint: 0xF22B2B2E,
            tint_alt: 0xF5353538,
            text: 0xFFF3F3F3,
            text_dim: 0xB0F3F3F3,
            accent: 0xFF4CC2FF,
            accent_text: 0xFF00243A,
            stroke: 0x24FFFFFF,
            blur_radius: 0.0,
            specular: 0.0,
            corner_radius: 8.0,
            shadow_depth: 0.0,
            font_family: "Segoe UI".to_string(),
            font_scale: 1.0,
            compact: false,
            telemetry: false,
        }
    }

    /// Smoked dark glass with a neon edge.
    pub fn obsidian_acrylic() -> Self {
        Self {
            name: "Obsidian Acrylic Dark".to_string(),
            preset: Preset::ObsidianAcrylic,
            tint: 0xE60A0A0C,
            tint_alt: 0xF2101014,
            text: 0xFFEDEDF2,
            text_dim: 0x99EDEDF2,
            accent: 0xFF36E27C,
            accent_text: 0xFF04160B,
            stroke: 0x5536E27C,
            blur_radius: 28.0,
            specular: 0.35,
            corner_radius: 14.0,
            shadow_depth: 16.0,
            font_family: "Segoe UI Variable Text".to_string(),
            font_scale: 1.0,
            compact: false,
            telemetry: false,
        }
    }

    /// Small, quiet and information-dense.
    pub fn compact_pro() -> Self {
        Self {
            name: "Compact Pro Telemetry".to_string(),
            preset: Preset::CompactPro,
            tint: 0xF0121214,
            tint_alt: 0xF51B1B1F,
            text: 0xFFE9E9EE,
            text_dim: 0x99E9E9EE,
            accent: 0xFFFFB020,
            accent_text: 0xFF1A1200,
            stroke: 0x22FFFFFF,
            blur_radius: 12.0,
            specular: 0.2,
            corner_radius: 8.0,
            shadow_depth: 8.0,
            font_family: "Cascadia Mono".to_string(),
            font_scale: 0.92,
            compact: true,
            telemetry: true,
        }
    }

    pub fn from_preset(preset: Preset) -> Self {
        match preset {
            Preset::LiquidGlass => Self::liquid_glass(),
            Preset::Windows11Native => Self::windows11_native(),
            Preset::ObsidianAcrylic => Self::obsidian_acrylic(),
            Preset::CompactPro => Self::compact_pro(),
            Preset::Custom => Self::liquid_glass(),
        }
    }

    /// Map to the immediate-mode UI palette.
    pub fn palette(&self) -> Palette {
        Palette {
            background: self.tint,
            surface: crate::theme::with_alpha(0xFFFFFF, 0x26),
            surface_hover: crate::theme::with_alpha(0xFFFFFF, 0x40),
            surface_active: crate::theme::with_alpha(self.accent, 0x66),
            stroke: self.stroke,
            text: self.text,
            text_dim: self.text_dim,
            accent: self.accent,
            accent_text: self.accent_text,
            danger: 0xFFFF6B6B,
            radius: self.corner_radius.min(16.0),
            font_px: 14.0 * self.font_scale,
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        std::fs::write(path, text)
    }

    pub fn load(path: &Path) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        serde_json::from_str(&text)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))
    }
}

/// `0xRRGGBB` plus an alpha byte.
pub fn with_alpha(rgb: u32, alpha: u8) -> u32 {
    ((alpha as u32) << 24) | (rgb & 0x00FF_FFFF)
}

/// Owns the active theme and hot-reloads it from disk.
pub struct ThemeEngine {
    active: Theme,
    path: PathBuf,
    modified: Option<SystemTime>,
    /// Set when the file changed and the new theme was applied.
    pub last_reload: Option<SystemTime>,
}

impl ThemeEngine {
    /// Load the active theme from `%APPDATA%\RustBar\themes\active.json`,
    /// falling back to Liquid Glass.
    pub fn load_or_default() -> Self {
        let path = core_win32::paths::themes_dir().join("active.json");
        Self::load_from(path)
    }

    pub fn load_from(path: PathBuf) -> Self {
        let (active, modified) = match Theme::load(&path) {
            Ok(theme) => {
                let modified = std::fs::metadata(&path)
                    .ok()
                    .and_then(|m| m.modified().ok());
                (theme, modified)
            }
            Err(_) => (Theme::liquid_glass(), None),
        };
        Self {
            active,
            path,
            modified,
            last_reload: None,
        }
    }

    pub fn active(&self) -> &Theme {
        &self.active
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Apply a preset live; persistence is the caller's choice.
    pub fn apply_preset(&mut self, preset: Preset) {
        self.active = Theme::from_preset(preset);
    }

    pub fn apply(&mut self, theme: Theme) {
        self.active = theme;
    }

    /// Write the active theme so edits survive a restart.
    pub fn persist(&self) -> std::io::Result<()> {
        self.active.save(&self.path)
    }

    /// Check the file's modification time and reload if it changed.
    /// Returns true when a new theme was applied (the caller repaints once).
    pub fn poll(&mut self) -> bool {
        let modified = std::fs::metadata(&self.path)
            .ok()
            .and_then(|m| m.modified().ok());
        if modified == self.modified || modified.is_none() {
            return false;
        }
        match Theme::load(&self.path) {
            Ok(theme) => {
                self.active = theme;
                self.modified = modified;
                self.last_reload = modified;
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_distinct() {
        assert_ne!(Theme::liquid_glass(), Theme::windows11_native());
        assert_ne!(Theme::obsidian_acrylic(), Theme::compact_pro());
        assert_eq!(PRESETS.len(), 4);
    }

    #[test]
    fn theme_round_trips() {
        let theme = Theme::obsidian_acrylic();
        let text = serde_json::to_string(&theme).expect("serialize");
        let parsed: Theme = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(theme, parsed);
    }

    #[test]
    fn with_alpha_sets_byte() {
        assert_eq!(with_alpha(0x112233, 0x80), 0x80112233);
    }

    #[test]
    fn palette_uses_theme_colors() {
        let theme = Theme::compact_pro();
        let palette = theme.palette();
        assert_eq!(palette.accent, theme.accent);
        assert_eq!(palette.text, theme.text);
    }
}
