# M2 Desktop Foundation Test Report — Mzansi Start and Custom Panel

**Date:** 2026-12-26  
**Scope:** First M2 delivery: Mzansi Start menu, Plasma panel applet and layout, desktop shortcuts, wallpaper/branding polish, and interactive live-VM launcher.  
**Overall result:** **PASS** for the M2 desktop-foundation slice. **M2 as a whole is still in progress** (Explorer, Settings hub, notification/quick-settings customisation and the remaining Mzansi desktop work are not done).  
**Latest development ISO:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`  
**Source commit:** `ff8f5751926ad2973cb9357afc37d1d4451cd78a`  
**ISO SHA-256:** `c4a7c8ba4bc5fd385a7336835210bc76b7cf6d73d790f3952fec550403a2c512`  
**Evidence:** [`docs/testing/evidence/m2/`](evidence/m2/)

> This is still a development live image with a non-production signing key. It is not a production release and does not yet include an installer, the Rust system services, the EXE/MSI engine or ARM64 support.

## 1. Artifact and build verification

| Item | Result |
| --- | --- |
| ISO | `Mzansi-OS-0.1.0-dev.20261226-amd64.iso` |
| ISO size | 1,834,393,600 bytes (1.71 GiB) |
| ISO SHA-256 | `c4a7c8ba4bc5fd385a7336835210bc76b7cf6d73d790f3952fec550403a2c512` |
| Source commit | `ff8f5751926ad2973cb9357afc37d1d4451cd78a` |
| Installed packages | **1046** (M1 had 1045; `mzansi-start 0.1.0` added) |
| SBOM | SPDX-2.3 JSON seed, 1047 entries (ISO + 1046 packages), licenses `NOASSERTION` pending M7 audit |
| Mzansi packages | `mzansi-release 0.1.0`, `mzansi-theme 0.1.0`, `mzansi-start 0.1.0` |
| Ubuntu snapshot | `20261224T000000Z` (`resolute`, `-updates`, `-security`) |
| Kernel / initrd | `vmlinuz-7.0.0-56-generic`, `initrd.img-7.0.0-56-generic` |
| Build method | `scripts/build/run-m1-pipeline.sh --reuse-rootfs --install-packages` (reused rootfs, rebuilt Mzansi packages, reinstalled them, re-ran hook/cleanup, rebuilt squashfs/ISO) |
| Build duration (final pass) | 350.4 s (`build.log`) |
| Artifact consistency | `verify_artifacts.py`: **ok=true, 0 errors**; checksums, build-info, manifest/SBOM counts, ISO9660 and BIOS+UEFI El Torito verified |
| Signing | Non-production development archive key `5496BACC…8ABA8EA9` only |

Copy verification was also run against `out/` in the Windows-visible repository: `ok=true`.

## 2. Automated test results

| Test | Result | Details |
| --- | --- | --- |
| `mzansi-start` C++ unit tests (`ctest`, `test_desktopentry`) | **PASS** | 6 QtTest cases: field parsing, quoting/field-code removal, NoDisplay/Hidden/non-Application filtering, KDE visibility rules, TryExec, escaped/localized values, `env` prefix handling |
| Offscreen QML load/render (`mzansi-start --screenshot`, `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software`) | **PASS** | No QML errors; rendered snapshot reviewed |
| Existing Rust workspace checks | **PASS** (unchanged) | `cargo fmt`, Clippy `-D warnings`, 6 tests from M1 |
| Existing Python unit tests | **PASS** | 9 tests |
| ShellCheck (`-S warning`) on build/hook/VM scripts and `mzansi-start` packaging | **PASS** | No findings |
| `verify_artifacts.py` on builder `out/` and repository `out/` | **PASS** | `ok=true`; `evidence/m2/verify-artifacts.json` |

### 2.1 Live QEMU boot matrix (regression + final validation)

Harness: `tests/vm/run-m1-boot-tests.sh`, KVM, 3072 MiB, 2 vCPU, QEMU 10.2.1, OVMF 2025.11.

| Mode | Result | Duration (PASS + screenshot delay) |
| --- | --- | --- |
| `uefi-sb` (Secure Boot enforcing) | **PASS** | 67.33 s |
| `uefi` (Secure Boot off) | **PASS** | 80.64 s |
| `bios` (SeaBIOS + GRUB El Torito) | **PASS** | 99.21 s |

All modes reported `MZANSI_SELFTEST_DONE status=PASS checks_failed=0`, with no failed systemd units. Evidence: `evidence/m2/boot/{uefi-sb,uefi,bios}/{result.json,selftest.txt,screenshot.png}` and `evidence/m2/vm-m2-final-matrix.log`.

The desktop regression screenshot shows the new taskbar (Mzansi Start logo button, pager, Dolphin/Konsole/System Settings pinned icons, tray, clock, Show Desktop), a clean taskbar without placeholder icons, desktop shortcuts for Dolphin/Konsole/Mzansi Start/System Settings, and the Mzansi wallpaper with its wordmark moved to the top-right so it no longer sits under the desktop icons.

### 2.2 Interactive Mzansi Start test

Harness: [`tests/vm/test_start_menu.py`](../../tests/vm/test_start_menu.py) — boots the final ISO under UEFI Secure Boot, logs in over the serial console, waits for the live desktop, injects an absolute mouse click on the taskbar's Mzansi Start button, then injects keyboard input into the running Plasma session and captures QMP screenshots.

| Step | Observed |
| --- | --- |
| Click taskbar Mzansi Start button (QMP absolute pointer via virtio-tablet) | `mzansi-start` launched by `org.mzansi.start` Plasma applet (`MZSTART_ALIVE`); no Plasma error dialog |
| Menu screenshot | Mzansi Start visible above the taskbar, fully on-screen, rounded glass panel, Mzansi header/avatar, search bar, Pinned tiles (Dolphin, Konsole, System Settings), All Applications list, Settings/Log Out/Restart/Shut Down footer |
| Type `dolphin` | Search field shows `dolphin`; results narrow to "1 result" with Dolphin |
| Press Enter | Mzansi Start closes; Dolphin launches and remains running |
| Final screenshot | Dolphin window open in the Mzansi colour scheme; taskbar shows the running window button labelled "Home — Dolphin" |

**Result: PASS** in 202.1 s (`panel_click_launched=true`, `start_running=true`, `dolphin_running=true`, `screenshots_ok=true`).

Screenshots: [`start-menu.png`](evidence/m2/start-menu/start-menu.png), [`start-menu-search.png`](evidence/m2/start-menu/start-menu-search.png), [`after-launch.png`](evidence/m2/start-menu/after-launch.png). Raw result: [`start-menu/result.json`](evidence/m2/start-menu/result.json).

## 3. What was implemented in this slice

- **Mzansi Start application** (`desktop/mzansi-start`, package `mzansi-start`):
  - C++20/Qt 6/QML app with pure Qt Quick UI, embedded original toolbar icons (PNG + SVG sources), custom `QQuickImageProvider` for Breeze/hicolor application icons, reactive search/pin/recent models, QSettings persistence in `~/.config/mzansi-startrc`.
  - XDG desktop-entry scanner with precedence, masking, visibility rules and `TryExec` checks; direct argv launch via `QProcess::startDetached` with `/dev/null` stdio and no shell. Handles quoted arguments, field codes, `env` prefixes and `Terminal=true` via Konsole.
  - Session actions over `org.kde.Shutdown`; Settings launches System Settings through the normal launch path.
  - Wayland layer-shell via `LayerShellQt::Window` (overlay, anchored left/bottom with a 6 px gap above the panel exclusive zone, exclusive keyboard interactivity, single-instance toggle socket).
- **Minimal Plasma applet** `org.mzansi.start`: draws the Mzansi mark and launches the fixed command `mzansi-start` through `Plasma5Support.DataSource` (`executable` engine); no menu logic in `plasmashell`.
- **Custom default panel layout**: Mzansi Start button, pager, labelled Task Manager with pinned Dolphin/Konsole/System Settings, system tray, clock, Show Desktop. Applied by the M1 live hook over the `defaultPanel` template and pre-applied look-and-feel.
- **Desktop shortcuts** in `/etc/skel/Desktop`: Mzansi Start, Dolphin, Konsole, System Settings.
- **Branding polish**: wallpaper wordmark moved to top-right to avoid desktop icons; original crisp toolbar icons; updated look-and-feel metadata.
- **Live-VM launcher**: `Start Mzansi OS VM.cmd` / `Stop Mzansi OS VM.cmd` and `scripts/vm/start-mzansi-vm.sh` (QEMU/KVM, UEFI Secure Boot OVMF, WSLg window + VNC fallback on `localhost:5905`, checksum verification, detached session, stop/status). See [`docs/user/RUN_VM.md`](../user/RUN_VM.md).
- **Docs**: [`docs/user/MZANSI_START.md`](../user/MZANSI_START.md), [ADR-0009](../adr/0009-mzansi-start-menu.md).

## 4. Defects found and fixed during M2 validation

| Finding | Fix |
| --- | --- |
| The first custom panel did not appear because Plasma 6.6 builds new users' panels from the `defaultPanel` layout template, not the look-and-feel `layout.js` | Hook copies the Mzansi layout over the `defaultPanel` template; ADR-0009 records this as a milestone workaround that must become a versioned package/hook before production |
| Start window top clipped: layer-shell bottom margin is applied inside the panel-exclusive area | Reduced bottom margin to 6 px so the 720 px window fits above the 46–52 px panel at 1280×800 |
| Task manager showed a blank launcher icon (Discover not installed) | Layout pins Dolphin/Konsole/System Settings on the Task Manager explicitly via its `launchers` config |
| Breeze action icons did not resolve in the standalone Qt app (search/settings/power showed fallback marks) | Embedded original PNG toolbar icons in the app resource bundle; app icons still use the theme provider |
| Wallpaper wordmark overlapped desktop icons | Moved the wordmark/mark to the top-right corner |
| Clicking the Start button showed "PlasmaCore.DataSource is not a type" | Switched the applet to `Plasma5Support.DataSource` (Plasma 6 API) |
| Rebuilt packages at the same version were not reinstalled during `--reuse-rootfs --install-packages` | Builder now installs base packages separately and runs install + `--reinstall` for the Mzansi-built packages |
| Launched apps died when Start was opened from the panel applet (Dolphin exited immediately) | `StartBackend::launch` now uses a configured `QProcess` with `startDetached()` and binds stdin/stdout/stderr to `/dev/null`, avoiding SIGPIPE from the data engine's closed pipes |
| WSLg window launch failed for the VM launcher's first detached attempt | QEMU now writes its own PID via `-pidfile`; launcher uses `setsid` (not `nohup`) so QEMU is not killed by SIGHUP when `wsl.exe` returns |

Known non-fatal log noise remains (casper boot-time apt refresh before DNS, optional RTKit/snapd/UPower/portal warnings, SDDM utmpx message). No failed units were recorded in the final boot matrix.

## 5. Not done / limits (does not yet meet "production ready")

- **M2 is not complete:** Mzansi Explorer, Mzansi Settings hub, full notification centre/quick-settings customisation, lock action, file/settings search, jump lists, drag-to-pin and broader theme/icon coverage remain.
- Session power buttons (Log Out/Restart/Shut Down) were not clicked end-to-end in automated tests; clicking them terminates a live test VM. They use the verified `org.kde.Shutdown` interface but need lifecycle testing.
- SDDM greeter visual theme and Plymouth splash visual appearance are still not captured/tested.
- **M1-Q1 remains open:** no clean-from-empty rebuild of the final scripts has been repeated; the final M2 image also used `--reuse-rootfs --install-packages`.
- **M3–M8 are not started:** no Rust system services, D-Bus/polkit APIs, Wine/EXE/MSI engine, other Mzansi applications, installer, recovery environment, release signing, physical-hardware validation or ARM64 build exist.
- No physical Intel/AMD hardware, USB boot, or ARM64 device validation has been performed. QEMU KVM on this x86_64 host is the only executed platform.
- The `defaultPanel` template override is an image-hook workaround; a Plasma package update could overwrite it until it is replaced by a versioned mechanism.

**Therefore the project is not production ready.** The M1 and M2 evidence above cover only the verified development scope.
