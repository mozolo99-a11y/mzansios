//! `os.mzansi.Recovery1` service implementation (path `/os/mzansi/Recovery`).

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mzansi_ipc::{
    Authorizer, health_map, now_rfc3339, sanitize_log_tail, system_polkit_authorizer, unix_seconds,
};
use serde_json::json;
use zbus::message::Header;
use zbus::zvariant::{OwnedValue, Value};

use crate::backend::{
    HistoryEntry, RecoveryPaths, RecoveryState, SnapshotRecord, SystemRunner, load_state, redact,
    save_state, validate_backup_paths, validate_passphrase, validate_reason, validate_repository,
    validate_restore_target, validate_snapshot_name,
};

/// polkit action to create a root snapshot.
pub const ACTION_SNAPSHOT_CREATE: &str = "os.mzansi.recd.snapshot.create";
/// polkit action to delete a snapshot.
pub const ACTION_SNAPSHOT_DELETE: &str = "os.mzansi.recd.snapshot.delete";
/// polkit action to create a restic backup.
pub const ACTION_BACKUP: &str = "os.mzansi.recd.backup";
/// polkit action to restore a restic backup.
pub const ACTION_RESTORE: &str = "os.mzansi.recd.restore";
/// polkit action to create a diagnostics bundle.
pub const ACTION_DIAGNOSTICS: &str = "os.mzansi.recd.diagnostics";
/// polkit action for boot repair (not enabled until M6 validation).
pub const ACTION_BOOT_REPAIR: &str = "os.mzansi.recd.boot.repair";
/// polkit action for recovery USB creation (not enabled until M6 validation).
pub const ACTION_RECOVERY_USB: &str = "os.mzansi.recd.recovery_usb";

const HISTORY_LIMIT: usize = 100;
const SNAPSHOT_CAVEAT: &str = "Root snapshots cover only the root Btrfs subvolume. User data on separate subvolumes or mounts (for example @home), external drives, swap and LUKS keys are not included. Snapshots are not backups. Rollback is performed from the recovery environment and is validated in M6.";
const BOOT_REPAIR_REASON: &str = "Boot repair is implemented behind this typed, polkit-protected interface but is not enabled until it is validated with the M6 installer and recovery environment.";
const RECOVERY_USB_REASON: &str = "Recovery USB creation is implemented behind this typed, polkit-protected interface but is not enabled until it is validated in the M6 recovery environment.";

#[allow(dead_code)]
fn owned(value: Value<'static>) -> OwnedValue {
    OwnedValue::try_from(value).unwrap_or_else(|_| {
        OwnedValue::try_from(Value::from(String::new())).expect("empty string is valid")
    })
}

/// Recovery service object.
pub struct RecoveryService {
    paths: RecoveryPaths,
    runner: Arc<dyn SystemRunner>,
    started: Instant,
    authorizer: Authorizer,
    lock: Mutex<()>,
}

impl RecoveryService {
    /// Create the real service.
    pub fn new_system() -> Self {
        Self::with_runner(
            RecoveryPaths::system_default(),
            Arc::new(crate::backend::RealRunner),
        )
        .with_authorizer(system_polkit_authorizer())
    }

    /// Create a service with explicit paths and runner (tests).
    pub fn with_runner(paths: RecoveryPaths, runner: Arc<dyn SystemRunner>) -> Self {
        Self {
            paths,
            runner,
            started: Instant::now(),
            authorizer: Arc::new(|_sender, action| {
                Err(format!("no authorizer configured for {action}"))
            }),
            lock: Mutex::new(()),
        }
    }

    /// Replace the authorization callback.
    #[must_use]
    pub fn with_authorizer(mut self, authorizer: Authorizer) -> Self {
        self.authorizer = authorizer;
        self
    }

    fn authorize(&self, sender: &str, action: &str) -> zbus::fdo::Result<()> {
        match (self.authorizer)(sender, action) {
            Ok(true) => Ok(()),
            Ok(false) => Err(zbus::fdo::Error::AccessDenied(format!(
                "polkit denied action {action}"
            ))),
            Err(error) => Err(zbus::fdo::Error::AccessDenied(format!(
                "authorization unavailable for {action}: {error}"
            ))),
        }
    }

    fn sender_from(header: &Header<'_>) -> zbus::fdo::Result<String> {
        header
            .sender()
            .map(ToString::to_string)
            .ok_or_else(|| zbus::fdo::Error::Failed("request has no sender".to_string()))
    }

    fn record(
        &self,
        state: &mut RecoveryState,
        action: &str,
        success: bool,
        summary: &str,
        caller: &str,
    ) {
        state.history.push(HistoryEntry {
            at: now_rfc3339(),
            action: action.to_string(),
            success,
            summary: sanitize_log_tail(summary, 300),
            caller: caller.to_string(),
        });
        if state.history.len() > HISTORY_LIMIT {
            let excess = state.history.len() - HISTORY_LIMIT;
            state.history.drain(0..excess);
        }
        if let Err(error) = save_state(&self.paths.state_file(), state) {
            tracing::warn!(%error, "could not persist recovery state");
        }
    }

    fn fail(
        &self,
        state: &mut RecoveryState,
        action: &str,
        caller: &str,
        message: String,
    ) -> zbus::fdo::Error {
        self.record(state, action, false, &message, caller);
        zbus::fdo::Error::Failed(message)
    }

    fn root_and_mounts(&self) -> Result<(String, Vec<crate::backend::MountEntry>), String> {
        let filesystem = self.runner.root_filesystem()?;
        let mounts = self.runner.mount_entries()?;
        Ok((filesystem, mounts))
    }

    fn snapshots_mounted(mounts: &[crate::backend::MountEntry], snapshots_dir: &Path) -> bool {
        let wanted = snapshots_dir.to_string_lossy();
        mounts.iter().any(|entry| entry.mount_point == wanted)
    }

    fn tool_version(&self, program: &Path, args: &[&str]) -> Option<String> {
        let args: Vec<String> = args.iter().map(|value| (*value).to_string()).collect();
        let output = self
            .runner
            .run(&program.to_string_lossy(), &args, &[], 10)
            .ok()?;
        if !output.success {
            return None;
        }
        let line = output
            .stdout
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if line.is_empty() { None } else { Some(line) }
    }

    fn boot_repair_status_value() -> serde_json::Value {
        json!({ "available": false, "validated_in": "M6", "reason": BOOT_REPAIR_REASON })
    }

    fn recovery_usb_status_value() -> serde_json::Value {
        json!({ "available": false, "validated_in": "M6", "reason": RECOVERY_USB_REASON })
    }

    pub fn status_json_inner(&self) -> String {
        let root_fs = self
            .runner
            .root_filesystem()
            .unwrap_or_else(|_| "unknown".to_string());
        let mounts = self.runner.mount_entries().unwrap_or_default();
        let mounted = Self::snapshots_mounted(&mounts, &self.paths.snapshots_dir);
        let state = load_state(&self.paths.state_file()).unwrap_or_default();
        let snapshot_ready = root_fs == "btrfs" && mounted;
        let restic = self.tool_version(&self.paths.restic_bin, &["version"]);
        let btrfs = self.tool_version(&self.paths.btrfs_bin, &["--version"]);
        let tar = self.tool_version(self.paths.tar_bin.as_path(), &["--version"]);
        let snapshot_support_detail = if root_fs != "btrfs" {
            format!(
                "The root filesystem is '{root_fs}', not Btrfs. Root snapshots are unavailable and no snapshot feature is faked."
            )
        } else if !mounted {
            format!(
                "The root filesystem is Btrfs, but '{}' is not a separately mounted snapshot subvolume. Mzansi refuses to snapshot the root into itself.",
                self.paths.snapshots_dir.display()
            )
        } else {
            "Btrfs root with a separately mounted snapshot directory; snapshots can be created."
                .to_string()
        };
        json!({
            "schema": 1,
            "root_filesystem": root_fs,
            "snapshots_supported": root_fs == "btrfs",
            "snapshots_dir": self.paths.snapshots_dir,
            "snapshots_dir_separately_mounted": mounted,
            "snapshot_ready": snapshot_ready,
            "snapshot_support_detail": snapshot_support_detail,
            "snapshot_count": state.snapshots.len(),
            "btrfs": { "available": btrfs.is_some(), "version": btrfs },
            "backup": {
                "engine": "restic",
                "available": restic.is_some(),
                "version": restic,
                "encrypted": true,
                "detail": "Backups use restic with a repository passphrase. The passphrase is supplied only through the child process environment and is never logged or placed in arguments."
            },
            "diagnostics": {
                "directory": self.paths.diagnostics_dir,
                "tar_available": tar.is_some(),
                "detail": "Diagnostics bundles are administrator-only and contain OS version, Mzansi service status, hardware inventory, security posture, update summary, mounts and recent boot journal lines (no /etc/shadow or credential files)."
            },
            "boot_repair": Self::boot_repair_status_value(),
            "recovery_usb": Self::recovery_usb_status_value(),
            "caveats": [SNAPSHOT_CAVEAT],
            "history_count": state.history.len()
        })
        .to_string()
    }

    pub fn snapshots_json_inner(&self) -> String {
        let state = load_state(&self.paths.state_file()).unwrap_or_default();
        let snapshots: Vec<serde_json::Value> = state
            .snapshots
            .iter()
            .map(|record| {
                json!({
                    "name": record.name,
                    "path": record.path,
                    "created_at": record.created_at,
                    "reason": record.reason,
                    "readonly": record.readonly,
                    "exists": Path::new(&record.path).exists()
                })
            })
            .collect();
        json!({ "schema": 1, "snapshots": snapshots, "caveat": SNAPSHOT_CAVEAT }).to_string()
    }

    pub fn history_json_inner(&self) -> String {
        let state = load_state(&self.paths.state_file()).unwrap_or_default();
        let history: Vec<&HistoryEntry> = state.history.iter().rev().collect();
        json!({ "schema": 1, "history": history }).to_string()
    }

    /// Create a read-only Btrfs root snapshot.
    pub fn create_snapshot_inner(&self, reason: &str, caller: &str) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).map_err(|error| {
            zbus::fdo::Error::Failed(format!("recovery state unavailable: {error}"))
        })?;
        let reason = match validate_reason(reason) {
            Ok(reason) => reason,
            Err(error) => return Err(self.fail(&mut state, "snapshot.create", caller, error)),
        };
        let (root_fs, mounts) = match self.root_and_mounts() {
            Ok(value) => value,
            Err(error) => return Err(self.fail(&mut state, "snapshot.create", caller, error)),
        };
        if root_fs != "btrfs" {
            return Err(self.fail(
                &mut state,
                "snapshot.create",
                caller,
                format!("Root snapshots require a Btrfs root filesystem; this system uses '{root_fs}'. No snapshot was created."),
            ));
        }
        if !Self::snapshots_mounted(&mounts, &self.paths.snapshots_dir) {
            return Err(self.fail(
                &mut state,
                "snapshot.create",
                caller,
                format!("Snapshot directory '{}' is not a separately mounted Btrfs subvolume; refusing to snapshot the root into itself. No snapshot was created.", self.paths.snapshots_dir.display()),
            ));
        }
        if let Err(error) = fs::create_dir_all(&self.paths.snapshots_dir) {
            return Err(self.fail(
                &mut state,
                "snapshot.create",
                caller,
                format!("Could not prepare snapshot directory: {error}"),
            ));
        }
        let base = format!("snap-{}", unix_seconds());
        let mut name = base.clone();
        let mut suffix = 2_u32;
        while state.snapshots.iter().any(|record| record.name == name)
            || self.paths.snapshots_dir.join(&name).exists()
        {
            name = format!("{base}-{suffix}");
            suffix = suffix.saturating_add(1);
        }
        let destination = self.paths.snapshots_dir.join(&name);
        let args = vec![
            "subvolume".to_string(),
            "snapshot".to_string(),
            "-r".to_string(),
            self.paths.root.to_string_lossy().into_owned(),
            destination.to_string_lossy().into_owned(),
        ];
        let output = match self
            .runner
            .run(&self.paths.btrfs_bin.to_string_lossy(), &args, &[], 600)
        {
            Ok(output) => output,
            Err(error) => {
                return Err(self.fail(
                    &mut state,
                    "snapshot.create",
                    caller,
                    format!("btrfs snapshot failed to run: {error}"),
                ));
            }
        };
        if !output.success {
            let detail = sanitize_log_tail(&format!("{} {}", output.stdout, output.stderr), 400);
            return Err(self.fail(
                &mut state,
                "snapshot.create",
                caller,
                format!(
                    "btrfs snapshot failed (exit {}): {detail}",
                    output.exit_code.unwrap_or(-1)
                ),
            ));
        }
        let record = SnapshotRecord {
            name: name.clone(),
            path: destination.to_string_lossy().into_owned(),
            created_at: now_rfc3339(),
            reason: reason.clone(),
            readonly: true,
        };
        state.snapshots.push(record.clone());
        self.record(
            &mut state,
            "snapshot.create",
            true,
            &format!("Created read-only root snapshot '{name}'"),
            caller,
        );
        serde_json::to_string(
            &json!({ "schema": 1, "snapshot": record, "caveat": SNAPSHOT_CAVEAT }),
        )
        .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    /// Delete a snapshot created by this service.
    pub fn prune_snapshot_inner(&self, name: &str, caller: &str) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).map_err(|error| {
            zbus::fdo::Error::Failed(format!("recovery state unavailable: {error}"))
        })?;
        if let Err(error) = validate_snapshot_name(name) {
            return Err(self.fail(&mut state, "snapshot.delete", caller, error));
        }
        let Some(index) = state
            .snapshots
            .iter()
            .position(|record| record.name == name)
        else {
            return Err(self.fail(
                &mut state,
                "snapshot.delete",
                caller,
                format!("Snapshot '{name}' is not known to mzansi-recd."),
            ));
        };
        let record = state.snapshots[index].clone();
        let record_path = PathBuf::from(&record.path);
        if record_path.parent() != Some(self.paths.snapshots_dir.as_path())
            || record_path.file_name().and_then(|part| part.to_str()) != Some(name)
        {
            return Err(self.fail(
                &mut state,
                "snapshot.delete",
                caller,
                "Snapshot path is outside the managed snapshot directory; refusing to delete it."
                    .to_string(),
            ));
        }
        let args = vec![
            "subvolume".to_string(),
            "delete".to_string(),
            record.path.clone(),
        ];
        let output = match self
            .runner
            .run(&self.paths.btrfs_bin.to_string_lossy(), &args, &[], 300)
        {
            Ok(output) => output,
            Err(error) => {
                return Err(self.fail(
                    &mut state,
                    "snapshot.delete",
                    caller,
                    format!("btrfs delete failed to run: {error}"),
                ));
            }
        };
        if !output.success {
            let detail = sanitize_log_tail(&format!("{} {}", output.stdout, output.stderr), 400);
            return Err(self.fail(
                &mut state,
                "snapshot.delete",
                caller,
                format!(
                    "btrfs delete failed (exit {}): {detail}",
                    output.exit_code.unwrap_or(-1)
                ),
            ));
        }
        state.snapshots.remove(index);
        self.record(
            &mut state,
            "snapshot.delete",
            true,
            &format!("Deleted root snapshot '{name}'"),
            caller,
        );
        Ok(json!({ "schema": 1, "deleted": name }).to_string())
    }

    fn restic_env(&self, passphrase: &str) -> Vec<(String, String)> {
        // Keep restic's cache inside the service state directory instead of
        // /root (which the AppArmor profile denies); the passphrase is only
        // ever passed through the child environment.
        let cache = self.paths.state_dir.join("restic-cache");
        let _ = fs::create_dir_all(&cache);
        vec![
            ("RESTIC_PASSWORD".to_string(), passphrase.to_string()),
            (
                "HOME".to_string(),
                self.paths.state_dir.to_string_lossy().into_owned(),
            ),
            (
                "XDG_CACHE_HOME".to_string(),
                cache.to_string_lossy().into_owned(),
            ),
        ]
    }

    fn ensure_repository(&self, repository: &Path, passphrase: &str) -> zbus::fdo::Result<()> {
        if let Err(error) = fs::create_dir_all(repository) {
            return Err(zbus::fdo::Error::Failed(format!(
                "Could not create backup repository directory: {error}"
            )));
        }
        if repository.join("config").exists() {
            return Ok(());
        }
        let args = vec![
            "-r".to_string(),
            repository.to_string_lossy().into_owned(),
            "init".to_string(),
        ];
        let output = self
            .runner
            .run(
                &self.paths.restic_bin.to_string_lossy(),
                &args,
                &self.restic_env(passphrase),
                120,
            )
            .map_err(|error| {
                zbus::fdo::Error::Failed(format!("restic init failed to run: {error}"))
            })?;
        if !output.success && !repository.join("config").exists() {
            let detail = redact(
                &sanitize_log_tail(&format!("{} {}", output.stdout, output.stderr), 400),
                passphrase,
            );
            return Err(zbus::fdo::Error::Failed(format!(
                "restic repository initialisation failed (exit {}): {detail}",
                output.exit_code.unwrap_or(-1)
            )));
        }
        Ok(())
    }

    fn parse_snapshot_id(stdout: &str) -> String {
        let mut id = "latest".to_string();
        for line in stdout.lines() {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
                if let Some(found) = value.get("snapshot_id").and_then(|item| item.as_str()) {
                    if !found.is_empty() {
                        id = found.to_string();
                    }
                }
            }
        }
        id
    }

    fn source_contains_repository(sources: &[PathBuf], repository: &Path) -> bool {
        let repo_canonical =
            fs::canonicalize(repository).unwrap_or_else(|_| repository.to_path_buf());
        sources.iter().any(|source| {
            let source_canonical = fs::canonicalize(source).unwrap_or_else(|_| source.clone());
            repo_canonical == source_canonical || repo_canonical.starts_with(&source_canonical)
        })
    }

    /// Create an encrypted restic backup of selected paths.
    pub fn create_backup_inner(
        &self,
        paths_json: &str,
        repository: &str,
        passphrase: &str,
        caller: &str,
    ) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).map_err(|error| {
            zbus::fdo::Error::Failed(format!("recovery state unavailable: {error}"))
        })?;
        if let Err(error) = validate_passphrase(passphrase) {
            return Err(self.fail(&mut state, "backup", caller, error));
        }
        let repository = match validate_repository(repository) {
            Ok(path) => path,
            Err(error) => return Err(self.fail(&mut state, "backup", caller, error)),
        };
        let raw_paths: Vec<String> = match serde_json::from_str(paths_json) {
            Ok(paths) => paths,
            Err(error) => {
                return Err(self.fail(
                    &mut state,
                    "backup",
                    caller,
                    format!("Backup paths must be a JSON array of absolute paths: {error}"),
                ));
            }
        };
        let sources = match validate_backup_paths(&raw_paths) {
            Ok(paths) => paths,
            Err(error) => return Err(self.fail(&mut state, "backup", caller, error)),
        };
        if Self::source_contains_repository(&sources, &repository) {
            return Err(self.fail(&mut state, "backup", caller, "The backup repository must not be inside a backed-up path (it would try to back up itself).".to_string()));
        }
        if self
            .tool_version(&self.paths.restic_bin, &["version"])
            .is_none()
        {
            return Err(self.fail(&mut state, "backup", caller, "restic is not installed; encrypted backups are unavailable. Install the restic package.".to_string()));
        }
        if let Err(error) = self.ensure_repository(&repository, passphrase) {
            let message = error.to_string();
            return Err(self.fail(&mut state, "backup", caller, message));
        }
        let mut args = vec![
            "-r".to_string(),
            repository.to_string_lossy().into_owned(),
            "--json".to_string(),
            "backup".to_string(),
            "--host".to_string(),
            "mzansi".to_string(),
            "--tag".to_string(),
            "mzansi".to_string(),
        ];
        args.extend(
            sources
                .iter()
                .map(|path| path.to_string_lossy().into_owned()),
        );
        let output = match self.runner.run(
            &self.paths.restic_bin.to_string_lossy(),
            &args,
            &self.restic_env(passphrase),
            3600,
        ) {
            Ok(output) => output,
            Err(error) => {
                return Err(self.fail(&mut state, "backup", caller, redact(&error, passphrase)));
            }
        };
        if !output.success {
            let detail = redact(
                &sanitize_log_tail(&format!("{} {}", output.stdout, output.stderr), 500),
                passphrase,
            );
            return Err(self.fail(
                &mut state,
                "backup",
                caller,
                format!(
                    "restic backup failed (exit {}): {detail}",
                    output.exit_code.unwrap_or(-1)
                ),
            ));
        }
        let snapshot_id = Self::parse_snapshot_id(&output.stdout);
        let summary = format!(
            "Encrypted restic backup created in {}",
            repository.display()
        );
        self.record(&mut state, "backup", true, &summary, caller);
        Ok(json!({
            "schema": 1,
            "repository": repository,
            "snapshot_id": snapshot_id,
            "paths": sources,
            "summary": summary
        })
        .to_string())
    }

    /// Restore the latest snapshot from an encrypted restic repository into a directory.
    pub fn restore_backup_inner(
        &self,
        repository: &str,
        target: &str,
        passphrase: &str,
        caller: &str,
    ) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).map_err(|error| {
            zbus::fdo::Error::Failed(format!("recovery state unavailable: {error}"))
        })?;
        if let Err(error) = validate_passphrase(passphrase) {
            return Err(self.fail(&mut state, "restore", caller, error));
        }
        let repository = match validate_repository(repository) {
            Ok(path) => path,
            Err(error) => return Err(self.fail(&mut state, "restore", caller, error)),
        };
        let target = match validate_restore_target(target) {
            Ok(path) => path,
            Err(error) => return Err(self.fail(&mut state, "restore", caller, error)),
        };
        if !repository.join("config").exists() {
            return Err(self.fail(
                &mut state,
                "restore",
                caller,
                format!(
                    "Backup repository '{}' does not exist or is not initialised.",
                    repository.display()
                ),
            ));
        }
        if self
            .tool_version(&self.paths.restic_bin, &["version"])
            .is_none()
        {
            return Err(self.fail(
                &mut state,
                "restore",
                caller,
                "restic is not installed; encrypted restore is unavailable.".to_string(),
            ));
        }
        if let Err(error) = fs::create_dir_all(&target) {
            return Err(self.fail(
                &mut state,
                "restore",
                caller,
                format!("Could not create restore target directory: {error}"),
            ));
        }
        let args = vec![
            "-r".to_string(),
            repository.to_string_lossy().into_owned(),
            "restore".to_string(),
            "latest".to_string(),
            "--target".to_string(),
            target.to_string_lossy().into_owned(),
        ];
        let output = match self.runner.run(
            &self.paths.restic_bin.to_string_lossy(),
            &args,
            &self.restic_env(passphrase),
            3600,
        ) {
            Ok(output) => output,
            Err(error) => {
                return Err(self.fail(&mut state, "restore", caller, redact(&error, passphrase)));
            }
        };
        if !output.success {
            let detail = redact(
                &sanitize_log_tail(&format!("{} {}", output.stdout, output.stderr), 500),
                passphrase,
            );
            return Err(self.fail(
                &mut state,
                "restore",
                caller,
                format!(
                    "restic restore failed (exit {}): {detail}",
                    output.exit_code.unwrap_or(-1)
                ),
            ));
        }
        let summary = format!(
            "Restored latest backup from {} into {}",
            repository.display(),
            target.display()
        );
        self.record(&mut state, "restore", true, &summary, caller);
        Ok(
            json!({ "schema": 1, "repository": repository, "target": target, "summary": summary })
                .to_string(),
        )
    }

    fn write_command_output(
        &self,
        work: &Path,
        label: &str,
        program: &Path,
        args: &[&str],
    ) -> serde_json::Value {
        let args: Vec<String> = args.iter().map(|value| (*value).to_string()).collect();
        match self.runner.run(&program.to_string_lossy(), &args, &[], 30) {
            Ok(output) => {
                let body = format!(
                    "$ {} {}\nexit={}\n--- stdout ---\n{}\n--- stderr ---\n{}\n",
                    program.display(),
                    args.join(" "),
                    output.exit_code.unwrap_or(-1),
                    sanitize_log_tail(&output.stdout, 200_000),
                    sanitize_log_tail(&output.stderr, 20_000)
                );
                let file = format!("{label}.txt");
                let _ = fs::write(work.join(&file), body);
                json!({ "file": file, "ok": output.success })
            }
            Err(error) => {
                let file = format!("{label}.txt");
                let _ = fs::write(
                    work.join(&file),
                    format!("command could not run: {error}\n"),
                );
                json!({ "file": file, "ok": false, "error": error })
            }
        }
    }

    /// Create an administrator diagnostics bundle.
    pub fn create_diagnostics_inner(&self, caller: &str) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).map_err(|error| {
            zbus::fdo::Error::Failed(format!("recovery state unavailable: {error}"))
        })?;
        if self
            .tool_version(self.paths.tar_bin.as_path(), &["--version"])
            .is_none()
        {
            return Err(self.fail(
                &mut state,
                "diagnostics",
                caller,
                "tar is not installed; diagnostics bundles are unavailable.".to_string(),
            ));
        }
        if let Err(error) = fs::create_dir_all(&self.paths.diagnostics_dir) {
            return Err(self.fail(
                &mut state,
                "diagnostics",
                caller,
                format!("Could not create diagnostics directory: {error}"),
            ));
        }
        let stamp = unix_seconds();
        let work = self
            .paths
            .diagnostics_dir
            .join(format!("diagnostics-{stamp}-work"));
        let mut output = self
            .paths
            .diagnostics_dir
            .join(format!("diagnostics-{stamp}.tar.gz"));
        let mut suffix = 2_u32;
        while output.exists() {
            output = self
                .paths
                .diagnostics_dir
                .join(format!("diagnostics-{stamp}-{suffix}.tar.gz"));
            suffix = suffix.saturating_add(1);
        }
        if let Err(error) = fs::create_dir_all(&work) {
            return Err(self.fail(
                &mut state,
                "diagnostics",
                caller,
                format!("Could not create diagnostics work directory: {error}"),
            ));
        }
        let mut contents = Vec::new();
        if let Ok(os_release) = fs::read_to_string("/etc/os-release") {
            let _ = fs::write(work.join("os-release.txt"), os_release);
            contents.push(json!({ "file": "os-release.txt", "ok": true }));
        }
        if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
            let _ = fs::write(work.join("mounts.txt"), mounts);
            contents.push(json!({ "file": "mounts.txt", "ok": true }));
        }
        contents.push(self.write_command_output(
            &work,
            "health",
            &self.paths.mzansi_bin,
            &["health"],
        ));
        contents.push(self.write_command_output(
            &work,
            "hardware-inventory",
            &self.paths.mzansi_bin,
            &["hardware", "inventory", "--json"],
        ));
        contents.push(self.write_command_output(
            &work,
            "security-status",
            &self.paths.mzansi_bin,
            &["security", "status", "--json"],
        ));
        contents.push(self.write_command_output(
            &work,
            "updates",
            &self.paths.mzansi_bin,
            &["packages", "updates", "--json"],
        ));
        contents.push(self.write_command_output(
            &work,
            "journal-boot",
            &self.paths.journalctl_bin,
            &["-b", "--no-pager", "-n", "500"],
        ));
        let tar_args = vec![
            "-czf".to_string(),
            output.to_string_lossy().into_owned(),
            "-C".to_string(),
            work.to_string_lossy().into_owned(),
            ".".to_string(),
        ];
        let tar_result =
            self.runner
                .run(&self.paths.tar_bin.to_string_lossy(), &tar_args, &[], 180);
        let _ = fs::remove_dir_all(&work);
        match tar_result {
            Ok(result) if result.success && output.exists() => {}
            Ok(result) => {
                let detail =
                    sanitize_log_tail(&format!("{} {}", result.stdout, result.stderr), 400);
                let _ = fs::remove_file(&output);
                return Err(self.fail(
                    &mut state,
                    "diagnostics",
                    caller,
                    format!(
                        "Diagnostics archive creation failed (exit {}): {detail}",
                        result.exit_code.unwrap_or(-1)
                    ),
                ));
            }
            Err(error) => {
                let _ = fs::remove_file(&output);
                return Err(self.fail(
                    &mut state,
                    "diagnostics",
                    caller,
                    format!("Diagnostics archive creation failed: {error}"),
                ));
            }
        }
        let _ = fs::set_permissions(&output, fs::Permissions::from_mode(0o600));
        let size_bytes = fs::metadata(&output)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let summary = format!("Diagnostics bundle created at {}", output.display());
        self.record(&mut state, "diagnostics", true, &summary, caller);
        Ok(json!({
            "schema": 1,
            "path": output,
            "size_bytes": size_bytes,
            "generated_at": now_rfc3339(),
            "contents": contents,
            "note": "The bundle is administrator-only, contains no /etc/shadow or credential files, and should be reviewed before sharing."
        })
        .to_string())
    }

    /// Boot repair is not enabled until M6 validation.
    pub fn repair_boot_inner(&self, caller: &str) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).unwrap_or_default();
        Err(self.fail(
            &mut state,
            "boot.repair",
            caller,
            BOOT_REPAIR_REASON.to_string(),
        ))
    }

    /// Recovery USB creation is not enabled until M6 validation.
    pub fn create_recovery_usb_inner(
        &self,
        device: &str,
        caller: &str,
    ) -> zbus::fdo::Result<String> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("recovery lock poisoned".to_string()))?;
        let mut state = load_state(&self.paths.state_file()).unwrap_or_default();
        let _ = device;
        Err(self.fail(
            &mut state,
            "recovery_usb",
            caller,
            RECOVERY_USB_REASON.to_string(),
        ))
    }
}

#[zbus::interface(name = "os.mzansi.Recovery1")]
impl RecoveryService {
    /// Health payload (`a{sv}`).
    async fn health(&self) -> HashMap<String, OwnedValue> {
        let root_fs = self
            .runner
            .root_filesystem()
            .unwrap_or_else(|_| "unknown".to_string());
        let state = load_state(&self.paths.state_file()).unwrap_or_default();
        let mut map = health_map(
            "mzansi-recd",
            env!("CARGO_PKG_VERSION"),
            "ok",
            self.started.elapsed().as_secs(),
            "btrfs+restic+systemd",
            &format!("root={root_fs}, {} snapshot(s)", state.snapshots.len()),
        );
        map.insert(
            "snapshots".to_string(),
            owned(Value::from(
                u32::try_from(state.snapshots.len()).unwrap_or(u32::MAX),
            )),
        );
        map
    }

    /// Recovery capability status and honest caveats (JSON).
    async fn status(&self) -> String {
        self.status_json_inner()
    }

    /// Known root snapshots (JSON).
    async fn snapshots(&self) -> String {
        self.snapshots_json_inner()
    }

    /// Recent recovery operations (JSON, newest first; no passphrases).
    async fn history(&self) -> String {
        self.history_json_inner()
    }

    /// Create a read-only Btrfs root snapshot.
    async fn create_snapshot(
        &self,
        #[zbus(header)] header: Header<'_>,
        reason: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_SNAPSHOT_CREATE)?;
        tracing::info!(caller = %sender, "recovery snapshot requested");
        self.create_snapshot_inner(reason, &sender)
    }

    /// Delete a snapshot created by this service.
    async fn prune_snapshot(
        &self,
        #[zbus(header)] header: Header<'_>,
        name: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_SNAPSHOT_DELETE)?;
        self.prune_snapshot_inner(name, &sender)
    }

    /// Create an encrypted restic backup (`paths_json` is a JSON array of paths).
    async fn create_backup(
        &self,
        #[zbus(header)] header: Header<'_>,
        paths_json: &str,
        repository: &str,
        passphrase: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_BACKUP)?;
        self.create_backup_inner(paths_json, repository, passphrase, &sender)
    }

    /// Restore the latest restic snapshot into `target`.
    async fn restore_backup(
        &self,
        #[zbus(header)] header: Header<'_>,
        repository: &str,
        target: &str,
        passphrase: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_RESTORE)?;
        self.restore_backup_inner(repository, target, passphrase, &sender)
    }

    /// Create an administrator diagnostics bundle.
    async fn create_diagnostics(
        &self,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_DIAGNOSTICS)?;
        self.create_diagnostics_inner(&sender)
    }

    /// Boot-repair capability status (not enabled until M6 validation).
    async fn boot_repair_status(&self) -> String {
        RecServiceJson::boot_repair()
    }

    /// Recovery-USB capability status (not enabled until M6 validation).
    async fn recovery_usb_status(&self) -> String {
        RecServiceJson::recovery_usb()
    }

    /// Boot repair (typed and polkit-protected; disabled until M6 validation).
    async fn repair_boot(&self, #[zbus(header)] header: Header<'_>) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_BOOT_REPAIR)?;
        self.repair_boot_inner(&sender)
    }

    /// Recovery USB creation (typed and polkit-protected; disabled until M6 validation).
    async fn create_recovery_usb(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_RECOVERY_USB)?;
        self.create_recovery_usb_inner(device, &sender)
    }
}

struct RecServiceJson;

impl RecServiceJson {
    fn boot_repair() -> String {
        json!({ "schema": 1, "boot_repair": RecoveryService::boot_repair_status_value() })
            .to_string()
    }

    fn recovery_usb() -> String {
        json!({ "schema": 1, "recovery_usb": RecoveryService::recovery_usb_status_value() })
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{CommandOutput, MountEntry, SystemRunner};
    use std::sync::Mutex;

    #[derive(Default)]
    #[allow(clippy::type_complexity)]
    struct FakeRunner {
        root_fs: String,
        mounts: Vec<MountEntry>,
        calls: Mutex<Vec<(String, Vec<String>, Vec<(String, String)>)>>,
    }

    impl FakeRunner {
        fn btrfs(snapshots_dir: &Path) -> Self {
            Self {
                root_fs: "btrfs".to_string(),
                mounts: vec![
                    MountEntry {
                        mount_point: "/".to_string(),
                        fstype: "btrfs".to_string(),
                    },
                    MountEntry {
                        mount_point: snapshots_dir.to_string_lossy().into_owned(),
                        fstype: "btrfs".to_string(),
                    },
                ],
                calls: Mutex::new(Vec::new()),
            }
        }

        fn ext4() -> Self {
            Self {
                root_fs: "ext4".to_string(),
                mounts: vec![MountEntry {
                    mount_point: "/".to_string(),
                    fstype: "ext4".to_string(),
                }],
                calls: Mutex::new(Vec::new()),
            }
        }

        fn ok(stdout: &str) -> CommandOutput {
            CommandOutput {
                success: true,
                exit_code: Some(0),
                stdout: stdout.to_string(),
                stderr: String::new(),
            }
        }
    }

    impl SystemRunner for FakeRunner {
        fn run(
            &self,
            program: &str,
            args: &[String],
            envs: &[(String, String)],
            _timeout_secs: u64,
        ) -> Result<CommandOutput, String> {
            self.calls
                .lock()
                .unwrap()
                .push((program.to_string(), args.to_vec(), envs.to_vec()));
            let name = Path::new(program)
                .file_name()
                .and_then(|part| part.to_str())
                .unwrap_or("");
            let joined = args.join(" ");
            if name == "restic" {
                if joined.contains("version") {
                    return Ok(Self::ok("restic 0.18.1\n"));
                }
                if joined.contains(" init") || args.iter().any(|arg| arg == "init") {
                    if let Some(repo) = args.get(1) {
                        let _ = fs::create_dir_all(repo);
                        let _ = fs::write(Path::new(repo).join("config"), b"fake restic config");
                    }
                    return Ok(Self::ok("created restic repository\n"));
                }
                if args.iter().any(|arg| arg == "backup") {
                    return Ok(Self::ok(
                        "{\"message_type\":\"summary\",\"snapshot_id\":\"abc123def456\"}\n",
                    ));
                }
                if args.iter().any(|arg| arg == "restore") {
                    if let Some(index) = args.iter().position(|arg| arg == "--target") {
                        if let Some(target) = args.get(index + 1) {
                            let _ = fs::write(Path::new(target).join("restored.txt"), b"restored");
                        }
                    }
                    return Ok(Self::ok("restored\n"));
                }
            }
            if name == "btrfs" {
                if args.iter().any(|arg| arg == "--version") {
                    return Ok(Self::ok("btrfs-progs v6.17\n"));
                }
                return Ok(Self::ok("ok\n"));
            }
            if name == "tar" {
                if args.iter().any(|arg| arg == "--version") {
                    return Ok(Self::ok("tar 1.35\n"));
                }
                if let Some(index) = args.iter().position(|arg| arg == "-czf") {
                    if let Some(path) = args.get(index + 1) {
                        let _ = fs::write(path, b"fake-tar-bundle");
                    }
                }
                return Ok(Self::ok(""));
            }
            Ok(Self::ok("sample output\n"))
        }

        fn root_filesystem(&self) -> Result<String, String> {
            Ok(self.root_fs.clone())
        }

        fn mount_entries(&self) -> Result<Vec<MountEntry>, String> {
            Ok(self.mounts.clone())
        }
    }

    fn temp_paths(label: &str) -> (RecoveryPaths, PathBuf) {
        let base = std::env::temp_dir().join(format!("mzansi-recd-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let source = base.join("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("data.txt"), b"recovery round trip test data\n").unwrap();
        let paths = RecoveryPaths {
            snapshots_dir: base.join("snapshots"),
            state_dir: base.join("state"),
            diagnostics_dir: base.join("diagnostics"),
            root: Path::new("/").to_path_buf(),
            btrfs_bin: PathBuf::from("/usr/bin/btrfs"),
            restic_bin: PathBuf::from("/usr/bin/restic"),
            tar_bin: PathBuf::from("/usr/bin/tar"),
            mzansi_bin: PathBuf::from("/usr/bin/mzansi"),
            journalctl_bin: PathBuf::from("/usr/bin/journalctl"),
        };
        (paths, source)
    }

    #[test]
    fn status_on_ext4_is_honest_and_snapshot_is_refused() {
        let (paths, _) = temp_paths("ext4");
        let runner = Arc::new(FakeRunner::ext4());
        let service = RecoveryService::with_runner(paths.clone(), runner);
        let status: serde_json::Value = serde_json::from_str(&service.status_json_inner()).unwrap();
        assert_eq!(status["root_filesystem"], "ext4");
        assert_eq!(status["snapshots_supported"], false);
        assert_eq!(status["snapshot_ready"], false);
        assert_eq!(status["backup"]["engine"], "restic");
        assert_eq!(status["backup"]["available"], true);
        assert_eq!(status["boot_repair"]["available"], false);
        assert_eq!(status["recovery_usb"]["available"], false);
        assert_eq!(status["caveats"].as_array().unwrap().len(), 1);
        let error = service
            .create_snapshot_inner("test", "test-caller")
            .expect_err("ext4 snapshot must fail");
        assert!(error.to_string().contains("Btrfs"), "{error}");
        let history = load_state(&paths.state_file()).unwrap().history;
        assert_eq!(history.len(), 1);
        assert!(!history[0].success);
        assert_eq!(history[0].action, "snapshot.create");
        let _ = fs::remove_dir_all(paths.state_dir.parent().unwrap());
    }

    #[test]
    fn snapshot_create_list_and_prune_round_trip() {
        let (paths, _) = temp_paths("btrfs");
        fs::create_dir_all(&paths.snapshots_dir).unwrap();
        let runner = Arc::new(FakeRunner::btrfs(&paths.snapshots_dir));
        let service = RecoveryService::with_runner(paths.clone(), runner.clone());
        let status: serde_json::Value = serde_json::from_str(&service.status_json_inner()).unwrap();
        assert_eq!(status["snapshot_ready"], true);
        let created: serde_json::Value = serde_json::from_str(
            &service
                .create_snapshot_inner("  before update  ", "tester")
                .unwrap(),
        )
        .unwrap();
        let name = created["snapshot"]["name"].as_str().unwrap().to_string();
        assert!(name.starts_with("snap-"));
        assert_eq!(created["snapshot"]["reason"], "before update");
        assert_eq!(created["snapshot"]["readonly"], true);
        let listed: serde_json::Value =
            serde_json::from_str(&service.snapshots_json_inner()).unwrap();
        assert_eq!(listed["snapshots"].as_array().unwrap().len(), 1);
        assert_eq!(listed["snapshots"][0]["name"], name);
        let calls = runner.calls.lock().unwrap().clone();
        let snapshot_call = calls
            .iter()
            .find(|(_, args, _)| args.iter().any(|arg| arg == "snapshot"))
            .expect("btrfs snapshot call");
        assert_eq!(snapshot_call.0, "/usr/bin/btrfs");
        assert_eq!(&snapshot_call.1[..4], &["subvolume", "snapshot", "-r", "/"]);
        assert_eq!(
            snapshot_call.1[4],
            paths.snapshots_dir.join(&name).to_string_lossy()
        );
        // A bogus name and an unknown name are refused.
        assert!(service.prune_snapshot_inner("../evil", "tester").is_err());
        assert!(service.prune_snapshot_inner("missing", "tester").is_err());
        let pruned: serde_json::Value =
            serde_json::from_str(&service.prune_snapshot_inner(&name, "tester").unwrap()).unwrap();
        assert_eq!(pruned["deleted"], name);
        let listed: serde_json::Value =
            serde_json::from_str(&service.snapshots_json_inner()).unwrap();
        assert_eq!(listed["snapshots"].as_array().unwrap().len(), 0);
        let history: Vec<HistoryEntry> = load_state(&paths.state_file()).unwrap().history;
        assert!(
            history
                .iter()
                .any(|entry| entry.action == "snapshot.create" && entry.success)
        );
        assert!(
            history
                .iter()
                .any(|entry| entry.action == "snapshot.delete" && entry.success)
        );
        assert!(!history.iter().any(|entry| entry.success
            && entry.action == "snapshot.delete"
            && entry.summary.contains("missing")));
        let _ = fs::remove_dir_all(paths.state_dir.parent().unwrap());
    }

    #[test]
    fn backup_and_restore_round_trip_without_passphrase_leak() {
        let (paths, source) = temp_paths("backup");
        let runner = Arc::new(FakeRunner::ext4());
        let service = RecoveryService::with_runner(paths.clone(), runner.clone());
        let repository = source.parent().unwrap().join("backup-repo");
        let repo_string = repository.to_string_lossy().into_owned();
        let passphrase = "s3cret-backup-passphrase";
        let paths_json = json!([source.to_string_lossy()]).to_string();
        // Repository inside a backed-up path is refused.
        let inside = json!([source.to_string_lossy()]).to_string();
        let inner_repo = source.join("repo");
        assert!(
            service
                .create_backup_inner(&inside, &inner_repo.to_string_lossy(), passphrase, "tester")
                .is_err()
        );
        // Empty passphrase refused.
        assert!(
            service
                .create_backup_inner(&paths_json, &repo_string, "", "tester")
                .is_err()
        );
        let backup: serde_json::Value = serde_json::from_str(
            &service
                .create_backup_inner(&paths_json, &repo_string, passphrase, "tester")
                .unwrap(),
        )
        .unwrap();
        assert_eq!(backup["snapshot_id"], "abc123def456");
        assert!(repository.join("config").is_file());
        let target = source.parent().unwrap().join("restore-target");
        let restored: serde_json::Value = serde_json::from_str(
            &service
                .restore_backup_inner(
                    &repo_string,
                    &target.to_string_lossy(),
                    passphrase,
                    "tester",
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(restored["target"], target.to_string_lossy().as_ref());
        assert!(target.join("restored.txt").is_file());
        // The passphrase must never appear in argv or history summaries.
        let calls = runner.calls.lock().unwrap().clone();
        assert!(calls.iter().any(|(_, args, envs)| {
            args.iter().any(|arg| arg == "backup")
                && envs
                    .iter()
                    .any(|(key, value)| key == "RESTIC_PASSWORD" && value == passphrase)
        }));
        assert!(
            !calls
                .iter()
                .any(|(_, args, _)| args.iter().any(|arg| arg.contains(passphrase)))
        );
        let state = load_state(&paths.state_file()).unwrap();
        assert!(
            !serde_json::to_string(&state.history)
                .unwrap()
                .contains(passphrase)
        );
        assert!(
            state
                .history
                .iter()
                .any(|entry| entry.action == "backup" && entry.success)
        );
        assert!(
            state
                .history
                .iter()
                .any(|entry| entry.action == "restore" && entry.success)
        );
        // Missing repository is refused for restore.
        let missing = source
            .parent()
            .unwrap()
            .join("missing-repo")
            .to_string_lossy()
            .into_owned();
        assert!(
            service
                .restore_backup_inner(&missing, &target.to_string_lossy(), passphrase, "tester")
                .is_err()
        );
        let _ = fs::remove_dir_all(paths.state_dir.parent().unwrap());
    }

    #[test]
    fn diagnostics_bundle_and_disabled_boot_repair_hooks() {
        let (paths, _) = temp_paths("diag");
        let runner = Arc::new(FakeRunner::ext4());
        let service = RecoveryService::with_runner(paths.clone(), runner);
        let bundle: serde_json::Value =
            serde_json::from_str(&service.create_diagnostics_inner("tester").unwrap()).unwrap();
        let path = PathBuf::from(bundle["path"].as_str().unwrap());
        assert!(path.is_file());
        assert!(bundle["contents"].as_array().unwrap().len() >= 4);
        assert!(bundle["note"].as_str().unwrap().contains("no /etc/shadow"));
        let boot_error = service
            .repair_boot_inner("tester")
            .expect_err("M6 hook must stay disabled");
        assert!(boot_error.to_string().contains("M6"));
        let usb_error = service
            .create_recovery_usb_inner("/dev/sdz", "tester")
            .expect_err("M6 hook must stay disabled");
        assert!(usb_error.to_string().contains("M6"));
        let history = load_state(&paths.state_file()).unwrap().history;
        assert!(
            history
                .iter()
                .any(|entry| entry.action == "diagnostics" && entry.success)
        );
        assert!(
            history
                .iter()
                .any(|entry| entry.action == "boot.repair" && !entry.success)
        );
        assert!(
            history
                .iter()
                .any(|entry| entry.action == "recovery_usb" && !entry.success)
        );
        let _ = fs::remove_dir_all(paths.state_dir.parent().unwrap());
    }
}
