# Mzansi Explorer

Mzansi Explorer is the file manager of Mzansi OS 0.1.0 (development preview). It browses local folders, removable devices, network locations and default applications through KDE's KIO/Solid/Baloo infrastructure, inside a Mzansi-branded window.

## Opening Mzansi Explorer

- **Mzansi Start:** open the menu and choose **Mzansi Explorer** (pinned by default, replacing Dolphin in the pinned row).
- **Taskbar:** click the Mzansi Explorer icon next to Konsole and Mzansi Settings.
- **Desktop:** double-click the **Mzansi Explorer** shortcut.
- **Folders and places:** opening a folder from the desktop or another application uses Mzansi Explorer as the default file manager (`inode/directory=mzansi-explorer.desktop` in `/etc/xdg/mimeapps.list`).
- **Terminal (optional):** `mzansi-explorer [location]`, for example `mzansi-explorer ~/Documents`, `mzansi-explorer smb://server/share`, `mzansi-explorer archive.tar` (archives open in Ark), or `mzansi-explorer --fullscreen` for kiosk-style use.

## Window layout

- **Top bar:** back, forward, up, refresh and home buttons; a **breadcrumb location bar** that turns into an editable URL/path field when clicked (or after `Ctrl+L`); and a **Search this folder** box on the right.
- **Sidebar:** your user card at the top, then **Places** (Home, Desktop, Documents, Downloads, Music, Pictures, Videos, Trash), **Remote** (Network and any configured remote places), **Recent** saved searches, **Devices** / **Removable devices** from Solid/udisks2 (with an eject button when allowed) and **Tags** when available. Clicking a device that is not set up yet asks Solid to mount/prepare it first.
- **Toolbar:** **New folder**, **Terminal here** (opens Konsole in the current local folder), **Show hidden** (or `Ctrl+H`) and a **Paste** button that appears while the clipboard holds copied or cut items.
- **File list:** folders first, then files, sorted by name; columns for name, size and modified time; icons from the Breeze icon theme.
- **Status bar:** item/folder/file counts or search result counts, selection count and clipboard state.

## Working with files

| Action | How |
| --- | --- |
| Open a folder | Double-click it or select it and press `Enter` |
| Open a file | Double-click it or press `Enter`; the file goes to its default application (for example Kate for text, Gwenview for images, Ark for archives) with executables not auto-run |
| Go back / forward / up | Toolbar arrows, `Alt+Left` / `Alt+Right` / `Alt+Up`, or `Backspace` for up |
| Refresh | Toolbar refresh button or `F5` |
| Type a location | Click the location bar or press `Ctrl+L`; enter a local path (`~`, `/home/mzansi/Documents`), a URL (`remote:/`, `smb://server/share`, `sftp://user@host/path`, `mtp:/`) and press `Enter`; `Esc` cancels |
| New folder | **New folder** button; the dialog rejects names containing `/` |
| Rename | Select one item, press `F2` or right-click → **Rename…** |
| Select multiple | `Ctrl+click` toggles items; `Ctrl+A` selects all; `Ctrl+click` on the empty list clears |
| Copy / cut / paste | `Ctrl+C` / `Ctrl+X` on the selection, open the destination folder, press `Ctrl+V` or click **Paste** |
| Move to Trash | Right-click → **Move to Trash**; the item goes to the XDG Trash |
| Delete permanently | `Delete` or right-click → **Delete permanently…**; requires confirmation and does not use Trash |
| Properties | Right-click → **Properties**; shows name, type/MIME, location, size, modified time, permissions, owner/group, link target and URL |
| Search this folder | Type in the search box and press `Enter`; results show the file name and its parent folder. Click a result to select it, `Enter` to open it, or right-click → **Open containing folder**. `Esc` clears the search; Back returns to the folder you searched from |

Press `Enter` in the search box to start the search; the file list then takes keyboard focus, so selecting the first result and pressing `Enter` opens it.

## Search

Search starts in the current folder. For local folders, Mzansi Explorer first asks the Baloo desktop index for matches scoped to that folder (up to 300 results). If the index has no answer yet (for example right after login while indexing is still running, or when indexing is disabled), it falls back to a bounded filename scan of the folder and its subfolders through KIO, hiding hidden files and stopping at 300 matches. Search is available in local folders only; searching inside a remote location reports that honestly.

## Archives, file associations and permissions

- Archives (`.zip`, `.tar`, `.tar.gz`, `.7z`, …) are shown with their archive icon and open in **Ark** (installed with the desktop), where they can be viewed and extracted. Mzansi Explorer itself does not embed an archive browser in this preview.
- Text files open in **Kate**, image files in **Gwenview**, and other types use the application registered for their MIME type. Defaults live in `/etc/xdg/mimeapps.list` and can be changed with **Mzansi Settings → Applications → Default Applications / File Associations**.
- When a folder or file cannot be read (for example `/root` as the normal user), Mzansi Explorer shows a **Permission denied** banner and logs the reason; it never asks for or uses root privileges. Unreachable network hosts, missing KIO workers and failed operations are reported in the same banner with the KIO error text, and the previous listing stays usable after closing the banner.

## Current limits (development preview 0.1.0)

- Single window, list view only: no tabs, split view, thumbnail grid, drag-and-drop, or tree view yet.
- Copy/move does not silently overwrite an existing name; KIO reports the conflict as an error, so rename or remove the existing item first.
- Archive handling is delegated to Ark; browsing inside an archive inside Mzansi Explorer is not implemented.
- Network places are reached through KIO URLs (`remote:/`, `smb://`, `sftp://`, `mtp:/`); there is no separate "add network folder" wizard in Explorer (KDE's network settings and remote places remain available).
- Removable devices are mounted through Solid/udisks2; if a desktop session has not auto-mounted a device, clicking its sidebar entry requests setup first, and eject is offered only where udisks2 allows it.
- Mzansi Explorer is a live-image preview component, not a production file manager; it is an unprivileged user application with no daemon and no boot-path role.
