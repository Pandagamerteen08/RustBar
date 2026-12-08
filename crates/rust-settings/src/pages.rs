//! Page and row definitions for the settings hub.
//!
//! Every row is data: a label, its current value read from [`Settings`] or the
//! live system, and an [`Act`] that the UI applies when the row is activated.
//! That keeps the drawing code free of any per-page special cases.

use core_restore::RecoveryVault;
use core_theme::{Granularity, MultiMonitor, NotchMode, Settings};

/// A settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageDef {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
}

/// Every page, in sidebar order.
pub const PAGES: [PageDef; 14] = [
    PageDef {
        id: "home",
        title: "Home",
        subtitle: "RustBar at a glance",
    },
    PageDef {
        id: "taskbar",
        title: "Taskbar & Topbar Studio",
        subtitle: "Edge, size, grouping, monitors",
    },
    PageDef {
        id: "theme",
        title: "Theme & Liquid Glass Studio",
        subtitle: "Presets, glass, typography",
    },
    PageDef {
        id: "notch",
        title: "Notch / Dynamic Island",
        subtitle: "Pill, hub, fullscreen behaviour",
    },
    PageDef {
        id: "launcher",
        title: "Launcher & Flyouts",
        subtitle: "Search, quick settings, mixer",
    },
    PageDef {
        id: "display",
        title: "Display & Graphics",
        subtitle: "Scaling, monitors, HDR, night light",
    },
    PageDef {
        id: "sound",
        title: "Sound & Mixer",
        subtitle: "Output, spatial sound, per-app volume",
    },
    PageDef {
        id: "network",
        title: "Network & Internet",
        subtitle: "Wi-Fi, DNS, VPN status",
    },
    PageDef {
        id: "bluetooth",
        title: "Bluetooth & Devices",
        subtitle: "Pairing, mouse, keyboard",
    },
    PageDef {
        id: "personalization",
        title: "Personalization",
        subtitle: "Wallpaper, theme sync, accent",
    },
    PageDef {
        id: "startup",
        title: "Startup & Default Apps",
        subtitle: "Autostart and handlers",
    },
    PageDef {
        id: "power",
        title: "Power & Battery",
        subtitle: "Power mode and timeouts",
    },
    PageDef {
        id: "about",
        title: "System & About",
        subtitle: "OS build, hardware, RustBar",
    },
    PageDef {
        id: "recovery",
        title: "Recovery & Restore Center",
        subtitle: "Restore points and rollback",
    },
];

/// What a row does when clicked.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    CycleEdge,
    ToggleFloating,
    Thickness,
    IconScale,
    Padding,
    ToggleGrouped,
    ToggleThumbnails,
    ToggleHideStock,
    ToggleAutoHide,
    ToggleShowClock,
    ToggleShowStatus,
    ToggleShowTray,
    ToggleShowLauncher,
    CycleMultiMonitor,
    PickMonitor,
    PickMonitorPrimary,
    CycleClockMode,
    CycleSeconds,
    ToggleWeekday,
    CyclePreset,
    Corner,
    Specular,
    Blur,
    FontScale,
    ToggleTelemetry,
    CycleNotchMode,
    ToggleNotchFullscreen,
    ToggleNotchMedia,
    ToggleNotchHud,
    ToggleIntercept,
    ToggleStartAtLogin,
    ToggleWinKey,
    CycleGranularity,
    CreateRestorePoint,
    RevertAll,
    OpenVault,
    OpenSystemRestore,
    Open(&'static str),
    OpenPage(&'static str),
    ToggleDarkMode,
    Quit,
}

/// One drawable row.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Section(&'static str),
    Toggle {
        label: &'static str,
        help: &'static str,
        value: bool,
        act: Act,
    },
    Choice {
        label: &'static str,
        value: String,
        act: Act,
    },
    Slider {
        label: &'static str,
        value: f32,
        min: f32,
        max: f32,
        act: Act,
    },
    Button {
        label: &'static str,
        act: Act,
    },
    Info {
        label: String,
        value: String,
    },
    Note(&'static str),
}

/// Cached recovery state, refreshed when the recovery page opens.
#[derive(Clone, Debug, Default)]
pub struct RecoveryView {
    pub vault: String,
    pub system_volume_information: String,
    pub points: usize,
    pub enabled: bool,
    pub detail: String,
    pub last_status: String,
}

impl RecoveryView {
    pub fn load(vault: &RecoveryVault, last_status: &str) -> Self {
        let summary = vault.summary();
        Self {
            vault: summary.vault_path.display().to_string(),
            system_volume_information: summary.system_volume_information,
            points: summary.restore_points.len(),
            enabled: summary.restore_enabled,
            detail: if summary.elevation_required {
                "RustBar is running without elevation: creating a restore point needs an elevated run."
                    .to_string()
            } else {
                "RustBar is elevated: restore points can be created.".to_string()
            },
            last_status: last_status.to_string(),
        }
    }
}

fn theme_name(preset: core_theme::Preset) -> &'static str {
    preset.label()
}

/// Build the rows for one page.
pub fn rows(
    page: &str,
    settings: &Settings,
    sys: &crate::system::SystemInfo,
    recovery: &RecoveryView,
) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let bar = &settings.bar;
    match page {
        "home" => {
            rows.push(Row::Section("RustBar"));
            rows.push(Row::Info {
                label: "Version".to_string(),
                value: format!(
                    "{} {}",
                    core_win32::paths::APP_NAME,
                    env!("CARGO_PKG_VERSION")
                ),
            });
            rows.push(Row::Info {
                label: "Active theme".to_string(),
                value: theme_name(settings.theme.preset).to_string(),
            });
            rows.push(Row::Info {
                label: "Bar position".to_string(),
                value: format!(
                    "{} · {} px · {}",
                    bar.edge,
                    bar.thickness.round(),
                    if bar.floating { "floating" } else { "docked" }
                ),
            });
            rows.push(Row::Info {
                label: "Notch".to_string(),
                value: match settings.notch.mode {
                    NotchMode::Off => "Off".to_string(),
                    NotchMode::CompactPill => "Compact pill".to_string(),
                    NotchMode::ExpandedHub => "Expanded hub".to_string(),
                },
            });
            rows.push(Row::Info {
                label: "Autostart".to_string(),
                value: if settings.start_at_login {
                    "Enabled".to_string()
                } else {
                    "Disabled".to_string()
                },
            });
            rows.push(Row::Section("Jump to"));
            for page in PAGES.iter().skip(1).take(6) {
                rows.push(Row::Button {
                    label: page.title,
                    act: Act::OpenPage(page.id),
                });
            }
        }
        "taskbar" => {
            rows.push(Row::Section("Position"));
            rows.push(Row::Button {
                label: match bar.edge.as_str() {
                    "top" => "Edge: Top (click for Left)",
                    "left" => "Edge: Left (click for Right)",
                    "right" => "Edge: Right (click for Bottom)",
                    _ => "Edge: Bottom (click for Top)",
                },
                act: Act::CycleEdge,
            });
            rows.push(Row::Toggle {
                label: "Floating island",
                help: "Inset the bar from the screen edge while still reserving its work-area strip.",
                value: bar.floating,
                act: Act::ToggleFloating,
            });
            rows.push(Row::Slider {
                label: "Bar thickness",
                value: bar.thickness,
                min: 28.0,
                max: 64.0,
                act: Act::Thickness,
            });
            rows.push(Row::Slider {
                label: "Icon scale",
                value: bar.icon_scale,
                min: 0.7,
                max: 1.6,
                act: Act::IconScale,
            });
            rows.push(Row::Slider {
                label: "Inner padding",
                value: bar.padding,
                min: 0.0,
                max: 32.0,
                act: Act::Padding,
            });
            rows.push(Row::Section("Windows"));
            rows.push(Row::Toggle {
                label: "Group windows by app",
                help: "One chip per application, with click-to-cycle through its windows.",
                value: bar.grouped,
                act: Act::ToggleGrouped,
            });
            rows.push(Row::Toggle {
                label: "DWM hover thumbnails",
                help: "Live window previews through DwmRegisterThumbnail — GPU-composited, no capture.",
                value: bar.thumbnails,
                act: Act::ToggleThumbnails,
            });
            rows.push(Row::Toggle {
                label: "Hide the Windows taskbar",
                help: "RustBar hides Shell_TrayWnd / Shell_SecondaryTrayWnd. explorer.exe itself is untouched.",
                value: bar.hide_stock_taskbar,
                act: Act::ToggleHideStock,
            });
            rows.push(Row::Toggle {
                label: "Auto-hide when idle",
                help: "Slides the bar off its edge when the pointer and focus leave it.",
                value: bar.auto_hide,
                act: Act::ToggleAutoHide,
            });
            rows.push(Row::Section("Monitors"));
            rows.push(Row::Choice {
                label: "Multi-monitor behaviour",
                value: match bar.multi_monitor {
                    MultiMonitor::PrimaryOnly => "Selected monitor only".to_string(),
                    MultiMonitor::AllDisplays => "Mirror on every display".to_string(),
                    MultiMonitor::PerDisplayWindows => "Per-display window lists".to_string(),
                },
                act: Act::CycleMultiMonitor,
            });
            rows.push(Row::Button {
                label: match bar.monitor {
                    Some(_) => "Monitor: pinned to a specific display (click for next)",
                    None => "Monitor: Windows primary (click to pick next)",
                },
                act: Act::PickMonitor,
            });
            rows.push(Row::Button {
                label: "Reset monitor to the Windows primary",
                act: Act::PickMonitorPrimary,
            });
            rows.push(Row::Section("Elements"));
            rows.push(Row::Toggle {
                label: "Launcher button",
                help: "One button that opens the RustBar launcher.",
                value: bar.show_launcher_button,
                act: Act::ToggleShowLauncher,
            });
            rows.push(Row::Toggle {
                label: "Clock and date",
                help: "Mirrors the Windows clock; RustBar can override format and seconds.",
                value: bar.show_clock,
                act: Act::ToggleShowClock,
            });
            rows.push(Row::Section("Clock"));
            rows.push(Row::Choice {
                label: "Time format",
                value: match settings.clock.use_24h {
                    None => "Mirror Windows".to_string(),
                    Some(true) => "24-hour".to_string(),
                    Some(false) => "12-hour".to_string(),
                },
                act: Act::CycleClockMode,
            });
            rows.push(Row::Choice {
                label: "Seconds",
                value: match settings.clock.show_seconds {
                    None => "Mirror Windows".to_string(),
                    Some(true) => "Always shown".to_string(),
                    Some(false) => "Hidden".to_string(),
                },
                act: Act::CycleSeconds,
            });
            rows.push(Row::Toggle {
                label: "Weekday before the date",
                help: "Adds the weekday to the date text. Windows itself has no such switch.",
                value: settings.clock.show_weekday,
                act: Act::ToggleWeekday,
            });
            rows.push(Row::Toggle {
                label: "Status cluster (audio, battery, network)",
                help: "Live audio, battery and network indicators beside the clock.",
                value: bar.show_status_cluster,
                act: Act::ToggleShowStatus,
            });
            rows.push(Row::Toggle {
                label: "Notification-area icon",
                help: "A RustBar tray icon that always offers the restore-Windows escape hatch.",
                value: bar.show_tray,
                act: Act::ToggleShowTray,
            });
        }
        "theme" => {
            rows.push(Row::Section("Preset"));
            rows.push(Row::Button {
                label: match settings.theme.preset {
                    core_theme::Preset::LiquidGlass => "Liquid Glass (click for Windows 11 Native)",
                    core_theme::Preset::Windows11Native => {
                        "Windows 11 Native (click for Obsidian Acrylic)"
                    }
                    core_theme::Preset::ObsidianAcrylic => {
                        "Obsidian Acrylic (click for Compact Pro)"
                    }
                    core_theme::Preset::CompactPro => "Compact Pro (click for Liquid Glass)",
                    core_theme::Preset::Custom => "Custom theme (click for Liquid Glass)",
                },
                act: Act::CyclePreset,
            });
            rows.push(Row::Info {
                label: "Active theme name".to_string(),
                value: settings.theme.name.clone(),
            });
            rows.push(Row::Section("Liquid Glass"));
            rows.push(Row::Slider {
                label: "Corner radius",
                value: settings.theme.corner_radius,
                min: 0.0,
                max: 40.0,
                act: Act::Corner,
            });
            rows.push(Row::Slider {
                label: "Specular edge",
                value: settings.theme.specular,
                min: 0.0,
                max: 1.0,
                act: Act::Specular,
            });
            rows.push(Row::Slider {
                label: "Backdrop blur",
                value: settings.theme.blur_radius,
                min: 0.0,
                max: 64.0,
                act: Act::Blur,
            });
            rows.push(Row::Slider {
                label: "Font scale",
                value: settings.theme.font_scale,
                min: 0.8,
                max: 1.3,
                act: Act::FontScale,
            });
            rows.push(Row::Toggle {
                label: "Compact spacing",
                help: "Tighter padding for small or high-DPI displays.",
                value: settings.theme.compact,
                act: Act::ToggleTelemetry,
            });
            rows.push(Row::Info {
                label: "Theme file".to_string(),
                value: core_win32::paths::themes_dir()
                    .join("active.json")
                    .display()
                    .to_string(),
            });
            rows.push(Row::Note(
                "Themes are plain JSON. Edit active.json and the running bar picks it up within a few seconds — no restart.",
            ));
        }
        "notch" => {
            rows.push(Row::Section("Notch / Dynamic Island"));
            rows.push(Row::Choice {
                label: "Mode",
                value: match settings.notch.mode {
                    NotchMode::Off => "Off".to_string(),
                    NotchMode::CompactPill => "Compact status pill".to_string(),
                    NotchMode::ExpandedHub => "Interactive control hub".to_string(),
                },
                act: Act::CycleNotchMode,
            });
            rows.push(Row::Toggle {
                label: "Hide during fullscreen apps",
                help: "SHQueryUserNotificationState plus a foreground-window geometry test.",
                value: settings.notch.hide_on_fullscreen,
                act: Act::ToggleNotchFullscreen,
            });
            rows.push(Row::Toggle {
                label: "Media title and artist",
                help: "Reads the current System Media Transport Controls session.",
                value: settings.notch.show_media,
                act: Act::ToggleNotchMedia,
            });
            rows.push(Row::Toggle {
                label: "Volume / brightness HUD",
                help: "A short overlay whenever volume or brightness changes.",
                value: settings.notch.show_hud,
                act: Act::ToggleNotchHud,
            });
            rows.push(Row::Note(
                "RustBar-notch.exe reads the mode at startup. Restart RustBar.exe (or the notch) after changing it.",
            ));
        }
        "launcher" => {
            rows.push(Row::Section("Launcher"));
            rows.push(Row::Info {
                label: "Index".to_string(),
                value: format!("{} shortcuts + built-in pages", sys.start_menu_entries),
            });
            rows.push(Row::Toggle {
                label: "Win key opens the RustBar launcher",
                help: "Opt-in. The Win key remains a Windows key unless you enable this.",
                value: settings.win_key_opens_launcher,
                act: Act::ToggleWinKey,
            });
            rows.push(Row::Toggle {
                label: "Launcher search hotkey",
                help: "Win + S opens the RustBar launcher instead of Windows Search.",
                value: settings.launcher_search_hotkey,
                act: Act::ToggleIntercept,
            });
            rows.push(Row::Section("Quick settings"));
            rows.push(Row::Note(
                "The flyout's Wi-Fi, Bluetooth and Night light tiles open the exact ms-settings: page, because those subsystems are owned by Windows.",
            ));
            rows.push(Row::Info {
                label: "Per-app mixer".to_string(),
                value: "Core Audio ISimpleAudioVolume sessions".to_string(),
            });
        }
        "display" => {
            rows.push(Row::Section("Displays"));
            rows.push(Row::Info {
                label: "Connected monitors".to_string(),
                value: sys.monitors.clone(),
            });
            rows.push(Row::Info {
                label: "Primary work area".to_string(),
                value: sys.primary_work_area.clone(),
            });
            rows.push(Row::Info {
                label: "DPI scale".to_string(),
                value: sys.dpi.clone(),
            });
            rows.push(Row::Section("Windows handlers"));
            rows.push(Row::Button {
                label: "Resolution and refresh rate",
                act: Act::Open("ms-settings:display"),
            });
            rows.push(Row::Button {
                label: "Night light",
                act: Act::Open("ms-settings:nightlight"),
            });
            rows.push(Row::Button {
                label: "HDR",
                act: Act::Open("ms-settings:display-advanced"),
            });
            rows.push(Row::Button {
                label: "Multiple display arrangement",
                act: Act::Open("ms-settings:display-advanced"),
            });
            rows.push(Row::Note("These pages are owned by Windows; RustBar opens the real handler instead of faking the control."));
        }
        "sound" => {
            rows.push(Row::Section("Output"));
            rows.push(Row::Info {
                label: "Default device".to_string(),
                value: "Windows default render endpoint".to_string(),
            });
            rows.push(Row::Info {
                label: "Master volume".to_string(),
                value: sys.volume.clone(),
            });
            rows.push(Row::Button {
                label: "Open the RustBar Quick Settings mixer",
                act: Act::OpenPage("launcher"),
            });
            rows.push(Row::Button {
                label: "All sound devices",
                act: Act::Open("ms-settings:sound"),
            });
            rows.push(Row::Button {
                label: "Spatial sound",
                act: Act::Open("ms-settings:sound-devices"),
            });
            rows.push(Row::Section("Per-app volume"));
            rows.push(Row::Info {
                label: "Active sessions".to_string(),
                value: format!("{} app session(s) detected", sys.audio_sessions),
            });
        }
        "network" => {
            rows.push(Row::Section("Status"));
            rows.push(Row::Info {
                label: "Internet".to_string(),
                value: if sys.online {
                    "Connected".to_string()
                } else {
                    "Offline".to_string()
                },
            });
            rows.push(Row::Button {
                label: "Wi-Fi networks",
                act: Act::Open("ms-settings:network-wifi"),
            });
            rows.push(Row::Button {
                label: "Ethernet",
                act: Act::Open("ms-settings:network-ethernet"),
            });
            rows.push(Row::Button {
                label: "VPN",
                act: Act::Open("ms-settings:network-vpn"),
            });
            rows.push(Row::Button {
                label: "DNS and IP configuration",
                act: Act::Open("ms-settings:network-status"),
            });
            rows.push(Row::Note("Network management is OS-locked: RustBar reports status and routes to the Windows handler."));
        }
        "bluetooth" => {
            rows.push(Row::Section("Devices"));
            rows.push(Row::Button {
                label: "Bluetooth and devices",
                act: Act::Open("ms-settings:bluetooth"),
            });
            rows.push(Row::Button {
                label: "Mouse sensitivity",
                act: Act::Open("ms-settings:mousetouchpad"),
            });
            rows.push(Row::Button {
                label: "Keyboard repeat rate",
                act: Act::Open("ms-settings:keyboard"),
            });
            rows.push(Row::Note("Pairing runs through the Windows device stack; RustBar never proxies Bluetooth traffic."));
        }
        "personalization" => {
            rows.push(Row::Section("Appearance"));
            rows.push(Row::Toggle {
                label: "Windows dark mode",
                help: "Writes HKCU\\...\\Themes\\Personalize and snapshots the key into the Recovery Vault first.",
                value: sys.dark_mode,
                act: Act::ToggleDarkMode,
            });
            rows.push(Row::Info {
                label: "Accent colour key".to_string(),
                value: sys.accent.clone(),
            });
            rows.push(Row::Button {
                label: "Wallpaper",
                act: Act::Open("ms-settings:personalization-background"),
            });
            rows.push(Row::Button {
                label: "Accent colour",
                act: Act::Open("ms-settings:personalization-colors"),
            });
            rows.push(Row::Button {
                label: "Themes",
                act: Act::Open("ms-settings:themes"),
            });
        }
        "startup" => {
            rows.push(Row::Section("RustBar"));
            rows.push(Row::Toggle {
                label: "Start RustBar at sign-in",
                help: "Adds one HKCU Run value named RustBar.",
                value: settings.start_at_login,
                act: Act::ToggleStartAtLogin,
            });
            rows.push(Row::Info {
                label: "Run key".to_string(),
                value: format!("HKCU\\{}", core_win32::registry::RUN_KEY),
            });
            rows.push(Row::Section("Windows"));
            rows.push(Row::Button {
                label: "Startup apps",
                act: Act::Open("ms-settings:startupapps"),
            });
            rows.push(Row::Button {
                label: "Default apps",
                act: Act::Open("ms-settings:defaultapps"),
            });
            rows.push(Row::Button {
                label: "Default browser",
                act: Act::Open("ms-settings:defaultapps"),
            });
        }
        "power" => {
            rows.push(Row::Section("Power"));
            rows.push(Row::Info {
                label: "Battery".to_string(),
                value: sys.battery.clone(),
            });
            rows.push(Row::Info {
                label: "Power mode".to_string(),
                value: "Managed by Windows (balanced/performance)".to_string(),
            });
            rows.push(Row::Button {
                label: "Power mode and battery saver",
                act: Act::Open("ms-settings:batterysaver"),
            });
            rows.push(Row::Button {
                label: "Screen and sleep timeouts",
                act: Act::Open("ms-settings:powersleep"),
            });
            rows.push(Row::Button {
                label: "Lock / Sleep / Restart / Shut down",
                act: Act::Open("ms-settings:signinoptions"),
            });
        }
        "about" => {
            rows.push(Row::Section("RustBar"));
            rows.push(Row::Info {
                label: "Version".to_string(),
                value: env!("CARGO_PKG_VERSION").to_string(),
            });
            rows.push(Row::Info {
                label: "Binaries".to_string(),
                value: "RustBar.exe, RustBar-bar.exe, RustBar-settings.exe, RustBar-notch.exe"
                    .to_string(),
            });
            rows.push(Row::Info {
                label: "Settings file".to_string(),
                value: core_win32::paths::settings_file().display().to_string(),
            });
            rows.push(Row::Section("Windows"));
            rows.push(Row::Info {
                label: "Edition".to_string(),
                value: sys.os_name.clone(),
            });
            rows.push(Row::Info {
                label: "Version".to_string(),
                value: sys.os_version.clone(),
            });
            rows.push(Row::Info {
                label: "Build".to_string(),
                value: sys.os_build.clone(),
            });
            rows.push(Row::Section("Hardware"));
            rows.push(Row::Info {
                label: "Processor".to_string(),
                value: sys.cpu.clone(),
            });
            rows.push(Row::Info {
                label: "Memory".to_string(),
                value: sys.memory.clone(),
            });
            rows.push(Row::Info {
                label: "Rust toolchain".to_string(),
                value: sys.rustc.clone(),
            });
        }
        "recovery" => {
            rows.push(Row::Section("Windows System Restore"));
            rows.push(Row::Info {
                label: "Status".to_string(),
                value: if recovery.enabled {
                    "Enabled".to_string()
                } else {
                    "Disabled".to_string()
                },
            });
            rows.push(Row::Info {
                label: "Native restore points".to_string(),
                value: format!("{} recorded by RustBar", recovery.points),
            });
            rows.push(Row::Info {
                label: "Windows storage".to_string(),
                value: recovery.system_volume_information.clone(),
            });
            rows.push(Row::Note("Windows keeps restore points inside C:\\System Volume Information. That folder is OS-protected and cannot be moved; RustBar never writes into it."));
            rows.push(Row::Section("Recovery Vault"));
            rows.push(Row::Info {
                label: "Vault folder".to_string(),
                value: recovery.vault.clone(),
            });
            rows.push(Row::Info {
                label: "Granularity".to_string(),
                value: settings.restore_granularity.label().to_string(),
            });
            rows.push(Row::Button {
                label: "Change restore-point granularity",
                act: Act::CycleGranularity,
            });
            rows.push(Row::Button {
                label: "Create a restore point now",
                act: Act::CreateRestorePoint,
            });
            rows.push(Row::Button {
                label: "Open the Recovery Vault folder",
                act: Act::OpenVault,
            });
            rows.push(Row::Button {
                label: "Revert all RustBar changes and restore the Windows taskbar",
                act: Act::RevertAll,
            });
            rows.push(Row::Button {
                label: "Open Windows System Restore",
                act: Act::OpenSystemRestore,
            });
            rows.push(Row::Info {
                label: "Last action".to_string(),
                value: if recovery.last_status.is_empty() {
                    "None yet".to_string()
                } else {
                    recovery.last_status.clone()
                },
            });
            rows.push(Row::Info {
                label: "Privileges".to_string(),
                value: recovery.detail.clone(),
            });
            if let Some(warning) = settings.restore_granularity.warning() {
                rows.push(Row::Note(warning));
            }
            rows.push(Row::Button {
                label: "Open the Windows taskbar immediately (emergency)",
                act: Act::Open("ms-settings:"),
            });
            rows.push(Row::Button {
                label: "Quit RustBar (restores the Windows taskbar)",
                act: Act::Quit,
            });
            let _ = Granularity::default();
        }
        _ => {
            rows.push(Row::Note("Unknown page. Choose a category on the left."));
        }
    }
    rows
}
