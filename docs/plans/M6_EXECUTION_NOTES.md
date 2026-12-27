# M6 (Installer and Recovery) — execution notes

**Status (2026-12-27):** M6.1 Calamares prototype **PASS 9/9** (`e43b5cd5…`) and M6.2 first real whole-disk EXT4 + UEFI Secure Boot install + installed-system boot **PASS**, re-verified with installed-system fixes on ISO `2c2105e2…` (commit `87dfaa7`) and again on the M7.1 build ISO `f90bbee6…` (commit `638f142`, 1,189 packages, 7 active units / 0 failed units). **G6 is NOT met:** only one layout/firmware path is validated; recovery media/workflows and the remaining matrix are not delivered. G4/G5 remain unmet; M6 work continues as an early installer slice while those gaps stay visible.

## What exists today

| Item | Location | State |
| --- | --- | --- |
| Calamares package/configuration | `packaging/mzansi-calamares` | Calamares 3.3.14 (`calamares 3.3.14-0ubuntu25.26.04.1`) with `mzansi` branding; offscreen prototype PASS 9/9 on `e43b5cd5…`; real GUI install completed on `d3b9f6eb…` and `2c2105e2…` |
| Offline install source | `unpackfs.conf` | Unpacks `/cdrom/casper/filesystem.squashfs` from the live ISO; 32 Calamares jobs complete with `completion: succeeded`; no network needed |
| Partitioning | `partition.conf` | Whole-disk **Erase disk / EXT4 + FAT32 ESP** path validated on 16 GiB virtio disk under UEFI Secure Boot. Btrfs/LUKS2 options are exposed but unvalidated. Manual partitioning and alongside-Windows are not validated/delivered |
| Bootloader | `bootloader.conf`, `grubcfg.conf` | UEFI Secure Boot validated: `grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=mzansi --force`, fallback `bootx64.efi`; ESP contains `EFI/mzansi/{shimx64,grubx64,mmx64,grub.cfg}`; installed disk boots directly to SDDM/Plasma with Secure Boot on. BIOS installed boot not validated |
| Users/account | `users.conf` | `Mzansi User` / `mzansi` / `mzansi-pc`; user in `sudo` group (`sudoersGroup: sudo`, `defaultGroups` incl. `sudo`) and reuse-password for administrator; verified `sudo id` = root on installed system |
| Installed-system hook | `shellprocess_mzansi.conf` | Enables `mzansi-hwd/secd/pkgd/recd/repo-lists/apparmor`, `sddm`, global `mzansi-appd`, `graphical.target`; masks `casper-md5check.service`/`casper.service`. First-login Welcome and snapshot layout wiring are not done; remaining live-only casper packages are still installed |
| Installed-system desktop | installed `target.img` | Reaches SDDM Mzansi theme (wallpaper, clock, official logo card), Plasma Wayland desktop with wallpaper and transparent official logo icons, Konsole shell, 0 failed units, network/DNS working (network/DNS and Mzansi Start verified on `d3b9f6eb…`; SDDM theme, login, desktop, `systemctl --failed`, `sudo` and icon transparency verified on `2c2105e2…`) |
| Recovery media/flows | — | No recovery ISO, boot repair, Btrfs rollback or recovery USB implementation/validation yet. `mzansi-recd` boot-repair/recovery-USB hooks fail closed until validated. | 

## Defects fixed while bringing up M6.2

- Missing target tools on live rootfs: `dosfstools`, `squashfs-tools`, `rsync`, `os-prober`, `cryptsetup`, `lvm2`, signed GRUB/shim and `efibootmgr` added to the image seed (`ee685f9`, `9e0e38b`, `7bbd5ba`).
- SDDM ignored the theme with the Qt 6 greeter until `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6` were added (`87dfaa7`).
- Official logo icon had an opaque black background from `contain` scaling and was shadowed by legacy scalable `mzansi-logo.svg`; fixed in `87dfaa7`.
- Installer user lacked `sudo` group membership; fixed in `87dfaa7`.
- Live `casper-md5check.service` failed in installed system; masked in `87dfaa7`.
- SDDM card and Calamares slideshow switched to the official logo (`63ded2e`).

## Immediate next M6 steps

1. Make the QMP/Calamares install driver and boot checks durable repository test tooling (currently host temp scripts; evidence recorded under `docs/testing/evidence/m6/install-2c2105e2/`).
2. Validate Btrfs and LUKS2 layouts, BIOS installed boot, and Secure Boot off / firmware fallback paths; fix issues found.
3. Implement and validate snapshot layout (`@snapshots` mounted at `/var/lib/mzansi/snapshots`), first-login Welcome, live-only package cleanup, and Btrfs rollback from a recovery environment.
4. Implement recovery ISO, boot repair, recovery USB creation and failed-install handling with honest refusal paths.
5. Add manual-partitioning safety/confirmation UX and alongside-Windows detection/refusal gates (otherwise document unsupported with refusal evidence).

## M6 remaining work packages

- **M6.2** validated EXT4 (done, first UB: pass), Btrfs, LUKS2 layouts; BIOS/UEFI bootloader install; manual partitioning safety; disk/partition previews; explicit confirmations.
- **M6.3** installed-system integration: post-install repo/keyring, remove live helpers, SDDM, services, Welcome first-login, snapshot timer/layout, file associations/default apps; installed-system smoke tests.
- **M6.4** alongside-Windows gated: detection, refusal paths (BitLocker/hibernation/dirty/unsupported), unallocated-space install, validated NTFS shrink only if proven, explicit confirmation, licensed dual-boot tests; otherwise documented unsupported with refusal evidence.
- **M6.5** recovery ISO and workflows: boot repair, snapshot rollback from offline recovery, backup/restore, recovery USB creation, diagnostics/logs; update/rollback integration.
- **M6.6** full install/recovery matrix and user documentation (install, dual boot, encryption, updates, backup, recovery), G6 test report.

## Risks

- Calamares/LUKS2/Btrfs combinations on Ubuntu 26.04; initramfs/bootloader integration with encryption.
- Dual-boot safety: refusal is preferred over unvalidated automation; no licensed Windows media available.
- Recovery ISO/USB and boot repair validation across firmware modes; Btrfs rollback must be tested in a real recovery environment before enabling `mzansi-recd` hooks.
