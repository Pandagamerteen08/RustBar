//! Minimal registry access, restricted to `HKEY_CURRENT_USER`.
//!
//! RustBar's entire registry footprint is `HKCU\Software\RustBar` plus one
//! `HKCU\...\CurrentVersion\Run` value. Nothing under `HKEY_LOCAL_MACHINE` is
//! written by normal operation, and every write made through the recovery
//! engine is snapshotted to `%LOCALAPPDATA%\RustBar\Recovery-Vault` first.

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

/// A registry value RustBar understands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Sz(String),
    Dword(u32),
}

fn open(path: &str, write: bool) -> Option<Key> {
    let wide = crate::wide(path);
    let mut hkey = HKEY::default();
    let access = if write {
        KEY_READ | KEY_WRITE
    } else {
        KEY_READ
    };
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            windows::core::PCWSTR(wide.as_ptr()),
            None,
            access,
            &mut hkey,
        )
    };
    if status.is_ok() {
        Some(Key(hkey))
    } else {
        None
    }
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// Read a value under `HKCU\<path>`.
pub fn read(path: &str, name: &str) -> Option<Value> {
    let key = open(path, false)?;
    let wide = crate::wide(name);
    let mut kind = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            windows::core::PCWSTR(wide.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if status.is_err() || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            windows::core::PCWSTR(wide.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    if kind == REG_SZ {
        let units: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Some(Value::Sz(crate::from_wide(&units)))
    } else if kind == REG_DWORD {
        Some(Value::Dword(u32::from_le_bytes([
            buf[0],
            buf.get(1).copied().unwrap_or(0),
            buf.get(2).copied().unwrap_or(0),
            buf.get(3).copied().unwrap_or(0),
        ])))
    } else {
        None
    }
}

/// Read a `REG_DWORD`, falling back to `default`.
pub fn read_dword(path: &str, name: &str, default: u32) -> u32 {
    match read(path, name) {
        Some(Value::Dword(v)) => v,
        _ => default,
    }
}

/// Read a `REG_SZ`, falling back to an empty string.
pub fn read_string(path: &str, name: &str) -> String {
    match read(path, name) {
        Some(Value::Sz(v)) => v,
        _ => String::new(),
    }
}

/// Write a value under `HKCU\<path>`.
pub fn write(path: &str, name: &str, value: &Value) -> bool {
    let Some(key) = open(path, true) else {
        return false;
    };
    let name_wide = crate::wide(name);
    let status = match value {
        Value::Sz(text) => {
            let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes: Vec<u8> = data.iter().flat_map(|u| u.to_le_bytes()).collect();
            unsafe {
                RegSetValueExW(
                    key.0,
                    windows::core::PCWSTR(name_wide.as_ptr()),
                    None,
                    REG_SZ,
                    Some(&bytes),
                )
            }
        }
        Value::Dword(number) => {
            let bytes = number.to_le_bytes();
            unsafe {
                RegSetValueExW(
                    key.0,
                    windows::core::PCWSTR(name_wide.as_ptr()),
                    None,
                    REG_DWORD,
                    Some(&bytes),
                )
            }
        }
    };
    status.is_ok()
}

/// Delete a single value under `HKCU\<path>` (never the key itself).
pub fn delete_value(path: &str, name: &str) -> bool {
    let Some(key) = open(path, true) else {
        return false;
    };
    let wide = crate::wide(name);
    unsafe { RegDeleteValueW(key.0, windows::core::PCWSTR(wide.as_ptr())) }.is_ok()
}

/// RustBar's own settings key.
pub const APP_KEY: &str = "Software\\RustBar";
/// Autostart key used for the optional launch-at-login entry.
pub const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Value name of RustBar's autostart entry.
pub const RUN_VALUE: &str = "RustBar";
