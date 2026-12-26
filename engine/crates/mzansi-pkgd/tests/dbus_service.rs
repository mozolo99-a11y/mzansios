//! D-Bus integration tests for mzansi-pkgd over a private `dbus-daemon` with
//! the in-memory mock backend (no host packages are touched).

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzansi_core::Service;
use mzansi_ipc::Authorizer;
use mzansi_pkgd::service::{ACTION_INSTALL, ACTION_REFRESH, ACTION_REMOVE};
use mzansi_pkgd::{MockBackend, PackageService, SignalEvent};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

struct PrivateBus {
    child: Child,
    address: String,
}

impl PrivateBus {
    fn start() -> Self {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--print-address=1", "--nofork"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("dbus-daemon must be installed for integration tests");
        let stdout = child.stdout.take().expect("dbus-daemon stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .expect("read private bus address");
        Self {
            child,
            address: line.trim().to_string(),
        }
    }

    fn connect(&self) -> Connection {
        zbus::blocking::connection::Builder::address(self.address.as_str())
            .expect("address")
            .build()
            .expect("connect to private bus")
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn temp_state(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzansi-pkgd-dbus-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create state dir");
    dir
}

struct Server {
    state_dir: PathBuf,
    signals: Receiver<SignalEvent>,
}

/// Start the package service on the private bus. The mock backend needs a
/// channel relay thread to turn service events into D-Bus signals, mirroring
/// the daemon's main loop.
fn start_service(bus: &PrivateBus, authorizer: Authorizer, hook: Option<&PathBuf>) -> Server {
    let state_dir = temp_state(&format!("{:?}", std::thread::current().id()));
    let (event_tx, event_rx) = mpsc::channel::<SignalEvent>();
    let (tap_tx, tap_rx) = mpsc::channel::<SignalEvent>();
    let hook_path = hook.cloned().unwrap_or_else(|| state_dir.join("no-hook"));
    let service = PackageService::with_backend(
        Arc::new(MockBackend::demo()),
        state_dir.clone(),
        hook_path,
        event_tx,
    )
    .with_authorizer(authorizer);
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let address = bus.address.clone();
    std::thread::spawn(move || {
        let target = Service::Packages;
        let connection = zbus::blocking::connection::Builder::address(address.as_str())
            .and_then(|builder| builder.name(target.bus_name()))
            .and_then(|builder| builder.serve_at(target.object_path(), service))
            .and_then(|builder| builder.build());
        let connection = match connection {
            Ok(connection) => {
                let _ = ready_tx.send(Ok(()));
                connection
            }
            Err(error) => {
                let _ = ready_tx.send(Err(error.to_string()));
                return;
            }
        };
        while let Ok(event) = event_rx.recv() {
            match &event {
                SignalEvent::JobChanged {
                    id,
                    state,
                    progress,
                } => {
                    let _ = connection.emit_signal(
                        None::<&str>,
                        target.object_path(),
                        target.interface_name(),
                        "JobChanged",
                        &(id.as_str(), state.as_str(), *progress),
                    );
                }
                SignalEvent::JobFinished {
                    id,
                    success,
                    summary,
                } => {
                    let _ = connection.emit_signal(
                        None::<&str>,
                        target.object_path(),
                        target.interface_name(),
                        "JobFinished",
                        &(id.as_str(), *success, summary.as_str()),
                    );
                }
            }
            let _ = tap_tx.send(event);
        }
    });
    ready_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("service thread must report readiness")
        .expect("service must start on the private bus");
    Server {
        state_dir,
        signals: tap_rx,
    }
}

fn proxy(connection: &Connection) -> Proxy<'_> {
    let target = Service::Packages;
    Proxy::new(
        connection,
        target.bus_name(),
        target.object_path(),
        target.interface_name(),
    )
    .expect("proxy")
}

fn call_string(
    proxy: &Proxy<'_>,
    method: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<String, zbus::Error> {
    let reply = proxy.call_method(method, body)?;
    Ok(reply.body().deserialize::<String>().expect("string reply"))
}

fn allow_all() -> Authorizer {
    Arc::new(|_, _| Ok(true))
}

fn deny_all(seen: Arc<Mutex<Vec<String>>>) -> Authorizer {
    Arc::new(move |_sender, action| {
        seen.lock().expect("seen lock").push(action.to_string());
        Ok(false)
    })
}

fn wait_for_success_event(server: &Server, job_id: &str, timeout: Duration) -> SignalEvent {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let event = server
            .signals
            .recv_timeout(remaining)
            .expect("job completion event");
        if let SignalEvent::JobFinished {
            id,
            success,
            summary,
        } = &event
        {
            assert_eq!(id, job_id);
            assert!(*success, "job failed: {summary}");
            return event;
        }
    }
}

#[test]
fn reads_health_metadata_search_and_rejects_bad_input() {
    let bus = PrivateBus::start();
    let _server = start_service(&bus, allow_all(), None);
    let connection = bus.connect();
    let proxy = proxy(&connection);
    let target = Service::Packages;

    let reply = proxy.call_method("Health", &()).expect("Health call");
    let health: HashMap<String, OwnedValue> = reply.body().deserialize().expect("Health body");
    let service = String::try_from(
        health
            .get("service")
            .expect("service key")
            .try_clone()
            .unwrap(),
    )
    .unwrap();
    let status = String::try_from(
        health
            .get("status")
            .expect("status key")
            .try_clone()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(service, "mzansi-pkgd");
    assert_eq!(status, "ok");

    let backends: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Backends", &()).unwrap()).unwrap();
    assert_eq!(backends["apt"]["mode"], "mock");

    let search: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Search", &("mzansi",)).unwrap()).unwrap();
    assert_eq!(search["schema"], 1);
    let names: Vec<String> = search["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"mzansi-start".to_string()));
    assert!(names.contains(&"mzansi-testpkg".to_string()));

    let error = call_string(&proxy, "Search", &("mzansi;rm -rf /",))
        .expect_err("injection query must be rejected");
    assert!(
        format!("{error:?}").contains("InvalidArgs"),
        "unexpected error: {error:?}"
    );
    let error =
        call_string(&proxy, "Search", &("-y",)).expect_err("option-like query must be rejected");
    assert!(format!("{error:?}").contains("InvalidArgs"));

    let installed: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Installed", &()).unwrap()).unwrap();
    assert!(installed["count"].as_u64().unwrap() >= 2);
    let installed_names: Vec<&str> = installed["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert!(installed_names.contains(&"bash"));

    let updates: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "UpdateSummary", &()).unwrap()).unwrap();
    assert_eq!(updates["schema"], 1);
    assert_eq!(updates["backend"], "mock");

    let error =
        call_string(&proxy, "JobStatus", &("no-such-job",)).expect_err("unknown job must fail");
    assert!(format!("{error:?}").contains("InvalidArgs"));
    assert_eq!(
        proxy
            .call_method("Health", &())
            .unwrap()
            .body()
            .deserialize::<HashMap<String, OwnedValue>>()
            .unwrap()
            .len(),
        6
    );
    let _ = target;
}

#[test]
fn install_remove_refresh_lifecycle_emits_signals_and_persists_history() {
    let bus = PrivateBus::start();
    let seen_actions = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorder = Arc::clone(&seen_actions);
    let authorizer: Authorizer = Arc::new(move |_sender, action| {
        recorder.lock().expect("seen lock").push(action.to_string());
        Ok(true)
    });
    // Pre-update hook: records the arguments it was called with.
    let state_dir = temp_state("hook");
    let hook_log = state_dir.join("hook.log");
    let hook = state_dir.join("pre-update-hook");
    fs::write(
        &hook,
        format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" >> '{}'\nexit 0\n",
            hook_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let server = start_service(&bus, authorizer, Some(&hook));

    let connection = bus.connect();
    let proxy = proxy(&connection);

    // Install
    let finished = proxy.receive_signal("JobFinished").expect("subscribe");
    let job_id = call_string(&proxy, "Install", &("mzansi-testpkg",)).expect("Install call");
    assert!(job_id.starts_with("job-"));
    // A second transaction while the first is running must be refused.
    let concurrent = call_string(&proxy, "Install", &("sl",));
    assert!(
        concurrent.is_err(),
        "concurrent transaction must be refused"
    );
    wait_for_success_event(&server, &job_id, Duration::from_secs(10));
    drop(finished);

    let status: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "JobStatus", &(job_id.as_str(),)).unwrap())
            .unwrap();
    assert_eq!(status["state"], "succeeded");
    assert_eq!(status["progress"], 100);
    assert_eq!(status["exit_code"], 0);
    assert!(
        status["summary"]
            .as_str()
            .unwrap()
            .contains("Installed mzansi-testpkg")
    );
    assert!(
        status["log_tail"]
            .as_str()
            .unwrap()
            .contains("Setting up mzansi-testpkg")
    );
    assert!(
        status["log_tail"]
            .as_str()
            .unwrap()
            .contains("pre-update snapshot hook completed")
    );
    let hook_args = fs::read_to_string(&hook_log).unwrap();
    assert_eq!(hook_args, "install mzansi-testpkg ");

    let installed: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Installed", &()).unwrap()).unwrap();
    assert!(
        installed["packages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "mzansi-testpkg")
    );

    // Job table and persisted history
    let jobs: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Jobs", &()).unwrap()).unwrap();
    assert!(
        jobs.as_array()
            .unwrap()
            .iter()
            .any(|job| job["id"] == job_id.as_str())
    );
    let history: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "History", &()).unwrap()).unwrap();
    assert_eq!(
        history.as_array().unwrap().last().unwrap()["package"],
        "mzansi-testpkg"
    );
    let history_file: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(server.state_dir.join("history.json")).unwrap())
            .unwrap();
    assert_eq!(history_file.as_array().unwrap().len(), 1);

    // Remove
    let _finished = proxy.receive_signal("JobFinished").expect("subscribe");
    let remove_id = call_string(&proxy, "Remove", &("mzansi-testpkg",)).expect("Remove call");
    wait_for_success_event(&server, &remove_id, Duration::from_secs(10));
    let installed: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Installed", &()).unwrap()).unwrap();
    assert!(
        !installed["packages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "mzansi-testpkg")
    );

    // Refresh
    let _finished = proxy.receive_signal("JobFinished").expect("subscribe");
    let refresh_id = call_string(&proxy, "RefreshCatalog", &()).expect("RefreshCatalog call");
    wait_for_success_event(&server, &refresh_id, Duration::from_secs(10));
    let refresh_status: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "JobStatus", &(refresh_id.as_str(),)).unwrap())
            .unwrap();
    assert_eq!(refresh_status["action"], "refresh");
    assert_eq!(refresh_status["state"], "succeeded");

    let actions = seen_actions.lock().unwrap().clone();
    assert_eq!(
        actions,
        vec![
            ACTION_INSTALL.to_string(),
            ACTION_INSTALL.to_string(),
            ACTION_REMOVE.to_string(),
            ACTION_REFRESH.to_string()
        ]
    );

    // Validation rules that do not depend on the backend.
    let protected =
        call_string(&proxy, "Remove", &("mzansi-pkgd",)).expect_err("protected package");
    assert!(format!("{protected:?}").contains("protected"));
    let not_installed =
        call_string(&proxy, "Remove", &("not-installed-pkg",)).expect_err("not installed");
    assert!(format!("{not_installed:?}").contains("not installed"));
    let unknown =
        call_string(&proxy, "Install", &("no-such-package",)).expect_err("unknown package");
    assert!(format!("{unknown:?}").contains("not found"));
    let bad_name = call_string(&proxy, "Install", &("--reinstall",)).expect_err("option name");
    assert!(format!("{bad_name:?}").contains("InvalidArgs"));
}

#[test]
fn denied_authorization_blocks_every_mutation() {
    let bus = PrivateBus::start();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let server = start_service(&bus, deny_all(Arc::clone(&seen)), None);
    let connection = bus.connect();
    let proxy = proxy(&connection);

    for (method, result) in [
        ("Install", call_string(&proxy, "Install", &("sl",))),
        ("Remove", call_string(&proxy, "Remove", &("mzansi-start",))),
        ("RefreshCatalog", call_string(&proxy, "RefreshCatalog", &())),
    ] {
        let error = result.expect_err(&format!("{method} must be denied"));
        let rendered = format!("{error:?}");
        assert!(
            rendered.contains("AccessDenied"),
            "{method}: unexpected error {rendered}"
        );
    }
    assert_eq!(
        seen.lock().unwrap().clone(),
        vec![
            ACTION_INSTALL.to_string(),
            ACTION_REMOVE.to_string(),
            ACTION_REFRESH.to_string()
        ]
    );
    // Read-only API remains available and no job/history was created.
    assert!(!server.state_dir.join("history.json").exists());
    let jobs: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Jobs", &()).unwrap()).unwrap();
    assert_eq!(jobs.as_array().unwrap().len(), 0);
    let installed: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Installed", &()).unwrap()).unwrap();
    assert!(
        installed["packages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "mzansi-start")
    );
    let _ = server.signals;
}

#[test]
fn failing_transaction_reports_failed_state_and_log() {
    let bus = PrivateBus::start();
    let server = start_service(&bus, allow_all(), None);
    let connection = bus.connect();
    let proxy = proxy(&connection);
    let finished = proxy.receive_signal("JobFinished").expect("subscribe");
    let job_id = call_string(&proxy, "Install", &("fail-me",)).expect("Install call");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut failed_signal = None;
    while std::time::Instant::now() < deadline {
        if let Ok(SignalEvent::JobFinished {
            id,
            success,
            summary,
        }) = server.signals.recv_timeout(Duration::from_millis(200))
        {
            failed_signal = Some((id, success, summary));
            break;
        }
    }
    let (id, success, _summary) = failed_signal.expect("failure event");
    assert_eq!(id, job_id);
    assert!(!success);
    drop(finished);
    let status: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "JobStatus", &(job_id.as_str(),)).unwrap())
            .unwrap();
    assert_eq!(status["state"], "failed");
    assert_eq!(status["exit_code"], 100);
    assert!(
        status["log_tail"]
            .as_str()
            .unwrap()
            .contains("dpkg returned an error code")
    );
    // The service is usable again after a failure.
    let _finished = proxy.receive_signal("JobFinished").expect("subscribe");
    let next_id = call_string(&proxy, "Install", &("sl",)).expect("Install after failure");
    wait_for_success_event(&server, &next_id, Duration::from_secs(10));
}
