//! Core of the per-user Windows application service (`os.mzansi.Apps1`).

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mzansi_compat::CompatDatabase;
use mzansi_inspect::{InspectionReport, SignatureState, inspect_bytes};
use mzansi_ipc::validate::MAX_LOG_TAIL;
use mzansi_ipc::{health_map, now_rfc3339, sanitize_log_tail, unix_seconds};
use mzansi_sandbox::{
    Grant, InstallerMount, SandboxInvocation, SandboxSpec, build_invocation, sandbox_runtime_dir,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zbus::zvariant::{OwnedValue, Value as VariantValue};

use crate::discovery::discover_prefix;
use crate::registry::{InstallRecord, InstalledApp, Registry, app_id_for_installer};
use crate::runtime::{
    COMPAT_DB_PATH, RUNTIMES_ROOT, Runtime, default_runtime, discover_runtimes, find_runtime,
    host_architecture, load_compat_database,
};
use crate::supervisor::{ScopeRequest, ScopeRunner};

/// Largest installer accepted for inspection/installation (256 MiB). Larger
/// files are rejected with an explicit diagnostic instead of exhausting RAM.
pub const MAX_INSTALLER_BYTES: u64 = 256 * 1024 * 1024;
/// Maximum installer argument count and length.
const MAX_INSTALLER_ARGS: usize = 16;
const MAX_ARG_LEN: usize = 256;
/// Accepted Windows user folders for folder grants (must match the sandbox).
const ALLOWED_WINDOWS_DIRS: [&str; 7] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Pictures",
    "Music",
    "Videos",
    "Public",
];

/// Per-user filesystem layout used by the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    /// Invoking user's real home directory.
    pub home: PathBuf,
    /// Per-user application data root (`~/.local/share/mzansi/apps`).
    pub apps_root: PathBuf,
    /// SQLite registry file.
    pub registry_db: PathBuf,
    /// Sandbox and installer logs.
    pub jobs_dir: PathBuf,
    /// XDG user applications directory.
    pub applications_dir: PathBuf,
    /// User's desktop directory.
    pub desktop_dir: PathBuf,
    /// Installed Wine runtime catalogue root.
    pub runtime_root: PathBuf,
    /// Installed compatibility database.
    pub compat_db_path: PathBuf,
    /// Numeric user id.
    pub user_id: u32,
    /// Login name exported inside the sandbox.
    pub user_name: String,
}

impl AppPaths {
    /// Resolve the service paths from `$HOME` and the installed runtime root.
    pub fn system_default() -> Result<Self, String> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or_else(|| "HOME is not set to an absolute path".to_string())?;
        Self::for_home(&home, Path::new(RUNTIMES_ROOT), Path::new(COMPAT_DB_PATH))
    }

    /// Build a layout for a given home directory and runtime/compat locations.
    pub fn for_home(
        home: &Path,
        runtime_root: &Path,
        compat_db_path: &Path,
    ) -> Result<Self, String> {
        if !home.is_absolute() || !home.is_dir() {
            return Err("home directory must exist and be absolute".to_string());
        }
        let metadata = fs::metadata(home).map_err(|error| format!("home metadata: {error}"))?;
        let user_id = metadata.uid();
        let user_name = std::env::var("USER")
            .ok()
            .filter(|name| {
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            })
            .unwrap_or_else(|| {
                home.file_name().map_or_else(
                    || format!("user{user_id}"),
                    |name| name.to_string_lossy().into_owned(),
                )
            });
        let apps_root = home.join(".local/share/mzansi/apps");
        Ok(Self {
            home: home.to_path_buf(),
            registry_db: apps_root.join("registry.db"),
            jobs_dir: apps_root.join(".jobs"),
            applications_dir: home.join(".local/share/applications"),
            desktop_dir: home.join("Desktop"),
            apps_root,
            runtime_root: runtime_root.to_path_buf(),
            compat_db_path: compat_db_path.to_path_buf(),
            user_id,
            user_name,
        })
    }

    /// Per-application directory (`~/.local/share/mzansi/apps/<app-id>`).
    pub fn app_dir(&self, app_id: &str) -> PathBuf {
        self.apps_root.join(app_id)
    }

    /// Per-application sandbox home bound at `/home/user`.
    pub fn app_home(&self, app_id: &str) -> PathBuf {
        self.app_dir(app_id).join("home")
    }

    /// Per-application Wine prefix (`~/.local/share/mzansi/apps/<app-id>/prefix`),
    /// bound read-write at `/home/user/.wine` inside the sandbox.
    pub fn prefix_dir(&self, app_id: &str) -> PathBuf {
        self.app_dir(app_id).join("prefix")
    }

    /// Installed desktop entry path for an application.
    pub fn desktop_file(&self, app_id: &str) -> PathBuf {
        self.applications_dir
            .join(format!("mzansi-app-{app_id}.desktop"))
    }

    /// Optional user desktop shortcut path.
    pub fn desktop_shortcut_file(&self, display_name: &str) -> PathBuf {
        let mut safe: String = display_name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric()
                    || matches!(character, ' ' | '-' | '_' | '.' | '(' | ')')
                {
                    character
                } else {
                    '_'
                }
            })
            .take(60)
            .collect();
        safe = safe.trim().trim_matches('.').to_string();
        if safe.is_empty() {
            safe = "Windows Application".to_string();
        }
        self.desktop_dir.join(format!("{safe}.desktop"))
    }
}

/// Options accepted by `Install` (JSON, all fields optional except consent).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct InstallOptions {
    /// Explicit consent to install an installer whose signature is not verified.
    pub allow_unsigned: bool,
    /// Whether the installer may access the network (default false).
    pub network: bool,
    /// Whether to create a desktop shortcut.
    pub desktop_shortcut: bool,
    /// Arguments passed to the installer inside the sandbox (for example `/S`).
    pub installer_args: Vec<String>,
    /// Optional timeout in seconds for the installer run.
    pub timeout_secs: Option<u64>,
    /// Optional display name override for the registered application.
    pub display_name: Option<String>,
}

/// Options accepted by `Uninstall`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct UninstallOptions {
    /// Delete the prefix directly without running the vendor uninstaller.
    pub delete_only: bool,
    /// Arguments passed to the vendor uninstaller (for example `/S`).
    pub uninstaller_args: Vec<String>,
    /// Optional timeout in seconds.
    pub timeout_secs: Option<u64>,
}

/// Job state as reported over D-Bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JobState {
    /// Job is executing.
    Running,
    /// Job finished successfully.
    Succeeded,
    /// Job failed (no application was registered for a failed install).
    Failed,
    /// Job was cancelled by the user.
    Cancelled,
}

impl JobState {
    /// Stable identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Public job view (serialised to JSON for the CLI and installer UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobView {
    /// Job identifier.
    pub id: String,
    /// `install`, `uninstall` or `launch`.
    pub kind: String,
    /// Application id (install: assigned after discovery; launch/uninstall: target).
    pub app_id: Option<String>,
    /// State.
    pub state: JobState,
    /// Current phase.
    pub phase: String,
    /// Progress 0..=100.
    pub progress: u32,
    /// Human-readable summary.
    pub summary: String,
    /// Additional diagnostic.
    pub detail: String,
    /// Start timestamp.
    pub started_at: String,
    /// Finish timestamp.
    pub finished_at: Option<String>,
    /// Transient scope unit currently or last used.
    pub unit: Option<String>,
    /// Sanitised end of the sandbox log.
    pub log_tail: String,
}

struct JobEntry {
    view: JobView,
    cancel: Arc<AtomicBool>,
    unit: Option<String>,
}

#[derive(Default)]
struct JobStore {
    entries: HashMap<String, JobEntry>,
    order: Vec<String>,
    counter: u64,
}

/// Signals relayed from worker threads to the D-Bus main loop.
#[derive(Debug, Clone)]
pub enum SignalEvent {
    /// Job progress changed.
    JobChanged {
        /// Job id.
        id: String,
        /// State.
        state: String,
        /// Phase.
        phase: String,
        /// Progress 0..=100.
        progress: u32,
    },
    /// Job finished.
    JobFinished {
        /// Job id.
        id: String,
        /// Success flag.
        success: bool,
        /// Summary.
        summary: String,
    },
}

fn owned(value: VariantValue<'static>) -> OwnedValue {
    OwnedValue::try_from(value).unwrap_or_else(|_| {
        OwnedValue::try_from(VariantValue::from(String::new()))
            .expect("empty string is a valid owned value")
    })
}

fn read_tail(path: Option<&Path>) -> String {
    let Some(path) = path else {
        return String::new();
    };
    let Ok(data) = fs::read(path) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&data);
    sanitize_log_tail(&text, MAX_LOG_TAIL)
}

fn validate_args(args: &[String], what: &str) -> Result<(), String> {
    if args.len() > MAX_INSTALLER_ARGS {
        return Err(format!("too many {what} (maximum {MAX_INSTALLER_ARGS})"));
    }
    for argument in args {
        if argument.len() > MAX_ARG_LEN || argument.contains('\0') {
            return Err(format!(
                "{what} must be at most {MAX_ARG_LEN} bytes and contain no NUL"
            ));
        }
    }
    Ok(())
}

fn validate_display_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 80 || trimmed.chars().any(char::is_control) {
        return Err("display_name must be 1..=80 printable characters".to_string());
    }
    Ok(trimmed.to_string())
}

/// Validate the sandbox command program set: only the runtime's Wine binary.
fn wine_command(arguments: &[String]) -> Vec<String> {
    let mut command = vec!["/usr/bin/wine64".to_string()];
    command.extend(arguments.iter().cloned());
    command
}

fn detect_wayland(runtime_dir: &Path) -> Option<PathBuf> {
    let socket = runtime_dir.join("wayland-0");
    if socket.exists() { Some(socket) } else { None }
}

fn detect_x11() -> Option<PathBuf> {
    // D-Bus activation may not carry DISPLAY in the environment, so detect the
    // X11/XWayland socket directory directly. The sandbox builder derives the
    // display number from the socket name.
    let directory = PathBuf::from("/tmp/.X11-unix");
    let has_socket = fs::read_dir(&directory).ok().is_some_and(|entries| {
        entries.flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .strip_prefix('X')
                .is_some_and(|number| {
                    !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
                })
        })
    });
    if has_socket { Some(directory) } else { None }
}

fn host_runtime_dir(paths: &AppPaths) -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(sandbox_runtime_dir(paths.user_id)))
}

fn windows_path_for_prefix(relative_unix: &str) -> String {
    format!(
        "Z:\\home\\user\\.wine\\{}",
        relative_unix.replace('/', "\\")
    )
}

fn sanitize_relative_executable(relative: &str) -> Result<PathBuf, String> {
    if relative.is_empty() {
        return Err("empty executable path".to_string());
    }
    let path = Path::new(relative);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("executable path must be a clean relative path".to_string());
    }
    Ok(path.to_path_buf())
}

fn sanitize_desktop_text(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .filter(|character| !character.is_control())
        .take(80)
        .collect();
    cleaned.trim().to_string()
}

fn desktop_entry(app: &InstalledApp) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment=Windows application in an isolated Mzansi OS Wine prefix\nExec=mzansi-launch {} %f\nIcon=application-x-executable\nTerminal=false\nCategories=Wine;Utility;\nStartupNotify=true\nX-Mzansi-AppId={}\n",
        sanitize_desktop_text(&app.display_name),
        app.app_id,
        app.app_id
    )
}

fn write_atomic(path: &Path, data: &str, mode: u32) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("desktop.tmp");
    fs::write(&temporary, data)?;
    fs::set_permissions(&temporary, fs::Permissions::from_mode(mode))?;
    fs::rename(&temporary, path)
}

fn write_desktop_integration(paths: &AppPaths, app: &InstalledApp) -> Result<(), String> {
    let entry = desktop_entry(app);
    write_atomic(&paths.desktop_file(&app.app_id), &entry, 0o644)
        .map_err(|error| format!("could not write application desktop entry: {error}"))?;
    if app.desktop_shortcut {
        let shortcut = paths.desktop_shortcut_file(&app.display_name);
        write_atomic(&shortcut, &entry, 0o755)
            .map_err(|error| format!("could not write desktop shortcut: {error}"))?;
    }
    Ok(())
}

fn remove_desktop_integration(paths: &AppPaths, app: &InstalledApp) {
    let _ = fs::remove_file(paths.desktop_file(&app.app_id));
    let _ = fs::remove_file(paths.desktop_shortcut_file(&app.display_name));
}

fn remove_app_files(paths: &AppPaths, app_id: &str) {
    let _ = fs::remove_dir_all(paths.app_dir(app_id));
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            total = total.saturating_add(dir_size(&entry.path()));
        } else if let Ok(metadata) = entry.metadata() {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

fn architecture_supported(host_arch: &str, application_arch: &str) -> bool {
    match host_arch {
        "amd64" => matches!(application_arch, "x86" | "x64" | "any"),
        "arm64" => matches!(application_arch, "arm64" | "any"),
        _ => false,
    }
}

fn extract_metadata_fields(report: &InspectionReport) -> (String, String) {
    if report.kind == "msi" {
        let summary = &report.metadata["summary"];
        let author = summary["author"].as_str().unwrap_or("").to_string();
        let version = summary["product_version"]
            .as_str()
            .or_else(|| summary["version"].as_str())
            .unwrap_or("")
            .to_string();
        (author, version)
    } else {
        (String::new(), String::new())
    }
}

fn msi_product_name(report: &InspectionReport) -> Option<String> {
    report.metadata["product_name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToString::to_string)
}

/// Inspect an installer from disk and build the public augmented report.
fn inspect_source(
    path: &Path,
    host_arch: &str,
    runtime: Option<&Runtime>,
    compat_db_path: &Path,
) -> Result<(Vec<u8>, InspectionReport, Value), String> {
    if !path.is_absolute() {
        return Err("installer path must be absolute".to_string());
    }
    let metadata =
        fs::metadata(path).map_err(|error| format!("installer cannot be read: {error}"))?;
    if !metadata.is_file() {
        return Err("installer path is not a regular file".to_string());
    }
    if metadata.len() == 0 {
        return Err("installer file is empty".to_string());
    }
    if metadata.len() > MAX_INSTALLER_BYTES {
        return Err(format!(
            "installer is larger than the {} MiB inspection limit",
            MAX_INSTALLER_BYTES / (1024 * 1024)
        ));
    }
    let data = fs::read(path).map_err(|error| format!("installer cannot be read: {error}"))?;
    if u64::try_from(data.len()).unwrap_or(u64::MAX) > MAX_INSTALLER_BYTES {
        return Err("installer grew beyond the inspection limit while reading".to_string());
    }
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let runtime_id = runtime.map_or("", |runtime| runtime.manifest.id.as_str());
    let mut compat_note = None;
    let database: Option<CompatDatabase> = match load_compat_database(compat_db_path) {
        Ok(database) => Some(database),
        Err(error) => {
            compat_note = Some(error);
            None
        }
    };
    let mut report = inspect_bytes(&data, &file_name, host_arch, runtime_id, database.as_ref());
    if let Some(note) = compat_note {
        report.notes.push(format!(
            "The compatibility database could not be loaded; the installer is shown as untested ({note})."
        ));
    }
    let requires_consent = matches!(report.kind.as_str(), "exe" | "msi")
        && !report.signature.cryptographically_verified;
    let consent_reason = match report.signature.state {
        SignatureState::Unsigned => "unsigned",
        SignatureState::CertificatePresentUnverified => "certificate-present-unverified",
    };
    let mut value = serde_json::to_value(&report)
        .map_err(|error| format!("report serialisation failed: {error}"))?;
    value["host_architecture"] = json!(host_arch);
    value["runtime"] = json!({
        "id": runtime_id,
        "available": runtime.is_some(),
    });
    value["requires_consent"] = json!(requires_consent);
    value["consent_reason"] = json!(if requires_consent {
        consent_reason
    } else {
        "none"
    });
    value["architecture_supported"] =
        json!(architecture_supported(host_arch, &report.architecture));
    Ok((data, report, value))
}

fn install_command(kind: &str, options: &InstallOptions) -> Vec<String> {
    let mut args: Vec<String> = if kind == "msi" {
        vec![
            "msiexec".to_string(),
            "/i".to_string(),
            "Z:\\input\\installer.msi".to_string(),
        ]
    } else {
        vec!["/input/installer.exe".to_string()]
    };
    args.extend(options.installer_args.iter().cloned());
    wine_command(&args)
}

/// Per-user application service.
pub struct AppsService {
    paths: AppPaths,
    registry: Arc<Mutex<Registry>>,
    runner: Arc<dyn ScopeRunner>,
    signals: Sender<SignalEvent>,
    jobs: Arc<Mutex<JobStore>>,
    started: Instant,
    host_arch: String,
}

impl AppsService {
    /// Create the real service with the system `systemd-run` supervisor.
    pub fn new(paths: AppPaths, signals: Sender<SignalEvent>) -> Result<Self, String> {
        Self::with_runner(
            paths,
            Arc::new(crate::supervisor::SystemdScopeRunner),
            signals,
        )
    }

    /// Create a service with an explicit supervisor (tests).
    pub fn with_runner(
        paths: AppPaths,
        runner: Arc<dyn ScopeRunner>,
        signals: Sender<SignalEvent>,
    ) -> Result<Self, String> {
        let registry = Registry::open(&paths.registry_db).map_err(|error| error.to_string())?;
        Ok(Self {
            paths,
            registry: Arc::new(Mutex::new(registry)),
            runner,
            signals,
            jobs: Arc::new(Mutex::new(JobStore::default())),
            started: Instant::now(),
            host_arch: host_architecture(),
        })
    }

    fn default_runtime_for(&self) -> Option<Runtime> {
        default_runtime(&self.paths.runtime_root, &self.host_arch)
    }

    fn emit_changed(&self, view: &JobView) {
        let _ = self.signals.send(SignalEvent::JobChanged {
            id: view.id.clone(),
            state: view.state.as_str().to_string(),
            phase: view.phase.clone(),
            progress: view.progress,
        });
    }

    fn next_job_id(&self, kind: &str) -> String {
        let mut store = self.jobs.lock().expect("job store poisoned");
        store.counter = store.counter.wrapping_add(1);
        format!("appjob-{}-{}-{}", kind, unix_seconds(), store.counter)
    }

    fn new_job(&self, id: &str, kind: &str, app_id: Option<String>) -> Arc<AtomicBool> {
        let cancel = Arc::new(AtomicBool::new(false));
        let view = JobView {
            id: id.to_string(),
            kind: kind.to_string(),
            app_id,
            state: JobState::Running,
            phase: "queued".to_string(),
            progress: 0,
            summary: String::new(),
            detail: String::new(),
            started_at: now_rfc3339(),
            finished_at: None,
            unit: None,
            log_tail: String::new(),
        };
        let mut store = self.jobs.lock().expect("job store poisoned");
        store.entries.insert(
            id.to_string(),
            JobEntry {
                view,
                cancel: Arc::clone(&cancel),
                unit: None,
            },
        );
        store.order.push(id.to_string());
        drop(store);
        self.emit_changed(
            &self
                .jobs
                .lock()
                .expect("job store poisoned")
                .entries
                .get(id)
                .expect("job inserted")
                .view,
        );
        cancel
    }

    fn jobs_json(&self) -> String {
        let store = self.jobs.lock().expect("job store poisoned");
        let jobs: Vec<JobView> = store
            .order
            .iter()
            .filter_map(|id| store.entries.get(id).map(|entry| entry.view.clone()))
            .collect();
        serde_json::to_string(&jobs).unwrap_or_else(|_| "[]".to_string())
    }

    fn job_json(&self, id: &str) -> Option<String> {
        let store = self.jobs.lock().expect("job store poisoned");
        store
            .entries
            .get(id)
            .and_then(|entry| serde_json::to_string(&entry.view).ok())
    }

    fn app_json(&self, app_id: &str) -> Result<String, String> {
        let registry = self.registry.lock().expect("registry poisoned");
        let app = registry
            .get_app(app_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("application '{app_id}' is not registered"))?;
        let grants = registry.grants(app_id).map_err(|error| error.to_string())?;
        let mut value = serde_json::to_value(&app).map_err(|error| error.to_string())?;
        value["grants"] = serde_json::to_value(&grants).map_err(|error| error.to_string())?;
        value["prefix_path"] = json!(self.paths.prefix_dir(app_id));
        value["apps_root"] = json!(self.paths.apps_root);
        serde_json::to_string(&value).map_err(|error| error.to_string())
    }

    fn runtimes_json(&self) -> String {
        let runtimes = discover_runtimes(&self.paths.runtime_root, &self.host_arch);
        let default = self.default_runtime_for();
        let compat = load_compat_database(&self.paths.compat_db_path);
        let (compat_entries, compat_error, compat_generated) = match compat {
            Ok(database) => (database.entries.len(), None, Some(database.generated_at)),
            Err(error) => (0, Some(error), None),
        };
        json!({
            "schema": 1,
            "host_architecture": self.host_arch,
            "runtimes": runtimes,
            "default_runtime_id": default.map(|runtime| runtime.manifest.id),
            "compatibility_database": {
                "path": self.paths.compat_db_path,
                "entries": compat_entries,
                "generated_at": compat_generated,
                "error": compat_error,
            },
            "notes": [
                "Wine is a compatibility layer, not a security sandbox; every install and launch runs inside Bubblewrap with a per-application prefix.",
                "32-bit x86 installers on amd64 rely on Wine's experimental WoW64 because Ubuntu 26.04 does not ship wine32.",
                "No antivirus protection is installed or claimed."
            ],
        })
        .to_string()
    }

    fn validate_grant(&self, host_path: &str, windows_dir: &str) -> Result<String, String> {
        if !ALLOWED_WINDOWS_DIRS.contains(&windows_dir) {
            return Err(format!(
                "windows_dir must be one of {}",
                ALLOWED_WINDOWS_DIRS.join(", ")
            ));
        }
        let path = Path::new(host_path);
        if !path.is_absolute() {
            return Err("grant host path must be absolute".to_string());
        }
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("grant folder is not accessible: {error}"))?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(
                "grant host path must be a real directory (not a symbolic link)".to_string(),
            );
        }
        let canonical = fs::canonicalize(path)
            .map_err(|error| format!("grant folder cannot be resolved: {error}"))?;
        let home_canonical = fs::canonicalize(&self.paths.home)
            .map_err(|error| format!("home cannot be resolved: {error}"))?;
        if canonical == home_canonical || !canonical.starts_with(&home_canonical) {
            return Err("grant folder must be a subdirectory of the user's home directory, not the home itself".to_string());
        }
        let apps_canonical = fs::canonicalize(&self.paths.apps_root)
            .unwrap_or_else(|_| self.paths.apps_root.clone());
        if canonical == apps_canonical || canonical.starts_with(&apps_canonical) {
            return Err(
                "grant folder must not overlap the Mzansi application data directory".to_string(),
            );
        }
        // Never bind hidden configuration/credential directories (for example
        // ~/.ssh, ~/.gnupg, ~/.config, ~/.local or ~/.password-store) into a
        // Windows application sandbox.
        let relative = canonical
            .strip_prefix(&home_canonical)
            .map_err(|_| "grant folder must be inside the user's home directory".to_string())?;
        let hidden = relative.components().any(|component| match component {
            Component::Normal(part) => part.to_str().is_none_or(|name| name.starts_with('.')),
            _ => true,
        });
        if hidden {
            return Err("grant folder must not be a hidden directory or inside one".to_string());
        }
        Ok(canonical.to_string_lossy().into_owned())
    }

    /// Build and start a sandboxed scope for an application launch.
    fn launch_internal(&self, app_id: &str, file_path: &str) -> Result<(String, String), String> {
        let (app, grants) = {
            let registry = self.registry.lock().expect("registry poisoned");
            let app = registry
                .get_app(app_id)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("application '{app_id}' is not registered"))?;
            let grants = registry.grants(app_id).map_err(|error| error.to_string())?;
            (app, grants)
        };
        let runtime = find_runtime(&self.paths.runtime_root, &app.runtime_id, &self.host_arch)
            .ok_or_else(|| {
                format!(
                    "runtime '{}' is not installed or not compatible with this host",
                    app.runtime_id
                )
            })?;
        let app_home = self.paths.app_home(app_id);
        let prefix_dir = self.paths.prefix_dir(app_id);
        if !app_home.is_dir() || !prefix_dir.is_dir() {
            return Err("application prefix directory is missing".to_string());
        }
        let relative_exe = sanitize_relative_executable(&app.executable)?;
        let host_exe = prefix_dir.join(&relative_exe);
        if !host_exe.is_file() {
            return Err(format!(
                "application executable '{}' is missing",
                app.executable
            ));
        }
        let mut sandbox_grants = Vec::new();
        for grant in &grants {
            let host = PathBuf::from(&grant.host_path);
            if !host.is_dir() {
                return Err(format!(
                    "granted folder '{}' is no longer available",
                    grant.host_path
                ));
            }
            sandbox_grants.push(Grant {
                host,
                windows_dir: grant.windows_dir.clone(),
            });
        }
        let mut arguments = vec![windows_path_for_prefix(&app.executable.replace('\\', "/"))];
        if !app.arguments.trim().is_empty() {
            arguments.extend(app.arguments.split_whitespace().map(ToString::to_string));
        }
        if !file_path.is_empty() {
            let requested = Path::new(file_path);
            if !requested.is_absolute() {
                return Err("file path must be absolute".to_string());
            }
            let canonical = fs::canonicalize(requested)
                .map_err(|error| format!("file cannot be resolved: {error}"))?;
            let mut mapped = None;
            for grant in &grants {
                let Ok(grant_root) = fs::canonicalize(&grant.host_path) else {
                    continue;
                };
                if let Ok(relative) = canonical.strip_prefix(&grant_root) {
                    let parts: Option<Vec<String>> = relative
                        .components()
                        .map(|component| match component {
                            Component::Normal(part) => part.to_str().map(ToString::to_string),
                            _ => None,
                        })
                        .collect();
                    if let Some(parts) = parts {
                        mapped = Some(format!(
                            "Z:\\home\\user\\{}\\{}",
                            grant.windows_dir,
                            parts.join("\\")
                        ));
                        break;
                    }
                }
            }
            match mapped {
                Some(windows_file) => arguments.push(windows_file),
                None => {
                    return Err(
                        "the file is outside the folders granted to this application; grant its folder first"
                            .to_string(),
                    );
                }
            }
        }
        let spec = SandboxSpec {
            app_id: app_id.to_string(),
            app_home,
            prefix_dir,
            runtime_dir: runtime.path.clone(),
            installer: None,
            grants: sandbox_grants,
            network: app.network,
            wayland_socket: detect_wayland(&host_runtime_dir(&self.paths)),
            x11_socket_dir: detect_x11(),
            user_name: self.paths.user_name.clone(),
            user_id: self.paths.user_id,
            command: wine_command(&arguments),
        };
        let invocation = build_invocation(&spec, &self.paths.apps_root, &self.paths.home)?;
        let job_id = self.next_job_id("launch");
        let unit = format!(
            "mzansi-run-{app_id}-{}.scope",
            self.jobs.lock().expect("job store poisoned").counter
        );
        let cancel = self.new_job(&job_id, "launch", Some(app_id.to_string()));
        // Keep the unit name on the job.
        {
            let mut store = self.jobs.lock().expect("job store poisoned");
            if let Some(entry) = store.entries.get_mut(&job_id) {
                entry.unit = Some(unit.clone());
                entry.view.unit = Some(unit.clone());
            }
        }
        let log_path = self.paths.jobs_dir.join(format!("{job_id}.log"));
        let request = ScopeRequest {
            unit: unit.clone(),
            argv: invocation.argv(),
            log_path: Some(log_path.to_string_lossy().into_owned()),
            timeout_secs: None,
        };
        let runner = Arc::clone(&self.runner);
        let jobs = Arc::clone(&self.jobs);
        let signals = self.signals.clone();
        let paths = self.paths.clone();
        let job_id_thread = job_id.clone();
        let app_id_thread = app_id.to_string();
        std::thread::spawn(move || {
            let result = runner.run(&request, &cancel);
            let (state, summary, detail) = match result {
                Ok(outcome) => {
                    if outcome.cancelled {
                        (
                            JobState::Cancelled,
                            format!("Closed {}", app_id_thread),
                            outcome.detail,
                        )
                    } else if outcome.timed_out {
                        (
                            JobState::Failed,
                            format!("Timed out {}", app_id_thread),
                            outcome.detail,
                        )
                    } else if outcome.exit_code == Some(0) {
                        (
                            JobState::Succeeded,
                            format!("Exited {}", app_id_thread),
                            outcome.detail,
                        )
                    } else {
                        (
                            JobState::Failed,
                            format!("Exited with error: {}", app_id_thread),
                            outcome.detail,
                        )
                    }
                }
                Err(error) => (JobState::Failed, "Launch failed".to_string(), error),
            };
            finish_external_job(
                &jobs,
                &signals,
                &paths,
                &job_id_thread,
                state,
                summary,
                detail,
                Some(&log_path),
            );
        });
        Ok((job_id, unit))
    }
}

#[allow(clippy::too_many_arguments)]
fn finish_external_job(
    jobs: &Arc<Mutex<JobStore>>,
    signals: &Sender<SignalEvent>,
    paths: &AppPaths,
    job_id: &str,
    state: JobState,
    summary: String,
    detail: String,
    log_path: Option<&Path>,
) {
    let view = {
        let mut store = jobs.lock().expect("job store poisoned");
        let Some(entry) = store.entries.get_mut(job_id) else {
            return;
        };
        entry.view.state = state;
        entry.view.phase = state.as_str().to_string();
        entry.view.progress = if state == JobState::Succeeded {
            100
        } else {
            entry.view.progress
        };
        entry.view.summary = summary;
        entry.view.detail = detail;
        entry.view.finished_at = Some(now_rfc3339());
        let tail = read_tail(log_path);
        if !tail.trim().is_empty() {
            entry.view.log_tail = tail;
        }
        entry.view.clone()
    };
    let _ = signals.send(SignalEvent::JobChanged {
        id: view.id.clone(),
        state: view.state.as_str().to_string(),
        phase: view.phase.clone(),
        progress: view.progress,
    });
    let _ = signals.send(SignalEvent::JobFinished {
        id: view.id.clone(),
        success: view.state == JobState::Succeeded,
        summary: view.summary.clone(),
    });
    tracing::info!(job = job_id, state = view.state.as_str(), summary = %view.summary, "external job finished");
    let _ = paths;
}

#[allow(clippy::too_many_arguments)]
fn update_external_job(
    jobs: &Arc<Mutex<JobStore>>,
    signals: &Sender<SignalEvent>,
    job_id: &str,
    phase: &str,
    progress: u32,
    unit: Option<&str>,
    log_path: Option<&Path>,
) {
    let view = {
        let mut store = jobs.lock().expect("job store poisoned");
        let Some(entry) = store.entries.get_mut(job_id) else {
            return;
        };
        entry.view.phase = phase.to_string();
        entry.view.progress = progress;
        if let Some(unit) = unit {
            entry.unit = Some(unit.to_string());
            entry.view.unit = Some(unit.to_string());
        }
        let tail = read_tail(log_path);
        if !tail.trim().is_empty() {
            entry.view.log_tail = tail;
        }
        entry.view.clone()
    };
    let _ = signals.send(SignalEvent::JobChanged {
        id: view.id.clone(),
        state: view.state.as_str().to_string(),
        phase: view.phase.clone(),
        progress: view.progress,
    });
}

#[allow(clippy::too_many_arguments)]
fn install_worker(
    registry: Arc<Mutex<Registry>>,
    paths: AppPaths,
    runner: Arc<dyn ScopeRunner>,
    jobs: Arc<Mutex<JobStore>>,
    signals: Sender<SignalEvent>,
    host_arch: String,
    job_id: String,
    source_path: PathBuf,
    options: InstallOptions,
    cancel: Arc<AtomicBool>,
) {
    let started_at = now_rfc3339();
    let file_name = source_path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let install_log = paths.jobs_dir.join(format!("{job_id}-install.log"));
    let boot_log = paths.jobs_dir.join(format!("{job_id}-boot.log"));
    let staging_dir = paths.apps_root.join(".staging").join(&job_id);
    let mut installer_sha256 = String::new();
    let mut staged_app_id: Option<String> = None;
    let mut app_home: Option<PathBuf> = None;

    let outcome: Result<(InstalledApp, String), (JobState, String, String)> = (|| {
        update_external_job(&jobs, &signals, &job_id, "inspecting", 5, None, None);
        let runtime = default_runtime(&paths.runtime_root, &host_arch).ok_or_else(|| {
            (
                JobState::Failed,
                "No compatible Wine runtime is installed".to_string(),
                "Install the signed mzansi-wine-runtime package through Mzansi Software (mzansi-pkgd) and retry."
                    .to_string(),
            )
        })?;
        let (data, report, _) = inspect_source(
            &source_path,
            &host_arch,
            Some(&runtime),
            &paths.compat_db_path,
        )
        .map_err(|error| (JobState::Failed, "Installer rejected".to_string(), error))?;
        installer_sha256 = report.sha256.clone();
        if report.kind != "exe" && report.kind != "msi" {
            return Err((
                JobState::Failed,
                "Unsupported file".to_string(),
                "The file is not a valid Windows EXE or MSI installer (not registered, nothing was run)."
                    .to_string(),
            ));
        }
        let extension_matches =
            mzansi_compat::installer_type_from_name(&file_name) == Some(report.kind.as_str());
        if !extension_matches {
            return Err((
                JobState::Failed,
                "File type mismatch".to_string(),
                "The file name extension does not match the detected installer content; rename the file only if you trust its source."
                    .to_string(),
            ));
        }
        if !architecture_supported(&host_arch, &report.architecture) {
            return Err((
                JobState::Failed,
                "Unsupported architecture".to_string(),
                format!(
                    "The installer targets '{}' which this {} host cannot run with the installed runtime.",
                    report.architecture, host_arch
                ),
            ));
        }
        if !report.signature.cryptographically_verified && !options.allow_unsigned {
            return Err((
                JobState::Failed,
                "Explicit consent required".to_string(),
                format!(
                    "The installer signature state is '{}' and no cryptographic verification is available; set allow_unsigned=true only after reviewing the warning.",
                    match report.signature.state {
                        SignatureState::Unsigned => "unsigned",
                        SignatureState::CertificatePresentUnverified =>
                            "certificate-present-unverified",
                    }
                ),
            ));
        }
        let app_id = app_id_for_installer(&report.sha256);
        {
            let registry = registry.lock().expect("registry poisoned");
            let existing = registry.get_app(&app_id).map_err(|error| {
                (
                    JobState::Failed,
                    "Registry error".to_string(),
                    error.to_string(),
                )
            })?;
            if existing.is_some() {
                return Err((
                    JobState::Failed,
                    format!("{app_id} is already installed"),
                    "The same installer is already registered; uninstall it before reinstalling."
                        .to_string(),
                ));
            }
        }
        staged_app_id = Some(app_id.clone());
        if staging_dir.exists() {
            let _ = fs::remove_dir_all(&staging_dir);
        }
        fs::create_dir_all(&staging_dir)
            .and_then(|()| fs::set_permissions(&staging_dir, fs::Permissions::from_mode(0o700)))
            .map_err(|error| {
                (
                    JobState::Failed,
                    "Could not stage installer".to_string(),
                    error.to_string(),
                )
            })?;
        let staged_installer = staging_dir.join(format!("installer.{}", report.kind));
        fs::write(&staged_installer, &data)
            .and_then(|()| {
                fs::set_permissions(&staged_installer, fs::Permissions::from_mode(0o600))
            })
            .map_err(|error| {
                (
                    JobState::Failed,
                    "Could not stage installer".to_string(),
                    error.to_string(),
                )
            })?;
        let app_dir = paths.app_dir(&app_id);
        let home = paths.app_home(&app_id);
        let prefix = paths.prefix_dir(&app_id);
        fs::create_dir_all(home.join("logs"))
            .and_then(|()| fs::create_dir_all(&prefix))
            .and_then(|()| fs::set_permissions(&app_dir, fs::Permissions::from_mode(0o700)))
            .and_then(|()| fs::set_permissions(&home, fs::Permissions::from_mode(0o700)))
            .and_then(|()| fs::set_permissions(&prefix, fs::Permissions::from_mode(0o700)))
            .map_err(|error| {
                (
                    JobState::Failed,
                    "Could not create prefix directory".to_string(),
                    error.to_string(),
                )
            })?;
        app_home = Some(home.clone());

        let wayland = detect_wayland(&host_runtime_dir(&paths));
        let x11 = detect_x11();
        let make_invocation = |unit_prefix: &str,
                               command: Vec<String>,
                               installer: Option<InstallerMount>|
         -> Result<SandboxInvocation, String> {
            let spec = SandboxSpec {
                app_id: app_id.clone(),
                app_home: home.clone(),
                prefix_dir: prefix.clone(),
                runtime_dir: runtime.path.clone(),
                installer,
                grants: Vec::new(),
                network: options.network,
                wayland_socket: wayland.clone(),
                x11_socket_dir: x11.clone(),
                user_name: paths.user_name.clone(),
                user_id: paths.user_id,
                command,
            };
            let _ = unit_prefix;
            build_invocation(&spec, &paths.apps_root, &paths.home)
        };

        // Phase 1: initialise the fresh prefix with wineboot inside the sandbox.
        update_external_job(&jobs, &signals, &job_id, "preparing prefix", 20, None, None);
        let boot_unit = format!("mzansi-app-{job_id}-boot.scope");
        let boot_invocation = make_invocation(
            "boot",
            wine_command(&["wineboot".to_string(), "--init".to_string()]),
            None,
        )
        .map_err(|error| {
            (
                JobState::Failed,
                "Sandbox construction failed".to_string(),
                error,
            )
        })?;
        if cancel.load(Ordering::SeqCst) {
            return Err((
                JobState::Cancelled,
                "Installation cancelled".to_string(),
                "Cancelled before the installer started.".to_string(),
            ));
        }
        let boot_request = ScopeRequest {
            unit: boot_unit.clone(),
            argv: boot_invocation.argv(),
            log_path: Some(boot_log.to_string_lossy().into_owned()),
            timeout_secs: options.timeout_secs,
        };
        let boot_result = runner.run(&boot_request, &cancel).map_err(|error| {
            (
                JobState::Failed,
                "Could not start the sandbox".to_string(),
                error,
            )
        })?;
        if boot_result.cancelled {
            return Err((
                JobState::Cancelled,
                "Installation cancelled".to_string(),
                boot_result.detail,
            ));
        }
        if boot_result.timed_out {
            return Err((
                JobState::Failed,
                "Preparation timed out".to_string(),
                boot_result.detail,
            ));
        }
        if boot_result.exit_code != Some(0) {
            return Err((
                JobState::Failed,
                "Wine prefix initialisation failed".to_string(),
                format!("wineboot --init: {}", boot_result.detail),
            ));
        }

        // Phase 2: run the actual installer inside a fresh scope.
        update_external_job(
            &jobs,
            &signals,
            &job_id,
            "running installer",
            40,
            None,
            Some(&boot_log),
        );
        let install_unit = format!("mzansi-app-{job_id}.scope");
        update_external_job(
            &jobs,
            &signals,
            &job_id,
            "running installer",
            42,
            Some(&install_unit),
            None,
        );
        let install_invocation = make_invocation(
            "install",
            install_command(&report.kind, &options),
            Some(InstallerMount {
                host: staged_installer.clone(),
                extension: report.kind.clone(),
            }),
        )
        .map_err(|error| {
            (
                JobState::Failed,
                "Sandbox construction failed".to_string(),
                error,
            )
        })?;
        let install_request = ScopeRequest {
            unit: install_unit.clone(),
            argv: install_invocation.argv(),
            log_path: Some(install_log.to_string_lossy().into_owned()),
            timeout_secs: options.timeout_secs,
        };
        let install_result = runner.run(&install_request, &cancel).map_err(|error| {
            (
                JobState::Failed,
                "Could not start the installer sandbox".to_string(),
                error,
            )
        })?;
        if install_result.cancelled {
            return Err((
                JobState::Cancelled,
                "Installation cancelled".to_string(),
                install_result.detail,
            ));
        }
        if install_result.timed_out {
            return Err((
                JobState::Failed,
                "Installer timed out".to_string(),
                install_result.detail,
            ));
        }
        if install_result.exit_code != Some(0) {
            return Err((
                JobState::Failed,
                "Installer failed".to_string(),
                format!(
                    "The installer exited with an error ({})",
                    install_result.detail
                ),
            ));
        }

        // Phase 3: discover what the installer created inside its own prefix.
        update_external_job(
            &jobs,
            &signals,
            &job_id,
            "discovering installed application",
            75,
            None,
            Some(&install_log),
        );
        let discovery = discover_prefix(&prefix);
        let Some(primary) = discovery.primary_executable.clone() else {
            return Err((
                JobState::Failed,
                "No application was registered".to_string(),
                "The installer finished but no application executable was found in its isolated prefix. Cancelled, empty and MSI-without-executable installers are not registered."
                    .to_string(),
            ));
        };
        let (publisher, version) = extract_metadata_fields(&report);
        let display_name = if let Some(override_name) = &options.display_name {
            validate_display_name(override_name)
                .map_err(|error| (JobState::Failed, "Invalid display name".to_string(), error))?
        } else if let Some(product) = msi_product_name(&report) {
            product
        } else if let Some(shortcut) = discovery.shortcuts.first() {
            if shortcut.name.trim().is_empty() {
                file_stem_name(&file_name)
            } else {
                shortcut.name.trim().to_string()
            }
        } else {
            file_stem_name(&file_name)
        };
        let now = now_rfc3339();
        let app = InstalledApp {
            app_id: app_id.clone(),
            display_name,
            publisher,
            version,
            architecture: report.architecture.clone(),
            runtime_id: runtime.manifest.id.clone(),
            installer_sha256: report.sha256.clone(),
            installer_type: report.kind.clone(),
            signature_state: match report.signature.state {
                SignatureState::Unsigned => "unsigned".to_string(),
                SignatureState::CertificatePresentUnverified => {
                    "certificate-present-unverified".to_string()
                }
            },
            installed_at: now.clone(),
            updated_at: now,
            executable: primary,
            uninstaller: discovery.uninstaller.clone(),
            arguments: String::new(),
            network: options.network,
            prefix_size_bytes: dir_size(&prefix),
            shortcuts: discovery
                .shortcuts
                .iter()
                .map(|shortcut| shortcut.name.clone())
                .collect(),
            desktop_shortcut: options.desktop_shortcut,
        };
        {
            let registry = registry.lock().expect("registry poisoned");
            registry.insert_app(&app).map_err(|error| {
                (
                    JobState::Failed,
                    "Could not register application".to_string(),
                    error.to_string(),
                )
            })?;
        }
        if let Err(error) = write_desktop_integration(&paths, &app) {
            let registry = registry.lock().expect("registry poisoned");
            let _ = registry.remove_app(&app_id);
            return Err((
                JobState::Failed,
                "Desktop integration failed".to_string(),
                error,
            ));
        }
        // Keep the installer log with the application for diagnostics.
        let _ = fs::copy(&install_log, home.join("logs/install.log"));
        let summary = format!("Installed {} ({})", app.display_name, app.app_id);
        Ok((app, summary))
    })();

    match outcome {
        Ok((app, summary)) => {
            if let Ok(registry) = registry.lock() {
                let _ = registry.record_install(&InstallRecord {
                    job_id: job_id.clone(),
                    installer_sha256: app.installer_sha256.clone(),
                    file_name: file_name.clone(),
                    state: "succeeded".to_string(),
                    summary: summary.clone(),
                    started_at,
                    finished_at: now_rfc3339(),
                    app_id: Some(app.app_id.clone()),
                });
            }
            let _ = fs::remove_dir_all(&staging_dir);
            if let Ok(mut store) = jobs.lock() {
                if let Some(entry) = store.entries.get_mut(&job_id) {
                    entry.view.app_id = Some(app.app_id.clone());
                }
            }
            update_external_job(
                &jobs,
                &signals,
                &job_id,
                "registered",
                100,
                None,
                Some(
                    &app_home
                        .map(|home| home.join("logs/install.log"))
                        .unwrap_or(install_log),
                ),
            );
            finish_external_job(
                &jobs,
                &signals,
                &paths,
                &job_id,
                JobState::Succeeded,
                summary,
                String::new(),
                None,
            );
        }
        Err((state, summary, detail)) => {
            // A failed/cancelled install must never leave a registered app or a
            // prefix behind. Delete desktop entries defensively as well.
            if let Some(app_id) = &staged_app_id {
                if let Ok(registry) = registry.lock() {
                    if let Ok(Some(app)) = registry.get_app(app_id) {
                        // An already-registered application (duplicate install)
                        // must not be removed by this failed run.
                        if state != JobState::Succeeded {
                            let _ = registry.remove_app(app_id);
                            remove_desktop_integration(&paths, &app);
                        }
                    }
                }
                // Only clean files for a newly created prefix, never for the
                // "already installed" path which reports Succeeded.
                if state != JobState::Succeeded {
                    remove_app_files(&paths, app_id);
                }
            }
            let _ = fs::remove_dir_all(&staging_dir);
            if let Ok(registry) = registry.lock() {
                let _ = registry.record_install(&InstallRecord {
                    job_id: job_id.clone(),
                    installer_sha256: installer_sha256.clone(),
                    file_name: file_name.clone(),
                    state: state.as_str().to_string(),
                    summary: summary.clone(),
                    started_at,
                    finished_at: now_rfc3339(),
                    app_id: None,
                });
            }
            let log_for_tail = if install_log.exists() {
                &install_log
            } else {
                &boot_log
            };
            finish_external_job(
                &jobs,
                &signals,
                &paths,
                &job_id,
                state,
                summary,
                detail,
                Some(log_for_tail),
            );
        }
    }
}

fn file_stem_name(file_name: &str) -> String {
    let stem = Path::new(file_name).file_stem().map_or_else(
        || file_name.to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let lower = stem.to_ascii_lowercase();
    let trimmed = lower
        .strip_suffix("-setup")
        .or_else(|| lower.strip_suffix("_setup"))
        .or_else(|| lower.strip_suffix("-installer"))
        .or_else(|| lower.strip_suffix("_installer"))
        .unwrap_or(&lower);
    let words: Vec<String> = trimmed
        .split(['-', '_', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        "Windows Application".to_string()
    } else {
        words.join(" ")
    }
}

#[allow(clippy::too_many_arguments)]
fn uninstall_worker(
    registry: Arc<Mutex<Registry>>,
    paths: AppPaths,
    runner: Arc<dyn ScopeRunner>,
    jobs: Arc<Mutex<JobStore>>,
    signals: Sender<SignalEvent>,
    host_arch: String,
    job_id: String,
    app_id: String,
    options: UninstallOptions,
    cancel: Arc<AtomicBool>,
) {
    let started_at = now_rfc3339();
    let log_path = paths.jobs_dir.join(format!("{job_id}-uninstall.log"));
    let outcome: Result<String, (JobState, String, String)> = (|| {
        let (app, grants) = {
            let registry = registry.lock().expect("registry poisoned");
            let app = registry
                .get_app(&app_id)
                .map_err(|error| {
                    (
                        JobState::Failed,
                        "Registry error".to_string(),
                        error.to_string(),
                    )
                })?
                .ok_or_else(|| {
                    (
                        JobState::Failed,
                        "Application not found".to_string(),
                        format!("'{app_id}' is not registered"),
                    )
                })?;
            let grants = registry.grants(&app_id).map_err(|error| {
                (
                    JobState::Failed,
                    "Registry error".to_string(),
                    error.to_string(),
                )
            })?;
            (app, grants)
        };
        if !options.delete_only {
            if let Some(uninstaller) = &app.uninstaller {
                let runtime = find_runtime(&paths.runtime_root, &app.runtime_id, &host_arch).ok_or_else(|| {
                    (
                        JobState::Failed,
                        "Runtime not installed".to_string(),
                        format!("Runtime '{}' is not installed; use delete_only or reinstall the runtime.", app.runtime_id),
                    )
                })?;
                let _ = sanitize_relative_executable(uninstaller).map_err(|error| {
                    (
                        JobState::Failed,
                        "Invalid uninstaller path".to_string(),
                        error,
                    )
                })?;
                let prefix = paths.prefix_dir(&app_id);
                if !prefix.join(uninstaller).is_file() {
                    return Err((
                        JobState::Failed,
                        "Uninstaller missing".to_string(),
                        "The recorded vendor uninstaller is missing; use delete_only=true to remove the prefix explicitly."
                            .to_string(),
                    ));
                }
                let sandbox_grants: Vec<Grant> = grants
                    .into_iter()
                    .filter(|grant| Path::new(&grant.host_path).is_dir())
                    .map(|grant| Grant {
                        host: PathBuf::from(grant.host_path),
                        windows_dir: grant.windows_dir,
                    })
                    .collect();
                let mut args = vec![windows_path_for_prefix(&uninstaller.replace('\\', "/"))];
                args.extend(options.uninstaller_args.iter().cloned());
                let spec = SandboxSpec {
                    app_id: app_id.clone(),
                    app_home: paths.app_home(&app_id),
                    prefix_dir: paths.prefix_dir(&app_id),
                    runtime_dir: runtime.path,
                    installer: None,
                    grants: sandbox_grants,
                    network: app.network,
                    wayland_socket: detect_wayland(&host_runtime_dir(&paths)),
                    x11_socket_dir: detect_x11(),
                    user_name: paths.user_name.clone(),
                    user_id: paths.user_id,
                    command: wine_command(&args),
                };
                let invocation =
                    build_invocation(&spec, &paths.apps_root, &paths.home).map_err(|error| {
                        (
                            JobState::Failed,
                            "Sandbox construction failed".to_string(),
                            error,
                        )
                    })?;
                let unit = format!("mzansi-uninstall-{job_id}.scope");
                update_external_job(
                    &jobs,
                    &signals,
                    &job_id,
                    "running vendor uninstaller",
                    30,
                    Some(&unit),
                    None,
                );
                let request = ScopeRequest {
                    unit,
                    argv: invocation.argv(),
                    log_path: Some(log_path.to_string_lossy().into_owned()),
                    timeout_secs: options.timeout_secs,
                };
                let result = runner.run(&request, &cancel).map_err(|error| {
                    (
                        JobState::Failed,
                        "Could not start the uninstaller sandbox".to_string(),
                        error,
                    )
                })?;
                if result.cancelled {
                    return Err((
                        JobState::Cancelled,
                        "Uninstall cancelled".to_string(),
                        result.detail,
                    ));
                }
                if result.timed_out {
                    return Err((
                        JobState::Failed,
                        "Uninstaller timed out".to_string(),
                        result.detail,
                    ));
                }
                if result.exit_code != Some(0) {
                    return Err((
                        JobState::Failed,
                        "Vendor uninstaller failed".to_string(),
                        format!(
                            "The prefix was kept so no data is lost ({}).",
                            result.detail
                        ),
                    ));
                }
            }
        }
        update_external_job(
            &jobs,
            &signals,
            &job_id,
            "removing application registration",
            70,
            None,
            Some(&log_path),
        );
        {
            let registry = registry.lock().expect("registry poisoned");
            let _ = registry.remove_app(&app_id);
        }
        remove_desktop_integration(&paths, &app);
        remove_app_files(&paths, &app_id);
        let summary = format!("Uninstalled {} ({})", app.display_name, app.app_id);
        Ok(summary)
    })();

    match outcome {
        Ok(summary) => {
            finish_external_job(
                &jobs,
                &signals,
                &paths,
                &job_id,
                JobState::Succeeded,
                summary,
                String::new(),
                Some(&log_path),
            );
        }
        Err((state, summary, detail)) => {
            finish_external_job(
                &jobs,
                &signals,
                &paths,
                &job_id,
                state,
                summary,
                detail,
                Some(&log_path),
            );
        }
    }
    let _ = started_at;
}

#[zbus::interface(name = "os.mzansi.Apps1")]
impl AppsService {
    /// Health payload (`a{sv}`) used by the `mzansi-apps` client and monitoring.
    async fn health(&self) -> HashMap<String, OwnedValue> {
        let apps = self
            .registry
            .lock()
            .map(|registry| registry.list_apps().map(|list| list.len()).unwrap_or(0))
            .unwrap_or(0);
        let runtime_id = self
            .default_runtime_for()
            .map(|runtime| runtime.manifest.id);
        let mut map = health_map(
            "mzansi-appd",
            env!("CARGO_PKG_VERSION"),
            "ok",
            self.started.elapsed().as_secs(),
            "sqlite+bubblewrap+systemd-user",
            &format!(
                "{apps} application(s) registered, runtime {}",
                runtime_id.as_deref().unwrap_or("missing")
            ),
        );
        map.insert(
            "applications".to_string(),
            owned(VariantValue::from(u32::try_from(apps).unwrap_or(u32::MAX))),
        );
        map
    }

    /// Installed Wine runtimes and compatibility-database status (JSON).
    async fn runtimes(&self) -> String {
        self.runtimes_json()
    }

    /// Inspect an EXE/MSI without executing it (JSON, schema 1 report).
    async fn inspect(&self, path: &str) -> zbus::fdo::Result<String> {
        let runtime = self.default_runtime_for();
        let (_, _, value) = inspect_source(
            Path::new(path),
            &self.host_arch,
            runtime.as_ref(),
            &self.paths.compat_db_path,
        )
        .map_err(zbus::fdo::Error::InvalidArgs)?;
        serde_json::to_string(&value).map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    /// Queue a sandboxed installation of an EXE/MSI. `options` is JSON matching
    /// [`InstallOptions`]; returns the job identifier immediately.
    async fn install(&self, path: &str, options: &str) -> zbus::fdo::Result<String> {
        let parsed: InstallOptions = if options.trim().is_empty() {
            InstallOptions::default()
        } else {
            serde_json::from_str(options).map_err(|error| {
                zbus::fdo::Error::InvalidArgs(format!("invalid options JSON: {error}"))
            })?
        };
        validate_args(&parsed.installer_args, "installer arguments")
            .map_err(zbus::fdo::Error::InvalidArgs)?;
        if let Some(name) = &parsed.display_name {
            validate_display_name(name).map_err(zbus::fdo::Error::InvalidArgs)?;
        }
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err(zbus::fdo::Error::InvalidArgs(
                "installer path must be absolute".to_string(),
            ));
        }
        // Validate synchronously so caller mistakes fail immediately; the
        // worker re-reads and stages the bytes once.
        if !path.is_file() {
            return Err(zbus::fdo::Error::InvalidArgs(
                "installer path is not a regular file".to_string(),
            ));
        }
        let job_id = self.next_job_id("install");
        let cancel = self.new_job(&job_id, "install", None);
        update_external_job(&self.jobs, &self.signals, &job_id, "queued", 0, None, None);
        let registry = Arc::clone(&self.registry);
        let paths = self.paths.clone();
        let runner = Arc::clone(&self.runner);
        let jobs = Arc::clone(&self.jobs);
        let signals = self.signals.clone();
        let host_arch = self.host_arch.clone();
        let job_thread = job_id.clone();
        std::thread::spawn(move || {
            install_worker(
                registry, paths, runner, jobs, signals, host_arch, job_thread, path, parsed, cancel,
            );
        });
        tracing::info!(job = %job_id, path = %self.paths.apps_root.display(), "install job queued");
        Ok(job_id)
    }

    /// Cancel a running job. Returns false when the job already finished.
    async fn cancel(&self, job_id: &str) -> zbus::fdo::Result<bool> {
        let (cancel, unit, running) = {
            let store = self.jobs.lock().expect("job store poisoned");
            match store.entries.get(job_id) {
                Some(entry) => (
                    Arc::clone(&entry.cancel),
                    entry.unit.clone(),
                    entry.view.state == JobState::Running,
                ),
                None => {
                    return Err(zbus::fdo::Error::InvalidArgs(format!(
                        "unknown job '{job_id}'"
                    )));
                }
            }
        };
        if !running {
            return Ok(false);
        }
        cancel.store(true, Ordering::SeqCst);
        if let Some(unit) = unit {
            self.runner.stop(&unit);
        }
        Ok(true)
    }

    /// All jobs of this service instance (JSON array).
    async fn jobs(&self) -> String {
        self.jobs_json()
    }

    /// One job by id (JSON).
    async fn job_status(&self, id: &str) -> zbus::fdo::Result<String> {
        self.job_json(id)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("unknown job '{id}'")))
    }

    /// Registered applications (JSON array).
    async fn list_apps(&self) -> String {
        let Ok(registry) = self.registry.lock() else {
            return "[]".to_string();
        };
        registry.list_apps().map_or_else(
            |_| "[]".to_string(),
            |apps| serde_json::to_string(&apps).unwrap_or_else(|_| "[]".to_string()),
        )
    }

    /// One registered application with grants (JSON).
    async fn app(&self, app_id: &str) -> zbus::fdo::Result<String> {
        self.app_json(app_id).map_err(zbus::fdo::Error::InvalidArgs)
    }

    /// Recent installer records (JSON array).
    async fn install_history(&self) -> String {
        let Ok(registry) = self.registry.lock() else {
            return "[]".to_string();
        };
        registry.install_history(50).map_or_else(
            |_| "[]".to_string(),
            |records| serde_json::to_string(&records).unwrap_or_else(|_| "[]".to_string()),
        )
    }

    /// Launch an installed application inside its sandbox. `file_path` may be
    /// empty or an absolute path inside a folder explicitly granted to the app.
    async fn launch(&self, app_id: &str, file_path: &str) -> zbus::fdo::Result<String> {
        let (job_id, unit) = self
            .launch_internal(app_id, file_path)
            .map_err(zbus::fdo::Error::InvalidArgs)?;
        Ok(json!({ "job_id": job_id, "unit": unit }).to_string())
    }

    /// Change the network permission of an installed application.
    async fn set_network(&self, app_id: &str, enabled: bool) -> zbus::fdo::Result<()> {
        let registry = self.registry.lock().expect("registry poisoned");
        registry
            .set_network(app_id, enabled, &now_rfc3339())
            .map_err(|error| zbus::fdo::Error::InvalidArgs(error.to_string()))
    }

    /// Enable or disable the user's desktop shortcut for an application.
    async fn set_desktop_shortcut(&self, app_id: &str, enabled: bool) -> zbus::fdo::Result<()> {
        let app = {
            let registry = self.registry.lock().expect("registry poisoned");
            registry
                .set_desktop_shortcut(app_id, enabled, &now_rfc3339())
                .map_err(|error| zbus::fdo::Error::InvalidArgs(error.to_string()))?;
            registry
                .get_app(app_id)
                .map_err(|error| zbus::fdo::Error::InvalidArgs(error.to_string()))?
                .ok_or_else(|| {
                    zbus::fdo::Error::InvalidArgs("application not registered".to_string())
                })?
        };
        if enabled {
            write_desktop_integration(&self.paths, &app).map_err(zbus::fdo::Error::Failed)?;
        } else {
            let _ = fs::remove_file(self.paths.desktop_shortcut_file(&app.display_name));
        }
        Ok(())
    }

    /// Grant a user folder to an application (mapped to a Windows user folder).
    async fn grant_folder(
        &self,
        app_id: &str,
        host_path: &str,
        windows_dir: &str,
    ) -> zbus::fdo::Result<()> {
        let canonical = self
            .validate_grant(host_path, windows_dir)
            .map_err(zbus::fdo::Error::InvalidArgs)?;
        let registry = self.registry.lock().expect("registry poisoned");
        registry
            .add_grant(app_id, &canonical, windows_dir)
            .map_err(|error| zbus::fdo::Error::InvalidArgs(error.to_string()))
    }

    /// Revoke a previously granted folder.
    async fn revoke_folder(
        &self,
        app_id: &str,
        host_path: &str,
        windows_dir: &str,
    ) -> zbus::fdo::Result<()> {
        let canonical = fs::canonicalize(host_path).map_or_else(
            |_| host_path.to_string(),
            |path| path.to_string_lossy().into_owned(),
        );
        let registry = self.registry.lock().expect("registry poisoned");
        registry
            .remove_grant(app_id, &canonical, windows_dir)
            .map_err(|error| zbus::fdo::Error::InvalidArgs(error.to_string()))
    }

    /// Queue uninstall of an application (vendor uninstaller or explicit deletion).
    async fn uninstall(&self, app_id: &str, options: &str) -> zbus::fdo::Result<String> {
        let parsed: UninstallOptions = if options.trim().is_empty() {
            UninstallOptions::default()
        } else {
            serde_json::from_str(options).map_err(|error| {
                zbus::fdo::Error::InvalidArgs(format!("invalid options JSON: {error}"))
            })?
        };
        validate_args(&parsed.uninstaller_args, "uninstaller arguments")
            .map_err(zbus::fdo::Error::InvalidArgs)?;
        if self
            .registry
            .lock()
            .expect("registry poisoned")
            .get_app(app_id)
            .map_err(|error| zbus::fdo::Error::InvalidArgs(error.to_string()))?
            .is_none()
        {
            return Err(zbus::fdo::Error::InvalidArgs(format!(
                "application '{app_id}' is not registered"
            )));
        }
        let job_id = self.next_job_id("uninstall");
        let cancel = self.new_job(&job_id, "uninstall", Some(app_id.to_string()));
        update_external_job(&self.jobs, &self.signals, &job_id, "queued", 0, None, None);
        let registry = Arc::clone(&self.registry);
        let paths = self.paths.clone();
        let runner = Arc::clone(&self.runner);
        let jobs = Arc::clone(&self.jobs);
        let signals = self.signals.clone();
        let host_arch = self.host_arch.clone();
        let app_id_owned = app_id.to_string();
        let job_id_thread = job_id.clone();
        std::thread::spawn(move || {
            uninstall_worker(
                registry,
                paths,
                runner,
                jobs,
                signals,
                host_arch,
                job_id_thread,
                app_id_owned,
                parsed,
                cancel,
            );
        });
        Ok(job_id)
    }

    /// Emitted when a job changes phase/progress.
    #[zbus(signal)]
    async fn job_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: &str,
        state: &str,
        phase: &str,
        progress: u32,
    ) -> zbus::Result<()>;

    /// Emitted when a job finishes.
    #[zbus(signal)]
    async fn job_finished(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: &str,
        success: bool,
        summary: &str,
    ) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::architecture_supported;

    #[test]
    fn architecture_gating_is_keyed_by_host_architecture() {
        assert!(architecture_supported("amd64", "x86"));
        assert!(architecture_supported("amd64", "x64"));
        assert!(architecture_supported("amd64", "any"));
        assert!(!architecture_supported("amd64", "arm64"));
        assert!(architecture_supported("arm64", "arm64"));
        assert!(architecture_supported("arm64", "any"));
        // x86/x64 Windows applications are never claimed on ARM64 without a
        // tested translation layer.
        assert!(!architecture_supported("arm64", "x86"));
        assert!(!architecture_supported("arm64", "x64"));
        assert!(!architecture_supported("riscv64", "any"));
    }
}
