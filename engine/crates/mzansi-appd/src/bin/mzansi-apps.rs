//! `mzansi-apps` command line client for `mzansi-appd` (session bus).

use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

const BUS_NAME: &str = "os.mzansi.Apps";
const OBJECT_PATH: &str = "/os/mzansi/Apps";
const INTERFACE: &str = "os.mzansi.Apps1";

#[derive(Parser)]
#[command(
    name = "mzansi-apps",
    version,
    about = "Mzansi OS Windows application manager client"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Query the health of mzansi-appd
    Health,
    /// Show installed Wine runtimes and compatibility database status
    Runtimes {
        #[arg(long)]
        json: bool,
    },
    /// Inspect an EXE/MSI without running it
    Inspect {
        path: String,
        #[arg(long)]
        json: bool,
    },
    /// Install an EXE/MSI inside the per-application sandbox
    Install {
        path: String,
        #[arg(long)]
        allow_unsigned: bool,
        #[arg(long)]
        network: bool,
        #[arg(long)]
        desktop_shortcut: bool,
        #[arg(long = "arg")]
        installer_args: Vec<String>,
        #[arg(long)]
        timeout: Option<u64>,
        #[arg(long)]
        display_name: Option<String>,
        #[arg(long)]
        wait: bool,
    },
    /// List or inspect jobs
    Jobs {
        #[arg(long)]
        json: bool,
    },
    /// Show one job
    Job {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Cancel a running job
    Cancel { id: String },
    /// List registered applications
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show one registered application
    App {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Launch an installed application inside its sandbox
    Launch { id: String, file: Option<String> },
    /// Uninstall an application (vendor uninstaller or explicit prefix deletion)
    Uninstall {
        id: String,
        #[arg(long)]
        delete_only: bool,
        #[arg(long = "arg")]
        uninstaller_args: Vec<String>,
        #[arg(long)]
        timeout: Option<u64>,
    },
    /// Grant a user folder to an application
    Grant {
        id: String,
        host_path: String,
        windows_dir: String,
    },
    /// Revoke a previously granted folder
    Revoke {
        id: String,
        host_path: String,
        windows_dir: String,
    },
    /// Enable or disable network access for an application
    SetNetwork {
        id: String,
        #[arg(action = clap::ArgAction::Set)]
        enabled: bool,
    },
    /// Enable or disable the desktop shortcut for an application
    SetDesktop {
        id: String,
        #[arg(action = clap::ArgAction::Set)]
        enabled: bool,
    },
    /// Show recent installer records
    History {
        #[arg(long)]
        json: bool,
    },
}

fn proxy(connection: &Connection) -> Result<Proxy<'static>, String> {
    Proxy::new(connection, BUS_NAME, OBJECT_PATH, INTERFACE).map_err(|error| error.to_string())
}

fn call_string(
    proxy: &Proxy<'_>,
    method: &str,
    args: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<String, String> {
    let reply = proxy
        .call_method(method, args)
        .map_err(|error| error.to_string())?;
    reply
        .body()
        .deserialize::<String>()
        .map_err(|error| error.to_string())
}

fn call_unit(
    proxy: &Proxy<'_>,
    method: &str,
    args: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<(), String> {
    proxy
        .call_method(method, args)
        .map_err(|error| error.to_string())
        .map(|_| ())
}

fn call_bool(
    proxy: &Proxy<'_>,
    method: &str,
    args: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<bool, String> {
    let reply = proxy
        .call_method(method, args)
        .map_err(|error| error.to_string())?;
    reply
        .body()
        .deserialize::<bool>()
        .map_err(|error| error.to_string())
}

fn pretty_json(text: &str) -> String {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| text.to_string())
}

fn job_json(proxy: &Proxy<'_>, id: &str) -> Result<serde_json::Value, String> {
    let text = call_string(proxy, "JobStatus", &(id,))?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

fn print_job(job: &serde_json::Value) {
    println!(
        "{}: {} {}% ({}){}",
        job["id"].as_str().unwrap_or("?"),
        job["state"].as_str().unwrap_or("?"),
        job["progress"].as_u64().unwrap_or(0),
        job["phase"].as_str().unwrap_or("?"),
        if job["detail"]
            .as_str()
            .is_some_and(|detail| !detail.is_empty())
        {
            format!(" - {}", job["detail"].as_str().unwrap_or(""))
        } else {
            String::new()
        }
    );
}

fn wait_for_job(
    proxy: &Proxy<'_>,
    id: &str,
    timeout: Option<u64>,
) -> Result<serde_json::Value, String> {
    let started = Instant::now();
    let mut last = String::new();
    loop {
        let job = job_json(proxy, id)?;
        let line = format!(
            "{} {} {}",
            job["state"].as_str().unwrap_or(""),
            job["progress"].as_u64().unwrap_or(0),
            job["phase"].as_str().unwrap_or("")
        );
        if line != last {
            print_job(&job);
            last = line;
        }
        let state = job["state"].as_str().unwrap_or("");
        if matches!(state, "succeeded" | "failed" | "cancelled") {
            return Ok(job);
        }
        if let Some(limit) = timeout {
            if started.elapsed() > Duration::from_secs(limit.saturating_add(30)) {
                return Err(format!("timed out waiting for job {id}"));
            }
        }
        sleep(Duration::from_millis(250));
    }
}

fn list_row(value: &serde_json::Value) {
    println!(
        "{}  {}  [{}]  runtime={}  network={}",
        value["app_id"].as_str().unwrap_or("?"),
        value["display_name"].as_str().unwrap_or("?"),
        value["architecture"].as_str().unwrap_or("?"),
        value["runtime_id"].as_str().unwrap_or("?"),
        if value["network"].as_bool().unwrap_or(false) {
            "yes"
        } else {
            "no"
        }
    );
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = run(cli);
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("mzansi-apps: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    let connection =
        Connection::session().map_err(|error| format!("session bus is not available: {error}"))?;
    let proxy = proxy(&connection)?;
    match cli.command {
        Commands::Health => {
            let reply = proxy
                .call_method("Health", &())
                .map_err(|error| error.to_string())?;
            let map: std::collections::HashMap<String, OwnedValue> = reply
                .body()
                .deserialize()
                .map_err(|error| error.to_string())?;
            let get = |key: &str| -> String {
                map.get(key)
                    .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
                    .unwrap_or_default()
            };
            println!(
                "{} {} {} (uptime {}s, backend {}, {})",
                get("service"),
                get("status"),
                get("version"),
                map.get("uptime_seconds")
                    .and_then(|value| u64::try_from(value.try_clone().ok()?).ok())
                    .unwrap_or(0),
                get("backend"),
                get("detail")
            );
        }
        Commands::Runtimes { json } => {
            let text = call_string(&proxy, "Runtimes", &())?;
            if json {
                println!("{text}");
            } else {
                let value: serde_json::Value =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                println!(
                    "Host architecture: {}",
                    value["host_architecture"].as_str().unwrap_or("?")
                );
                println!(
                    "Default runtime: {}",
                    value["default_runtime_id"].as_str().unwrap_or("(none)")
                );
                for runtime in value["runtimes"].as_array().into_iter().flatten() {
                    println!(
                        "  {}  Wine {}  arch={}  compatible={}  path={}",
                        runtime["id"].as_str().unwrap_or("?"),
                        runtime["wine_version"].as_str().unwrap_or("?"),
                        runtime["host_architecture"].as_str().unwrap_or("?"),
                        runtime["compatible_with_host"].as_bool().unwrap_or(false),
                        runtime["path"].as_str().unwrap_or("?")
                    );
                }
                println!(
                    "Compatibility database: {} entries (generated {})",
                    value["compatibility_database"]["entries"],
                    value["compatibility_database"]["generated_at"]
                        .as_str()
                        .unwrap_or("unknown")
                );
                if let Some(error) = value["compatibility_database"]["error"].as_str() {
                    println!("Compatibility database error: {error}");
                }
                for note in value["notes"].as_array().into_iter().flatten() {
                    println!("Note: {}", note.as_str().unwrap_or(""));
                }
            }
        }
        Commands::Inspect { path, json } => {
            let text = proxy
                .call_method("Inspect", &(path.as_str(),))
                .map_err(|error| error.to_string())?
                .body()
                .deserialize::<String>()
                .map_err(|error| error.to_string())?;
            if json {
                println!("{text}");
            } else {
                let value: serde_json::Value =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                println!(
                    "{} ({} bytes)  kind={}  architecture={}  hint={}",
                    value["file_name"],
                    value["file_size"],
                    value["kind"],
                    value["architecture"],
                    value["installer_hint"]
                );
                println!("SHA-256: {}", value["sha256"].as_str().unwrap_or("?"));
                println!(
                    "Signature: {} (cryptographically verified: {})",
                    value["signature"]["state"].as_str().unwrap_or("?"),
                    value["signature"]["cryptographically_verified"]
                        .as_bool()
                        .unwrap_or(false)
                );
                println!(
                    "Compatibility: {} {}",
                    value["compatibility"]["status"].as_str().unwrap_or("?"),
                    value["compatibility"]["rating"].as_str().unwrap_or("")
                );
                println!(
                    "Runtime: {} available={}  architecture supported={}",
                    value["runtime"]["id"].as_str().unwrap_or(""),
                    value["runtime"]["available"].as_bool().unwrap_or(false),
                    value["architecture_supported"].as_bool().unwrap_or(false)
                );
                for note in value["notes"].as_array().into_iter().flatten() {
                    println!("Note: {}", note.as_str().unwrap_or(""));
                }
            }
        }
        Commands::Install {
            path,
            allow_unsigned,
            network,
            desktop_shortcut,
            installer_args,
            timeout,
            display_name,
            wait,
        } => {
            let options = serde_json::json!({
                "allow_unsigned": allow_unsigned,
                "network": network,
                "desktop_shortcut": desktop_shortcut,
                "installer_args": installer_args,
                "timeout_secs": timeout,
                "display_name": display_name,
            })
            .to_string();
            let job_id = call_string(&proxy, "Install", &(path.as_str(), options.as_str()))?;
            println!("{job_id}");
            if wait {
                let job = wait_for_job(&proxy, &job_id, timeout)?;
                if job["state"] == "succeeded" {
                    if let Some(summary) = job["summary"]
                        .as_str()
                        .filter(|summary| !summary.is_empty())
                    {
                        println!("{summary}");
                    }
                    return Ok(ExitCode::SUCCESS);
                }
                if let Some(detail) = job["detail"].as_str().filter(|detail| !detail.is_empty()) {
                    eprintln!("{detail}");
                } else if let Some(summary) = job["summary"]
                    .as_str()
                    .filter(|summary| !summary.is_empty())
                {
                    eprintln!("{summary}");
                }
                return Ok(ExitCode::FAILURE);
            }
        }
        Commands::Jobs { json } => {
            let text = call_string(&proxy, "Jobs", &())?;
            if json {
                println!("{text}");
            } else {
                let jobs: Vec<serde_json::Value> =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                for job in &jobs {
                    print_job(job);
                }
            }
        }
        Commands::Job { id, json } => {
            let text = call_string(&proxy, "JobStatus", &(id.as_str(),))?;
            if json {
                println!("{text}");
            } else {
                let job: serde_json::Value =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                println!("{}", pretty_json(&text));
                if let Some(note) = job["detail"].as_str().filter(|note| !note.is_empty()) {
                    println!("detail: {note}");
                }
            }
        }
        Commands::Cancel { id } => {
            let cancelled = call_bool(&proxy, "Cancel", &(id.as_str(),))?;
            println!(
                "{}",
                if cancelled {
                    "cancellation requested"
                } else {
                    "job is not running"
                }
            );
        }
        Commands::List { json } => {
            let text = call_string(&proxy, "ListApps", &())?;
            if json {
                println!("{text}");
            } else {
                let apps: Vec<serde_json::Value> =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                if apps.is_empty() {
                    println!("No Windows applications are installed.");
                }
                for app in &apps {
                    list_row(app);
                }
            }
        }
        Commands::App { id, json } => {
            let text = call_string(&proxy, "App", &(id.as_str(),))?;
            if json {
                println!("{text}");
            } else {
                println!("{}", pretty_json(&text));
            }
        }
        Commands::Launch { id, file } => {
            let file_path = file.unwrap_or_default();
            let text = proxy
                .call_method("Launch", &(id.as_str(), file_path.as_str()))
                .map_err(|error| error.to_string())?
                .body()
                .deserialize::<String>()
                .map_err(|error| error.to_string())?;
            println!("{text}");
        }
        Commands::Uninstall {
            id,
            delete_only,
            uninstaller_args,
            timeout,
        } => {
            let options = serde_json::json!({
                "delete_only": delete_only,
                "uninstaller_args": uninstaller_args,
                "timeout_secs": timeout,
            })
            .to_string();
            let job_id = call_string(&proxy, "Uninstall", &(id.as_str(), options.as_str()))?;
            println!("{job_id}");
            let job = wait_for_job(&proxy, &job_id, timeout)?;
            if job["state"] == "succeeded" {
                if let Some(summary) = job["summary"]
                    .as_str()
                    .filter(|summary| !summary.is_empty())
                {
                    println!("{summary}");
                }
                return Ok(ExitCode::SUCCESS);
            }
            if let Some(detail) = job["detail"].as_str().filter(|detail| !detail.is_empty()) {
                eprintln!("{detail}");
            } else if let Some(summary) = job["summary"]
                .as_str()
                .filter(|summary| !summary.is_empty())
            {
                eprintln!("{summary}");
            }
            return Ok(ExitCode::FAILURE);
        }
        Commands::Grant {
            id,
            host_path,
            windows_dir,
        } => {
            call_unit(
                &proxy,
                "GrantFolder",
                &(id.as_str(), host_path.as_str(), windows_dir.as_str()),
            )?;
            println!("Granted {host_path} as {windows_dir} to {id}");
        }
        Commands::Revoke {
            id,
            host_path,
            windows_dir,
        } => {
            call_unit(
                &proxy,
                "RevokeFolder",
                &(id.as_str(), host_path.as_str(), windows_dir.as_str()),
            )?;
            println!("Revoked {host_path} from {id}");
        }
        Commands::SetNetwork { id, enabled } => {
            call_unit(&proxy, "SetNetwork", &(id.as_str(), enabled))?;
            println!(
                "Network access for {id}: {}",
                if enabled { "enabled" } else { "disabled" }
            );
        }
        Commands::SetDesktop { id, enabled } => {
            call_unit(&proxy, "SetDesktopShortcut", &(id.as_str(), enabled))?;
            println!(
                "Desktop shortcut for {id}: {}",
                if enabled { "enabled" } else { "disabled" }
            );
        }
        Commands::History { json } => {
            let text = call_string(&proxy, "InstallHistory", &())?;
            if json {
                println!("{text}");
            } else {
                let history: Vec<serde_json::Value> =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                for record in &history {
                    println!(
                        "{}  {}  {}  {}  {}",
                        record["finished_at"].as_str().unwrap_or("?"),
                        record["state"].as_str().unwrap_or("?"),
                        record["file_name"].as_str().unwrap_or("?"),
                        record["summary"].as_str().unwrap_or(""),
                        record["app_id"].as_str().unwrap_or("")
                    );
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boolean_toggles_accept_explicit_values() {
        let cli = Cli::try_parse_from(["mzansi-apps", "set-network", "mzansi-app", "true"])
            .expect("set-network true parses");
        assert!(matches!(
            cli.command,
            Commands::SetNetwork { enabled: true, .. }
        ));
        let cli = Cli::try_parse_from(["mzansi-apps", "set-network", "mzansi-app", "false"])
            .expect("set-network false parses");
        assert!(matches!(
            cli.command,
            Commands::SetNetwork { enabled: false, .. }
        ));
        let cli = Cli::try_parse_from(["mzansi-apps", "set-desktop", "mzansi-app", "false"])
            .expect("set-desktop false parses");
        assert!(matches!(
            cli.command,
            Commands::SetDesktop { enabled: false, .. }
        ));
        assert!(Cli::try_parse_from(["mzansi-apps", "set-network", "mzansi-app"]).is_err());
    }
}
