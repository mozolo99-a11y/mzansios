# M6.2 / M7.1 re-verification on ISO `f90bbee6…` — 2026-12-27

- **ISO:** `Mzansi-OS-0.1.0-dev.20261227-amd64.iso`, SHA-256 `f90bbee69aa73e5ac5789174c32128ca7912f77bba2263c8cf3db02c3dbe78d3`, source commit `638f142437eaf352fcf4c116699ac4b33b33599a`, 1,189 packages, 2,357,805,056 bytes (`build-info.json`).
- **Changes in this build vs `2c2105e2…`:** `mzansi-appd` hidden-directory folder-grant refusal (M7.1 A-1) and tightened `mzansi-recd` AppArmor profile / unit (M7.1 H-2 mitigation: no network rule, `RestrictAddressFamilies=AF_UNIX`, no `mknod`, explicit device nodes instead of `/dev/**`).
- **Environment:** QEMU KVM, UEFI Secure Boot, 3 GiB RAM, 2 vCPU, 16 GiB raw virtio target, 1280x800 virtio-vga, user-mode networking.

## Install (`run-k*.png`)

Interactive QMP click-through of the live Calamares GUI: Welcome → Location Africa/Johannesburg + Keyboard English (South Africa) → Partitions Erase disk `/dev/vda` (300 MiB FAT32 ESP + 15.71 GiB ext4) → Users `Mzansi User`/`mzansi`/`mzansi-pc` + reuse password → Summary → Install → confirmation "Install Now". Calamares log reached `Installation finished. No error reported.` and `Notification not sent; completion: succeeded` (32 jobs); Finish page captured (`run-k13-finish.png`: "All done. Mzansi OS 0.1.0 Development has been installed on your computer.").

Offline inspection of `target.img` (`target-inspection.txt`): `sudo:x:27:mzansi`; `casper-md5check.service`/`casper.service` masked to `/dev/null`; SDDM metadata `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6`; transparent 256x256 RGBA icons, no legacy scalable SVG; `display-manager.service -> sddm.service`; enabled `mzansi-hwd/pkgd/recd/secd`; ESP `EFI/mzansi/{shimx64,grubx64,mmx64,grub.cfg}` + `EFI/BOOT/BOOTX64.EFI`; GRUB `menuentry 'Mzansi OS GNU/Linux'` with `root=UUID=… ro quiet splash`; rebuilt initrd; installer removed from target; UFW `ENABLED=yes` + `ufw.service` enabled.

## Installed-disk boot (`run-k-h*.png`)

Booted `target.img` with no ISO attached, OVMF UEFI Secure Boot on, installer-written NVRAM vars:

- `run-k-h01-sddm.png` — SDDM Mzansi theme displayed (wallpaper, clock/date, official logo on login card, prefilled `mzansi`).
- Login as `mzansi` → Plasma Wayland desktop with default wallpaper and transparent official logo icons (`run-k-h02-desktop.png`; Konsole also captured in `run-k-h03-konsole.png`).
- `run-k-h04-checks.png` — Konsole on the installed system:
  - `systemctl --failed --no-pager` → `0 loaded units listed.`
  - `systemctl is-active mzansi-hwd mzansi-pkgd mzansi-recd mzansi-secd NetworkManager sddm apparmor` → seven `active` lines.
- `sudo id` was verified on the previous build `2c2105e2…` (`install-2c2105e2/run-h04-checks.png`); the `sudo` group membership and masked units were re-confirmed offline on this target. Network/DNS and Mzansi Start click-through were verified on `d3b9f6eb…` (`install-7bbd5ba/boot-dns.png`, `boot-start.png`).

## Related M7.1/M5.1 evidence on the same ISO

- M5.1 live recovery regression after the `mzansi-recd` tightening: **PASS 40/40** in 716.92 s — `docs/testing/evidence/m5/recheck-f90bbee6/`.
- Artifact verification passed on this build (`verify-artifacts.json` in the M5 recheck evidence).
