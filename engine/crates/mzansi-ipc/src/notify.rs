//! Minimal systemd readiness/watchdog notifications without libsystemd.
//!
//! `sd_notify(3)` is just a datagram sent to the socket named by
//! `NOTIFY_SOCKET`; implementing it directly keeps the services free of C
//! bindings and `unsafe` code.

use std::env;
use std::os::unix::net::UnixDatagram;

/// Send a state string (for example `READY=1\nSTATUS=serving`) to systemd.
///
/// Returns `false` when not running under a notify-style unit (no
/// `NOTIFY_SOCKET`) or when the datagram could not be delivered.
pub fn sd_notify(state: &str) -> bool {
    let Ok(socket) = env::var("NOTIFY_SOCKET") else {
        return false;
    };
    if socket.is_empty() {
        return false;
    }
    let Ok(datagram) = UnixDatagram::unbound() else {
        return false;
    };
    #[cfg(target_os = "linux")]
    if let Some(name) = socket.strip_prefix('@') {
        use std::os::linux::net::SocketAddrExt;
        let Ok(address) = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes())
        else {
            return false;
        };
        return datagram.send_to_addr(state.as_bytes(), &address).is_ok();
    }
    datagram.send_to(state.as_bytes(), &socket).is_ok()
}

/// Tell systemd the service finished starting.
pub fn notify_ready(status: &str) -> bool {
    sd_notify(&format!("READY=1\nSTATUS={status}"))
}

/// Reply to systemd's watchdog ping.
pub fn notify_watchdog() -> bool {
    sd_notify("WATCHDOG=1")
}

/// Tell systemd the service is shutting down cleanly.
pub fn notify_stopping(status: &str) -> bool {
    sd_notify(&format!("STOPPING=1\nSTATUS={status}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sd_notify_is_a_no_op_without_socket() {
        // The test process normally has no NOTIFY_SOCKET.
        if env::var_os("NOTIFY_SOCKET").is_none() {
            assert!(!sd_notify("READY=1"));
        }
    }
}
