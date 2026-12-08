//! RustBar's on-disk layout.
//!
//! Everything RustBar writes lives under the current user's roaming or local
//! app data. Nothing is written to `C:\Windows`, `Program Files`, or the
//! repository.

use std::path::PathBuf;

/// Product name used for every directory, registry key and binary stem.
pub const APP_NAME: &str = "RustBar";

fn env_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(fallback))
}

/// `%APPDATA%\RustBar` - settings and themes (roaming, survives reinstall).
pub fn app_data_dir() -> PathBuf {
    env_dir("APPDATA", ".").join(APP_NAME)
}

/// `%LOCALAPPDATA%\RustBar` - caches, logs and the recovery vault.
pub fn local_app_data_dir() -> PathBuf {
    env_dir("LOCALAPPDATA", ".").join(APP_NAME)
}

/// `%APPDATA%\RustBar\settings.json`.
pub fn settings_file() -> PathBuf {
    app_data_dir().join("settings.json")
}

/// `%APPDATA%\RustBar\themes`.
pub fn themes_dir() -> PathBuf {
    app_data_dir().join("themes")
}

/// `%LOCALAPPDATA%\RustBar\Recovery-Vault` - registry snapshots, the restore
/// point index and the JSON state that makes an instant, reboot-free rollback
/// possible.
pub fn recovery_vault_dir() -> PathBuf {
    local_app_data_dir().join("Recovery-Vault")
}

/// `%LOCALAPPDATA%\RustBar\logs`.
pub fn log_dir() -> PathBuf {
    local_app_data_dir().join("logs")
}

/// Create a directory tree, ignoring "already exists".
pub fn ensure_dir(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}
