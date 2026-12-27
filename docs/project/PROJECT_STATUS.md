# Mzansi OS Project Status

**Last updated:** 2026-12-27  
**Overall state:** M1 foundation is QEMU-verified; the M2 desktop slices (Mzansi Start/taskbar, Settings hub, Explorer, App Installer GUI), M3 Rust system engine, M4 EXE/MSI engine, M5.1 recovery service + Recovery Manager and M6 Calamares installer are implemented. A real Calamares whole-disk EXT4 install boots under UEFI Secure Boot into the installed SDDM Mzansi login and Plasma Wayland desktop (verified on ISO `2c2105e2…`). **This is still a development image, not production ready:** G4, G5, G6 and G7 are NOT met, `M1-Q1` (clean-from-empty rebuild) is open, M5.2–M5.7 and M8 are not started, M7 has only begun (initial security audit; no release candidate/signing), and no physical Intel/AMD hardware or ARM64 target has been validated.  
**Plan of record:** [Implementation Plan](../plans/IMPLEMENTATION_PLAN.md)  
**Latest evidence:** [M6 Test Report](../testing/M6_TEST_REPORT.md) · [M7.1 Security Audit](../testing/M7_SECURITY_AUDIT.md) · [M5 Test Report](../testing/M5_TEST_REPORT.md) · [M4 Test Report](../testing/M4_TEST_REPORT.md) · [M3 Test Report](../testing/M3_TEST_REPORT.md) · [M2 Test Report](../testing/M2_TEST_REPORT.md) · [M1 Test Report](../testing/M1_TEST_REPORT.md) · `docs/testing/evidence/`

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
| M5 — Mzansi applications | **In progress** — M5.1 Recovery Manager + `mzansi-recd` implemented; M5.4 Hardware Manager source compiled/offscreen only (not in ISO); M5.2 Software Centre, M5.3 Security Centre, M5.5 Update Manager, M5.6 Welcome, M5.7 Settings/accessibility not started | **M5.1 PASS 40/40** live on ISO `e43b5cd5…` + host real Btrfs snapshot/prune and restic round-trip PASS. **G5 NOT met** | [M5 Test Report](../testing/M5_TEST_REPORT.md), `docs/developer/M5_RECOVERY.md` |
| M6 — Installer and recovery | **In progress** — M6.1 Calamares package/branding/config; M6.2 real whole-disk EXT4/UEFI install + installed-system boot | **M6.1 prototype PASS 9/9** on `e43b5cd5…`; **M6.2 actual install + installed boot PASS** on `d3b9f6eb…` and re-verified with installed-system fixes on `2c2105e2…` (SDDM Mzansi theme, transparent logo, `sudo`, 0 failed units). **G6 NOT met:** Btrfs/LUKS2/BIOS/manual/alongside layouts, recovery ISO, boot repair, rollback and recovery USB not implemented/validated | [M6 Test Report](../testing/M6_TEST_REPORT.md), [M6 execution notes](../plans/M6_EXECUTION_NOTES.md) |
| M7 — Security and release (AMD64 1.0.0) | **In progress (initial M7.1 audit only)** — one Medium sandbox-grant finding fixed in source; production signing, CI/reproducibility, compliance, RC and release not done | **Not tested for release** — **G7 NOT met**; open High residual findings H-1/H-2, no CVE scan, no production keys/ceremony, no physical hardware/USB validation, no RC | [M7.1 Security Audit](../testing/M7_SECURITY_AUDIT.md), [M7 execution notes](../plans/M7_EXECUTION_NOTES.md), `docs/testing/evidence/m7/` |
| M8 — ARM64 | **Not started** | Not tested | No ARM64 build, hardware validation or translation-layer research |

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
| ISO size | 2,357,800,960 bytes (2.20 GiB) |
| ISO SHA-256 | `2c2105e256955ffbfeb0adeec0dfd6132ad8a1ef9ee12831f2a81727dcb08ada` |
| Source commit | `87dfaa71cfdc82c72b0912ce05314d04d007097b` |
| Installed packages | 1,189 |
| Signing | Non-production development key `5496BACC…8ABA8EA9` only; **not a release artifact** |
| Build method | `run-m1-pipeline.sh --reuse-rootfs --install-packages` (rebuilt all Mzansi packages, installed/reinstalled into existing rootfs, rebuilt squashfs and hybrid BIOS/UEFI ISO) |
| Artifact verification | `verify_artifacts.py` run by pipeline; checksums/build-info/manifest/SBOM written under `/home/mzansi/mzansi-build/m1/out` |
| Source HEAD after this ISO | `87dfaa7` plus the M7.1 audit fix in `engine/crates/mzansi-appd` (hidden-directory grant refusal + D-Bus test), not yet built into an ISO |

This ISO supersedes `d3b9f6eb…` (first successful M6.2 install/boot, commit `7bbd5ba`), `5762c2cb…` (commit `9e0e38b`), `f6c375bc…` (commit `7bbd5ba`), `1c37723d…` (commit `9dc66f8`), `e43b5cd5…` (M5.1 PASS / M6.1 prototype), `2433f4d1…` (M4 engine PASS), `33802712…` (M3), and the M1/M2 ISOs.

## 4. Branding: default wallpaper and official logo

- **Default wallpaper:** the project owner's "Proudly South African" artwork (`branding/wallpapers/mzansi-proudly-sa.png`) is rendered to 1920x1080 for Plasma, SDDM, GRUB, Plymouth and Calamares (commit `9dc66f8`). Confirmed visible in the live Calamares session, on the installed Plasma desktop and in installed Mzansi Start.
- **Official logo:** the transparent-background Mzansi flag-`M` emblem supplied by the project owner is `branding/logos/mzansi-logo-source.png` (518x297) with `mzansi-logo.png`, `mzansi-logo-square.png` (512x512 transparent canvas) and `mzansi-emblem-square.png` derived from it. It is used for:
  - `/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png` and `/usr/share/pixmaps/mzansi-logo.png` (transparent 256x256; the legacy `mzansi-mark.svg` is no longer installed into the icon theme);
  - `/usr/share/mzansi/branding/mzansi-logo.png` and `mzansi-logo-square.png`;
  - the SDDM login card (`mzansi-theme` `Main.qml`) and Calamares slideshow (`show.qml`), plus Calamares sidebar `productLogo`;
  - Start menu, Settings, Explorer, App Installer and Recovery window/header icons.
- Earlier wallpaper-extracted crops (`mzansi-emblem.png`, `mzansi-lockup.png`) are retained only as historical assets and are not used by current themes.
- Verified visually on ISO `2c2105e2…`: live Calamares sidebar/welcome image, installed **SDDM Mzansi login theme** (wallpaper, clock, official logo card), installed Plasma desktop with transparent official logo icons, and the Mzansi Start header on the installed system (`d3b9f6eb…`). The Calamares slideshow using the official logo is in the theme source for the next rebuild and was not separately captured after the change.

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
- M6.2: real QMP-driven install to a 16 GiB virtio disk under UEFI Secure Boot: Erase disk → 300 MiB FAT32 ESP + 15.71 GiB ext4, user `Mzansi User / mzansi / mzansi-pc`, `Install Now` confirmation, all 31 Calamares jobs succeeded, GRUB/shim installed to ESP and `grub.cfg` generated; installed disk boots directly to SDDM → Plasma Wayland desktop with wallpaper, new logo, Mzansi Start, active Mzansi services, NetworkManager connected/DNS working. Final verification on `2c2105e2…` confirmed the SDDM Mzansi theme, login, Plasma Wayland desktop, transparent logo icons, `sudo`, `systemctl --failed` = 0 loaded units, ESP/GRUB and enabled services (`M6_TEST_REPORT.md`). The prior build `d3b9f6eb…` additionally verified all seven Mzansi/network units active, DNS resolution and Mzansi Start opening; those specific checks were not repeated on `2c2105e2…`.
- Installed-system defects found during the first installed boot and fixed in `87dfaa7`: SDDM ignored the theme without Qt 6 metadata (`QtVersion=6`, `Theme-API=2.0`, `Theme-Id=mzansi`), launcher icon rendered with an opaque black tile (`contain` scaling flattened to RGB), legacy scalable SVG remained in the icon theme, installer user lacked `sudo` group (`sudoersGroup: sudo`), live `casper-md5check.service` failed in installed system (masked in shellprocess).
- G6 gaps: Btrfs / LUKS2 / manual partitioning / alongside-Windows layouts unvalidated; BIOS installed boot unvalidated; snapshot layout (`@snapshots` mounted at `/var/lib/mzansi/snapshots`), first-login Welcome, removal of remaining live-only helpers, recovery ISO, boot repair, Btrfs rollback, recovery USB, failed/interrupted install handling.

### M7 — security and release (in progress, G7 not met)
- **M7.1 (started):** initial audit in `docs/testing/M7_SECURITY_AUDIT.md`; static baseline evidence in `docs/testing/evidence/m7/security-checks.txt` (17 standard Ubuntu SUID/SGID files, none from Mzansi paths; no world-writable non-sticky files/dirs; no private-key markers in tracked files; all 4 AppArmor profiles compile; UFW `ENABLED=yes` + service enabled in rootfs and installed target; dev key mode 700 outside repo/rootfs, clearly non-production, empty passphrase).
- **Fixed in source after ISO `2c2105e2…` (pending ISO rebuild):** Medium finding A-1 — `mzansi-appd` folder grants now refuse hidden directories/inside hidden directories under home (e.g. `~/.ssh`, `~/.gnupg`, `~/.config`, `~/.local`); D-Bus test extended, `cargo test -p mzansi-appd` passes.
- **Open High residual:** H-1 `mzansi-pkgd` AppArmor grants all capabilities + broad root FS writes with maintainer scripts in-profile; H-2 `mzansi-recd` AppArmor runs restic/tar children as root with network, DAC override and broad `/dev`, `/home`, `/var/lib/mzansi` writes. Both are polkit-gated but unreduced; release blockers.
- **Open Medium:** non-interactive polkit (`allow_interaction=false`); no dependency CVE scan; license/SBOM gaps (1,174 of 1,189 packages have copyright files; the 15 missing are Mzansi packages; SBOM all `NOASSERTION`; no project `LICENSE`, D10 open).
- **M7.2–M7.6:** production signing/key ceremony, CI/reproducibility/performance final, compliance sign-off, RC/physical/USB validation and release/publication are not done. Development signing key only (`5496BACC…8ABA8EA9`, non-production). No 1.0.0 tag/release candidate exists.

### M8 — ARM64
- Not started. No ARM64 build, hardware validation or translation-layer research.

## 6. Recent defect and fix log

| Date | Area | Finding | Fix / verification |
| --- | --- | --- | --- |
| 2026-12-27 | M6 install | SDDM showed embedded Breeze greeter instead of Mzansi theme in installed system | Added `Theme-Id=mzansi`, `Theme-API=2.0`, `QtVersion=6` to theme metadata (`87dfaa7`); verified Mzansi SDDM theme on ISO `2c2105e2…` |
| 2026-12-27 | Branding | 256px launcher icon had opaque black background; legacy `mzansi-logo.svg` reachable from icon theme | `contain` scaling now composites RGBA; legacy SVG removed from `hicolor/scalable/apps` (`87dfaa7`) |
| 2026-12-27 | M6 install | Installer user not in `sudo` group (`wheel` only) | `sudoersGroup: sudo` + `defaultGroups` with `sudo` in `users.conf` (`87dfaa7`); verified `id` + `sudo id` = root on ISO `2c2105e2…` |
| 2026-12-27 | M6 install | `casper-md5check.service` failed in installed system | Mask `casper-md5check.service` and `casper.service` in `shellprocess_mzansi.conf` (`87dfaa7`); verified `systemctl --failed` = 0 loaded units on ISO `2c2105e2…` |
| 2026-12-27 | M7.1 audit | Windows app folder grants could bind hidden credential/config directories under home (A-1, Medium) | `validate_grant` rejects hidden path components relative to home; D-Bus test covers `.ssh`, `.config`, `.local/share/secret`; unit/integration tests pass (ISO rebuild pending) |
| 2026-12-27 | M7.1 audit | High residual findings H-1/H-2 in `pkgd`/`recd` AppArmor profiles; no CVE scan; license/SBOM gaps | Recorded in `M7_SECURITY_AUDIT.md` and `M7_EXECUTION_NOTES.md`; open, G7 not met |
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
7. Only after G4/G5/G6 + M1-Q1 + M7.1–M7.4 pass: production key ceremony (M7.2, offline/HSM), performance benchmarks, RC validation incl. physical AMD64 hardware and USB (M7.5), then release/publication (M7.6). M8 ARM64 only with separate builders and hardware validation.
