# ADR-0009: Mzansi Start as a standalone Qt 6/QML app with a minimal Plasma applet

- **Status:** Accepted for M2 desktop foundation (validated in QEMU on 2026-12-26)
- **Date:** 2026-12-26
- **Owners:** Desktop engineering, UX/design

## Context

M2 requires a Windows 10-style Start menu with a custom Mzansi look. The default Plasma panel uses Kickoff, which cannot be visually transformed into the intended experience by theming alone. Two broad options existed:

1. Build a full Plasma containment/applet replacement with all menu logic inside `plasmashell`; or
2. Build the menu as a standalone Qt application and integrate it into the panel through a very small applet with a robust launcher.

The first option ties the UI lifecycle to `plasmashell`, complicates visual iteration, and makes the fallback/error behaviour of a large QML feature part of the desktop shell process. The standalone option can use Wayland layer-shell for correct placement, is independently testable offscreen and in a VM, and has a narrow failure surface: if the menu app fails, the panel and desktop remain usable.

## Decision

1. **Application:** implement `mzansi-start` as a C++20 / Qt 6 / QML application in `desktop/mzansi-start/`, packaged as `mzansi-start`.
   - QML UI uses pure Qt Quick primitives (no Qt Quick Controls style dependency) with the resources embedded in the binary (`resources.qrc`).
   - Original PNG/SVG toolbar icons are embedded; application icons are resolved through a `QQuickImageProvider` backed by `QIcon::fromTheme` with `breeze`/`hicolor` and the Mzansi mark as fallback.
   - Backend scans XDG desktop entries in priority order, applies `NoDisplay`/`Hidden`/`OnlyShowIn`/`NotShowIn`/`TryExec` rules, removes field codes and launches via `QProcess::startDetached` without a shell.
   - Pinned/recent state is stored per user in `~/.config/mzansi-startrc`. Default pins are Dolphin, Konsole and System Settings.
   - Session power actions use the KDE `org.kde.Shutdown` D-Bus service (`logout`, `logoutAndReboot`, `logoutAndShutdown`). Settings opens `systemsettings.desktop` through the normal launch path.
   - On Wayland, `LayerShellQt::Window` attaches the window as an overlay anchored left+bottom with a small margin above the panel's exclusive zone, exclusive keyboard interactivity and scope `mzansi-start`. Non-Wayland platforms fall back to a normal window.
   - A per-UID local socket provides single-instance toggle behaviour: the panel button closes an open menu by signalling the existing process, otherwise it launches a new one.
2. **Panel integration:** ship a minimal Plasma QML applet `org.mzansi.start` (`data/plasmoid/`). It draws the Mzansi mark and uses `Plasma5Support.DataSource` with the `executable` data engine to launch the fixed command `mzansi-start` on click. It holds no menu logic.
3. **Default layout:** Plasma 6.6 builds a new user's panel from the `defaultPanel` layout template rather than from the look-and-feel's `layout.js`. For this milestone, the image hook copies the Mzansi layout (`org.mzansi.desktop/contents/layout.js`) over `/usr/share/plasma/layout-templates/org.kde.plasma.desktop.defaultPanel/contents/layout.js` and pre-applies the Mzansi look-and-feel into `/etc/skel`. The layout uses the Mzansi Start button, pager, labelled Task Manager with Dolphin/Konsole/System Settings pinned, system tray, digital clock and Show Desktop.
4. **Desktop shortcuts:** the live hook installs trusted `.desktop` shortcuts for Mzansi Start, Dolphin, Konsole and System Settings into `/etc/skel/Desktop`.
5. **Fallback behaviour:** the small applet and the standalone menu are not in the boot path. A failure in the menu or its applet must not prevent Plasma, native applications or files from working.

## Consequences

- The menu can be unit-tested (desktop entry parsing) and visually tested offscreen (`--screenshot`) and interactively in QEMU (`tests/vm/test_start_menu.py`) without modifying `plasmashell`.
- Overriding the `defaultPanel` template is an image-hook workaround, not a packaged long-term mechanism. A future milestone should deliver the layout through a versioned Mzansi package/hook that survives `plasma-desktop-data` upgrades, and validate it on every Plasma update.
- The panel button depends on the `Plasma5Support` executable data engine. This was verified in the live image; if a future Plasma release removes the engine, replace it with a narrow D-Bus activation service or a `KIO::ApplicationLauncherJob` bridge.
- Session actions were not clicked end-to-end in automated tests because they terminate the live VM; they need manual/VM lifecycle tests before production.
- Mzansi Start is not yet a full Windows 10 Start replacement: no file/settings search, jump lists, tiles, lock action, drag-to-pin or keyboard shortcut yet.

## Alternatives considered

- **Restyle Kickoff:** rejected; cannot deliver the custom structure and look cleanly.
- **Full Plasma containment replacement:** rejected for M2; higher coupling and risk.
- **Electron/Web UI:** rejected; violates the C++/QML desktop technology requirement and adds footprint.
- **Direct `.desktop` icon that just opens Kickoff:** rejected; does not provide a custom Start menu.

## Validation and exit gates

- C++ unit tests for desktop entry parsing, quoting and field-code expansion (`test_desktopentry`, passing).
- Offscreen QML render check (`--screenshot`, no QML errors).
- Interactive QEMU test `tests/vm/test_start_menu.py`: clicks the taskbar Start button, verifies `mzansi-start` is running, captures the menu and search state, types `dolphin` + Enter, verifies Dolphin is running, and captures the resulting desktop. Results are recorded in `docs/testing/M2_TEST_REPORT.md`.
- Regression: the full live boot/QEMU matrix must still pass with Mzansi Start installed and the custom panel layout active.
