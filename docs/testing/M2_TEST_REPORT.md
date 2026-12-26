# M2 Desktop Test Report - Mzansi Start, Custom Panel and Mzansi Settings

**Date:** 2026-12-26  
**Scope:** M2 delivery slices verified so far: (1) Mzansi Start menu, Plasma panel applet and layout, desktop shortcuts, wallpaper/branding polish and the interactive live-VM launcher; (2) Mzansi Settings hub with KDE control-module (KCM) coverage for the M2 rows of the settings matrix.  
**Overall result:** **PASS** for the Mzansi Start and Mzansi Settings slices. **M2 as a whole is still in progress** (Mzansi Explorer, notification/quick-settings customisation, lock action, file/settings search, jump lists, drag-to-pin, SDDM/Plymouth visual checks and versioned panel packaging remain).  
**Latest development ISO:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`  
**Source commit:** `1a50b84edba6c288e11c824f775cf78f408747ef`  
**ISO SHA-256:** `202d13d9945c575d9c58617739b7982be00e214a533c937ddf20ad59e3a34b6c`  
**Evidence:** [`docs/testing/evidence/m2/`](evidence/m2/)

> This is still a development live image with a non-production signing key. It is not a production release and does not yet include an installer, the Rust system services, the EXE/MSI engine or ARM64 support.

## 1. Artifact and build verification

| Item | Result |
| --- | --- |
| ISO | `Mzansi-OS-0.1.0-dev.20261226-amd64.iso` |
| ISO size | 1,842,579,456 bytes (1.72 GiB) |
| ISO SHA-256 | `202d13d9945c575d9c58617739b7982be00e214a533c937ddf20ad59e3a34b6c` |
| Source commit | `1a50b84edba6c288e11c824f775cf78f408747ef` (`M2: add Mzansi Settings hub with KDE KCM coverage and live About page`) |
| Build date (UTC) | 2026-12-26T10:08:45Z |
| Installed packages | **1065** (previous M2 ISO had 1046; added `mzansi-settings 0.1.0`, `bluedevil`, `print-manager`, `kde-config-screenlocker` and their dependencies) |
| SBOM | SPDX-2.3 JSON seed, 1066 entries (ISO + 1065 packages), licenses `NOASSERTION` pending M7 audit |
| Mzansi packages | `mzansi-release 0.1.0`, `mzansi-theme 0.1.0`, `mzansi-start 0.1.0`, `mzansi-settings 0.1.0` |
| Ubuntu snapshot | `20261224T000000Z` (`resolute`, `-updates`, `-security`) |
| Kernel / initrd | `vmlinuz-7.0.0-56-generic`, `initrd.img-7.0.0-56-generic` |
| Build method | `scripts/build/run-m1-pipeline.sh --reuse-rootfs --install-packages` (reused rootfs, rebuilt all Mzansi packages, installed new base packages, reinstalled Mzansi packages, re-ran hook/cleanup, rebuilt squashfs/ISO) |
| Build duration | 527.0 s (`build.log`) |
| Artifact consistency | `verify_artifacts.py`: **ok=true, 0 errors**; checksums, build-info, manifest/SBOM counts, ISO9660 and BIOS+UEFI El Torito verified (`verify-artifacts.json`) |
| Signing | Non-production development archive key `5496BACC.8ABA8EA9` only |

## 2. Automated test results

| Test | Result | Details |
| --- | --- | --- |
| `mzansi-start` C++ unit tests (`ctest`, `test_desktopentry`) | **PASS** (unchanged) | 6 QtTest cases: field parsing, quoting/field-code removal, NoDisplay/Hidden/non-Application filtering, KDE visibility rules, TryExec, escaped/localized values, `env` prefix handling |
| `mzansi-settings` C++ unit tests (`ctest`, `test_settingsbackend`) | **PASS** | 10 QtTest functions: catalog completeness/well-formedness, M2 coverage matrix ids, honest "nothing installed" reporting, KCM scanning, directory priority, launching through a fake host, `openPage` first-available/deep-link/About fallback, live About rows from os-release/dpkg files, malformed-catalog rejection, refresh pick-up |
| `mzansi-settings` offscreen QML renders (`--screenshot`, `QT_QPA_PLATFORM=offscreen`) | **PASS** | Display, Appearance, About, Privacy, search (`wifi`), empty search and partially-installed ("Not installed" badge, 36 of 39) renders; no QML errors; reviewed visually |
| Offscreen QML load/render (`mzansi-start --screenshot`) | **PASS** (unchanged) | No QML errors; rendered snapshot reviewed |
| Existing Rust workspace checks | **PASS** (unchanged) | `cargo fmt`, Clippy `-D warnings`, 6 tests from M1 |
| Existing Python unit tests (`tests/unit`) | **PASS** | 9 tests |
| ShellCheck (`-S warning`) on build/hook/VM scripts | **PASS** | No findings |
| `verify_artifacts.py` on builder `out/` | **PASS** | `ok=true`; `evidence/m2/verify-artifacts.json` |

### 2.1 Live QEMU boot matrix (regression + final validation)

Harness: `tests/vm/run-m1-boot-tests.sh`, KVM, 3072 MiB, 2 vCPU, QEMU 10.2.1, OVMF 2025.11. Raw log: `evidence/m2/vm-m2-settings-boot-matrix.log`.

| Mode | Result | Duration (PASS + screenshot delay) |
| --- | --- | --- |
| `uefi-sb` (Secure Boot enforcing) | **PASS** | 79.12 s |
| `uefi` (Secure Boot off) | **PASS** | 110.51 s |
| `bios` (SeaBIOS + GRUB El Torito) | **PASS** | 70.66 s |

All modes reported `MZANSI_SELFTEST_DONE status=PASS checks_failed=0`, with no failed systemd units. Evidence: `evidence/m2/boot/{uefi-sb,uefi,bios}/{result.json,selftest.txt,screenshot.png}`.

The desktop regression screenshot shows the taskbar with the Mzansi Start logo button, Dolphin/Konsole/Mzansi Settings pinned icons, tray, clock and Show Desktop; desktop shortcuts for Dolphin, Konsole, Mzansi Settings, Mzansi Start and System Settings; and the Mzansi wallpaper with its wordmark at the top-right.

### 2.2 Interactive Mzansi Start test (regression)

Harness: [`tests/vm/test_start_menu.py`](../../tests/vm/test_start_menu.py) - boots the ISO under UEFI Secure Boot, logs in over the serial console, waits for the live desktop, injects an absolute mouse click on the taskbar's Mzansi Start button, then injects keyboard input into the running Plasma session and captures QMP screenshots.

| Attempt | Result | Observed |
| --- | --- | --- |
| First attempt on this ISO | **FAIL** (252.92 s) | The panel-button click did not leave `mzansi-start` running at the 3.5 s check (`MZSTART_DEAD`); the serial fallback launch worked and search + Enter launched Dolphin. Raw log kept at `evidence/m2/start-menu-first-attempt-failed.log` / `start-menu-first-attempt-failed-result.json` |
| Rerun on the same ISO | **PASS** (195.17 s) | `panel_click_launched=true`, `start_running=true`, `dolphin_running=true`, `screenshots_ok=true`: taskbar Mzansi Start button opened the menu (four pinned tiles including Mzansi Settings), typing `dolphin` + Enter closed the menu and launched Dolphin, taskbar showed the running window |

The panel-click failure was intermittent, not reproducible on rerun. A plausible startup focus race was identified in `mzansi-start`: `onActiveChanged` could start the 220 ms auto-close timer on a first inactive frame before the Wayland layer surface received keyboard focus. Source was hardened after this ISO (close only after the menu has been active at least once since being shown; 160 → 220 ms; one startup info line) and must be re-verified in the next ISO build. Evidence for the passing rerun: [`start-menu/result.json`](evidence/m2/start-menu/result.json), [`start-menu.png`](evidence/m2/start-menu/start-menu.png), [`start-menu-search.png`](evidence/m2/start-menu/start-menu-search.png), [`after-launch.png`](evidence/m2/start-menu/after-launch.png), log [`start-menu-test.log`](evidence/m2/start-menu-test.log).

### 2.3 Interactive Mzansi Settings test

Harness: [`tests/vm/test_settings_hub.py`](../../tests/vm/test_settings_hub.py) - boots the ISO under UEFI Secure Boot, logs in over the serial console, launches `mzansi-settings --fullscreen` inside the running Plasma Wayland session (full screen gives deterministic click coordinates), drives the real UI through QMP pointer/keyboard events and inspects the KDE module host processes over the serial console.

| Step | Observed |
| --- | --- |
| KCM backend probe | All 14 required desktop entries present (`kcm_kscreen`, `kcm_pulseaudio`, `kcm_networkmanagement`, `kcm_bluetooth`, `kcm_keyboard`, `kcm_mouse`, `kcm_touchpad`, `kcm_printer_manager`, `kcm_users`, `kcm_access`, `kcm_powerdevilprofilesconfig`, `kcm_screenlocker`, `kcm_recentFiles`, `kcm_baloofile`); `mzansi-settings` and `systemsettings` found in `PATH` |
| Open hub | `mzansi-settings --fullscreen` stays running with no QML errors; screenshot shows the Display page, full sidebar (System, Personalisation, Mzansi OS groups), 39 of 39 KDE modules available and the signed-in user chip |
| Click **Display Configuration** card | `/usr/bin/systemsettings kcm_kscreen` started; screenshot shows the real KDE Display Configuration window (resolution 1280×800, scale, orientation, refresh rate, colour profile) over the hub |
| Click search box, type `wifi`, press Enter | Search results page showed the "Network & Internet" page hit and the "Wi-Fi & Networking" module hit; Enter opened the Network & Internet page |
| Click first Network card | `/usr/bin/systemsettings kcm_networkmanagement` started; screenshot shows the KDE network configuration module |
| Deep link `mzansi-settings --page about --fullscreen` | Opens cleanly; screenshot shows the About Mzansi OS page with live values (Mzansi OS 0.1.0 (Development), kernel 7.0.0-56-generic, x86_64, KDE Plasma 6.6.7, host `mzansi-live`, user `mzansi`) |
| Process/log check | Hub and About instance alive, `systemsettings` cleaned up, no `QQmlApplicationEngine failed`/`TypeError`/`ReferenceError`/`Cannot assign` markers |

**Result: PASS** in 394.61 s (`display_kcm_launched=true`, `network_kcm_launched=true`, `settings_alive=true`, `about_alive=true`, `screenshots_ok=true`, `qml_errors=[]`). Raw result: [`settings-hub/result.json`](evidence/m2/settings-hub/result.json); log: [`settings-hub-test.log`](evidence/m2/settings-hub-test.log); screenshots: [`01-settings-display.png`](evidence/m2/settings-hub/01-settings-display.png), [`02-display-kcm-launched.png`](evidence/m2/settings-hub/02-display-kcm-launched.png), [`03-search-wifi.png`](evidence/m2/settings-hub/03-search-wifi.png), [`04-network-page.png`](evidence/m2/settings-hub/04-network-page.png), [`05-network-kcm-launched.png`](evidence/m2/settings-hub/05-network-kcm-launched.png), [`06-about.png`](evidence/m2/settings-hub/06-about.png).

## 3. What was implemented

### 3.1 Mzansi Start slice (previous build, unchanged except pins)

- **Mzansi Start application** (`desktop/mzansi-start`, package `mzansi-start`): C++20/Qt 6/QML app with pure Qt Quick UI, embedded original toolbar icons, theme icon provider, reactive search/pin/recent models, QSettings persistence in `~/.config/mzansi-startrc`, XDG desktop-entry scanning, argv launch without a shell (configured `QProcess` + `startDetached()` with `/dev/null` stdio), `org.kde.Shutdown` session actions, Wayland layer-shell via `LayerShellQt::Window`, and a per-UID single-instance toggle socket. Default pins are now Dolphin, Konsole, Mzansi Settings and System Settings.
- **Minimal Plasma applet** `org.mzansi.start`: draws the Mzansi mark and launches the fixed command `mzansi-start` through `Plasma5Support.DataSource` (`executable` engine); no menu logic in `plasmashell`.
- **Custom default panel layout**: Mzansi Start button, pager, labelled Task Manager with pinned Dolphin/Konsole/Mzansi Settings, system tray, clock, Show Desktop. Applied by the live hook over the `defaultPanel` template (recorded packaging debt) and pre-applied look-and-feel.
- **Desktop shortcuts** in `/etc/skel/Desktop`: Dolphin, Konsole, Mzansi Settings, Mzansi Start, System Settings.
- **Live-VM launcher**: `Start Mzansi OS VM.cmd` / `Stop Mzansi OS VM.cmd` and `scripts/vm/start-mzansi-vm.sh`.

### 3.2 Mzansi Settings slice (new in this build)

- **Mzansi Settings application** (`desktop/mzansi-settings`, package `mzansi-settings 0.1.0`): C++20 / Qt 6 / Qt Quick hub with embedded original PNG icons (from checked-in SVG sources) and a JSON catalog compiled into the binary (`data/catalog.json`, validated on load).
  - **16 pages / 39 real KDE modules** across three sidebar groups: System (Display, Sound, Network & Internet, Bluetooth, Keyboard, Mouse & Touchpad, Printers, Users, Power, Region & Language), Personalisation (Appearance, Notifications, Accessibility, Applications) and Mzansi OS (Privacy, About Mzansi OS). This covers every M2 row of the plan's settings coverage matrix: Display (`kcm_kscreen`), Sound (`kcm_pulseaudio`), Network (`kcm_networkmanagement`), Bluetooth (`kcm_bluetooth`), Keyboard (`kcm_keyboard`, `kcm_keys`), Mouse/Touchpad (`kcm_mouse`, `kcm_touchpad`), Printers (`kcm_printer_manager`), Accounts (`kcm_users`), Privacy (KDE modules plus preview page), Accessibility (`kcm_access`), Power (`kcm_powerdevilprofilesconfig`, `kcm_screenlocker`).
  - **Privacy page** lists four live KDE privacy KCMs (Recent Files, File Search, User Feedback, Device Actions) behind an explicit `PREVIEW` notice that Mzansi privacy controls arrive with the Mzansi security service in M3. Security, Storage, Mzansi Applications (Wine/sandbox grants) and Updates pages are intentionally absent until their M3–M5 backends exist; nothing is faked.
  - **About Mzansi OS** reads live values at runtime: `os-release` (PRETTY_NAME, VERSION), kernel type/version, CPU architecture, KDE Plasma version from the dpkg status database, session type, host name and user; a footer note labels the image as a development preview.
  - **Honest availability detection**: scans `kcm_*.desktop` in the XDG application directories in priority order, reads each `Exec=` line and checks that its module host (`systemsettings`/`kcmshell6`) resolves to an executable. Unavailable modules stay visible with a "Not installed" badge and fade; clicking one reports an explanatory error toast. The sidebar footer shows "KDE modules available: X of Y".
  - **Launching**: runs the module's own desktop `Exec=` command (e.g. `systemsettings kcm_kscreen`), detached with `QProcess` and `/dev/null` stdio, without a shell; the hub never edits KCM configuration files itself and runs unprivileged.
  - **Search**: `Ctrl+F` / click the search box; results list matching pages and settings modules; Enter opens the first matching page, clicking a module opens it directly. Keyboard focusable sidebar entries, toolbar-less header with "KDE System Settings ↗" fallback, error toast, deep links (`mzansi-settings <page-id>`).
  - **Test flags**: `--page <id>`, `--query <text>`, `--fullscreen` (deterministic UI tests), `--screenshot <file>` (offscreen visual checks).
- **Packaging/integration**: `packaging/mzansi-settings` Debian recipe wired into `scripts/build/dev-repo.sh`; `image/m1/packages.list` adds `mzansi-settings`, `bluedevil`, `print-manager` and `kde-config-screenlocker`; Start default pins, desktop shortcuts and the taskbar layout use Mzansi Settings; package depends on `systemsettings`, Qt Quick QML modules and Noto fonts, recommends the optional KCM backend packages.
- **Docs**: [ADR-0010](../adr/0010-mzansi-settings-hub.md), [`docs/user/MZANSI_SETTINGS.md`](../user/MZANSI_SETTINGS.md), interactive test [`tests/vm/test_settings_hub.py`](../../tests/vm/test_settings_hub.py).

## 4. Defects found and fixed during M2 validation

| Finding | Fix |
| --- | --- |
| The first custom panel did not appear because Plasma 6.6 builds new users' panels from the `defaultPanel` layout template, not the look-and-feel `layout.js` | Hook copies the Mzansi layout over the `defaultPanel` template; ADR-0009 records this as milestone debt that must become versioned packaging before production |
| Start window top clipped: layer-shell bottom margin is applied inside the panel-exclusive area | Reduced bottom margin to 6 px so the window fits above the 46–52 px panel at 1280×800 |
| Task manager showed a blank launcher icon (Discover not installed) | Layout pins Dolphin/Konsole/Mzansi Settings on the Task Manager explicitly via its `launchers` config |
| Breeze action icons did not resolve in the standalone Qt app | Embedded original PNG toolbar icons in the app resource bundle; app icons use the theme provider |
| Wallpaper wordmark overlapped desktop icons | Moved the wordmark/mark to the top-right corner |
| Clicking the Start button showed "PlasmaCore.DataSource is not a type" | Switched the applet to `Plasma5Support.DataSource` (Plasma 6 API) |
| Rebuilt packages at the same version were not reinstalled during `--reuse-rootfs --install-packages` | Builder installs base packages separately and runs install + `--reinstall` for the Mzansi-built packages |
| Launched apps died when Start was opened from the panel applet (SIGPIPE) | `StartBackend::launch` uses a configured `QProcess` with `startDetached()` and `/dev/null` stdio |
| WSLg window launch failed for the VM launcher's first detached attempt | QEMU writes its own PID via `-pidfile`; launcher uses `setsid`; VNC fallback verified |
| Settings QML failed to load: `Invalid property assignment: int expected` | `font.pixelSize` requires integers in Qt Quick; all fractional sizes rounded |
| Settings unit test initially failed on missing fake-host log and a wrong dpkg-row assumption | Tests corrected (log removal is optional; Plasma row is unchanged when dpkg status is unchanged); all 10 pass |
| Start panel-button click intermittently left no menu on this ISO (first attempt failed, rerun passed) | Source hardened after the build: auto-close only after the first activation since shown, 160 → 220 ms timer, one startup info line; **to be re-verified on the next ISO** |

Post-build source fixes not present in the ISO above (will be included in the next build): the Start activation-race hardening, and a one-line Settings error-toast width binding (`root.width` instead of `parent.parent.width`). The Settings error toast path was not exercised by the VM test (all modules were installed), so this does not change the recorded Settings result.

Known non-fatal log noise remains (casper boot-time apt refresh before DNS, optional RTKit/snapd/UPower/portal warnings, SDDM utmpx message). No failed units were recorded in the final boot matrix.

## 5. Not done / limits (does not yet meet "production ready")

- **M2 is not complete:** Mzansi Explorer (spike/ADR + implementation), notification centre / quick-settings customisation acceptance matrix, lock action, file/settings search, jump lists, drag-to-pin, broader theme/icon coverage remain.
- Settings KCMs open in KDE System Settings windows and keep KDE's own visuals; only the hub is Mzansi-branded. Mzansi Security, Storage, Mzansi Applications and Updates settings pages are deferred to M3–M5 with their backends; the Privacy page is a labelled preview.
- The Start panel-click path showed one intermittent failure before passing on rerun; the source hardening needs re-verification in the next ISO. Session power buttons (Log Out/Restart/Shut Down) were not clicked end-to-end in automated tests.
- SDDM greeter visual theme and Plymouth splash visual appearance are still not captured/tested.
- **M1-Q1 remains open:** no clean-from-empty rebuild of the final scripts has been repeated; M2 builds used `--reuse-rootfs --install-packages`.
- **M3–M8 are not started:** no Rust system services, D-Bus/polkit APIs, Wine/EXE/MSI engine, other Mzansi applications, installer, recovery environment, release signing, physical-hardware validation or ARM64 build exist.
- No physical Intel/AMD hardware, USB boot, or ARM64 device validation has been performed. QEMU KVM on this x86_64 host is the only executed platform.
- The `defaultPanel` template override is an image-hook workaround; a Plasma package update could overwrite it until it is replaced by a versioned mechanism.

**Therefore the project is not production ready.** The M1 and M2 evidence above cover only the verified development scope.
