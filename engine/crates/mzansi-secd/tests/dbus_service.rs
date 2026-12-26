//! D-Bus integration tests for mzansi-secd over a private `dbus-daemon`,
//! using fixture roots and a fake ufw binary (no host state is changed).

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use mzansi_core::Service;
use mzansi_ipc::Authorizer;
use mzansi_secd::SecurityService;
use mzansi_secd::interface::{ACTION_FIREWALL_DISABLE, ACTION_FIREWALL_ENABLE};
use mzansi_secd::status::Roots;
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
            .expect("dbus-daemon must be installed");
        let stdout = child.stdout.take().expect("stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("address");
        Self {
            child,
            address: line.trim().to_string(),
        }
    }

    fn connect(&self) -> Connection {
        zbus::blocking::connection::Builder::address(self.address.as_str())
            .expect("address")
            .build()
            .expect("connect")
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fixture(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("mzansi-secd-dbus-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("fixture dir");
    root
}

fn write(root: &std::path::Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).unwrap();
    fs::write(path, contents).unwrap();
}

fn start_service(bus: &PrivateBus, authorizer: Authorizer, root: PathBuf) -> PathBuf {
    let ufw = root.join("usr/sbin/ufw");
    fs::create_dir_all(ufw.parent().unwrap()).unwrap();
    let ufw_log = root.join("ufw.log");
    fs::write(
        &ufw,
        format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" >> '{}'\nexit 0\n",
            ufw_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&ufw, fs::Permissions::from_mode(0o755)).unwrap();
    let roots = Roots {
        sys: root.join("sys"),
        etc: root.join("etc"),
        ufw_bin: ufw,
    };
    let service = SecurityService::with_roots(roots).with_authorizer(authorizer);
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let address = bus.address.clone();
    std::thread::spawn(move || {
        let target = Service::Security;
        let connection = zbus::blocking::connection::Builder::address(address.as_str())
            .and_then(|builder| builder.name(target.bus_name()))
            .and_then(|builder| builder.serve_at(target.object_path(), service))
            .and_then(|builder| builder.build());
        match connection {
            Ok(_connection) => {
                let _ = ready_tx.send(Ok(()));
                loop {
                    std::thread::sleep(Duration::from_secs(60));
                }
            }
            Err(error) => {
                let _ = ready_tx.send(Err(error.to_string()));
            }
        }
    });
    ready_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("ready")
        .expect("server starts");
    ufw_log
}

fn proxy(connection: &Connection) -> Proxy<'_> {
    let target = Service::Security;
    Proxy::new(
        connection,
        target.bus_name(),
        target.object_path(),
        target.interface_name(),
    )
    .expect("proxy")
}

fn call_string(proxy: &Proxy<'_>, method: &str) -> Result<String, zbus::Error> {
    let reply = proxy.call_method(method, &())?;
    Ok(reply.body().deserialize::<String>().expect("string reply"))
}

#[test]
fn status_and_health_reflect_fixture_state() {
    let bus = PrivateBus::start();
    let root = fixture("status");
    write(&root, "sys/module/apparmor/parameters/enabled", "Y\n");
    write(
        &root,
        "sys/kernel/security/apparmor/profiles",
        "/usr/bin/mzansi-hwd (enforce)\n/usr/bin/mzansi-secd (enforce)\n",
    );
    write(&root, "etc/ufw/ufw.conf", "ENABLED=no\n");
    write(&root, "etc/default/ufw", "DEFAULT_INPUT_POLICY=\"DROP\"\n");
    let _log = start_service(&bus, Arc::new(|_, _| Ok(false)), root);
    let connection = bus.connect();
    let proxy = proxy(&connection);

    let reply = proxy.call_method("Health", &()).unwrap();
    let health: HashMap<String, OwnedValue> = reply.body().deserialize().unwrap();
    assert_eq!(
        String::try_from(health.get("service").unwrap().try_clone().unwrap()).unwrap(),
        "mzansi-secd"
    );
    assert_eq!(
        String::try_from(health.get("status").unwrap().try_clone().unwrap()).unwrap(),
        "ok"
    );

    let status: serde_json::Value =
        serde_json::from_str(&call_string(&proxy, "Status").unwrap()).unwrap();
    assert_eq!(status["schema"], 1);
    assert_eq!(status["apparmor"]["enabled"], true);
    assert_eq!(status["apparmor"]["enforcing"], 2);
    assert_eq!(status["firewall"]["active"], false);
    assert_eq!(status["firewall"]["default_incoming"], "deny");
    assert_eq!(status["firewall"]["installed"], true);
    assert_eq!(status["antivirus"]["status"], "not-integrated");
    assert!(
        status["antivirus"]["claim"]
            .as_str()
            .unwrap()
            .contains("No antivirus")
    );
    assert_eq!(status["secure_boot"]["state"], "unsupported");
    assert_eq!(status["disk_encryption"]["state"], "none-detected");
    assert_eq!(status["updates"]["status"], "unknown");
    let recommendations = status["recommendations"].as_array().unwrap();
    assert!(
        recommendations
            .iter()
            .any(|line| line.as_str().unwrap().contains("firewall"))
    );
}

#[test]
fn firewall_changes_require_authorization_and_use_fixed_arguments() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let recorder = Arc::clone(&seen);
    let allow: Authorizer = Arc::new(move |_sender, action| {
        recorder.lock().unwrap().push(action.to_string());
        Ok(true)
    });
    let bus = PrivateBus::start();
    let root = fixture("firewall-allow");
    write(&root, "etc/ufw/ufw.conf", "ENABLED=no\n");
    let ufw_log = start_service(&bus, allow, root);
    let connection = bus.connect();
    let proxy = proxy(&connection);

    proxy
        .call_method("SetFirewallEnabled", &(true,))
        .expect("enable authorized");
    proxy
        .call_method("SetFirewallEnabled", &(false,))
        .expect("disable authorized");
    assert_eq!(
        fs::read_to_string(&ufw_log).unwrap(),
        "--force enable --force disable "
    );
    assert_eq!(
        seen.lock().unwrap().clone(),
        vec![
            ACTION_FIREWALL_ENABLE.to_string(),
            ACTION_FIREWALL_DISABLE.to_string()
        ]
    );
}

#[test]
fn denied_firewall_change_is_not_executed() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let recorder = Arc::clone(&seen);
    let deny: Authorizer = Arc::new(move |_sender, action| {
        recorder.lock().unwrap().push(action.to_string());
        Ok(false)
    });
    let bus = PrivateBus::start();
    let root = fixture("firewall-deny");
    write(&root, "etc/ufw/ufw.conf", "ENABLED=no\n");
    let ufw_log = start_service(&bus, deny, root);
    let connection = bus.connect();
    let proxy = proxy(&connection);

    let error = proxy
        .call_method("SetFirewallEnabled", &(true,))
        .expect_err("must be denied");
    assert!(
        format!("{error:?}").contains("AccessDenied"),
        "unexpected error {error:?}"
    );
    assert!(
        !ufw_log.exists(),
        "ufw must not run when authorization is denied"
    );
    assert_eq!(
        seen.lock().unwrap().clone(),
        vec![ACTION_FIREWALL_ENABLE.to_string()]
    );
}

#[test]
fn missing_authorizer_in_unit_constructor_fails_closed() {
    let bus = PrivateBus::start();
    let root = fixture("firewall-closed");
    write(&root, "etc/ufw/ufw.conf", "ENABLED=no\n");
    let roots = Roots {
        sys: root.join("sys"),
        etc: root.join("etc"),
        ufw_bin: root.join("usr/sbin/ufw"),
    };
    let service = SecurityService::with_roots(roots);
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let address = bus.address.clone();
    std::thread::spawn(move || {
        let target = Service::Security;
        let connection = zbus::blocking::connection::Builder::address(address.as_str())
            .and_then(|builder| builder.name(target.bus_name()))
            .and_then(|builder| builder.serve_at(target.object_path(), service))
            .and_then(|builder| builder.build());
        match connection {
            Ok(_connection) => {
                let _ = ready_tx.send(Ok(()));
                loop {
                    std::thread::sleep(Duration::from_secs(60));
                }
            }
            Err(error) => {
                let _ = ready_tx.send(Err(error.to_string()));
            }
        }
    });
    ready_rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    let connection = bus.connect();
    let proxy = proxy(&connection);
    let error = proxy
        .call_method("SetFirewallEnabled", &(true,))
        .expect_err("no authorizer -> denied");
    assert!(
        format!("{error:?}").contains("AccessDenied"),
        "unexpected error {error:?}"
    );
}
