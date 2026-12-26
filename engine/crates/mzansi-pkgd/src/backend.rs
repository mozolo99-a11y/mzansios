//! Package backends.
//!
//! The real backend drives APT and dpkg through fixed, fully controlled
//! invocations: binaries are absolute paths, arguments are constant templates
//! plus one validated package name, the environment is cleared and reset, and
//! no shell is ever involved. Callers can never supply options, paths or
//! command fragments. A mock backend with the same trait is used for the
//! daemon-level and D-Bus tests.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::json;

use crate::model::{CatalogItem, InstalledItem, JobAction, UpdateItem, UpdateSummary};

/// Result of a package transaction.
#[derive(Debug, Clone)]
pub struct TransactionOutcome {
    /// Whether the package tool reported success.
    pub success: bool,
    /// Process exit code when available.
    pub exit_code: Option<i32>,
    /// Short human-readable summary.
    pub summary: String,
    /// Sanitised tail of stderr / extra diagnostics.
    pub stderr_tail: String,
}

/// Backend abstraction used by the service.
pub trait PackageBackend: Send + Sync + 'static {
    /// JSON description of the available package backends.
    fn backends_info(&self) -> serde_json::Value;
    /// Search the package catalogue.
    fn search(&self, query: &str) -> Result<Vec<CatalogItem>, String>;
    /// List installed packages.
    fn installed(&self) -> Result<Vec<InstalledItem>, String>;
    /// Compute the pending update summary (simulated, no changes).
    fn update_summary(&self) -> Result<UpdateSummary, String>;
    /// Candidate version for a package name, `None` when the package is unknown.
    fn candidate_version(&self, name: &str) -> Result<Option<String>, String>;
    /// Run a transaction, streaming output lines to `on_line`.
    fn run_transaction(
        &self,
        action: JobAction,
        name: &str,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<TransactionOutcome, String>;
}

/// Tracks progress from package tool output lines.
#[derive(Debug, Default)]
pub struct ProgressTracker {
    percent: u32,
    phase: String,
    refresh: bool,
}

impl ProgressTracker {
    /// Create a tracker positioned at the start of a transaction.
    pub fn new(action: JobAction) -> Self {
        let phase = match action {
            JobAction::Install => "resolving",
            JobAction::Remove => "preparing",
            JobAction::Refresh => "refreshing",
        };
        Self {
            percent: 2,
            phase: phase.to_string(),
            refresh: matches!(action, JobAction::Refresh),
        }
    }

    /// Current phase label.
    pub fn phase(&self) -> &str {
        &self.phase
    }

    /// Current percentage.
    pub fn percent(&self) -> u32 {
        self.percent
    }

    /// Feed one output line and return the updated percentage.
    pub fn on_line(&mut self, line: &str) -> u32 {
        let trimmed = line.trim();
        let (phase, target) = if trimmed.starts_with("Reading package lists")
            || trimmed.starts_with("Reading state information")
        {
            ("resolving", 5)
        } else if trimmed.starts_with("Building dependency tree")
            || trimmed.starts_with("Building repository")
        {
            ("resolving", 8)
        } else if trimmed.starts_with("The following")
            || trimmed.starts_with("Recommended packages")
            || trimmed.starts_with("Calculating upgrade")
        {
            ("resolving", 10)
        } else if trimmed.starts_with("Hit:") || trimmed.starts_with("Get:") {
            (
                if self.refresh {
                    "refreshing"
                } else {
                    "downloading"
                },
                self.percent.saturating_add(6).min(45),
            )
        } else if trimmed.starts_with("Fetched ") || trimmed.starts_with("Need to get") {
            ("downloading", 48)
        } else if trimmed.starts_with("Selecting previously unselected")
            || trimmed.starts_with("Preparing to unpack")
        {
            ("unpacking", self.percent.max(50))
        } else if trimmed.starts_with("Unpacking ") {
            ("unpacking", self.percent.saturating_add(3).clamp(50, 68))
        } else if trimmed.starts_with("Setting up ") {
            ("configuring", self.percent.saturating_add(3).clamp(70, 92))
        } else if trimmed.starts_with("Processing triggers") {
            ("finalizing", 96)
        } else if trimmed.starts_with("Removing ") || trimmed.starts_with("Purging ") {
            ("removing", self.percent.saturating_add(4).clamp(20, 92))
        } else if trimmed.starts_with("Reading database")
            || trimmed.starts_with("(Reading database")
        {
            ("preparing", 15)
        } else if trimmed.starts_with('(') && trimmed.contains("Reading database") {
            ("preparing", 18)
        } else {
            return self.percent;
        };
        self.percent = self.percent.max(target);
        self.phase = phase.to_string();
        self.percent
    }
}

fn apt_environment(command: &mut Command) {
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/sbin:/usr/bin:/sbin:/bin:/usr/local/sbin:/usr/local/bin",
        )
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .env("APT_LISTCHANGES_FRONTEND", "none");
}

fn run_capture(program: &Path, args: &[&str]) -> Result<(bool, i32, String), String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apt_environment(&mut command);
    let output = command
        .output()
        .map_err(|error| format!("could not run {}: {error}", program.display()))?;
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok((
        output.status.success(),
        output.status.code().unwrap_or(-1),
        combined,
    ))
}

fn parse_search_output(text: &str) -> Vec<CatalogItem> {
    let mut items: Vec<CatalogItem> = text
        .lines()
        .filter_map(|line| {
            let (name, summary) = line.split_once(" - ")?;
            let name = name.trim();
            if name.is_empty()
                || name.len() > 80
                || !name.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.')
                })
            {
                return None;
            }
            Some(CatalogItem {
                name: name.to_string(),
                summary: summary.trim().to_string(),
            })
        })
        .collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items.dedup_by(|a, b| a.name == b.name);
    items
}

fn parse_dpkg_status(text: &str) -> Vec<InstalledItem> {
    let mut packages = Vec::new();
    for stanza in text.split("\n\n") {
        let mut name = String::new();
        let mut version = String::new();
        let mut architecture = String::new();
        let mut installed = false;
        let mut summary = String::new();
        for line in stanza.lines() {
            if let Some(value) = line.strip_prefix("Package: ") {
                name = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("Status: ") {
                installed = value.trim() == "install ok installed";
            } else if let Some(value) = line.strip_prefix("Version: ") {
                version = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("Architecture: ") {
                architecture = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("Description: ") {
                summary = value.trim().to_string();
            }
        }
        if installed && !name.is_empty() {
            packages.push(InstalledItem {
                name,
                version,
                architecture,
                summary,
            });
        }
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    packages
}

fn parse_candidate_version(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("Candidate: ") {
            let value = value.trim();
            if !value.is_empty() && value != "(none)" {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn parse_upgrade_simulation(text: &str) -> (Vec<UpdateItem>, Option<String>) {
    let mut items = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("Inst ") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        // Formats:
        //   Inst name [old] (new origin [arch])
        //   Inst name (new origin [arch])
        let mut candidate = String::new();
        let mut origin = String::new();
        let mut remaining = parts.collect::<Vec<_>>();
        if remaining
            .first()
            .is_some_and(|token| token.starts_with('['))
        {
            // Skip old version token(s) until the opening parenthesis.
            if let Some(pos) = remaining.iter().position(|token| token.starts_with('(')) {
                remaining = remaining[pos..].to_vec();
            } else {
                continue;
            }
        }
        if let Some(first) = remaining.first() {
            candidate = first.trim_start_matches('(').to_string();
            if first.ends_with(')') && remaining.len() == 1 {
                candidate = candidate.trim_end_matches(')').to_string();
            } else {
                origin = remaining[1..].join(" ");
            }
        }
        if candidate.is_empty() {
            continue;
        }
        let security = origin.contains("-security");
        items.push(UpdateItem {
            name: name.to_string(),
            current: String::new(),
            candidate,
            security,
        });
    }
    let error = text
        .lines()
        .find(|line| line.starts_with("E: "))
        .map(|line| line.trim().to_string());
    (items, error)
}

/// Real APT/dpkg backend.
#[derive(Debug, Clone)]
pub struct AptBackend {
    /// Path to `apt-get`.
    pub apt_get: PathBuf,
    /// Path to `apt-cache`.
    pub apt_cache: PathBuf,
    /// Path to the dpkg status database.
    pub dpkg_status: PathBuf,
    /// Path to `pkcon` (PackageKit CLI), used only for capability reporting.
    pub pkcon_bin: PathBuf,
    /// Path to `flatpak`, used only for capability reporting.
    pub flatpak_bin: PathBuf,
}

impl AptBackend {
    /// Backend using the real system paths.
    pub fn system_default() -> Self {
        Self {
            apt_get: PathBuf::from("/usr/bin/apt-get"),
            apt_cache: PathBuf::from("/usr/bin/apt-cache"),
            dpkg_status: PathBuf::from("/var/lib/dpkg/status"),
            pkcon_bin: PathBuf::from("/usr/bin/pkcon"),
            flatpak_bin: PathBuf::from("/usr/bin/flatpak"),
        }
    }
}

impl PackageBackend for AptBackend {
    fn backends_info(&self) -> serde_json::Value {
        json!({
            "schema": 1,
            "apt": {
                "available": self.apt_get.exists() && self.apt_cache.exists() && self.dpkg_status.exists(),
                "mode": "controlled-subprocess",
                "detail": "apt-get/apt-cache are invoked with fixed absolute paths, constant argument templates, a cleared environment and validated package names; signature verification is performed by APT against the Mzansi archive keyring.",
            },
            "packagekit": {
                "available": self.pkcon_bin.exists(),
                "detail": if self.pkcon_bin.exists() { "PackageKit CLI present; Mzansi uses the controlled APT backend in M3." } else { "PackageKit is not installed in the M3 image." },
            },
            "flatpak": {
                "available": self.flatpak_bin.exists(),
                "enabled": false,
                "detail": if self.flatpak_bin.exists() { "Flatpak is present but disabled in M3." } else { "Flatpak is not installed; Flatpak integration is not enabled in M3." },
            },
        })
    }

    fn search(&self, query: &str) -> Result<Vec<CatalogItem>, String> {
        let (success, code, output) =
            run_capture(&self.apt_cache, &["-q", "search", "--names-only", query])?;
        if !success && code != 100 {
            return Err(format!("apt-cache search failed (exit {code})"));
        }
        Ok(parse_search_output(&output))
    }

    fn installed(&self) -> Result<Vec<InstalledItem>, String> {
        let text = fs::read_to_string(&self.dpkg_status)
            .map_err(|error| format!("cannot read dpkg status: {error}"))?;
        Ok(parse_dpkg_status(&text))
    }

    fn update_summary(&self) -> Result<UpdateSummary, String> {
        let (success, code, output) = run_capture(
            &self.apt_get,
            &[
                "-s",
                "-o",
                "Debug::NoLocking=1",
                "-o",
                "DPkg::Lock::Timeout=20",
                "upgrade",
            ],
        )?;
        let (items, error) = parse_upgrade_simulation(&output);
        if !success && items.is_empty() {
            return Err(error.unwrap_or_else(|| format!("apt-get simulation failed (exit {code})")));
        }
        let security = items.iter().filter(|item| item.security).count();
        let total = items.len();
        Ok(UpdateSummary {
            schema: 1,
            checked_at: mzansi_ipc::now_rfc3339(),
            total_upgradable: u32::try_from(total).unwrap_or(u32::MAX),
            security_upgradable: u32::try_from(security).unwrap_or(u32::MAX),
            packages: items,
            backend: "apt-simulated".to_string(),
            detail: "Computed with `apt-get -s upgrade` against the current package lists; no packages were changed.".to_string(),
        })
    }

    fn candidate_version(&self, name: &str) -> Result<Option<String>, String> {
        let (success, code, output) = run_capture(&self.apt_cache, &["-q", "policy", name])?;
        if !success && code != 100 {
            return Err(format!("apt-cache policy failed (exit {code})"));
        }
        Ok(parse_candidate_version(&output))
    }

    fn run_transaction(
        &self,
        action: JobAction,
        name: &str,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<TransactionOutcome, String> {
        let mut command = Command::new(&self.apt_get);
        let label = match action {
            JobAction::Install => {
                command.args([
                    "-y",
                    "--no-install-recommends",
                    "-o",
                    "Dpkg::Options::=--force-confdef",
                    "-o",
                    "Dpkg::Options::=--force-confold",
                    "-o",
                    "Acquire::Retries=3",
                    "-o",
                    "DPkg::Lock::Timeout=120",
                    "install",
                    name,
                ]);
                format!("Installed {name}")
            }
            JobAction::Remove => {
                command.args([
                    "-y",
                    "-o",
                    "Dpkg::Options::=--force-confdef",
                    "-o",
                    "DPkg::Options::=--force-confold",
                    "-o",
                    "DPkg::Lock::Timeout=120",
                    "remove",
                    name,
                ]);
                format!("Removed {name}")
            }
            JobAction::Refresh => {
                command.args(["-q", "-o", "Acquire::Retries=3", "update"]);
                "Package index refreshed".to_string()
            }
        };
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        apt_environment(&mut command);
        let mut child = command
            .spawn()
            .map_err(|error| format!("could not start apt-get: {error}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "could not capture apt-get output".to_string())?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| "could not capture apt-get errors".to_string())?;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            on_line(&line);
        }
        let status = child
            .wait()
            .map_err(|error| format!("could not wait for apt-get: {error}"))?;
        let mut stderr_text = String::new();
        let _ = stderr.read_to_string(&mut stderr_text);
        let success = status.success();
        let tail = mzansi_ipc::sanitize_log_tail(&stderr_text, 800);
        for line in tail.lines() {
            on_line(line);
        }
        Ok(TransactionOutcome {
            success,
            exit_code: status.code(),
            summary: if success {
                label
            } else {
                format!("apt-get exited with code {}", status.code().unwrap_or(-1))
            },
            stderr_tail: tail,
        })
    }
}

/// In-memory backend used by daemon/D-Bus tests and development builds.
/// It never touches the host package database.
pub struct MockBackend {
    installed: Mutex<BTreeMap<String, InstalledItem>>,
    catalog: Vec<CatalogItem>,
}

impl MockBackend {
    /// Create a mock backend with a small deterministic catalogue.
    pub fn demo() -> Self {
        let mut installed = BTreeMap::new();
        for (name, version, summary) in [
            ("bash", "5.2.37-1ubuntu1", "GNU Bourne Again SHell"),
            (
                "mzansi-start",
                "0.1.0",
                "Mzansi OS application menu and Plasma Start button",
            ),
        ] {
            installed.insert(
                name.to_string(),
                InstalledItem {
                    name: name.to_string(),
                    version: version.to_string(),
                    architecture: "amd64".to_string(),
                    summary: summary.to_string(),
                },
            );
        }
        let catalog = vec![
            CatalogItem {
                name: "bash".to_string(),
                summary: "GNU Bourne Again SHell".to_string(),
            },
            CatalogItem {
                name: "fail-me".to_string(),
                summary: "Test package whose installation always fails".to_string(),
            },
            CatalogItem {
                name: "mzansi-start".to_string(),
                summary: "Mzansi OS application menu and Plasma Start button".to_string(),
            },
            CatalogItem {
                name: "mzansi-testpkg".to_string(),
                summary: "Mzansi OS test package for package-service transactions".to_string(),
            },
            CatalogItem {
                name: "sl".to_string(),
                summary: "Correct you if you type `sl' by mistake".to_string(),
            },
        ];
        Self {
            installed: Mutex::new(installed),
            catalog,
        }
    }
}

impl PackageBackend for MockBackend {
    fn backends_info(&self) -> serde_json::Value {
        json!({
            "schema": 1,
            "apt": {
                "available": true,
                "mode": "mock",
                "detail": "In-memory mock backend: no host package state is read or changed.",
            },
            "packagekit": { "available": false, "detail": "Mock backend." },
            "flatpak": { "available": false, "enabled": false, "detail": "Mock backend." },
        })
    }

    fn search(&self, query: &str) -> Result<Vec<CatalogItem>, String> {
        let needle = query.to_lowercase();
        Ok(self
            .catalog
            .iter()
            .filter(|item| {
                item.name.contains(&needle) || item.summary.to_lowercase().contains(&needle)
            })
            .cloned()
            .collect())
    }

    fn installed(&self) -> Result<Vec<InstalledItem>, String> {
        Ok(self
            .installed
            .lock()
            .map_err(|_| "mock backend poisoned".to_string())?
            .values()
            .cloned()
            .collect())
    }

    fn update_summary(&self) -> Result<UpdateSummary, String> {
        Ok(UpdateSummary {
            schema: 1,
            checked_at: mzansi_ipc::now_rfc3339(),
            total_upgradable: 0,
            security_upgradable: 0,
            packages: Vec::new(),
            backend: "mock".to_string(),
            detail: "Mock backend reports no pending updates.".to_string(),
        })
    }

    fn candidate_version(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self
            .catalog
            .iter()
            .find(|item| item.name == name)
            .map(|_| "0.2.0-test".to_string()))
    }

    fn run_transaction(
        &self,
        action: JobAction,
        name: &str,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<TransactionOutcome, String> {
        let lines: Vec<String> = match action {
            JobAction::Refresh => vec![
                "Hit:1 http://snapshot.ubuntu.com/ubuntu resolute InRelease".to_string(),
                "Reading package lists...".to_string(),
            ],
            JobAction::Install => vec![
                "Reading package lists...".to_string(),
                "Building dependency tree...".to_string(),
                format!("The following NEW packages will be installed: {name}"),
                "Need to get 12.0 kB of archives.".to_string(),
                format!("Get:1 http://mzansi.invalid mzansi-stable/main amd64 {name} 0.2.0-test"),
                format!("Selecting previously unselected package {name}."),
                format!("Unpacking {name} (0.2.0-test) ..."),
                format!("Setting up {name} (0.2.0-test) ..."),
                format!("Processing triggers for {name} ..."),
            ],
            JobAction::Remove => vec![
                "Reading package lists...".to_string(),
                "Building dependency tree...".to_string(),
                format!("The following packages will be REMOVED: {name}"),
                format!("(Reading database ... 1121 files and directories currently installed.)"),
                format!("Removing {name} (0.2.0-test) ..."),
                "Processing triggers for mime-support ...".to_string(),
            ],
        };
        for line in &lines {
            std::thread::sleep(Duration::from_millis(12));
            on_line(line);
        }
        if name == "fail-me" {
            on_line("E: Sub-process /usr/bin/dpkg returned an error code (1)");
            return Ok(TransactionOutcome {
                success: false,
                exit_code: Some(100),
                summary: "apt-get exited with code 100".to_string(),
                stderr_tail: "E: Sub-process /usr/bin/dpkg returned an error code (1)".to_string(),
            });
        }
        let mut installed = self
            .installed
            .lock()
            .map_err(|_| "mock backend poisoned".to_string())?;
        match action {
            JobAction::Install => {
                installed.insert(
                    name.to_string(),
                    InstalledItem {
                        name: name.to_string(),
                        version: "0.2.0-test".to_string(),
                        architecture: "amd64".to_string(),
                        summary: format!("Mock-installed package {name}"),
                    },
                );
            }
            JobAction::Remove => {
                installed.remove(name);
            }
            JobAction::Refresh => {}
        }
        let summary = match action {
            JobAction::Install => format!("Installed {name}"),
            JobAction::Remove => format!("Removed {name}"),
            JobAction::Refresh => "Package index refreshed".to_string(),
        };
        Ok(TransactionOutcome {
            success: true,
            exit_code: Some(0),
            summary,
            stderr_tail: String::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_output_and_filters_odd_names() {
        let items = parse_search_output(
            "bash - GNU Bourne Again SHell\nmzansi-start - Mzansi menu\nnot a result line\nBad/Name - drop me\nbash - duplicate\n",
        );
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "bash");
        assert_eq!(items[1].name, "mzansi-start");
        assert_eq!(items[1].summary, "Mzansi menu");
    }

    #[test]
    fn parses_dpkg_status_only_installed_stanzas() {
        let text = "Package: bash\nStatus: install ok installed\nVersion: 5.2\nArchitecture: amd64\nDescription: shell\n\nPackage: removed\nStatus: deinstall ok config-files\nVersion: 1.0\nArchitecture: amd64\nDescription: gone\n\nPackage: mzansi-start\nStatus: install ok installed\nVersion: 0.1.0\nArchitecture: amd64\nDescription: menu\n";
        let installed = parse_dpkg_status(text);
        let names: Vec<&str> = installed.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["bash", "mzansi-start"]);
        assert_eq!(installed[0].version, "5.2");
        assert_eq!(installed[1].summary, "menu");
    }

    #[test]
    fn parses_candidate_version() {
        let output = "bash:\n  Installed: 5.2\n  Candidate: 5.2.37-1ubuntu1\n  Version table:\n";
        assert_eq!(
            parse_candidate_version(output),
            Some("5.2.37-1ubuntu1".to_string())
        );
        assert_eq!(
            parse_candidate_version("foo:\n  Installed: (none)\n  Candidate: (none)\n"),
            None
        );
        assert_eq!(
            parse_candidate_version("N: Unable to locate package nope\n"),
            None
        );
    }

    #[test]
    fn parses_upgrade_simulation_and_flags_security_pockets() {
        let text = "Reading package lists...\nCalculating upgrade...\nInst libfoo [1.0] (1.1 Ubuntu:26.04/resolute-updates [amd64])\nInst openssl [3.0] (3.1 Ubuntu:26.04/resolute-security [amd64])\nInst curl (8.5 Ubuntu:26.04/resolute [amd64])\nConf openssl (3.1 Ubuntu:26.04/resolute-security [amd64])\n";
        let (items, error) = parse_upgrade_simulation(text);
        assert!(error.is_none());
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].name, "libfoo");
        assert_eq!(items[0].candidate, "1.1");
        assert!(!items[0].security);
        assert_eq!(items[1].name, "openssl");
        assert!(items[1].security);
        assert_eq!(items[2].name, "curl");
        assert!(!items[2].security);
        let (items, error) = parse_upgrade_simulation("E: Could not open lock file\n");
        assert!(items.is_empty());
        assert_eq!(error.as_deref(), Some("E: Could not open lock file"));
    }

    #[test]
    fn progress_tracker_is_monotonic_and_reaches_high_values() {
        let mut tracker = ProgressTracker::new(JobAction::Install);
        assert_eq!(tracker.percent(), 2);
        let mut last = 0;
        for line in [
            "Reading package lists...",
            "Building dependency tree...",
            "The following NEW packages will be installed: foo",
            "Need to get 10 kB of archives.",
            "Get:1 http://example foo 1.0",
            "Selecting previously unselected package foo.",
            "Unpacking foo (1.0) ...",
            "Unpacking bar (2.0) ...",
            "Setting up foo (1.0) ...",
            "Setting up bar (2.0) ...",
            "Processing triggers for foo ...",
        ] {
            let value = tracker.on_line(line);
            assert!(value >= last, "progress went backwards at {line}");
            last = value;
        }
        assert!(last >= 90);
        assert_eq!(tracker.phase(), "finalizing");
        assert_eq!(tracker.on_line("unrelated output"), last);
    }

    #[test]
    fn mock_backend_runs_full_lifecycle() {
        let backend = MockBackend::demo();
        assert!(
            backend
                .search("testpkg")
                .unwrap()
                .iter()
                .any(|item| item.name == "mzansi-testpkg")
        );
        assert_eq!(
            backend
                .candidate_version("mzansi-testpkg")
                .unwrap()
                .as_deref(),
            Some("0.2.0-test")
        );
        assert_eq!(backend.candidate_version("nope").unwrap(), None);
        let mut lines = Vec::new();
        let outcome = backend
            .run_transaction(JobAction::Install, "mzansi-testpkg", &mut |line| {
                lines.push(line.to_string());
            })
            .unwrap();
        assert!(outcome.success);
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("Setting up mzansi-testpkg"))
        );
        assert!(
            backend
                .installed()
                .unwrap()
                .iter()
                .any(|pkg| pkg.name == "mzansi-testpkg")
        );
        let outcome = backend
            .run_transaction(JobAction::Remove, "mzansi-testpkg", &mut |_| {})
            .unwrap();
        assert!(outcome.success);
        assert!(
            !backend
                .installed()
                .unwrap()
                .iter()
                .any(|pkg| pkg.name == "mzansi-testpkg")
        );
        let outcome = backend
            .run_transaction(JobAction::Install, "fail-me", &mut |_| {})
            .unwrap();
        assert!(!outcome.success);
        assert_eq!(outcome.exit_code, Some(100));
    }
}
