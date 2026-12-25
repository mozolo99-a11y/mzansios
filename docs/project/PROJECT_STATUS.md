# Mzansi OS Project Status

**Last updated:** 2026-12-25  
**Overall state:** Planning complete. **No implementation, bootable ISO, installer, service, desktop component or Mzansi application exists yet.**  
**Plan of record:** [Implementation Plan](../plans/IMPLEMENTATION_PLAN.md)

This document reports what is completed, in progress, blocked or not started, and what has actually been tested. It is intentionally stricter than a progress blog: nothing is "done" without evidence.

## 1. Status vocabulary

- **Work state:** Completed · In progress · Blocked · Not started
- **Test state:** Tested · Partially tested · Not tested · Not applicable
- "Environment inspected" is not a product test. "Package available in the archive" is not compatibility testing. "Built" is not "tested".

## 2. Current milestone dashboard

| Milestone | Work state | Test state | Summary / evidence |
| --- | --- | --- | --- |
| M0 — Planning | **Completed** | Not applicable | Environment inspection, implementation plan, 8 ADRs, foundation and environment docs, README, this tracker |
| M1 — Operating system foundation | **Not started** | Not tested | Builder packages not yet installed; Cargo workspace, C++/QML environment, AMD64 build pipeline and first ISO not yet created |
| First bootable development ISO (AMD64) | **Not started** | Not tested | Does not exist; must not be claimed until built and booted in QEMU |
| M2 — Mzansi desktop | **Not started** | Not tested | No Start menu, taskbar theme, Explorer, Settings hub or theme packages |
| M3 — Rust system engine | **Not started** | Not tested | No Mzansi services, D-Bus interfaces or CLI exist |
| M4 — EXE/MSI compatibility | **Not started** | Not tested | No Wine runtime management, prefix isolation, installer engine or compatibility database exists; no Windows app has been tested |
| M5 — Mzansi applications | **Not started** | Not tested | No Welcome, Software Centre, Security Centre, Hardware Manager, Update Manager or Recovery Manager exists |
| M6 — Installer and recovery | **Not started** | Not tested | No Calamares configuration, installed-system test or recovery ISO exists |
| M7 — Security and release (AMD64 1.0.0) | **Not started** | Not tested | No signed release exists; production signing not set up |
| M8 — ARM64 | **Not started** | Not tested | No ARM64 build, hardware validation or translation-layer research has been done |

## 3. Completed planning deliverables

| Item | Work state | Test state | Location / note |
| --- | --- | --- | --- |
| Repository inspection | Completed | Not applicable | `C:\MzOS\Mzansi OS` was empty; no user work was overwritten |
| Development-environment inspection | Completed | Not applicable | [Environment Assessment](ENVIRONMENT_ASSESSMENT.md); observations only |
| Implementation plan | Completed | Not applicable | [Implementation Plan](../plans/IMPLEMENTATION_PLAN.md) |
| Architecture decision records (initial) | Completed | Not applicable | [ADR index](../adr/README.md): ADR-0001…0008 |
| Ubuntu foundation baseline | Completed (planning) | Partially tested (archive availability only; compatibility **not tested**) | [Ubuntu Foundation](../foundation/UBUNTU_FOUNDATION.md) |
| Milestone tracking | Completed (initial) | Not applicable | This document |
| Git repository | Initialized (uncommitted) | Not applicable | `git init -b main` completed; no commit yet because no Git identity is configured. Working tree holds planning documents only |

"Completed (planning)" for the foundation means a documented candidate baseline, not a validated operating system. Gate G1 must still validate it.

## 4. Environment readiness checklist

| Item | State | Detail | Needed for |
| --- | --- | --- | --- |
| Windows host + Git | Ready | Windows 11 Pro, Git 2.52, ~556 GiB free on `C:` | Editing, source control |
| WSL2 Ubuntu 26.04 | Available | Kernel 6.18.58.1-microsoft-standard-WSL2, 4 vCPU, ~5.7 GiB RAM, ext4 space available | Builder |
| `/dev/kvm` access | Observed, not validated | Character device present and readable/writable; KVM acceleration not yet exercised | QEMU tests |
| apt package indexes in WSL | Refreshed | `apt-get update` ran on 2026-12-25 | Package baseline only |
| WSL build dependencies | **Missing / not installed** | No Rust, CMake, image tools or QEMU installed in WSL yet | M1.1–M1.2 |
| Rust + Cargo in WSL (pinned 1.93.1) | **Not started** | Windows Rust 1.98.1 exists but is not the build reference | M1.1 |
| C++/Qt/KF6/QML dev environment | **Not started** | Qt 6.10.2/KF6 6.24 packages available in archive; not installed or smoke-tested | M1.1 |
| Docker daemon | **Blocked (optional)** | CLI 29.6.2 installed; daemon pipe unavailable during inspection | Optional containerised builder |
| QEMU/OVMF | **Not started** | Packages available; not installed | M1.6 |
| Calamares live test environment | **Not started** | Package available; not installed or configured | M6 |
| Physical AMD64 test hardware | Not started | Only the development host identified so far; USB test device needed | M7 |
| ARM64 build/test hardware | **Not started / unavailable** | No ARM64 device or native runner identified | M8 |

## 5. Blockers, gaps and open decisions

| Item | Type | State | Effect / next step |
| --- | --- | --- | --- |
| Docker daemon not running | Optional tooling blocker | Blocked | Does not block M1: WSL2-native builder is the initial path. Revisit when Docker Desktop/daemon is available |
| WSL memory (~5.7 GiB) | Environment constraint | Known | May need `.wslconfig` increase before parallel image builds + QEMU; measure first |
| Production signing keys | Process gap | Not started | Required before G7; use clearly non-production test keys for M1–M6 |
| Project source license and trademark review | Open decision (D10) | Not started | Must be resolved before public distribution, at latest G7 |
| Flatpak remote policy | Open decision (D6) | Not started | Needed before Software Centre catalogue work in M5 |
| Explorer implementation approach | Open decision (D2) | Not started | Resolved by M2 spike |
| ISO assembler (`live-build` vs fallback) | Open decision (D1) | Not started | Resolved by M1 spike/G1 |
| Authenticode/catalog-MSI verification approach | Open decision (D3) | Not started | Resolved by M4 spike |
| Backup engine and key handling | Open decision (D5) | Not started | Resolved by M5 |
| Real reference Windows applications | Test resource gap | Not started | Need legally obtained reference apps for G4/G7; none tested yet |
| Licensed Windows evaluation / dual-boot hardware | Test resource gap | Not started | Needed for M6 alongside-Windows validation if that feature is offered |
| ARM64 hardware and native builder | Resource gap | Blocked for M8 | Needed before any ARM64 release claim |

## 6. Compatibility and security claim status

| Claim | State | Truth |
| --- | --- | --- |
| "Mzansi OS is bootable" | **Not tested / false today** | No ISO exists |
| "Mzansi OS can install Windows EXE/MSI apps" | **Not tested / false today** | No engine or GUI exists; zero applications tested |
| "Compatibility database populated" | **Not started** | No entries; no application is rated |
| "Secure Boot / LUKS2 / AppArmor / UFW integrated" | **Not started** | Design only; no Mzansi image enforces these yet |
| "Antivirus included" | **False / not planned as a claim** | No scanning engine integrated or tested; must not be claimed |
| "ARM64 supported" | **Not started** | No ARM64 artifact or validated device |
| "1.0.0 released" | **Not started** | No release exists; release requires gates G1–G7 |

## 7. Evidence log

| Date | Activity | Result / evidence |
| --- | --- | --- |
| 2026-12-25 | Repository inspection | `C:\MzOS\Mzansi OS` contained no files |
| 2026-12-25 | Windows host probe | Windows 11 Pro 10.0.22631, i5-4670, ~11.9 GiB RAM, Git 2.52, Windows Rust 1.98.1, Docker CLI 29.6.2; Docker daemon unavailable; no native QEMU/CMake |
| 2026-12-25 | WSL2 probe | Ubuntu 26.04 LTS, kernel 6.18.58.1-microsoft-standard-WSL2, 4 vCPU, 5.7 GiB RAM, `/dev/kvm` present/rw, `kvm` module present, WSL user `root` with systemd user-session warning |
| 2026-12-25 | WSL `apt-get update` + `apt-cache` probe | Candidate versions recorded in [Environment Assessment](ENVIRONMENT_ASSESSMENT.md) and [Ubuntu Foundation](../foundation/UBUNTU_FOUNDATION.md); no compatibility tests performed |
| 2026-12-25 | Planning documents authored | README, implementation plan, environment/foundation docs, ADR-0001…0008, this status document |
| 2026-12-25 | Git repository initialized | `git init -b main` at the repository root; planning files are untracked/uncommitted (no Git identity configured). No product code build or test has been run |

No Mzansi OS build, unit test, integration test, ISO boot, installer run, security test or performance benchmark has been executed yet.

## 8. Next actions

1. Follow [section 15 of the implementation plan](../plans/IMPLEMENTATION_PLAN.md#15-immediate-next-actions).
2. First unblocked technical work is M1.1–M1.2: install and verify the WSL2 builder dependencies, create the Cargo workspace and C++/QML toolchain smoke tests, and confirm KVM/QEMU behaviour.
3. Update this document at every state change and gate review; add evidence paths and dates.

## 9. Update rules

- Move a milestone to **In progress** only when actual implementation for it has started; planning for it does not count.
- Move a work package to **Completed** only when its definition of done in section 2.4 of the plan is met.
- Change test state only after a test ran against a recorded commit/build/environment; include pass/fail and evidence location.
- Add blockers as soon as they are known and remove them only with evidence.
- Never mark a gate passed while a release-blocking criterion is unmet, untested or supported only by a placeholder.
