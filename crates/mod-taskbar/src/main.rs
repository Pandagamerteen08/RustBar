//! # RustBar-bar
//!
//! The RustBar taskbar / topbar replacement.
//!
//! On start it hides the stock `Shell_TrayWnd` / `Shell_SecondaryTrayWnd`
//! windows, reserves its own work-area strip through `SHAppBarMessage`, and
//! draws itself with Direct2D. On every exit path - clean shutdown, panic, the
//! emergency hotkey, or the coordinator's watchdog - the stock taskbar is
//! shown again. `explorer.exe` itself is never touched.

mod bar;
mod clock;
mod launcher;
mod popup;
mod preview;
mod wins;

use std::sync::{Mutex, OnceLock};

use core_theme::Settings;
use core_win32::ui::Palette;

fn palette_cell() -> &'static Mutex<Palette> {
    static CELL: OnceLock<Mutex<Palette>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(Palette::default()))
}

/// Update the palette used by every RustBar window (live theme switching).
pub fn set_theme_palette(palette: Palette) {
    if let Ok(mut guard) = palette_cell().lock() {
        *guard = palette;
    }
}

/// The current palette.
pub fn theme_palette() -> Palette {
    palette_cell()
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

fn main() {
    core_win32::dpi::enable_per_monitor_v2();

    // Restore the stock taskbar even if this process dies from a panic.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        core_win32::shell::show_taskbars();
        default_hook(info);
    }));

    let args = std::env::args().collect::<Vec<_>>();
    if args.iter().any(|arg| arg == "--version") {
        println!(
            "{} {}",
            core_win32::paths::APP_NAME,
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    if args.iter().any(|arg| arg == "--restore-taskbar") {
        let restored = core_win32::shell::show_taskbars();
        println!("restored {restored} stock taskbar window(s)");
        return;
    }

    let Some(_instance) = core_win32::process::single_instance("Local\\RustBar-bar") else {
        eprintln!("RustBar-bar is already running");
        return;
    };

    let (settings, warning) = Settings::load();
    if let Some(warning) = warning {
        eprintln!("{warning}");
    }
    let test_mode = args.iter().any(|arg| arg == "--no-shell-hide");

    let exit_code = bar::run(settings, test_mode);
    std::process::exit(exit_code);
}
