// Mzansi OS default panel layout for new live users.
//
// Derived from Plasma's org.kde.plasma.desktop.defaultPanel layout template
// (GPL-2.0-or-later KDE template) and customised for Mzansi OS: a 46 px
// Windows-style taskbar with the Mzansi Start button, virtual-desktop pager,
// labelled Task Manager, system tray, clock and Show Desktop.
var panel = new Panel
var panelScreen = panel.screen

// A fixed, comfortable taskbar height for the default 1x scale; Plasma scales
// it with the rest of the UI on HiDPI displays.
panel.height = 2 * Math.ceil(gridUnit * 2.55 / 2)

panel.addWidget("org.mzansi.start")
panel.addWidget("org.kde.plasma.pager")

// Task Manager with the same three pinned launchers as Mzansi Start. Setting
// them explicitly avoids a blank launcher icon for applications that are not
// installed in this image (for example Discover).
var tasks = panel.addWidget("org.kde.plasma.taskmanager")
tasks.currentConfigGroup = ["General"]
tasks.writeConfig("launchers", "applications:org.kde.dolphin.desktop,applications:org.kde.konsole.desktop,applications:mzansi-settings.desktop")
tasks.reloadConfig()

panel.addWidget("org.kde.plasma.marginsseparator")
panel.addWidget("org.kde.plasma.systemtray")
panel.addWidget("org.kde.plasma.digitalclock")
panel.addWidget("org.kde.plasma.showdesktop")
