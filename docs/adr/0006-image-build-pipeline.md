# ADR-0006: Automated Linux image pipeline with pinned inputs

- **Status:** Proposed — decision gate G1
- **Date:** 2026-12-25
- **Owners:** Release engineering, distribution architecture

## Context

The project requires reproducible, documented ISO automation, not a GUI remastering process. Builds must work from WSL2 Ubuntu initially, preserve Ubuntu boot/package behavior, produce BIOS + UEFI hybrid images and later support an installer and recovery image. Ubuntu 26.04 is new enough that the exact image path must be proven rather than assumed.

## Decision (candidate baseline)

1. **Linux-only, scripted build.** Builds run in Ubuntu 26.04 (WSL2 or a Linux builder/container) from a clean checkout in an ext4 working directory. Python orchestrates stages, metadata and verification; Bash handles Linux system integration and chroot/image hooks. No build step depends on Windows-only tools.
2. **Pinned inputs.** Resolve packages from a timestamp-pinned Ubuntu archive snapshot (or mirrored equivalent), build Mzansi `.deb` packages from the repository, publish them into a local signed APT repository, and assemble images only from the pinned snapshot plus that repository. Record a lock/manifest of resolved package versions. Set `SOURCE_DATE_EPOCH` and deterministic file ordering where supported; bit-for-bit reproducibility is a target verified by rebuild tests, not assumed.
3. **Primary candidate assembler: `live-build`**, pinned to the Ubuntu 26.04 version and wrapped by the Mzansi image orchestrator with version-controlled configuration, package lists, hooks and branding. It must be proven on 26.04.
4. **Documented fallback assembler:** a direct pipeline using `debootstrap`/`mmdebstrap` → package installation → filesystem customization → `squashfs` → `casper` live layer → GRUB EFI/BIOS boot → `xorriso` hybrid ISO. Falling back requires passing the same G1 gates and recording the reason; it is not an ad-hoc manual remaster.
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

Gate G1 proves the chosen path: clean-checkout single-command build, pinned input resolution, hybrid ISO boot in QEMU under UEFI with Secure Boot on/off and BIOS, signed local repository consumption, reproducible manifest/hash metadata, and build documentation. If the primary candidate fails, record the failure and adopt the fallback via an ADR update before claiming G1.
