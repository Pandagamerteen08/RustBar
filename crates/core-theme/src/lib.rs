//! # core-theme
//!
//! RustBar's theme engine and persisted settings.
//!
//! * [`Theme`] is a plain data struct: five built-in presets plus full
//!   import/export, so the whole look is data, never code.
//! * [`ThemeEngine`] owns the live theme, watches the active theme file for
//!   changes (hot reload with no restart) and maps a theme to a
//!   [`core_win32::ui::Palette`] for the immediate-mode UI.
//! * [`Spring`] provides the small, allocation-free animation used for hover
//!   and flyout motion.
//! * [`Settings`] is the single JSON document every RustBar binary reads.

pub mod animation;
pub mod layout;
pub mod settings;
pub mod theme;

pub use animation::Spring;
pub use layout::{BarGeometry, bar_bounds, reserved_strip};
pub use settings::{
    BarSettings, ClockSettings, Granularity, MultiMonitor, NotchMode, NotchSettings, Settings,
};
pub use theme::{PRESETS, Preset, Theme, ThemeEngine};
