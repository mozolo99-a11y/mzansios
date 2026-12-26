//! Security posture collection from kernel interfaces and configuration files.
//!
//! Every value is read from a real source (efivars, sysfs, securityfs, ufw
//! configuration, crypttab, device-mapper UUIDs, the package service). When a
//! source is unavailable the status says so explicitly; nothing is assumed to
//! be protected by default.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use mzansi_ipc::now_rfc3339;
use serde::Serialize;

/// Filesystem locations used for posture collection.
#[derive(Debug, Clone)]
pub struct Roots {
    /// sysfs root (normally `/sys`).
    pub sys: PathBuf,
    /// Configuration root (normally `/etc`).
    pub etc: PathBuf,
    /// Path to the ufw binary (normally `/usr/sbin/ufw`).
    pub ufw_bin: PathBuf,
}

impl Roots {
    /// Real system roots.
    pub fn system_default() -> Self {
        Self {
            sys: PathBuf::from("/sys"),
            etc: PathBuf::from("/etc"),
            ufw_bin: PathBuf::from("/usr/sbin/ufw"),
        }
    }
}

/// Secure Boot state.
#[derive(Debug, Clone, Serialize)]
pub struct SecureBootStatus {
    /// `enabled`, `disabled` or `unsupported`.
    pub state: String,
    /// Human-readable explanation.
    pub detail: String,
}

/// AppArmor state and profile counts.
#[derive(Debug, Clone, Serialize)]
pub struct AppArmorStatus {
    /// Whether AppArmor is enabled in the running kernel.
    pub enabled: bool,
    /// Number of profiles in enforce mode.
    pub enforcing: u32,
    /// Number of profiles in complain mode.
    pub complain: u32,
    /// Human-readable explanation.
    pub detail: String,
}

/// UFW firewall state.
#[derive(Debug, Clone, Serialize)]
pub struct FirewallStatus {
    /// Backend identifier.
    pub backend: String,
    /// Whether the ufw tool is installed.
    pub installed: bool,
    /// Whether ufw is enabled.
    pub active: bool,
    /// Default incoming policy (`deny`, `allow` or `unknown`).
    pub default_incoming: String,
    /// Number of configured rule tuples.
    pub rule_count: u32,
    /// Human-readable explanation.
    pub detail: String,
}

/// Disk encryption posture.
#[derive(Debug, Clone, Serialize)]
pub struct DiskEncryptionStatus {
    /// `luks-active`, `none-detected` or `unknown`.
    pub state: String,
    /// Names of crypttab entries or active LUKS device-mapper devices.
    pub volumes: Vec<String>,
    /// Human-readable explanation.
    pub detail: String,
}

/// Pending update information (delegated to `mzansi-pkgd`).
#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    /// `available`, `unavailable` or `unknown`.
    pub status: String,
    /// Number of pending security updates when known.
    pub pending_security: Option<u32>,
    /// Number of pending updates when known.
    pub pending_total: Option<u32>,
    /// Human-readable explanation.
    pub detail: String,
}

/// Antivirus representation. Mzansi OS does not integrate or claim one.
#[derive(Debug, Clone, Serialize)]
pub struct AntivirusStatus {
    /// Always `not-integrated`.
    pub status: String,
    /// Explicit statement shown to users.
    pub claim: String,
}

/// Complete security status document (`schema` 1).
#[derive(Debug, Clone, Serialize)]
pub struct SecurityStatus {
    /// Document schema version.
    pub schema: u32,
    /// Collection time (UTC, RFC 3339).
    pub generated_at: String,
    /// Secure Boot state.
    pub secure_boot: SecureBootStatus,
    /// AppArmor state.
    pub apparmor: AppArmorStatus,
    /// Firewall state.
    pub firewall: FirewallStatus,
    /// Disk encryption state.
    pub disk_encryption: DiskEncryptionStatus,
    /// Update state delegated to mzansi-pkgd.
    pub updates: UpdateStatus,
    /// Antivirus representation.
    pub antivirus: AntivirusStatus,
    /// Collected warnings (empty when everything known is healthy).
    pub warnings: Vec<String>,
    /// Suggested actions derived from the current state.
    pub recommendations: Vec<String>,
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn collect_secure_boot(roots: &Roots) -> SecureBootStatus {
    let efi = roots.sys.join("firmware/efi");
    if !efi.exists() {
        return SecureBootStatus {
            state: "unsupported".to_string(),
            detail: "The system did not boot through EFI firmware; Secure Boot is not available."
                .to_string(),
        };
    }
    if let Ok(entries) = fs::read_dir(efi.join("efivars")) {
        for entry in entries.filter_map(Result::ok) {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("SecureBoot-")
            {
                if let Ok(bytes) = fs::read(entry.path()) {
                    return if bytes.last().copied() == Some(1) {
                        SecureBootStatus {
                            state: "enabled".to_string(),
                            detail: "UEFI Secure Boot is enabled (efivars SecureBoot=1)."
                                .to_string(),
                        }
                    } else {
                        SecureBootStatus {
                            state: "disabled".to_string(),
                            detail: "UEFI Secure Boot is disabled (efivars SecureBoot=0)."
                                .to_string(),
                        }
                    };
                }
            }
        }
    }
    SecureBootStatus {
        state: "disabled".to_string(),
        detail: "EFI boot detected but the SecureBoot efivar could not be read.".to_string(),
    }
}

fn collect_apparmor(roots: &Roots) -> AppArmorStatus {
    let enabled_flag =
        read_trimmed(&roots.sys.join("module/apparmor/parameters/enabled")).unwrap_or_default();
    let enabled = enabled_flag.eq_ignore_ascii_case("Y");
    let mut enforcing = 0_u32;
    let mut complain = 0_u32;
    if let Ok(profiles) = fs::read_to_string(roots.sys.join("kernel/security/apparmor/profiles")) {
        for line in profiles.lines() {
            if line.contains("(enforce)") {
                enforcing = enforcing.saturating_add(1);
            } else if line.contains("(complain)") {
                complain = complain.saturating_add(1);
            }
        }
    }
    let detail = if enabled {
        format!(
            "AppArmor is enabled with {enforcing} profile(s) in enforce mode and {complain} in complain mode."
        )
    } else if enabled_flag.is_empty() {
        "AppArmor kernel support is not present. If a profile is in use it appears as unconfined."
            .to_string()
    } else {
        "AppArmor is present in the kernel but disabled.".to_string()
    };
    AppArmorStatus {
        enabled,
        enforcing,
        complain,
        detail,
    }
}

fn collect_firewall(roots: &Roots) -> FirewallStatus {
    let installed = roots.ufw_bin.exists();
    let ufw_conf = fs::read_to_string(roots.etc.join("ufw/ufw.conf")).unwrap_or_default();
    let mut configured_enabled = false;
    for line in ufw_conf.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("ENABLED=") {
            configured_enabled = value.trim().eq_ignore_ascii_case("yes");
        }
    }
    let defaults = fs::read_to_string(roots.etc.join("default/ufw")).unwrap_or_default();
    let mut default_incoming = "unknown".to_string();
    for line in defaults.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("DEFAULT_INPUT_POLICY=") {
            let value = value.trim().trim_matches('"');
            default_incoming =
                if value.eq_ignore_ascii_case("DROP") || value.eq_ignore_ascii_case("REJECT") {
                    "deny".to_string()
                } else if value.eq_ignore_ascii_case("ACCEPT") {
                    "allow".to_string()
                } else {
                    "unknown".to_string()
                };
        }
    }
    let mut rule_count = 0_u32;
    for file in ["ufw/user.rules", "ufw/user6.rules"] {
        if let Ok(text) = fs::read_to_string(roots.etc.join(file)) {
            rule_count = rule_count.saturating_add(
                u32::try_from(
                    text.lines()
                        .filter(|line| line.contains("### tuple ###"))
                        .count(),
                )
                .unwrap_or(0),
            );
        }
    }
    let active = installed && configured_enabled;
    let detail = if !installed {
        "ufw is not installed in this image.".to_string()
    } else if active {
        format!(
            "ufw is enabled (default incoming: {default_incoming}, {rule_count} rule tuple(s) configured)."
        )
    } else {
        "ufw is installed but not enabled; incoming connections are not filtered by ufw."
            .to_string()
    };
    FirewallStatus {
        backend: "ufw".to_string(),
        installed,
        active,
        default_incoming,
        rule_count,
        detail,
    }
}

fn collect_disk_encryption(roots: &Roots) -> DiskEncryptionStatus {
    let mut volumes: Vec<String> = Vec::new();
    if let Ok(crypttab) = fs::read_to_string(roots.etc.join("crypttab")) {
        for line in crypttab.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.split_whitespace().next() {
                if !volumes.iter().any(|existing| existing == name) {
                    volumes.push(name.to_string());
                }
            }
        }
    }
    let block = roots.sys.join("class/block");
    if let Ok(entries) = fs::read_dir(&block) {
        let mut dm_names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with("dm-").then_some(name)
            })
            .collect();
        dm_names.sort();
        for name in dm_names {
            if let Some(uuid) = read_trimmed(&block.join(&name).join("dm/uuid")) {
                if uuid.starts_with("CRYPT-LUKS")
                    && !volumes.iter().any(|existing| existing == &name)
                {
                    volumes.push(name);
                }
            }
        }
    }
    if volumes.is_empty() {
        DiskEncryptionStatus {
            state: "none-detected".to_string(),
            volumes,
            detail: "No LUKS volumes are active or configured in /etc/crypttab. The live image runs from an unencrypted squashfs; optional LUKS2 disk encryption is an installer feature planned for milestone M6.".to_string(),
        }
    } else {
        DiskEncryptionStatus {
            state: "luks-active".to_string(),
            volumes,
            detail: "LUKS device-mapper volumes or crypttab entries were detected.".to_string(),
        }
    }
}

fn build_recommendations(
    secure_boot: &SecureBootStatus,
    apparmor: &AppArmorStatus,
    firewall: &FirewallStatus,
    encryption: &DiskEncryptionStatus,
) -> Vec<String> {
    let mut recommendations = Vec::new();
    if firewall.installed && !firewall.active {
        recommendations.push("Enable the firewall: `mzansi security firewall enable` (requires administrator authorization).".to_string());
    }
    if firewall.installed && firewall.active && firewall.default_incoming == "allow" {
        recommendations.push("Set the default incoming firewall policy to deny.".to_string());
    }
    if !apparmor.enabled {
        recommendations.push("AppArmor is not enabled in this kernel; application confinement profiles are not being enforced.".to_string());
    }
    if secure_boot.state == "disabled" {
        recommendations.push("Secure Boot is currently disabled in firmware.".to_string());
    }
    if encryption.state == "none-detected" {
        recommendations.push("This live session is not encrypted. Choose LUKS2 disk encryption when installing Mzansi OS (installer arrives in milestone M6).".to_string());
    }
    recommendations
}

/// Collect the complete security posture. `updates` is provided by the caller
/// (normally queried from `mzansi-pkgd`) so this function stays synchronous
/// and fixture-testable.
pub fn collect_status(roots: &Roots, updates: UpdateStatus) -> SecurityStatus {
    let secure_boot = collect_secure_boot(roots);
    let apparmor = collect_apparmor(roots);
    let firewall = collect_firewall(roots);
    let disk_encryption = collect_disk_encryption(roots);
    let mut warnings = Vec::new();
    if firewall.installed && !firewall.active {
        warnings.push("The firewall is not enabled.".to_string());
    }
    if !apparmor.enabled {
        warnings.push("AppArmor is not enabled.".to_string());
    }
    if secure_boot.state == "disabled" {
        warnings.push("Secure Boot is disabled.".to_string());
    }
    let recommendations =
        build_recommendations(&secure_boot, &apparmor, &firewall, &disk_encryption);
    SecurityStatus {
        schema: 1,
        generated_at: now_rfc3339(),
        secure_boot,
        apparmor,
        firewall,
        disk_encryption,
        updates,
        antivirus: AntivirusStatus {
            status: "not-integrated".to_string(),
            claim: "No antivirus engine is integrated in Mzansi OS. No antivirus protection is installed or claimed; do not rely on one.".to_string(),
        },
        warnings,
        recommendations,
    }
}

/// Apply the firewall state with the fixed `/usr/sbin/ufw --force enable|disable`
/// invocation. No caller-controlled data reaches the argument list.
pub fn apply_firewall(roots: &Roots, enable: bool) -> Result<(), String> {
    if !roots.ufw_bin.exists() {
        return Err("ufw is not installed; the firewall state cannot be changed".to_string());
    }
    let action = if enable { "enable" } else { "disable" };
    let output = Command::new(&roots.ufw_bin)
        .args(["--force", action])
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| format!("could not run ufw: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let tail = mzansi_ipc::sanitize_log_tail(&combined, 400);
    Err(format!(
        "ufw --force {action} failed ({}): {tail}",
        output.status
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fixture(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("mzansi-secd-fixture-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        root
    }

    fn write(root: &Path, relative: &str, contents: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, contents).expect("write");
    }

    fn roots(root: &Path, ufw_installed: bool) -> Roots {
        let ufw = root.join("usr/sbin/ufw");
        if ufw_installed {
            fs::create_dir_all(ufw.parent().expect("parent")).expect("mkdir");
            fs::write(&ufw, "#!/bin/sh\nexit 0\n").expect("write ufw");
        }
        Roots {
            sys: root.join("sys"),
            etc: root.join("etc"),
            ufw_bin: ufw,
        }
    }

    fn unknown_updates() -> UpdateStatus {
        UpdateStatus {
            status: "unknown".to_string(),
            pending_security: None,
            pending_total: None,
            detail: "not queried".to_string(),
        }
    }

    #[test]
    fn secure_boot_reads_efivar_values() {
        let root = fixture("sb");
        write(&root, "sys/firmware/efi/efivars/SecureBoot-8be4df61", "x");
        fs::write(
            root.join("sys/firmware/efi/efivars/SecureBoot-8be4df61"),
            [6, 0, 0, 0, 1],
        )
        .unwrap();
        let status = collect_secure_boot(&roots(&root, true));
        assert_eq!(status.state, "enabled");
        fs::write(
            root.join("sys/firmware/efi/efivars/SecureBoot-8be4df61"),
            [6, 0, 0, 0, 0],
        )
        .unwrap();
        assert_eq!(collect_secure_boot(&roots(&root, true)).state, "disabled");
        let empty = fixture("sb-none");
        assert_eq!(
            collect_secure_boot(&roots(&empty, true)).state,
            "unsupported"
        );
    }

    #[test]
    fn apparmor_counts_enforce_and_complain_profiles() {
        let root = fixture("aa");
        write(&root, "sys/module/apparmor/parameters/enabled", "Y\n");
        write(
            &root,
            "sys/kernel/security/apparmor/profiles",
            "/usr/bin/mzansi-hwd (enforce)\n/usr/bin/foo (complain)\n/usr/bin/bar (enforce)\n",
        );
        let aa = collect_apparmor(&roots(&root, true));
        assert!(aa.enabled);
        assert_eq!(aa.enforcing, 2);
        assert_eq!(aa.complain, 1);
        let empty = fixture("aa-none");
        let aa = collect_apparmor(&roots(&empty, true));
        assert!(!aa.enabled);
        assert_eq!(aa.enforcing, 0);
    }

    #[test]
    fn firewall_reports_active_rules_and_default_policy() {
        let root = fixture("fw");
        write(&root, "etc/ufw/ufw.conf", "# comment\nENABLED=yes\n");
        write(&root, "etc/default/ufw", "DEFAULT_INPUT_POLICY=\"DROP\"\n");
        write(
            &root,
            "etc/ufw/user.rules",
            "### tuple ### allow tcp 22 0.0.0.0/0 any\n### tuple ### allow tcp 80 0.0.0.0/0 any\n",
        );
        write(
            &root,
            "etc/ufw/user6.rules",
            "### tuple ### allow tcp 22 ::/0 any\n",
        );
        let fw = collect_firewall(&roots(&root, true));
        assert!(fw.installed && fw.active);
        assert_eq!(fw.default_incoming, "deny");
        assert_eq!(fw.rule_count, 3);
        assert_eq!(fw.backend, "ufw");

        write(&root, "etc/ufw/ufw.conf", "ENABLED=no\n");
        let fw = collect_firewall(&roots(&root, true));
        assert!(fw.installed && !fw.active);

        fs::remove_file(root.join("usr/sbin/ufw")).unwrap();
        let not_installed = collect_firewall(&roots(&root, false));
        assert!(!not_installed.installed);
        assert!(!not_installed.active);
    }

    #[test]
    fn disk_encryption_detects_crypttab_and_dm_luks() {
        let root = fixture("luks");
        let none = collect_disk_encryption(&roots(&root, true));
        assert_eq!(none.state, "none-detected");
        assert!(none.volumes.is_empty());
        assert!(none.detail.contains("M6"));

        write(
            &root,
            "etc/crypttab",
            "# comment\ncryptroot UUID=1234 none luks,discard\n",
        );
        let with_tab = collect_disk_encryption(&roots(&root, true));
        assert_eq!(with_tab.state, "luks-active");
        assert_eq!(with_tab.volumes, vec!["cryptroot"]);

        let root2 = fixture("luks-dm");
        write(
            &root2,
            "sys/class/block/dm-0/dm/uuid",
            "CRYPT-LUKS2-abc123\n",
        );
        let with_dm = collect_disk_encryption(&roots(&root2, true));
        assert_eq!(with_dm.state, "luks-active");
        assert_eq!(with_dm.volumes, vec!["dm-0"]);
    }

    #[test]
    fn status_is_honest_about_antivirus_and_recommendations() {
        let root = fixture("status");
        write(&root, "etc/ufw/ufw.conf", "ENABLED=no\n");
        let status = collect_status(&roots(&root, true), unknown_updates());
        assert_eq!(status.schema, 1);
        assert_eq!(status.antivirus.status, "not-integrated");
        assert!(status.antivirus.claim.contains("No antivirus"));
        assert!(
            status
                .recommendations
                .iter()
                .any(|line| line.contains("firewall"))
        );
        assert!(
            status
                .recommendations
                .iter()
                .any(|line| line.contains("LUKS2"))
        );
        assert!(status.warnings.iter().any(|line| line.contains("firewall")));
        let json = serde_json::to_value(&status).expect("serialise");
        assert_eq!(json["antivirus"]["status"], "not-integrated");
    }

    #[test]
    fn apply_firewall_uses_fixed_arguments_and_reports_failures() {
        let root = fixture("ufw-apply");
        let log = root.join("ufw.log");
        let ufw = root.join("usr/sbin/ufw");
        fs::create_dir_all(ufw.parent().unwrap()).unwrap();
        fs::write(
            &ufw,
            format!(
                "#!/bin/sh\nprintf '%s ' \"$@\" >> '{}'\nexit 0\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&ufw, fs::Permissions::from_mode(0o755)).unwrap();
        let r = Roots {
            sys: root.join("sys"),
            etc: root.join("etc"),
            ufw_bin: ufw,
        };
        apply_firewall(&r, true).expect("enable succeeds");
        apply_firewall(&r, false).expect("disable succeeds");
        let logged = fs::read_to_string(&log).unwrap();
        assert_eq!(logged, "--force enable --force disable ");

        let failing = root.join("usr/sbin/ufw-fail");
        fs::write(&failing, "#!/bin/sh\necho 'ERROR: problem' >&2\nexit 1\n").unwrap();
        fs::set_permissions(&failing, fs::Permissions::from_mode(0o755)).unwrap();
        let r = Roots {
            sys: root.join("sys"),
            etc: root.join("etc"),
            ufw_bin: failing,
        };
        let error = apply_firewall(&r, true).expect_err("failing ufw must error");
        assert!(
            error.contains("ERROR: problem"),
            "unexpected error: {error}"
        );

        let r = Roots {
            sys: root.join("sys"),
            etc: root.join("etc"),
            ufw_bin: root.join("usr/sbin/missing"),
        };
        assert!(
            apply_firewall(&r, true)
                .unwrap_err()
                .contains("not installed")
        );
    }

    #[test]
    fn real_system_collection_does_not_panic() {
        let status = collect_status(&Roots::system_default(), unknown_updates());
        assert_eq!(status.schema, 1);
        assert!(
            ["enabled", "disabled", "unsupported"].contains(&status.secure_boot.state.as_str())
        );
        assert!(["luks-active", "none-detected"].contains(&status.disk_encryption.state.as_str()));
        assert_eq!(status.antivirus.status, "not-integrated");
    }
}
