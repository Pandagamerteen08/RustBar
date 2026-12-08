//! # RustBar (suite coordinator)
//!
//! `RustBar.exe` is the only binary a user launches. It:
//!
//! * verifies the settings document and the RustBar directories,
//! * starts `RustBar-bar.exe` and, when enabled, `RustBar-notch.exe`,
//! * watches both with a supervisor loop: if the bar dies unexpectedly the
//!   stock Windows taskbar is restored immediately and the bar is restarted
//!   (twice at most, then RustBar stops trying and leaves Windows intact),
//! * owns the `\\.\pipe\RustBar` command pipe,
//! * owns the emergency hotkey **Ctrl + Alt + Shift + R**, which restores the
//!   stock taskbar instantly and stops the bar.
//!
//! It never replaces, patches or unloads `explorer.exe`, `taskmgr.exe` or any
//! Windows package.

use std::cell::RefCell;
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use core_theme::Settings;
use core_win32::hotkey::{
    EMERGENCY_RESTORE_ID, WM_HOTKEY, register_emergency_restore, unregister_emergency_restore,
};
use core_win32::window::{Handler, Window, WindowBuilder, pump_once, set_handler};
use core_win32::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use core_win32::windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, WM_CLOSE, WM_DESTROY, WM_QUIT,
};

/// Restart budget before the supervisor gives up and leaves Windows alone.
const MAX_RESTARTS: u32 = 2;

thread_local! {
    static COORDINATOR: RefCell<Option<Coordinator>> = const { RefCell::new(None) };
}

struct Coordinator {
    settings: Settings,
    bar: Option<Child>,
    notch: Option<Child>,
    restarts: u32,
    message_window: Option<Window>,
    commands: Receiver<Request>,
    stopping: bool,
}

impl Coordinator {
    fn bar_executable() -> Option<std::path::PathBuf> {
        sibling("RustBar-bar.exe")
    }

    fn notch_executable() -> Option<std::path::PathBuf> {
        sibling("RustBar-notch.exe")
    }

    fn settings_executable() -> Option<std::path::PathBuf> {
        sibling("RustBar-settings.exe")
    }

    fn spawn_bar(&mut self) {
        if self.bar.is_some() {
            return;
        }
        let Some(exe) = Self::bar_executable() else {
            eprintln!("RustBar: RustBar-bar.exe is missing next to RustBar.exe");
            return;
        };
        match Command::new(exe).spawn() {
            Ok(child) => {
                self.bar = Some(child);
                println!("RustBar: started RustBar-bar.exe (pid {})", self.bar_pid());
            }
            Err(err) => eprintln!("RustBar: could not start RustBar-bar.exe ({err})"),
        }
    }

    fn bar_pid(&self) -> u32 {
        self.bar.as_ref().map(|child| child.id()).unwrap_or(0)
    }

    fn spawn_notch(&mut self) {
        if self.notch.is_some() || self.settings.notch.mode == core_theme::NotchMode::Off {
            return;
        }
        let Some(exe) = Self::notch_executable() else {
            return;
        };
        if let Ok(child) = Command::new(exe).spawn() {
            self.notch = Some(child);
        }
    }

    fn open_settings(&mut self, page: &str) {
        let Some(exe) = Self::settings_executable() else {
            eprintln!("RustBar: RustBar-settings.exe is missing next to RustBar.exe");
            return;
        };
        let _ = Command::new(exe).arg(page).spawn();
    }

    /// The emergency path: stock taskbar back, bar stopped, Windows untouched.
    fn emergency_restore(&mut self) {
        println!("RustBar: emergency restore - bringing the Windows taskbar back");
        core_win32::shell::show_taskbars();
        if let Some(mut child) = self.bar.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(mut child) = self.notch.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.stopping = true;
        if let Some(window) = &self.message_window {
            unsafe {
                let _ = PostMessageW(Some(window.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn supervise(&mut self) {
        if self.stopping {
            return;
        }
        // Bar health.
        if let Some(bar) = &mut self.bar {
            match bar.try_wait() {
                Ok(Some(status)) => {
                    println!("RustBar: RustBar-bar.exe exited ({status})");
                    core_win32::shell::show_taskbars();
                    self.bar = None;
                    if self.stopping {
                        return;
                    }
                    if self.restarts < MAX_RESTARTS {
                        self.restarts += 1;
                        eprintln!(
                            "RustBar: restarting the bar (attempt {}/{MAX_RESTARTS})",
                            self.restarts
                        );
                        self.spawn_bar();
                    } else {
                        eprintln!(
                            "RustBar: the bar keeps exiting; leaving the Windows taskbar in place. \
                             Check %LOCALAPPDATA%\\RustBar\\logs or run RustBar-bar.exe directly."
                        );
                        self.stopping = true;
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    eprintln!("RustBar: could not query the bar process ({err})");
                }
            }
        }
        // Notch health: no restart budget, it is optional.
        if let Some(notch) = &mut self.notch
            && let Ok(Some(_)) = notch.try_wait()
        {
            self.notch = None;
        }
        // IPC commands.
        while let Ok(command) = self.commands.try_recv() {
            match command {
                Request::ShowSettings(page) => self.open_settings(&page),
                Request::RestoreTaskbar => self.emergency_restore(),
                Request::Ping => println!("RustBar: pong"),
                Request::Quit => self.emergency_restore(),
                Request::RestartBar => {
                    if let Some(mut child) = self.bar.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    self.restarts = 0;
                    self.spawn_bar();
                }
            }
        }
    }

    fn handle(&mut self, message: u32, wparam: WPARAM) -> Option<LRESULT> {
        match message {
            WM_HOTKEY => {
                if wparam.0 as i32 == EMERGENCY_RESTORE_ID {
                    self.emergency_restore();
                }
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                let hwnd = self.message_window.as_ref().map(|window| window.hwnd());
                if let Some(hwnd) = hwnd {
                    self.emergency_restore();
                    unsafe {
                        let _ = core_win32::windows::Win32::UI::WindowsAndMessaging::DestroyWindow(
                            hwnd,
                        );
                    }
                }
                Some(LRESULT(0))
            }
            WM_DESTROY => {
                core_win32::shell::show_taskbars();
                unsafe {
                    let _ = PostMessageW(None, WM_QUIT, WPARAM(0), LPARAM(0));
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }
}

fn sibling(name: &str) -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    Some(dir.join(name))
}

#[derive(Debug)]
enum Request {
    ShowSettings(String),
    RestoreTaskbar,
    RestartBar,
    Ping,
    Quit,
}

/// Minimal named-pipe server: `\\.\pipe\RustBar`, one client at a time, plain
/// text lines (`show-settings`, `restore-taskbar`, `restart-bar`, `ping`,
/// `quit`).
fn start_pipe_server(sender: std::sync::mpsc::Sender<Request>) {
    use core_win32::windows::Win32::Foundation::{CloseHandle, GetLastError};
    use core_win32::windows::Win32::Storage::FileSystem::{
        PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use core_win32::windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    std::thread::spawn(move || {
        let name = core_win32::wide(r"\\.\pipe\RustBar");
        loop {
            let handle = unsafe {
                CreateNamedPipeW(
                    core_win32::windows::core::PCWSTR(name.as_ptr()),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    PIPE_UNLIMITED_INSTANCES,
                    512,
                    512,
                    0,
                    None,
                )
            };
            if handle.is_invalid() {
                let _ = unsafe { GetLastError() };
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            let connected = unsafe { ConnectNamedPipe(handle, None) }.is_ok()
                || unsafe { GetLastError() }.0 == 535; // ERROR_PIPE_CONNECTED
            if connected {
                let mut buffer = [0u8; 256];
                let mut read = 0u32;
                let ok =
                    unsafe { ReadFile(handle, Some(&mut buffer), Some(&mut read), None) }.is_ok();
                if ok && read > 0 {
                    let text = String::from_utf8_lossy(&buffer[..read as usize])
                        .trim()
                        .to_lowercase();
                    let command = match text.as_str() {
                        "ping" => Some(Request::Ping),
                        "restore-taskbar" | "restore" => Some(Request::RestoreTaskbar),
                        "restart-bar" => Some(Request::RestartBar),
                        "quit" => Some(Request::Quit),
                        other => Some(Request::ShowSettings(
                            other
                                .strip_prefix("show-settings ")
                                .unwrap_or("home")
                                .to_string(),
                        )),
                    };
                    if let Some(command) = command {
                        let _ = sender.send(command);
                    }
                    let reply: &[u8] = b"ok\n";
                    let mut written = 0u32;
                    let _ = unsafe { WriteFile(handle, Some(reply), Some(&mut written), None) };
                }
                unsafe {
                    let _ = DisconnectNamedPipe(handle);
                    let _ = CloseHandle(handle);
                }
            } else {
                unsafe {
                    let _ = CloseHandle(handle);
                }
            }
        }
    });
}

fn main() {
    core_win32::dpi::enable_per_monitor_v2();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--version") {
        println!("RustBar {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let restore_only = args.iter().any(|arg| arg == "--restore-taskbar");
    if restore_only {
        let restored = core_win32::shell::show_taskbars();
        println!("RustBar: restored {restored} stock taskbar window(s)");
        return;
    }

    let Some(_instance) = core_win32::process::single_instance("Local\\RustBar-coordinator") else {
        // Already running: forward the request through the command pipe.
        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "'show-settings home' | Out-File -Encoding ascii \\\\.\\pipe\\RustBar",
            ])
            .spawn();
        eprintln!("RustBar is already running; asked the running instance to show settings");
        return;
    };

    core_win32::paths::ensure_dir(&core_win32::paths::app_data_dir()).ok();
    core_win32::paths::ensure_dir(&core_win32::paths::themes_dir()).ok();
    core_win32::paths::ensure_dir(&core_win32::paths::recovery_vault_dir()).ok();

    let (settings, warning) = Settings::load();
    if let Some(warning) = warning {
        eprintln!("RustBar: {warning}");
    }
    let _ = settings.save_standard();

    if settings.start_at_login {
        let exe = std::env::current_exe().unwrap_or_default();
        core_win32::registry::write(
            core_win32::registry::RUN_KEY,
            core_win32::registry::RUN_VALUE,
            &core_win32::registry::Value::Sz(format!("\"{}\"", exe.display())),
        );
    }

    let (sender, receiver) = channel();
    start_pipe_server(sender);

    let window = match WindowBuilder::new("RustBarCoordinatorWindow", "RustBar")
        .bounds(core_win32::Bounds::new(-32000.0, -32000.0, 1.0, 1.0))
        .tool_window(true)
        .no_activate(true)
        .create()
    {
        Ok(window) => window,
        Err(err) => {
            eprintln!("RustBar: could not create the coordinator message window ({err})");
            return;
        }
    };

    let hotkey_ok = register_emergency_restore(Some(window.hwnd()));
    if !hotkey_ok {
        eprintln!("RustBar: Ctrl+Alt+Shift+R could not be registered (another app owns it)");
    }

    let mut coordinator = Coordinator {
        settings,
        bar: None,
        notch: None,
        restarts: 0,
        message_window: Some(window),
        commands: receiver,
        stopping: false,
    };
    coordinator.spawn_bar();
    coordinator.spawn_notch();

    let handler: Handler = Arc::new(|_hwnd, msg, wp, _lp| {
        COORDINATOR.with(|cell| {
            cell.try_borrow_mut()
                .ok()
                .and_then(|mut borrow| borrow.as_mut().and_then(|app| app.handle(msg, wp)))
        })
    });
    if let Some(window) = &coordinator.message_window {
        set_handler(window.hwnd(), handler);
    }

    let open_settings_now = args.iter().any(|arg| arg == "--settings");
    COORDINATOR.with(|cell| {
        *cell.borrow_mut() = Some(coordinator);
    });
    if open_settings_now {
        COORDINATOR.with(|cell| {
            if let Ok(mut borrow) = cell.try_borrow_mut()
                && let Some(app) = borrow.as_mut()
            {
                app.open_settings("home");
            }
        });
    }

    println!(
        "RustBar {} running. Ctrl+Alt+Shift+R restores the Windows taskbar.",
        env!("CARGO_PKG_VERSION")
    );

    // Supervisor loop: pump messages, watch children, stay interruptible.
    loop {
        pump_once();
        let mut stop = false;
        COORDINATOR.with(|cell| {
            if let Ok(mut borrow) = cell.try_borrow_mut()
                && let Some(app) = borrow.as_mut()
            {
                app.supervise();
                stop = app.stopping && app.bar.is_none();
            }
        });
        if stop {
            break;
        }
        std::thread::sleep(Duration::from_millis(120));
    }

    COORDINATOR.with(|cell| {
        if let Ok(mut borrow) = cell.try_borrow_mut()
            && let Some(mut app) = borrow.take()
        {
            if let Some(mut child) = app.bar.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Some(mut child) = app.notch.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Some(window) = &app.message_window {
                unregister_emergency_restore(Some(window.hwnd()));
                window.destroy();
            }
        }
    });
    core_win32::shell::show_taskbars();
    let _ = HWND::default();
}
