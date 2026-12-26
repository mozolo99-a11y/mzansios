# Mzansi OS

**Our OS. Our Way.**

> **Project state: M1 foundation verified; M2 desktop foundation in progress.** A bootable AMD64 live ISO now includes a working custom **Mzansi Start** menu, a Mzansi-branded Plasma panel button, a custom default taskbar, desktop shortcuts and original branding. It boots in QEMU/KVM under UEFI Secure Boot, UEFI and legacy BIOS. **This is not production ready:** M2 is incomplete, M3–M8 are not started, and no physical Intel/AMD hardware or ARM64 target has been validated.

Mzansi OS is an independent Ubuntu-based Linux distribution. Its target foundation is Ubuntu 26.04 LTS, KDE Plasma 6, Qt 6 / KDE Frameworks 6, and a Rust system engine. AMD64 is the first production target; ARM64 is a separate engineering and validation milestone.

## Latest development image

| Item | Value |
| --- | --- |
| ISO | `Mzansi-OS-0.1.0-dev.20261226-amd64.iso` (1.71 GiB) |
| SHA-256 | `c4a7c8ba4bc5fd385a7336835210bc76b7cf6d73d790f3952fec550403a2c512` |
| Source commit | `ff8f5751926ad2973cb9357afc37d1d4451cd78a` |
| Ubuntu base | 26.04 LTS snapshot `20261224T000000Z`; 1046 installed packages |
| Mzansi packages | `mzansi-release`, `mzansi-theme`, `mzansi-start` (all built in-repo) |
| Boot tests | **PASS** under UEFI Secure Boot, UEFI and BIOS in QEMU/KVM |
| Desktop test | **PASS** — taskbar Start button opens Mzansi Start, search + Enter launches Dolphin |
| Signing | **Non-production development key only** — not a release artifact |

The ISO is intentionally not committed to Git. On the inspected builder it is at `/home/mzansi/mzansi-build/m1/out/` and is copied to the ignored `out/` directory. Rebuild it with [`docs/build/BUILD.md`](docs/build/BUILD.md).

## Run it in a VM

Double-click **`Start Mzansi OS VM.cmd`** in the repository root to boot the verified development ISO in QEMU/KVM (WSLg window, VNC fallback on `localhost:5905`). **`Stop Mzansi OS VM.cmd`** stops it. This is a live-only VM with no disk installation; see [Running the M1 Live ISO in a VM](docs/user/RUN_VM.md) for options, requirements and troubleshooting.

## Start here

| Document | Purpose |
| --- | --- |
| [Implementation Plan](docs/plans/IMPLEMENTATION_PLAN.md) | Architecture, repository layout, milestone work packages, exit gates, testing and release process |
| [Project Status](docs/project/PROJECT_STATUS.md) | What is completed, in progress, blocked or not started, and what has actually been tested |
| [M2 Desktop-Foundation Test Report](docs/testing/M2_TEST_REPORT.md) | Latest ISO, QEMU boot matrix, interactive Mzansi Start test, defects fixed and limits |
| [M2 Evidence](docs/testing/evidence/m2/) | Build info, SBOM/manifest seed, boot results/screenshots and Start-menu screenshots |
| [M1 Test Report](docs/testing/M1_TEST_REPORT.md) | Original foundation verification and remaining `M1-Q1` qualification |
| [Run in a VM](docs/user/RUN_VM.md) | Windows/WSL2 QEMU launcher, WSLg window, VNC fallback, logs and limits |
| [Mzansi Start](docs/user/MZANSI_START.md) | Using the new application menu, panel button and desktop shortcuts |
| [Build Guide](docs/build/BUILD.md) | Reproducible builder bootstrap, package/repo build, ISO build and QEMU test commands |
| [Ubuntu Foundation](docs/foundation/UBUNTU_FOUNDATION.md) | Base release, package baseline, boot chain and package policy |
| [Package Changes](docs/foundation/PACKAGE_CHANGES.md) | Ubuntu package delta, Mzansi packages and image configuration changes |
| [License Inventory](docs/foundation/LICENSE_INVENTORY.md) | License/SBOM seed; full audit is a G7 task |
| [Architecture Decision Records](docs/adr/README.md) | Architectural decisions and their validation gates (ADR-0001…0009) |

## What works today

- **Mzansi Start** (`desktop/mzansi-start`): a polished dark-glass Qt 6/QML application menu anchored above the taskbar through Wayland layer-shell, with search, pinned tiles, recent apps, alphabetical all-apps list, original embedded toolbar icons, and Settings/Log Out/Restart/Shut Down actions. Search + Enter launches the selected app; no shell is invoked.
- **Custom taskbar**: Mzansi Start button in place of Kickoff, pager, labelled Task Manager with pinned Dolphin/Konsole/System Settings, system tray, clock and Show Desktop; new live users get Mzansi Start, Dolphin, Konsole and System Settings desktop shortcuts.
- **Original branding**: wallpaper with wordmark moved clear of desktop icons, mark/icon, Plasma palette and look-and-feel, SDDM/Plymouth/GRUB theme assets, release identity.
- **Foundation**: pinned Ubuntu 26.04 packages, signed local Mzansi repository, casper live boot, UEFI Secure Boot shim/GRUB chain, BIOS El Torito GRUB, hybrid ISO, automated artifact verification and QEMU boot harness.
- **Tooling**: Rust Cargo workspace (`mzansi-core`), C++/Qt 6/KF6/QML smoke project, unit tests, VM launcher.

## What is not done yet

- **M2 is incomplete:** no Mzansi Explorer, Mzansi Settings hub/KCM integration, notification/quick-settings customisation, lock action, file/settings search, jump lists or full theme coverage. SDDM greeter and Plymouth splash visuals are untested.
- **M3–M8 are not started:** no Rust system services/D-Bus/polkit APIs, no Wine/EXE/MSI engine or compatibility database, none of the remaining Mzansi applications, no Calamares installer or recovery environment, no production signing/release audit, and no ARM64 build or hardware validation.
- **No production-readiness claim:** physical Intel/AMD hardware, USB boot, installer/disk install, encryption, LUKS2, AppArmor/UFW enforcement, reproducibility and ARM64 remain unverified. The panel layout is currently applied by an image-hook template override that must become versioned packaging before production.
- **`M1-Q1` is still open:** no clean-from-empty rebuild of the final scripts has been repeated.

See the [Project Status](docs/project/PROJECT_STATUS.md) and [M2 Test Report](docs/testing/M2_TEST_REPORT.md) for the complete, evidence-backed list.

## Next steps

1. Close `M1-Q1` and finish the remaining M2 scope; test the session power actions and SDDM/Plymouth visuals.
2. Move the panel layout into a versioned packaging/integration path.
3. Implement M3 (Rust system services, D-Bus/polkit, hardware/security/package services) with failure-isolation and authorization tests.
4. Continue through M4 (highest-risk EXE/MSI compatibility), M5, M6 installer/recovery, M7 security/release and M8 ARM64, using the gate criteria in the plan.

## Repository layout

```text
engine/       Rust Cargo workspace (M1: mzansi-core foundation crate only)
desktop/      C++/Qt 6/KF6/QML projects (toolchain-smoke, mzansi-start)
branding/     Original SVG artwork and asset register
packaging/    mzansi-release, mzansi-theme, mzansi-start Debian packaging
image/m1/     Pinned build inputs, package seed, live hook, live overlay
scripts/build Bootstrap, environment check, toolchain test, dev repo, pipeline
scripts/vm    QEMU/KVM live-VM launcher and stop/status helper
Start/Stop Mzansi OS VM.cmd  Windows double-click launchers for the live VM
tools/        Image builder, artifact verifier, evidence collectors
tests/        Unit tests, QEMU boot harness and interactive Start-menu test
docs/         Plans, ADRs, foundation, build, testing evidence, user/project docs
```

## Licensing

No project license has been selected yet (open decision D10) and must be resolved before public source or binary distribution. Mzansi OS must not redistribute proprietary Microsoft branding, icons, fonts, system files or software; all third-party licenses must be inventoried and reviewed (M7). See [LICENSE_INVENTORY.md](docs/foundation/LICENSE_INVENTORY.md).
