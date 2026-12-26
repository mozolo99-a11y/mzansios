//! `mzansi-appd` daemon entry point (session bus, `os.mzansi.Apps`).

use std::process::ExitCode;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use mzansi_appd::service::{AppPaths, AppsService, SignalEvent};
use mzansi_core::Service;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let service = Service::Apps;
    if !service.is_session_service() {
        tracing::error!("mzansi-appd must run on the session bus");
        return ExitCode::FAILURE;
    }
    let paths = match AppPaths::system_default() {
        Ok(paths) => paths,
        Err(error) => {
            tracing::error!(%error, "could not resolve the per-user application paths");
            return ExitCode::FAILURE;
        }
    };
    let (events, receiver) = channel::<SignalEvent>();
    let service_object = match AppsService::new(paths.clone(), events) {
        Ok(service_object) => service_object,
        Err(error) => {
            tracing::error!(%error, "could not open the application registry");
            return ExitCode::FAILURE;
        }
    };
    let connection = match zbus::blocking::connection::Builder::session()
        .and_then(|builder| builder.name(service.bus_name()))
        .and_then(|builder| builder.serve_at(service.object_path(), service_object))
        .and_then(|builder| builder.build())
    {
        Ok(connection) => connection,
        Err(error) => {
            tracing::error!(%error, "could not connect to the session bus or claim the service name");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(
        service = "mzansi-appd",
        bus_name = service.bus_name(),
        object_path = service.object_path(),
        apps_root = %paths.apps_root.display(),
        unique_name = ?connection.unique_name().map(ToString::to_string),
        "application service ready"
    );

    loop {
        match receiver.recv_timeout(Duration::from_secs(30)) {
            Ok(SignalEvent::JobChanged {
                id,
                state,
                phase,
                progress,
            }) => {
                if let Err(error) = connection.emit_signal(
                    None::<&str>,
                    service.object_path(),
                    service.interface_name(),
                    "JobChanged",
                    &(id.as_str(), state.as_str(), phase.as_str(), progress),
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
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    ExitCode::SUCCESS
}
