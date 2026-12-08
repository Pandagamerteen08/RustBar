//! Core Audio: master endpoint volume and the per-application session mixer.
//!
//! This is what powers the Quick Settings audio cluster and the per-app volume
//! mixer in the bar's flyout. No third-party audio library is involved.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::Interface;

/// Owns the COM apartment initialization for the current thread.
pub struct ComApartment {
    owned: bool,
}

impl ComApartment {
    /// Initialize the thread as a single-threaded apartment. Safe to call more
    /// than once; `RPC_E_CHANGED_MODE` is treated as success because the thread
    /// is already in an apartment.
    pub fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let owned = hr.is_ok();
        Self { owned }
    }
}

impl Default for ComApartment {
    fn default() -> Self {
        Self::init()
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.owned {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

fn default_device() -> windows::core::Result<windows::Win32::Media::Audio::IMMDevice> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        enumerator.GetDefaultAudioEndpoint(eRender, eConsole)
    }
}

/// Master output volume and mute for the default render device.
pub struct EndpointVolume {
    endpoint: IAudioEndpointVolume,
}

impl EndpointVolume {
    pub fn new() -> windows::core::Result<Self> {
        let device = default_device()?;
        let endpoint: IAudioEndpointVolume = unsafe { device.Activate(CLSCTX_ALL, None)? };
        Ok(Self { endpoint })
    }

    /// 0.0 ..= 1.0
    pub fn volume(&self) -> Option<f32> {
        unsafe { self.endpoint.GetMasterVolumeLevelScalar().ok() }
    }

    pub fn set_volume(&self, value: f32) -> bool {
        let clamped = value.clamp(0.0, 1.0);
        unsafe {
            self.endpoint
                .SetMasterVolumeLevelScalar(clamped, std::ptr::null())
                .is_ok()
        }
    }

    pub fn muted(&self) -> bool {
        unsafe {
            self.endpoint
                .GetMute()
                .map(|b| b.as_bool())
                .unwrap_or(false)
        }
    }

    pub fn set_muted(&self, muted: bool) -> bool {
        unsafe { self.endpoint.SetMute(muted, std::ptr::null()).is_ok() }
    }

    pub fn toggle_mute(&self) -> bool {
        let next = !self.muted();
        self.set_muted(next);
        next
    }
}

/// One application audio session.
#[derive(Clone, Debug)]
pub struct AudioSession {
    pub pid: u32,
    pub process: String,
    pub volume: f32,
    pub muted: bool,
    identifier: String,
}

/// Snapshot of every active session on the default output device.
pub fn sessions() -> Vec<AudioSession> {
    let Ok(device) = default_device() else {
        return Vec::new();
    };
    let Ok(manager) = (unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) })
    else {
        return Vec::new();
    };
    let Ok(enumerator) = (unsafe { manager.GetSessionEnumerator() }) else {
        return Vec::new();
    };
    let count = unsafe { enumerator.GetCount() }.unwrap_or(0);
    let mut out = Vec::new();
    for index in 0..count {
        let Ok(control) = (unsafe { enumerator.GetSession(index) }) else {
            continue;
        };
        let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
            continue;
        };
        let pid = unsafe { control2.GetProcessId() }.unwrap_or(0);
        let Ok(volume_control) = control.cast::<ISimpleAudioVolume>() else {
            continue;
        };
        let volume = unsafe { volume_control.GetMasterVolume() }.unwrap_or(1.0);
        let muted = unsafe { volume_control.GetMute() }
            .map(|b| b.as_bool())
            .unwrap_or(false);
        let process = if pid == 0 {
            "System Sounds".to_string()
        } else {
            crate::process::exe_stem_for_pid(pid)
        };
        out.push(AudioSession {
            pid,
            process: process.clone(),
            volume,
            muted,
            identifier: format!("{process}:{pid}"),
        });
    }
    out.sort_by_key(|a| a.process.to_lowercase());
    out.dedup_by(|a, b| a.identifier == b.identifier);
    out
}

/// Set mute on every session belonging to `pid`.
pub fn set_process_muted(pid: u32, muted: bool) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(device) = default_device() else {
        return false;
    };
    let Ok(manager) = (unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) })
    else {
        return false;
    };
    let Ok(enumerator) = (unsafe { manager.GetSessionEnumerator() }) else {
        return false;
    };
    let count = unsafe { enumerator.GetCount() }.unwrap_or(0);
    let mut changed = false;
    for index in 0..count {
        let Ok(control) = (unsafe { enumerator.GetSession(index) }) else {
            continue;
        };
        let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
            continue;
        };
        if unsafe { control2.GetProcessId() }.unwrap_or(u32::MAX) != pid {
            continue;
        }
        if let Ok(volume_control) = control.cast::<ISimpleAudioVolume>() {
            let event = windows::core::GUID::zeroed();
            changed |= unsafe { volume_control.SetMute(muted, &event) }.is_ok();
        }
    }
    changed
}

/// Set volume (0.0 ..= 1.0) on every session belonging to `pid`.
pub fn set_process_volume(pid: u32, volume: f32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(device) = default_device() else {
        return false;
    };
    let Ok(manager) = (unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) })
    else {
        return false;
    };
    let Ok(enumerator) = (unsafe { manager.GetSessionEnumerator() }) else {
        return false;
    };
    let count = unsafe { enumerator.GetCount() }.unwrap_or(0);
    let mut changed = false;
    for index in 0..count {
        let Ok(control) = (unsafe { enumerator.GetSession(index) }) else {
            continue;
        };
        let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
            continue;
        };
        if unsafe { control2.GetProcessId() }.unwrap_or(u32::MAX) != pid {
            continue;
        }
        if let Ok(volume_control) = control.cast::<ISimpleAudioVolume>() {
            let event = windows::core::GUID::zeroed();
            changed |=
                unsafe { volume_control.SetMasterVolume(volume.clamp(0.0, 1.0), &event) }.is_ok();
        }
    }
    changed
}
