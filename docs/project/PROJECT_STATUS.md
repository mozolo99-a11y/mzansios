# Mzansi OS Project Status

**Last updated:** 2026-12-27  
**Overall state:** M1 foundation is QEMU-verified; the M2 desktop slices (Mzansi Start/taskbar, Settings hub, Explorer, App Installer GUI), M3 Rust system engine, M4 EXE/MSI engine, M5.1 recovery service + Recovery Manager and M6 Calamares installer are implemented. A real Calamares whole-disk EXT4 install boots under UEFI Secure Boot into the installed SDDM Mzansi login and Plasma Wayland desktop (verified on ISO `f90bbee6…`, and previously on `2c2105e2…`/`d3b9f6eb…`). **This is still a development image, not production ready:** G4, G5, G6 and G7 are NOT met, `M1-Q1` (clean-from-empty rebuild) is open, M5.2–M5.7 are not started, M7 has only begun (initial security audit; no release candidate/signing), M8 has only cross-compile/emulation mechanics (no ARM64 rootfs/ISO/hardware; G8 not met), and no physical Intel/AMD hardware or ARM64 target has been validated.  
**Plan of record:** [Implementation Plan](../plans/IMPLEMENTATION_PLAN.md)  
**Latest evidence:** [M6 Test Report](../testing/M6_TEST_REPORT.md) · [M7.1 Security Audit](../testing/M7_SECURITY_AUDIT.md) · [M8 ARM64 Report](../testing/M8_TEST_REPORT.md) · [M5 Test Report](../testing/M5_TEST_REPORT.md) · [M4 Test Report](../testing/M4_TEST_REPORT.md) · [M3 Test Report](../testing/M3_TEST_REPORT.md) · [M2 Test Report](../testing/M2_TEST_REPORT.md) · [M1 Test Report](../testing/M1_TEST_REPORT.md) · `docs/testing/evidence/`

This document reports what is completed, in progress, blocked or not started, and what has actually been tested. It is evidence-driven.

## 1. Status vocabulary

- **Work state:** Completed · In progress · Blocked · Not started
- **Test state:** Tested · Partially tested · Not tested · Not applicable
- A build is not a test. QEMU validation is not physical-hardware validation. A development image is not a release. A single polished application is not a production-ready operating system. Fixture-based tests are not third-party compatibility evidence.

## 2. Current milestone dashboard

| Milestone | Work state | Test state | Evidence / notes |
| --- | --- | --- | --- |
| M0 — Planning | **Completed** | Not applicable | Plan, ADRs, environment/foundation docs |
| M1 — Operating system foundation | **Completed** (implementation) | **Partially tested** — QEMU boot matrix PASS (UEFI Secure Boot 75.77 s, UEFI 71.21 s, BIOS 78.26 s on ISO `2433f4d1…`); qualification `M1-Q1` (clean-from-empty rebuild rerun) open; physical USB/hardware and Plymouth splash visuals not captured | [M1 Test Report](../testing/M1_TEST_REPORT.md) |
| M2 — Mzansi desktop | **In progress** — Start/taskbar, Settings hub, Explorer, App Installer GUI slices implemented | **Tested in QEMU** on earlier ISOs (Start, taskbar button, Settings KCM launches, Explorer, default associations, App Installer offscreen render); installed-system boot verified desktop + **Mzansi Start** opening; remaining shell polish/accessibility still open | [M2 Test Report](../testing/M2_TEST_REPORT.md), [ADR-0009](../adr/0009-mzansi-start-menu.md), [ADR-0010](../adr/0010-mzansi-settings-hub.md) |
| M3 — Rust system engine | **Completed for initial scope** — `mzansi-core/ipc/hwd/secd/pkgd/cli`, D-Bus/polkit/systemd/AppArmor | **Partially tested** — M3 report on ISO `33802712…` PASS for executed checks; services verified live across later ISOs; final combined services + Explorer rerun on the latest ISO is pending | [M3 Test Report](../testing/M3_TEST_REPORT.md) |
| M4 — EXE/MSI compatibility | **In progress** — engine, Wine runtime, MIME handler, per-user `mzansi-appd`, `mzansi-launch`/`mzansi-apps`, App Installer GUI | **Live engine PASS 58/58** on ISO `2433f4d1…` with in-project NSIS EXE and WiX MSI fixtures. **G4 NOT met:** no licensed third-party EXE/MSI apps, no interactive GUI wizard click-through evidence, no Authenticode/catalog verification, compatibility DB intentionally empty (`untested`), PE icon/associations/lifecycle/sandbox child profile pending | [M4 Test Report](../testing/M4_TEST_REPORT.md), `docs/developer/M4_APPS.md` |
| M5 — Mzansi applications | **In progress** — M5.1 Recovery Manager + `mzansi-recd` implemented; M5.4 Hardware Manager source compiled/offscreen only (not in ISO); M5.2 Software Centre, M5.3 Security Centre, M5.5 Update Manager, M5.6 Welcome, M5.7 Settings/accessibility not started | **M5.1 PASS 40/40** live on ISO `e43b5cd5…` and re-verified **PASS 40/40** (716.92 s) on M7.1 build `f90bbee6…` after `mzansi-recd` confinement tightening; host real Btrfs snapshot/prune and restic round-trip PASS. **G5 NOT met** | [M5 Test Report](../testing/M5_TEST_REPORT.md), `docs/developer/M5_RECOVERY.md` |
| M6 — Installer and recovery | **In progress** — M6.1 Calamares package/branding/config; M6.2 real whole-disk EXT4/UEFI install + installed-system boot | **M6.1 prototype PASS 9/9** on `e43b5cd5…`; **M6.2 actual install + installed boot PASS** on `d3b9f6eb…`, re-verified with installed-system fixes on `2c2105e2…` (SDDM Mzansi theme, transparent logo, `sudo`, 0 failed units) and again on the M7.1 build `f90bbee6…` (SDDM theme, desktop, 0 failed units, all 7 units active). **G6 NOT met:** Btrfs/LUKS2/BIOS/manual/alongside layouts, recovery ISO, boot repair, rollback and recovery USB not implemented/validated | [M6 Test Report](../testing/M6_TEST_REPORT.md), [M6 execution notes](../plans/M6_EXECUTION_NOTES.md) |
| M7 — Security and release (AMD64 1.0.0) | **In progress (M7.1 partial; M7.3 entry script)** — A-1 grant fix and H-2 recd confinement tightening built into `f90bbee6…` and M5.1 re-verified PASS 40/40; CI entry script added; production signing, compliance, RC and release not done | **Not tested for release** — **G7 NOT met**; open High H-1 (`mzansi-pkgd` confinement), H-2 residual Medium, M-1 non-interactive polkit, M-3 no CVE scan, M-4 license gaps, no production keys/ceremony, no physical hardware/USB validation, no RC | [M7.1 Security Audit](../testing/M7_SECURITY_AUDIT.md), [M7 execution notes](../plans/M7_EXECUTION_NOTES.md), `docs/testing/evidence/m7/` |
| M8 — ARM64 | **In progress (mechanics only)** — cross-tools, qemu-user/system, AAVMF and rustup aarch64 target; Rust engine cross-builds for aarch64 and workspace tests pass under qemu-user (101 passed / 0 failed / 1 ignored); ARM64 Ubuntu 26.04 rootfs bootstrapped with debootstrap + qemu-user; first six `mzansi-engine` arm64 debs + `mzansi-theme` built inside the ARM64 chroot | **Not tested for release** — **G8 NOT met** (G7 unmet prerequisite); no ARM64 ISO, booted ARM64 system, desktop apps, installer, recovery, signed ARM64 repo, physical hardware or release artifacts | [M8 ARM64 Report](../testing/M8_TEST_REPORT.md), [M8 execution notes](../plans/M8_EXECUTION_NOTES.md), `docs/testing/evidence/m8/` |

### Gate status summary

- **G1:** foundation elements PASS except `M1-Q1` (clean-from-empty end-to-end rebuild still open) and physical USB/Plymouth visual checks. `M1-Q1` exists because the initial clean `debootstrap` + package install run failed at a hook path bug; all later builds reused the rootfs (`--reuse-rootfs`).
- **G4: NOT met** (see M4 report section 3).
- **G5: NOT met** (only M5.1 recovery slice delivered; see M5 report section 4).
- **G6: NOT met** — only the first whole-disk EXT4 + UEFI Secure Boot path is validated; see M6 report.
- **G7: NOT met** — M7 has started with an initial security audit only; two High residual findings remain open, no vulnerability scan, no production signing/key ceremony, no release candidate, no physical hardware/USB validation. **G8:** not started.

## 3. Latest development artifact

| Artifact | Value |
| --- | --- |
| ISO filename | `Mzansi-OS-0.1.0-dev.20261227-amd64.iso` |
| ISO SHA-256 | `f90bbee69aa73e5ac5789174c32128ca7912f77bba2263c8cf3db02c3dbe78d3` |
| ISO size | 2,357,805,056 bytes (2.20 GiB) |
| Source commit | `638f142437eaf352fcf4c116699ac4b33b33599a` |
| Installed packages | 1,189 |
| Signing | Non-production development key `5496BACC…8ABA8EA9` only; **not a release artifact** |
| Build method | `run-m1-pipeline.sh --reuse-rootfs --install-packages` (rebuilt all Mzansi packages, installed/reinstalled into existing rootfs, rebuilt squashfs and hybrid BIOS/UEFI ISO) |
| Artifact verification | `verify_artifacts.py` exit 0 (`docs/testing/evidence/m5/recheck-f90bbee6/verify-artifacts.json`); checksums/build-info/manifest/SBOM under `/home/mzansi/mzansi-build/m1/out` |
| Verification on this build | M6.2 install + installed boot PASS (`docs/testing/evidence/m6/install-f90bbee6/`, SDDM Mzansi theme, Plasma desktop, 0 failed units, 7 units active); M5.1 live recovery PASS 40/40 (716.92 s, `docs/testing/evidence/m5/recheck-f90bbee6/`); `sudo id` verified on preceding build `2c2105e2…` |
| Source HEAD after this ISO | `04d1661` (adds M7.3 `scripts/ci/run-checks.sh`) and documentation/evidence updates; next ISO rebuild pending |

This ISO supersedes `d3b9f6eb…` (first successful M6.2 install/boot, commit `7bbd5ba`), `5762c2cb…` (commit `9e0e38b`), `f6c375bc…` (commit `7bbd5ba`), `1c37723d…` (commit `9dc66f8`), `e43b5cd5…` (M5.1 PASS / M6.1 prototype), `2433f4d1…` (M4 engine PASS), `33802712…` (M3), and the M1/M2 ISOs.

## 4. Branding: default wallpaper and official logo

- **Default wallpaper:** the project owner's "Proudly South African" artwork (`branding/wallpapers/mzansi-proudly-sa.png`) is rendered to 1920x1080 for Plasma, SDDM, GRUB, Plymouth and Calamares (commit `9dc66f8`). Confirmed visible in the live Calamares session, on the installed Plasma desktop and in installed Mzansi Start.
- **Official logo:** the transparent-background Mzansi flag-`M` emblem supplied by the project owner is `branding/logos/mzansi-logo-source.png` (518x297) with `mzansi-logo.png`, `mzansi-logo-square.png` (512x512 transparent canvas) and `mzansi-emblem-square.png` derived from it. It is used for:
  - `/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png` and `/usr/share/pixmaps/mzansi-logo.png` (transparent 256x256; the legacy `mzansi-mark.svg` is no longer installed into the icon theme);
  - `/usr/share/mzansi/branding/mzansi-logo.png` and `mzansi-logo-square.png`;
  - the SDDM login card (`mzansi-theme` `Main.qml`) and Calamares slideshow (`show.qml`), plus Calamares sidebar `productLogo`;
  - Start menu, Settings, Explorer, App Installer and Recovery window/header icons.
- Earlier wallpaper-extracted crops (`mzansi-emblem.png`, `mzansi-lockup.png`) are retained only as historical assets and are not used by current themes.
- Verified visually on ISO `2c2105e2…` and re-verified on `f90bbee6…`: live Calamares sidebar/welcome image, installed **SDDM Mzansi login theme** (wallpaper, clock, official logo card), installed Plasma desktop with transparent official logo icons; the Mzansi Start header on the installed system was verified on `d3b9f6eb…`. The Calamares slideshow using the official logo is in the theme source for the next rebuild and was not separately captured after the change.

## 5. Milestone facts and gaps

### M1 / M2 — foundation and desktop
- Verified: hybrid BIOS/UEFI ISO, QEMU boot matrix, Plasma Wayland live session, Mzansi Start/panel button, Settings hub with real KDE KCMs, Explorer, default associations, App Installer GUI offscreen render, installed desktop + Start menu on real installed disk.
- Open: `M1-Q1` clean rebuild, Plymouth/GRUB visual captures, physical USB/hardware, full shell polish and accessibility.

### M3 — system engine
- Implemented: `mzansi-core`, `mzansi-ipc`, `mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd`, `mzansi-cli`, D-Bus/polkit/systemd/AppArmor units, signed local repo tooling.
- Verified: Rust tests/clippy/fmt, live service health/AppArmor/polkit denials/signed-repo install/remove on earlier ISOs. Final combined services + Explorer rerun on the latest ISO is pending.

### M4 — EXE/MSI engine (G4 not met)
- Implemented: bounded EXE/MSI inspection, compatibility DB (empty; everything `untested`), SQLite registry, per-app isolated Wine prefix + home, Bubblewrap + transient user scope install/launch, cancel/timeout/uninstall, folder grants, network/desktop toggles, `.lnk` discovery, `mzansi-launch`, `mzansi-apps`, App Installer GUI + MIME handler, Wine runtime package.
- Verified live 58/58 with in-project NSIS EXE and WiX MSI fixtures on `2433f4d1…`.
- G4 gaps: real licensed third-party EXE/MSI apps, interactive double-click GUI wizard click-through, Start-menu launch click-through, Authenticode/catalog verification, PE icon extraction, automatic associations, repair/backup/update lifecycle, AppArmor sandbox child profile.

### M5 — applications (G5 not met)
- M5.1 delivered: `mzansi-recd`, `mzansi-recovery` CLI, Recovery Manager GUI; restic backups with passphrase only in child env; real Btrfs snapshot/prune + restic round trip verified on host; live 40/40 PASS on `e43b5cd5…` (AppArmor-confined recd, non-root polkit denials, diagnostics bundle, non-Btrfs refusal, backup/restore, wrong passphrase, history).
- M5.1 caveat: live root is an overlay (non-Btrfs), so snapshot/rollback on an installed Btrfs system and the recovery environment remain M6 work; `mzansi-recd` boot-repair/recovery-USB hooks stay fail-closed.
- M5.4 Hardware Manager: Qt/QML source + packaging compile and offscreen-render cleanly, deliberately not in the ISO seed (not delivered).
- Not started: Software Centre, Security Centre, Update Manager, Welcome, full Settings/KCM/accessibility, interactive polkit authorization.

### M6 — installer and recovery (G6 not met)
- M6.1: Calamares 3.3.14 from pinned snapshot, original `mzansi` branding/config, offline squashfs unpack, EXT4/Btrfs/LUKS2 options exposed, GRUB UEFI/BIOS, post-install service enablement; prototype PASS 9/9 on `e43b5cd5…`.
- M6.2: real QMP-driven install to a 16 GiB virtio disk under UEFI Secure Boot: Erase disk → 300 MiB FAT32 ESP + 15.71 GiB ext4, user `Mzansi User / mzansi / mzansi-pc`, `Install Now` confirmation, all 32 Calamares jobs succeeded, GRUB/shim installed to ESP and `grub.cfg` generated; installed disk boots directly to SDDM → Plasma Wayland desktop with wallpaper, new logo, Mzansi Start, active Mzansi services, NetworkManager connected/DNS working. Re-verification on `2c2105e2…` and `f90bbee6…` confirmed the SDDM Mzansi theme, login, Plasma Wayland desktop, transparent logo icons, `systemctl --failed` = 0 loaded units, ESP/GRUB and enabled services; `sudo id` = root on `2c2105e2…`; all seven Mzansi/network units active on `f90bbee6…` (also on `d3b9f6eb…`, which additionally verified DNS resolution and Mzansi Start opening). See `M6_TEST_REPORT.md` and `docs/testing/evidence/m6/`.
- Installed-system defects found during the first installed boot and fixed in `87dfaa7`: SDDM ignored the theme without Qt 6 metadata (`QtVersion=6`, `Theme-API=2.0`, `Theme-Id=mzansi`), launcher icon rendered with an opaque black tile (`contain` scaling flattened to RGB), legacy scalable SVG remained in the icon theme, installer user lacked `sudo` group (`sudoersGroup: sudo`), live `casper-md5check.service` failed in installed system (masked in shellprocess).
- G6 gaps: Btrfs / LUKS2 / manual partitioning / alongside-Windows layouts unvalidated; BIOS installed boot unvalidated; snapshot layout (`@snapshots` mounted at `/var/lib/mzansi/snapshots`), first-login Welcome, removal of remaining live-only helpers, recovery ISO, boot repair, Btrfs rollback, recovery USB, failed/interrupted install handling.

### M7 — security and release (in progress, G7 not met)
- **M7.1 (started):** initial audit in `docs/testing/M7_SECURITY_AUDIT.md`; static baseline evidence in `docs/testing/evidence/m7/security-checks.txt` (17 standard Ubuntu SUID/SGID files, none from Mzansi paths; no world-writable non-sticky files/dirs; no private-key markers in tracked files; all 4 AppArmor profiles compile; UFW `ENABLED=yes` + service enabled in rootfs and installed target; dev key mode 700 outside repo/rootfs, clearly non-production, empty passphrase).
- **Fixed and built into ISO `f90bbee6…`:** Medium A-1 — `mzansi-appd` folder grants refuse hidden directories under home (`~/.ssh`, `~/.gnupg`, `~/.config`, `~/.local`; D-Bus test added). **H-2 mitigation:** `mzansi-recd` AppArmor no longer grants `network,`; unit uses `RestrictAddressFamilies=AF_UNIX`; `capability mknod` removed; `/dev/**` replaced by explicit nodes (`null`, `zero`, `full`, `random`, `urandom`, `btrfs-control`, `tty`). M5.1 live regression **PASS 40/40** on `f90bbee6…` incl. diagnostics and restic backup/restore; M6.2 install/boot re-verified.
- **Open High residual:** H-1 `mzansi-pkgd` AppArmor grants all capabilities + broad root FS writes with maintainer scripts in-profile (polkit-gated, unreduced; release blocker). **H-2 residual Medium:** `mzansi-recd` still has broad rw `/home`, `/var/lib/mzansi`, `/mnt`, `/media`, `/run/media`, DAC-override caps and `/usr/bin/** rix`; Btrfs snapshot/delete under the profile is not live-exercised (overlay root); per-operation child profiles remain future work.
- **Open Medium:** non-interactive polkit (`allow_interaction=false`); no dependency CVE scan; license/SBOM gaps (1,174 of 1,189 packages have copyright files; the 15 missing are Mzansi packages; SBOM all `NOASSERTION`; no project `LICENSE`, D10 open).
- **M7.3 (started):** `scripts/ci/run-checks.sh` entry point added and tested with `--skip-rust` (Python 9 unit tests OK, ShellCheck PASS); Rust fmt/clippy clean and workspace tests 101 passed / 0 failed / 1 ignored recorded. Clean rebuild comparison and final benchmarks not done.
- **M7.2–M7.6:** production signing/key ceremony, reproducibility/performance final, compliance sign-off, RC/physical/USB validation and release/publication are not done. Development signing key only (`5496BACC…8ABA8EA9`, non-production). No 1.0.0 tag/release candidate exists.

### M8 — ARM64 (in progress, mechanics only; G8 not met)
- **Environment:** x86_64 WSL builder now has `aarch64-linux-gnu-gcc/g++` 15.2, `qemu-user`/binfmt and `qemu-system-aarch64` 10.2.1, `qemu-efi-aarch64` 2025.11 (`QEMU_EFI.fd`) + AAVMF Secure Boot firmware, and rustup 1.93.1 under `/opt` with `aarch64-unknown-linux-gnu` standard library (`evidence/m8/environment.txt`).
- **Rust engine cross-build:** `cargo build --workspace --release --target aarch64-unknown-linux-gnu` exit 0 (4m15s) → 9 ARM aarch64 ELF binaries (`mzansi`, `mzansi-appd`, `mzansi-apps`, `mzansi-hwd`, `mzansi-launch`, `mzansi-pkgd`, `mzansi-recd`, `mzansi-recovery`, `mzansi-secd`); test binaries built.
- **ARM64 tests under qemu-user:** 101 passed, 0 failed, 1 ignored across 47 suites. Initial run exposed one x86-fixture-only test in `mzansi-appd` (`dbus_service`), because the fixture runtime is `amd64` and x86 Windows fixtures are correctly refused on `arm64` (`default_runtime_id = null`); that test is now `cfg(target_arch = "x86_64")` and a new unit test verifies architecture gating (`arm64` supports only `arm64`/`any`; `x86`/`x64` refused). Native x86_64 workspace: 102 passed, 0 failed, 1 ignored; fmt/clippy clean.
- **Firmware mechanics:** `QEMU_EFI.fd` under `qemu-system-aarch64 -machine virt` boots to `BdsDxe: No bootable option or device was found.` — no ARM64 image exists yet.
- **ARM64 rootfs:** `debootstrap --arch=arm64 --foreign --variant=minbase --components=main,universe resolute ... http://ports.ubuntu.com/ubuntu-ports` + second stage with static `qemu-aarch64` inside the rootfs succeeded (Ubuntu 26.04 LTS; `uname -m` = aarch64; `dpkg --print-architecture` = arm64). `debhelper` 13.31 + `dpkg-dev` installed inside via apt under qemu-user.
- **First ARM64 packages (built inside the ARM64 chroot):** six arm64 debs from `mzansi-engine` — `mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd`, `mzansi-cli`, `mzansi-appd`, `mzansi-recd` (`_0.1.0_arm64.deb`) — packaged with `dpkg-buildpackage -us -uc -b -d` from cross-built aarch64 release binaries via the new opt-in `MZANSI_PREBUILT_RELEASE_DIR` in `packaging/mzansi-engine/debian/rules`; `Depends` computed for arm64 (`libc6 >= 2.39`, `libgcc-s1 >= 4.2`); payload ELFs are ARM aarch64; `/usr/bin/mzansi` from the arm64 deb runs in chroot → `mzansi 0.1.0`. `mzansi-theme_0.1.0_all.deb` also built in the ARM64 chroot. Evidence: `evidence/m8/arm64-first-packages.txt` and logs. Normal builds without the env var still call `cargo build` (unchanged path; native amd64 pipeline rebuild pending re-verification).
- **Not started/blocked:** ARM64 builds of the Qt/KF6 desktop apps (`mzansi-start`, settings, explorer, app-installer, recovery, hardware) and remaining packaging, signed ARM64 local repo, ARM64 ISO/installer/recovery, QEMU `virt` boot of a Mzansi image, Wine/compat ARM64 runtime/fixtures/translation research beyond gating, physical ARM64 hardware validation, ARM64 SBOM/signing/release. Gate order is not skipped: M8 mechanics work does not close G7 or G4/G5/G6.

## 6. Recent defect and fix log

| Date | Area | Finding | Fix / verification |
| --- | --- | --- | --- |
| 2026-12-27 | M6 install | SDDM showed embedded Breeze greeter instead of Mzansi theme in installed system | Added `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6` to theme metadata (`87dfaa7`); verified Mzansi SDDM theme on ISO `2c2105e2…` |
| 2026-12-27 | Branding | 256px launcher icon had opaque black background; legacy `mzansi-logo.svg` reachable from icon theme | `contain` scaling now composites RGBA; legacy SVG removed from `hicolor/scalable/apps` (`87dfaa7`) |
| 2026-12-27 | M6 install | Installer user not in `sudo` group (`wheel` only) | `sudoersGroup: sudo` + `defaultGroups` with `sudo` in `users.conf` (`87dfaa7`); verified `id` + `sudo id` = root on ISO `2c2105e2…` |
| 2026-12-27 | M6 install | `casper-md5check.service` failed in installed system | Mask `casper-md5check.service` and `casper.service` in `shellprocess_mzansi.conf` (`87dfaa7`); verified `systemctl --failed` = 0 loaded units on ISO `2c2105e2…` |
| 2026-12-27 | M7.1 audit | Windows app folder grants could bind hidden credential/config directories under home (A-1, Medium) | `validate_grant` rejects hidden path components relative to home; D-Bus test covers `.ssh`, `.config`, `.local/share/secret`; unit/integration tests pass; built into ISO `f90bbee6…` |
| 2026-12-27 | M7.1 audit | High residual findings H-1/H-2 in `pkgd`/`recd` AppArmor profiles; no CVE scan; license/SBOM gaps | H-1 and M-1/M-3/M-4 remain open; **H-2 mitigated** (`638f142`): recd profile/unit tightened, validated by M5.1 live PASS 40/40 and M6.2 install/boot re-verification on ISO `f90bbee6…` (`evidence/m5/recheck-f90bbee6/`, `evidence/m6/install-f90bbee6/`) |
| 2026-12-27 | M7.3 CI | No single source-check entry point | Added `scripts/ci/run-checks.sh` (`04d1661`); Python unit + ShellCheck PASS with `--skip-rust`; Rust fmt/clippy/tests recorded in `evidence/m7/` |
| 2026-12-27 | M8 ARM64 | First ARM64 test run failed the `mzansi-appd` x86-fixture D-Bus integration test: fixture hardcodes `wine-10.0-amd64` and x86 demo apps, which `arm64` correctly marks incompatible (`default_runtime_id = null`) | Test marked `cfg(target_arch = "x86_64")` (x86 fixtures only); added unit test `architecture_gating_is_keyed_by_host_architecture` (arm64 accepts only arm64/any; x86/x64 refused; amd64 accepts x86/x64/any). AArch64 run 101 passed/0 failed; native 102 passed/0 failed |
| 2026-12-27 | M8.1 ARM64 | Packaging `mzansi-engine` inside an ARM64 chroot needs either ARM64 Rust toolchain or a documented cross-build path; `dpkg-checkbuilddeps` requires cargo/rustc/gcc in the rootfs | Added opt-in `MZANSI_PREBUILT_RELEASE_DIR` to `packaging/mzansi-engine/debian/rules` (uses cross-built aarch64 release binaries; normal builds unchanged); packaged six arm64 debs inside ARM64 chroot with `-d`; recorded evidence under `evidence/m8/` |
| 2026-12-27 | M6 install | Calamares jobs failed on missing `mkfs.fat`, then `rsync`/`squashfs-tools`/`os-prober` | Added `dosfstools`, `squashfs-tools`, `rsync`, `os-prober`, `cryptsetup`, `lvm2`, GRUB/shim/efibootmgr to image seed (`ee685f9`, `9e0e38b`, `7bbd5ba`); install completed on `d3b9f6eb…` |
| 2026-12-27 | Test harness | Calamares click-through raced page transitions; focus-stealing made first click only focus the window | QMP installer driver polls log for `summary@summary.*loading complete`, focuses title bar, waits for page transitions before clicking; installed boot driver uses host-mounted target inspection |
| 2026-12-27 | Branding | SDDM login card and Calamares slideshow still used wallpaper-extracted lockup | Switched to official `mzansi-logo.png` (`63ded2e`) |
| 2026-12-27 | M6 install | Whole-disk install on older ISO failed at `Create a new partition (300.00 MiB, fat32)` | `dosfstools` + installer target prerequisites in seed (`ee685f9`); verified by full install on `d3b9f6eb…` |
| 2026-12-26 | M4 engine | `set-network`/`set-desktop` bool parsing; MSI uninstaller misdetected; stale `mzansi-appd` registry FD; shortcut discovery; prefix layout; scope `--collect`; bwrap AppArmor profile | See M4 report section 2; live 58/58 PASS on `2433f4d1…` |
| 2026-12-26 | M5.1 recovery | restic cache/home denied under `/root` AppArmor; `journalctl` needed `cap_net_admin` | Child `HOME`/`XDG_CACHE_HOME` under `/var/lib/mzansi/recd`; profile allows `net_admin`; host + live PASS |
| 2026-12-26 | Test harness | `SerialConsole.command` missed bash OSC 3008 ST prefix before marker (slow/polling tests) | Marker matching accepts OSC 3008 boundary; QEMU tests return promptly |
| 2026-12-26 | M6.1 Calamares | Missing required settings keys; branding `sidebar`/`navigation` object vs scalar; absolute branding image files | Fixed settings/branding; validated offscreen and live prototype 9/9 |

## 7. Next steps (ordered)

1. M7.1 remediation: redesign/reduce `mzansi-pkgd` and `mzansi-recd` confinement (H-1/H-2), enable + validate interactive polkit (M-1), run a dependency CVE scan (M-3), rebuild ISO including the A-1 grant fix and re-run M3/M4/M5/M6 regression checks.
2. M7.3/M7.4 groundwork: add a CI entry-point script covering existing lint/unit/integration/image checks; produce license/SBOM/notice scaffolding after project license D10 is chosen.
3. M6.2/M6.3: BIOS install, Btrfs layout, LUKS2 layout, manual partitioning safety/confirmation UX, live-only cleanup/first-login Welcome, snapshot layout (`@snapshots`), Btrfs rollback/recovery environment; then M6.4 alongside-Windows refusal/gating and M6.5 recovery ISO/boot repair/recovery USB; document unsupported paths honestly.
4. Finish M3 combined services + Explorer live rerun on the latest ISO; repeat `M1-Q1` clean-from-empty rebuild.
5. Close G4 gaps with licensed real third-party EXE/MSI apps + interactive GUI wizard click-through + Authenticode/tamper evidence (never fake the compatibility DB).
6. Build M5.2–M5.7 (Software Centre, Security Centre, Update Manager, Welcome, Hardware Manager integration, full Settings/accessibility) with tests.
7. Only after G4/G5/G6 + M1-Q1 + M7.1–M7.4 pass: production key ceremony (M7.2, offline/HSM), performance benchmarks, RC validation incl. physical AMD64 hardware and USB (M7.5), then release/publication (M7.6).
8. M8 mechanics: ARM64 rootfs bootstrapped and first six arm64 engine debs + theme built inside ARM64 chroot (done). Next: build Qt/KF6 desktop apps for ARM64 against an ARM64 sysroot, assemble ARM64 package set and signed local repo, create ARM64 ISO profile with GRUB `arm64-efi`/AAVMF Secure Boot and attempt first QEMU `virt` boot; add ARM64 compat runtime/fixtures/tests; re-verify native amd64 packaging after the `debian/rules` opt-in change; physical ARM64 hardware validation and separate ARM64 release only after G7 and the above steps — G8 not met.
