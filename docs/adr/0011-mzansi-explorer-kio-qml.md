# ADR-0011: Mzansi Explorer as a dedicated KIO/Solid/Baloo desktop application

- **Status:** Accepted for the M2 Explorer slice (validation evidence in [M2_TEST_REPORT.md](../testing/M2_TEST_REPORT.md))
- **Date:** 2026-12-26
- **Owners:** Desktop engineering, UX/design

## Context

The M2 plan (work package M2.5, exit criterion G2.3) requires a file manager covering home, desktop, documents, downloads, pictures, music and videos, external and network locations, search, properties, archive handling, file associations and permission errors, reusing KIO/Solid/Ark/Baloo. The plan asks for a time-boxed A/B spike and an ADR before full implementation:

- **Option A:** a dedicated C++/QML Explorer on KIO/Solid/Ark/Baloo with no Dolphin fork.
- **Option B:** a Dolphin-derived application under GPL with Mzansi branding and a long-term upstream sync plan.

A file manager is the most-used desktop application after the shell; it must look like the rest of the Mzansi desktop, must never run with elevated privileges, must handle every failure (permission denied, unreachable network host, missing worker) with an honest message, and must reuse KDE's mature I/O stack rather than re-implementing protocol handling.

## Spike results (2026-12-26)

The spike built and exercised Option A on the builder host (Ubuntu 26.04, KF6 6.24, Qt 6.10.2) against a sandbox home directory, using `libkf6kio-dev`, `libkf6solid-dev` and `libkf6baloo-dev`:

| Capability | Spike outcome |
| --- | --- |
| Local listing via `KIO::ListJob` + `KFileItem` | Works; `KFileItem(entry, dirUrl, false, true)` gives correct child URLs, MIME types, icons, sizes, timestamps, permissions and owner. Dot entries are excluded with `ListFlag::ExcludeDotAndDotDot`. |
| Places and devices via `KFilePlacesModel` (Solid/udisks2) | Works headless: Home, Desktop, Documents, Downloads, Music, Pictures, Videos, Trash, Remote (Network) and Recent groups appear; hidden places are skipped; device eject/setup requests map to `requestEject`/`requestSetup`. |
| Navigation, history, breadcrumbs, typed locations (`~`, local path, `file://`, remote URLs) | Works. |
| File operations via KIO jobs (`mkdir`, `rename`, `copy`, `move`, `trash`, `delete`) | Work headless, including Trash under `$XDG_DATA_HOME/Trash`; errors surface as KJob error text. |
| Baloo search | `Baloo::Query::toSearchUrl()` produces the `baloosearch:` URL; on a host without a running index the worker returned no results, so a bounded recursive `KIO::listRecursive` filename scan is used as fallback (max 300 results, hidden files skipped, results carry file name + parent location). |
| Property sheet | Built from `KFileItem` data (name, MIME/comment, location, size, modified, permissions, owner/group, link target, URL, hidden flag) with no elevated code and no extra plugins. |
| Unit tests | 10 QtTest functions cover listing, hidden files, navigation/history/errors, archive/type classification, create/rename/copy/cut/paste/trash/delete, properties, search + containing folder + back, places, and invalid/remote rejections. |

`kio-extras` (sftp, smb, mtp, archive workers), `ark`, `kate`, `gwenview`, `unzip`, `zip` and `kio-fuse` are thin runtime additions; none changes the architecture. Option B was not pursued: forking Dolphin would import a large Qt Widgets/KParts codebase, GPL obligations and a permanent upstream-merge burden for a feature set that KIO already exposes to a much smaller QML application.

## Decision

1. **Application.** Implement `mzansi-explorer` as a C++20 / Qt 6 / Qt Quick application in `desktop/mzansi-explorer/`, packaged as `mzansi-explorer 0.1.0`. The QML uses pure Qt Quick primitives and embedded original PNG toolbar icons; application/place/file icons come from a `QQuickImageProvider` over `QIcon::fromTheme` with Breeze/hicolor. No Dolphin fork, no KParts and no shell invocation.
2. **Backend boundary.** `ExplorerBackend` owns all KIO/Solid/Baloo usage and exposes plain Qt properties/invokables to QML: current URL, entries, places, breadcrumbs, history flags, loading/error/status, clipboard, search state and typed operations. Every long-running action is a KIO job whose result is reported through `errorMessage` (also logged with `qWarning`) and `operationFinished`.
3. **Locations and devices.** Sidebar places come from `KFilePlacesModel` (grouped as Places, Remote, Recent, Devices, Removable devices, Tags); clicking a place that needs setup calls `requestSetup()` (mount via Solid/udisks2) before navigating; ejectable devices expose an eject action. Typed locations go through `QUrl::fromUserInput` with `~` expansion, so local paths, `file://`, `remote:/`, `smb://`, `sftp://`, `mtp:` and `archive`-backed URLs all reach the matching KIO worker. Missing workers and unreachable hosts produce explicit error messages; permission-denied KIO errors map to a dedicated "Permission denied" message.
4. **Files.** Double-click/Enter opens folders in-app and hands files to the default application through `KIO::OpenUrlJob` with `setRunExecutables(false)` and `setShowOpenOrExecuteDialog(false)`; `inode/directory` defaults to Mzansi Explorer via `/etc/xdg/mimeapps.list` shipped in `mzansi-theme`, with `kate`, `gwenview` and `ark` as defaults for text, images and archives. Archives are opened through their default application (Ark); browsing inside an archive inside Mzansi Explorer is not claimed in M2.
5. **Search.** Searching runs from the current local folder: a `Baloo::Query` with the current folder as scope and a 300-result limit is sent to the `baloosearch` KIO worker; if the index answers with no items (indexer not ready, disabled, or unsupported query), the backend falls back to a bounded recursive KIO filename scan of the same folder. Remote folders report honestly that search is local-only. Search results show the file name and parent location, can open the containing folder, and are recorded in history so Back returns to the origin folder.
6. **File operations.** New folder, rename, copy/cut/paste, Move to Trash and Delete permanently are implemented as KIO jobs on the selected URLs; validation rejects empty or slash-containing names, empty selections and paste outside local folders before any job starts. Permanent delete requires explicit confirmation in the UI and is separate from Trash.
7. **Packaging and desktop integration.** `image/m1/packages.list` adds `mzansi-explorer`, `kio-extras`, `kio-fuse`, `ark`, `kate`, `gwenview`, `unzip`, `zip`. Start pins, taskbar launchers and new-user desktop shortcuts use Mzansi Explorer in place of Dolphin (Dolphin stays installed as an upstream fallback and for the existing Start-menu regression test). `scripts/build/dev-repo.sh` builds the new deb.

## Consequences

- Mzansi Explorer reuses KDE's I/O, device and indexing infrastructure through a small, testable Qt/QML application; a failure in it cannot affect Plasma, the session or files.
- The M2 Explorer requirement list is covered by components that can each be demonstrated in QEMU: local places, typed remote/network URLs, error handling, search, properties, archive/default-app opening (Ark/Kate/Gwenview) and file operations. Visual evidence and the interactive VM test are recorded in the M2 test report.
- Mzansi Explorer is a single-window, list-view file manager in M2 (no tabs, split view, thumbnail grid, drag-and-drop or in-app archive browsing); these are UX refinements, not hidden placeholders.
- `kio-extras`, `ark`, `kate` and `gwenview` add packages and ISO size; they are standard Ubuntu archive packages, not Mzansi forks.
- Because the application links KF6 KIO/Solid/Baloo, the builder needs `libkf6kio-dev`, `libkf6solid-dev` and `libkf6baloo-dev`; runtime worker availability (not just libraries) is part of what the tests probe.

## Alternatives considered

- **Dolphin fork under GPL (Option B):** rejected for M2. It would import a large Qt Widgets/KParts application, GPL source obligations and ongoing upstream merges, while KIO/Solid/Baloo already expose the needed capabilities to a dedicated QML front end.
- **Stock Dolphin only:** rejected as the Mzansi file manager because it does not provide the Mzansi desktop identity, the dedicated error/availability reporting exercised here, or a small surface for later M3–M6 integration (permissions, Wine app folders, recovery locations).
- **Re-implementing file I/O/protocols in Rust/Qt:** rejected; duplicating SMB/SFTP/MTP/archive/trash semantics would be unsafe and far outside M2.
- **Embedding Ark parts or KIO widgets:** rejected to avoid pulling Qt Widgets/KParts into the QML application in M2; default-app opening through Ark keeps archive handling upstream and honest.
