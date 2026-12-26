//! Private-bus D-Bus integration test for `os.mzansi.Recovery1`.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzansi_recd::RecoveryService;
use mzansi_recd::backend::{CommandOutput, MountEntry, RecoveryPaths, SystemRunner};
use zbus::blocking::Proxy;
use zbus::zvariant::OwnedValue;

struct PrivateBus {
    child: Child,
    address: String,
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_bus() -> PrivateBus {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--print-address=1", "--nofork"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("dbus-daemon must be installed");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("address");
    PrivateBus {
        child,
        address: line.trim().to_string(),
    }
}

struct FakeRunner {
    snapshots_dir: PathBuf,
    calls: Mutex<Vec<Vec<String>>>,
}

impl SystemRunner for FakeRunner {
    fn run(
        &self,
        program: &str,
        args: &[String],
        envs: &[(String, String)],
        _timeout_secs: u64,
    ) -> Result<CommandOutput, String> {
        self.calls.lock().unwrap().push(args.to_vec());
        let joined = args.join(" ");
        if program.ends_with("restic") {
            if joined.contains("version") {
                return Ok(CommandOutput {
                    success: true,
                    exit_code: Some(0),
                    stdout: "restic 0.18.1\n".to_string(),
                    stderr: String::new(),
                });
            }
            if args.iter().any(|arg| arg == "init") {
                if let Some(repo) = args.get(1) {
                    let _ = fs::create_dir_all(repo);
                    let _ = fs::write(PathBuf::from(repo).join("config"), b"config");
                }
            }
            if args.iter().any(|arg| arg == "backup") {
                assert!(
                    envs.iter()
                        .any(|(key, value)| key == "RESTIC_PASSWORD" && value == "passphrase-123")
                );
                return Ok(CommandOutput {
                    success: true,
                    exit_code: Some(0),
                    stdout: "{\"message_type\":\"summary\",\"snapshot_id\":\"snap-dbus-1\"}\n"
                        .to_string(),
                    stderr: String::new(),
                });
            }
            return Ok(CommandOutput {
                success: true,
                exit_code: Some(0),
                stdout: "ok\n".to_string(),
                stderr: String::new(),
            });
        }
        if program.ends_with("btrfs") {
            return Ok(CommandOutput {
                success: true,
                exit_code: Some(0),
                stdout: if joined.contains("--version") {
                    "btrfs-progs v6.17\n".to_string()
                } else {
                    "ok\n".to_string()
                },
                stderr: String::new(),
            });
        }
        if program.ends_with("tar") {
            if let Some(index) = args.iter().position(|arg| arg == "-czf") {
                if let Some(path) = args.get(index + 1) {
                    let _ = fs::write(path, b"bundle");
                }
            }
            return Ok(CommandOutput {
                success: true,
                exit_code: Some(0),
                stdout: "tar 1.35\n".to_string(),
                stderr: String::new(),
            });
        }
        Ok(CommandOutput {
            success: true,
            exit_code: Some(0),
            stdout: "sample output\n".to_string(),
            stderr: String::new(),
        })
    }

    fn root_filesystem(&self) -> Result<String, String> {
        Ok("btrfs".to_string())
    }

    fn mount_entries(&self) -> Result<Vec<MountEntry>, String> {
        Ok(vec![
            MountEntry {
                mount_point: "/".to_string(),
                fstype: "btrfs".to_string(),
            },
            MountEntry {
                mount_point: self.snapshots_dir.to_string_lossy().into_owned(),
                fstype: "btrfs".to_string(),
            },
        ])
    }
}

#[test]
fn recovery_service_enforces_authorization_and_answers_over_dbus() {
    let base = std::env::temp_dir().join(format!("mzansi-recd-dbus-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("snapshots")).unwrap();
    fs::create_dir_all(base.join("source")).unwrap();
    fs::write(base.join("source/data.txt"), b"dbus backup test data").unwrap();
    let paths = RecoveryPaths {
        snapshots_dir: base.join("snapshots"),
        state_dir: base.join("state"),
        diagnostics_dir: base.join("diagnostics"),
        root: PathBuf::from("/"),
        btrfs_bin: PathBuf::from("/usr/bin/btrfs"),
        restic_bin: PathBuf::from("/usr/bin/restic"),
        tar_bin: PathBuf::from("/usr/bin/tar"),
        mzansi_bin: PathBuf::from("/usr/bin/mzansi"),
        journalctl_bin: PathBuf::from("/usr/bin/journalctl"),
    };
    let runner = Arc::new(FakeRunner {
        snapshots_dir: paths.snapshots_dir.clone(),
        calls: Mutex::new(Vec::new()),
    });
    let allowed = Arc::new(AtomicBool::new(false));
    let allowed_clone = Arc::clone(&allowed);
    let authorizer: mzansi_ipc::Authorizer =
        Arc::new(move |_sender, _action| Ok(allowed_clone.load(Ordering::SeqCst)));
    let service =
        RecoveryService::with_runner(paths.clone(), Arc::clone(&runner) as Arc<dyn SystemRunner>)
            .with_authorizer(authorizer);
    let bus = start_bus();
    let address = bus.address.clone();
    std::thread::spawn(move || {
        let _connection = zbus::blocking::connection::Builder::address(address.as_str())
            .and_then(|builder| builder.name("os.mzansi.Recovery"))
            .and_then(|builder| builder.serve_at("/os/mzansi/Recovery", service))
            .and_then(|builder| builder.build())
            .expect("private recovery service starts");
        loop {
            std::thread::sleep(Duration::from_secs(60));
        }
    });
    let connection = zbus::blocking::connection::Builder::address(bus.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let proxy = loop {
        if let Ok(reply) = connection.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &("os.mzansi.Recovery",),
        ) {
            if reply.body().deserialize::<bool>().unwrap_or(false) {
                break Proxy::new(
                    &connection,
                    "os.mzansi.Recovery",
                    "/os/mzansi/Recovery",
                    "os.mzansi.Recovery1",
                )
                .unwrap();
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let reply = proxy.call_method("Health", &()).unwrap();
    let health: std::collections::HashMap<String, OwnedValue> = reply.body().deserialize().unwrap();
    assert_eq!(
        String::try_from(health.get("service").unwrap().try_clone().unwrap()).unwrap(),
        "mzansi-recd"
    );
    assert_eq!(
        String::try_from(health.get("status").unwrap().try_clone().unwrap()).unwrap(),
        "ok"
    );
    let status: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method("Status", &())
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(status["root_filesystem"], "btrfs");
    assert_eq!(status["snapshot_ready"], true);
    assert_eq!(status["boot_repair"]["available"], false);
    // Unauthorized requests are refused with polkit-style AccessDenied.
    let denied = proxy.call_method("CreateSnapshot", &("before update",));
    assert!(
        denied.is_err(),
        "snapshot must be denied while authorization is off"
    );
    let err = denied.unwrap_err().to_string();
    assert!(
        err.contains("AccessDenied") || err.contains("polkit denied"),
        "{err}"
    );
    assert!(!paths.state_dir.join("recovery-state.json").exists());
    // Authorized snapshot, backup, diagnostics and M6 hook fail-closed.
    allowed.store(true, Ordering::SeqCst);
    let created: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method("CreateSnapshot", &("before update",))
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    let name = created["snapshot"]["name"].as_str().unwrap().to_string();
    let snapshots: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method("Snapshots", &())
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(snapshots["snapshots"][0]["name"], name);
    let pruned = proxy.call_method("PruneSnapshot", &(name.as_str(),));
    assert!(pruned.is_ok());
    let repo = base.join("repo");
    let source = base.join("source");
    let backup: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method(
                "CreateBackup",
                &(
                    serde_json::json!([source]).to_string().as_str(),
                    repo.to_string_lossy().as_ref(),
                    "passphrase-123",
                ),
            )
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(backup["snapshot_id"], "snap-dbus-1");
    let target = base.join("restore");
    let restored = proxy.call_method(
        "RestoreBackup",
        &(
            repo.to_string_lossy().as_ref(),
            target.to_string_lossy().as_ref(),
            "passphrase-123",
        ),
    );
    assert!(restored.is_ok());
    let diagnostics: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method("CreateDiagnostics", &())
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    assert!(PathBuf::from(diagnostics["path"].as_str().unwrap()).is_file());
    let boot_status: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method("BootRepairStatus", &())
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(boot_status["boot_repair"]["available"], false);
    let repair = proxy.call_method("RepairBoot", &());
    assert!(
        repair.is_err(),
        "boot repair stays disabled until M6 validation"
    );
    let history: serde_json::Value = serde_json::from_str(
        &proxy
            .call_method("History", &())
            .unwrap()
            .body()
            .deserialize::<String>()
            .unwrap(),
    )
    .unwrap();
    assert!(
        history["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["action"] == "backup" && entry["success"] == true)
    );
    assert!(
        !serde_json::to_string(&history)
            .unwrap()
            .contains("passphrase-123")
    );
    let calls = runner.calls.lock().unwrap().clone();
    assert!(
        !calls
            .iter()
            .any(|args| args.iter().any(|arg| arg.contains("passphrase-123")))
    );
    let _ = fs::remove_dir_all(&base);
}
