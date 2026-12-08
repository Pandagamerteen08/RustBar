//! Clock and date formatting.
//!
//! By default RustBar mirrors what Windows itself is configured to show: the
//! 24h/12h choice comes from `HKCU\Control Panel\International\iTime` and the
//! seconds toggle comes from the Windows "Show seconds in system tray clock"
//! setting. Both can be overridden explicitly in RustBar-settings.exe.

use core_theme::ClockSettings;
use core_win32::windows::Win32::Foundation::SYSTEMTIME;
use core_win32::windows::Win32::System::SystemInformation::GetLocalTime;

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Formatted clock text for one frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockText {
    pub time: String,
    pub date: String,
    /// e.g. `Monday 8 December 2026`, for the calendar flyout header.
    pub long_date: String,
}

fn local_now() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}

/// Month grid for the calendar flyout: `(leading blanks, days in month)`.
pub fn month_grid(year: u16, month: u16) -> (u32, u32) {
    let first = day_of_week(year, month, 1);
    let days = days_in_month(year, month);
    (first, days)
}

fn days_in_month(year: u16, month: u16) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

/// 0 = Sunday, matching `SYSTEMTIME::wDayOfWeek`.
fn day_of_week(year: u16, month: u16, day: u16) -> u32 {
    // Sakamoto's algorithm.
    const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year as i32;
    if month < 3 {
        y -= 1;
    }
    let offset = OFFSETS[(month as usize - 1).min(11)];
    (((y + y / 4 - y / 100 + y / 400 + offset + day as i32) % 7 + 7) % 7) as u32
}

/// Current time and date, formatted per settings.
pub fn now(settings: &ClockSettings) -> ClockText {
    let t = local_now();
    let hour24 = t.wHour;
    let wants_24h = settings.resolved_24h();
    let seconds = settings.resolved_seconds();
    let (hour, suffix) = if wants_24h {
        (hour24, "")
    } else {
        let hour = match hour24 % 12 {
            0 => 12,
            other => other,
        };
        (hour, if hour24 < 12 { " AM" } else { " PM" })
    };
    let time = if seconds {
        format!("{:02}:{:02}:{:02}{}", hour, t.wMinute, t.wSecond, suffix)
    } else {
        format!("{:02}:{:02}{}", hour, t.wMinute, suffix)
    };

    let weekday = WEEKDAYS
        .get(t.wDayOfWeek as usize % 7)
        .copied()
        .unwrap_or("");
    let month = MONTHS
        .get((t.wMonth as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    let long_month = match t.wMonth as usize {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    };
    let date = if settings.show_weekday {
        format!("{weekday} {} {month}", t.wDay)
    } else {
        format!("{} {month}", t.wDay)
    };
    ClockText {
        time,
        date,
        long_date: format!("{weekday} {} {long_month} {year}", t.wDay, year = t.wYear),
    }
}

/// Local time parts for the calendar flyout.
pub fn today() -> (u16, u16, u16) {
    let t = local_now();
    (t.wYear, t.wMonth, t.wDay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn february_leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
    }

    #[test]
    fn known_weekdays() {
        // 2026-12-08 is a Tuesday.
        assert_eq!(day_of_week(2026, 12, 8), 2);
        // 2000-01-01 is a Saturday.
        assert_eq!(day_of_week(2000, 1, 1), 6);
    }

    #[test]
    fn formatting_follows_settings() {
        let mut settings = ClockSettings {
            use_24h: Some(true),
            show_seconds: Some(false),
            ..Default::default()
        };
        let text = now(&settings);
        assert_eq!(text.time.matches(':').count(), 1);
        assert!(!text.time.ends_with("AM"));
        settings.use_24h = Some(false);
        settings.show_seconds = Some(true);
        let text = now(&settings);
        assert_eq!(text.time.matches(':').count(), 2);
        assert!(text.time.ends_with("AM") || text.time.ends_with("PM"));
    }
}
