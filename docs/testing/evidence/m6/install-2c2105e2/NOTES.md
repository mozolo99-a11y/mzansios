# M6.2 final re-verification install + installed-system boot — 2026-12-27

- **ISO:** `Mzansi-OS-0.1.0-dev.20261227-amd64.iso`, SHA-256 `2c2105e256955ffbfeb0adeec0dfd6132ad8a1ef9ee12831f2a81727dcb08ada`, source commit `87dfaa71cfdc82c72b0912ce05314d04d007097b`, 1,189 packages, 2,357,800,960 bytes (`build-info.json`).
- **Environment:** QEMU KVM, UEFI Secure Boot (OVMF), 3 GiB RAM, 2 vCPU, 16 GiB raw virtio disk `/dev/vda`, 1280x800 virtio-vga, user-mode networking.
- **Install driver:** interactive QMP keyboard/pointer automation (`m6-drive.py`, host temp tooling) against the live Calamares GUI; all answers entered through the GUI (no answers file, no terminal). Calamares window was offset ~18 px lower than in the first run; coordinates were re-derived from live screenshots.

## Install (`run-g*.png`)

1. `run-g01-welcome.png` — Welcome page with Mzansi OS branding, official logo in sidebar, wallpaper welcome image.
2. `run-g02-location.png`, `run-g02e-joburg.png` — Region Africa / Zone Johannesburg; keyboard English (South Africa) (`run-g03-keyboard.png`).
3. `run-g04-partitions.png`, `run-g05-erase-selected.png` — `/dev/vda` 16.00 GiB, Erase disk → 300.00 MiB FAT32 + 15.71 GiB ext4.
4. `run-g06-users.png`, `run-g07-users-filled.png` — `Mzansi User` / `mzansi` / `mzansi-pc`, password + repeat, reuse password for administrator.
5. `run-g08-summary.png` — Summary: Africa/Johannesburg, English (South Africa), Erase disk `/dev/vda`, GPT, FAT32 ESP + ext4 root.
6. `run-g09-confirm.png` — Confirmation dialog "Continue with Installation? … You will not be able to undo these changes." with **Install Now** / Go Back.
7. `run-g10-progress-1.png` — Installation started.
8. Calamares log polled over serial: 32 jobs, reached `Installation finished. No error reported.`, `Notification not sent; completion: succeeded`.
9. `run-g13-urlock.png` — Finish page: "All done. Mzansi OS 0.1.0 Development has been installed on your computer." with Restart now checkbox.

## Offline inspection of the installed target (`target-inspection.txt`)

- ESP: `EFI/mzansi/{shimx64.efi,grubx64.efi,mmx64.efi,grub.cfg,BOOTX64.CSV}`, `EFI/BOOT/{BOOTX64.EFI,fbx64.efi,mmx64.efi}`.
- GRUB: `menuentry 'Mzansi OS GNU/Linux'`; `linux /boot/vmlinuz-7.0.0-56-generic root=UUID=0d1be1c2-… ro quiet splash`; rebuilt initrd present.
- `/etc/group`: `sudo:x:27:mzansi`; `/etc/passwd`: `mzansi:x:1000:1002:Mzansi User:/home/mzansi:/bin/bash`.
- `casper-md5check.service` and `casper.service` → `/dev/null` (masked).
- SDDM theme metadata: `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6`; `Main.qml` uses `mzansi-logo.png`.
- Icons: `mzansi-logo.png` (hicolor 256x256 and pixmaps) RGBA with transparent corner; no legacy `hicolor/scalable/apps/mzansi-logo.svg`.
- `display-manager.service -> sddm.service`; enabled `mzansi-hwd/pkgd/recd/secd` (plus repo-lists/apparmor via post-install).
- Installer (`mzansi-installer`, `install-mzansi.desktop`) removed from the installed system.
- `/etc/ufw/ufw.conf` `ENABLED=yes`; `ufw.service` enabled.

## Installed-disk boot (`run-h*.png`)

Booted `target.img` with no ISO attached, OVMF UEFI Secure Boot on, using the installer-written NVRAM vars:

- `run-h01-sddm.png` — **SDDM Mzansi theme** displayed (Proudly South African wallpaper background, clock/date, translucent Mzansi login card with the official transparent logo, username prefilled `mzansi`, password field, Sign In). Breeze fallback from `d3b9f6eb…` is fixed.
- `run-h02-desktop.png` — after login as `mzansi`: Plasma Wayland desktop with default wallpaper and icons Dolphin, Konsole, Mzansi Explorer, Mzansi Settings, Mzansi Start, System Settings; the Mzansi icons show the transparent official logo with **no black tile**.
- `run-h03-konsole.png` — Konsole opens on the installed system (`mzansi@mzansi-pc:~$`).
- `run-h04-checks.png` — `systemctl --failed --no-pager` → `0 loaded units listed.`; `id` → `groups=1002(mzansi),7(lp),27(sudo),29(audio),44(video),1000(storage),1001(network)`; `sudo id` accepts the account password and prints `uid=0(root) gid=0(root) groups=0(root)`.

Not repeated on this build (verified on `d3b9f6eb…`, evidence `install-7bbd5ba/`): all seven units `active`, `nmcli general STATE = connected`, DNS resolution of `archive.ubuntu.com`, Mzansi Start click-through. A final `systemctl is-active` capture on this build failed due to a host-side file-replace race and was not retried before shutting the VM down.

## M7.1 note

After this verification, an M7.1 audit fix was made in `engine/crates/mzansi-appd` (refuse folder grants on hidden directories under home) and is **not** in ISO `2c2105e2…`; see `docs/testing/M7_SECURITY_AUDIT.md`.
