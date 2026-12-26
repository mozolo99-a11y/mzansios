# M6 Installer and Recovery Test Report — M6.1 prototype

**Date:** 2026-12-26  
**ISO tested:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `e43b5cd5d77c4d0a3485e6e075068c92fd4af3cec25db9a847bb07200701e8a8`, source commit `0ad464bc3486e9fadc7e845eb8d9d04fbe9aab4e`, 1,169 packages, 2,312,540,160 bytes.  
**Overall result:** **M6.1 prototype PASS — 9/9 checks.** This verifies that the Calamares package, configuration, branding and module set load cleanly on the live ISO and see the attached target disk. **No operating-system install has been performed or booted yet; G6 is NOT met.**  

## 1. M6.1 Calamares prototype test

Harness: `tests/vm/test_m6_installer_proto.py` — QEMU KVM, UEFI Secure Boot, 3 GiB RAM, 2 vCPU, 12 GiB sparse virtio target disk (`/dev/vda`).

| Check | Result | Observed |
| --- | --- | --- |
| Installer packages installed | PASS | `mzansi-calamares` + `calamares` + `calamares-data` installed from the pinned snapshot/local repo (`calamares 3.3.14-0ubuntu25.26.04.1`) |
| Installer files and launcher | PASS | `/usr/bin/mzansi-installer`, `/usr/bin/calamares`, `/usr/share/applications/install-mzansi.desktop` (`Exec=pkexec /usr/bin/mzansi-installer`), `/etc/calamares/settings.conf`, `branding/mzansi/{branding.desc,show.qml,stylesheet.qss}`, module configs present |
| Configuration set | PASS | ≥20 module config files under `/etc/calamares/modules` |
| Target disk visible | PASS | `lsblk` reports `/dev/vda` (`vda 12G disk`, printed without `/dev/` prefix) |
| Branding loaded | PASS | Calamares log: `Using Calamares branding file at "/etc/calamares/branding/mzansi/branding.desc"` and `Loaded branding component "mzansi"` |
| Show modules load | PASS | `welcome@welcome`, `locale@locale`, `keyboard@keyboard`, `partition@partition`, `users@users`, `summary@summary` all log `loading complete` |
| Requirements check | PASS | `All requirements have been checked.` (storage, RAM, root, partitions satisfied on the 12 GiB target/3 GiB VM) |
| No fatal config errors | PASS | 0 `FATAL`/`ERROR:` lines in the offscreen debug run (warnings only: GeoIP style, empty optional configs, `internetCheckUrl` default, `/dev/sdX` smart probing) |
| Partition module sees target | PASS | Partition module debug mentions `/dev/vda` as a candidate device |

Raw evidence: `docs/testing/evidence/m6/` (`m6-proto-result.json`, `m6-proto.log`, `m6-proto-serial.log`, `verify-artifacts.json`, `build-info.json`).

## 2. Defects found and fixed while bringing up M6.1

| Finding | Fix |
| --- | --- |
| `dev-repo.sh` failed with `set: pipefail\r: invalid option name` after Windows edits introduced CRLF | Normalised shell scripts to LF (`dev-repo.sh`, rules, launcher, units, conf/policy/apparmor files); verified no CRLF in scripts |
| Calamares settings complained `hide-back-and-next-during-exec` and `quit-at-end` are required keys | Added both to `settings.conf` |
| `branding.desc` failed YAML conversion at `sidebar: {show: true}` | Calamares 3.3 expects `sidebar: widget` / `navigation: widget` scalars; colours remain in `style:` |
| Offscreen `calamares -c <cfg>` refused to start without a `qml/` directory next to the config | Host validation uses a temp copy with `qml` symlinked to `/usr/share/calamares/qml`; the live package uses Calamares' default `/usr/share/calamares/qml` (no `-c`) |
| Calamares branding requires absolute image files (`/usr/share/pixmaps/mzansi-logo.png`, `/usr/share/wallpapers/Mzansi/contents/images/1920x1080.svg`) | These are shipped by `mzansi-theme` on the live ISO (host validation supplied temporary equivalents) |
| First run of `mzansi-calamares` apt install failed: `Depends: calamares but it is not installable` | Transient chroot DNS failure prevented `apt-get update` from fetching the pinned snapshot; retry succeeded and installed calamares 3.3.14 |
| Prototype test target-disk assertion failed although Calamares saw `/dev/vda` | `lsblk -o NAME` prints `vda` without `/dev/`; assertion corrected |

## 3. What is still missing for M6 / G6

- **No actual installation has been run.** The next step is an interactive/QMP-driven QEMU install to a virtio disk and booting the installed disk under UEFI Secure Boot on/off and BIOS. Module execution issues (partition, mount, unpackfs, bootloader, packages removal, shellprocess enablement) are not yet exercised.
- **Storage matrix:** EXT4, Btrfs, LUKS2 layouts are exposed in `partition.conf` for testing but unvalidated; manual partitioning safety checks and confirmation UX are not implemented.
- **Alongside-Windows:** not started; no detection/refusal paths (BitLocker/hibernation/dirty/unsupported), no shrink logic, no licensed dual-boot test media.
- **Installed-system integration:** live-only packages are kept for now; first-login Welcome, snapshot layout (`@snapshots` mounted at `/var/lib/mzansi/snapshots`), SDDM visual verification and installed-system smoke tests are outstanding.
- **Recovery ISO/workflows:** no recovery ISO, no boot repair, no Btrfs rollback, no recovery USB creation; `mzansi-recd` hooks remain fail-closed until these are validated.
- **Failed/interrupted install handling** and retry/recovery documentation are not tested.
- G6 exit criteria 1–5 are all open.

## 4. Other status on the same build

- M5.1 recovery live rerun with the AppArmor `net_admin` fix and test marker fix is recorded separately in `M5_TEST_REPORT.md` once complete; this ISO also carries those fixes.
- M4 engine live acceptance (58/58 checks) and the boot matrix were recorded on ISO `2433f4d1…`; the source for M4/M3 is unchanged in this ISO apart from the Calamares package addition and the M5 profile/test fixes.
- The combined M3 services/Explorer rerun on an ISO with the final fixes is still pending (previous chain was cancelled by the server restart).
