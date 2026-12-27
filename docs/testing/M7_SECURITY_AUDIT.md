# M7.1 Security Audit and Threat-Model Review (initial pass)

**Date:** 2026-12-27  
**Status:** Initial M7.1 pass completed; remediation started and partially built/verified. **G7 is NOT met** and no release candidate is claimable. The audit was first performed after the M6.2 verification on ISO `2c2105e2…` (commit `87dfaa7`). The A-1 code fix and H-2 confinement mitigation are built into ISO `f90bbee6…` (commit `638f142`), re-verified by M5.1 live PASS 40/40 and M6.2 install/boot PASS (`docs/testing/evidence/m5/recheck-f90bbee6/`, `docs/testing/evidence/m6/install-f90bbee6/`).  
**Evidence:** `docs/testing/evidence/m7/security-checks.txt`, `workspace-tests.log`; M3/M4/M5/M6 reports and tests; `cargo test -p mzansi-appd` and workspace test log after the fix.

## 1. Scope and threat model

Assets and boundaries reviewed:

| Boundary | Components reviewed |
| --- | --- |
| Unprivileged local user → privileged D-Bus services | `mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd`, `mzansi-recd`; D-Bus policy XML, polkit policies, caller-identity resolution (`mzansi-ipc/src/polkit.rs`), method-level authorization |
| Privileged service command execution | `pkgd` apt/dpkg backend, `secd` ufw invocation, `recd` btrfs/restic/tar/rsync/journalctl invocation, pre-update hook, argument validation, logging/redaction |
| Kernel confinement | AppArmor profiles `mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd`, `mzansi-recd`; systemd unit hardening (`NoNewPrivileges`, `ProtectSystem`, `PrivateTmp`, capability bounding sets, address-family restrictions) |
| Untrusted Windows installers/apps | `mzansi-appd` registry/D-Bus service, installer size/argument limits, `mzansi-sandbox` bwrap argv construction, folder grants, network toggle, systemd user scope supervision, compatibility DB honesty |
| Installer/storage | Calamares launcher (`pkexec /usr/bin/mzansi-installer`), destructive confirmation, partition/layout config, post-install script, bootloader, `/etc/sudoers` group handling |
| Updates/recovery | Signed local APT repository (development key), `pkgd` transaction controls, `recd` backup/restore/diagnostics, fail-closed boot-repair/recovery-USB hooks |
| Artifact hygiene | SUID/SGID inventory, world-writable files, secrets/private keys in repo/image, AppArmor syntax, license/SBOM coverage, vulnerability scanning |

## 2. Positive controls verified

- **Caller identity:** services never accept caller-supplied identity; the unique bus name is taken from the D-Bus header, mapped through `GetConnectionUnixUser`, and checked with polkit `CheckAuthorization` as a `system-bus-name` subject (`mzansi-ipc/src/polkit.rs`). Failures and unreachable polkit fail closed (`AccessDenied`). Root (UID 0) bypass is explicit and expected.
- **D-Bus policy:** only `root` may own `os.mzansi.{Hardware,Packages,Recovery,Security}`; all mutating methods are additionally polkit-gated inside each service. Non-root denials were exercised live in M3/M5 (recorded in `M3_TEST_REPORT.md` and `M5_TEST_REPORT.md`).
- **No shell / fixed argv:** `pkgd` uses absolute binaries, constant argument templates plus a validated package name (`[a-z0-9+.-]`, length-limited), cleared environment, and protected-package removal checks; `secd` invokes only `/usr/sbin/ufw --force enable|disable`; `recd` validates snapshot names/reasons/repository/restore target/backup paths, rejects symlink backup sources, and passes the restic passphrase only in the child environment (verified by tests and M5 live run). Calamares is launched with a fixed argv; no user-controlled arguments reach root scripts.
- **Wine sandbox (`mzansi-sandbox`):** bwrap argv forces `--unshare-all --die-with-parent --new-session --clearenv`, denies network unless the per-app grant is enabled, never exposes the real host home, binds only per-app home/prefix, ro-binds host system dirs and runtime, binds installer read-only, binds display sockets narrowly, and does not bind the session D-Bus socket. M4 live probes confirmed `network=denied`, `host_home_visible=no`, `host_apps_visible=no`, ungranted file refusal, and network toggle behavior.
- **Installer safety:** the destructive "Erase disk" step requires an explicit "Install Now" confirmation; the installed-system admin user is placed in `sudo` only via Calamares' `sudoersGroup`; live-only casper check units are masked.
- **Artifact hygiene:** 17 SUID/SGID files exist in the image rootfs and all are standard Ubuntu base-OS paths (none under `/usr/libexec/mzansi` or Mzansi binaries); no world-writable non-sticky regular files/dirs exist outside excluded virtual/temp trees; no `PRIVATE KEY` markers in Git-tracked files; all four AppArmor profiles compile with `apparmor_parser -Q`; `/etc/ufw/ufw.conf` has `ENABLED=yes` and `ufw.service` is enabled in both the rootfs and the last installed target.

## 3. Findings and disposition

| ID | Severity | Finding | Status / disposition |
| --- | --- | --- | --- |
| A-1 | Medium | `mzansi-appd` `validate_grant` accepted any real directory under the user's home except the Mzansi apps directory, including hidden directories such as `~/.ssh`, `~/.gnupg`, `~/.config`, `~/.local` and `~/.password-store`. A user-supplied grant (CLI `mzansi-apps grant` or session D-Bus `GrantFolder`) could therefore bind credential/configuration directories into a Windows app sandbox. It required an explicit grant by the same user (no cross-user escalation). | **FIXED and built into ISO `f90bbee6…`.** Hidden-path components relative to the canonical home are rejected in `engine/crates/mzansi-appd/src/service.rs`; D-Bus integration test extended with `.ssh`, `.config`, `.local/share/secret` refusal; `cargo test -p mzansi-appd` and full workspace tests pass. |
| H-1 | High (accepted residual / release blocker) | `mzansi-pkgd` AppArmor profile grants `capability,` (all capabilities), `mount`, `umount`, `pivot_root`, `signal`, `network`, and broad write access to `/usr`, `/etc`, `/var`, `/run`, `/dev`, `/tmp`, `/opt`, `/srv`. DPkg maintainer scripts inherit the profile. The service is polkit-gated root package management, but a compromised package script/repository has near-unrestricted root power; child-profile confinement and repository trust hardening are not implemented. | **Open.** Tracked for M7 remediation (maintainer-script/child profile design, capability reduction, or architecture change). G7 criterion 1 ("zero open critical/high") is not met. |
| H-2 | High → **partially mitigated; residual Medium** | `mzansi-recd` AppArmor profile ran restic/tar/rsync/journalctl children in-profile as root with `network`, `mknod`, `dac_override`, `dac_read_search`, `fowner`, `chown`, `fsetid`, `net_admin`, and write access to `/dev/**`, `/home/**`, `/var/lib/mzansi/**`, `/mnt`, `/media`, `/run/media`. | **Mitigated in source and re-verified live on ISO `f90bbee6…`**: removed `network,` (local repository paths only), unit `RestrictAddressFamilies=AF_UNIX`, removed `capability mknod`, replaced `/dev/** rwklm` with explicit nodes (`/dev/null`, `/dev/zero`, `/dev/full`, `/dev/random`, `/dev/urandom`, `/dev/btrfs-control`, `/dev/tty`). M5.1 live regression **PASS 40/40** (716.92 s) on `f90bbee6…`, incl. diagnostics (journalctl/mzansi CLI/tar) and restic backup/restore (`docs/testing/evidence/m5/recheck-f90bbee6/`). **Residual:** broad read/write of `/home`, `/var/lib/mzansi`, `/mnt`, `/media`, `/run/media`, DAC-override caps and `/usr/bin/** rix` remain; Btrfs snapshot/delete under this profile is not exercised live (overlay root); per-operation child profiles still future work. |
| M-1 | Medium (functional/security) | Polkit calls are non-interactive (`allow_interaction=false`); admin actions requiring `auth_admin*` fail closed for non-root users even when they are in `sudo`. GUI apps cannot complete privileged actions yet; conversely enabling interaction needs `polkit-kde-agent-1` validation and re-running non-root denial tests. | **Open** (M3/M5 gap). Currently fails closed; no silent authorization bypass. |
| M-2 | Medium (key custody) | Development archive key lives at `/home/mzansi/.config/mzansi/dev-gnupg` (mode 700, user-owned, outside repo/rootfs; UID clearly `(NON-PRODUCTION)`), generated with an empty passphrase. Acceptable only for development; any release use would be a critical failure. | **Open by design.** Production key ceremony, offline root, role-separated subkeys, revocation and clean-keyring verification are not performed (M7.2). |
| M-3 | Medium (supply-chain assurance) | No dependency vulnerability/CVE scan has been run against the 1,189-package image. Builder has `ubuntu-security-status`/`pro` but no `debsecan`, `trivy`, `grype`, `osv-scanner` or equivalent configured; package currency against Ubuntu security advisories is unverified in this pass. | **Open.** Required for M7.1/G7. |
| M-4 | Medium (compliance) | SBOM license fields are `NOASSERTION` for all entries; 1,174 Ubuntu packages ship `/usr/share/doc/<pkg>/copyright`, but **15 Mzansi-built packages** ship no copyright file and the repository has no `LICENSE` (decision D10 still open). | **Open.** M7.4 compliance work; concrete counts in `evidence/m7/security-checks.txt`. |
| L-1 | Low | `mzansi-installer` runs `/usr/bin/calamares -d` (debug logging) as root via pkexec. | **Open (low).** Consider dropping `-d` for release builds; no user-controlled arguments are passed. |
| L-2 | Low | Folder grants can still target any non-hidden directory under the home (e.g. `~/snap`, `~/Desktop`), and grants are absolute host paths. This is same-user, explicit, and now blocks hidden secrets/config paths. | **Accepted residual**; UI/portal mediation is future work. |
| L-3 | Low | Live-only `casper` packages remain installed in the target (services masked). | **Open** M6.3 cleanup; masked units verified with 0 failed units on `2c2105e2…`. |

No **critical** finding was identified in this pass. After the M7.1 mitigations built into ISO `f90bbee6…`, H-2 is partially mitigated and re-verified live for M5.1 flows (residual Medium); **H-1 remains an open High finding** and M-1/M-3/M-4 remain open, so **G7 exit criterion 1 is not met**.

## 4. Sandbox and authorization penetration probes

- Private-bus tests with failing/deny authorizers for `pkgd`, `secd`, `recd` and `appd`-related flows: unauthorized calls return `AccessDenied`/`polkit denied` without side effects (workspace tests, M3/M4/M5 reports).
- M4 live sandbox probes on `2433f4d1…`: network denied by default, host home/apps not visible, ungranted file launch refused, home-directory grant refused, superuser/environment clean (`M4_TEST_REPORT.md`).
- New M7.1 probe: hidden-directory grants (`~/.ssh`, `~/.config`, `~/.local/share/secret`) refused by the `mzansi-appd` D-Bus integration test.
- Not yet performed: memory-safety/fuzz campaign on EXE/MSI/PE/LNK parsers, privilege-escalation testing against the full installed system as an unprivileged user beyond M3/M5 denial tests, and syscall-level sandbox escape testing.

## 5. Remediation required before G7

1. Close H-1 (recurring High) and H-2's residual Medium (broad `/home`/`/var/lib/mzansi`/`/mnt` read-write as root, DAC-override caps, child profiles, Btrfs snapshot profile validation) or record a formally accepted risk with architectural mitigation.
2. Enable and validate interactive polkit authorization with the KDE agent, then re-run non-root denial tests (M-1).
3. Execute a real dependency vulnerability/license scan and remediate critical/high findings (M-3).
4. Complete the license/SBOM/third-party notice audit and select project licenses (M-4/D10).
5. Re-run M3/M4 regression suites on the current ISO `f90bbee6…` (M5.1 40/40 and M6.2 install/boot already re-verified).
6. Perform the production key ceremony per ADR-0007 (M7.2) — not attempted here.
