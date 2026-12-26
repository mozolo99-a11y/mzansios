//! `os.mzansi.Security1` D-Bus interface (path `/os/mzansi/Security`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use mzansi_ipc::{Authorizer, health_map, system_polkit_authorizer};
use zbus::message::Header;
use zbus::zvariant::{OwnedValue, Value};

use crate::status::{Roots, UpdateStatus, apply_firewall, collect_status};

/// polkit action required to enable the firewall.
pub const ACTION_FIREWALL_ENABLE: &str = "os.mzansi.secd.firewall.enable";
/// polkit action required to disable the firewall.
pub const ACTION_FIREWALL_DISABLE: &str = "os.mzansi.secd.firewall.disable";

/// Package service bus name queried for pending update counts.
const PACKAGES_BUS_NAME: &str = "os.mzansi.Packages";

#[allow(dead_code)]
fn owned(value: Value<'static>) -> OwnedValue {
    OwnedValue::try_from(value).unwrap_or_else(|_| {
        OwnedValue::try_from(Value::from(String::new()))
            .expect("empty string is a valid owned value")
    })
}

/// Security posture service object.
pub struct SecurityService {
    roots: Roots,
    started: Instant,
    /// When false the service never consults the package service for update
    /// counts (used by unit tests that have no system bus).
    query_updates: bool,
    authorizer: Authorizer,
}

impl SecurityService {
    /// Create a service using the real system roots.
    pub fn new_system() -> Self {
        Self {
            roots: Roots::system_default(),
            started: Instant::now(),
            query_updates: true,
            authorizer: system_polkit_authorizer(),
        }
    }

    /// Create a service with explicit roots (used by tests). Mutating methods
    /// fail closed until an authorizer is installed with [`Self::with_authorizer`].
    pub fn with_roots(roots: Roots) -> Self {
        Self {
            roots,
            started: Instant::now(),
            query_updates: false,
            authorizer: Arc::new(|_sender, action| {
                Err(format!("no authorizer configured for {action}"))
            }),
        }
    }

    /// Replace the authorization callback (used by D-Bus integration tests).
    #[must_use]
    pub fn with_authorizer(mut self, authorizer: Authorizer) -> Self {
        self.authorizer = authorizer;
        self
    }

    /// Ask `mzansi-pkgd` for the cached update summary. Any failure is reported
    /// as `unknown` rather than being hidden.
    fn updates_status(&self) -> UpdateStatus {
        if !self.query_updates {
            return UpdateStatus {
                status: "unknown".to_string(),
                pending_security: None,
                pending_total: None,
                detail: "mzansi-pkgd was not queried by this instance.".to_string(),
            };
        }
        let unknown = |detail: &str| UpdateStatus {
            status: "unknown".to_string(),
            pending_security: None,
            pending_total: None,
            detail: detail.to_string(),
        };
        let Ok(connection) = zbus::blocking::Connection::system() else {
            return unknown(
                "The system bus is not available, so update state could not be read from mzansi-pkgd.",
            );
        };
        let owner = connection
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "NameHasOwner",
                &(PACKAGES_BUS_NAME,),
            )
            .ok()
            .and_then(|reply| reply.body().deserialize::<bool>().ok())
            .unwrap_or(false);
        if !owner {
            return unknown("mzansi-pkgd is not running; pending update counts are unavailable.");
        }
        let Ok(proxy) = zbus::blocking::Proxy::new(
            &connection,
            PACKAGES_BUS_NAME,
            "/os/mzansi/Packages",
            "os.mzansi.Packages1",
        ) else {
            return unknown("Could not contact mzansi-pkgd.");
        };
        let Ok(reply) = proxy.call_method("UpdateSummary", &()) else {
            return unknown("mzansi-pkgd did not answer the update summary request.");
        };
        let Ok(text) = reply.body().deserialize::<String>() else {
            return unknown("mzansi-pkgd returned an unreadable update summary.");
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            return unknown("mzansi-pkgd returned malformed JSON.");
        };
        let Some(total) = json
            .get("total_upgradable")
            .and_then(serde_json::Value::as_u64)
        else {
            return unknown("mzansi-pkgd has not completed an update check yet.");
        };
        let security = json
            .get("security_upgradable")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let checked_at = json
            .get("checked_at")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown time");
        UpdateStatus {
            status: "available".to_string(),
            pending_security: Some(u32::try_from(security).unwrap_or(u32::MAX)),
            pending_total: Some(u32::try_from(total).unwrap_or(u32::MAX)),
            detail: format!("Reported by mzansi-pkgd (last checked {checked_at})."),
        }
    }

    /// Authorize a firewall change with the caller's unique bus name from the
    /// message header. The default authorizer checks polkit on the system bus.
    fn authorize_firewall(&self, sender: &str, action: &str) -> zbus::fdo::Result<()> {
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
}

#[zbus::interface(name = "os.mzansi.Security1")]
impl SecurityService {
    /// Health payload (`a{sv}`).
    async fn health(&self) -> HashMap<String, OwnedValue> {
        let status = collect_status(&self.roots, self.updates_status());
        let mood = if status.apparmor.enabled {
            "ok"
        } else {
            "degraded"
        };
        health_map(
            "mzansi-secd",
            env!("CARGO_PKG_VERSION"),
            mood,
            self.started.elapsed().as_secs(),
            "sysfs+ufw+crypttab+polkit",
            &format!(
                "secure_boot={} apparmor={} firewall={} warnings={}",
                status.secure_boot.state,
                if status.apparmor.enabled {
                    "enabled"
                } else {
                    "disabled"
                },
                if status.firewall.active {
                    "active"
                } else {
                    "inactive"
                },
                status.warnings.len()
            ),
        )
    }

    /// Complete security posture as a JSON document (schema 1).
    async fn status(&self) -> String {
        let status = collect_status(&self.roots, self.updates_status());
        serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string())
    }

    /// Enable or disable the UFW firewall. Requires polkit authorization for
    /// `os.mzansi.secd.firewall.enable` or `os.mzansi.secd.firewall.disable`;
    /// every change is logged with the caller's unique bus name.
    async fn set_firewall_enabled(
        &self,
        #[zbus(header)] header: Header<'_>,
        enabled: bool,
    ) -> zbus::fdo::Result<()> {
        let sender = header
            .sender()
            .ok_or_else(|| zbus::fdo::Error::Failed("request has no sender".to_string()))?
            .to_string();
        let action = if enabled {
            ACTION_FIREWALL_ENABLE
        } else {
            ACTION_FIREWALL_DISABLE
        };
        self.authorize_firewall(&sender, action)?;
        match apply_firewall(&self.roots, enabled) {
            Ok(()) => {
                tracing::info!(action, %sender, enabled, "firewall state changed");
                Ok(())
            }
            Err(error) => {
                tracing::error!(action, %sender, enabled, %error, "firewall change failed");
                Err(zbus::fdo::Error::Failed(error))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_ids_are_stable() {
        assert_eq!(ACTION_FIREWALL_ENABLE, "os.mzansi.secd.firewall.enable");
        assert_eq!(ACTION_FIREWALL_DISABLE, "os.mzansi.secd.firewall.disable");
    }

    #[test]
    fn with_roots_does_not_query_pkgd() {
        let root = std::env::temp_dir().join(format!("mzansi-secd-iface-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let service = SecurityService::with_roots(Roots {
            sys: root.join("sys"),
            etc: root.join("etc"),
            ufw_bin: root.join("ufw"),
        });
        let updates = service.updates_status();
        assert_eq!(updates.status, "unknown");
        assert!(updates.pending_security.is_none());
    }
}
