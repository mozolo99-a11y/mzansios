# Mzansi OS Project Status

**Last updated:** 2026-12-26  
**Overall state:** **M1 is QEMU-verified; M2 is in progress with two slices implemented and verified in QEMU (Mzansi Start/taskbar, Mzansi Settings hub).** This is **not production ready**: M2 is incomplete (Mzansi Explorer and shell polish remain), M3–M8 are not started, and no physical Intel/AMD hardware or ARM64 target has been validated.  
**Plan of record:** [Implementation Plan](../plans/IMPLEMENTATION_PLAN.md)  
**Latest evidence:** [M2 Desktop-Foundation Test Report](../testing/M2_TEST_REPORT.md) · [M2 evidence](../testing/evidence/m2/) · [M1 Test Report](../testing/M1_TEST_REPORT.md) · [M1 evidence](../testing/evidence/m1/)

This document reports what is completed, in progress, blocked or not started, and what has actually been tested. It is evidence-driven.

## 1. Status vocabulary

- **Work state:** Completed · In progress · Blocked · Not started
- **Test state:** Tested · Partially tested · Not tested · Not applicable
- A build is not a test. QEMU validation is not physical-hardware validation. A development image is not a release. A single polished application is not a production-ready operating system.

## 2. Current milestone dashboard

| Milestone | Work state | Test state | Evidence / notes |
| --- | --- | --- | --- |
| M0 — Planning | **Completed** | Not applicable | Plan, ADRs, environment/foundation docs |
| M1 — Operating system foundation | **Completed** (implementation) | **Partially tested** — QEMU boot matrix PASS; qualification `M1-Q1` (clean-from-empty rebuild rerun) still open; physical USB, Plymouth splash visual and SDDM greeter visual not tested | [M1 Test Report](../testing/M1_TEST_REPORT.md) |
| M2 — Mzansi desktop | **In progress** — Start/taskbar and Settings hub slices complete | **Partially tested** — Mzansi Start, panel button, custom taskbar, shortcuts and wallpaper verified; Mzansi Settings hub verified opening real KDE KCMs (Display, Network) in QEMU; Explorer and further shell polish remain | [M2 Test Report](../testing/M2_TEST_REPORT.md), [ADR-0009](../adr/0009-mzansi-start-menu.md), [ADR-0010](../adr/0010-mzansi-settings-hub.md) |
| M3 — Rust system engine | **Not started** | Not tested | Only the M1 `mzansi-core` foundation crate exists; no service, D-Bus interface or CLI |
| M4 — EXE/MSI compatibility | **Not started** | Not tested | No Wine runtime management, prefix isolation, installer engine, compatibility database or tested Windows application |
| M5 — Mzansi applications | **Not started** | Not tested | Mzansi Start exists from M2; Welcome, Software Centre, Security Centre, Hardware Manager, Update Manager and Recovery Manager do not |
| M6 — Installer and recovery | **Not started** | Not tested | No Calamares configuration; the ISO is live-only; no installed-system or recovery tests |
| M7 — Security and release (AMD64 1.0.0) | **Not started** | Not tested | No signed release, production signing, full security audit, physical-hardware/USB validation or performance release benchmarks |
| M8 — ARM64 | **Not started** | Not tested | No ARM64 build, hardware validation or translation-layer research |

### Gate G1 status (unchanged since M1)

| G1 element | Status |
| --- | --- |
| Toolchain bootstrap, Rust/Qt/QML checks | PASS |
| Pinned snapshot + signed local repo + BIOS/UEFI hybrid ISO | PASS |
| QEMU UEFI Secure Boot, UEFI and BIOS boot to Plasma Wayland + live checks | PASS (re-verified on the M2 Settings ISO) |
| Manifest/SBOM/checksums/artifact consistency | PASS (`verify_artifacts.py` ok=true) |
| **Clean-from-empty end-to-end rebuild of final scripts** | **OPEN — `M1-Q1`** |
| Physical USB/hardware, Plymouth splash visual, SDDM greeter visual | Not tested |

`M1-Q1` exists because the initial clean `debootstrap` + package install run completed but failed at a hook path bug; later builds used `--reuse-rootfs` (including install/reinstall of packages added since). A single clean-from-empty run of the final scripts is still required before G1 is unqualified.

## 3. Latest development artifact

| Artifact | Value |
| --- | --- |
| ISO filename | `Mzansi-OS-0.1.0-dev.20261226-amd64.iso` |
| ISO size | 1,842,579,456 bytes (1.72 GiB) |
| ISO SHA-256 | `202d13d9945c575d9c58617739b7982be00e214a533c937ddf20ad59e3a34b6c` |
| Source commit | `1a50b84edba6c288e11c824f775cf78f408747ef` |
| Build date (UTC) | 2026-12-26T10:08:45Z |
| Installed packages | 1065 (`mzansi-release`, `mzansi-theme`, `mzansi-start`, `mzansi-settings` built by Mzansi; `bluedevil`, `print-manager`, `kde-config-screenlocker` added for KCM coverage) |
| SBOM | 1066 entries (ISO + 1065 packages), SPDX-2.3 JSON seed; license fields `NOASSERTION` pending M7 audit |
| Signing | Non-production development key `5496BACC…8ABA8EA9` only; **not a release artifact** |
| QEMU matrix | PASS: UEFI Secure Boot 79.12 s, UEFI 110.51 s, BIOS 70.66 s (KVM, 3 GiB, 2 vCPU) |
| Interactive Mzansi Start test | PASS in 195.17 s on rerun: taskbar button → menu (4 pins incl. Mzansi Settings) → search "dolphin" → Enter → Dolphin running. A first attempt on the same ISO failed at the panel-click step; source was hardened afterwards (activation-race fix, to be re-verified in the next ISO) |
| Interactive Mzansi Settings test | PASS in 394.61 s: hub → Display Configuration card → `systemsettings kcm_kscreen`; search `wifi` + Enter → Network page → card → `systemsettings kcm_networkmanagement`; `--page about` deep link; no QML errors |

The previous M2 Start ISO (`…20261226-amd64.iso`, SHA-256 `c4a7c8ba…c512`) and M1 ISO (`…20261225-amd64.iso`, SHA-256 `e95fc70d…ffcd6`) are superseded by this development image.

Artifacts are at `/home/mzansi/mzansi-build/m1/out/` on the builder and copied to the ignored `out/` directory of the working copy. Tracked evidence is under [`docs/testing/evidence/m1/`](../testing/evidence/m1/) and [`docs/testing/evidence/m2/`](../testing/evidence/m2/).

## 4. Milestone 1 deliverables (complete, subject to `M1-Q1`)

| Item | State | Evidence |
| --- | --- | --- |
| Git repository and initial commits | Completed | `b645b73`, `6483c25` (M1); later commits for M2/VM launcher |
| Rust workspace + `mzansi-core` crate | Completed / Tested | `cargo fmt`, Clippy `-D warnings`, 6 tests, Rust 1.93.1 |
| C++/Qt 6/KF6/QML toolchain smoke project | Completed / Tested | offscreen QML test passes |
| Builder bootstrap + environment check | Completed / Tested | Ubuntu 26.04 WSL2 builder; KVM used for all QEMU tests |
| Pinned Ubuntu snapshot + signed local dev repo | Completed / Tested | snapshot `20261224T000000Z`; repo consumed by chroot APT |
| Direct AMD64 image builder | Completed / Partially tested | `build_image.py`; clean-from-empty rerun open (`M1-Q1`) |
| Boot mode coverage | Completed / Tested in QEMU | UEFI Secure Boot, UEFI, BIOS; guest `secure_boot=1` |
| Original Mzansi branding + live integration | Completed / Partially tested | wallpapers, mark, palette, panel, SDDM/Plymouth/GRUB assets; SDDM greeter and Plymouth splash visuals not captured |
| Artifact verifier + evidence collector | Completed / Tested | `verify_artifacts.py` ok; 9 Python unit tests |
| Live-VM launcher | Completed / Tested | `Start Mzansi OS VM.cmd`, `Stop Mzansi OS VM.cmd`, `scripts/vm/start-mzansi-vm.sh`; WSL launch persisted and booted to selftest PASS; VNC `localhost:5905` reachable from Windows (RFB banner); Windows launcher verified to start the VM |

## 5. Milestone 2 progress

| Deliverable | State | Test state | Notes |
| --- | --- | --- | --- |
| Mzansi Start application (C++/Qt 6/QML, layer-shell, search, pinned/recent, app launch, power actions) | Completed for first slice | Tested in QEMU + unit tests | `desktop/mzansi-start`, package `mzansi-start 0.1.0`; interactive panel-click/search/launch test PASS. Session power buttons not clicked end-to-end |
| Minimal Plasma applet `org.mzansi.start` | Completed | Tested in QEMU | `Plasma5Support.DataSource` executable engine; panel click launches menu |
| Custom default taskbar layout | Completed (workaround) | Tested in QEMU | Mzansi Start button, pager, labelled Task Manager (Dolphin/Konsole/Mzansi Settings pinned), tray, clock, Show Desktop; applied via `defaultPanel` template override in live hook — must become versioned packaging before production |
| Desktop shortcuts | Completed | Observed in QEMU screenshots | `/etc/skel/Desktop`: Dolphin, Konsole, Mzansi Settings, Mzansi Start, System Settings |
| Wallpaper/icon polish | Completed for first slice | Tested in QEMU | wordmark moved top-right; original embedded PNG toolbar icons; Start header/footer polished |
| Mzansi Settings hub (`desktop/mzansi-settings`, package `mzansi-settings 0.1.0`) | Completed for M2 scope | Tested in QEMU + unit tests | 16 pages / 39 real KDE KCMs covering the M2 coverage matrix; honest "Not installed" detection; search; live About page; Privacy PREVIEW page (M3 backend pending); deep links; ADR-0010 |
| Settings rows deferred to later milestones | Not started (by design) | Not tested | Security (M3/M5), Storage (M5), Applications/Wine permissions (M4/M5), Updates (M3/M5) are deliberately absent from the hub until real backends exist; they are not faked |
| Mzansi Explorer | In progress | Not verified | Dedicated KIO/Solid/Baloo + Ark QML app under construction (spike code, unit tests and ADR pending); must cover home/desktop/documents/downloads/pictures/music/videos, external/network locations, search, properties, archives, file associations, permission errors |
| Notification centre, quick settings, virtual-desktop/tray customisation | Not started beyond default Plasma components | Not tested | M2 acceptance matrix pending |
| Lock-screen action, file/settings search, jump lists, drag-to-pin, broader theme/icons | Not started | Not tested | Start menu limits listed in `docs/user/MZANSI_START.md` |
| Start launch reliability | Hardened after this ISO | Not yet re-verified | One intermittent panel-click failure on this ISO; auto-close now only starts after the first activation since shown; startup info line added; re-test on next ISO |
| SDDM greeter and Plymouth splash visual verification | Not started | Not tested | Autologin hides the greeter; no splash capture |

## 6. Environment readiness checklist

| Item | State | Detail |
| --- | --- | --- |
| Windows host + Git | Ready | Windows 11 Pro, Git 2.52 |
| WSL2 Ubuntu 26.04 builder | Ready | `/home/mzansi/mzansi-build` on ext4; non-root `mzansi`; build/packaging tools installed |
| `/dev/kvm` | Validated | QEMU KVM boots in all modes |
| Rust 1.93.1 + rustfmt/clippy | Ready and tested | Archive toolchain |
| C++/Qt 6.10.2/KF6/QML + LayerShellQt dev | Ready and tested | `mzansi-start` builds/tests; `liblayershellqtinterface-dev` added |
| QEMU/OVMF/GRUB/shim/xorriso + `qemu-system-gui` | Ready and used | QEMU 10.2.1, OVMF 2025.11 |
| Docker daemon | Blocked (optional) | Still unavailable; not needed so far |
| Physical AMD64 hardware / USB test device | Not started | Required for M7 physical/USB validation |
| ARM64 build/test hardware | Not started / unavailable | Required for M8; no ARM64 claims |

## 7. Blockers, open items and decisions

| Item | Type | State | Effect / next step |
| --- | --- | --- | --- |
| `M1-Q1` clean-from-empty rebuild rerun | Gate qualification | Open | Run the pipeline from an empty `/home/mzansi/mzansi-build/m1`, repeat artifact verification + QEMU matrix, then update G1 |
| M2 remaining scope | Milestone work | In progress | Mzansi Explorer (spike/ADR + implementation + evidence), notification centre/quick settings acceptance matrix, lock action, file/settings search, jump lists, drag-to-pin, SDDM/Plymouth visuals; do not mark M2 complete without the G2 matrix |
| Session power buttons end-to-end test | Test gap | Not tested | Click Log Out/Restart/Shut Down in a disposable VM; currently implemented via `org.kde.Shutdown` |
| SDDM greeter / Plymouth splash visual checks | Test gap | Not tested | Capture greeter with autologin disabled and a boot-splash screenshot |
| Panel layout delivered by template override | Packaging debt | Open | Replace image-hook override with versioned package/hook that survives `plasma-desktop-data` upgrades and retest on Plasma updates |
| Reference Windows apps / licensed dual-boot test media | Test resource gap | Not started | Required for G4/G7 and M6 dual-boot validation |
| Production signing / key ceremony | Process gap | Not started | Required before G7 |
| Project source license (D10) | Open decision | Not started | Resolve before public distribution |
| Docker daemon | Optional tooling | Blocked | Not required so far |
| ARM64 hardware/native runner | Resource gap | Blocked for M8 | Required before any ARM64 claim |

## 8. Claims status

| Claim | State | Truth |
| --- | --- | --- |
| "Mzansi OS dev ISO boots in QEMU" | **Tested** | UEFI Secure Boot, UEFI, BIOS PASS on KVM for the latest image. Physical hardware/USB not tested |
| "Desktop has a custom Start menu and taskbar" | **Tested in QEMU** | Mzansi Start opens from the panel button (one intermittent failure seen before a passing rerun; race hardened for the next build); search + Enter launches Dolphin; custom taskbar visible. Further polish/M2 scope remains |
| "Mzansi Settings hub covers the M2 settings rows" | **Tested in QEMU** | Display and Network KCM launches, settings search and About deep link verified interactively; all 14 probed KCM backends installed; 39 of 39 modules available. Privacy is a labelled preview; Security/Storage/Wine/Updates pages are deferred to M3–M5 |
| "Desktop is production-polished" | **Not yet** | Start and Settings slices only; Explorer, search providers, lock action, notification/quick-settings matrix, SDDM/Plymouth visuals untested |
| "Rust system engine exists" | **Foundation only** | `mzansi-core` types/errors crate only; no services/D-Bus/polkit yet |
| "Windows EXE/MSI installation works" | **Not started / false today** | No engine; zero applications tested; no compatibility entries |
| "Antivirus included" | **False / not claimed** | No scanning engine integrated or tested |
| "Production ready for Intel/AMD" | **Not yet** | M3–M7 incomplete; no physical-hardware, USB, reproducibility or release audit |
| "ARM64 supported" | **Not started** | No ARM64 build, hardware validation or translation-layer research |
| "1.0.0 released" | **Not started** | No release; production signing not set up |

## 9. Evidence log (latest entries)

| Date (UTC) | Activity | Result / evidence |
| --- | --- | --- |
| 2026-12-26 | M1 evidence committed | `6483c25`; M1 test report and evidence |
| 2026-12-26 | Live-VM launcher implemented and exercised | WSL launch persisted, selftest PASS; Windows Start/Stop launchers verified; VNC `localhost:5905` reachable from Windows |
| 2026-12-26 | Mzansi Start + panel layout + VM launcher committed | `203625c` |
| 2026-12-26 | Interactive Start test iterations | Found/fixed: template layout not applied, PlasmaCore.DataSource → Plasma5Support, same-version package reinstall, app SIGPIPE from data-engine pipes, layer-shell margin, missing toolbar icons, taskbar blank icon, wallpaper overlap |
| 2026-12-26 | Fix commit | `ff8f575` — detached child stdio fix + M2 docs/readiness tooling |
| 2026-12-26 | Final M2 ISO build | `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `c4a7c8ba…c512`, 1046 packages, 350.4 s |
| 2026-12-26 | `verify_artifacts.py` (builder + copied `out/`) | ok=true, 0 errors |
| 2026-12-26 | Final QEMU boot matrix | PASS uefi-sb 67.33 s, uefi 80.64 s, bios 99.21 s |
| 2026-12-26 | Interactive Start test | PASS 202.1 s — panel button opens Start; search + Enter launches Dolphin |
| 2026-12-26 | M2 evidence + docs collected | `docs/testing/evidence/m2/`, `docs/testing/M2_TEST_REPORT.md` |
| 2026-12-26 | Mzansi Settings hub code committed | `1a50b84` — `desktop/mzansi-settings`, `packaging/mzansi-settings`, KCM packages, Start pins/shortcut/taskbar layout, ADR-0010, user doc |
| 2026-12-26 | Settings ISO build | `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `202d13d9…34b6c`, 1065 packages, 527.0 s |
| 2026-12-26 | `verify_artifacts.py` (builder) | ok=true, 0 errors |
| 2026-12-26 | QEMU boot matrix on Settings ISO | PASS uefi-sb 79.12 s, uefi 110.51 s, bios 70.66 s |
| 2026-12-26 | Interactive Settings hub test | PASS 394.61 s — Display card → `kcm_kscreen`; search `wifi` + Enter + card → `kcm_networkmanagement`; About deep link; no QML errors |
| 2026-12-26 | Interactive Start regression | First attempt FAIL (panel click, intermittent), rerun PASS 195.17 s; source hardened afterwards (activation race) |
| 2026-12-26 | Settings evidence + docs collected | `docs/testing/evidence/m2/settings-hub/`, updated `M2_TEST_REPORT.md`, ADR-0010, `MZANSI_SETTINGS.md` |

## 10. Next actions

1. Close `M1-Q1` (clean-from-empty rebuild) before treating the foundation gate as unqualified.
2. Continue M2: complete Mzansi Explorer (spike tests → ADR → implementation → live-ISO evidence), then the shell gaps (notification centre/quick settings acceptance matrix, lock action, settings search, jump lists, drag-to-pin, theme/icon coverage), re-test Start after the activation-race fix, and test session power actions and SDDM/Plymouth visuals.
3. Move the panel layout from the image-hook template override into a versioned package/integration path.
4. Start M3 (Rust services, D-Bus/polkit, hardware/security/package services) only with tests and failure-isolation evidence; then M4 (EXE/MSI) remains the highest-risk core milestone.
5. ARM64 (M8) requires separate builders, firmware/device profiles and physical hardware validation; no ARM64 support is claimed now.
6. Update this document and the test reports at every state change or gate review.

## 11. Update rules

- Move a work package to **Completed** only when its definition of done in the plan is met.
- Change test state only after a test ran against a recorded commit/build/environment; include pass/fail and evidence location.
- Never mark a gate passed while a release-blocking criterion is unmet, untested or supported only by a placeholder.
- Never describe the OS as production ready while M2–M7 are incomplete or M1-Q1 remains open.
