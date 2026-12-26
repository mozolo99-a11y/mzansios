# Mzansi OS Project Status

**Last updated:** 2026-12-26  
**Overall state:** **Milestone 1 implementation complete and QEMU-verified** (AMD64 development live image). **Gate G1 is conditionally passed:** all QEMU boot modes and artifact checks pass, but one evidence qualification (`M1-Q1`, clean-from-empty rebuild rerun) remains open. No installer, Mzansi product service, product desktop application or Windows-app engine exists yet.  
**Plan of record:** [Implementation Plan](../plans/IMPLEMENTATION_PLAN.md)  
**Latest evidence:** [M1 Test Report](../testing/M1_TEST_REPORT.md) · [M1 evidence files](../testing/evidence/m1/)

This document reports what is completed, in progress, blocked or not started, and what has actually been tested. It is updated from recorded evidence, not from intent.

## 1. Status vocabulary

- **Work state:** Completed · In progress · Blocked · Not started
- **Test state:** Tested · Partially tested · Not tested · Not applicable
- A build is not a test. QEMU validation is not physical-hardware validation. A development image is not a release.

## 2. Current milestone dashboard

| Milestone | Work state | Test state | Evidence / notes |
| --- | --- | --- | --- |
| M0 — Planning | **Completed** | Not applicable | Plan, ADRs, environment/foundation docs, initial tracker |
| M1 — Operating system foundation | **Completed** (implementation) | **Partially tested** — QEMU boot matrix PASS; `M1-Q1` clean-from-empty rerun open; physical USB, Plymouth splash visual and SDDM greeter visual not tested | [M1 Test Report](../testing/M1_TEST_REPORT.md), [evidence](../testing/evidence/m1/) |
| M1 development ISO (AMD64) | **Completed** (development artifact) | **Tested in QEMU** under UEFI Secure Boot, UEFI and BIOS (KVM); not physically tested | `Mzansi-OS-0.1.0-dev.20261225-amd64.iso`, SHA-256 `e95fc70dbb12ac11f6ee4814e11c35013adddd70bf526e196557b8df7dcffcd6` |
| M2 — Mzansi desktop | **Not started** | Not tested | No Mzansi Start, taskbar customisation, Explorer, Settings hub or product theme packages beyond the M1 development artwork |
| M3 — Rust system engine | **Not started** | Not tested | Only the M1 `mzansi-core` foundation crate exists; no Mzansi service, D-Bus interface or CLI |
| M4 — EXE/MSI compatibility | **Not started** | Not tested | No Wine runtime management, prefix isolation, installer engine, compatibility database or tested Windows application |
| M5 — Mzansi applications | **Not started** | Not tested | No Welcome, Software Centre, Security Centre, Hardware Manager, Update Manager or Recovery Manager |
| M6 — Installer and recovery | **Not started** | Not tested | No Calamares configuration, installed-system test or recovery ISO |
| M7 — Security and release (AMD64 1.0.0) | **Not started** | Not tested | No signed release; production signing not set up; no physical-hardware/USB validation yet |
| M8 — ARM64 | **Not started** | Not tested | No ARM64 build, hardware validation or translation-layer research |

### Gate G1 status

| G1 element | Status |
| --- | --- |
| Rootfs/toolchain bootstrap (`check-environment.sh`, `verify-toolchains.sh`) | PASS |
| Pinned Ubuntu snapshot install + signed local repo consumption | PASS |
| Hybrid ISO generation (BIOS + UEFI) | PASS |
| QEMU UEFI Secure Boot boot (guest reported `secure_boot=1`) | PASS |
| QEMU UEFI (no Secure Boot) boot | PASS |
| QEMU legacy BIOS boot | PASS |
| Live Plasma 6 Wayland session, SDDM autologin, non-root live user | PASS |
| DHCP networking, PipeWire/WirePlumber, emulated sound card | PASS |
| No failed systemd units | PASS |
| Package manifest, SBOM seed, SHA-256, build info, package-delta/license docs | PASS |
| `verify_artifacts.py` consistency check | PASS (`ok=true`) |
| **Clean-from-empty end-to-end rebuild of final scripts** | **OPEN — qualification `M1-Q1`** |
| Physical USB boot / physical hardware / Plymouth splash visual / SDDM greeter visual | Not tested in M1 (not required for the QEMU exit demonstration; must be tracked before release) |

`M1-Q1` exists because the initial clean `debootstrap` + package installation run completed, but failed at a hook path bug; all fixes afterwards were validated through `--reuse-rootfs`, including a full reinstall of the `xserver-xorg`, `plymouth-label` and `systemd-resolved` additions. Every pipeline stage has been exercised, but no single clean-from-empty build of the final scripts has been repeated. It must be closed before G1 is recorded as unqualified.

## 3. Completed M1 deliverables

| Item | Work state | Test state | Location / evidence |
| --- | --- | --- | --- |
| Git repository and code commit | Completed | Not applicable | `b645b7300d72dc193fd29bbab54e8a96179718ae` — "Milestone 1: implement AMD64 foundation, build pipeline and live ISO tooling"; docs/evidence follow-up commit |
| Rust workspace + `mzansi-core` foundation crate | Completed | Tested | `cargo fmt --check`, `cargo clippy -D warnings`, 6 unit tests pass, Rust 1.93.1 |
| C++/Qt 6/KF6/QML toolchain smoke project | Completed | Tested | `ctest` offscreen QML bridge test passes; tooling validation only, not shipped |
| Builder bootstrap and environment checks | Completed | Tested | Ubuntu 26.04 WSL2 builder; `check-environment.sh` 0 failures; KVM confirmed via QEMU boot |
| Pinned Ubuntu snapshot inputs | Completed | Tested | snapshot `20261224T000000Z`; `build-info.json`, `package-manifest.txt` |
| Signed development repository | Completed | Tested | Non-production key `5496BACC…8ABA8EA9`; `mzansi-release 0.1.0`, `mzansi-theme 0.1.0` consumed by chroot APT |
| Direct AMD64 image builder | Completed | Partially tested | Produces verified ISO; clean-from-empty rerun open (`M1-Q1`) |
| Original Mzansi branding and live integration | Completed | Partially tested | Wallpaper, mark, palette, panel visible in QEMU screenshots; SDDM greeter and Plymouth splash visuals not captured |
| Live boot self-test and QEMU harness | Completed | Tested | `tests/vm/run_boot_test.py`, `run-m1-boot-tests.sh`; 3/3 modes PASS in 73–80 s each |
| Interactive QEMU live-VM launcher | Completed | Tested (manual launch, detached persistence, VNC reachable from Windows) | `Start Mzansi OS VM.cmd`, `Stop Mzansi OS VM.cmd`, `scripts/vm/start-mzansi-vm.sh`, `docs/user/RUN_VM.md`; live ISO only, no disk install |
| Artifact verifier + evidence collector | Completed | Tested | `verify_artifacts.py` ok; 9 Python unit tests pass; evidence copied under `docs/testing/evidence/m1/` |
| Build/test/foundation documentation | Completed | Not applicable | `docs/build/BUILD.md`, M1 test report, `PACKAGE_CHANGES.md`, `LICENSE_INVENTORY.md`, ADR-0006 accepted |
| Ubuntu foundation baseline | Completed for M1 | Tested at M1 scope | [Ubuntu Foundation](../foundation/UBUNTU_FOUNDATION.md), snapshot manifest |

## 4. M1 artifact summary

| Artifact | Value |
| --- | --- |
| ISO filename | `Mzansi-OS-0.1.0-dev.20261225-amd64.iso` |
| ISO size | 1,834,268,672 bytes (1.71 GiB) |
| ISO SHA-256 | `e95fc70dbb12ac11f6ee4814e11c35013adddd70bf526e196557b8df7dcffcd6` |
| Squashfs SHA-256 | `94fe01e2844158ccf97f043022049c4da51f69434fa473763cce784ab14ea59e` |
| Build date (UTC) | 2026-12-25T23:58:03Z |
| Source commit | `b645b7300d72dc193fd29bbab54e8a96179718ae` |
| Installed packages | 1045 |
| SBOM entries | 1046 (ISO + 1045 packages), SPDX-2.3 JSON seed; license fields `NOASSERTION` pending M7 audit |
| Kernel / live layer | Ubuntu `7.0.0-56-generic`; casper; squashfs zstd; initrd gzip |
| Signing | Non-production development archive key only; **not a release artifact** |

Artifacts exist outside Git at `/home/mzansi/mzansi-build/m1/out/` on the builder and in the ignored `out/` directory of the working copy. Tracked evidence is under [`docs/testing/evidence/m1/`](../testing/evidence/m1/).

## 5. Environment readiness checklist

| Item | State | Detail |
| --- | --- | --- |
| Windows host + Git | Ready | Windows 11 Pro, Git 2.52 |
| WSL2 Ubuntu 26.04 builder | Ready | Packages installed; `/home/mzansi/mzansi-build` on ext4; non-root `mzansi` account created |
| `/dev/kvm` | Validated | QEMU `-accel kvm` boots succeeded in all modes |
| Rust + Cargo 1.93.1 / rustfmt / clippy | Ready and tested | Via Ubuntu 26.04 archive; workspace tests pass |
| C++/Qt 6.10.2/KF6/QML dev environment | Ready and tested | Smoke project builds and runs offscreen |
| QEMU/OVMF/GRUB/shim/xorriso image tools | Ready and used | QEMU 10.2.1, OVMF 2025.11, hybrid ISO built |
| Docker daemon | Blocked (optional) | Still unavailable during inspection; M1 did not need it |
| Physical AMD64 test hardware / USB device | Not started | Needed for M7 physical validation and USB boot tests |
| ARM64 build/test hardware | Not started / unavailable | Needed for M8 |

## 6. Blockers, open items and decisions

| Item | Type | State | Effect / next step |
| --- | --- | --- | --- |
| `M1-Q1` clean-from-empty rebuild rerun | Gate qualification | Open | Run `scripts/build/run-m1-pipeline.sh` from an empty build root (re-downloads ~1.4 GB packages), repeat `verify_artifacts.py` + QEMU matrix, then update G1/M1 status |
| SDDM greeter and Plymouth splash visual checks | Test gap | Not tested | Autologin hides the greeter; no boot splash screenshot captured. Validate in M2 or a dedicated M1 follow-up |
| Bit-for-bit reproducibility | Test gap | Not tested | Manifest/traceability only; rebuild comparison remains future work |
| `systemd-analyze` boot breakdown | Measurement gap | Unavailable in live image | Coarse QEMU wall time and selftest memory baseline recorded; install/enable analysis tool if needed in later benchmark work |
| Production signing | Process gap | Not started | Required before G7; development key is clearly non-production |
| Project source license (D10) | Open decision | Not started | Must be resolved before public distribution |
| Flatpak remote policy (D6) | Open decision | Not started | Needed before M5 catalogue work |
| Explorer implementation approach (D2) | Open decision | Not started | M2 spike |
| Authenticode/catalog-MSI verification (D3) | Open decision | Not started | M4 spike |
| Backup engine/key handling (D5) | Open decision | Not started | M5 |
| Real reference Windows applications / licensed dual-boot test media | Test resource gap | Not started | Needed for G4/G7 and M6 dual-boot validation |
| Docker daemon | Optional tooling | Blocked | Not required for M1; revisit for containerised CI |
| ARM64 hardware/native runner | Resource gap | Blocked for M8 | Required before any ARM64 claim |

## 7. Compatibility and security claim status

| Claim | State | Truth |
| --- | --- | --- |
| "Mzansi OS dev ISO is bootable" | **Tested in QEMU** | UEFI Secure Boot, UEFI and BIOS PASS on KVM; physical USB/hardware boot not tested |
| "Secure Boot chain works" | **Tested in OVMF only** | Guest reported `secure_boot=1`; Canonical-signed shim/GRUB chain boots; physical firmware validation pending |
| "Plasma 6 Wayland live session works" | **Tested in QEMU** | `plasmashell` + `kwin_wayland`, logind `type=wayland`; screenshot evidence |
| "Networking/audio work in the live VM" | **Tested** | DHCP IPv4 `10.0.2.15/24`; PipeWire/WirePlumber processes and `/sys/class/sound/card0`; actual audio playback and DNS resolution were not exercised |
| "Installer / LUKS2 / partitioning works" | **Not started** | No installer exists |
| "AppArmor / UFW enforcement verified" | **Not tested** | Enabled/configured at service level, but M1 did not run enforcement tests |
| "Windows EXE/MSI installation works" | **Not started / false today** | No engine; zero applications tested; no compatibility entries exist |
| "Compatibility database populated" | **Not started** | No entries |
| "Antivirus included" | **False / not claimed** | No scanning engine integrated or tested |
| "ARM64 supported" | **Not started** | No ARM64 artifact or validated device |
| "1.0.0 released" | **Not started** | No release; requires G1–G7 |

## 8. Evidence log

| Date (UTC) | Activity | Result / evidence |
| --- | --- | --- |
| 2026-12-25 | Repository + environment inspection; plan/ADRs | Planning docs committed later in `b645b73`; `docs/project/ENVIRONMENT_ASSESSMENT.md` |
| 2026-12-25 | Builder bootstrap | 0 failures, 0 warnings in `check-environment.sh`; KVM probe succeeded |
| 2026-12-25 | Rust/clippy/6 tests + Qt/KF6/QML offscreen test | Passed (`verify-toolchains.sh`); fixed missing rustfmt/clippy packages and KF6 CMake target names |
| 2026-12-25 | Development packages + signed repo | `mzansi-release 0.1.0`, `mzansi-theme 0.1.0`; `InRelease` signed with non-production key |
| 2026-12-25 | Initial rootfs build (`build-01`) | debootstrap + 919 package install + 1008 packages succeeded; hook failed on host-vs-chroot path (fixed) |
| 2026-12-25/26 | ISO iterations and QEMU debugging | Fixed EFI El Torito FAT image, GRUB module path, casper `BUILD_SYSTEM` quoting, Plymouth alternatives, NetworkManager unmanaged rule, casper md5check, overlay permissions, look-and-feel/wallpaper application |
| 2026-12-25 | Final ISO build | Commit `b645b73`; ISO SHA-256 `e95fc70d…ffcd6`; 1045 packages; 1.71 GiB |
| 2026-12-25 | `verify_artifacts.py` | `ok=true`, 0 errors; El Torito BIOS + UEFI images present |
| 2026-12-25/26 | Final QEMU matrix (`vm-tests-final`) | **PASS uefi-sb (79.06 s), PASS uefi (73.27 s), PASS bios (80.44 s)**; `M1-Q1` remains open |
| 2026-12-26 | Evidence collected and docs updated | `docs/testing/evidence/m1/`; M1 test report; second Git commit for docs/evidence |
| 2026-12-26 | Interactive QEMU live-VM launcher added and launched | `Start Mzansi OS VM.cmd` / `scripts/vm/start-mzansi-vm.sh --detach`; QEMU PID persisted after launcher exit, QMP socket up, VNC `localhost:5905` reachable from Windows (RFB banner); live-only VM, no disk installation |

## 9. Next actions

1. Close **M1-Q1** by rebuilding from an empty `/home/mzansi/mzansi-build/m1` using the documented pipeline, then repeat artifact verification and the three-mode QEMU matrix. Update the G1 table above.
2. Review the G1 evidence package and authorize Milestone 2 (Mzansi desktop) and Milestone 3 (Rust system engine); do not begin M4 compatibility claims without G3 dependencies and M4 spikes.
3. Before M2 branding sign-off, validate the SDDM greeter and Plymouth splash visuals (currently untested).
4. Follow [Implementation Plan §15](../plans/IMPLEMENTATION_PLAN.md#15-immediate-next-actions) for the next milestone work packages and update this document at every state change.

## 10. Update rules

- Move a milestone to **In progress** only when actual implementation for it has started; planning does not count.
- Move a work package to **Completed** only when its definition of done in the plan is met.
- Change test state only after a test ran against a recorded commit/build/environment; include pass/fail and evidence location.
- Add blockers as soon as they are known and remove them only with evidence.
- Never mark a gate passed while a release-blocking criterion is unmet, untested or supported only by a placeholder. `M1-Q1` stays visible until closed.
