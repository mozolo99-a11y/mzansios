# Mzansi Start

Mzansi Start is the Mzansi OS application menu. It is a Qt 6 / QML application with a native Plasma panel button (`org.mzansi.start`). It is the first working Mzansi desktop application and the foundation for the Milestone 2 desktop experience.

## Opening and closing

- Click the Mzansi logo button at the far left of the taskbar, or double-click the **Mzansi Start** shortcut on the desktop.
- Click the button again (or press **Esc**) to close the menu. Launching an application also closes it.
- A single-instance socket (`mzansi-start-<uid>`) makes the panel button toggle the menu rather than opening duplicates.

On Plasma Wayland, Mzansi Start attaches through `LayerShellQt` as an overlay layer anchored to the lower-left, just above the taskbar. On X11/fallback platforms it is positioned at the lower-left of the available screen area.

## Using the menu

| Area | Behaviour |
| --- | --- |
| Header | Mzansi OS wordmark, current user's full name/username/hostname and initials, and a close button |
| Search | Type part of an application's name, generic name, comment, keywords or categories. Results update immediately. |
| Pinned | Cards for pinned applications. Left-click launches; right-click pins/unpins. Stars in the All Applications list toggle pinning too. |
| Recent | Chips for the five most recently launched applications (tracked after the first launch). |
| All Applications | Alphabetical sectioned list of installed `.desktop` applications. Left-click launches; right-click toggles pinned. |
| Footer | **Settings** opens KDE System Settings; **Log Out**, **Restart** and **Shut Down** use the KDE session service (`org.kde.Shutdown`). |

### Keyboard

- Typing filters the menu as soon as it opens.
- **Down** moves focus from the search field into the application list; **Up/Down** navigate; **Enter** launches the highlighted application.
- **Enter** in the search field launches the first matching application.
- **Esc** closes the menu.

### Default pinned applications

`mzansi-explorer.desktop` (Mzansi Explorer file manager), `org.kde.konsole.desktop` (Konsole), `mzansi-settings.desktop` (Mzansi Settings) and `systemsettings.desktop` (KDE System Settings). Dolphin remains installed and searchable. Pinned and recent state is stored per user in `~/.config/mzansi-startrc`.

## Application discovery

Mzansi Start reads freedesktop.org desktop entries from:

1. `~/.local/share/applications` (user overrides)
2. `/usr/local/share/applications`
3. `/usr/share/applications`
4. Flatpak exports under `~/.local/share/flatpak/exports/share/applications` and `/var/lib/flatpak/exports/share/applications`

Entries are skipped when they are not `Type=Application`, are `NoDisplay=true`/`Hidden=true`, are excluded for KDE by `OnlyShowIn`/`NotShowIn`, or whose `TryExec` binary is unavailable. Higher-priority directories mask lower-priority entries with the same desktop file id (including hiding a system entry with a user override).

## Launching applications

- `Exec=` values are parsed directly into argv (quoted arguments and escape handling) and launched with `QProcess::startDetached`; **no shell is invoked**.
- Field codes (`%f`, `%F`, `%u`, `%U`, `%d`, `%D`, `%n`, `%N`, `%i`, `%v`, `%m`) are removed; `%c` expands to the application name, `%k` to the desktop file path, and `%%` to `%`.
- `Terminal=true` entries are wrapped with Konsole (`konsole -e …`); if Konsole is unavailable the app reports an error instead of running invisibly.
- `Path=` is used as the working directory when it exists, otherwise the user's home directory.

## Desktop and panel integration (M2 foundation)

- The Mzansi panel layout (`org.mzansi.desktop/contents/layout.js`) replaces the default Kickoff button with the Mzansi Start Plasma applet, keeps the virtual-desktop pager, adds a labelled Task Manager, system tray, clock and Show Desktop, and pins Mzansi Explorer, Konsole and Mzansi Settings.
- Default desktop shortcuts are created for new live users: **Mzansi Start**, **Mzansi Explorer**, **Konsole** and **Mzansi Settings**.
- The Mzansi logo icon is provided by the original `mzansi-theme` package.

## Current limits and testing notes

- Mzansi Start is part of the live image and the M2 desktop foundation; it is not yet a complete Windows 10 Start replacement (no settings search provider, no file search, no tiles/jumplists, no lock-screen action).
- Session actions are implemented against the KDE `org.kde.Shutdown` D-Bus service, but were not clicked end-to-end in an automated VM test (clicking Shut Down/Restart would terminate the test VM). Verify these manually before relying on them.
- The interactive VM test [`tests/vm/test_start_menu.py`](../../tests/vm/test_start_menu.py) clicks the taskbar button in a live QEMU VM, captures the menu, types `dolphin`, presses Enter, and verifies that Dolphin is running. It requires an ISO containing the Mzansi Start package and the patched panel layout.

## Development

```bash
cmake -S desktop/mzansi-start -B build-mzansi-start -G Ninja -DBUILD_TESTING=ON
cmake --build build-mzansi-start
ctest --test-dir build-mzansi-start --output-on-failure
# offscreen visual snapshot (test mode):
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software ./build-mzansi-start/mzansi-start --screenshot start.png
```

Packaging lives in [`packaging/mzansi-start`](../../packaging/mzansi-start) and is built by `scripts/build/dev-repo.sh`.
