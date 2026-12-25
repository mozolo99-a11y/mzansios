# ADR-0002: Extend KDE Plasma 6 rather than replace the desktop shell

- **Status:** Accepted for planning (validated at gates G2 and G5)
- **Date:** 2026-12-25
- **Owners:** Desktop engineering, UX/design

## Context

The desktop must feel familiar to Windows 10 users, with a custom Start menu, taskbar, system tray, notification centre, quick settings, Explorer, Settings and consistent Mzansi branding. Rebuilding a full Wayland compositor, panel, notification daemon and settings stack would duplicate mature KDE infrastructure and increase security and maintenance risk. The project also requires C++ and QML with Qt 6 and KDE Frameworks.

## Decision

1. Keep **Plasma 6 (`plasmashell`, KWin, KRunner, Plasma workspaces)** as the desktop foundation. Mzansi delivers a branded global theme, panel layout, SDDM theme, Plymouth theme and desktop defaults as packages.
2. Build **Mzansi Start** as a C++/QML Plasma applet integrated with Plasma's application, favourites, recent-use and session/power services. It must not shell out to arbitrary commands.
3. Implement the Windows-style taskbar, system tray, notification centre and quick settings by configuring/theming Plasma components first. Build custom applets only where the M2 acceptance matrix identifies a concrete functional or visual gap; record each fork/custom component and its upstream-tracking cost.
4. **Mzansi Settings** is a branded hub over existing KDE System Settings KCMs and standard D-Bus services (NetworkManager, BlueZ, PipeWire, UPower, AccountsService, etc.), plus Mzansi KCMs for privacy, security, storage, applications and updates. Every required settings area must be mapped to a working module and tested.
5. **Mzansi Explorer** reuses KDE's file-handling stack (KIO, Solid, KFilePlacesModel, Ark, Baloo/KRunner search as appropriate) and respects Linux ownership and permissions. Before implementation, an M2 spike compares (a) building a dedicated C++/QML Explorer on those libraries with (b) deriving from Dolphin under GPL and rebranding. The spike records its choice in a new ADR; no raw shell command is used for file operations.
6. All branding, icons, cursors, wallpapers and sounds are original or covered by a reviewed license. No Microsoft assets are copied.

## Consequences

- Mzansi remains compatible with KDE's Wayland session, accessibility stack, input methods and upstream fixes, but must test applets/themes against each Plasma 6 update.
- The "custom taskbar" is a Mzansi-controlled panel experience, not a from-scratch shell. Where Plasma falls short of the required UX, a measured custom applet is built.
- Mzansi Settings coverage depends on packaging and testing the relevant KCMs; missing KCMs are a delivery gap, not something to hide behind a hub.
- A Dolphin-derived Explorer would bring GPL obligations and upstream merge work; a standalone KIO app brings more original engineering. The M2 spike must weigh both against the full requirement list.

## Alternatives considered

- **Replace `plasmashell` with a new Mzansi shell:** rejected for scope, security surface and maintenance; would duplicate compositor, tray, notifications and session plumbing.
- **Only apply a colour scheme:** rejected; it would not deliver the custom Start/taskbar or the required Explorer and Mzansi applications.
- **Qt Widgets-only desktop:** rejected; QML/C++ is required for new desktop components and better matches Plasma integration.

## Validation and exit gates

- G2: live desktop acceptance matrix for Start, taskbar, tray, notifications, quick settings, virtual desktops, Explorer requirements, Settings coverage, branding originality and accessibility basics.
- G5/G7: re-test after each Plasma/KF6 update and on the release candidate.
