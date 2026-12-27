# M6 Installer and Recovery Test Report (M6.1 prototype + M6.2 first real install)

**Date:** 2026-12-27  
**ISO tested (latest re-verification, M7.1 build):** `Mzansi-OS-0.1.0-dev.20261227-amd64.iso`, SHA-256 `f90bbee69aa73e5ac5789174c32128ca7912f77bba2263c8cf3db02c3dbe78d3`, source commit `638f142437eaf352fcf4c116699ac4b33b33599a`, 1,189 packages, 2,357,805,056 bytes. This build adds the M7.1 `mzansi-appd` folder-grant fix and tightened `mzansi-recd` confinement; M6.2 install + installed boot re-verified PASS (see section 3 addendum and `docs/testing/evidence/m6/install-f90bbee6/`).  
**Installed-system fixes verified on:** `Mzansi-OS-0.1.0-dev.20261227-amd64.iso`, SHA-256 `2c2105e256955ffbfeb0adeec0dfd6132ad8a1ef9ee12831f2a81727dcb08ada`, source commit `87dfaa71cfdc82c72b0912ce05314d04d007097b`, 1,189 packages, 2,357,800,960 bytes (`docs/testing/evidence/m6/install-2c2105e2/`).  
**First successful install ISO:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `d3b9f6eb60a37a2715f9d0346d9faf890fd6b34152f7d63c2598b2fe9f4c4e86`, source commit `7bbd5ba8e2b1`, 1,188 packages.  
**M6.1 prototype ISO:** same filename, SHA-256 `e43b5cd5d77c4d0a3485e6e075068c92fd4af3cec25db9a847bb07200701e8a8`, commit `0ad464b`, 1,169 packages.  
**Overall result:** **M6.1 prototype PASS 9/9**; **M6.2 whole-disk EXT4 + UEFI Secure Boot install and installed-system boot PASS** with the fixes in `87dfaa7`. **G6 is NOT met:** only this single layout/firmware path is validated; Btrfs/LUKS2/BIOS/manual/alongside layouts, recovery ISO, boot repair, rollback and recovery USB are not delivered or validated. Nothing in this report is a G6 claim.

## 1. M6.1 Calamares prototype test (ISO `e43b5cd5…`, unchanged)

Harness: `tests/vm/test_m6_installer_proto.py` — QEMU KVM, UEFI Secure Boot, 3 GiB RAM, 2 vCPU, 12 GiB sparse virtio target disk (`/dev/vda`).

| Check | Result | Observed |
| --- | --- | --- |
| Installer packages installed | PASS | `mzansi-calamares` + `calamares` + `calamares-data` installed from the pinned snapshot/local repo (`calamares 3.3.14-0ubuntu25.26.04.1`) |
| Installer files and launcher | PASS | `/usr/bin/mzansi-installer`, `/usr/bin/calamares`, `/usr/share/applications/install-mzansi.desktop` (`Exec=pkexec /usr/bin/mzansi-installer`), `/etc/calamares/settings.conf`, `branding/mzansi/{branding.desc,show.qml,stylesheet.qss}`, module configs present |
| Configuration set | PASS | ≥20 module config files under `/etc/calamares/modules` |
| Target disk visible | PASS | `lsblk` reports `/dev/vda` (`vda 12G disk`) |
| Branding loaded | PASS | Calamares log: `Using Calamares branding file at "/etc/calamares/branding/mzansi/branding.desc"` and `Loaded branding component "mzansi"` |
| Show modules load | PASS | `welcome`, `locale`, `keyboard`, `partition`, `users`, `summary` log `loading complete` |
| Requirements check | PASS | `All requirements have been checked.` (storage, RAM, root, partitions satisfied) |
| No fatal config errors | PASS | 0 `FATAL`/`ERROR:` lines in the offscreen debug run (warnings only) |
| Partition module sees target | PASS | Partition module debug mentions `/dev/vda` as a candidate device |

Evidence: `docs/testing/evidence/m6/m6-proto-result.json`, `m6-proto.log`, `m6-proto-serial.log`, and related build-info files.

## 2. M6.2 actual install (final ISO `2c2105e2…`)

Environment: QEMU KVM, UEFI Secure Boot (OVMF with Secure Boot enabled), 3 GiB RAM, 2 vCPU, 16 GiB raw virtio target disk (`/dev/vda`), 1280x800 virtio-vga, user-mode networking. Driver: QMP keyboard/pointer automation against the live Calamares GUI (host temp tooling `m6-drive.py` / `m6-driver`, screenshots `run-g*.png`); no terminal or pre-seeded answers file used.

| Step | Result | Observed |
| --- | --- | --- |
| Welcome | PASS | Calamares welcome page shows the Mzansi OS branding, official logo in the sidebar, wallpaper welcome image, American English default |
| Location | PASS | Region Africa → Zone Johannesburg; keyboard English (South Africa) |
| Partitions | PASS | `/dev/vda` (16.00 GiB), **Erase disk** selected → `After: 300.00 MiB FAT32 (efi) + 15.71 GiB ext4 (mzansi_root)`; Next becomes enabled after selecting the erase option |
| Users | PASS | `Mzansi User` / login `mzansi` / computer `mzansi-pc`, password set twice, "Use the same password for the administrator account" checked; validation ticks green |
| Summary | PASS | Africa/Johannesburg, English (South Africa), Erase disk `/dev/vda`, GPT, 300 MiB FAT32 ESP flagged boot, 15.71 GiB ext4 root; explicit wording that `/dev/vda` will be erased |
| Confirmation | PASS | "Continue with Installation? … You will not be able to undo these changes." → clicked **Install Now** |
| Installation execution | PASS | 32 Calamares jobs executed; log reached `Installation finished. No error reported.` and `completion: succeeded` (jobs: partition, mkfs vfat/ext4, mount, `unpackfs`, machine-id, locale, keyboard, networkcfg, hwclock, initramfs, `grubcfg`, `bootloader` → `grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=mzansi --force`, UEFI fallback `bootx64.efi`, `grub-mkconfig`, packages removal, `shellprocess_mzansi`, unmount) |
| Finish page | PASS | "All done. Mzansi OS 0.1.0 Development has been installed on your computer." with Restart now checkbox; screenshot `run-g13-urlock.png` |
| Live-only cleanup | PASS | Post-install `mzansi-installer`/`install-mzansi.desktop` removed by the packages module; target has no installer package |

### Offline verification of the installed disk (`target-inspection.txt`)

Read-only loop mount of `target.img` on the host WSL after the install:

- **Partitions:** GPT, `target.img1` 300 MiB EFI System, `target.img2` 15.7 GiB Linux filesystem.
- **ESP (`/dev/vda1`):** `EFI/mzansi/{shimx64.efi,grubx64.efi,mmx64.efi,grub.cfg,BOOTX64.CSV}` and `EFI/BOOT/{BOOTX64.EFI,fbx64.efi,mmx64.efi}`.
- **GRUB:** `/boot/grub/grub.cfg` contains `menuentry 'Mzansi OS GNU/Linux'` and `linux /boot/vmlinuz-7.0.0-56-generic root=UUID=0d1be1c2-… ro quiet splash`; `/boot/vmlinuz-7.0.0-56-generic` and rebuilt `initrd.img-7.0.0-56-generic` present.
- **fstab:** `UUID=E948-9FD1 /boot/efi vfat defaults 0 2`, `UUID=0d1be1c2-… / ext4 defaults,noatime 0 1`, `/swapfile swap`.
- **Account:** `/etc/passwd` `mzansi:x:1000:1002:Mzansi User:/home/mzansi:/bin/bash`; `/etc/group` `sudo:x:27:mzansi` (Calamares `sudoersGroup: sudo` + `defaultGroups` fix works). `/home/mzansi` exists (0750) with default dotfiles and `Desktop`.
- **Services:** `display-manager.service -> /lib/systemd/system/sddm.service`; `multi-user.target.wants` contains `mzansi-hwd.service`, `mzansi-pkgd.service`, `mzansi-recd.service`, `mzansi-secd.service` (plus repo-lists/apparmor enabled by the same script).
- **Live-only units masked:** `/etc/systemd/system/casper-md5check.service -> /dev/null`, `casper.service -> /dev/null`.
- **SDDM theme:** `metadata.desktop` ends with `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6`; `Main.qml` uses `file:///usr/share/mzansi/branding/mzansi-logo.png`.
- **Logo assets:** `/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png` and `/usr/share/pixmaps/mzansi-logo.png` are `256x256 RGBA` with transparent corner `(0,0,0,0)`; no legacy `/usr/share/icons/hicolor/scalable/apps/mzansi-logo.svg`.
- **Boot config:** `/etc/sddm.conf.d/10-mzansi-theme.conf` → `[Theme] Current=mzansi`; Plymouth theme `mzansi` present; `/etc/default/keyboard` `XKBLAYOUT="za"`; `/etc/default/locale` starts with `LANG=en_ZA.UTF-8`.

## 3. Installed-system boot (no ISO attached, UEFI Secure Boot, install NVRAM variables)

Booted the installed `target.img` directly under OVMF with Secure Boot enabled and the NVRAM vars written by the installer.

| Check | Build | Result | Observed |
| --- | --- | --- | --- |
| SDDM Mzansi greeter | `2c2105e2…` | **PASS** | Wallpaper background, clock/date, Mzansi login card with the official transparent logo, username prefilled `mzansi`, password field, Sign In button (`run-h01-sddm.png`). The earlier Breeze fallback on `d3b9f6eb…` is fixed by the Qt 6 theme metadata. |
| Graphical login → Plasma Wayland desktop | `2c2105e2…` | **PASS** | Logged in as `mzansi`; Plasma Wayland desktop with Proudly South African wallpaper, desktop icons Dolphin, Konsole, Mzansi Explorer, Mzansi Settings, Mzansi Start, System Settings; launcher/header icons show the transparent official logo with **no black tile** (`run-h02-desktop.png`). |
| Konsole / installed shell | `2c2105e2…` | **PASS** | Konsole opens on the installed system (`mzansi@mzansi-pc:~$`) — used for the checks below. |
| Failed systemd units | `2c2105e2…` | **PASS** | `systemctl --failed --no-pager` → `0 loaded units listed.` (casper live check units masked) (`run-h04-checks.png`). |
| Administrator rights | `2c2105e2…` | **PASS** | `id` → `groups=1002(mzansi),7(lp),27(sudo),29(audio),44(video),1000(storage),1001(network)`; `sudo id` accepts the user's password and prints `uid=0(root) gid=0(root) groups=0(root)` (`run-h04-checks.png`). |
| Mzansi services active | `f90bbee6…` (and `d3b9f6eb…`) | **PASS** | `systemctl is-active mzansi-hwd mzansi-pkgd mzansi-recd mzansi-secd NetworkManager sddm apparmor` → seven `active` lines (`install-f90bbee6/run-k-h04-checks.png`; also verified on `d3b9f6eb…`). `systemctl --failed` → `0 loaded units listed.` |
| Network / DNS | `d3b9f6eb…` | **PASS (prior build)** | `nmcli -t -f STATE general` → `connected`; `getent hosts archive.ubuntu.com` resolves. Not repeated on `2c2105e2…`. |
| Mzansi Start opens | `d3b9f6eb…` | **PASS (prior build)** | Mzansi Start opened from the desktop icon, showing user card (`Mzansi User`, `mzansi-pc`), search, pinned apps (Konsole, Mzansi Explorer, Mzansi Settings, System Settings), application list and Log Out / Restart / Shut Down. Not repeated on `2c2105e2…`. |

Evidence for `2c2105e2…`: `docs/testing/evidence/m6/install-2c2105e2/` (`build-info.json`, `target-inspection.txt`, `run-g*.png`, `run-h*.png`).  
Evidence for `d3b9f6eb…`: `docs/testing/evidence/m6/install-7bbd5ba/` (`NOTES.md`, `build-info.json`, `install-*.png`, `boot-*.png`).

## 4. Defects found and fixed during M6.2

| Finding | Fix / verification |
| --- | --- |
| First install attempt on older ISO failed at `Create a new partition (300.00 MiB, fat32)` — `mkfs.fat` missing | Added `dosfstools`, `squashfs-tools`, `rsync`, `os-prober`, `cryptsetup`, `cryptsetup-initramfs`, `lvm2`, `grub-efi-amd64-bin`, `grub-efi-amd64-signed`, `shim-signed`, `grub-pc-bin`, `efibootmgr` to the image seed (`ee685f9`, `9e0e38b`, `7bbd5ba`); install completed on `d3b9f6eb…` |
| `unpackfs` needed `rsync` (and `squashfs-tools`/`os-prober`) on the live rootfs | Added to `image/m1/packages.list` and present in rootfs; verified by `unpackfs` succeeding |
| Installer automation clicked before page transitions; focus-stealing swallowed first click; Calamares window was positioned ~18 px lower in the final run | QMP driver waits for `summary@summary.*loading complete` before interaction, focuses the title bar, and all step coordinates were re-derived from live screenshots; device inspection done offline on the target image |
| SDDM showed embedded Breeze theme instead of Mzansi theme in installed system (`d3b9f6eb…`) | Added `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6` to SDDM `metadata.desktop` (`87dfaa7`); verified Mzansi theme on `2c2105e2…` |
| 256x256 launcher icon had opaque black background (contain scaling flattened to RGB); legacy scalable SVG remained reachable in `hicolor/scalable/apps` | `contain` scaling now composites RGBA; legacy SVG no longer installed into the icon theme (`87dfaa7`); transparent icon verified offline and on the installed desktop |
| Installer user only in `wheel` (not `sudo`) → `sudo: mzansi is not in the sudoers file`; polkit admin actions would also fail | `sudoersGroup: sudo` and `defaultGroups` with `sudo` in `users.conf` (`87dfaa7`); verified `id` and `sudo id` on `2c2105e2…` |
| `casper-md5check.service` failed in installed system (live ISO check left enabled) | Mask `casper-md5check.service` and `casper.service` in `shellprocess_mzansi.conf` (`87dfaa7`); verified `0 loaded units` in `systemctl --failed` on `2c2105e2…` |
| SDDM login card and Calamares slideshow still used the wallpaper-extracted lockup | Switched to official `mzansi-logo.png` (`63ded2e`); visible in Calamares sidebar/welcome, SDDM card and the slideshow layout for the next rebuild |

## 5. What remains for G6 (not met)

- **Storage matrix:** Btrfs layout and LUKS2 encryption are exposed in `partition.conf` but have not been installed or booted; LUKS2 unlock/initramfs/rollback untested.
- **Firmware matrix:** only UEFI Secure Boot installed boot is validated. BIOS/legacy bootloader installation and installed boot (`grub-pc-bin` is in the seed but unvalidated) are outstanding; UEFI Secure Boot off and OVMF variable reset/fallback behavior need explicit runs.
- **Partitioning UX/safety:** manual partitioning safety review/confirmation UX, disk preview edge cases, install-alongside-Windows detection/refusal gates (BitLocker, hibernation, dirty NTFS, unsupported filesystems, shrink validation) are not implemented; no licensed dual-boot media available.
- **Installed-system integration:** snapshot layout (`@snapshots` mounted at `/var/lib/mzansi/snapshots`), first-login Welcome flow, removal of remaining live-only casper packages/helpers, installed-system update/rollback path, Btrfs snapshot/rollback from a recovery environment.
- **Recovery media and flows:** no recovery ISO, no boot repair, no recovery USB creation, no validated Btrfs rollback; `mzansi-recd` boot-repair/recovery-USB hooks remain fail-closed. Failed/interrupted install handling is untested.
- **Regression coverage across builds:** SDDM theme, login, desktop, transparent icons and `systemctl --failed` = 0 are verified on `2c2105e2…` and `f90bbee6…`; `sudo id` on `2c2105e2…`; seven active units and `systemctl --failed` = 0 on `f90bbee6…`; network/DNS and Mzansi Start click-through on `d3b9f6eb…` (not repeated on later builds).
- **No G6 exit criterion is claimed complete.**

### Addendum — re-verification on ISO `f90bbee6…` (commit `638f142`)

After the M7.1 audit changes (`mzansi-appd` hidden-directory grant refusal; `mzansi-recd` AppArmor/unit tightening), the ISO was rebuilt (1,189 packages, 2,357,805,056 bytes) and the whole-disk install + installed-disk boot were repeated: 32 Calamares jobs completed with `completion: succeeded`, Finish page shown; installed target inspection confirmed `sudo` group, masked casper units, SDDM Qt6 metadata, transparent icons, ESP/GRUB, enabled services and UFW; installed boot reached the Mzansi SDDM theme, logged in to Plasma Wayland desktop and showed `systemctl --failed` = 0 loaded units with all seven units `active`. M5.1 live recovery regression on the same ISO: **PASS 40/40** in 716.92 s (`docs/testing/evidence/m5/recheck-f90bbee6/`). Evidence: `docs/testing/evidence/m6/install-f90bbee6/`.

## 6. Other status on the same build

- Branding: default wallpaper and official logo are verified across the live Calamares welcome/sidebar, the installed Plasma desktop, the Mzansi Start header and now the installed SDDM login card.
- M5.1 recovery live PASS 40/40 and host Btrfs/restic PASS on `e43b5cd5…` remain as recorded in `M5_TEST_REPORT.md`. M4 engine live PASS 58/58 remains on `2433f4d1…` in `M4_TEST_REPORT.md`; G4/G5 remain unmet.
- M3 final combined services + Explorer live rerun on an ISO with the latest fixes is still pending.
