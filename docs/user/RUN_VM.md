# Running the Mzansi OS M1 Live ISO in a VM

The verified M1 development ISO boots as a **live session** in QEMU/KVM. It is **not installed to a virtual disk**: there is no Calamares installer yet (Milestone 6), so changes made inside the live session are discarded when the VM stops.

## Windows quick start

Double-click **`Start Mzansi OS VM.cmd`** in the repository root. It:

1. Finds the newest `Mzansi-OS-*-amd64.iso` in `out/` (or the builder's out directory).
2. Verifies its SHA-256 against `build-info.json` beside the ISO.
3. Starts QEMU/KVM in WSL2 with UEFI Secure Boot firmware and returns to the command prompt.
4. Opens a WSLg window titled **“Mzansi OS 0.1.0 Live (QEMU/KVM)”** on the Windows desktop.

Double-click **`Stop Mzansi OS VM.cmd`** to stop the VM. Shutting the guest down from inside Plasma also exits QEMU.

If the WSLg window does not appear, connect any VNC viewer to **`localhost:5905`**. The QEMU VNC server has no password and is intended only for this local development VM. The VM continues running when the launcher command window closes.

## What to expect

- Firmware: UEFI Secure Boot via Canonical-signed shim/GRUB (OVMF). The GRUB menu waits 3 seconds and then starts the default entry.
- Live user: `mzansi` (created by casper at boot; blank live password, passwordless sudo as in standard Ubuntu live sessions). SDDM logs in automatically to Plasma Wayland.
- Network: user-mode NAT; the guest obtains DHCP `10.0.2.15/24`.
- Emulated audio: Intel HDA with a null host backend (the guest sees a sound card; host audio playback is not configured).
- Resolution: 1280×800 via virtio-vga.
- No virtual disk is attached. Do not store anything you want to keep in the live session.

## WSL2 command line

```bash
REPO="/mnt/c/MzOS/Mzansi OS"      # adjust for your checkout
bash "$REPO/scripts/vm/start-mzansi-vm.sh"             # foreground; WSLg window + VNC
bash "$REPO/scripts/vm/start-mzansi-vm.sh" --detach    # background
bash "$REPO/scripts/vm/start-mzansi-vm.sh" --status
bash "$REPO/scripts/vm/start-mzansi-vm.sh" --stop
```

Options:

- `--vnc-only` — no WSLg GTK window; VNC on `localhost:5905` only.
- `--bios` — legacy BIOS/SeaBIOS instead of UEFI Secure Boot.
- `--uefi-no-sb` — UEFI without Secure Boot enforcement.
- `--detach` — start in the background and return; logs and QMP socket are in `/home/mzansi/mzansi-vm/m1/`.
- `--stop`, `--status` — stop or inspect the detached VM.

Environment overrides:

- `MZANSI_VM_ISO=/path/to/iso` — use a specific ISO.
- `MZANSI_VM_STATE_DIR=/path` — runtime log/QMP state directory.
- `MZANSI_VM_EXPECTED_SHA256=<hash>` — expected ISO hash when no `build-info.json` sits beside the ISO.
- `MZANSI_VM_MODE=uefi-sb|uefi|bios` — firmware mode.

Root is needed inside WSL2 because `/dev/kvm` is owned by `root:kvm`; the Windows launcher uses `wsl.exe -d Ubuntu -u root` for this. The guest itself runs as the non-root live user.

## Requirements

- Ubuntu 26.04 WSL2 builder from [`docs/build/BUILD.md`](../build/BUILD.md), with `qemu-system-x86`, `qemu-system-gui`, `ovmf` and `/dev/kvm` access.
- WSLg for the on-desktop window, or a VNC viewer for the fallback.
- The verified ISO in `out/` (or `MZANSI_VM_ISO`).

## Logs and troubleshooting

| Item | Location |
| --- | --- |
| QEMU process log | `/home/mzansi/mzansi-vm/m1/qemu.log` |
| Serial console (incl. live self-test markers) | `/home/mzansi/mzansi-vm/m1/serial.log` |
| QMP socket (used by harness/automation) | `/home/mzansi/mzansi-vm/m1/qmp.sock` |
| PID file | `/home/mzansi/mzansi-vm/m1/qemu.pid` |

- **Window does not open:** ensure WSLg is working (`wsl.exe -d Ubuntu -- ls /tmp/.X11-unix` should show `X0`), or use a VNC viewer on `localhost:5905`. If Windows cannot reach the VNC port, check WSL networking/localhost forwarding.
- **`/dev/kvm` error:** run through the provided launcher/root in WSL, and confirm `/dev/kvm` is read/write.
- **ISO checksum mismatch:** rebuild or re-copy the ISO and its `build-info.json`; do not boot an unverified image.
- **VM already running:** run `Stop Mzansi OS VM.cmd` or the `--stop` command first.
- **Can’t log in at console:** the live user is `mzansi` with an empty password; SDDM autologin should make this unnecessary.

## Limits

This VM is for viewing and testing the M1 live image. It does not persist changes, install to disk, or test the still-missing M6 installer. For disk-installed Mzansi OS, Milestone 6 (Calamares, partitioning, LUKS2, Btrfs) must be implemented first.
