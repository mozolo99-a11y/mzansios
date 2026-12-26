# Mzansi Settings

Mzansi Settings is the settings hub of Mzansi OS 0.1.0 (development preview). It brings the normal KDE settings together in one branded window, shows searchable pages for each area of the system, and opens the real KDE control module for every setting it lists.

## Opening Mzansi Settings

- **Mzansi Start:** open the menu and choose **Mzansi Settings** (it is pinned by default).
- **Taskbar:** click the Mzansi Settings icon next to Dolphin and Konsole.
- **Desktop:** double-click the **Mzansi Settings** shortcut.
- **Terminal (optional):** run `mzansi-settings` or deep-link a page with `mzansi-settings <page-id>`, for example `mzansi-settings display` or `mzansi-settings about`.

## Pages

| Group | Page | What it opens |
| --- | --- | --- |
| System | Display | Display Configuration (arrange monitors, resolution, scaling, orientation), Night Light |
| System | Sound | Sound Devices & Volume (outputs, inputs, profiles) |
| System | Network & Internet | Wi-Fi & Networking (Wi-Fi, wired, VPN, proxy) |
| System | Bluetooth | Bluetooth Devices (adapter, pairing, trusted devices) |
| System | Keyboard | Keyboard layouts and key repeat, Shortcuts |
| System | Mouse & Touchpad | Mouse, Touchpad, Drawing Tablet, Game Controller |
| System | Printers | Printers (add/remove printers, drivers, print jobs) |
| System | Users | User Accounts (name, avatar, password, other accounts) |
| System | Power | Power Management (power profiles, suspend, battery actions), Screen Locking |
| System | Region & Language | Region & Language (language, formats, time zone), Date & Time |
| Personalisation | Appearance | Global Theme, Colours, Plasma Style, Wallpaper, Icons, Cursors, Fonts, Application Style, Window Decorations, Desktop Effects, Splash Screen, Animations |
| Personalisation | Notifications | Notifications, Quick Settings layout |
| Personalisation | Accessibility | Screen reader, magnifier, screen filters, keyboard and mouse aids |
| Personalisation | Applications | Default Applications, File Associations, Autostart |
| Mzansi OS | Privacy | Recent Files, File Search (Baloo), User Feedback, Device Actions - **preview** of where Mzansi privacy controls will live |
| Mzansi OS | About Mzansi OS | Live version, kernel, architecture, Plasma version, session, host name and user |

## How it works

- **Search:** click the search box (or press `Ctrl+F`) and type, for example, `wifi`, `sound`, `bluetooth` or `theme`. Results list matching pages and individual settings modules. Press Enter to open the first matching page, or click a module to open it directly. `Esc` clears the search.
- **Opening a setting:** click a module card. Mzansi Settings starts the same KDE control module that KDE System Settings uses (`systemsettings kcm_*`); changes are made and stored by KDE, not by Mzansi Settings itself. The **KDE System Settings ↗** button opens the full KDE System Settings window for anything not listed in the hub.
- **"Not installed" labels:** Mzansi Settings checks which control modules are actually present on the running system and whether their KDE host program exists. A module that is missing stays visible with a **Not installed** badge instead of silently disappearing; clicking it shows a message explaining that it is not installed. The footer shows how many modules are available (for example "KDE modules available: 39 of 39").
- **Deep links:** `mzansi-settings <page-id>` opens a page directly. Page ids are the lowercase names shown in the table above: `display`, `sound`, `network`, `bluetooth`, `keyboard`, `mouse`, `printers`, `users`, `power`, `region`, `appearance`, `notifications`, `accessibility`, `apps`, `privacy`, `about`. An unknown id falls back to the first page.

## Current limits (development preview 0.1.0)

- Mzansi Settings is a live-image preview, not a production component. It is an unprivileged user application: it never runs as root, never edits KCM configuration files directly and does not run as a daemon. If it exits, the rest of the desktop and KDE System Settings keep working.
- KCM pages open in KDE System Settings' own windows and keep KDE's styling; only the hub is Mzansi-branded.
- The **Privacy** page is labelled **PREVIEW**. Its four KDE modules work today; the Mzansi privacy controls that will use the Mzansi security service arrive in milestone M3.
- Settings areas whose Mzansi backends do not exist yet are deliberately **not listed** as placeholders: Security, Storage (SMART/UDisks), Mzansi Applications (Wine apps, sandbox grants) and Updates arrive with milestones M3-M5.
- All changes are per-user or system defaults as provided by the underlying KDE module; Mzansi OS 0.1.0 does not yet include an installer or persistent installed system.
