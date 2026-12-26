# Milestone 1 Test Report — AMD64 Development ISO

**Date:** 2026-12-26 (UTC build date 2026-12-25)  
**Historical note:** this report covers the M1 foundation ISO (`…20261225…`). The latest development image adds the M2 Mzansi Start desktop foundation and is documented in [`M2_TEST_REPORT.md`](M2_TEST_REPORT.md). `M1-Q1` remains open in the project status.  
**Milestone:** M1 — Operating System Foundation  
**Overall result:** **QEMU boot matrix PASS in all three firmware modes**; implementation complete, with one G1 evidence qualification (clean-from-empty rebuild not re-run after final fixes) and several explicitly untested items listed in section 8.  
**Final development ISO:** `Mzansi-OS-0.1.0-dev.20261225-amd64.iso`  
**Source commit:** `b645b7300d72dc193fd29bbab54e8a96179718ae`  
**ISO SHA-256:** `e95fc70dbb12ac11f6ee4814e11c35013adddd70bf526e196557b8df7dcffcd6`  
**Evidence directory:** [`docs/testing/evidence/m1/`](evidence/m1/)

> This is a **development image**, built and signed only with a non-production test key. It is not Mzansi OS 1.0.0 and contains no installer, Mzansi applications, Rust product services, Wine or EXE/MSI engine.

## 1. Build verification

| Item | Result |
| --- | --- |
| Builder | Ubuntu 26.04 LTS (`resolute`) WSL2 on Windows 11, AMD64, 4 vCPU, ~5.7 GiB RAM |
| Ubuntu snapshot | `20261224T000000Z` from `https://snapshot.ubuntu.com/ubuntu/20261224T000000Z/` (`resolute`, `-updates`, `-security`; `main universe restricted multiverse`) |
| Toolchain | Rust/Cargo 1.93.1, CMake 4.2.3, Qt 6.10.2/KF6 dev, QEMU 10.2.1, OVMF 2025.11, xorriso 1.5.6, squashfs-tools 4.7.5 |
| Kernel / initrd | `vmlinuz-7.0.0-56-generic`, `initrd.img-7.0.0-56-generic` |
| Installed packages | **1045** (exact list: [`package-manifest.txt`](evidence/m1/package-manifest.txt)) |
| Mzansi packages | `mzansi-release 0.1.0`, `mzansi-theme 0.1.0` from signed local suite `mzansi-stable/main` |
| Development key fingerprint | `5496BACCF592110D99E679BF2225A0688ABA8EA9` (NON-PRODUCTION) |
| ISO size | 1,834,268,672 bytes (1.71 GiB) |
| ISO SHA-256 | `e95fc70dbb12ac11f6ee4814e11c35013adddd70bf526e196557b8df7dcffcd6` |
| Squashfs SHA-256 | `94fe01e2844158ccf97f043022049c4da51f69434fa473763cce784ab14ea59e` |
| Build finish | 2026-12-25T23:58:03Z; final `--reuse-rootfs` rebuild took 278.2 s |
| Artifact consistency | [`verify_artifacts.py`](../../tools/mzansi_image/verify_artifacts.py): **ok=true, 0 errors** ([output](evidence/m1/verify-artifacts.json)) |
| SBOM | SPDX-2.3 JSON seed, 1046 entries (ISO + 1045 packages), license fields `NOASSERTION` pending M7 audit |
| Live repository | Verified `InRelease` consumption in chroot; image includes `/opt/mzansi/repo`; `SHA256SUMS` verified (`sha256sum -c`: 4/4 OK) |

> OVMF resolved to `2025.11-3ubuntu7.4`; exact resolved tool versions are recorded in `build-info.json`.

**Build method:** direct pipeline in [`tools/mzansi_image/build_image.py`](../../tools/mzansi_image/build_image.py) (`debootstrap` → signed local repo install → live hook/overlay → squashfs → casper/GRUB/xorriso). `live-build` reached successful configuration only; the full `live-build` ISO build was not completed. See section 7 and [ADR-0006](../adr/0006-image-build-pipeline.md).

### Toolchain and unit checks

| Check | Result |
| --- | --- |
| `scripts/build/check-environment.sh` | 0 failures, 0 warnings at bootstrap time; `/dev/kvm` present and usable (QEMU KVM boot confirmed) |
| Rust `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` | Passed (6 unit tests in `mzansi-core`) |
| C++/QML Qt 6 + KF6 smoke project (`ctest`) | Passed (offscreen QML bridge test) |
| Python unit tests (`python3 -m unittest discover -s tests/unit`) | 9 tests passed |
| ShellCheck (`-S warning`) on build/hook/test scripts | No findings |

These checks prove the M1 toolchain and helper code only. No Mzansi product service or application exists yet.

## 2. QEMU boot matrix

Harness: [`tests/vm/run_boot_test.py`](../../tests/vm/run_boot_test.py), orchestrated by [`tests/vm/run-m1-boot-tests.sh`](../../tests/vm/run-m1-boot-tests.sh).

VM profile: QEMU 10.2.1, KVM, 3072 MiB RAM, 2 vCPU, q35 (UEFI) / pc (BIOS), virtio-net (user networking, DHCP 10.0.2.15), Intel HDA + hda-duplex (null backend), virtio-vga 1280x800, SeaBIOS for BIOS mode, OVMF 4M for UEFI modes, OVMF `secboot` + `ms` vars + SMM for Secure Boot mode. The ISO was attached as a CD-ROM; the guest was booted from it with no disk.

| Mode | Firmware / trust | Duration to PASS + screenshot | Result | Secure Boot reported by guest |
| --- | --- | --- | --- | --- |
| `uefi-sb` | OVMF Secure Boot enforcing, Canonical-signed shim/GRUB | 79.06 s | **PASS** | `secure_boot=1` |
| `uefi` | OVMF without Secure Boot | 73.27 s | **PASS** | not applicable / not enforcing |
| `bios` | SeaBIOS, GRUB El Torito | 80.44 s | **PASS** | not applicable |

All three modes passed `MZANSI_SELFTEST_DONE status=PASS checks_failed=0`. Raw results and screenshots:

- UEFI Secure Boot: [`qemu/uefi-sb/result.json`](evidence/m1/qemu/uefi-sb/result.json), [`screenshot.png`](evidence/m1/qemu/uefi-sb/screenshot.png)
- UEFI: [`qemu/uefi/result.json`](evidence/m1/qemu/uefi/result.json), [`screenshot.png`](evidence/m1/qemu/uefi/screenshot.png)
- BIOS: [`qemu/bios/result.json`](evidence/m1/qemu/bios/result.json), [`screenshot.png`](evidence/m1/qemu/bios/screenshot.png)

The screenshots show the Mzansi OS wallpaper/wordmark and the default Plasma panel in all three modes. The desktop is reached by SDDM autologin using the casper-created `mzansi` user; the session is **Plasma Wayland** (`kwin_wayland`, logind session type `wayland`).

### Live self-test checks (all PASS in all three modes)

| Check | Evidence |
| --- | --- |
| `sddm` | service active; selected `/usr/share/wayland-sessions/plasma.desktop`; PAM autologin for `mzansi` succeeded |
| `plasmashell` | running as `mzansi` |
| `kwin_wayland` | running as `mzansi` (not X11) |
| `session_type` | logind session `type=wayland state=active` |
| `live_user` | `mzansi` UID 1000 created by casper; blank-password live login and passwordless sudo are casper's standard live-session behaviour |
| `network_manager` | active |
| `network_address` | connected; `enp0s1=10.0.2.15/24` |
| `pipewire`, `wireplumber` | user processes running |
| `sound_card` | `/sys/class/sound/card0` enumerated (Intel HDA) |
| `branding_os_release` | `PRETTY_NAME="Mzansi OS 0.1.0 (Development)"` |
| `failed_units` | none (`systemctl --failed` empty) |

### Coarse baseline observations (not release performance claims)

- Guest memory after Plasma settled (selftest): 806 MiB used / 2816 MiB total (UEFI-SB), 804 / 2896 MiB (UEFI), 752 / 2967 MiB (BIOS). QEMU was configured with 3072 MiB.
- QEMU wall time from launch to PASS marker + 12 s screenshot delay: 73–80 s including 3 s GRUB timeout, initramfs/casper setup, SDDM autologin, Plasma first-run panel rendering and the self-test wait/settle logic. `systemd-analyze` was unavailable in the live image, so fine-grained userspace boot breakdown was not captured.
- Idle CPU, application launch times, installer timings and physical-hardware benchmarks were not measured in M1.

## 3. What was actually validated about the image

- Hybrid ISO boots on UEFI Secure Boot, UEFI without Secure Boot and legacy BIOS under QEMU.
- UEFI boot uses an EFI El Torito FAT image containing the Canonical-signed shim, GRUB and MOK manager; GRUB then loads the kernel/initrd from the ISO filesystem. Secure Boot enforcement was reported as enabled by the OVMF guest (`secure_boot=1`).
- BIOS boot uses a generated `i386-pc-eltorito` GRUB image with an embedded early config that locates the ISO filesystem.
- casper finds the squashfs, mounts the overlay/root filesystem, creates the `mzansi` live user, and starts SDDM/Plasma Wayland.
- NetworkManager manages the virtio NIC, obtains DHCP and brings up IPv4; systemd-resolved is enabled.
- PipeWire, WirePlumber and the emulated HDA sound card are present.
- Mzansi release identity, wallpaper, colour scheme and default Plasma panel are visible in the live session.
- Offline Mzansi package repository and its signed metadata are present in the image, and APT consumed the repository during the build with signature verification.
- No systemd unit is failed at the end of the test.

## 4. Defects found and fixed during M1 validation

| Finding | Fix | Regression evidence |
| --- | --- | --- |
| Initial hook invocation used host paths inside chroot | Use in-chroot `/opt/mzansi-build-hooks` and `/opt/mzansi-build-overlay` paths | Live hook completes; evidence log |
| OVMF could not boot the ISO: El Torito EFI entry pointed at a bare PE file ("Not Found") | Build a FAT16 `efi.img` containing shim/GRUB/configs/MOK manager; register it via explicit `-eltorito-platform efi` | UEFI and UEFI-SB boot PASS |
| Signed GRUB could not find modules at `/EFI/ubuntu/x86_64-efi` | Copy Ubuntu's `x86_64-efi` modules to that path in the ISO tree | GRUB boots without module errors |
| casper failed to load `overlay`: `BUILD_SYSTEM="Mzansi OS"` left casper's quoted `"$MP_QUIET"` as an empty argument to `modprobe` | Keep `BUILD_SYSTEM="Ubuntu"` in `/etc/casper.conf`; Mzansi identity stays in `/etc/os-release` | casper mounts overlay and reaches the desktop |
| Plymouth binaries/theme were missing from initramfs | Register `default.plymouth` alternative for `mzansi`; write `plymouthd.conf`; add `plymouth-label` | `plymouthd`, `plymouth`, `label-pango.so` and theme present in initrd; no boot missing-file errors |
| NetworkManager marked all wired devices unmanaged via `/usr/lib/NetworkManager/conf.d/10-globally-managed-devices.conf` | Add `/etc/NetworkManager/conf.d/10-globally-managed-devices.conf` clearing `unmanaged-devices`; install and enable `systemd-resolved` | `nm_state=connected`, `enp0s1=10.0.2.15/24`; DNS resolution was not separately exercised by the final self-test |
| `casper-md5check.service` failed (no `/cdrom/md5sum.txt`) | Generate `/md5sum.txt` over the ISO tree before mastering | `failed_units=none` |
| Default KDE wallpaper/palette shown instead of Mzansi theme | Pre-apply `plasma-apply-lookandfeel -a org.mzansi.desktop` into `/etc/skel/.config`; apply Mzansi wallpaper once per live session via autostart | Screenshots show Mzansi wallpaper/theme in all modes |
| Overlay files from a Windows filesystem were staged world-writable/executable | Normalise staging modes (0644/0755; only `usr/local/{bin,sbin}` executables); normalise package payload modes | Hook/systemd warnings gone; permissions verified |
| `--reuse-rootfs` could not reinstall added packages because `/etc/resolv.conf` pointed at systemd-resolved stub | Temporarily install working resolver during chroot apt and restore symlink afterwards (`--install-packages`) | `xserver-xorg`, `plymouth-label`, `systemd-resolved` installed in reuse run |

Known non-fatal log noise observed and accepted for M1: casper's boot-time `apt` cache refresh warns when snapshot.ubuntu.com is not yet resolvable before DHCP; PipeWire/WirePlumber log missing RTKit/snapd optional services; SDDM logs a harmless `Failed to write utmpx` line; initramfs-tools used gzip because `zstd` is not installed in the target. None produced a failed unit.

## 5. G1 / F1–F7 mapping

| Gate item | Status | Note |
| --- | --- | --- |
| F1 — pinned snapshot reachable and resolves seed | **PASS** | snapshot `20261224T000000Z`; manifest recorded |
| F2 — ISO assembler produces hybrid BIOS/UEFI ISO | **PASS** | two El Torito images (BIOS + UEFI); hybrid MBR |
| F3 — QEMU boots UEFI SB on/off + BIOS to Plasma Wayland | **PASS** | three modes; see section 2 |
| F4 — non-root live user, networking, virtual audio | **PASS** | live user UID 1000, DHCP 10.0.2.15, card0 |
| F5 — offline/local signed Mzansi repo consumed with verified signatures | **PASS** | chroot `apt-get update` + install from `file:/opt/mzansi/repo`, Signed-By keyring; repo in image |
| F6 — KVM accelerated | **PASS** | QEMU run with `-accel kvm`; KVM probe succeeded |
| F7 — package delta, license inventory seed, SBOM/manifest emitted | **PASS** | `PACKAGE_CHANGES.md`, `LICENSE_INVENTORY.md`, `sbom.spdx.json`, `package-manifest.txt` |
| G1 clean-build-from-empty rerun with final code | **NOT RE-RUN (qualification M1-Q1)** | Initial clean `debootstrap` + apt install succeeded up to the hook path defect; later fixes were validated through `--reuse-rootfs` (including full reinstall of packages added later). A single clean-from-empty end-to-end run of the final scripts was not repeated because it requires re-downloading/reinstalling the 1.4 GB package set. All stages have been exercised, but a clean final run is still required for strict G1 closure. |
| G1 toolchain bootstrap | **PASS** | Rust + C++/QML checks in section 1 |

**Qualification M1-Q1** must be closed by running `scripts/build/run-m1-pipeline.sh` from an empty `/home/mzansi/mzansi-build/m1` on a clean builder (or deleting the build root) and re-running the QEMU matrix and `verify_artifacts.py`. Until then G1 is recorded as **passed in QEMU with one open build-evidence item**, not as an unqualified gate closure.

## 6. Artifacts and evidence

Final artifacts are in the builder at `/home/mzansi/mzansi-build/m1/out` and copied to the ignored repository directory `out/` for convenience. Tracked evidence is in [`docs/testing/evidence/m1/`](evidence/m1/):

- `build-info.json`, `package-manifest.txt`, `SHA256SUMS`, `sbom.spdx.json`
- `verify-artifacts.json`, `build-final.log`, `live-hook.log`, `vm-final-matrix.log`
- `qemu/{uefi-sb,uefi,bios}/{result.json,selftest.txt,screenshot.png}`
- `live-build-config-spike.log` (configuration-level spike only)

The ISO itself is not committed to Git (1.7 GiB). It can be rebuilt with [`docs/build/BUILD.md`](../build/BUILD.md); the development key is intentionally not reproducible from the repository and must be regenerated in a new builder (so a rebuilt ISO will have a different signature/hash unless the same development key is reused).

## 7. `live-build` spike outcome

`lb config --mode ubuntu --distribution resolute ...` succeeded and produced a config tree ([log](evidence/m1/live-build-config-spike.log)). A full `live-build` ISO build was not completed or compared; the direct casper/GRUB/xorriso pipeline was selected for M1 as recorded in [ADR-0006](../adr/0006-image-build-pipeline.md). This is a deliberate tooling choice, not a failed build claim.

## 8. Not tested / not included in M1

- Calamares installer, partitioning, LUKS2 encryption and installed-system boot (M6).
- Mzansi Start, Explorer, Settings hub, Software Centre, Security Centre, Hardware Manager, Update Manager, Recovery Manager (M2/M5).
- Rust system services, D-Bus interfaces, polkit policies, AppArmor service profiles (M3).
- Wine, EXE/MSI installation, compatibility database (M4).
- Flatpak applications, `fwupd`, printers, Bluetooth hardware, camera, suspend/resume/power management.
- Physical hardware boot, USB media write/boot, real GPU/network hardware, Secure Boot on physical firmware (M7; QEMU OVMF only in M1).
- Plymouth splash **visual** appearance during boot (theme is registered and present in initramfs; no splash screenshot was captured).
- SDDM greeter **visual** theme (autologin starts the session; the greeter screen itself was not captured or visually verified).
- Bit-for-bit reproducibility (source manifest/traceability only).
- TCG fallback timing; ARM64 (M8).
- Clean-from-empty rebuild of the final scripts (M1-Q1 above).
- Any antivirus claim: none is made; no scanning engine is included.

## 9. Reproduce the final tests

```bash
REPO="/mnt/c/MzOS/Mzansi OS"   # or Linux checkout
python3 "$REPO/tools/mzansi_image/verify_artifacts.py" /home/mzansi/mzansi-build/m1/out
bash "$REPO/tests/vm/run-m1-boot-tests.sh" /home/mzansi/mzansi-build/m1/vm-tests-final
python3 "$REPO/tools/mzansi_image/collect_m1_evidence.py"
```

See [`docs/build/BUILD.md`](../build/BUILD.md) for the full build instructions and [`docs/project/PROJECT_STATUS.md`](../project/PROJECT_STATUS.md) for the current milestone state.
