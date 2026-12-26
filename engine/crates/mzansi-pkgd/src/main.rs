//! `mzansi-pkgd` daemon entry point.

use std::process::ExitCode;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use mzansi_core::Service;
use mzansi_ipc::notify::{notify_ready, notify_watchdog};
use mzansi_pkgd::{PackageService, SignalEvent};
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let service = Service::Packages;
    let (events, receiver) = channel::<SignalEvent>();
    let packages = PackageService::new_system(events);
    let connection = match zbus::blocking::connection::Builder::system()
        .and_then(|builder| builder.name(service.bus_name()))
        .and_then(|builder| builder.serve_at(service.object_path(), packages))
        .and_then(|builder| builder.build())
    {
        Ok(connection) => connection,
        Err(error) => {
            tracing::error!(%error, "could not connect to the system bus or claim the service name");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(
        service = "mzansi-pkgd",
        bus_name = service.bus_name(),
        object_path = service.object_path(),
        unique_name = ?connection.unique_name().map(ToString::to_string),
        "package service ready"
    );
    notify_ready("package service ready");

    loop {
        match receiver.recv_timeout(Duration::from_secs(10)) {
            Ok(SignalEvent::JobChanged {
                id,
                state,
                progress,
            }) => {
                if let Err(error) = connection.emit_signal(
                    None::<&str>,
                    service.object_path(),
                    service.interface_name(),
                    "JobChanged",
                    &(id.as_str(), state.as_str(), progress),
                ) {
                    tracing::warn!(%error, "could not emit JobChanged signal");
                }
            }
            Ok(SignalEvent::JobFinished {
                id,
                success,
                summary,
            }) => {
                if let Err(error) = connection.emit_signal(
                    None::<&str>,
                    service.object_path(),
                    service.interface_name(),
                    "JobFinished",
                    &(id.as_str(), success, summary.as_str()),
                ) {
                    tracing::warn!(%error, "could not emit JobFinished signal");
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                notify_watchdog();
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    ExitCode::SUCCESS
}
