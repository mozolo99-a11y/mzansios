# M6 (Installer and Recovery) — execution notes

**Status:** M6 has started; **G6 is not met**. M6.1 Calamares configuration/branding is built into the latest ISO (`e43b5cd5…`) and its prototype test **PASS 9/9** (packages/files, branding, show modules, requirements, target disk visibility; no install performed yet). M4/G4 acceptance evidence (real third-party apps, interactive GUI wizard, Authenticode) and most of M5/G5 applications remain open; M6 work proceeds as an early prototype while those gaps stay visible and are not reported as passed.

## What exists today (2026-12-26)

| Item | Location | State |
| --- | --- | --- |
| Calamares package configuration | `packaging/mzansi-calamares` | Built into ISO `e43b5cd5…`; Calamares 3.3.14 loads `mzansi` branding and all configured show/exec modules offscreen with 0 fatal errors on the live ISO; sees the 12 GiB virtio target `/dev/vda`. No install run yet. |
| Offline install source | same package | `unpackfs` unpacks `/cdrom/casper/filesystem.squashfs`; packages module removes installer packages only; base install is offline from the signed rootfs. |
| Installed-system hook (initial) | `shellprocess_mzansi.conf` | Enables `mzansi-hwd/secd/pkgd/recd/repo-lists/apparmor`, `sddm`, global `mzansi-appd` and `graphical.target`. Remove live-only packages, first-login Welcome and snapshot layout wiring are not done. |
| Partitioning/encryption | `partition.conf` | EXT4/Btrfs and LUKS2 automated options exposed for the M6.2 QEMU test matrix; **none validated yet**. Manual partitioning safety review, refusal paths and alongside-Windows are not implemented. |
| ISO/recovery media | — | No installer ISO profile, recovery ISO, boot repair, rollback or recovery USB implementation yet. `mzansi-recd` boot-repair/recovery-USB hooks fail closed until those flows are validated. |

## Immediate M6.1 prototype steps

Done: Calamares installed in the live seed; `/etc/calamares` branding/config present; offscreen load verified (9/9 prototype checks); target disk detection verified; required settings keys and branding schema fixed.

Not yet run:
1. Run an interactive/QMP-driven QEMU install to a virtio disk and fix module execution issues (partition, mount, unpackfs, bootloader, packages removal, shellprocess offline systemctl enablement).
2. Boot the installed disk under UEFI Secure Boot on/off and BIOS; record failures before widening the matrix to Btrfs/LUKS2.
3. Separate installer ISO profile and auto-start offer (currently `mzansi-calamares` is in the shared live seed; the desktop entry `install-mzansi` launches it via pkexec).

## M6 remaining work packages

- **M6.2** validated whole-disk EXT4, Btrfs and LUKS2 layouts; BIOS/UEFI bootloader install; manual partitioning safety checks; disk/partition previews; explicit confirmations.
- **M6.3** installed-system integration: post-install repo/keyring, remove live helpers, SDDM, services, Welcome first-login, snapshot timer/layout (`@snapshots` mounted at `/var/lib/mzansi/snapshots` for `mzansi-recd`), file associations/default apps; installed-system smoke tests.
- **M6.4** alongside-Windows gated: detection, refusal paths (BitLocker/hibernation/dirty/unsupported), unallocated-space install, validated NTFS shrink only if proven, explicit confirmation, licensed dual-boot tests; otherwise documented unsupported with refusal evidence.
- **M6.5** recovery ISO and workflows: boot repair, snapshot rollback from offline recovery, backup/restore, recovery USB creation, diagnostics/logs; update/rollback integration.
- **M6.6** full install/recovery matrix and user documentation (install, dual boot, encryption, updates, backup, recovery), G6 test report.

## Risks

- Calamares on Ubuntu 26.04 with Plasma Wayland/XWayland, Qt 6 and offline local repo; time spent on module validation.
- Btrfs/LUKS2 layouts on 26.04 and initramfs/bootloader integration.
- Destructive operations and dual-boot safety: refusal is preferred over unvalidated automation.
- Recovery ISO/USB validation and boot repair across firmware modes.
