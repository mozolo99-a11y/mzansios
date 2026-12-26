//! `mzansi-secd` daemon entry point.

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use mzansi_core::Service;
use mzansi_ipc::notify::{notify_ready, notify_watchdog};
use mzansi_secd::SecurityService;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let service = Service::Security;
    let security = SecurityService::new_system();
    let connection = match zbus::blocking::connection::Builder::system()
        .and_then(|builder| builder.name(service.bus_name()))
        .and_then(|builder| builder.serve_at(service.object_path(), security))
        .and_then(|builder| builder.build())
    {
        Ok(connection) => connection,
        Err(error) => {
            tracing::error!(%error, "could not connect to the system bus or claim the service name");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(
        service = "mzansi-secd",
        bus_name = service.bus_name(),
        object_path = service.object_path(),
        unique_name = ?connection.unique_name().map(ToString::to_string),
        "security posture service ready"
    );
    notify_ready("security posture service ready");

    loop {
        thread::sleep(Duration::from_secs(10));
        notify_watchdog();
    }
}
