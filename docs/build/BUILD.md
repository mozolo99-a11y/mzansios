# Building the Mzansi OS AMD64 Development Image

**Status:** Current build instructions for the M1 foundation and M2 desktop-foundation development image, verified 2026-12-26.  
**Not yet defined here:** production signing, installer ISO and recovery ISO build (Milestones 6–7).  
**Verified results and open qualifications:** [`M2_TEST_REPORT.md`](../testing/M2_TEST_REPORT.md) · [`M1_TEST_REPORT.md`](../testing/M1_TEST_REPORT.md).

This document describes how the AMD64 development live image is built from an Ubuntu 26.04 LTS builder using only version-controlled scripts and the repository contents.

> **Verified latest build (M2 desktop foundation):** from source commit `ff8f5751926ad2973cb9357afc37d1d4451cd78a`, the pipeline produced `Mzansi-OS-0.1.0-dev.20261226-amd64.iso` (SHA-256 `c4a7c8ba4bc5fd385a7336835210bc76b7cf6d73d790f3952fec550403a2c512`; 1046 packages, 1.71 GiB). It passed the QEMU boot + live self-test matrix (UEFI Secure Boot, UEFI, BIOS) and the interactive Mzansi Start test (taskbar button → menu → search `dolphin` → Enter → Dolphin running). The earlier M1 build from commit `b645b73` (`…20261225…`, SHA-256 `e95fc70d…ffcd6`) passed the same boot matrix. Both validation passes used `--reuse-rootfs`; a clean-from-empty rerun of the final scripts remains the open G1 evidence qualification (`M1-Q1`).

## 1. What the build produces

The build creates a **development-only** live image. It contains:

- Ubuntu 26.04 LTS packages from the pinned snapshot `20261224T000000Z`
- KDE Plasma 6 (`plasma-desktop` / `plasma-workspace` 6.6.7), SDDM and a basic desktop application set
- a casper live session with the Mzansi live user/autologin created by casper at boot
- original Mzansi OS development branding (Plymouth, SDDM, GRUB, Plasma look-and-feel/colour scheme, wallpaper, mark)
- the signed local Mzansi development repository and its packages: `mzansi-release`, `mzansi-theme`, and (from M2) `mzansi-start` — the custom Mzansi Start menu, its Plasma panel button and embedded original icons
- the Mzansi panel layout, desktop shortcuts and first-login wallpaper setup
- a development-only serial/self-test timer used by the QEMU harness

It does **not** contain Calamares, Mzansi Explorer, the Mzansi Settings hub or other Mzansi applications, Rust product services, Wine or the EXE/MSI engine. It is not a release artifact and is signed only with a clearly non-production development key.

Artifacts are written to an out-of-tree directory (default `/home/mzansi/mzansi-build/m1/out`):

| Artifact | Description |
| --- | --- |
| `Mzansi-OS-<version>-dev.<utc-date>-amd64.iso` | Hybrid BIOS/UEFI live ISO |
| `SHA256SUMS` | SHA-256 checksums for the ISO, manifest, SBOM and build info |
| `build-info.json` | Version, build date, commit, architecture, snapshot, tool versions, hashes |
| `package-manifest.txt` | Exact installed packages (`package`, `version`, `architecture`) |
| `sbom.spdx.json` | SPDX 2.3 JSON SBOM seed from the installed dpkg database (licenses `NOASSERTION` pending the M7 audit) |
| logs | Per-step logs under `<build-root>/logs/` |

## 2. Builder requirements

- Ubuntu 26.04 LTS (`resolute`) on AMD64, native or WSL2. The inspected development environment is WSL2 on Windows 11.
- Root access for `debootstrap`, chroot bind mounts and image assembly.
- A non-root `mzansi` account (created by the bootstrap script) for unprivileged Debian package building and development-key handling.
- At least ~6 GiB RAM for the initial package installation, ~20 GiB free disk on the Linux-native filesystem, and network access to `snapshot.ubuntu.com`.
- The build workspace must be on an ext4 (or similar Linux-native) filesystem, for example `/home/mzansi/mzansi-build`. Do not build directly on `/mnt/c`.

## 3. One-time bootstrap

The commands below assume a root shell inside Ubuntu 26.04 WSL2. On a native Ubuntu builder, prefix the root commands with `sudo`.

```bash
REPO="/mnt/c/MzOS/Mzansi OS"          # adjust to your Linux checkout if different

bash "$REPO/scripts/build/bootstrap-wsl.sh"
bash "$REPO/scripts/build/check-environment.sh"
su - mzansi -c "bash '$REPO/scripts/build/verify-toolchains.sh'"
```

What these do:

1. `bootstrap-wsl.sh` installs the pinned Ubuntu 26.04 archive toolchain (Rust 1.93.1 + rustfmt/clippy, CMake/Ninja, Qt 6, KF6 development packages, QML runtime/test modules, live-build/debootstrap, squashfs/xorriso, QEMU/OVMF, GRUB/shim/syslinux tools, packaging tools, librsvg). It creates the `mzansi` user and `/home/mzansi/mzansi-build`.
2. `check-environment.sh` is read-only and reports versions, KVM access, disk/memory and firmware images.
3. `verify-toolchains.sh` runs Rust format/clippy/tests and builds/tests the Qt 6 + KF6 + QML smoke project offscreen.

The toolchain smoke test is tooling validation only; it is not a Mzansi product application and is not shipped in the ISO.

## 4. Build the development repository and ISO

From a root shell:

```bash
REPO="/mnt/c/MzOS/Mzansi OS"

# Optional separate steps:
su - mzansi -c "bash '$REPO/scripts/build/dev-repo.sh'"
python3 "$REPO/tools/mzansi_image/build_image.py"

# Or both steps in sequence (rebuilds the repo/packages as mzansi, then the ISO as root):
bash "$REPO/scripts/build/run-m1-pipeline.sh"
```

`run-m1-pipeline.sh` rebuilds the development `.deb` packages and signed local repository as `mzansi`, then runs the image builder as root. Extra arguments are passed to the image builder.

To add newly seeded packages to an existing rootfs without rebuilding from scratch (used during M1 when `xserver-xorg`, `plymouth-label` and `systemd-resolved` were added):

```bash
bash "$REPO/scripts/build/run-m1-pipeline.sh" --reuse-rootfs --install-packages
```

`--install-packages` requires `--reuse-rootfs`; it temporarily provides a working resolver in the chroot, runs `apt-get update`, installs the full `packages.list` plus the Mzansi packages, restores the systemd-resolved stub symlink, then re-runs the live hook/cleanup and rebuilds the ISO.

### 4.1 Inputs

| Input | Location |
| --- | --- |
| Version, snapshot, mirror, repository suite | `image/m1/build.env` |
| Base package seed | `image/m1/packages.list` |
| Build-only chroot hook | `image/m1/hooks/90-mzansi-live.sh` |
| Live overlay (skel defaults, development self-test) | `image/m1/overlay/` |
| Mzansi packages | `packaging/mzansi-release/`, `packaging/mzansi-theme/` |
| Branding sources | `branding/` |
| Image builder | `tools/mzansi_image/build_image.py` |

The Ubuntu snapshot is pinned to `20261224T000000Z` and serves `resolute`, `resolute-updates` and `resolute-security` from `https://snapshot.ubuntu.com/ubuntu/20261224T000000Z/`.

### 4.2 Development signing key (non-production)

`dev-repo.sh` creates an RSA-4096 signing key in `~mzansi/.config/mzansi/dev-gnupg` (outside the repository) with the UID `Mzansi OS Development Archive (NON-PRODUCTION) <dev-archive@mzansi.invalid>`. The public key is exported into the built `mzansi-release` package and the repository's `InRelease`/`Release.gpg` are signed with this key.

- This key is **not** a release key and must never be trusted for production artifacts.
- Private key material is never copied into the repository, ISO or logs.
- During the image build, the chroot's APT consumes only the local signed repository for Mzansi packages; `apt-get update` verifies `InRelease` with the installed keyring.

### 4.3 Pipeline stages

`build_image.py` implements the direct casper + squashfs + GRUB + xorriso pipeline:

1. Validate inputs and tooling; ensure the signed development repository and packages exist.
2. `debootstrap --variant=minbase` Ubuntu 26.04 AMD64 from the pinned snapshot into `/home/mzansi/mzansi-build/m1/rootfs`.
3. Write Ubuntu snapshot `sources.list` entries and install the Mzansi public keyring, APT source and repository into the rootfs.
4. Mount `/proc`, `/sys`, `/dev`, `/dev/pts`, tmpfs `/run`; run `apt-get update`; install the package seed plus `mzansi-release` and `mzansi-theme` with policy-rc.d preventing service start during install.
5. Run `90-mzansi-live.sh` in the chroot: apply `/etc/os-release`/`/etc/issue`/`/etc/lsb-release`, hostname/hosts/locale, casper live identity, overlay, pre-apply the Mzansi Plasma look-and-feel into `/etc/skel/.config`, install the Mzansi panel layout over the `defaultPanel` template (replaces Kickoff with the Mzansi Start applet; M2 workaround documented in ADR-0009), create `/etc/skel/Desktop` shortcuts (Mzansi Start, Dolphin, Konsole, System Settings), SDDM display-manager links, service enablement, UFW enabled flag, Plymouth theme registration (`plymouthd.conf` + `default.plymouth` alternative), development self-test timer, and rebuild the initramfs (which includes casper, Plymouth binaries/theme and the overlay module).
6. Clean the rootfs: apt lists/cache, logs, machine-id, random-seed, build-only hook/overlay files; set `/etc/resolv.conf` to the systemd-resolved stub symlink; refresh the offline repo under `/opt/mzansi/repo`.
7. Collect the exact dpkg package manifest from the rootfs.
8. Prepare the ISO tree: casper kernel/initrd, squashfs (`zstd`, level 15), filesystem size/manifest, `.disk/info` and `.disk/mzansi-release`.
9. Boot files: UEFI uses a FAT16 El Torito image (`boot/grub/efi.img`) containing Canonical-signed shim (`EFI/BOOT/BOOTX64.EFI`), Canonical-signed GRUB (`grubx64.efi`), config copies and MOK manager; Canonical-signed GRUB, config copies and the Ubuntu `x86_64-efi` modules are also placed in the ISO9660 tree at `/EFI/ubuntu`. BIOS uses a generated `i386-pc-eltorito` GRUB image with an embedded early config that finds `/.disk/mzansi-release` and loads `/boot/grub/grub.cfg`. `grub.cfg` starts with the same marker search so paths resolve when loaded from the FAT image.
10. Write `/md5sum.txt` over the ISO tree so `casper-md5check.service` passes, then master the hybrid ISO with xorriso (`--grub2-mbr`, El Torito BIOS and UEFI entries, GPT hybrid, explicit `-eltorito-platform efi`).
11. Emit `/md5sum.txt`-consistent ISO, `package-manifest.txt`, `sbom.spdx.json`, `build-info.json`, `SHA256SUMS`.

If any stage fails, the builder exits non-zero and prints the tail of the failing step log. Logs are retained under `<build-root>/logs/`.

### 4.4 Reusing the rootfs while iterating

After the first full build, live overlay/hook or ISO-tree changes can be iterated without reinstalling Ubuntu packages:

```bash
python3 "$REPO/tools/mzansi_image/build_image.py" --reuse-rootfs
```

This still re-runs the live hook, cleanup, manifest collection, squashfs, ISO mastering and metadata generation. It does **not** reinstall packages; rebuild the rootfs from scratch (omit `--reuse-rootfs`) after changing `packages.list` or the Mzansi `.deb` contents.

To clean the whole M1 build workspace (the development signing key under `~mzansi/.config/mzansi` is kept):

```bash
rm -rf /home/mzansi/mzansi-build/m1
```

## 5. QEMU boot verification

The harness is `tests/vm/run_boot_test.py`. It boots the ISO with KVM, OVMF (Secure Boot on/off) or SeaBIOS, captures serial output, waits for the live self-test marker, captures a QMP screenshot converted to PNG, and writes `result.json`.

```bash
BUILD=/home/mzansi/mzansi-build/m1
ISO="$(ls "$BUILD"/out/Mzansi-OS-*-amd64.iso | head -1)"

for mode in uefi-sb uefi bios; do
    python3 "$REPO/tests/vm/run_boot_test.py" \
        --iso "$ISO" --mode "$mode" --accel kvm \
        --out-dir "$BUILD/vm-tests" --timeout 900
done
```

Expected live self-test markers on the serial log:

- `MZANSI_SELFTEST_BEGIN`
- `MZANSI_SELFTEST_CHECK <name>=PASS|FAIL <detail>`
- `MZANSI_SELFTEST_DONE status=PASS checks_failed=0`

The self-test waits up to four minutes for `plasmashell` in the `mzansi` user session and checks SDDM, KWin Wayland, logind session type, NetworkManager + IPv4 address (with a short DHCP grace wait), PipeWire, WirePlumber, a sound card, Mzansi `/etc/os-release` branding and failed systemd units. It also emits coarse baseline metadata (`firmware`, `secure_boot`, guest `memory`; `boot_analyze` is currently `unavailable` because `systemd-analyze` is not present in the image). On failure it appends warning-priority journal lines and SDDM logs to the serial console.

**Verified matrix (latest M2 ISO `…20261226…` built from `ff8f575`, KVM, 3 GiB RAM, 2 vCPU):**

| Mode | Result | Duration (to PASS + screenshot delay) | Guest Secure Boot |
| --- | --- | --- | --- |
| `uefi-sb` | PASS | 67.33 s | `secure_boot=1` |
| `uefi` | PASS | 80.64 s | not enforcing |
| `bios` | PASS | 99.21 s | not applicable |

Interactive Mzansi Start test (also on the latest M2 ISO, UEFI Secure Boot, KVM):

```bash
python3 "$REPO/tests/vm/test_start_menu.py" \
    --iso "$ISO" --out-dir "$BUILD/start-menu-tests" --accel kvm
```

It clicks the Mzansi Start button on the taskbar via QMP absolute pointer events, confirms `mzansi-start` is running, captures the menu and search state, types `dolphin`, presses Enter, and verifies Dolphin is running afterwards (with screenshots). Latest result: **PASS** in 202.1 s. See [`M2_TEST_REPORT.md`](../testing/M2_TEST_REPORT.md).

The final M1 matrix (previous ISO `…20261225…`) also passed: `uefi-sb` 79.06 s, `uefi` 73.27 s, `bios` 80.44 s.

`--accel tcg` is available as a slow software-emulation fallback if KVM is unavailable; TCG timing was not measured in M1. Results, screenshots and the exact checks are in [`docs/testing/M1_TEST_REPORT.md`](../testing/M1_TEST_REPORT.md) and [`docs/testing/evidence/m1/`](../testing/evidence/m1/); the project status document carries the current state.

Artifact validation and evidence collection:

```bash
python3 "$REPO/tools/mzansi_image/verify_artifacts.py" "$BUILD/out"
python3 "$REPO/tools/mzansi_image/collect_m1_evidence.py"
```

`verify_artifacts.py` checks checksums, build-info consistency, package/SBOM counts, ISO9660 magic and both El Torito boot images. It intentionally fails if `source_commit` is `uncommitted` or the key status does not say `NON-PRODUCTION`.

## 6. Reproducibility notes and limits

- Ubuntu package versions are pinned by snapshot timestamp; resolved versions are recorded in `package-manifest.txt` and `build-info.json`.
- Mzansi packages are built from the working tree; the build info records the Git commit when one exists, otherwise `uncommitted`. The latest M2 ISO records commit `ff8f5751926ad2973cb9357afc37d1d4451cd78a`; the M1 ISO recorded `b645b7300d72dc193fd29bbab54e8a96179718ae`. Documentation/evidence updates after a build do not alter the image.
- `--install-packages` now installs base packages, installs the Mzansi-built packages from the local repo, and then reinstalls those Mzansi packages (`apt-get --reinstall`) so rebuilt packages with the same version are actually replaced in a reused rootfs. Without `--install-packages`, `--reuse-rootfs` does not reinstall changed `.deb`s.
- ISO timestamps and live filesystem contents include installation timestamps; the image is **not claimed to be bit-for-bit reproducible** yet. A deterministic rebuild comparison is a later Milestone task.
- **M1-Q1 open qualification:** both the M1 and M2 validation passes re-used an existing rootfs (`--reuse-rootfs`). A clean-from-empty end-to-end rebuild of the final scripts (which re-downloads ~1.4 GB of pinned packages) has not been repeated; closing it is required before treating G1 as unqualified.
- Build durations vary significantly on the WSL2 host (mksquashfs stage 3–13 minutes observed); this is a host performance characteristic, not a measured release benchmark.
- `build-info.json` records whether development key material was used; production signing is not part of M1. On a new builder the development key is regenerated, so rebuilt package metadata/signatures and ISO hashes will differ even with identical inputs.
- The generated ISO is large (~1.7 GiB) because `linux-image-generic` pulls Ubuntu's kernel modules and hardware firmware packages. This is intentional for hardware enablement; sizing/optimisation belongs to later milestones.
- The initramfs is currently gzip-compressed because `zstd` is not installed in the target rootfs (build-time warning from `update-initramfs`); it boots correctly. Installing `zstd` for smaller/faster initramfs is a possible follow-up, not an M1 requirement.
- Non-fatal boot log noise: casper's apt cache refresh may warn while DNS is not yet available; PipeWire/WirePlumber log absent optional RTKit/snapd services; SDDM logs a harmless `utmpx` warning; the development self-test timer is included only for automated validation.

## 7. Troubleshooting

| Symptom | First check |
| --- | --- |
| `dev-repo.sh` refuses to run | Run it as `mzansi`, not root. |
| `apt-get update` in rootfs fails signature verification | Check `/home/mzansi/mzansi-build/m1/repo-work/mzansi-archive-keyring.gpg` matches the key used to sign `InRelease`; rebuild the repo. |
| Chroot apt cannot resolve names | Confirm `/etc/resolv.conf` in the partially built rootfs points at a working resolver; the builder replaces it with the systemd-resolved symlink only during cleanup. |
| Build fails in `debootstrap` | Check snapshot reachability and disk space; logs are in `<build-root>/logs/01-debootstrap.log`. |
| QEMU exits immediately with KVM error | Confirm `/dev/kvm` access; try `--accel tcg` to distinguish acceleration from ISO boot problems. |
| Self-test times out or a check fails | Read `vm-tests/<mode>/serial.log`, `qemu.log`, `result.json`; inspect `screenshot.png`. |
| Secure Boot mode drops to UEFI shell / boot manager | Verify shim/GRUB files and `grub.cfg` paths in the ISO; check serial log for signature errors. |
