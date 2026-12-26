//! `mzansi-recovery` command line client for `os.mzansi.Recovery1`.

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use zbus::blocking::{Connection, Proxy};

const BUS_NAME: &str = "os.mzansi.Recovery";
const OBJECT_PATH: &str = "/os/mzansi/Recovery";
const INTERFACE: &str = "os.mzansi.Recovery1";

#[derive(Parser)]
#[command(
    name = "mzansi-recovery",
    version,
    about = "Mzansi OS recovery, snapshot, backup and diagnostics client"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show snapshot/backup/diagnostics capability status and honest caveats
    Status,
    /// List root snapshots
    Snapshots,
    /// Show recent recovery operations
    History,
    /// Create a read-only Btrfs root snapshot (requires authorization)
    SnapshotCreate {
        #[arg(long, default_value = "")]
        reason: String,
    },
    /// Delete a snapshot created by mzansi-recd (requires authorization)
    SnapshotDelete { name: String },
    /// Create an encrypted restic backup (requires authorization)
    Backup {
        #[arg(long)]
        repo: String,
        /// Read the repository passphrase from this file (mode 0600 recommended)
        #[arg(long)]
        password_file: Option<String>,
        /// Backup source paths
        #[arg(required = true)]
        paths: Vec<String>,
    },
    /// Restore the latest restic snapshot into a directory (requires authorization)
    Restore {
        #[arg(long)]
        repo: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        password_file: Option<String>,
    },
    /// Create an administrator diagnostics bundle (requires authorization)
    Diagnostics,
    /// Show boot-repair capability status
    BootStatus,
    /// Show recovery-USB capability status
    UsbStatus,
    /// Boot repair (typed/polkit-protected; disabled until M6 validation)
    RepairBoot,
    /// Recovery USB creation (typed/polkit-protected; disabled until M6 validation)
    RecoveryUsb { device: String },
}

fn read_passphrase(file: Option<&str>) -> Result<String, String> {
    let passphrase = if let Some(path) = file {
        std::fs::read_to_string(path)
            .map_err(|error| format!("could not read passphrase file: {error}"))?
            .trim_end_matches(['\r', '\n'])
            .to_string()
    } else {
        std::env::var("MZANSI_RECOVERY_PASSPHRASE")
            .map_err(|_| "set MZANSI_RECOVERY_PASSPHRASE or pass --password-file".to_string())?
    };
    if passphrase.is_empty() {
        return Err("the backup passphrase must not be empty".to_string());
    }
    Ok(passphrase)
}

fn pretty(text: &str) -> String {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| text.to_string())
}

fn reply_string(reply: Result<zbus::Message, zbus::Error>) -> Result<String, String> {
    let reply = reply.map_err(|error| error.to_string())?;
    reply
        .body()
        .deserialize::<String>()
        .map_err(|error| error.to_string())
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    let connection =
        Connection::system().map_err(|error| format!("system bus is not available: {error}"))?;
    let proxy = Proxy::new(&connection, BUS_NAME, OBJECT_PATH, INTERFACE)
        .map_err(|error| error.to_string())?;
    let output = match cli.command {
        Commands::Status => reply_string(proxy.call_method("Status", &()))?,
        Commands::Snapshots => reply_string(proxy.call_method("Snapshots", &()))?,
        Commands::History => reply_string(proxy.call_method("History", &()))?,
        Commands::SnapshotCreate { reason } => {
            reply_string(proxy.call_method("CreateSnapshot", &(reason.as_str(),)))?
        }
        Commands::SnapshotDelete { name } => {
            reply_string(proxy.call_method("PruneSnapshot", &(name.as_str(),)))?
        }
        Commands::Backup {
            repo,
            password_file,
            paths,
        } => {
            let passphrase = read_passphrase(password_file.as_deref())?;
            let paths_json = serde_json::to_string(&paths).map_err(|error| error.to_string())?;
            reply_string(proxy.call_method(
                "CreateBackup",
                &(paths_json.as_str(), repo.as_str(), passphrase.as_str()),
            ))?
        }
        Commands::Restore {
            repo,
            target,
            password_file,
        } => {
            let passphrase = read_passphrase(password_file.as_deref())?;
            reply_string(proxy.call_method(
                "RestoreBackup",
                &(repo.as_str(), target.as_str(), passphrase.as_str()),
            ))?
        }
        Commands::Diagnostics => reply_string(proxy.call_method("CreateDiagnostics", &()))?,
        Commands::BootStatus => reply_string(proxy.call_method("BootRepairStatus", &()))?,
        Commands::UsbStatus => reply_string(proxy.call_method("RecoveryUsbStatus", &()))?,
        Commands::RepairBoot => reply_string(proxy.call_method("RepairBoot", &()))?,
        Commands::RecoveryUsb { device } => {
            reply_string(proxy.call_method("CreateRecoveryUsb", &(device.as_str(),)))?
        }
    };
    println!("{}", pretty(&output));
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("mzansi-recovery: {error}");
            ExitCode::FAILURE
        }
    }
}
