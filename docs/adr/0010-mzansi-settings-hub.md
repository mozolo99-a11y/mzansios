# ADR-0010: Mzansi Settings as a curated hub over KDE control modules

- **Status:** Accepted for the M2 settings slice (validation evidence in [M2_TEST_REPORT.md](../testing/M2_TEST_REPORT.md))
- **Date:** 2026-12-26
- **Owners:** Desktop engineering, UX/design

## Context

The M2 plan (section 6.3) makes the settings coverage matrix contractual: every row must map to a packaged, working module tested in M2/M5, and missing or read-only items must be labelled rather than silently disappearing. Rows due in M2 are Display, Sound, Network, Bluetooth, Keyboard, Mouse, Touchpad, Printers, Accounts, Privacy (KDE modules + a Mzansi privacy page), Accessibility and Power management. Rows due in M3-M5 (Security, Storage, Applications for Wine/sandbox grants, Updates) have no backends yet.

KDE Plasma already ships working control modules (KCMs) behind `systemsettings` for every M2 row, plus the KCM backends for Bluetooth (`bluedevil`), printers (`print-manager`) and screen locking (`kde-config-screenlocker`) that were not in the M1 package list. Re-implementing those controls in a Mzansi process would duplicate privileged configuration code, diverge from upstream fixes and create a second source of truth. Shipping a bare `systemsettings` entry would not give the Mzansi desktop a branded, coherent settings experience or honest labelling of what is not installed.

## Decision

1. **Application.** Implement `mzansi-settings` as a C++20 / Qt 6 / QML application in `desktop/mzansi-settings/`, packaged as `mzansi-settings`. The QML uses pure Qt Quick primitives (no Qt Quick Controls dependency), embeds its catalog and original PNG icons (generated from checked-in SVG sources) in the binary, and presents a branded hub with a sidebar of groups and pages, a settings search box (`Ctrl+F`, Enter opens the first page hit), "Not installed" labels on unavailable modules, an About page and a clearly marked Privacy preview.
2. **Catalog.** The hub's pages and modules are data in `data/catalog.json` (compiled into the binary as a Qt resource and validated on load). For the M2 slice the catalog contains 16 pages and 39 KDE modules covering Display, Sound, Network, Bluetooth, Keyboard, Mouse & Touchpad, Printers, Users, Power, Region & Language, Appearance, Notifications, Accessibility, Applications and Privacy. The Privacy page carries a visible `PREVIEW` notice stating that Mzansi privacy controls arrive with the Mzansi security service in M3; its listed KCMs are live. The About page reads `os-release`, the kernel, the Plasma package version from the dpkg status database and session/user details at runtime.
3. **No faked rows.** Pages for rows whose Mzansi backends do not exist yet (Security, Storage, Applications/Wine permissions, Updates) are intentionally absent. They are added in M3-M5 when the corresponding service exists and can be tested, never as placeholder controls. The catalog validation test enforces that every listed module id is a real `kcm_*` module and that the M2 coverage matrix ids are present.
4. **Availability detection.** At startup and on refresh the backend scans `kcm_*.desktop` files in the standard XDG application directories (highest priority first), reads each `Exec=` line and checks that its module host (`systemsettings` or `kcmshell6`) resolves to an executable. A module is available only when both exist. Unavailable modules stay visible with a "Not installed" badge and fade; clicking one yields an explanatory error toast. No module is hidden.
5. **Launching.** Opening a module executes that module's own desktop `Exec=` command through the KDE host, detached with `QProcess` and `/dev/null` stdio so a child can never inherit a pipe from a launcher. No shell is invoked and the hub never edits KCM configuration files itself. KDE System Settings' single-instance behaviour applies once it is running. `mzansi-settings <page-id>` deep links a page; `--fullscreen` exists for deterministic UI tests and `--screenshot` for offscreen visual checks.
6. **Integration and packaging.** The live hook and the look-and-feel/taskbar layout replace the System Settings shortcut with Mzansi Settings (Start default pins, desktop shortcuts, taskbar launcher). `image/m1/packages.list` adds `mzansi-settings`, `bluedevil`, `print-manager` and `kde-config-screenlocker`; the package depends on `systemsettings`, Qt Quick QML modules and Noto fonts, and recommends the optional KCM backend packages.
7. **Failure isolation.** The hub is an unprivileged user application with no daemon and no boot-path role. If it fails or a KCM backend is absent, Plasma, KDE System Settings, native applications and files are unaffected.

## Consequences

- The M2 settings matrix is met by real upstream KCMs surfaced through a branded hub; the Mzansi-specific settings pages (Security, Storage, Applications, Updates) remain openly deferred to M3-M5 with their backends.
- Standard KCM pages keep KDE's own UI inside System Settings windows; restyling their internals and adding Mzansi-specific KCMs are follow-up work, not claimed here.
- The catalog is versioned data, so adding a module or Mzansi page later is a small JSON change plus tests rather than UI rework.
- Tests cover catalog integrity, M2 coverage, honest availability reporting, directory priority, launching through a fake host, deep links, live About data and malformed-catalog rejection, in addition to the interactive live-VM test.

## Alternatives considered

- **Embed KCMs in-process** (KPlugin/QML loader inside a custom shell): rejected for M2 because it couples the hub to KCM ABI/in-process assumptions, widens the failure surface and duplicates System Settings' module hosting.
- **Re-implement settings pages in Mzansi QML**: rejected because it duplicates privileged configuration logic, drifts from upstream fixes and creates a second source of truth for hardware/network state.
- **Ship stock System Settings only**: rejected because it gives no Mzansi settings identity, no coverage matrix with honest availability labels, no settings search across the Mzansi desktop and no place to land the Mzansi pages when M3-M5 services arrive.
- **Show placeholder Security/Storage/Updates pages now**: rejected by the project rule against faked or stubbed functionality presented as working.
