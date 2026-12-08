//! Enumerate, group and activate the user's real windows.
//!
//! Rules that make the bar feel right: only visible, titled, non-tool,
//! non-cloaked top-level windows of other processes count. Cloaked windows
//! (virtual-desktop ghosts, UWP suspended frames) are excluded with
//! `DWMWA_CLOAKED`, which is what keeps the bar from showing phantom apps.

use core_win32::windows::Win32::Foundation::{HWND, LPARAM};
use core_win32::windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use core_win32::windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow,
    WS_EX_TOOLWINDOW,
};
use core_win32::windows::core::BOOL;

/// One top-level window belonging to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowEntry {
    pub hwnd: HWND,
    pub title: String,
    pub pid: u32,
    pub exe: String,
}

/// Windows grouped by executable (the default bar behaviour).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppGroup {
    pub exe: String,
    /// Display label: the executable stem, title-cased for readability.
    pub label: String,
    pub windows: Vec<WindowEntry>,
}

impl AppGroup {
    /// True when any window in the group is the foreground window.
    pub fn is_active(&self, foreground: HWND) -> bool {
        self.windows.iter().any(|w| w.hwnd == foreground)
    }

    pub fn first(&self) -> Option<HWND> {
        self.windows.first().map(|w| w.hwnd)
    }
}

fn title_of(hwnd: HWND) -> Option<String> {
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return None;
    }
    let mut buf = vec![0u16; length as usize + 1];
    let written = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if written <= 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..written as usize]))
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
    };
    result.is_ok() && cloaked != 0
}

fn is_tool_window(hwnd: HWND) -> bool {
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    ex_style & WS_EX_TOOLWINDOW.0 != 0
}

unsafe extern "system" fn collect_proc(hwnd: HWND, data: LPARAM) -> BOOL {
    let out = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    out.push(hwnd);
    BOOL(1)
}

/// Every eligible window, in z-order.
pub fn running_windows() -> Vec<WindowEntry> {
    let mut handles: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_proc), LPARAM(&mut handles as *mut _ as isize));
    }
    let own_pid = core_win32::raw::current_process_id();
    handles
        .into_iter()
        .filter_map(|hwnd| {
            if !unsafe { IsWindowVisible(hwnd) }.as_bool() || is_cloaked(hwnd) {
                return None;
            }
            if is_tool_window(hwnd) {
                return None;
            }
            let title = title_of(hwnd)?;
            let pid = core_win32::process::pid_for_window(hwnd);
            if pid == own_pid || pid == 0 {
                return None;
            }
            let exe = core_win32::process::exe_path_for_pid(pid)
                .and_then(|path| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_else(|| format!("pid{pid}"));
            Some(WindowEntry {
                hwnd,
                title,
                pid,
                exe,
            })
        })
        .collect()
}

fn pretty_label(exe: &str) -> String {
    let mut chars = exe.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => exe.to_string(),
    }
}

/// Group running windows by executable, preserving the z-order of the first
/// window of each group.
pub fn running_groups() -> Vec<AppGroup> {
    let mut groups: Vec<AppGroup> = Vec::new();
    for window in running_windows() {
        let key = format!("{}:{}", window.exe.to_lowercase(), window.pid);
        // A process can host several windows; a different instance of the same
        // exe is a different group only in ungrouped mode, so group by exe.
        let _ = key;
        match groups
            .iter_mut()
            .find(|group| group.exe.eq_ignore_ascii_case(&window.exe))
        {
            Some(group) => group.windows.push(window),
            None => groups.push(AppGroup {
                label: pretty_label(&window.exe),
                exe: window.exe.clone(),
                windows: vec![window],
            }),
        }
    }
    groups
}

/// Bring a window to the foreground, restoring it first if minimised.
pub fn activate(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Foreground window handle.
pub fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}

/// Cycle to the next window of a group (clicking a grouped icon repeatedly).
pub fn cycle(group: &AppGroup) -> Option<HWND> {
    let foreground = foreground();
    if group.windows.len() <= 1 {
        return group.first();
    }
    let index = group.windows.iter().position(|w| w.hwnd == foreground);
    let next = match index {
        Some(i) => (i + 1) % group.windows.len(),
        None => 0,
    };
    group.windows.get(next).map(|w| w.hwnd)
}

/// A short monogram for the icon tile.
pub fn monogram(group: &AppGroup) -> String {
    group
        .label
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string())
}
