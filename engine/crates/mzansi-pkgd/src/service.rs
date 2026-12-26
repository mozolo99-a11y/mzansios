//! Package service core: job management, history persistence, polkit
//! authorization and the `os.mzansi.Packages1` D-Bus interface.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mzansi_ipc::validate::MAX_LOG_TAIL;
use mzansi_ipc::{Authorizer, health_map, system_polkit_authorizer};
use mzansi_ipc::{
    now_rfc3339, sanitize_log_tail, unix_seconds, validate_package_name, validate_search_query,
};
use serde_json::json;
use zbus::message::Header;
use zbus::zvariant::{OwnedValue, Value};

use crate::backend::{AptBackend, PackageBackend, ProgressTracker};
use crate::model::{HistoryEntry, JobAction, JobRecord, JobState, SignalEvent};

/// polkit action required to install or upgrade packages.
pub const ACTION_INSTALL: &str = "os.mzansi.pkgd.install";
/// polkit action required to remove packages.
pub const ACTION_REMOVE: &str = "os.mzansi.pkgd.remove";
/// polkit action required to refresh the package index.
pub const ACTION_REFRESH: &str = "os.mzansi.pkgd.refresh";

/// Packages that the service refuses to remove even with authorization.
const PROTECTED_PACKAGES: &[&str] = &[
    "apt",
    "base-files",
    "bash",
    "casper",
    "dpkg",
    "grub-efi-amd64-signed",
    "linux-image-generic",
    "mzansi-cli",
    "mzansi-explorer",
    "mzansi-hwd",
    "mzansi-pkgd",
    "mzansi-release",
    "mzansi-secd",
    "mzansi-settings",
    "mzansi-start",
    "mzansi-theme",
    "network-manager",
    "plasma-desktop",
    "polkitd",
    "sddm",
    "shim-signed",
    "sudo",
    "systemd",
];

/// Whether removing `name` must be refused.
pub fn is_protected_package(name: &str) -> bool {
    PROTECTED_PACKAGES.contains(&name) || name == "libc6"
}

#[allow(dead_code)]
fn owned(value: Value<'static>) -> OwnedValue {
    OwnedValue::try_from(value).unwrap_or_else(|_| {
        OwnedValue::try_from(Value::from(String::new()))
            .expect("empty string is a valid owned value")
    })
}

#[derive(Default)]
struct JobStore {
    jobs: HashMap<String, JobRecord>,
    order: Vec<String>,
    history: Vec<HistoryEntry>,
    running: Option<String>,
    counter: u64,
}

/// Package and update service object.
pub struct PackageService {
    backend: Arc<dyn PackageBackend>,
    state_dir: PathBuf,
    hook_path: PathBuf,
    started: Instant,
    store: Arc<Mutex<JobStore>>,
    signals: Sender<SignalEvent>,
    authorizer: Authorizer,
}

fn load_history(state_dir: &Path) -> Vec<HistoryEntry> {
    fs::read_to_string(state_dir.join("history.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<HistoryEntry>>(&text).ok())
        .unwrap_or_default()
}

fn persist_history(state_dir: &Path, history: &[HistoryEntry]) {
    if let Err(error) = fs::create_dir_all(state_dir) {
        tracing::warn!(%error, dir = %state_dir.display(), "could not create pkgd state directory");
        return;
    }
    let Ok(data) = serde_json::to_vec_pretty(history) else {
        return;
    };
    let temporary = state_dir.join("history.json.tmp");
    if let Err(error) = fs::write(&temporary, data)
        .and_then(|()| fs::rename(&temporary, state_dir.join("history.json")))
    {
        tracing::warn!(%error, "could not persist pkgd history");
    }
}

impl PackageService {
    /// Create the real service (APT backend, `/var/lib/mzansi/pkgd` state).
    pub fn new_system(signals: Sender<SignalEvent>) -> Self {
        Self::with_backend(
            Arc::new(AptBackend::system_default()),
            PathBuf::from("/var/lib/mzansi/pkgd"),
            PathBuf::from("/usr/libexec/mzansi/recd-pre-update"),
            signals,
        )
    }

    /// Create a service with explicit backend, state directory and hook path.
    pub fn with_backend(
        backend: Arc<dyn PackageBackend>,
        state_dir: PathBuf,
        hook_path: PathBuf,
        signals: Sender<SignalEvent>,
    ) -> Self {
        let history = load_history(&state_dir);
        let store = JobStore {
            history,
            ..JobStore::default()
        };
        Self {
            backend,
            state_dir,
            hook_path,
            started: Instant::now(),
            store: Arc::new(Mutex::new(store)),
            signals,
            authorizer: system_polkit_authorizer(),
        }
    }

    /// Replace the authorization callback (used by D-Bus integration tests).
    #[must_use]
    pub fn with_authorizer(mut self, authorizer: Authorizer) -> Self {
        self.authorizer = authorizer;
        self
    }

    fn authorize(&self, sender: &str, action_id: &str) -> zbus::fdo::Result<()> {
        match (self.authorizer)(sender, action_id) {
            Ok(true) => Ok(()),
            Ok(false) => Err(zbus::fdo::Error::AccessDenied(format!(
                "polkit denied action {action_id}"
            ))),
            Err(error) => Err(zbus::fdo::Error::AccessDenied(format!(
                "authorization unavailable for {action_id}: {error}"
            ))),
        }
    }

    fn sender_from(header: &Header<'_>) -> zbus::fdo::Result<String> {
        header
            .sender()
            .map(ToString::to_string)
            .ok_or_else(|| zbus::fdo::Error::Failed("request has no sender".to_string()))
    }

    /// Run the optional pre-update snapshot hook (provided by mzansi-recd
    /// from M5). Its absence is recorded, never treated as success.
    fn run_pre_update_hook(&self, action: JobAction, package: &str) -> String {
        if !self.hook_path.exists() {
            return "pre-update snapshot hook not installed (mzansi-recd arrives in M5); continuing without a snapshot".to_string();
        }
        let mut command = Command::new(&self.hook_path);
        command.arg(action.as_str());
        if !package.is_empty() {
            command.arg(package);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .env("LC_ALL", "C");
        match command.output() {
            Ok(output) if output.status.success() => {
                "pre-update snapshot hook completed".to_string()
            }
            Ok(output) => format!(
                "pre-update snapshot hook failed with exit code {}",
                output.status.code().unwrap_or(-1)
            ),
            Err(error) => format!("pre-update snapshot hook could not run: {error}"),
        }
    }

    fn begin_job(
        &self,
        action: JobAction,
        package: &str,
        caller: &str,
    ) -> zbus::fdo::Result<String> {
        // Reserve the single transaction slot before running the optional
        // pre-update hook so a concurrent request cannot also start a job.
        {
            let mut store = self
                .store
                .lock()
                .map_err(|_| zbus::fdo::Error::Failed("job store is unavailable".to_string()))?;
            if let Some(running) = &store.running {
                return Err(zbus::fdo::Error::Failed(format!(
                    "another package transaction is already running ({running})"
                )));
            }
            store.running = Some("pending".to_string());
        }
        let hook_note = self.run_pre_update_hook(action, package);
        let mut store = self
            .store
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("job store is unavailable".to_string()))?;
        store.counter = store.counter.wrapping_add(1);
        let id = format!("job-{}-{}", unix_seconds(), store.counter);
        let record = JobRecord {
            id: id.clone(),
            action,
            package: package.to_string(),
            state: JobState::Running,
            phase: "starting".to_string(),
            progress: 0,
            exit_code: None,
            caller: caller.to_string(),
            started_at: now_rfc3339(),
            finished_at: None,
            log_tail: format!("{hook_note}\n"),
            summary: String::new(),
        };
        store.jobs.insert(id.clone(), record);
        store.order.push(id.clone());
        store.running = Some(id.clone());
        let _ = self.signals.send(SignalEvent::JobChanged {
            id: id.clone(),
            state: JobState::Running.as_str().to_string(),
            progress: 0,
        });
        tracing::info!(job = %id, action = action.as_str(), package, caller, "package job started");

        let backend = Arc::clone(&self.backend);
        let state = Arc::clone(&self.store);
        let signals = self.signals.clone();
        let state_dir = self.state_dir.clone();
        let job_id = id.clone();
        let package_owned = package.to_string();
        let caller_owned = caller.to_string();
        let hook_line = hook_note;

        std::thread::spawn(move || {
            let mut tracker = ProgressTracker::new(action);
            let mut log = format!("{hook_line}\n");
            let mut last_progress = 0_u32;
            let mut on_line = |line: &str| {
                let updated = tracker.on_line(line);
                log.push_str(&sanitize_log_tail(line, 500));
                log.push('\n');
                if log.len() > MAX_LOG_TAIL {
                    log = sanitize_log_tail(&log, MAX_LOG_TAIL);
                }
                if updated != last_progress {
                    last_progress = updated;
                    if let Ok(mut guard) = state.lock() {
                        if let Some(record) = guard.jobs.get_mut(&job_id) {
                            record.phase = tracker.phase().to_string();
                            record.progress = updated;
                            record.log_tail.clone_from(&log);
                        }
                    }
                    let _ = signals.send(SignalEvent::JobChanged {
                        id: job_id.clone(),
                        state: JobState::Running.as_str().to_string(),
                        progress: updated,
                    });
                }
            };
            let result = backend.run_transaction(action, &package_owned, &mut on_line);
            let (success, exit_code, summary) = match result {
                Ok(outcome) => (
                    outcome.success,
                    outcome.exit_code,
                    format!("{} ({hook_line})", outcome.summary),
                ),
                Err(error) => (false, None, format!("backend error: {error}")),
            };
            let final_state = if success {
                JobState::Succeeded
            } else {
                JobState::Failed
            };
            let finished_at = now_rfc3339();
            let final_progress = if success { 100 } else { last_progress };
            if let Ok(mut guard) = state.lock() {
                if let Some(record) = guard.jobs.get_mut(&job_id) {
                    record.state = final_state;
                    record.phase = if success {
                        "finished".to_string()
                    } else {
                        "failed".to_string()
                    };
                    record.progress = final_progress;
                    record.exit_code = exit_code;
                    record.finished_at = Some(finished_at.clone());
                    record.log_tail = sanitize_log_tail(&log, MAX_LOG_TAIL);
                    record.summary.clone_from(&summary);
                    let entry = HistoryEntry {
                        id: job_id.clone(),
                        action,
                        package: package_owned.clone(),
                        state: final_state,
                        exit_code,
                        started_at: record.started_at.clone(),
                        finished_at,
                        caller: caller_owned.clone(),
                        summary: summary.clone(),
                    };
                    guard.history.push(entry);
                    if guard.history.len() > 200 {
                        let overflow = guard.history.len() - 200;
                        guard.history.drain(0..overflow);
                    }
                    guard.running = None;
                    // Keep the in-memory job table bounded.
                    while guard.order.len() > 50 {
                        if let Some(oldest) = guard.order.first().cloned() {
                            guard.order.remove(0);
                            if guard.running.as_deref() != Some(oldest.as_str()) {
                                guard.jobs.remove(&oldest);
                            }
                        }
                    }
                    persist_history(&state_dir, &guard.history);
                }
            }
            let _ = signals.send(SignalEvent::JobChanged {
                id: job_id.clone(),
                state: final_state.as_str().to_string(),
                progress: final_progress,
            });
            let _ = signals.send(SignalEvent::JobFinished {
                id: job_id.clone(),
                success,
                summary: summary.clone(),
            });
            tracing::info!(job = %job_id, action = action.as_str(), package = %package_owned, success, summary, "package job finished");
        });

        Ok(id)
    }

    fn history_json(&self) -> String {
        let Ok(store) = self.store.lock() else {
            return "[]".to_string();
        };
        let start = store.history.len().saturating_sub(100);
        serde_json::to_string(&store.history[start..]).unwrap_or_else(|_| "[]".to_string())
    }

    fn jobs_json(&self) -> String {
        let Ok(store) = self.store.lock() else {
            return "[]".to_string();
        };
        let jobs: Vec<&JobRecord> = store
            .order
            .iter()
            .rev()
            .take(20)
            .filter_map(|id| store.jobs.get(id))
            .collect();
        serde_json::to_string(&jobs).unwrap_or_else(|_| "[]".to_string())
    }
}

#[zbus::interface(name = "os.mzansi.Packages1")]
impl PackageService {
    /// Health payload (`a{sv}`).
    async fn health(&self) -> HashMap<String, OwnedValue> {
        let running = self
            .store
            .lock()
            .ok()
            .and_then(|store| store.running.clone());
        let status = if running.is_some() { "busy" } else { "ok" };
        let detail = match running {
            Some(id) => format!("transaction {id} is running"),
            None => "ready for package transactions".to_string(),
        };
        health_map(
            "mzansi-pkgd",
            env!("CARGO_PKG_VERSION"),
            status,
            self.started.elapsed().as_secs(),
            "apt-controlled-subprocess",
            &detail,
        )
    }

    /// JSON description of available package backends.
    async fn backends(&self) -> String {
        self.backend.backends_info().to_string()
    }

    /// Search the package catalogue (validated query, results limited to 50).
    async fn search(&self, query: &str) -> zbus::fdo::Result<String> {
        let validated = validate_search_query(query).map_err(zbus::fdo::Error::InvalidArgs)?;
        let mut items = self
            .backend
            .search(&validated)
            .map_err(zbus::fdo::Error::Failed)?;
        items.truncate(50);
        Ok(json!({ "schema": 1, "query": validated, "results": items }).to_string())
    }

    /// Installed package list from the dpkg status database.
    async fn installed(&self) -> zbus::fdo::Result<String> {
        let packages = self.backend.installed().map_err(zbus::fdo::Error::Failed)?;
        let count = packages.len();
        Ok(json!({ "schema": 1, "count": count, "packages": packages }).to_string())
    }

    /// Pending update summary (`apt-get -s upgrade`; never changes packages).
    async fn update_summary(&self) -> zbus::fdo::Result<String> {
        let summary = self
            .backend
            .update_summary()
            .map_err(zbus::fdo::Error::Failed)?;
        serde_json::to_string(&summary).map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    /// Start installing a package. Requires polkit `os.mzansi.pkgd.install`.
    async fn install(
        &self,
        #[zbus(header)] header: Header<'_>,
        name: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_INSTALL)?;
        validate_package_name(name).map_err(zbus::fdo::Error::InvalidArgs)?;
        match self
            .backend
            .candidate_version(name)
            .map_err(zbus::fdo::Error::Failed)?
        {
            Some(_) => {}
            None => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "package “{name}” was not found in the configured repositories"
                )));
            }
        }
        self.begin_job(JobAction::Install, name, &sender)
    }

    /// Start removing a package. Requires polkit `os.mzansi.pkgd.remove`.
    async fn remove(
        &self,
        #[zbus(header)] header: Header<'_>,
        name: &str,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_REMOVE)?;
        validate_package_name(name).map_err(zbus::fdo::Error::InvalidArgs)?;
        if is_protected_package(name) {
            return Err(zbus::fdo::Error::InvalidArgs(format!(
                "package “{name}” is protected and cannot be removed"
            )));
        }
        let installed = self.backend.installed().map_err(zbus::fdo::Error::Failed)?;
        if !installed.iter().any(|package| package.name == name) {
            return Err(zbus::fdo::Error::InvalidArgs(format!(
                "package “{name}” is not installed"
            )));
        }
        self.begin_job(JobAction::Remove, name, &sender)
    }

    /// Refresh the package index. Requires polkit `os.mzansi.pkgd.refresh`.
    async fn refresh_catalog(
        &self,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<String> {
        let sender = Self::sender_from(&header)?;
        self.authorize(&sender, ACTION_REFRESH)?;
        self.begin_job(JobAction::Refresh, "", &sender)
    }

    /// JSON snapshot of one job.
    async fn job_status(&self, id: &str) -> zbus::fdo::Result<String> {
        let store = self
            .store
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("job store is unavailable".to_string()))?;
        let record = store
            .jobs
            .get(id)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("unknown job “{id}”")))?;
        serde_json::to_string(record).map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    /// JSON array of recent jobs (newest first, at most 20).
    async fn jobs(&self) -> String {
        self.jobs_json()
    }

    /// JSON array of persisted transaction history (newest last, at most 100).
    async fn history(&self) -> String {
        self.history_json()
    }

    /// Emitted whenever a job's state or progress changes.
    #[zbus(signal)]
    async fn job_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: &str,
        state: &str,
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
    use super::*;
    use crate::backend::MockBackend;
    use mzansi_core::Service;

    fn temp_state(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mzansi-pkgd-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create state dir");
        dir
    }

    #[test]
    fn protected_packages_are_refused() {
        for name in [
            "systemd",
            "dpkg",
            "mzansi-pkgd",
            "casper",
            "libc6",
            "plasma-desktop",
        ] {
            assert!(is_protected_package(name), "{name} should be protected");
        }
        for name in ["mzansi-testpkg", "sl", "cowsay"] {
            assert!(
                !is_protected_package(name),
                "{name} should not be protected"
            );
        }
        assert_eq!(Service::Packages.bus_name(), "os.mzansi.Packages");
        assert_eq!(ACTION_INSTALL, "os.mzansi.pkgd.install");
    }

    #[test]
    fn history_round_trips_through_disk() {
        let state = temp_state("history");
        let entry = HistoryEntry {
            id: "job-1-1".to_string(),
            action: JobAction::Install,
            package: "mzansi-testpkg".to_string(),
            state: JobState::Succeeded,
            exit_code: Some(0),
            started_at: now_rfc3339(),
            finished_at: now_rfc3339(),
            caller: ":1.42".to_string(),
            summary: "Installed mzansi-testpkg".to_string(),
        };
        persist_history(&state, std::slice::from_ref(&entry));
        let loaded = load_history(&state);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].package, "mzansi-testpkg");
        assert_eq!(loaded[0].state, JobState::Succeeded);
        let missing = load_history(&state.join("does-not-exist"));
        assert!(missing.is_empty());
    }

    #[test]
    fn mock_backend_service_exposes_metadata() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let service = PackageService::with_backend(
            Arc::new(MockBackend::demo()),
            temp_state("meta"),
            PathBuf::from("/nonexistent-hook"),
            tx,
        );
        assert!(service.history_json() == "[]");
        assert!(service.jobs_json() == "[]");
        let info = service.backend.backends_info();
        assert_eq!(info["apt"]["mode"], "mock");
    }
}
