//! Global shell event tracking via `SetWinEventHook`.
//!
//! Out-of-context hooks mean RustBar never injects into another process: the
//! callback runs on RustBar's own message loop thread. Events cross into the
//! UI as plain `isize` window keys so nothing has to make `HWND` `Send`.

use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_NAMECHANGE,
    EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

/// A shell lifecycle event, reduced to the window key it concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    Created(isize),
    Destroyed(isize),
    Shown(isize),
    Hidden(isize),
    TitleChanged(isize),
    ForegroundChanged(isize),
}

type Listener = Arc<dyn Fn(ShellEvent) + Send + Sync + 'static>;

fn listeners() -> &'static Mutex<Vec<Listener>> {
    static LISTENERS: OnceLock<Mutex<Vec<Listener>>> = OnceLock::new();
    LISTENERS.get_or_init(|| Mutex::new(Vec::new()))
}

unsafe extern "system" fn event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let key = hwnd.0 as isize;
    if key == 0 {
        return;
    }
    let mapped = match event {
        EVENT_OBJECT_CREATE => ShellEvent::Created(key),
        EVENT_OBJECT_DESTROY => ShellEvent::Destroyed(key),
        EVENT_OBJECT_SHOW => ShellEvent::Shown(key),
        EVENT_OBJECT_HIDE => ShellEvent::Hidden(key),
        EVENT_OBJECT_NAMECHANGE => ShellEvent::TitleChanged(key),
        EVENT_SYSTEM_FOREGROUND => ShellEvent::ForegroundChanged(key),
        _ => return,
    };
    let snapshot: Vec<Listener> = match listeners().lock() {
        Ok(guard) => guard.clone(),
        Err(_) => return,
    };
    for listener in snapshot {
        listener(mapped);
    }
}

/// A live pair of event hooks. Dropping it unhooks both.
pub struct ShellEventHook {
    hooks: Vec<HWINEVENTHOOK>,
}

impl ShellEventHook {
    pub fn is_active(&self) -> bool {
        !self.hooks.is_empty()
    }

    pub fn hook_count(&self) -> usize {
        self.hooks.len()
    }
}

/// Subscribe to shell lifecycle events. The listener runs on the thread that
/// owns the message loop, which must pump messages for events to arrive.
pub fn subscribe(listener: impl Fn(ShellEvent) + Send + Sync + 'static) -> ShellEventHook {
    if let Ok(mut guard) = listeners().lock() {
        guard.push(Arc::new(listener));
    }
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let object_hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_CREATE,
            EVENT_OBJECT_NAMECHANGE,
            None,
            Some(event_proc),
            0,
            0,
            flags,
        )
    };
    let foreground_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(event_proc),
            0,
            0,
            flags,
        )
    };
    let mut hooks = Vec::new();
    if object_hook.0 as isize != 0 {
        hooks.push(object_hook);
    }
    if foreground_hook.0 as isize != 0 {
        hooks.push(foreground_hook);
    }
    ShellEventHook { hooks }
}

impl Drop for ShellEventHook {
    fn drop(&mut self) {
        for hook in &self.hooks {
            unsafe {
                let _ = UnhookWinEvent(*hook);
            }
        }
        self.hooks.clear();
    }
}
