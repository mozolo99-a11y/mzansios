//! End-to-end service test over a private session `dbus-daemon` using a fake
//! sandbox runner. The fake runner mimics only what the real Wine installer
//! creates inside the per-app prefix; all registry, discovery, desktop,
//! permission, supervision and D-Bus logic under test is the real code.

// The in-project M4 EXE/MSI fixtures are x86 Windows binaries and the only
// packaged Wine runtime is amd64; on other host architectures the service
// correctly refuses them, so this fixture-specific integration test runs on
// x86_64 hosts only. Architecture gating itself is covered by unit tests in
// src/service.rs.
#![cfg(target_arch = "x86_64")]

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mzansi_appd::service::{AppPaths, AppsService, SignalEvent};
use mzansi_appd::supervisor::{ScopeRequest, ScopeResult, ScopeRunner};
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

#[derive(Default)]
struct FakeRunner {
    calls: Mutex<Vec<ScopeRequest>>,
    stops: Mutex<Vec<String>>,
}

fn app_home_from_argv(argv: &[String]) -> Option<PathBuf> {
    argv.windows(3)
        .find(|window| window[0] == "--bind" && window[2] == "/home/user")
        .map(|window| PathBuf::from(&window[1]))
}

fn prefix_from_argv(argv: &[String]) -> Option<PathBuf> {
    argv.windows(3)
        .find(|window| window[0] == "--bind" && window[2] == "/home/user/.wine")
        .map(|window| PathBuf::from(&window[1]))
}

fn touch(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, data).unwrap();
}

impl ScopeRunner for FakeRunner {
    fn run(&self, request: &ScopeRequest, cancel: &AtomicBool) -> Result<ScopeResult, String> {
        self.calls.lock().unwrap().push(request.clone());
        if cancel.load(Ordering::SeqCst) {
            return Ok(ScopeResult {
                cancelled: true,
                timed_out: false,
                exit_code: None,
                detail: "cancelled".to_string(),
            });
        }
        let command: Vec<&str> = request
            .argv
            .iter()
            .skip_while(|argument| argument.as_str() != "--")
            .skip(1)
            .map(String::as_str)
            .collect();
        let joined = command.join(" ");
        if joined.contains("--slow-installer") {
            for _ in 0..200 {
                if cancel.load(Ordering::SeqCst) {
                    return Ok(ScopeResult {
                        cancelled: true,
                        timed_out: false,
                        exit_code: None,
                        detail: "cancelled by user; sandbox cgroup stopped".to_string(),
                    });
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            return Err("slow installer was not cancelled".to_string());
        }
        if joined.contains("wineboot") {
            return Ok(ScopeResult {
                cancelled: false,
                timed_out: false,
                exit_code: Some(0),
                detail: "prefix initialised".to_string(),
            });
        }
        if app_home_from_argv(&request.argv).is_none() {
            return Err("fake runner could not locate the app home bind".to_string());
        }
        let Some(prefix_root) = prefix_from_argv(&request.argv) else {
            return Err("fake runner could not locate the prefix bind".to_string());
        };
        if joined.contains("uninstall.exe") {
            let prefix = prefix_root.join("drive_c/users/alice/AppData/Local/MzansiDemo");
            let _ = fs::remove_file(prefix.join("mzansi-demo-app.exe"));
            return Ok(ScopeResult {
                cancelled: false,
                timed_out: false,
                exit_code: Some(0),
                detail: "vendor uninstaller completed".to_string(),
            });
        }
        if joined.contains("msiexec") {
            touch(
                &prefix_root
                    .join("drive_c/users/alice/AppData/Local/MzansiDemoMsi/mzansi-msi-app.exe"),
                b"MZ fake msi app",
            );
            return Ok(ScopeResult {
                cancelled: false,
                timed_out: false,
                exit_code: Some(0),
                detail: "msi installed".to_string(),
            });
        }
        if joined.contains("/input/installer.exe") {
            let install = prefix_root.join("drive_c/users/alice/AppData/Local/MzansiDemo");
            touch(&install.join("mzansi-demo-app.exe"), b"MZ fake app");
            touch(&install.join("uninstall.exe"), b"MZ fake uninstaller");
            touch(&install.join("data/payload.txt"), b"payload");
            let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../fixtures/m4/dist/mzansi-demo.lnk");
            if let Ok(link) = fs::read(&fixture) {
                touch(
                    &prefix_root.join("drive_c/users/alice/AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Mzansi Demo/Mzansi Demo.lnk"),
                    &link,
                );
            }
            return Ok(ScopeResult {
                cancelled: false,
                timed_out: false,
                exit_code: Some(0),
                detail: "installer completed".to_string(),
            });
        }
        // Launch / ordinary application scope exits immediately.
        Ok(ScopeResult {
            cancelled: false,
            timed_out: false,
            exit_code: Some(0),
            detail: "application exited".to_string(),
        })
    }

    fn stop(&self, unit: &str) {
        self.stops.lock().unwrap().push(unit.to_string());
    }
}

struct TestEnv {
    base: PathBuf,
    home: PathBuf,
    exe: PathBuf,
    msi: PathBuf,
    paths: AppPaths,
    runner: Arc<FakeRunner>,
}

impl TestEnv {
    fn new(name: &str) -> Self {
        let base =
            std::env::temp_dir().join(format!("mzansi-appd-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let home = base.join("home");
        fs::create_dir_all(home.join("Downloads")).unwrap();
        fs::create_dir_all(home.join("Documents")).unwrap();
        fs::create_dir_all(home.join("Desktop")).unwrap();
        let runtime_root = base.join("runtime");
        let runtime = runtime_root.join("wine-10.0-amd64");
        fs::create_dir_all(&runtime).unwrap();
        fs::write(
            runtime.join("runtime.json"),
            br#"{"schema":1,"id":"wine-10.0-amd64","wine_version":"10.0","host_architecture":"amd64","components":["wine64","libwine","wow64"],"notes":"test runtime"}"#,
        )
        .unwrap();
        let compat = base.join("compat-db.json");
        fs::write(
            &compat,
            br#"{"schema":1,"generated_at":"2026-12-26","entries":[]}"#,
        )
        .unwrap();
        let paths = AppPaths::for_home(&home, &runtime_root, &compat).unwrap();
        let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/m4/dist");
        let exe = home.join("Downloads/mzansi-demo-setup.exe");
        let msi = home.join("Downloads/mzansi-demo.msi");
        fs::copy(fixture_dir.join("mzansi-demo-setup.exe"), &exe).unwrap();
        fs::copy(fixture_dir.join("mzansi-demo.msi"), &msi).unwrap();
        Self {
            base,
            home,
            exe,
            msi,
            paths,
            runner: Arc::new(FakeRunner::default()),
        }
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn call_string(
    proxy: &Proxy<'_>,
    method: &str,
    args: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> String {
    let reply = proxy.call_method(method, args).expect(method);
    reply.body().deserialize::<String>().expect("string reply")
}

fn wait_job(proxy: &Proxy<'_>, id: &str) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let text = call_string(proxy, "JobStatus", &(id,));
        let job: serde_json::Value = serde_json::from_str(&text).unwrap();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            return job;
        }
        assert!(Instant::now() < deadline, "job {id} did not finish: {job}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn install_launch_isolate_and_uninstall_round_trip_over_dbus() {
    let env = TestEnv::new("e2e");
    let bus = start_bus();
    let (tx, rx) = std::sync::mpsc::channel::<SignalEvent>();
    let service = AppsService::with_runner(
        env.paths.clone(),
        Arc::clone(&env.runner) as Arc<dyn ScopeRunner>,
        tx,
    )
    .expect("service");
    let address = bus.address.clone();
    std::thread::spawn(move || {
        let _connection = zbus::blocking::connection::Builder::address(address.as_str())
            .and_then(|builder| builder.name("os.mzansi.Apps"))
            .and_then(|builder| builder.serve_at("/os/mzansi/Apps", service))
            .and_then(|builder| builder.build())
            .expect("private service starts");
        loop {
            std::thread::sleep(Duration::from_secs(60));
        }
    });
    let connection = zbus::blocking::connection::Builder::address(bus.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let mut ready = false;
    for _ in 0..50 {
        if Proxy::new(
            &connection,
            "os.mzansi.Apps",
            "/os/mzansi/Apps",
            "os.mzansi.Apps1",
        )
        .is_ok()
        {
            if let Ok(reply) = connection.call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "NameHasOwner",
                &("os.mzansi.Apps",),
            ) {
                if reply.body().deserialize::<bool>().unwrap_or(false) {
                    ready = true;
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(ready, "service did not claim os.mzansi.Apps");
    let proxy = Proxy::new(
        &connection,
        "os.mzansi.Apps",
        "/os/mzansi/Apps",
        "os.mzansi.Apps1",
    )
    .unwrap();

    // Health and runtime catalogue.
    let reply = proxy.call_method("Health", &()).unwrap();
    let health: std::collections::HashMap<String, OwnedValue> = reply.body().deserialize().unwrap();
    assert_eq!(
        String::try_from(health.get("service").unwrap().try_clone().unwrap()).unwrap(),
        "mzansi-appd"
    );
    assert_eq!(
        u32::try_from(health.get("applications").unwrap().try_clone().unwrap()).unwrap(),
        0
    );
    let runtimes: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Runtimes", &())).unwrap();
    assert_eq!(runtimes["default_runtime_id"], "wine-10.0-amd64");
    assert_eq!(runtimes["runtimes"][0]["compatible_with_host"], true);
    assert_eq!(runtimes["compatibility_database"]["entries"], 0);

    // Inspection is side-effect free and honest about signatures/compatibility.
    let inspect: serde_json::Value = serde_json::from_str(&call_string(
        &proxy,
        "Inspect",
        &(env.exe.to_string_lossy().as_ref(),),
    ))
    .unwrap();
    assert_eq!(inspect["kind"], "exe");
    assert_eq!(inspect["architecture"], "x86");
    assert_eq!(inspect["signature"]["state"], "unsigned");
    assert_eq!(inspect["signature"]["cryptographically_verified"], false);
    assert_eq!(inspect["requires_consent"], true);
    assert_eq!(inspect["consent_reason"], "unsigned");
    assert_eq!(inspect["compatibility"]["status"], "untested");
    assert_eq!(inspect["runtime"]["available"], true);
    assert_eq!(inspect["architecture_supported"], true);
    assert!(env.paths.registry_db.exists());
    assert!(call_string(&proxy, "ListApps", &()).contains("[]"));

    // Rejected without explicit consent for an unsigned installer; nothing is registered.
    let options = serde_json::json!({"allow_unsigned": false}).to_string();
    let job_id = call_string(
        &proxy,
        "Install",
        &(env.exe.to_string_lossy().as_ref(), options.as_str()),
    );
    let job = wait_job(&proxy, &job_id);
    assert_eq!(job["state"], "failed");
    assert!(
        job["summary"]
            .as_str()
            .unwrap()
            .to_ascii_lowercase()
            .contains("consent"),
        "{job}"
    );
    assert!(
        job["detail"]
            .as_str()
            .unwrap()
            .contains("allow_unsigned=true"),
        "{job}"
    );
    assert!(call_string(&proxy, "ListApps", &()).contains("[]"));
    assert!(!env.paths.apps_root.join("mzansi-7b582bd9532f").exists());
    assert!(
        env.runner.calls.lock().unwrap().is_empty(),
        "no sandbox may start without consent"
    );

    // Explicit consent: install the EXE; discovery, registration and desktop files happen.
    let options = serde_json::json!({"allow_unsigned": true, "desktop_shortcut": true}).to_string();
    let job_id = call_string(
        &proxy,
        "Install",
        &(env.exe.to_string_lossy().as_ref(), options.as_str()),
    );
    let job = wait_job(&proxy, &job_id);
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["progress"], 100);
    let apps: Vec<serde_json::Value> =
        serde_json::from_str(&call_string(&proxy, "ListApps", &())).unwrap();
    assert_eq!(apps.len(), 1);
    let app = &apps[0];
    assert_eq!(app["app_id"], "mzansi-7b582bd9532f");
    assert_eq!(app["display_name"], "Mzansi Demo");
    assert_eq!(app["installer_type"], "exe");
    assert_eq!(app["architecture"], "x86");
    assert_eq!(app["signature_state"], "unsigned");
    assert_eq!(app["network"], false);
    assert_eq!(
        app["executable"],
        "drive_c/users/alice/AppData/Local/MzansiDemo/mzansi-demo-app.exe"
    );
    assert_eq!(
        app["uninstaller"],
        "drive_c/users/alice/AppData/Local/MzansiDemo/uninstall.exe"
    );
    assert!(app["prefix_size_bytes"].as_u64().unwrap() > 0);
    let app_id = app["app_id"].as_str().unwrap().to_string();
    assert_eq!(job["app_id"], app_id);
    let desktop = env.paths.desktop_file(&app_id);
    let desktop_text = fs::read_to_string(&desktop).expect("desktop entry");
    assert!(desktop_text.contains("Exec=mzansi-launch mzansi-7b582bd9532f %f"));
    assert!(desktop_text.contains("Name=Mzansi Demo"));
    let shortcut = env.paths.desktop_shortcut_file("Mzansi Demo");
    assert!(shortcut.is_file());
    assert!(
        fs::read_to_string(&shortcut)
            .unwrap()
            .contains("Exec=mzansi-launch")
    );
    assert!(
        env.paths
            .prefix_dir(&app_id)
            .join("drive_c/users/alice/AppData/Local/MzansiDemo/mzansi-demo-app.exe")
            .is_file()
    );

    // Install the MSI fixture too; its product metadata names it.
    let inspect_msi: serde_json::Value = serde_json::from_str(&call_string(
        &proxy,
        "Inspect",
        &(env.msi.to_string_lossy().as_ref(),),
    ))
    .unwrap();
    assert_eq!(inspect_msi["kind"], "msi");
    assert_eq!(inspect_msi["metadata"]["product_name"], "Mzansi Demo MSI");
    let options = serde_json::json!({"allow_unsigned": true}).to_string();
    let msi_job = call_string(
        &proxy,
        "Install",
        &(env.msi.to_string_lossy().as_ref(), options.as_str()),
    );
    let msi_result = wait_job(&proxy, &msi_job);
    assert_eq!(msi_result["state"], "succeeded", "{msi_result}");
    let apps: Vec<serde_json::Value> =
        serde_json::from_str(&call_string(&proxy, "ListApps", &())).unwrap();
    assert_eq!(apps.len(), 2);
    assert!(
        apps.iter()
            .any(|app| app["display_name"] == "Mzansi Demo MSI" && app["installer_type"] == "msi")
    );
    // Sandbox argv for the EXE install: bwrap with unshared namespaces, network denied, no host home.
    let calls = env.runner.calls.lock().unwrap().clone();
    let installer_call = calls
        .iter()
        .find(|call| {
            call.argv
                .iter()
                .any(|argument| argument == "/input/installer.exe")
        })
        .expect("installer scope");
    assert_eq!(installer_call.argv[0], "/usr/bin/bwrap");
    assert!(installer_call.argv.contains(&"--unshare-all".to_string()));
    assert!(!installer_call.argv.contains(&"--share-net".to_string()));
    assert!(
        !installer_call
            .argv
            .iter()
            .any(|argument| argument == env.home.to_string_lossy().as_ref())
    );
    assert!(
        !installer_call
            .argv
            .iter()
            .any(|argument| argument.contains("dbus"))
    );
    assert!(
        installer_call
            .argv
            .windows(3)
            .any(|window| window[0] == "--ro-bind" && window[2] == "/input/installer.exe")
    );
    assert!(
        Path::new(&installer_call.unit)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("scope"))
    );

    // Launch from the desktop entry path: mzansi-appd builds the sandbox and runs it.
    let launch_text = call_string(&proxy, "Launch", &(app_id.as_str(), ""));
    let launch: serde_json::Value = serde_json::from_str(&launch_text).unwrap();
    assert_eq!(
        launch["unit"].as_str().unwrap(),
        format!("mzansi-run-{app_id}-4.scope")
    );
    let launch_job = wait_job(&proxy, launch["job_id"].as_str().unwrap());
    assert_eq!(launch_job["state"], "succeeded", "{launch_job}");
    let calls = env.runner.calls.lock().unwrap().clone();
    let launch_call = calls.last().unwrap();
    assert!(launch_call.argv.contains(&"--unshare-all".to_string()));
    assert!(!launch_call.argv.contains(&"--share-net".to_string()));
    let separator = launch_call
        .argv
        .iter()
        .position(|argument| argument == "--")
        .unwrap();
    assert_eq!(launch_call.argv[separator + 1], "/usr/bin/wine64");
    assert!(
        launch_call.argv[separator + 2].starts_with(
            "Z:\\home\\user\\.wine\\drive_c\\users\\alice\\AppData\\Local\\MzansiDemo\\"
        )
    );

    // Folder grant + file association argument; files outside grants are refused.
    let documents = env.home.join("Documents");
    let report = documents.join("report.txt");
    fs::write(&report, b"hello").unwrap();
    proxy
        .call_method(
            "GrantFolder",
            &(
                app_id.as_str(),
                documents.to_string_lossy().as_ref(),
                "Documents",
            ),
        )
        .unwrap();
    let app_text = call_string(&proxy, "App", &(app_id.as_str(),));
    let app_json: serde_json::Value = serde_json::from_str(&app_text).unwrap();
    assert_eq!(app_json["grants"][0]["windows_dir"], "Documents");
    let launch_text = call_string(
        &proxy,
        "Launch",
        &(app_id.as_str(), report.to_string_lossy().as_ref()),
    );
    let launch: serde_json::Value = serde_json::from_str(&launch_text).unwrap();
    let launch_job = wait_job(&proxy, launch["job_id"].as_str().unwrap());
    assert_eq!(launch_job["state"], "succeeded");
    let calls = env.runner.calls.lock().unwrap().clone();
    let launch_call = calls.last().unwrap();
    let separator = launch_call
        .argv
        .iter()
        .position(|argument| argument == "--")
        .unwrap();
    assert_eq!(
        launch_call.argv[separator + 3],
        "Z:\\home\\user\\Documents\\report.txt"
    );
    assert!(
        launch_call
            .argv
            .windows(3)
            .any(|window| window[0] == "--bind"
                && window[1] == documents.to_string_lossy()
                && window[2] == "/home/user/Documents")
    );
    // A file outside the granted folder is refused before any job is created.
    let secret = env.home.join("secret.txt");
    fs::write(&secret, b"secret").unwrap();
    let refused = proxy.call_method(
        "Launch",
        &(app_id.as_str(), secret.to_string_lossy().as_ref()),
    );
    assert!(refused.is_err(), "launching an ungranted file must fail");
    // Granting the home directory itself is refused.
    let refused = proxy.call_method(
        "GrantFolder",
        &(
            app_id.as_str(),
            env.home.to_string_lossy().as_ref(),
            "Documents",
        ),
    );
    assert!(refused.is_err(), "granting the home directory must fail");
    // Hidden configuration/credential directories (and children) are refused.
    for hidden in [".ssh", ".config", ".local/share/secret"] {
        let hidden_dir = env.home.join(hidden);
        fs::create_dir_all(&hidden_dir).unwrap();
        let refused = proxy.call_method(
            "GrantFolder",
            &(
                app_id.as_str(),
                hidden_dir.to_string_lossy().as_ref(),
                "Documents",
            ),
        );
        assert!(
            refused.is_err(),
            "granting hidden directory {hidden} must fail"
        );
    }
    // Network is opt-in.
    proxy
        .call_method("SetNetwork", &(app_id.as_str(), true))
        .unwrap();
    let launch_text = call_string(&proxy, "Launch", &(app_id.as_str(), ""));
    let launch: serde_json::Value = serde_json::from_str(&launch_text).unwrap();
    let launch_job = wait_job(&proxy, launch["job_id"].as_str().unwrap());
    assert_eq!(launch_job["state"], "succeeded");
    let calls = env.runner.calls.lock().unwrap().clone();
    assert!(
        calls
            .last()
            .unwrap()
            .argv
            .contains(&"--share-net".to_string())
    );
    proxy
        .call_method("SetNetwork", &(app_id.as_str(), false))
        .unwrap();

    // Cancel a running installer: it is stopped and leaves no app, prefix or desktop file.
    let cancel_app_id = "mzansi-4e335d5e2f0b";
    let msi_bytes = fs::read(&env.msi).unwrap();
    let _ = (cancel_app_id, msi_bytes);
    let options =
        serde_json::json!({"allow_unsigned": true, "installer_args": ["--slow-installer"]})
            .to_string();
    // Use a copied EXE with a modified tail so its hash yields a distinct app id,
    // exercising cancellation on an install that has not registered anything yet.
    let cancel_installer = env.home.join("Downloads/cancel-me.exe");
    let mut data = fs::read(&env.exe).unwrap();
    data.extend_from_slice(b"mzansi-cancel-test");
    fs::write(&cancel_installer, &data).unwrap();
    let cancel_job = call_string(
        &proxy,
        "Install",
        &(
            cancel_installer.to_string_lossy().as_ref(),
            options.as_str(),
        ),
    );
    // Wait until the installer scope is running (past wineboot).
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let job: serde_json::Value =
            serde_json::from_str(&call_string(&proxy, "JobStatus", &(cancel_job.as_str(),)))
                .unwrap();
        if job["phase"] == "running installer" && job["unit"].is_string() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "installer never reached running phase: {job}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let reply = proxy
        .call_method("Cancel", &(cancel_job.as_str(),))
        .unwrap();
    assert!(reply.body().deserialize::<bool>().unwrap());
    let cancelled = wait_job(&proxy, &cancel_job);
    assert_eq!(cancelled["state"], "cancelled", "{cancelled}");
    assert_eq!(cancelled["progress"], 42);
    assert_eq!(
        call_string(&proxy, "ListApps", &())
            .matches("mzansi-4e335d5e2f0b")
            .count(),
        0
    );
    let apps: Vec<serde_json::Value> =
        serde_json::from_str(&call_string(&proxy, "ListApps", &())).unwrap();
    assert_eq!(apps.len(), 2, "cancelled install must not register an app");
    // No staging directory remains.
    let staging = env.paths.apps_root.join(".staging");
    let remaining = fs::read_dir(&staging)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(
        remaining, 0,
        "staging directory must be cleaned after cancel"
    );
    // No prefix/home for the cancelled hash.
    for entry in fs::read_dir(&env.paths.apps_root).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        assert!(
            name == "registry.db"
                || name == ".jobs"
                || name == ".staging"
                || apps.iter().any(|app| app["app_id"] == name.as_str()),
            "unexpected leftover directory {name}"
        );
    }

    // Uninstall via the vendor uninstaller, then the MSI app via explicit deletion.
    let options = serde_json::json!({"uninstaller_args": ["/S"]}).to_string();
    let uninstall_job = call_string(&proxy, "Uninstall", &(app_id.as_str(), options.as_str()));
    let uninstall_result = wait_job(&proxy, &uninstall_job);
    assert_eq!(uninstall_result["state"], "succeeded", "{uninstall_result}");
    assert!(!env.paths.prefix_dir(&app_id).exists());
    assert!(!env.paths.desktop_file(&app_id).exists());
    assert!(!env.paths.desktop_shortcut_file("Mzansi Demo").exists());
    let apps: Vec<serde_json::Value> =
        serde_json::from_str(&call_string(&proxy, "ListApps", &())).unwrap();
    assert_eq!(apps.len(), 1);
    let msi_app_id = apps[0]["app_id"].as_str().unwrap().to_string();
    let uninstall_job = call_string(
        &proxy,
        "Uninstall",
        &(msi_app_id.as_str(), "{\"delete_only\":true}"),
    );
    let uninstall_result = wait_job(&proxy, &uninstall_job);
    assert_eq!(uninstall_result["state"], "succeeded", "{uninstall_result}");
    assert!(call_string(&proxy, "ListApps", &()).contains("[]"));
    let history: Vec<serde_json::Value> =
        serde_json::from_str(&call_string(&proxy, "InstallHistory", &())).unwrap();
    assert!(history.iter().any(|record| record["state"] == "succeeded"));
    assert!(history.iter().any(|record| record["state"] == "failed"));
    assert!(history.iter().any(|record| record["state"] == "cancelled"));

    // Signals were emitted for jobs by the service's channel.
    let mut events = Vec::new();
    while let Ok(event) = rx.try_recv() {
        events.push(event);
    }
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SignalEvent::JobFinished { success: true, .. }))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SignalEvent::JobFinished { success: false, .. }))
    );
}
