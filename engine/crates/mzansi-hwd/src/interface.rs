//! `os.mzansi.Hardware1` D-Bus interface (path `/os/mzansi/Hardware`).

use std::collections::HashMap;
use std::time::Instant;

use mzansi_ipc::health_map;
use serde_json::json;
use zbus::zvariant::{OwnedValue, Value};

use crate::inventory::{Roots, collect_inventory, profile_from_inventory};

#[allow(dead_code)]
fn owned(value: Value<'static>) -> OwnedValue {
    OwnedValue::try_from(value).unwrap_or_else(|_| {
        OwnedValue::try_from(Value::from(String::new()))
            .expect("empty string is a valid owned value")
    })
}

/// Hardware inventory service object.
pub struct HardwareService {
    roots: Roots,
    started: Instant,
}

impl HardwareService {
    /// Create a service using the real system roots.
    pub fn new_system() -> Self {
        Self {
            roots: Roots::system_default(),
            started: Instant::now(),
        }
    }

    /// Create a service with explicit roots (used by tests).
    pub fn with_roots(roots: Roots) -> Self {
        Self {
            roots,
            started: Instant::now(),
        }
    }
}

/// Ask fwupd over the system bus for its device list. When fwupd is not
/// installed or not running this reports the delegation honestly instead of
/// inventing update information.
fn firmware_updates_json() -> String {
    let unavailable = |reason: &str| {
        json!({
            "schema": 1,
            "backend": "fwupd",
            "available": false,
            "devices": 0,
            "detail": reason,
        })
        .to_string()
    };
    let Ok(connection) = zbus::blocking::Connection::system() else {
        return unavailable("system bus is not available");
    };
    let owner_reply = connection.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "NameHasOwner",
        &("org.freedesktop.fwupd",),
    );
    let has_owner = owner_reply
        .ok()
        .and_then(|reply| reply.body().deserialize::<bool>().ok())
        .unwrap_or(false);
    if !has_owner {
        return unavailable("fwupd is not installed or not running on the system bus");
    }
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &connection,
        "org.freedesktop.fwupd",
        "/",
        "org.freedesktop.fwupd",
    ) else {
        return unavailable("fwupd D-Bus proxy could not be created");
    };
    match proxy.call_method("GetDevices", &()) {
        Ok(reply) => {
            let devices = reply
                .body()
                .deserialize::<Vec<HashMap<String, OwnedValue>>>()
                .map(|list| list.len())
                .unwrap_or(0);
            json!({
                "schema": 1,
                "backend": "fwupd",
                "available": true,
                "devices": devices,
                "detail": "Firmware updates are delegated to fwupd; review and apply them with fwupd or Discover.",
            })
            .to_string()
        }
        Err(error) => unavailable(&format!("fwupd GetDevices failed: {error}")),
    }
}

#[zbus::interface(name = "os.mzansi.Hardware1")]
impl HardwareService {
    /// Health payload (`a{sv}`) used by the `mzansi` CLI and monitoring.
    async fn health(&self) -> HashMap<String, OwnedValue> {
        let inventory = collect_inventory(&self.roots);
        health_map(
            "mzansi-hwd",
            env!("CARGO_PKG_VERSION"),
            "ok",
            self.started.elapsed().as_secs(),
            "sysfs+procfs",
            &format!(
                "{} network interface(s), {} block device(s), {} USB device(s)",
                inventory.network.len(),
                inventory.storage.len(),
                inventory.usb.len()
            ),
        )
    }

    /// JSON hardware inventory document (schema 1). Re-collected on every call
    /// so hot-plugged USB devices and network changes are reflected.
    async fn inventory(&self) -> String {
        serde_json::to_string(&collect_inventory(&self.roots)).unwrap_or_else(|_| "{}".to_string())
    }

    /// Capability profile as an `a{sv}` map.
    async fn profile(&self) -> HashMap<String, OwnedValue> {
        let inventory = collect_inventory(&self.roots);
        let profile = profile_from_inventory(&self.roots, &inventory);
        let mut map = HashMap::new();
        map.insert("schema".to_string(), owned(Value::from(profile.schema)));
        map.insert(
            "generated_at".to_string(),
            owned(Value::from(profile.generated_at)),
        );
        map.insert(
            "architecture".to_string(),
            owned(Value::from(profile.architecture)),
        );
        map.insert(
            "virtualization".to_string(),
            owned(Value::from(profile.virtualization)),
        );
        map.insert("battery".to_string(), owned(Value::from(profile.battery)));
        map.insert("wifi".to_string(), owned(Value::from(profile.wifi)));
        map.insert(
            "bluetooth".to_string(),
            owned(Value::from(profile.bluetooth)),
        );
        map.insert("audio".to_string(), owned(Value::from(profile.audio)));
        map.insert(
            "removable_storage".to_string(),
            owned(Value::from(profile.removable_storage)),
        );
        map.insert(
            "displays_connected".to_string(),
            owned(Value::from(profile.displays_connected)),
        );
        map.insert("gpus".to_string(), owned(Value::from(profile.gpus)));
        map.insert(
            "secure_boot".to_string(),
            owned(Value::from(profile.secure_boot)),
        );
        map.insert("tpm".to_string(), owned(Value::from(profile.tpm)));
        map.insert("fwupd".to_string(), owned(Value::from(profile.fwupd)));
        map.insert("printers".to_string(), owned(Value::from(profile.printers)));
        map
    }

    /// Firmware-update delegation status (JSON). fwupd is queried over the
    /// system bus when available; no update is ever applied by mzansi-hwd.
    async fn firmware_updates(&self) -> String {
        firmware_updates_json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_updates_reports_a_json_document() {
        let document = firmware_updates_json();
        let parsed: serde_json::Value = serde_json::from_str(&document).expect("valid JSON");
        assert_eq!(parsed["schema"], 1);
        assert_eq!(parsed["backend"], "fwupd");
        assert!(parsed["available"].is_boolean());
        assert!(
            parsed["detail"]
                .as_str()
                .is_some_and(|detail| !detail.is_empty())
        );
    }
}
