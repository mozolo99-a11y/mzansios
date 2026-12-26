//! Low-level recovery helpers: bounded command execution, mount parsing,
//! state persistence and validation. No shell is ever used.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Result of a controlled child process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// Whether the process exited successfully.
    pub success: bool,
    /// Exit code when available.
    pub exit_code: Option<i32>,
    /// Captured standard output (UTF-8 lossy).
    pub stdout: String,
    /// Captured standard error (UTF-8 lossy).
    pub stderr: String,
}

/// Injectable system interface used by the real service and tests.
pub trait SystemRunner: Send + Sync {
    /// Run a program with explicit arguments and environment overrides.
    fn run(
        &self,
        program: &str,
        args: &[String],
        envs: &[(String, String)],
        timeout_secs: u64,
    ) -> Result<CommandOutput, String>;
    /// Filesystem type mounted at `/` (for example `btrfs`, `ext4`, `overlay`).
    fn root_filesystem(&self) -> Result<String, String>;
    /// All mounted filesystems from `/proc/mounts`.
    fn mount_entries(&self) -> Result<Vec<MountEntry>, String>;
}

/// One mounted filesystem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountEntry {
    /// Mount point path.
    pub mount_point: String,
    /// Filesystem type.
    pub fstype: String,
}

/// Real command runner with a timeout and concurrently drained pipes.
#[derive(Debug, Default)]
pub struct RealRunner;

impl SystemRunner for RealRunner {
    fn run(
        &self,
        program: &str,
        args: &[String],
        envs: &[(String, String)],
        timeout_secs: u64,
    ) -> Result<CommandOutput, String> {
        let mut child = Command::new(program)
            .args(args)
            .envs(
                envs.iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("could not start {program}: {error}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "stdout pipe unavailable".to_string())?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "stderr pipe unavailable".to_string())?;
        let out_handle = std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut stdout = stdout;
            let _ = stdout.read_to_end(&mut buffer);
            buffer
        });
        let err_handle = std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut stderr = stderr;
            let _ = stderr.read_to_end(&mut buffer);
            buffer
        });
        let started = Instant::now();
        let limit = Duration::from_secs(timeout_secs.max(1));
        let mut timed_out = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {
                    if started.elapsed() >= limit {
                        let _ = child.kill();
                        let _ = child.wait();
                        timed_out = true;
                        break None;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(error) => return Err(format!("could not wait for {program}: {error}")),
            }
        };
        let stdout = out_handle.join().unwrap_or_default();
        let stderr = err_handle.join().unwrap_or_default();
        if timed_out {
            return Err(format!("{program} timed out after {timeout_secs}s"));
        }
        let status = status.expect("status is present when not timed out");
        Ok(CommandOutput {
            success: status.success(),
            exit_code: status.code(),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
        })
    }

    fn root_filesystem(&self) -> Result<String, String> {
        let text = fs::read_to_string("/proc/mounts")
            .map_err(|error| format!("could not read /proc/mounts: {error}"))?;
        root_filesystem_from_mounts(&text)
            .ok_or_else(|| "root filesystem entry was not found in /proc/mounts".to_string())
    }

    fn mount_entries(&self) -> Result<Vec<MountEntry>, String> {
        let text = fs::read_to_string("/proc/mounts")
            .map_err(|error| format!("could not read /proc/mounts: {error}"))?;
        Ok(parse_mounts(&text))
    }
}

fn decode_mount_path(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\\' {
            let digits: String = chars.by_ref().take(3).collect();
            if digits.len() == 3 {
                if let Ok(byte) = u8::from_str_radix(&digits, 8) {
                    output.push(char::from(byte));
                    continue;
                }
            }
            output.push('\\');
            output.push_str(&digits);
        } else {
            output.push(character);
        }
    }
    output
}

/// Parse `/proc/mounts` style lines into mount entries.
pub fn parse_mounts(contents: &str) -> Vec<MountEntry> {
    let mut entries = Vec::new();
    for line in contents.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 3 {
            entries.push(MountEntry {
                mount_point: decode_mount_path(fields[1]),
                fstype: fields[2].to_string(),
            });
        }
    }
    entries
}

/// Return the filesystem type mounted at `/` from `/proc/mounts` contents.
pub fn root_filesystem_from_mounts(contents: &str) -> Option<String> {
    parse_mounts(contents)
        .into_iter()
        .find(|entry| entry.mount_point == "/")
        .map(|entry| entry.fstype)
}

/// Paths used by the recovery service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPaths {
    /// Directory holding created root snapshots (mounted Btrfs `@snapshots` on installed systems).
    pub snapshots_dir: PathBuf,
    /// Service state directory (`/var/lib/mzansi/recd`).
    pub state_dir: PathBuf,
    /// Diagnostics bundles directory.
    pub diagnostics_dir: PathBuf,
    /// Source root prefix used to look up `/proc/mounts` style information in tests.
    pub root: PathBuf,
    /// `btrfs` binary.
    pub btrfs_bin: PathBuf,
    /// `restic` binary.
    pub restic_bin: PathBuf,
    /// `tar` binary.
    pub tar_bin: PathBuf,
    /// `mzansi` CLI binary used for diagnostics snapshots.
    pub mzansi_bin: PathBuf,
    /// `journalctl` binary.
    pub journalctl_bin: PathBuf,
}

impl RecoveryPaths {
    /// System paths for the installed service.
    pub fn system_default() -> Self {
        Self {
            snapshots_dir: PathBuf::from("/var/lib/mzansi/snapshots"),
            state_dir: PathBuf::from("/var/lib/mzansi/recd"),
            diagnostics_dir: PathBuf::from("/var/lib/mzansi/recd/diagnostics"),
            root: PathBuf::from("/"),
            btrfs_bin: PathBuf::from("/usr/bin/btrfs"),
            restic_bin: PathBuf::from("/usr/bin/restic"),
            tar_bin: PathBuf::from("/usr/bin/tar"),
            mzansi_bin: PathBuf::from("/usr/bin/mzansi"),
            journalctl_bin: PathBuf::from("/usr/bin/journalctl"),
        }
    }

    /// Path to the persisted state file.
    pub fn state_file(&self) -> PathBuf {
        self.state_dir.join("recovery-state.json")
    }
}

/// One root snapshot known to the service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotRecord {
    /// Snapshot name.
    pub name: String,
    /// Absolute path of the read-only snapshot subvolume.
    pub path: String,
    /// Creation timestamp (RFC 3339).
    pub created_at: String,
    /// Reason entered by the caller.
    pub reason: String,
    /// Read-only flag (always true for service-created snapshots).
    pub readonly: bool,
}

/// One recovery operation log entry (never contains passphrases).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Timestamp (RFC 3339).
    pub at: String,
    /// Action identifier (for example `snapshot.create`, `backup`, `diagnostics`).
    pub action: String,
    /// Whether the operation succeeded.
    pub success: bool,
    /// Short sanitised summary.
    pub summary: String,
    /// D-Bus sender of the request.
    pub caller: String,
}

/// Persisted service state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryState {
    /// Schema version.
    pub schema: u32,
    /// Created snapshots.
    #[serde(default)]
    pub snapshots: Vec<SnapshotRecord>,
    /// Recent operations.
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
}

impl Default for RecoveryState {
    fn default() -> Self {
        Self {
            schema: 1,
            snapshots: Vec::new(),
            history: Vec::new(),
        }
    }
}

/// Load state from disk; a missing state file is an empty state, a malformed
/// file is reported as an error rather than silently discarded.
pub fn load_state(path: &Path) -> Result<RecoveryState, String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let state: RecoveryState = serde_json::from_str(&text)
                .map_err(|error| format!("recovery state is malformed: {error}"))?;
            if state.schema != 1 {
                return Err(format!(
                    "unsupported recovery state schema {}",
                    state.schema
                ));
            }
            Ok(state)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(RecoveryState::default()),
        Err(error) => Err(format!("recovery state could not be read: {error}")),
    }
}

/// Persist state atomically (best effort permissions 0600).
pub fn save_state(path: &Path, state: &RecoveryState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("could not create state directory: {error}"))?;
    }
    let data = serde_json::to_vec_pretty(state)
        .map_err(|error| format!("could not serialise recovery state: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, data)
        .map_err(|error| format!("could not write recovery state: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&temporary, path)
        .map_err(|error| format!("could not replace recovery state: {error}"))
}

/// Validate a snapshot name.
pub fn validate_snapshot_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 64
        || name.starts_with('.')
        || name.starts_with('-')
        || name.chars().any(|character| {
            !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
        })
    {
        return Err("snapshot name must be 1..=64 characters of [A-Za-z0-9._-] and must not start with '.' or '-'".to_string());
    }
    if name.contains("..") {
        return Err("snapshot name must not contain '..'".to_string());
    }
    Ok(())
}

/// Validate a free-text reason.
pub fn validate_reason(reason: &str) -> Result<String, String> {
    if reason.len() > 160 || reason.chars().any(char::is_control) {
        return Err("reason must be at most 160 printable characters".to_string());
    }
    Ok(reason.trim().to_string())
}

fn has_bad_component(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
}

fn forbidden_root(path: &Path) -> bool {
    ["/proc", "/sys", "/dev", "/run"]
        .iter()
        .any(|prefix| path == Path::new(prefix) || path.starts_with(prefix))
}

/// Validate a restic repository path.
pub fn validate_repository(repository: &str) -> Result<PathBuf, String> {
    let path = Path::new(repository);
    if !path.is_absolute()
        || path == Path::new("/")
        || has_bad_component(path)
        || forbidden_root(path)
    {
        return Err(
            "repository must be an absolute path outside /proc, /sys, /dev and /run".to_string(),
        );
    }
    if repository.chars().any(char::is_control) {
        return Err("repository path contains control characters".to_string());
    }
    Ok(path.to_path_buf())
}

/// Validate a restore target directory.
pub fn validate_restore_target(target: &str) -> Result<PathBuf, String> {
    let path = Path::new(target);
    if !path.is_absolute()
        || path == Path::new("/")
        || has_bad_component(path)
        || forbidden_root(path)
    {
        return Err(
            "restore target must be an absolute directory outside /proc, /sys, /dev and /run"
                .to_string(),
        );
    }
    if target.chars().any(char::is_control) {
        return Err("restore target contains control characters".to_string());
    }
    Ok(path.to_path_buf())
}

/// Validate backup source paths (1..=16 absolute existing paths).
pub fn validate_backup_paths(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    if paths.is_empty() || paths.len() > 16 {
        return Err("between 1 and 16 backup paths are required".to_string());
    }
    let mut validated = Vec::new();
    for raw in paths {
        let path = Path::new(raw);
        if !path.is_absolute()
            || path == Path::new("/")
            || has_bad_component(path)
            || forbidden_root(path)
        {
            return Err(format!(
                "backup path '{raw}' must be absolute and outside /proc, /sys, /dev and /run"
            ));
        }
        if raw.chars().any(char::is_control) {
            return Err("backup path contains control characters".to_string());
        }
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("backup path '{raw}' is not accessible: {error}"))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("backup path '{raw}' must not be a symbolic link"));
        }
        validated.push(path.to_path_buf());
    }
    Ok(validated)
}

/// Validate a backup passphrase (never logged or placed on a command line).
pub fn validate_passphrase(passphrase: &str) -> Result<(), String> {
    if passphrase.is_empty() || passphrase.len() > 1024 || passphrase.contains('\0') {
        return Err("a non-empty passphrase of at most 1024 bytes is required".to_string());
    }
    Ok(())
}

/// Remove a secret from diagnostic text before it is returned or logged.
pub fn redact(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    text.replace(secret, "[redacted]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_parsing_handles_escaped_paths_and_root() {
        let mounts = "overlay / overlay rw 0 0\n/dev/sda2 /var/lib/mzansi/snapshots btrfs rw 0 0\n/dev/sda1 /boot/efi vfat rw 0 0\ntmpfs /tmp/my\\040dir tmpfs rw 0 0\n";
        let entries = parse_mounts(mounts);
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].mount_point, "/");
        assert_eq!(entries[0].fstype, "overlay");
        assert_eq!(entries[1].fstype, "btrfs");
        assert_eq!(entries[3].mount_point, "/tmp/my dir");
        assert_eq!(
            root_filesystem_from_mounts(mounts).as_deref(),
            Some("overlay")
        );
        assert_eq!(
            root_filesystem_from_mounts("/dev/sda2 / btrfs rw 0 0\n").as_deref(),
            Some("btrfs")
        );
        assert!(root_filesystem_from_mounts("").is_none());
    }

    #[test]
    fn snapshot_names_and_reasons_are_validated() {
        for name in ["auto-20261226", "snap_1.2", "A"] {
            assert!(validate_snapshot_name(name).is_ok(), "{name}");
        }
        for name in [
            "",
            ".hidden",
            "-dash",
            "../evil",
            "a/b",
            "space name",
            &"x".repeat(65),
        ] {
            assert!(validate_snapshot_name(name).is_err(), "{name}");
        }
        assert_eq!(
            validate_reason("  before update  ").unwrap(),
            "before update"
        );
        assert!(validate_reason("bad\nline").is_err());
        assert!(validate_reason(&"x".repeat(161)).is_err());
    }

    #[test]
    fn repository_targets_passphrases_and_paths_are_validated() {
        assert!(validate_repository("/mnt/backup/repo").is_ok());
        for bad in [
            "repo",
            "/",
            "/proc/backup",
            "/dev/sda",
            "/home/../etc",
            "/run/x",
        ] {
            assert!(validate_repository(bad).is_err(), "{bad}");
        }
        assert!(validate_restore_target("/home/alice/restore").is_ok());
        assert!(validate_restore_target("/").is_err());
        assert!(validate_restore_target("relative").is_err());
        assert!(validate_passphrase("correct horse").is_ok());
        assert!(validate_passphrase("").is_err());
        assert!(validate_passphrase(&"x".repeat(1025)).is_err());
        assert_eq!(
            redact("error: secret-value failed", "secret-value"),
            "error: [redacted] failed"
        );
        assert!(validate_backup_paths(&[]).is_err());
        assert!(validate_backup_paths(&["/etc".to_string()]).is_ok());
        assert!(validate_backup_paths(&["/etc".to_string(), "/etc/hostname".to_string()]).is_ok());
        assert!(validate_backup_paths(&["relative".to_string()]).is_err());
    }

    #[test]
    fn state_round_trip_and_malformed_detection() {
        let dir = std::env::temp_dir().join(format!("mzansi-recd-state-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("state.json");
        let state = RecoveryState {
            schema: 1,
            snapshots: vec![SnapshotRecord {
                name: "snap-1".to_string(),
                path: "/var/lib/mzansi/snapshots/snap-1".to_string(),
                created_at: "2026-12-26T17:00:00Z".to_string(),
                reason: "test".to_string(),
                readonly: true,
            }],
            history: vec![],
        };
        // Missing file is empty state.
        assert_eq!(load_state(&file).unwrap(), RecoveryState::default());
        save_state(&file, &state).unwrap();
        assert_eq!(load_state(&file).unwrap(), state);
        fs::write(&file, b"{not json").unwrap();
        assert!(load_state(&file).is_err());
        fs::write(&file, br#"{"schema":2,"snapshots":[],"history":[]}"#).unwrap();
        assert!(load_state(&file).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
