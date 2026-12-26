//! D-Bus integration test for mzansi-hwd over a private `dbus-daemon` using
//! the host's real sysfs/procfs (read-only).

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use mzansi_core::Service;
use mzansi_hwd::HardwareService;
use mzansi_ipc::health_map;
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

#[test]
fn hardware_service_answers_over_dbus() {
    let bus = start_bus();
    let service = HardwareService::new_system();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let address = bus.address.clone();
    std::thread::spawn(move || {
        let target = Service::Hardware;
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

    let connection = zbus::blocking::connection::Builder::address(bus.address.as_str())
        .expect("address")
        .build()
        .expect("connect");
    let target = Service::Hardware;
    let proxy = Proxy::new(
        &connection,
        target.bus_name(),
        target.object_path(),
        target.interface_name(),
    )
    .expect("proxy");

    let reply = proxy.call_method("Health", &()).expect("Health");
    let health: HashMap<String, OwnedValue> = reply.body().deserialize().expect("health body");
    assert_eq!(
        String::try_from(health.get("service").unwrap().try_clone().unwrap()).unwrap(),
        "mzansi-hwd"
    );
    assert_eq!(
        String::try_from(health.get("status").unwrap().try_clone().unwrap()).unwrap(),
        "ok"
    );
    assert_eq!(health.len(), 6);

    let reply = proxy.call_method("Inventory", &()).expect("Inventory");
    let text: String = reply.body().deserialize().expect("inventory string");
    let inventory: serde_json::Value = serde_json::from_str(&text).expect("inventory JSON");
    assert_eq!(inventory["schema"], 1);
    assert!(!inventory["hostname"].as_str().unwrap_or("").is_empty());
    assert!(inventory["cpu"]["logical_cpus"].as_u64().unwrap_or(0) >= 1);
    assert!(inventory["memory"]["total_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(inventory["storage"].is_array());
    assert!(inventory["network"].is_array());

    let reply = proxy.call_method("Profile", &()).expect("Profile");
    let profile: HashMap<String, OwnedValue> = reply.body().deserialize().expect("profile body");
    for key in [
        "schema",
        "architecture",
        "virtualization",
        "battery",
        "wifi",
        "bluetooth",
        "audio",
        "removable_storage",
        "displays_connected",
        "gpus",
        "secure_boot",
        "tpm",
        "fwupd",
        "printers",
    ] {
        assert!(profile.contains_key(key), "profile is missing {key}");
    }
    let virtualization =
        String::try_from(profile.get("virtualization").unwrap().try_clone().unwrap()).unwrap();
    assert!(["virtual-machine", "physical", "unknown"].contains(&virtualization.as_str()));

    let reply = proxy
        .call_method("FirmwareUpdates", &())
        .expect("FirmwareUpdates");
    let firmware: String = reply.body().deserialize().expect("firmware string");
    let firmware: serde_json::Value = serde_json::from_str(&firmware).expect("firmware JSON");
    assert_eq!(firmware["schema"], 1);
    assert_eq!(firmware["backend"], "fwupd");
    assert!(firmware["available"].is_boolean());

    // Sanity: the shared health helper produces the same contract keys.
    let map = health_map("x", "0", "ok", 0, "b", "d");
    assert_eq!(map.len(), 6);
}
