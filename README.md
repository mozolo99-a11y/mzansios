# Mzansi OS

**Our OS. Our Way.**

> **Project state: Milestone 1 implementation complete and QEMU-verified.** A reproducible AMD64 development live image builds and boots under UEFI Secure Boot, UEFI and legacy BIOS in QEMU. One G1 evidence qualification remains open (clean-from-empty rebuild rerun, `M1-Q1`). No installer, Mzansi product services or Mzansi desktop applications exist yet.

Mzansi OS is an independent Ubuntu-based Linux distribution. Its target foundation is Ubuntu 26.04 LTS, KDE Plasma 6, Qt 6 / KDE Frameworks 6, and a Rust system engine. AMD64 is the first production target; ARM64 is a separate engineering and validation milestone.

## Milestone 1 at a glance

| Item | Result |
| --- | --- |
| Development ISO | `Mzansi-OS-0.1.0-dev.20261225-amd64.iso` (1.71 GiB) |
| SHA-256 | `e95fc70dbb12ac11f6ee4814e11c35013adddd70bf526e196557b8df7dcffcd6` |
| Source commit | `b645b7300d72dc193fd29bbab54e8a96179718ae` |
| Ubuntu base | 26.04 LTS snapshot `20261224T000000Z`; 1045 installed packages |
| QEMU matrix | **PASS** under UEFI Secure Boot, UEFI (no SB), and BIOS with KVM; Plasma 6 Wayland, SDDM autologin, DHCP networking, PipeWire/WirePlumber and emulated audio |
| Build | One scripted pipeline (`tools/mzansi_image/build_image.py`): debootstrap → signed local Mzansi repo → live hook/overlay → squashfs → casper/GRUB/xorriso |
| Signing status | **Non-production development key only** — not a release artifact |

The ISO is intentionally not committed to Git. On the inspected builder it is at `/home/mzansi/mzansi-build/m1/out/` and is copied to the ignored `out/` directory for convenience. Rebuild it with [`docs/build/BUILD.md`](docs/build/BUILD.md).

## Run it in a VM

Double-click **`Start Mzansi OS VM.cmd`** in the repository root to boot the verified M1 live ISO in QEMU/KVM (WSLg window, with VNC fallback on `localhost:5905`). **`Stop Mzansi OS VM.cmd`** stops it. This is a live-only VM with no disk installation; see [Running the M1 Live ISO in a VM](docs/user/RUN_VM.md) for options, requirements and troubleshooting.

## Start here

| Document | Purpose |
| --- | --- |
| [Implementation Plan](docs/plans/IMPLEMENTATION_PLAN.md) | Architecture, repository layout, milestone work packages, exit gates, testing and release process |
| [Project Status](docs/project/PROJECT_STATUS.md) | What is completed, in progress, blocked or not started, and what has actually been tested |
| [M1 Test Report](docs/testing/M1_TEST_REPORT.md) | Exact M1 build and QEMU results, defects found/fixed, qualifications and untested items |
| [M1 Evidence](docs/testing/evidence/m1/) | Recorded result JSON, self-test logs, screenshots, build info, package manifest and SBOM seed |
| [Run in a VM](docs/user/RUN_VM.md) | Windows/WSL2 QEMU launcher, WSLg window, VNC fallback, logs and limits |
| [Mzansi Start](docs/user/MZANSI_START.md) | Using the new Mzansi application menu, panel button and desktop shortcuts |
| [Build Guide](docs/build/BUILD.md) | Reproducible builder bootstrap, package/repo build, ISO build and QEMU test commands |
| [Environment Assessment](docs/project/ENVIRONMENT_ASSESSMENT.md) | Inspected development environment and missing dependencies at planning time |
| [Ubuntu Foundation](docs/foundation/UBUNTU_FOUNDATION.md) | Base release, package baseline, boot chain and package policy |
| [Package Changes](docs/foundation/PACKAGE_CHANGES.md) | Ubuntu package delta, Mzansi packages and image configuration changes |
| [License Inventory](docs/foundation/LICENSE_INVENTORY.md) | M1 license/SBOM seed; full audit is a G7 task |
| [Architecture Decision Records](docs/adr/README.md) | Architectural decisions and their validation gates |

## What works today (M1)

- AMD64 live image builds from pinned Ubuntu 26.04 archive packages and a signed local repository containing `mzansi-release` and `mzansi-theme`.
- UEFI Secure Boot boot through Canonical-signed shim/GRUB from a FAT El Torito image; UEFI without Secure Boot; BIOS El Torito GRUB.
- casper live boot with the `mzansi` live user, SDDM autologin and a KDE Plasma 6.6 Wayland session.
- Original Mzansi wallpaper, mark, Plasma palette/look-and-feel, SDDM/Plymouth/GRUB theme assets and release identity.
- NetworkManager-managed DHCP, PipeWire/WirePlumber audio stack and emulated HDA sound card.
- Rust Cargo workspace (`mzansi-core` foundation types, pinned Rust 1.93.1) and a C++/Qt 6/KF6/QML toolchain smoke test; neither is a product service/UI yet.
- Automated artifact validation (`verify_artifacts.py`) and QEMU boot harness (`tests/vm/`).

## What does not exist yet

No Calamares installer, partitioning/LUKS2 installation, Mzansi Start/Explorer/Settings/application suite, Rust system services, D-Bus/polkit APIs, Wine runtime management, EXE/MSI installation engine or compatibility database exists. There is no ARM64 build. See the [Project Status](docs/project/PROJECT_STATUS.md) and [M1 Test Report](docs/testing/M1_TEST_REPORT.md) for the complete, honest list.

## Next steps

1. Close qualification **M1-Q1**: run the M1 pipeline from an empty build root and repeat the QEMU matrix and artifact verification.
2. Review G1 evidence and proceed to Milestone 2 (Mzansi desktop) and Milestone 3 (Rust system engine) as planned; M4's EXE/MSI engine remains the highest-risk milestone.
3. Keep [PROJECT_STATUS.md](docs/project/PROJECT_STATUS.md) evidence-driven and update it at every state change or gate review.

## Repository layout

```text
engine/       Rust Cargo workspace (M1: mzansi-core foundation crate only)
desktop/      C++/Qt 6/KF6/QML projects (M1: toolchain-smoke only)
branding/     Original SVG artwork and asset register
packaging/    Mzansi-release and Mzansi-theme Debian packaging
image/m1/     Pinned build inputs, package seed, live hook, live overlay
scripts/build Bootstrap, environment check, toolchain test, dev repo, pipeline
scripts/vm    QEMU/KVM live-VM launcher and stop/status helper
Start/Stop Mzansi OS VM.cmd  Windows double-click launchers for the live VM
tools/        Image builder, artifact verifier, evidence collector
tests/        Unit tests and QEMU VM boot harness/tests
docs/         Plans, ADRs, foundation, build, testing evidence, project status
```

## Licensing

No project license has been selected yet. That is open decision D10 and must be resolved before public source or binary distribution. Mzansi OS must not redistribute proprietary Microsoft branding, icons, fonts, system files or software; all third-party licenses must be inventoried and reviewed (M7). See [LICENSE_INVENTORY.md](docs/foundation/LICENSE_INVENTORY.md).
