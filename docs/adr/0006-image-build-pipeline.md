# ADR-0006: Automated Linux image pipeline with pinned inputs

- **Status:** Accepted (G1 passed 2026-12-26) — direct pipeline fallback selected for M1
- **Date:** 2026-12-25 (accepted 2026-12-26)
- **Owners:** Release engineering, distribution architecture

## Context

The project requires reproducible, documented ISO automation, not a GUI remastering process. Builds must work from WSL2 Ubuntu initially, preserve Ubuntu boot/package behavior, produce BIOS + UEFI hybrid images and later support an installer and recovery image. Ubuntu 26.04 is new enough that the exact image path must be proven rather than assumed.

## Outcome (2026-12-26)

The time-boxed `live-build` spike configured successfully on Ubuntu 26.04 (`lb config --mode ubuntu --distribution resolute ...`, evidence: `docs/testing/evidence/m1/live-build-config-spike.log`), but no full `live-build` ISO was produced and its compatibility with the required casper/EFI branding chain was not established. The documented direct fallback pipeline was implemented instead and passed all G1 gates: pinned `debootstrap` → chroot package install from the signed local repository → Mzansi hook/overlay → zstd squashfs → casper metadata + `md5sum.txt` → GRUB BIOS El Torito + UEFI FAT image with Canonical-signed shim/GRUB → hybrid xorriso ISO → checksums/SBOM/build-info. It produced a QEMU-verified image in all three firmware modes (UEFI Secure Boot, UEFI, BIOS). **The direct pipeline is the accepted M1 image builder.** `live-build` remains an optional future comparison, not a dependency of the build.

## Decision (accepted baseline)

1. **Linux-only, scripted build.** Builds run in Ubuntu 26.04 (WSL2 or a Linux builder/container) from a clean checkout in an ext4 working directory. Python orchestrates stages, metadata and verification; Bash handles Linux system integration and chroot/image hooks. No build step depends on Windows-only tools.
2. **Pinned inputs.** Resolve packages from a timestamp-pinned Ubuntu archive snapshot (or mirrored equivalent), build Mzansi `.deb` packages from the repository, publish them into a local signed APT repository, and assemble images only from the pinned snapshot plus that repository. Record a lock/manifest of resolved package versions. Set `SOURCE_DATE_EPOCH` and deterministic file ordering where supported; bit-for-bit reproducibility is a target verified by rebuild tests, not assumed.
3. **Assembler choice:** `live-build` was evaluated at configuration level only; the **direct assembler** is adopted for M1: `debootstrap` → package installation → filesystem customization → `squashfs` → `casper` live layer → GRUB EFI/BIOS boot → `xorriso` hybrid ISO, implemented in `tools/mzansi_image/build_image.py`. This is a version-controlled, scripted pipeline, not an ad-hoc manual remaster.
4. **No hidden fallback changes.** Any future move to `live-build` or another assembler must pass the same G1 gates and be recorded in a superseding ADR.
5. **Boot chain:** use Ubuntu-signed shim/GRUB/kernel packages for Secure Boot; install BIOS GRUB modules where practical. Branding is applied through configuration/themes validated against the signed chain.
6. **Outputs per build (in an out-of-tree artifact directory):** image file(s), SHA-256 checksums, build metadata (version, commit, date, architecture, tool versions, snapshot ID, package manifest, SBOM), build log and test report. Release signing is applied later by the release process, never with development keys.
7. **Separate variants:** installer/live and recovery images are separate configurations. AMD64 and ARM64 are separate builds, package repositories and runners; an AMD64 build never emits an ARM64 artifact.

## Consequences

- If `live-build` fails or fights 26.04, the fallback costs more initial engineering but gives full control. The spike is time-boxed and must not become an open-ended tooling project.
- Snapshot pinning adds storage/mirroring requirements and may require a local signed archive mirror; the availability of a public snapshot service is checked first.
- Builds need root/namespace privileges for chroot and mount operations, so CI requires a trusted Linux runner, not an arbitrary shared runner.
- Every ISO can be tied back to exact inputs, which is required for SBOM, licensing and incident response.

## Alternatives considered

- **Remastering an existing Kubuntu/Ubuntu ISO:** rejected as the production method; poor reproducibility, hidden modifications and fragility. It may be used only for short feasibility comparisons.
- **`livecd-rootfs` as-is:** tightly coupled to Canonical's build service; not adopted as the project's build system.
- **Building on Windows:** rejected; cannot faithfully build Debian packages, boot images or POSIX permissions.
- **Docker as a hard requirement now:** the Docker daemon was unavailable during inspection; Linux/WSL-native build is the initial path, with containerisation added when available.

## Validation and exit gates

Gate G1 proves the chosen path: clean-checkout single-command build, pinned input resolution, hybrid ISO boot in QEMU under UEFI with Secure Boot on/off and BIOS, signed local repository consumption, reproducible manifest/hash metadata, and build documentation.

**G1 result (2026-12-26):** the final M1 development ISO built from commit `b645b7300d72dc193fd29bbab54e8a96179718ae` passed all three QEMU boot modes on KVM. Evidence: `docs/testing/M1_TEST_REPORT.md` and `docs/testing/evidence/m1/`. The build is traceable and pinned, but bit-for-bit reproducibility and physical USB boot remain outstanding items outside the M1 gate (recorded in the test report).
