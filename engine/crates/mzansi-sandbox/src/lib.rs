//! Bubblewrap sandbox invocation builder for Windows applications.
//!
//! The builder turns a declarative [`SandboxSpec`] into a complete, fixed
//! `bwrap` argument vector. Policy is enforced here rather than by callers:
//! the host home directory, `/root`, the host `/tmp` and the session/system
//! D-Bus sockets are never exposed; network access is opt-in; only the per-app
//! home, explicitly granted folders and a single read-only installer file are
//! bound into the sandbox. Any invalid grant or path is rejected with an error
//! instead of being silently passed to bubblewrap.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Path of the bubblewrap binary on the host.
pub const BWRAP: &str = "/usr/bin/bwrap";
/// Sandbox home directory inside the namespace.
pub const SANDBOX_HOME: &str = "/home/user";
/// Fixed read-only mount point for the installer being executed.
pub const INSTALLER_MOUNT: &str = "/input/installer";
/// Wine prefix mount point inside the sandbox home (matches `WINEPREFIX`).
pub const PREFIX_MOUNT: &str = "/home/user/.wine";
/// Virtual runtime directory inside the sandbox for the given host uid (holds
/// only the Wayland socket, never the session bus).
pub fn sandbox_runtime_dir(user_id: u32) -> String {
    format!("/run/user/{user_id}")
}

/// Windows user folder names that may receive a granted host folder.
pub const ALLOWED_GRANTS: [&str; 7] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Pictures",
    "Music",
    "Videos",
    "Public",
];

/// A user-granted folder bound into the sandbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    /// Host directory (validated absolute path, no `..`).
    pub host: PathBuf,
    /// Windows user folder name (`Desktop`, `Documents`, ...).
    pub windows_dir: String,
}

/// Installer file bound read-only into the sandbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallerMount {
    /// Host path of the installer (must be an absolute path without `..`).
    pub host: PathBuf,
    /// File extension (`exe` or `msi`), used for the mount point suffix.
    pub extension: String,
}

/// Complete description of one sandboxed launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxSpec {
    /// Stable registry identifier of the application.
    pub app_id: String,
    /// Per-app writable home directory on the host (bound at `/home/user`).
    pub app_home: PathBuf,
    /// Per-app Wine prefix directory on the host (bound read-write at
    /// `/home/user/.wine`; it lives outside `app_home` as required by ADR-0005).
    pub prefix_dir: PathBuf,
    /// Wine runtime installation directory on the host (bound read-only at the same path).
    pub runtime_dir: PathBuf,
    /// Optional installer bound read-only at `/input/installer.<ext>`.
    pub installer: Option<InstallerMount>,
    /// Explicitly granted host folders.
    pub grants: Vec<Grant>,
    /// Whether the sandbox keeps a network namespace (default: denied).
    pub network: bool,
    /// Host Wayland socket to expose (for example `/run/user/1000/wayland-0`).
    pub wayland_socket: Option<PathBuf>,
    /// Host X11 socket directory to expose (only for an X11 fallback session).
    pub x11_socket_dir: Option<PathBuf>,
    /// Desktop user name (informational, exported as USER).
    pub user_name: String,
    /// Numeric host user id; selects `/run/user/<uid>` inside the sandbox so
    /// the exposed Wayland socket has a valid runtime directory.
    pub user_id: u32,
    /// Command executed inside the sandbox (program + arguments).
    pub command: Vec<String>,
}

/// Fully expanded bubblewrap invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxInvocation {
    /// Program to execute (`/usr/bin/bwrap`).
    pub program: String,
    /// Arguments, including sandbox options, `--`, and the command.
    pub args: Vec<String>,
}

impl SandboxInvocation {
    /// Full argv (program first).
    pub fn argv(&self) -> Vec<String> {
        let mut argv = Vec::with_capacity(self.args.len() + 1);
        argv.push(self.program.clone());
        argv.extend(self.args.iter().cloned());
        argv
    }
}

fn validate_absolute(path: &Path, what: &str) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{what} must be an absolute path"));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
    {
        return Err(format!("{what} must not contain '.' or '..' components"));
    }
    if path == Path::new("/") {
        return Err(format!("{what} must not be the filesystem root"));
    }
    Ok(())
}

fn validate_relative_under(path: &Path, base: &Path, what: &str) -> Result<(), String> {
    validate_absolute(path, what)?;
    if !path.starts_with(base) {
        return Err(format!("{what} must live under {}", base.display()));
    }
    if path == base {
        return Err(format!(
            "{what} must be a subdirectory of {}",
            base.display()
        ));
    }
    Ok(())
}

fn validate_app_id(app_id: &str) -> Result<(), String> {
    if app_id.len() < 3 || app_id.len() > 64 {
        return Err("app id must be 3..=64 characters".to_string());
    }
    if !app_id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("app id may only contain lowercase letters, digits and '-'".to_string());
    }
    Ok(())
}

/// Build the bubblewrap invocation for `spec`, enforcing the isolation policy.
///
/// `apps_root` is the host directory that owns all per-app homes
/// (`~/.local/share/mzansi/apps`); `app_home` must be a direct child of it.
/// `host_home` is the invoking user's real home directory, which must never
/// appear in the sandbox arguments.
pub fn build_invocation(
    spec: &SandboxSpec,
    apps_root: &Path,
    host_home: &Path,
) -> Result<SandboxInvocation, String> {
    validate_app_id(&spec.app_id)?;
    validate_absolute(apps_root, "apps root")?;
    validate_absolute(host_home, "host home")?;
    validate_relative_under(&spec.app_home, apps_root, "app home")?;
    validate_relative_under(&spec.prefix_dir, apps_root, "prefix directory")?;
    if spec.app_home.starts_with(&spec.prefix_dir) || spec.prefix_dir.starts_with(&spec.app_home) {
        return Err("app home and prefix directory must not overlap".to_string());
    }
    validate_absolute(&spec.runtime_dir, "runtime directory")?;
    if spec.runtime_dir.starts_with(host_home)
        || spec.app_home.starts_with(&spec.runtime_dir)
        || spec.runtime_dir.starts_with(&spec.app_home)
    {
        return Err("runtime directory must not overlap the user home or app home".to_string());
    }
    if spec.command.is_empty() || spec.command[0].is_empty() {
        return Err("sandbox command must not be empty".to_string());
    }

    let mut args: Vec<String> = vec![
        "--unshare-all".to_string(),
        "--die-with-parent".to_string(),
        "--new-session".to_string(),
        "--proc".to_string(),
        "/proc".to_string(),
        "--dev".to_string(),
        "/dev".to_string(),
        "--tmpfs".to_string(),
        "/tmp".to_string(),
    ];
    if spec.network {
        // Retain the network namespace only when the application has the grant.
        args.push("--share-net".to_string());
    }

    for host_root in ["/usr", "/etc", "/bin", "/sbin", "/lib", "/lib64"] {
        if Path::new(host_root).exists() {
            args.push("--ro-bind".to_string());
            args.push(host_root.to_string());
            args.push(host_root.to_string());
        }
    }
    args.push("--clearenv".to_string());
    args.push("--ro-bind".to_string());
    args.push(spec.runtime_dir.to_string_lossy().into_owned());
    args.push(spec.runtime_dir.to_string_lossy().into_owned());

    // Per-application home only (never the host home).
    args.push("--bind".to_string());
    args.push(spec.app_home.to_string_lossy().into_owned());
    args.push(SANDBOX_HOME.to_string());

    // Per-application Wine prefix, mounted at the WINEPREFIX location inside
    // the sandbox home. The host path is ~/.local/share/mzansi/apps/<id>/prefix.
    args.push("--bind".to_string());
    args.push(spec.prefix_dir.to_string_lossy().into_owned());
    args.push(PREFIX_MOUNT.to_string());

    // Explicit folder grants mapped to the Windows user folders under the sandbox home.
    for grant in &spec.grants {
        validate_absolute(&grant.host, "grant")?;
        if !ALLOWED_GRANTS.contains(&grant.windows_dir.as_str()) {
            return Err(format!(
                "grant folder '{}' is not allowed",
                grant.windows_dir
            ));
        }
        if grant.host == host_home || host_home.starts_with(&grant.host) {
            return Err(
                "grant must not be the user's real home directory or one of its parents"
                    .to_string(),
            );
        }
        if grant.host == spec.app_home || grant.host.starts_with(&spec.app_home) {
            return Err("grant must not overlap the app home".to_string());
        }
        let target = format!("{SANDBOX_HOME}/{}", grant.windows_dir);
        args.push("--bind".to_string());
        args.push(grant.host.to_string_lossy().into_owned());
        args.push(target);
    }

    // Installer: read-only, fixed mount point name.
    if let Some(installer) = &spec.installer {
        validate_absolute(&installer.host, "installer")?;
        let extension = installer.extension.to_ascii_lowercase();
        if extension != "exe" && extension != "msi" {
            return Err("installer extension must be exe or msi".to_string());
        }
        args.push("--ro-bind".to_string());
        args.push(installer.host.to_string_lossy().into_owned());
        args.push(format!("{INSTALLER_MOUNT}.{extension}"));
    }

    // Display sockets: Wayland (preferred) and/or X11 Unix socket directory.
    let runtime_dir = sandbox_runtime_dir(spec.user_id);
    if let Some(socket) = &spec.wayland_socket {
        validate_absolute(socket, "wayland socket")?;
        args.push("--dir".to_string());
        args.push(runtime_dir.clone());
        args.push("--bind".to_string());
        args.push(socket.to_string_lossy().into_owned());
        args.push(format!("{runtime_dir}/wayland-0"));
    }
    if let Some(x11_dir) = &spec.x11_socket_dir {
        validate_absolute(x11_dir, "x11 socket directory")?;
        args.push("--ro-bind".to_string());
        args.push(x11_dir.to_string_lossy().into_owned());
        args.push("/tmp/.X11-unix".to_string());
    }

    // Clean environment: only what Wine and the display stack need.
    let env = [
        ("HOME", SANDBOX_HOME.to_string()),
        ("USER", spec.user_name.clone()),
        ("LOGNAME", spec.user_name.clone()),
        ("WINEPREFIX", format!("{SANDBOX_HOME}/.wine")),
        ("WINEDEBUG", "-all".to_string()),
        ("WINEDLLOVERRIDES", "mscoree,mshtml=".to_string()),
        ("PATH", "/usr/bin:/bin".to_string()),
        ("LANG", "C.UTF-8".to_string()),
        ("XDG_RUNTIME_DIR", runtime_dir),
        ("XDG_SESSION_TYPE", "wayland".to_string()),
    ];
    for (key, value) in &env {
        args.push("--setenv".to_string());
        args.push((*key).to_string());
        args.push(value.clone());
    }
    if spec.wayland_socket.is_some() {
        args.push("--setenv".to_string());
        args.push("WAYLAND_DISPLAY".to_string());
        args.push("wayland-0".to_string());
    }
    if spec.wayland_socket.is_none() {
        // XDG_SESSION_TYPE is only advertised as wayland when a Wayland socket is provided.
        if let Some(position) = args.iter().rposition(|arg| arg == "XDG_SESSION_TYPE") {
            args[position + 1] = "x11".to_string();
        }
    }
    if let Some(x11_dir) = &spec.x11_socket_dir {
        // The X11 display number is encoded in the socket directory name (X0 -> :0).
        let display = std::fs::read_dir(x11_dir)
            .ok()
            .and_then(|entries| {
                entries.filter_map(Result::ok).find_map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    name.strip_prefix('X').map(|number| format!(":{number}"))
                })
            })
            .unwrap_or_else(|| ":0".to_string());
        args.push("--setenv".to_string());
        args.push("DISPLAY".to_string());
        args.push(display);
    }
    args.push("--chdir".to_string());
    args.push(SANDBOX_HOME.to_string());

    // Defence in depth: none of these strings may ever be produced by the builder.
    debug_assert!(!args.iter().any(|arg| arg == &host_home.to_string_lossy()));
    debug_assert!(!args.iter().any(|arg| arg.contains("dbus")));

    args.push("--".to_string());
    args.extend(spec.command.iter().cloned());
    Ok(SandboxInvocation {
        program: BWRAP.to_string(),
        args,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_spec() -> SandboxSpec {
        SandboxSpec {
            app_id: "mzansi-demo-app".to_string(),
            app_home: PathBuf::from("/home/alice/.local/share/mzansi/apps/mzansi-demo-app/home"),
            prefix_dir: PathBuf::from(
                "/home/alice/.local/share/mzansi/apps/mzansi-demo-app/prefix",
            ),
            runtime_dir: PathBuf::from("/usr/lib/mzansi/wine/wine-10.0"),
            installer: None,
            grants: Vec::new(),
            network: false,
            wayland_socket: None,
            x11_socket_dir: None,
            user_name: "alice".to_string(),
            user_id: 1000,
            command: vec![
                "wine".to_string(),
                "C:\\Program Files\\Demo\\demo.exe".to_string(),
            ],
        }
    }

    fn apps_root() -> PathBuf {
        PathBuf::from("/home/alice/.local/share/mzansi/apps")
    }

    fn home() -> PathBuf {
        PathBuf::from("/home/alice")
    }

    fn value_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        args.windows(2)
            .find(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
    }

    #[test]
    fn default_invocation_is_network_denied_home_isolated_and_clean() {
        let invocation = build_invocation(&base_spec(), &apps_root(), &home()).expect("valid spec");
        assert_eq!(invocation.program, "/usr/bin/bwrap");
        let args = &invocation.args;
        assert!(args.contains(&"--unshare-all".to_string()));
        assert!(
            !args.contains(&"--share-net".to_string()),
            "network must be denied by default"
        );
        assert!(args.contains(&"--die-with-parent".to_string()));
        assert!(args.contains(&"--new-session".to_string()));
        assert!(value_after(args, "--proc") == Some("/proc"));
        assert!(value_after(args, "--dev") == Some("/dev"));
        assert!(value_after(args, "--tmpfs") == Some("/tmp"));
        assert_eq!(value_after(args, "--chdir"), Some(SANDBOX_HOME));
        // Host home never appears; only the app home is bound at /home/user.
        assert!(
            !args.iter().any(|arg| arg == "/home/alice"),
            "host home leaked: {args:?}"
        );
        assert!(args.windows(3).any(|w| w[0] == "--bind"
            && w[1] == "/home/alice/.local/share/mzansi/apps/mzansi-demo-app/home"
            && w[2] == "/home/user"));
        assert!(args.windows(3).any(|w| w[0] == "--ro-bind"
            && w[1] == "/usr/lib/mzansi/wine/wine-10.0"
            && w[2] == "/usr/lib/mzansi/wine/wine-10.0"));
        // No session/system bus, no host /run or real /tmp.
        assert!(
            !args
                .iter()
                .any(|arg| arg.contains("dbus") || arg.contains("/run/user/1000/bus")),
            "bus leaked: {args:?}"
        );
        assert!(
            !args
                .windows(3)
                .any(|w| (w[0] == "--bind" || w[0] == "--ro-bind") && w[1] == "/tmp")
        );
        assert!(
            !args
                .windows(3)
                .any(|w| (w[0] == "--bind" || w[0] == "--ro-bind") && w[1] == "/home")
        );
        // Environment is cleared and rebuilt with fixed values.
        assert!(args.contains(&"--clearenv".to_string()));
        assert!(
            args.windows(3)
                .any(|w| w[0] == "--setenv" && w[1] == "HOME" && w[2] == "/home/user")
        );
        assert!(
            args.windows(3)
                .any(|w| w[0] == "--setenv" && w[1] == "WINEPREFIX" && w[2] == "/home/user/.wine")
        );
        // Command follows the "--" separator.
        let separator = args.iter().position(|arg| arg == "--").expect("separator");
        assert_eq!(
            &args[separator + 1..],
            &[
                "wine".to_string(),
                "C:\\Program Files\\Demo\\demo.exe".to_string()
            ]
        );
        assert_eq!(invocation.argv()[0], "/usr/bin/bwrap");
    }

    #[test]
    fn network_is_only_enabled_by_explicit_grant() {
        let mut spec = base_spec();
        spec.network = true;
        let invocation = build_invocation(&spec, &apps_root(), &home()).unwrap();
        assert!(invocation.args.contains(&"--share-net".to_string()));
    }

    #[test]
    fn installer_is_bound_read_only_at_fixed_mount_point() {
        let mut spec = base_spec();
        spec.installer = Some(InstallerMount {
            host: PathBuf::from("/home/alice/Downloads/mzansi-demo-setup.exe"),
            extension: "EXE".to_string(),
        });
        spec.command = vec![
            "wine".to_string(),
            "/input/installer.exe".to_string(),
            "/S".to_string(),
        ];
        let invocation = build_invocation(&spec, &apps_root(), &home()).unwrap();
        assert!(invocation.args.windows(3).any(|w| w[0] == "--ro-bind"
            && w[1] == "/home/alice/Downloads/mzansi-demo-setup.exe"
            && w[2] == "/input/installer.exe"));
        assert!(
            !invocation
                .args
                .windows(3)
                .any(|w| w[0] == "--bind" && w[2] == "/input/installer.exe")
        );

        let mut bad = spec.clone();
        bad.installer = Some(InstallerMount {
            host: PathBuf::from("/home/alice/Downloads/evil.sh"),
            extension: "sh".to_string(),
        });
        assert!(build_invocation(&bad, &apps_root(), &home()).is_err());
    }

    #[test]
    fn grants_are_validated_and_mapped_to_windows_folders() {
        let mut spec = base_spec();
        spec.grants.push(Grant {
            host: PathBuf::from("/home/alice/Documents/Shared Work"),
            windows_dir: "Documents".to_string(),
        });
        let invocation = build_invocation(&spec, &apps_root(), &home()).unwrap();
        assert!(invocation.args.windows(3).any(|w| w[0] == "--bind"
            && w[1] == "/home/alice/Documents/Shared Work"
            && w[2] == "/home/user/Documents"));

        for bad_dir in ["/home/user", "AppData", "..", "Desktop/../.."] {
            let mut bad = base_spec();
            bad.grants.push(Grant {
                host: PathBuf::from("/home/alice/Documents"),
                windows_dir: bad_dir.to_string(),
            });
            assert!(
                build_invocation(&bad, &apps_root(), &home()).is_err(),
                "accepted windows_dir {bad_dir}"
            );
        }
        // Host home itself, paths outside absolute form or containing '..' are refused.
        for bad_host in [
            "/home/alice",
            "/home/alice/../bob/Documents",
            "relative/path",
            "/",
        ] {
            let mut bad = base_spec();
            bad.grants.push(Grant {
                host: PathBuf::from(bad_host),
                windows_dir: "Documents".to_string(),
            });
            assert!(
                build_invocation(&bad, &apps_root(), &home()).is_err(),
                "accepted host {bad_host}"
            );
        }
    }

    #[test]
    fn wayland_socket_is_exposed_without_the_bus() {
        let mut spec = base_spec();
        spec.wayland_socket = Some(PathBuf::from("/run/user/1000/wayland-0"));
        let invocation = build_invocation(&spec, &apps_root(), &home()).unwrap();
        assert!(invocation.args.windows(3).any(|w| w[0] == "--bind"
            && w[1] == "/run/user/1000/wayland-0"
            && w[2] == "/run/user/1000/wayland-0"));
        assert!(
            invocation
                .args
                .windows(3)
                .any(|w| w[0] == "--setenv" && w[1] == "WAYLAND_DISPLAY" && w[2] == "wayland-0")
        );
        assert!(
            !invocation
                .args
                .windows(3)
                .any(|w| (w[0] == "--bind" || w[0] == "--ro-bind") && w[1].contains("bus"))
        );
    }

    #[test]
    fn app_id_and_app_home_are_strictly_validated() {
        let mut spec = base_spec();
        spec.app_id = "Bad_ID".to_string();
        assert!(build_invocation(&spec, &apps_root(), &home()).is_err());
        spec.app_id = "ok-app".to_string();
        spec.app_home = PathBuf::from("/home/alice/other-dir");
        assert!(build_invocation(&spec, &apps_root(), &home()).is_err());
        spec.app_home = apps_root();
        assert!(build_invocation(&spec, &apps_root(), &home()).is_err());
        // Prefix directory must live under the apps root and not overlap the app home.
        let mut bad_prefix = base_spec();
        bad_prefix.prefix_dir = PathBuf::from("/home/alice/.wine");
        assert!(build_invocation(&bad_prefix, &apps_root(), &home()).is_err());
        bad_prefix.prefix_dir =
            PathBuf::from("/home/alice/.local/share/mzansi/apps/mzansi-demo-app/home/.wine");
        assert!(build_invocation(&bad_prefix, &apps_root(), &home()).is_err());
        spec.app_home = PathBuf::from("/home/alice/.local/share/mzansi/apps/ok-app/home");
        spec.runtime_dir = PathBuf::from("/home/alice/.local/share/mzansi/apps/ok-app/home/wine");
        assert!(build_invocation(&spec, &apps_root(), &home()).is_err());
        spec.runtime_dir = PathBuf::from("/usr/lib/mzansi/wine/wine-10.0");
        assert!(build_invocation(&spec, &apps_root(), &home()).is_ok());
    }
}
