//! Read-only system facts for the settings pages.
//!
//! Everything here is either a cheap Win32 call, an environment variable, or a
//! single `reg query`. Nothing runs a long block on the UI thread except at
//! startup, and failures degrade to a readable "unknown" string.

use std::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A snapshot of the machine, captured when the settings window opens.
#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub os_name: String,
    pub os_version: String,
    pub os_build: String,
    pub cpu: String,
    pub memory: String,
    pub rustc: String,
    pub monitors: String,
    pub primary_work_area: String,
    pub dpi: String,
    pub volume: String,
    pub online: bool,
    pub battery: String,
    pub dark_mode: bool,
    pub accent: String,
    pub audio_sessions: usize,
    pub start_menu_entries: usize,
}

fn reg_query(path: &str, name: &str) -> Option<String> {
    let mut command = Command::new("reg.exe");
    command.args(["query", path, "/v", name]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with(name))?;
    let mut parts = line.split_whitespace();
    let _key = parts.next()?;
    let _kind = parts.next()?;
    Some(parts.collect::<Vec<_>>().join(" "))
}

fn reg_dword(path: &str, name: &str) -> Option<u32> {
    let raw = reg_query(path, name)?;
    let hex = raw.trim().strip_prefix("0x")?;
    u32::from_str_radix(hex, 16).ok()
}

fn memory_summary() -> String {
    use core_win32::windows::Win32::System::SystemInformation::{
        GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok() {
        let total = status.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
        let available = status.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
        format!("{total:.1} GB total · {available:.1} GB available")
    } else {
        "Unknown".to_string()
    }
}

fn battery_summary() -> String {
    use core_win32::windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return "Unknown".to_string();
    }
    if status.BatteryLifePercent > 100 {
        return "No battery (desktop)".to_string();
    }
    format!(
        "{}%{}",
        status.BatteryLifePercent,
        if status.ACLineStatus == 1 {
            " · plugged in"
        } else {
            " · on battery"
        }
    )
}

fn count_start_menu_entries() -> usize {
    fn walk(dir: &std::path::Path, count: &mut usize, depth: usize) {
        if depth > 4 || *count > 4000 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, count, depth + 1);
            } else if path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            {
                *count += 1;
            }
        }
    }
    let mut count = 0;
    if let Some(program_data) = std::env::var_os("ProgramData") {
        walk(
            &std::path::PathBuf::from(program_data)
                .join("Microsoft\\Windows\\Start Menu\\Programs"),
            &mut count,
            0,
        );
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        walk(
            &std::path::PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"),
            &mut count,
            0,
        );
    }
    count
}

fn monitor_summary() -> String {
    let monitors = core_win32::monitors::all();
    let parts: Vec<String> = monitors
        .iter()
        .map(|monitor| {
            format!(
                "{}{}×{}",
                if monitor.primary { "primary " } else { "" },
                monitor.width(),
                monitor.height()
            )
        })
        .collect();
    if parts.is_empty() {
        "Unknown".to_string()
    } else {
        parts.join(" · ")
    }
}

fn work_area_summary() -> String {
    match core_win32::monitors::primary() {
        Some(monitor) => format!(
            "{}×{} at ({}, {})",
            monitor.work_width(),
            monitor.work_height(),
            monitor.work.left,
            monitor.work.top
        ),
        None => "Unknown".to_string(),
    }
}

/// Capture the current machine state.
pub fn capture() -> SystemInfo {
    let os_name = reg_query(
        "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "ProductName",
    )
    .unwrap_or_else(|| "Windows".to_string());
    let os_version = reg_query(
        "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "DisplayVersion",
    )
    .unwrap_or_else(|| "unknown".to_string());
    let build = reg_query(
        "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "CurrentBuildNumber",
    )
    .unwrap_or_else(|| "unknown".to_string());
    let ubr = reg_query(
        "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "UBR",
    )
    .unwrap_or_default();

    let volume = core_win32::audio::EndpointVolume::new()
        .ok()
        .and_then(|endpoint| endpoint.volume())
        .map(|volume| format!("{:.0}%", volume * 100.0))
        .unwrap_or_else(|| "Unavailable".to_string());
    let audio_sessions = core_win32::audio::sessions().len();

    SystemInfo {
        os_name,
        os_version,
        os_build: format!(
            "{build}{}",
            if ubr.is_empty() {
                String::new()
            } else {
                format!(".{ubr}")
            }
        ),
        cpu: std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "Unknown".to_string()),
        memory: memory_summary(),
        rustc: format!("{} ({} edition)", rustc_version(), "2024"),
        monitors: monitor_summary(),
        primary_work_area: work_area_summary(),
        dpi: format!("{:.0}%", core_win32::dpi::system_scale() * 100.0),
        volume,
        online: {
            use core_win32::windows::Networking::Connectivity::NetworkInformation;
            NetworkInformation::GetInternetConnectionProfile().is_ok()
        },
        battery: battery_summary(),
        dark_mode: reg_dword(
            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "AppsUseLightTheme",
        )
        .map(|value| value == 0)
        .unwrap_or(true),
        accent: reg_query(
            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent",
            "AccentColorMenu",
        )
        .unwrap_or_else(|| "system default".to_string()),
        audio_sessions,
        start_menu_entries: count_start_menu_entries(),
    }
}

/// The Rust toolchain that produced this binary, baked in at build time where
/// possible and otherwise reported as unknown.
pub fn rustc_version() -> String {
    option_env!("RUSTC_VERSION")
        .map(|version| version.to_string())
        .unwrap_or_else(|| "rustc (see build log)".to_string())
}
