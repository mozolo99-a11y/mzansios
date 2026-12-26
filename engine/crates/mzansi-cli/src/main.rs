//! `mzansi` command line client for the Mzansi OS system services.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown,
    clippy::too_many_lines
)]

use std::collections::HashMap;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use clap::{Parser, Subcommand};
use mzansi_core::{PROJECT_NAME, Service};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{DynamicType, OwnedValue};

#[derive(Parser)]
#[command(name = "mzansi", version, about = "Mzansi OS system service client")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show client, project and protocol versions
    Version,
    /// Query health of Mzansi services (hwd, secd, pkgd or all)
    Health {
        /// Service to query: hwd, secd, pkgd or all
        #[arg(default_value = "all")]
        service: String,
    },
    /// Hardware inventory, capability profile and firmware delegation
    Hardware {
        #[command(subcommand)]
        command: HardwareCommand,
    },
    /// Security posture and firewall control
    Security {
        #[command(subcommand)]
        command: SecurityCommand,
    },
    /// Package catalogue, updates and transactions
    Packages {
        #[command(subcommand)]
        command: PackagesCommand,
    },
}

#[derive(Subcommand)]
enum HardwareCommand {
    /// Print the hardware inventory
    Inventory {
        /// Print the raw JSON document
        #[arg(long)]
        json: bool,
    },
    /// Print the capability profile
    Profile {
        /// Print the raw JSON document
        #[arg(long)]
        json: bool,
    },
    /// Show firmware-update delegation status (fwupd)
    Firmware,
}

#[derive(Subcommand)]
enum SecurityCommand {
    /// Show the security posture
    Status {
        /// Print the raw JSON document
        #[arg(long)]
        json: bool,
    },
    /// Inspect or change the firewall (polkit-protected)
    Firewall {
        #[command(subcommand)]
        command: FirewallCommand,
    },
}

#[derive(Subcommand)]
enum FirewallCommand {
    /// Show the firewall summary
    Status,
    /// Enable the UFW firewall (requires authorization)
    Enable,
    /// Disable the UFW firewall (requires authorization)
    Disable,
}

#[derive(Subcommand)]
enum PackagesCommand {
    /// Search the package catalogue
    Search {
        /// Search words
        query: String,
        /// Print the raw JSON document
        #[arg(long)]
        json: bool,
    },
    /// List installed packages
    Installed {
        /// Print the raw JSON document
        #[arg(long)]
        json: bool,
        /// Show at most this many packages (0 = all)
        #[arg(long, default_value_t = 0)]
        limit: usize,
    },
    /// Describe available and evaluated package backends
    Backends,
    /// Check pending updates (simulated; changes nothing)
    Updates {
        /// Print the raw JSON document
        #[arg(long)]
        json: bool,
    },
    /// Install a package from the configured repositories
    Install {
        /// Package name
        name: String,
        /// Print the job id and exit instead of waiting
        #[arg(long)]
        no_wait: bool,
    },
    /// Remove a package
    Remove {
        /// Package name
        name: String,
        /// Print the job id and exit instead of waiting
        #[arg(long)]
        no_wait: bool,
    },
    /// Refresh the package index
    Refresh {
        /// Print the job id and exit instead of waiting
        #[arg(long)]
        no_wait: bool,
    },
    /// Show one job
    Job {
        /// Job identifier
        id: String,
    },
    /// Show recent jobs
    Jobs,
    /// Show persisted transaction history
    History,
}

fn service_from_arg(name: &str) -> Result<Vec<Service>, String> {
    match name {
        "hwd" | "hardware" => Ok(vec![Service::Hardware]),
        "secd" | "security" => Ok(vec![Service::Security]),
        "pkgd" | "packages" => Ok(vec![Service::Packages]),
        "all" => Ok(vec![
            Service::Hardware,
            Service::Security,
            Service::Packages,
        ]),
        other => Err(format!(
            "unknown service “{other}” (expected hwd, secd, pkgd or all)"
        )),
    }
}

fn format_dbus_error(error: &zbus::Error) -> String {
    match error {
        zbus::Error::MethodError(name, detail, _) => {
            let detail = detail.as_ref().map(ToString::to_string).unwrap_or_default();
            if detail.is_empty() {
                name.to_string()
            } else {
                format!("{name}: {detail}")
            }
        }
        other => other.to_string(),
    }
}

fn bus() -> Result<Connection, String> {
    Connection::system().map_err(|error| format!("cannot connect to the system bus: {error}"))
}

fn proxy(connection: &Connection, service: Service) -> Result<Proxy<'_>, String> {
    Proxy::new(
        connection,
        service.bus_name(),
        service.object_path(),
        service.interface_name(),
    )
    .map_err(|error| format!("cannot create {} proxy: {error}", service.bus_name()))
}

fn call_string<B>(proxy: &Proxy<'_>, method: &str, body: &B) -> Result<String, String>
where
    B: serde::Serialize + DynamicType,
{
    let reply = proxy
        .call_method(method, body)
        .map_err(|error| format_dbus_error(&error))?;
    reply
        .body()
        .deserialize::<String>()
        .map_err(|error| format!("unexpected reply from {method}: {error}"))
}

fn call_health(
    connection: &Connection,
    service: Service,
) -> Result<HashMap<String, OwnedValue>, String> {
    let proxy = proxy(connection, service)?;
    let reply = proxy
        .call_method("Health", &())
        .map_err(|error| format_dbus_error(&error))?;
    reply
        .body()
        .deserialize::<HashMap<String, OwnedValue>>()
        .map_err(|error| format!("unexpected Health reply: {error}"))
}

fn health_string(map: &HashMap<String, OwnedValue>, key: &str) -> String {
    map.get(key)
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
        .unwrap_or_default()
}

fn health_u64(map: &HashMap<String, OwnedValue>, key: &str) -> u64 {
    map.get(key)
        .and_then(|value| u64::try_from(value.try_clone().ok()?).ok())
        .unwrap_or(0)
}

fn print_health(connection: &Connection, service: Service) -> (bool, bool) {
    match call_health(connection, service) {
        Ok(map) => {
            let name = health_string(&map, "service");
            let status = health_string(&map, "status");
            let version = health_string(&map, "version");
            let backend = health_string(&map, "backend");
            let detail = health_string(&map, "detail");
            let uptime = health_u64(&map, "uptime_seconds");
            println!(
                "{name:<12} {status:<8} v{version} uptime={uptime}s backend={backend} — {detail}"
            );
            (true, status == "ok" || status == "busy")
        }
        Err(error) => {
            println!("{:<12} unavailable — {error}", service.bus_name());
            (false, false)
        }
    }
}

fn cmd_health(service_name: &str) -> i32 {
    let services = match service_from_arg(service_name) {
        Ok(services) => services,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 2;
        }
    };
    let connection = match bus() {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    let mut all_ok = true;
    for service in services {
        let (reachable, healthy) = print_health(&connection, service);
        all_ok &= reachable && healthy;
    }
    i32::from(!all_ok)
}

fn cmd_hardware(command: HardwareCommand) -> i32 {
    let connection = match bus() {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    let service = Service::Hardware;
    let proxy = match proxy(&connection, service) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    match command {
        HardwareCommand::Inventory { json } => {
            let text = match call_string(&proxy, "Inventory", &()) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            if json {
                println!("{text}");
                return 0;
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                eprintln!("mzansi: mzansi-hwd returned malformed inventory JSON");
                return 1;
            };
            let text_field = |v: &serde_json::Value| v.as_str().unwrap_or("?").to_string();
            println!("Host: {}", text_field(&value["hostname"]));
            println!(
                "System: {} {} ({})",
                text_field(&value["system"]["vendor"]),
                text_field(&value["system"]["product"]),
                text_field(&value["system"]["board_name"])
            );
            println!(
                "BIOS: {} {}",
                text_field(&value["system"]["bios_vendor"]),
                text_field(&value["system"]["bios_version"])
            );
            println!(
                "CPU: {} ({} logical, {} online, {})",
                text_field(&value["cpu"]["model"]),
                value["cpu"]["logical_cpus"],
                value["cpu"]["online_cpus"],
                text_field(&value["architecture"])
            );
            let total = value["memory"]["total_bytes"].as_u64().unwrap_or(0);
            let available = value["memory"]["available_bytes"].as_u64().unwrap_or(0);
            println!(
                "Memory: {:.1} GiB total, {:.1} GiB available",
                total as f64 / 1_073_741_824.0,
                available as f64 / 1_073_741_824.0
            );
            let storage = value["storage"].as_array().cloned().unwrap_or_default();
            println!(
                "Storage: {}",
                storage
                    .iter()
                    .map(|d| format!(
                        "{} ({:.1} GiB{}{})",
                        text_field(&d["name"]),
                        d["size_bytes"].as_u64().unwrap_or(0) as f64 / 1_073_741_824.0,
                        if d["removable"].as_bool().unwrap_or(false) {
                            ", removable"
                        } else {
                            ""
                        },
                        if d["mounts"].as_array().is_some_and(|m| !m.is_empty()) {
                            format!(", mounted at {}", text_field(&d["mounts"][0]["target"]))
                        } else {
                            String::new()
                        }
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            let network = value["network"].as_array().cloned().unwrap_or_default();
            println!(
                "Network: {}",
                network
                    .iter()
                    .map(|n| format!(
                        "{} ({}{})",
                        text_field(&n["name"]),
                        text_field(&n["state"]),
                        if n["wireless"].as_bool().unwrap_or(false) {
                            ", wifi"
                        } else {
                            ""
                        }
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let usb = value["usb"].as_array().cloned().unwrap_or_default();
            println!(
                "USB: {}",
                if usb.is_empty() {
                    "none".to_string()
                } else {
                    usb.iter()
                        .map(|d| {
                            format!(
                                "{}:{} {}",
                                text_field(&d["vendor_id"]),
                                text_field(&d["product_id"]),
                                text_field(&d["product"])
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            );
            let gpus = value["gpus"].as_array().cloned().unwrap_or_default();
            println!(
                "GPU: {}",
                if gpus.is_empty() {
                    "none detected".to_string()
                } else {
                    gpus.iter()
                        .map(|g| {
                            format!(
                                "{} {} driver={}",
                                text_field(&g["slot"]),
                                text_field(&g["vendor_id"]),
                                text_field(&g["driver"])
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            );
            let displays = value["displays"].as_array().cloned().unwrap_or_default();
            println!(
                "Displays: {}",
                displays
                    .iter()
                    .map(|d| format!(
                        "{} {}",
                        text_field(&d["connector"]),
                        text_field(&d["status"])
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            println!(
                "Audio: {} card(s); Bluetooth adapters: {}; Printers: {}",
                value["audio"].as_array().map_or(0, Vec::len),
                value["bluetooth"]["adapters"]
                    .as_array()
                    .map_or(0, Vec::len),
                value["printers"].as_array().map_or(0, Vec::len)
            );
            println!(
                "Firmware: EFI={} SecureBoot={} TPM={} fwupd={}",
                value["firmware"]["efi"],
                text_field(&value["firmware"]["secure_boot"]),
                value["firmware"]["tpm"],
                value["firmware"]["fwupd_available"]
            );
            0
        }
        HardwareCommand::Profile { json } => {
            let reply = proxy.call_method("Profile", &());
            let map = match reply {
                Ok(reply) => reply.body().deserialize::<HashMap<String, OwnedValue>>(),
                Err(error) => {
                    eprintln!("mzansi: {}", format_dbus_error(&error));
                    return 1;
                }
            };
            let Ok(map) = map else {
                eprintln!("mzansi: unexpected Profile reply");
                return 1;
            };
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            if json {
                let mut object = serde_json::Map::new();
                for key in keys {
                    let Some(value) = map.get(key) else { continue };
                    let rendered = if let Ok(text) = String::try_from(
                        value
                            .try_clone()
                            .unwrap_or_else(|_| OwnedValue::from(0_u32)),
                    ) {
                        serde_json::Value::String(text)
                    } else if let Ok(flag) = bool::try_from(
                        value
                            .try_clone()
                            .unwrap_or_else(|_| OwnedValue::from(0_u32)),
                    ) {
                        serde_json::Value::Bool(flag)
                    } else if let Ok(number) = u64::try_from(
                        value
                            .try_clone()
                            .unwrap_or_else(|_| OwnedValue::from(0_u32)),
                    ) {
                        serde_json::Value::from(number)
                    } else {
                        serde_json::Value::Null
                    };
                    object.insert(key.clone(), rendered);
                }
                println!("{}", serde_json::Value::Object(object));
            } else {
                for key in keys {
                    let Some(value) = map.get(key) else { continue };
                    let rendered = if let Ok(text) = String::try_from(
                        value
                            .try_clone()
                            .unwrap_or_else(|_| OwnedValue::from(0_u32)),
                    ) {
                        text
                    } else if let Ok(flag) = bool::try_from(
                        value
                            .try_clone()
                            .unwrap_or_else(|_| OwnedValue::from(0_u32)),
                    ) {
                        flag.to_string()
                    } else if let Ok(number) = u64::try_from(
                        value
                            .try_clone()
                            .unwrap_or_else(|_| OwnedValue::from(0_u32)),
                    ) {
                        number.to_string()
                    } else {
                        "?".to_string()
                    };
                    println!("{key}: {rendered}");
                }
            }
            0
        }
        HardwareCommand::Firmware => {
            let text = match call_string(&proxy, "FirmwareUpdates", &()) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            println!("{text}");
            0
        }
    }
}

fn print_security_status(value: &serde_json::Value) {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("?").to_string();
    println!(
        "Secure Boot: {} — {}",
        text(&value["secure_boot"]["state"]),
        text(&value["secure_boot"]["detail"])
    );
    println!(
        "AppArmor: {} ({} enforcing, {} complain) — {}",
        if value["apparmor"]["enabled"].as_bool().unwrap_or(false) {
            "enabled"
        } else {
            "disabled"
        },
        value["apparmor"]["enforcing"],
        value["apparmor"]["complain"],
        text(&value["apparmor"]["detail"])
    );
    println!(
        "Firewall: {} (backend {}, default incoming {}, {} rules) — {}",
        if value["firewall"]["active"].as_bool().unwrap_or(false) {
            "active"
        } else {
            "inactive"
        },
        text(&value["firewall"]["backend"]),
        text(&value["firewall"]["default_incoming"]),
        value["firewall"]["rule_count"],
        text(&value["firewall"]["detail"])
    );
    println!(
        "Disk encryption: {} — {}",
        text(&value["disk_encryption"]["state"]),
        text(&value["disk_encryption"]["detail"])
    );
    println!(
        "Updates: {} (security: {}, total: {}) — {}",
        text(&value["updates"]["status"]),
        value["updates"]["pending_security"]
            .as_u64()
            .map_or_else(|| "unknown".to_string(), |n| n.to_string()),
        value["updates"]["pending_total"]
            .as_u64()
            .map_or_else(|| "unknown".to_string(), |n| n.to_string()),
        text(&value["updates"]["detail"])
    );
    println!(
        "Antivirus: {} — {}",
        text(&value["antivirus"]["status"]),
        text(&value["antivirus"]["claim"])
    );
    let warnings = value["warnings"].as_array().cloned().unwrap_or_default();
    if warnings.is_empty() {
        println!("Warnings: none");
    } else {
        println!("Warnings:");
        for warning in warnings {
            println!("  - {}", text(&warning));
        }
    }
    let recommendations = value["recommendations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !recommendations.is_empty() {
        println!("Recommendations:");
        for line in recommendations {
            println!("  - {}", text(&line));
        }
    }
}

fn cmd_security(command: SecurityCommand) -> i32 {
    let connection = match bus() {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    let service = Service::Security;
    let proxy = match proxy(&connection, service) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    match command {
        SecurityCommand::Status { json } => {
            let text = match call_string(&proxy, "Status", &()) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            if json {
                println!("{text}");
                return 0;
            }
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(value) => {
                    print_security_status(&value);
                    0
                }
                Err(_) => {
                    eprintln!("mzansi: mzansi-secd returned malformed status JSON");
                    1
                }
            }
        }
        SecurityCommand::Firewall { command } => match command {
            FirewallCommand::Status => {
                let text = match call_string(&proxy, "Status", &()) {
                    Ok(text) => text,
                    Err(error) => {
                        eprintln!("mzansi: {error}");
                        return 1;
                    }
                };
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                    eprintln!("mzansi: mzansi-secd returned malformed status JSON");
                    return 1;
                };
                println!(
                    "Firewall: {} (backend {}, installed={}, default incoming {}, {} rules)",
                    if value["firewall"]["active"].as_bool().unwrap_or(false) {
                        "active"
                    } else {
                        "inactive"
                    },
                    value["firewall"]["backend"].as_str().unwrap_or("?"),
                    value["firewall"]["installed"].as_bool().unwrap_or(false),
                    value["firewall"]["default_incoming"]
                        .as_str()
                        .unwrap_or("?"),
                    value["firewall"]["rule_count"]
                );
                println!("{}", value["firewall"]["detail"].as_str().unwrap_or(""));
                0
            }
            FirewallCommand::Enable | FirewallCommand::Disable => {
                let enable = matches!(command, FirewallCommand::Enable);
                match proxy.call_method("SetFirewallEnabled", &(enable,)) {
                    Ok(_) => {
                        println!("Firewall {}", if enable { "enabled" } else { "disabled" });
                        0
                    }
                    Err(error) => {
                        eprintln!("mzansi: {}", format_dbus_error(&error));
                        1
                    }
                }
            }
        },
    }
}

fn wait_for_job(connection: &Connection, id: &str) -> i32 {
    let proxy = match proxy(connection, Service::Packages) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    let mut last_line = String::new();
    loop {
        let text = match call_string(&proxy, "JobStatus", &(id,)) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("mzansi: {error}");
                return 1;
            }
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            eprintln!("mzansi: mzansi-pkgd returned malformed job JSON");
            return 1;
        };
        let state = value["state"].as_str().unwrap_or("unknown");
        let phase = value["phase"].as_str().unwrap_or("");
        let progress = value["progress"].as_u64().unwrap_or(0);
        let line = format!("{id}: {state} {progress}% ({phase})");
        if line != last_line {
            println!("{line}");
            last_line = line;
        }
        if state != "running" {
            if let Some(summary) = value["summary"].as_str() {
                if !summary.is_empty() {
                    println!("{summary}");
                }
            }
            let success = state == "succeeded";
            if !success {
                if let Some(log) = value["log_tail"].as_str() {
                    let lines: Vec<&str> = log.lines().rev().take(10).collect();
                    for entry in lines.into_iter().rev() {
                        eprintln!("  {entry}");
                    }
                }
            }
            return i32::from(!success);
        }
        sleep(Duration::from_millis(200));
    }
}

fn run_job_command<B>(
    connection: &Connection,
    proxy: &Proxy<'_>,
    method: &str,
    body: &B,
    no_wait: bool,
) -> i32
where
    B: serde::Serialize + DynamicType,
{
    match call_string(proxy, method, body) {
        Ok(job_id) => {
            println!("{job_id}");
            if no_wait {
                0
            } else {
                wait_for_job(connection, &job_id)
            }
        }
        Err(error) => {
            eprintln!("mzansi: {error}");
            1
        }
    }
}

fn cmd_packages(command: PackagesCommand) -> i32 {
    let connection = match bus() {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    let service = Service::Packages;
    let proxy = match proxy(&connection, service) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!("mzansi: {error}");
            return 1;
        }
    };
    match command {
        PackagesCommand::Search { query, json } => {
            let text = match call_string(&proxy, "Search", &(query.as_str(),)) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            if json {
                println!("{text}");
                return 0;
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                eprintln!("mzansi: malformed search reply");
                return 1;
            };
            let results = value["results"].as_array().cloned().unwrap_or_default();
            if results.is_empty() {
                println!("No packages found for “{query}”.");
                return 0;
            }
            for item in results {
                let name = item["name"].as_str().unwrap_or("?");
                let summary = item["summary"].as_str().unwrap_or("");
                println!("{name} — {summary}");
            }
            0
        }
        PackagesCommand::Installed { json, limit } => {
            let text = match call_string(&proxy, "Installed", &()) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            if json {
                println!("{text}");
                return 0;
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                eprintln!("mzansi: malformed installed reply");
                return 1;
            };
            let packages = value["packages"].as_array().cloned().unwrap_or_default();
            println!("{} packages installed", value["count"]);
            let shown: Vec<&serde_json::Value> = if limit == 0 {
                packages.iter().collect()
            } else {
                packages.iter().take(limit).collect()
            };
            for package in shown {
                println!(
                    "{} {} {} — {}",
                    package["name"].as_str().unwrap_or("?"),
                    package["version"].as_str().unwrap_or("?"),
                    package["architecture"].as_str().unwrap_or("?"),
                    package["summary"].as_str().unwrap_or("")
                );
            }
            0
        }
        PackagesCommand::Backends => {
            let text = match call_string(&proxy, "Backends", &()) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(value) => {
                    println!("{}", serde_json::to_string_pretty(&value).unwrap_or(text));
                    0
                }
                Err(_) => {
                    println!("{text}");
                    0
                }
            }
        }
        PackagesCommand::Updates { json } => {
            let text = match call_string(&proxy, "UpdateSummary", &()) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    return 1;
                }
            };
            if json {
                println!("{text}");
                return 0;
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                eprintln!("mzansi: malformed update summary");
                return 1;
            };
            println!(
                "{} update(s) pending: {} security, {} other (checked {}, backend {})",
                value["total_upgradable"],
                value["security_upgradable"],
                value["total_upgradable"]
                    .as_u64()
                    .unwrap_or(0)
                    .saturating_sub(value["security_upgradable"].as_u64().unwrap_or(0)),
                value["checked_at"].as_str().unwrap_or("?"),
                value["backend"].as_str().unwrap_or("?")
            );
            for package in value["packages"].as_array().cloned().unwrap_or_default() {
                println!(
                    "  {} {} -> {}{}",
                    package["name"].as_str().unwrap_or("?"),
                    package["current"].as_str().unwrap_or(""),
                    package["candidate"].as_str().unwrap_or("?"),
                    if package["security"].as_bool().unwrap_or(false) {
                        " [security]"
                    } else {
                        ""
                    }
                );
            }
            0
        }
        PackagesCommand::Install { name, no_wait } => {
            run_job_command(&connection, &proxy, "Install", &(name.as_str(),), no_wait)
        }
        PackagesCommand::Remove { name, no_wait } => {
            run_job_command(&connection, &proxy, "Remove", &(name.as_str(),), no_wait)
        }
        PackagesCommand::Refresh { no_wait } => {
            run_job_command(&connection, &proxy, "RefreshCatalog", &(), no_wait)
        }
        PackagesCommand::Job { id } => match call_string(&proxy, "JobStatus", &(id.as_str(),)) {
            Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(value) => {
                    println!("{}", serde_json::to_string_pretty(&value).unwrap_or(text));
                    0
                }
                Err(_) => {
                    println!("{text}");
                    0
                }
            },
            Err(error) => {
                eprintln!("mzansi: {error}");
                1
            }
        },
        PackagesCommand::Jobs | PackagesCommand::History => {
            let method = if matches!(command, PackagesCommand::Jobs) {
                "Jobs"
            } else {
                "History"
            };
            match call_string(&proxy, method, &()) {
                Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(value) => {
                        println!("{}", serde_json::to_string_pretty(&value).unwrap_or(text));
                        0
                    }
                    Err(_) => {
                        println!("{text}");
                        0
                    }
                },
                Err(error) => {
                    eprintln!("mzansi: {error}");
                    1
                }
            }
        }
    }
}

fn run() -> i32 {
    let cli = Cli::parse();
    match cli.command {
        Commands::Version => {
            println!(
                "{PROJECT_NAME} client {} (mzansi-core {})",
                env!("CARGO_PKG_VERSION"),
                mzansi_core::CORE_VERSION
            );
            0
        }
        Commands::Health { service } => cmd_health(&service),
        Commands::Hardware { command } => cmd_hardware(command),
        Commands::Security { command } => cmd_security(command),
        Commands::Packages { command } => cmd_packages(command),
    }
}

fn main() -> ExitCode {
    ExitCode::from(u8::try_from(run()).unwrap_or(1))
}
