# M6.2 first whole-disk install + installed-system boot — 2026-12-27

- **ISO:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `d3b9f6eb60a37a2715f9d0346d9faf890fd6b34152f7d63c2598b2fe9f4c4e86`, source commit `7bbd5ba8e2b1`, 1,188 packages.
- **Environment:** QEMU KVM, UEFI Secure Boot (OVMF), 3 GiB RAM, 2 vCPU, 16 GiB virtio target disk `/dev/vda`, 1280x800 virtio-vga.
- **Driver:** interactive QMP driver (`m6-drive.py` / `m6-boot.py`, host temp tooling) using absolute pointer/keyboard events; no serial console access inside the installed system, commands were verified through the installed Konsole and screenshots.

## Install (live ISO -> virtio disk)

Screenshots `install-*.png` show the real installer click-through:

1. Welcome (branding: new Mzansi OS logo in the sidebar, Proudly South African wallpaper welcome image)
2. Location: Region Africa, Zone Johannesburg; Keyboard English (South Africa)
3. Partitions: **Erase disk** `/dev/vda` -> 300 MiB FAT32 ESP + 15.71 GiB ext4
4. Users: `Mzansi User` / `mzansi` / `mzansi-pc`, password set (reuse for administrator)
5. Summary: erase `/dev/vda`, GPT, ESP, ext4 root
6. Confirmation dialog: "Continue with Installation? ... You will not be able to change the undo these changes." -> **Install Now**
7. Progress: 31 Calamares jobs, all succeeded (`Installation finished. No error reported.`, `completion: succeeded`), including:
   - `unpackfs` of the live squashfs
   - `bootloader` -> `grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=mzansi --force`, UEFI fallback `bootx64.efi`, `grub-mkconfig` -> `/boot/grub/grub.cfg`
   - `shellprocess_mzansi` enabling `mzansi-hwd/secd/pkgd/recd/repo-lists/apparmor` and `sddm`
8. Finish page: "All done. Mzansi OS 0.1.0 Development has been installed on your computer." (`13-finish.png`)

Post-install inspection of `target.img` (read-only loop mount on the host WSL):
- ESP `/dev/vda1`: `EFI/mzansi/{shimx64.efi,grubx64.efi,mmx64.efi,grub.cfg,BOOTX64.CSV}`, `EFI/BOOT/{BOOTX64.EFI,fbx64.efi,mmx64.efi}`
- `/boot/grub/grub.cfg`: `menuentry 'Mzansi OS GNU/Linux'`, `root=UUID=de25f57a-... ro quiet splash`; `/boot/vmlinuz-7.0.0-56-generic`, rebuilt `initrd.img-7.0.0-56-generic`
- `/etc/fstab`: `UUID=124C-C17F /boot/efi vfat`, `UUID=de25f57a-... / ext4`, `/swapfile swap`
- `display-manager.service -> /lib/systemd/system/sddm.service`, enabled `mzansi-hwd`, `mzansi-pkgd`, `mzansi-recd`, `mzansi-secd`, `mzansi-apparmor`, `mzansi-repo-lists`
- `/etc/sddm.conf.d/10-mzansi-theme.conf`: `[Theme] Current=mzansi`
- `/home/mzansi` created; `/etc/passwd` has `mzansi:x:1000:1000:Mzansi User:/home/mzansi:/bin/bash`
- Plymouth theme `mzansi` present; `/etc/default/plymouth` present

## Installed-disk boot (no ISO attached, UEFI Secure Boot, install NVRAM vars)

Booted the installed `target.img` directly under OVMF Secure Boot to the graphical login and Plasma desktop:

- `boot-now.png`: **DEFECT** — SDDM showed the embedded Breeze greeter, not the Mzansi theme (metadata lacked `QtVersion=6`, `Theme-API=2.0`, `Theme-Id=mzansi`).
- `boot-login2.png`: login as `mzansi` works; **Plasma Wayland desktop** with the Proudly South African default wallpaper and desktop icons (Dolphin, Konsole, Mzansi Explorer, Mzansi Settings, Mzansi Start, System Settings). Launcher/header icons showed the new transparent logo on an opaque black tile (render bug in `scale_image contain`).
- `boot-start.png`: **Mzansi Start** opens and lists pinned apps (Konsole, Mzansi Explorer, Mzansi Settings, System Settings), all applications, Log Out/Restart/Shut Down, user `Mzansi User / mzansi / mzansi-pc`, with the Mzansi OS header logo.
- `boot-svc1.png`: `systemctl is-active mzansi-hwd mzansi-pkgd mzansi-recd mzansi-secd NetworkManager sddm apparmor` -> all 7 `active`.
- `boot-failed.png`: `systemctl --failed` -> 1 failed unit: `casper-md5check.service` (live ISO checker left enabled in the installed system).
- `boot-id.png`: `id` -> groups include `wheel`, `storage`, `network`, etc. **no `sudo`**; `sudo` reports "mzansi is not in the sudoers file." (Calamares default `sudoersGroup` on Ubuntu must be `sudo`).
- `boot-dns.png`: `nmcli -t -f STATE general` -> `connected`; `getent hosts archive.ubuntu.com` resolves (network/DNS works in the installed system; `ping` is not installed).

## Fixes committed after this run (`87dfaa7`)

1. `render-branding.sh`: `contain` scaling keeps RGBA (transparent 256x256 launcher icon, no black tile).
2. `render-branding.sh`: legacy `mzansi-mark.svg` is no longer installed into `hicolor/scalable/apps` (only the official transparent logo icon remains in the icon theme).
3. SDDM theme `metadata.desktop`: added `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6` so sddm 0.21 selects the Mzansi theme with the Qt 6 greeter.
4. `users.conf`: `sudoersGroup: sudo` and `defaultGroups` containing `sudo` (plus lp/audio/video/storage/network) so the installer's administrator account can use sudo and polkit admin actions.
5. `shellprocess_mzansi.conf`: mask `casper-md5check.service` and `casper.service` in the installed system.
6. Earlier in `63ded2e`: SDDM login card and Calamares slideshow now use the official `mzansi-logo.png`.
