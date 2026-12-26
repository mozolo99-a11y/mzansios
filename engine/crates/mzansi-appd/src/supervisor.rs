//! Process supervision for sandboxed installers and applications.
//!
//! Every sandbox runs inside a transient systemd user scope so the whole
//! descendant process tree is tracked by one cgroup. The supervisor waits for
//! the cgroup to become empty — not merely for the first process to exit — so
//! launchers that spawn children fail, cancel and time out correctly.
//! There is no unsandboxed fallback: if the user systemd manager or
//! `systemd-run` is unavailable the request fails with a diagnostic.

use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Description of one intended scope execution.
#[derive(Debug, Clone)]
pub struct ScopeRequest {
    /// Transient scope unit name (for example `mzansi-app-...`).
    pub unit: String,
    /// Complete sandbox argv (`/usr/bin/bwrap ... -- wine64 ...`).
    pub argv: Vec<String>,
    /// File receiving the sandbox's stdout/stderr.
    pub log_path: Option<String>,
    /// Optional timeout in seconds.
    pub timeout_secs: Option<u64>,
}

/// Outcome of a supervised scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeResult {
    /// True when cancellation was requested and the scope was stopped.
    pub cancelled: bool,
    /// True when the timeout expired and the scope was stopped.
    pub timed_out: bool,
    /// Exit status of the `systemd-run` foreground process, when available.
    pub exit_code: Option<i32>,
    /// Short diagnostic.
    pub detail: String,
}

/// Injectable supervisor used by the real service and by tests.
pub trait ScopeRunner: Send + Sync {
    /// Run `request` to completion, watching `cancel`.
    fn run(&self, request: &ScopeRequest, cancel: &AtomicBool) -> Result<ScopeResult, String>;
    /// Stop the scope's entire cgroup immediately.
    fn stop(&self, unit: &str);
}

/// Validate a transient-scope unit name (safe subset, no path tricks).
pub fn validate_unit_name(unit: &str) -> bool {
    unit.len() >= 6
        && unit.len() <= 80
        && Path::new(unit)
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("scope"))
        && unit.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '-' | '.')
        })
        && !unit.contains("..")
}

/// Build a `systemctl`/`systemd-run` command for the current user's manager.
/// D-Bus activation does not always pass the runtime directory or session bus
/// address in the environment, so supply the standard per-user defaults when
/// they are missing.
fn user_command(program: &str) -> Command {
    let mut command = Command::new(program);
    let uid = std::fs::metadata("/proc/self").map_or(1000, |metadata| metadata.uid());
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        command.env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"));
    }
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        command.env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path=/run/user/{uid}/bus"),
        );
    }
    command
}

fn scope_state(unit: &str) -> Option<(String, String)> {
    let output = user_command("systemctl")
        .args([
            "--user",
            "show",
            "--property=LoadState",
            "--property=ActiveState",
            unit,
        ])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut load = String::new();
    let mut active = String::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("LoadState=") {
            load = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("ActiveState=") {
            active = value.trim().to_string();
        }
    }
    if load.is_empty() && active.is_empty() {
        return None;
    }
    Some((load, active))
}

/// Whether a `systemctl show` state means the scope and its cgroup are gone.
pub fn scope_is_finished(load_state: &str, active_state: &str) -> bool {
    load_state == "not-found"
        || matches!(active_state, "inactive" | "failed" | "")
        || (load_state.is_empty() && active_state.is_empty())
}

fn scope_gone(unit: &str) -> bool {
    match scope_state(unit) {
        Some((load, active)) => scope_is_finished(&load, &active),
        None => false,
    }
}

/// Real supervisor using `systemd-run --user --scope` and `systemctl --user`.
#[derive(Debug, Default)]
pub struct SystemdScopeRunner;

impl SystemdScopeRunner {
    fn stop_scope(unit: &str) {
        // `systemctl stop` on a scope kills every process in its cgroup and
        // waits for the unit to become inactive. The kill command is a
        // belt-and-braces second signal for processes ignoring SIGTERM.
        let _ = user_command("systemctl")
            .args(["--user", "stop", unit])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = user_command("systemctl")
            .args([
                "--user",
                "kill",
                "--kill-whom=all",
                "--signal=SIGKILL",
                unit,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

impl ScopeRunner for SystemdScopeRunner {
    fn run(&self, request: &ScopeRequest, cancel: &AtomicBool) -> Result<ScopeResult, String> {
        if !validate_unit_name(&request.unit) {
            return Err("invalid transient scope unit name".to_string());
        }
        if request.argv.is_empty() {
            return Err("empty sandbox command".to_string());
        }
        let mut command = user_command("systemd-run");
        command
            .args([
                "--user",
                "--scope",
                "--quiet",
                &format!("--unit={}", request.unit),
                "--description=Mzansi OS sandboxed application",
                "--",
            ])
            .args(&request.argv)
            .stdin(Stdio::null());
        if let Some(path) = &request.log_path {
            if let Some(parent) = Path::new(path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let file = File::create(path)
                .map_err(|error| format!("could not create sandbox log file: {error}"))?;
            let error_file = file
                .try_clone()
                .map_err(|error| format!("could not duplicate sandbox log handle: {error}"))?;
            command
                .stdout(Stdio::from(file))
                .stderr(Stdio::from(error_file));
        } else {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("could not start systemd-run --user: {error}"))?;
        let started = Instant::now();
        let timeout = request.timeout_secs.map(Duration::from_secs);
        let mut cancelled = false;
        let mut timed_out = false;
        let mut status: Option<ExitStatus> = None;

        loop {
            if status.is_none() {
                status = child
                    .try_wait()
                    .map_err(|error| format!("could not poll systemd-run: {error}"))?;
            }
            if cancel.load(Ordering::SeqCst) && !cancelled {
                cancelled = true;
                Self::stop_scope(&request.unit);
            }
            if let Some(limit) = timeout {
                if !timed_out && started.elapsed() >= limit {
                    timed_out = true;
                    Self::stop_scope(&request.unit);
                }
            }
            if let Some(exit_status) = status {
                // The foreground process exited. Only finish when the scope's
                // cgroup is empty as well; daemonised installer children keep
                // the scope active and must still be waited for.
                if scope_gone(&request.unit) {
                    let code = exit_status.code();
                    let detail = if cancelled {
                        "cancelled by user; sandbox cgroup stopped".to_string()
                    } else if timed_out {
                        "timed out; sandbox cgroup stopped".to_string()
                    } else if exit_status.success() {
                        "completed; sandbox cgroup is empty".to_string()
                    } else {
                        format!(
                            "installer or application exited with code {}",
                            code.unwrap_or(-1)
                        )
                    };
                    // Reap the systemd-run process if we have not done so yet.
                    if child.try_wait().ok().flatten().is_none() && !cancelled && !timed_out {
                        let _ = child.wait();
                    }
                    return Ok(ScopeResult {
                        cancelled,
                        timed_out,
                        exit_code: code,
                        detail,
                    });
                }
            }
            // If systemd-run failed before creating a unit, do not spin forever.
            if let Some(exit_status) = status {
                if !exit_status.success()
                    && !cancelled
                    && !timed_out
                    && started.elapsed() > Duration::from_secs(2)
                {
                    if let Some((load, active)) = scope_state(&request.unit) {
                        if load == "not-found" || load.is_empty() {
                            return Err(format!(
                                "systemd-run could not create scope (exit {}); {active}",
                                exit_status.code().unwrap_or(-1)
                            ));
                        }
                    } else {
                        return Err(format!(
                            "systemd-run failed with code {} and no user scope exists",
                            exit_status.code().unwrap_or(-1)
                        ));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    fn stop(&self, unit: &str) {
        if validate_unit_name(unit) {
            Self::stop_scope(unit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_names_are_validated() {
        assert!(validate_unit_name("mzansi-app-123-1.scope"));
        assert!(!validate_unit_name("mzansi-app-a;rm.scope"));
        assert!(!validate_unit_name("mzansi-app-1.service"));
        assert!(!validate_unit_name(".."));
        assert!(!validate_unit_name("short"));
    }

    #[test]
    fn finished_scope_states_are_recognised() {
        assert!(scope_is_finished("not-found", "inactive"));
        assert!(scope_is_finished("loaded", "inactive"));
        assert!(scope_is_finished("loaded", "failed"));
        assert!(!scope_is_finished("loaded", "active"));
        assert!(!scope_is_finished("loaded", "deactivating"));
    }
}
