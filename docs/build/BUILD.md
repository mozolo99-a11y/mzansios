# Building the Mzansi OS M1 AMD64 Development Image

**Status:** Current build instructions for Milestone 1 (development image).  
**Not yet defined here:** production signing, installer ISO and recovery ISO build (Milestones 6–7).

This document describes how the M1 AMD64 development live image is built from a clean Ubuntu 26.04 LTS builder using only version-controlled scripts and the repository contents.

## 1. What the build produces

The build creates a **development-only** live image. It contains:

- Ubuntu 26.04 LTS packages from the pinned snapshot `20261224T000000Z`
- KDE Plasma 6 (`plasma-desktop` / `plasma-workspace` 6.6.7), SDDM and a basic desktop application set
- a casper live session with the Mzansi live user/autologin created by casper at boot
- original Mzansi OS development branding (Plymouth, SDDM, GRUB, Plasma look-and-feel/colour scheme, wallpaper, mark)
- the signed local Mzansi development repository and its two M1 packages (`mzansi-release`, `mzansi-theme`)
- a development-only serial/self-test timer used by the QEMU harness

It does **not** contain Calamares, Mzansi Start/Explorer/Settings, Rust services, Wine or the EXE/MSI engine. It is not a release artifact and is signed only with a clearly non-production development key.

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

# Or both steps in sequence:
bash "$REPO/scripts/build/run-m1-pipeline.sh"
```

`run-m1-pipeline.sh` rebuilds the development `.deb` packages and signed local repository as `mzansi`, then runs the image builder as root. Extra arguments are passed to the image builder, for example `--reuse-rootfs`.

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
5. Run `90-mzansi-live.sh` in the chroot: apply `/etc/os-release`/`/etc/issue`/`/etc/lsb-release`, hostname/hosts, casper live identity, overlay, SDDM display-manager links, service enablement, UFW enabled flag, Plymouth theme, development self-test timer, and rebuild the initramfs (which includes casper).
6. Clean the rootfs: apt lists/cache, logs, machine-id, random-seed, build-only hook/overlay files; set `/etc/resolv.conf` to the systemd-resolved stub symlink; refresh the offline repo under `/opt/mzansi/repo`.
7. Collect the exact dpkg package manifest from the rootfs.
8. Prepare the ISO tree: casper kernel/initrd, squashfs (`zstd`, level 15), filesystem size/manifest, `.disk/info` and `.disk/mzansi-release`.
9. Boot files: UEFI uses Canonical-signed shim (`BOOTX64.EFI`) and Canonical-signed GRUB (`grubx64.efi`) with copies of `grub.cfg` under `/EFI/BOOT`, `/EFI/ubuntu` and `/boot/grub`; BIOS uses a generated `i386-pc-eltorito` GRUB image with an embedded early config that finds `/.disk/mzansi-release` and loads `/boot/grub/grub.cfg`.
10. Master the hybrid ISO with xorriso (`--grub2-mbr`, El Torito BIOS and EFI entries, GPT hybrid).
11. Emit `package-manifest.txt`, `sbom.spdx.json`, `build-info.json`, `SHA256SUMS`.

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

The self-test waits up to four minutes for `plasmashell` in the `mzansi` user session and checks SDDM, KWin Wayland, logind session type, NetworkManager + IPv4 address, PipeWire, WirePlumber, a sound card, Mzansi `/etc/os-release` branding and failed systemd units.

`--accel tcg` is available as a slow software-emulation fallback if KVM is unavailable. Recorded results and interpretations live in `docs/testing/M1_TEST_REPORT.md`; the latest verified results are summarised in the project status document.

## 6. Reproducibility notes and limits

- Ubuntu package versions are pinned by snapshot timestamp; resolved versions are recorded in `package-manifest.txt` and `build-info.json`.
- Mzansi packages are built from the working tree; the build info records the Git commit when one exists, otherwise `uncommitted`.
- ISO timestamps and live filesystem contents include installation timestamps; the M1 image is **not claimed to be bit-for-bit reproducible** yet. A deterministic rebuild comparison is a later Milestone 1/7 task.
- `build-info.json` records whether development key material was used; production signing is not part of M1.
- The generated ISO is large because `linux-image-generic` pulls Ubuntu's hardware firmware packages. This is intentional for hardware enablement; sizing/optimisation belongs to later milestones.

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
