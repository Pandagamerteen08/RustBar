//! # core-restore
//!
//! The System Restore Point and Recovery Vault engine.
//!
//! Two independent guarantees, because they fail in different ways:
//!
//! 1. **Windows System Restore.** One checkpoint (by default) before RustBar
//!    changes anything. Windows stores these itself inside the OS-protected
//!    `C:\System Volume Information` folder on the system drive; that folder
//!    cannot be moved, and RustBar never writes into it.
//! 2. **The local Recovery Vault.** `%LOCALAPPDATA%\RustBar\Recovery-Vault`
//!    holds a `.reg` export of every key RustBar touches, a JSON manifest and a
//!    human-readable index, so any change can be reversed instantly without a
//!    reboot and without a working restore point.
//!
//! Every operation returns a plain `Result` with a human-readable message: a
//! restore point that Windows refused (protection off, frequency limit, no
//! elevation) is reported, never silently swallowed.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Where Windows itself keeps native restore points. Read-only for RustBar.
pub const SYSTEM_VOLUME_INFORMATION: &str = "C:\\System Volume Information";

/// `CREATE_NO_WINDOW` so helper processes never flash a console.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Run a PowerShell command and return `(success, stdout, stderr)`.
fn powershell(command: &str) -> (bool, String, String) {
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        command,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output() {
        Ok(output) => (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ),
        Err(err) => (false, String::new(), err.to_string()),
    }
}

/// Run a `reg.exe` command and return `(success, stdout, stderr)`.
fn reg(args: &[&str]) -> (bool, String, String) {
    let mut cmd = Command::new("reg.exe");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output() {
        Ok(output) => (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ),
        Err(err) => (false, String::new(), err.to_string()),
    }
}

/// Current UTC time as ISO-8601 (`YYYY-MM-DDTHH:MM:SSZ`). RustBar writes UTC
/// timestamps so logs are comparable across machines and daylight-saving
/// changes.
pub fn utc_now_iso() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let secs_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60
    )
}

/// A compact UTC stamp for file and checkpoint names: `20261208-142005`.
pub fn utc_stamp() -> String {
    let iso = utc_now_iso();
    iso[..10].replace('-', "") + "-" + &iso[11..19].replace(':', "")
}

/// Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// One Windows restore point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestorePoint {
    pub name: String,
    pub sequence: Option<u32>,
    pub created_utc: String,
    /// Always [`SYSTEM_VOLUME_INFORMATION`] plus a note; Windows owns it.
    pub location: String,
    pub notes: String,
}

/// One change RustBar applied, and how to undo it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChangeRecord {
    pub description: String,
    pub applied_utc: String,
    /// `.reg` file inside the vault, relative to the vault root.
    pub registry_backup: Option<String>,
    /// Name of the restore point this change followed, if any.
    pub after_restore_point: Option<String>,
    pub reversed: bool,
}

/// `restore_manifest.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub app: String,
    pub app_version: String,
    pub created_utc: String,
    pub system_volume_information: String,
    pub vault_path: String,
    pub restore_points: Vec<RestorePoint>,
    pub changes: Vec<ChangeRecord>,
}

impl Manifest {
    pub fn new(vault_path: &Path) -> Self {
        Self {
            app: core_win32::paths::APP_NAME.to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_utc: utc_now_iso(),
            system_volume_information: SYSTEM_VOLUME_INFORMATION.to_string(),
            vault_path: vault_path.display().to_string(),
            restore_points: Vec::new(),
            changes: Vec::new(),
        }
    }
}

/// Everything the setup summary screen and the Recovery Center display.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupSummary {
    pub restore_points: Vec<RestorePoint>,
    pub changes: Vec<ChangeRecord>,
    pub vault_path: PathBuf,
    pub system_volume_information: String,
    pub restore_enabled: bool,
    pub elevation_required: bool,
}

/// Status of Windows System Restore on this machine.
#[derive(Clone, Debug, PartialEq)]
pub struct RestoreStatus {
    pub enabled: bool,
    pub detail: String,
}

/// The Recovery Vault: snapshots, manifest and rollback.
pub struct RecoveryVault {
    root: PathBuf,
}

impl RecoveryVault {
    /// Open (and create) the standard vault.
    pub fn open() -> Self {
        Self::open_at(core_win32::paths::recovery_vault_dir())
    }

    /// Open (and create) a vault at an explicit path, useful for tests and for
    /// the workspace-tracking folder.
    pub fn open_at(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let _ = std::fs::create_dir_all(root.join("registry"));
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn registry_dir(&self) -> PathBuf {
        self.root.join("registry")
    }

    /// Load the manifest, creating a fresh one when absent or corrupt.
    pub fn manifest(&self) -> Manifest {
        let path = self.root.join("restore_manifest.json");
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Manifest>(&text).ok())
            .unwrap_or_else(|| Manifest::new(&self.root))
    }

    /// Persist the manifest and refresh the Markdown index.
    pub fn save_manifest(&self, manifest: &Manifest) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.root)?;
        let text = serde_json::to_string_pretty(manifest)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        std::fs::write(self.root.join("restore_manifest.json"), text)?;
        std::fs::write(
            self.root.join("RESTORE_POINTS_INDEX.md"),
            render_index(manifest),
        )?;
        Ok(())
    }

    /// Append a change record and save.
    pub fn record_change(&self, record: ChangeRecord) -> Manifest {
        let mut manifest = self.manifest();
        manifest.changes.push(record);
        let _ = self.save_manifest(&manifest);
        manifest
    }

    /// Export a registry key to the vault before modifying it.
    ///
    /// Returns the relative path stored in the manifest.
    pub fn snapshot_key(&self, label: &str, hive_path: &str) -> Result<String, String> {
        std::fs::create_dir_all(self.registry_dir())
            .map_err(|err| format!("could not create the vault registry folder: {err}"))?;
        let file_name = format!(
            "{}-{}.reg",
            utc_stamp(),
            label.replace(['\\', '/', ':', ' '], "_")
        );
        let target = self.registry_dir().join(&file_name);
        let (ok, _out, err) = reg(&["export", hive_path, &target.display().to_string(), "/y"]);
        if ok {
            Ok(format!("registry/{file_name}"))
        } else {
            Err(if err.is_empty() {
                format!("reg export failed for {hive_path}")
            } else {
                err
            })
        }
    }

    /// Import a `.reg` snapshot back.
    pub fn restore_snapshot(&self, relative: &str) -> Result<(), String> {
        let path = self.root.join(relative);
        if !path.exists() {
            return Err(format!("snapshot {} is missing", path.display()));
        }
        let (ok, _out, err) = reg(&["import", &path.display().to_string()]);
        if ok {
            Ok(())
        } else if err.is_empty() {
            Err(format!("reg import failed for {}", path.display()))
        } else {
            Err(err)
        }
    }

    /// Is System Restore available (not disabled by policy or the UI)?
    pub fn status(&self) -> RestoreStatus {
        let (ok, stdout, _err) = reg(&[
            "query",
            "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore",
            "/v",
            "DisableSR",
        ]);
        if !ok || stdout.is_empty() {
            return RestoreStatus {
                enabled: true,
                detail: "System Restore is not disabled by policy.".to_string(),
            };
        }
        if stdout.contains("0x1") {
            RestoreStatus {
                enabled: false,
                detail: "System Restore is disabled on this PC (DisableSR = 1). Enable it in Recovery settings.".to_string(),
            }
        } else {
            RestoreStatus {
                enabled: true,
                detail: "System Restore is enabled.".to_string(),
            }
        }
    }

    /// Turn System Restore on for the system drive. Requires elevation.
    pub fn enable(&self) -> Result<(), String> {
        let (ok, _out, err) = powershell(r#"Enable-ComputerRestore -Drive "$env:SystemDrive\""#);
        if ok {
            Ok(())
        } else {
            Err(format!(
                "Enable-ComputerRestore failed (elevation is required): {err}"
            ))
        }
    }

    /// Create one Windows System Restore Point.
    pub fn create_restore_point(&self, name: &str) -> Result<RestorePoint, String> {
        let status = self.status();
        if !status.enabled {
            return Err(status.detail);
        }
        let safe_name = name.replace('\'', "");
        let script = format!(
            "$ErrorActionPreference='Stop'; \
             Checkpoint-Computer -Description '{safe_name}' -RestorePointType MODIFY_SETTINGS; \
             $p = Get-ComputerRestorePoint | Sort-Object SequenceNumber -Descending | Select-Object -First 1; \
             if ($p) {{ $p | ConvertTo-Json -Compress }}"
        );
        let (ok, stdout, stderr) = powershell(&script);
        if !ok {
            return Err(if stderr.is_empty() {
                "Checkpoint-Computer failed. RustBar may need elevation, or Windows' restore-point \
                 frequency limit may be blocking a new checkpoint."
                    .to_string()
            } else {
                stderr
            });
        }
        let mut point = RestorePoint {
            name: name.to_string(),
            sequence: None,
            created_utc: utc_now_iso(),
            location: format!("{SYSTEM_VOLUME_INFORMATION} (Windows-owned, cannot be moved)"),
            notes: "Created by RustBar before applying shell, registry, startup or hotkey changes."
                .to_string(),
        };
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&stdout)
            && let Some(sequence) = value.get("SequenceNumber").and_then(|v| v.as_u64()) {
                point.sequence = Some(sequence as u32);
            }
        let mut manifest = self.manifest();
        manifest.restore_points.push(point.clone());
        let _ = self.save_manifest(&manifest);
        Ok(point)
    }

    /// List Windows restore points visible to this process.
    pub fn list_restore_points(&self) -> Vec<RestorePoint> {
        let script = "Get-ComputerRestorePoint | Select-Object SequenceNumber,Description,CreationTime | ConvertTo-Json -Compress";
        let (ok, stdout, _err) = powershell(script);
        if !ok || stdout.is_empty() {
            return Vec::new();
        }
        let value: serde_json::Value = match serde_json::from_str(&stdout) {
            Ok(value) => value,
            Err(_) => return Vec::new(),
        };
        let entries: Vec<&serde_json::Value> = match &value {
            serde_json::Value::Array(items) => items.iter().collect(),
            serde_json::Value::Object(_) => vec![&value],
            _ => return Vec::new(),
        };
        entries
            .into_iter()
            .map(|entry| RestorePoint {
                name: entry
                    .get("Description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("(unnamed)")
                    .to_string(),
                sequence: entry
                    .get("SequenceNumber")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32),
                created_utc: entry
                    .get("CreationTime")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                location: SYSTEM_VOLUME_INFORMATION.to_string(),
                notes: String::new(),
            })
            .collect()
    }

    /// Reverse every recorded change: re-import each registry snapshot, remove
    /// the autostart value and bring the stock Windows taskbar back.
    ///
    /// Returns a human-readable log; the caller shows it on the summary screen.
    pub fn revert_all(&self) -> Vec<String> {
        let mut log = Vec::new();
        let mut manifest = self.manifest();
        for change in manifest.changes.iter_mut() {
            if change.reversed {
                continue;
            }
            if let Some(snapshot) = &change.registry_backup {
                match self.restore_snapshot(snapshot) {
                    Ok(()) => {
                        change.reversed = true;
                        log.push(format!("restored {}", snapshot));
                    }
                    Err(err) => log.push(format!("could not restore {snapshot}: {err}")),
                }
            }
        }
        if core_win32::registry::delete_value(
            core_win32::registry::RUN_KEY,
            core_win32::registry::RUN_VALUE,
        ) {
            log.push("removed the RustBar autostart entry".to_string());
        }
        let shown = core_win32::shell::show_taskbars();
        log.push(format!("restored {shown} stock Windows taskbar window(s)"));
        let _ = self.save_manifest(&manifest);
        log
    }

    /// Data for the end-of-setup summary screen.
    pub fn summary(&self) -> SetupSummary {
        let manifest = self.manifest();
        SetupSummary {
            restore_points: manifest.restore_points.clone(),
            changes: manifest.changes.clone(),
            vault_path: self.root.clone(),
            system_volume_information: SYSTEM_VOLUME_INFORMATION.to_string(),
            restore_enabled: self.status().enabled,
            elevation_required: !core_win32::process::is_elevated(),
        }
    }
}

fn render_index(manifest: &Manifest) -> String {
    let mut out = String::new();
    out.push_str("# RustBar Recovery Vault - Restore Point Index\n\n");
    out.push_str(&format!("Generated: {}\n\n", manifest.created_utc));
    out.push_str(&format!(
        "* Windows stores native restore points in `{}` (protected by the OS; it cannot be relocated).\n",
        manifest.system_volume_information
    ));
    out.push_str(&format!(
        "* This vault holds RustBar's own registry snapshots and state: `{}`\n\n",
        manifest.vault_path
    ));
    out.push_str("## Restore points\n\n");
    if manifest.restore_points.is_empty() {
        out.push_str("_No restore points have been created yet._\n\n");
    } else {
        out.push_str("| # | Name | Sequence | Created (UTC) | Windows location |\n");
        out.push_str("|---|------|----------|---------------|------------------|\n");
        for (index, point) in manifest.restore_points.iter().enumerate() {
            out.push_str(&format!(
                "| {} | {} | {} | {} | `{}` |\n",
                index + 1,
                point.name,
                point
                    .sequence
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                point.created_utc,
                point.location
            ));
        }
        out.push('\n');
    }
    out.push_str("## Change log\n\n");
    if manifest.changes.is_empty() {
        out.push_str("_No changes recorded._\n\n");
    } else {
        for change in &manifest.changes {
            out.push_str(&format!(
                "* **{}** - {} (registry snapshot: {}; reversed: {})\n",
                change.applied_utc,
                change.description,
                change.registry_backup.as_deref().unwrap_or("none"),
                if change.reversed { "yes" } else { "no" }
            ));
        }
        out.push('\n');
    }
    out.push_str("## Instant rollback\n\n");
    out.push_str(
        "Open RustBar-settings.exe -> Recovery & Restore Center -> \"Revert All Changes & Restore Windows Taskbar\", \
         or press `Ctrl + Alt + Shift + R` to bring the stock taskbar back immediately.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_timestamp_has_iso_shape() {
        let now = utc_now_iso();
        assert_eq!(now.len(), 20, "unexpected timestamp {now}");
        assert!(now.ends_with('Z'));
        assert_eq!(&now[4..5], "-");
        assert_eq!(&now[10..11], "T");
    }

    #[test]
    fn civil_conversion_matches_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }

    #[test]
    fn manifest_round_trips_and_renders_index() {
        let vault = RecoveryVault::open_at(std::env::temp_dir().join("RustBar-test-vault-unique"));
        let mut manifest = Manifest::new(vault.root());
        manifest.restore_points.push(RestorePoint {
            name: "RustBar-Initial-Backup".to_string(),
            sequence: Some(7),
            created_utc: utc_now_iso(),
            location: SYSTEM_VOLUME_INFORMATION.to_string(),
            notes: String::new(),
        });
        vault.save_manifest(&manifest).expect("save manifest");
        let loaded = vault.manifest();
        assert_eq!(loaded.restore_points.len(), 1);
        let index = std::fs::read_to_string(vault.root().join("RESTORE_POINTS_INDEX.md"))
            .expect("index exists");
        assert!(index.contains("RustBar-Initial-Backup"));
        assert!(index.contains("System Volume Information"));
        let _ = std::fs::remove_dir_all(vault.root());
    }

    #[test]
    fn change_records_append() {
        let vault = RecoveryVault::open_at(std::env::temp_dir().join("RustBar-test-vault-changes"));
        vault.record_change(ChangeRecord {
            description: "visibility of stock taskbar".to_string(),
            applied_utc: utc_now_iso(),
            registry_backup: None,
            after_restore_point: None,
            reversed: false,
        });
        assert_eq!(vault.manifest().changes.len(), 1);
        let _ = std::fs::remove_dir_all(vault.root());
    }
}
