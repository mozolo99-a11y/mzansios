import QtQuick
import QtQuick.Window

Window {
    id: root
    width: 1080
    height: 820
    minimumWidth: 900
    minimumHeight: 660
    visible: !initialFullscreen
    title: "Mzansi Hardware Manager"
    color: "#081827"

    readonly property string fontFamily: "Noto Sans"
    readonly property string monoFamily: "DejaVu Sans Mono"
    readonly property color colText: "#f4f1de"
    readonly property color colMuted: "#9fb3c8"
    readonly property color colGold: "#f4b942"
    readonly property color colTeal: "#1b998b"
    readonly property color colCoral: "#e07a5f"
    readonly property color colCard: "#14ffffff"
    readonly property color colBorder: "#26ffffff"
    readonly property color colPanel: "#0d2237"
    readonly property color colPanelDeep: "#091a2b"

    property var inv: backend.inventory
    property var prof: backend.profile
    property var fw: backend.firmware

    function fmtBytes(value) {
        var n = Number(value || 0);
        if (n <= 0) return "0 B";
        var units = ["B", "KiB", "MiB", "GiB", "TiB"];
        var i = 0;
        while (n >= 1024 && i < units.length - 1) { n = n / 1024; i++; }
        return (i === 0 ? n.toFixed(0) : n.toFixed(i >= 3 ? 1 : 0)) + " " + units[i];
    }
    function textOr(value, fallback) { return value && String(value).length > 0 ? String(value) : fallback; }

    component Card: Rectangle {
        property string title: ""
        property string badge: ""
        property bool ok: true
        default property alias content: body.data
        width: parent ? parent.width : 300
        height: body.height + 74
        radius: 14
        color: colCard
        border.width: 1
        border.color: colBorder
        Row {
            x: 18; y: 15; spacing: 10
            Rectangle { width: 4; height: 22; radius: 2; color: ok ? colTeal : colGold; anchors.verticalCenter: parent.verticalCenter }
            Text { text: title; color: colText; font.family: fontFamily; font.pixelSize: 16; font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
            Rectangle {
                visible: badge.length > 0
                width: badgeText.implicitWidth + 18; height: 22; radius: 11
                color: ok ? "#1f1b998b" : "#2ae07a5f"; border.width: 1; border.color: ok ? "#661b998b" : "#66e07a5f"
                anchors.verticalCenter: parent.verticalCenter
                Text { id: badgeText; anchors.centerIn: parent; text: badge; color: ok ? colTeal : colCoral; font.family: fontFamily; font.pixelSize: 10; font.weight: Font.DemiBold }
            }
        }
        Column { id: body; x: 18; y: 48; width: parent.width - 36; spacing: 8 }
    }

    component InfoRow: Row {
        property string label: ""
        property string value: ""
        width: parent ? parent.width : 300
        spacing: 10
        Text { width: 190; text: label; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
        Text { width: parent.width - 200; text: value; color: colText; font.family: fontFamily; font.pixelSize: 12; wrapMode: Text.WrapAnywhere }
    }

    component Pill: Rectangle {
        property string label: ""
        property bool ok: true
        width: labelText.implicitWidth + 22; height: 26; radius: 13
        color: ok ? "#1f1b998b" : "#1a9fb3c8"; border.width: 1; border.color: ok ? "#661b998b" : colBorder
        Text { id: labelText; anchors.centerIn: parent; text: parent.label; color: parent.ok ? colTeal : colMuted; font.family: fontFamily; font.pixelSize: 11; font.weight: Font.DemiBold }
    }

    component Section: Column {
        property string title: ""
        width: parent ? parent.width : 300
        spacing: 8
        Text { text: title; color: colGold; font.family: fontFamily; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.1 }
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#0b2238" }
            GradientStop { position: 0.55; color: "#081827" }
            GradientStop { position: 1.0; color: "#06131f" }
        }
    }

    Rectangle {
        id: header
        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
        height: 78; color: "#0a1c2f"; border.width: 1; border.color: colBorder
        Rectangle {
            x: 28; anchors.verticalCenter: parent.verticalCenter; width: 42; height: 42; radius: 12; color: colGold
            Text { anchors.centerIn: parent; text: "H"; color: "#081827"; font.family: fontFamily; font.pixelSize: 24; font.weight: Font.Black }
        }
        Column {
            anchors.left: parent.left; anchors.leftMargin: 84; anchors.verticalCenter: parent.verticalCenter; spacing: 2
            Text { text: "Mzansi Hardware Manager"; color: colText; font.family: fontFamily; font.pixelSize: 20; font.weight: Font.DemiBold }
            Text { text: "Live inventory and capability profile from mzansi-hwd"; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 28; anchors.verticalCenter: parent.verticalCenter; spacing: 10
            Rectangle {
                height: 30; width: 126; radius: 15; color: "#14ffffff"; border.width: 1
                border.color: backend.available ? "#661b998b" : "#66e07a5f"
                Text { anchors.centerIn: parent; text: backend.available ? "mzansi-hwd connected" : "mzansi-hwd unavailable"; color: backend.available ? colTeal : colCoral; font.family: fontFamily; font.pixelSize: 11; font.weight: Font.DemiBold }
            }
            Pill { label: root.inv.generated_at ? "updated " + String(root.inv.generated_at).substring(11, 19) + " UTC" : "not loaded"; ok: false }
            Rectangle {
                width: refreshText.implicitWidth + 30; height: 34; radius: 8; color: mouseRefresh.containsMouse ? "#26ffffff" : "#14ffffff"; border.width: 1; border.color: colBorder
                opacity: backend.loading ? 0.5 : 1
                Text { id: refreshText; anchors.centerIn: parent; text: backend.loading ? "Refreshing..." : "Refresh"; color: colText; font.family: fontFamily; font.pixelSize: 13; font.weight: Font.DemiBold }
                MouseArea { id: mouseRefresh; anchors.fill: parent; hoverEnabled: true; enabled: !backend.loading; cursorShape: Qt.PointingHandCursor; onClicked: backend.refresh() }
            }
        }
    }

    Rectangle {
        id: errorBar
        visible: backend.errorMessage.length > 0
        anchors.left: parent.left; anchors.right: parent.right; anchors.top: header.bottom; anchors.leftMargin: 26; anchors.rightMargin: 26; anchors.topMargin: 14
        height: visible ? 42 : 0; radius: 10; color: "#2ae07a5f"; border.width: 1; border.color: "#66e07a5f"
        Text { anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14; verticalAlignment: Text.AlignVCenter; text: backend.errorMessage; color: colText; font.family: fontFamily; font.pixelSize: 12; elide: Text.ElideRight }
    }

    Flickable {
        id: flick
        anchors.left: parent.left; anchors.right: parent.right; anchors.top: errorBar.visible ? errorBar.bottom : header.bottom; anchors.bottom: footer.top
        anchors.margins: 26; contentWidth: width; contentHeight: grid.height; clip: true; boundsBehavior: Flickable.StopAtBounds

        Column {
            id: grid
            width: flick.width
            spacing: 16

            // Overview card full width
            Card {
                title: "System overview"
                badge: backend.available ? textOr(root.inv.hostname, "live host") + " • " + textOr(root.inv.architecture, "unknown arch") : "no data"
                ok: backend.available
                visible: backend.available
                Row {
                    width: parent.width
                    spacing: 28
                    Column {
                        width: (parent.width - 28) / 2
                        spacing: 7
                        InfoRow { label: "System"; value: textOr(root.inv.system.product, textOr(root.inv.system.board_name, "unknown")) }
                        InfoRow { label: "Vendor"; value: textOr(root.inv.system.vendor, "unknown") }
                        InfoRow { label: "Board"; value: (textOr(root.inv.system.board_vendor, "") + " " + textOr(root.inv.system.board_name, "")).trim() }
                        InfoRow { label: "BIOS / firmware"; value: (textOr(root.inv.system.bios_vendor, "") + " " + textOr(root.inv.system.bios_version, "")).trim() }
                        InfoRow { label: "CPU"; value: textOr(root.inv.cpu.model, "unknown") }
                        InfoRow { label: "Logical CPUs"; value: String(root.inv.cpu.online_cpus) + " online / " + String(root.inv.cpu.logical_cpus) + " total" }
                        InfoRow { label: "Memory"; value: fmtBytes(root.inv.memory.total_bytes) + " total, " + fmtBytes(root.inv.memory.available_bytes) + " available" }
                    }
                    Column {
                        width: (parent.width - 28) / 2
                        spacing: 7
                        InfoRow { label: "Virtualization"; value: textOr(root.prof.virtualization, "unknown") }
                        InfoRow { label: "Capability profile"; value: "wi-fi " + (root.prof.wifi ? "yes" : "no") + ", Bluetooth " + (root.prof.bluetooth ? "yes" : "no") + ", battery " + (root.prof.battery ? "yes" : "no") + ", audio " + (root.prof.audio ? "yes" : "no") }
                        InfoRow { label: "Displays / GPUs"; value: String(root.prof.displays_connected) + " connected display(s), " + String(root.prof.gpus) + " GPU(s)" }
                        InfoRow { label: "Secure Boot / TPM"; value: textOr(root.prof.secure_boot, "unknown") + " / TPM " + (root.prof.tpm ? "present" : "not detected") }
                        InfoRow { label: "Removable storage"; value: root.prof.removable_storage ? "present" : "none detected" }
                        InfoRow { label: "Printers"; value: String(root.prof.printers) + " configured" }
                        InfoRow { label: "Bluetooth adapters"; value: String((root.inv.bluetooth && root.inv.bluetooth.adapters ? root.inv.bluetooth.adapters.length : 0)) }
                    }
                }
            }

            // No data card
            Card {
                visible: !backend.available
                title: "Hardware inventory unavailable"
                badge: backend.loading ? "loading" : "offline"
                ok: false
                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: backend.loading ? "Reading hardware state from mzansi-hwd..." : "The mzansi-hwd service could not be queried. No hardware data is fabricated; check that mzansi-hwd is installed and running, then press Refresh."
                    color: colMuted
                    font.family: fontFamily
                    font.pixelSize: 13
                }
            }

            // Storage
            Card {
                visible: backend.available
                title: "Storage"
                badge: String((root.inv.storage || []).length) + " block device(s)"
                ok: true
                Repeater {
                    model: root.inv.storage || []
                    Rectangle {
                        width: parent.width; height: storageCol.height + 22; radius: 10; color: colPanelDeep; border.width: 1; border.color: colBorder
                        Column {
                            id: storageCol; x: 14; y: 10; width: parent.width - 28; spacing: 4
                            Row {
                                spacing: 10
                                Text { text: "/dev/" + modelData.name; color: colText; font.family: monoFamily; font.pixelSize: 13; font.bold: true }
                                Pill { label: fmtBytes(modelData.size_bytes); ok: false }
                                Pill { visible: modelData.removable; label: "removable"; ok: true }
                                Pill { visible: modelData.rotational; label: "rotational"; ok: false }
                                Pill { visible: modelData.read_only; label: "read-only"; ok: false }
                            }
                            Text { text: "Model: " + textOr(modelData.model, "unknown") + "   •   Transport: " + textOr(modelData.transport, "unknown"); color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                            Repeater {
                                model: modelData.mounts || []
                                Text { text: "Mounted at " + modelData.target + " (" + modelData.fs_type + ")"; color: colMuted; font.family: monoFamily; font.pixelSize: 11 }
                            }
                        }
                    }
                    Text { visible: (root.inv.storage || []).length === 0; text: "No block devices were reported."; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                }
            }

            // Two-column: Graphics & displays + Network
            Row {
                width: parent.width; spacing: 16
                Card {
                    width: (parent.width - 16) / 2
                    visible: backend.available
                    title: "Graphics and displays"
                    badge: String((root.inv.gpus || []).length) + " GPU(s)"
                    ok: true
                    Repeater {
                        model: root.inv.gpus || []
                        Column {
                            width: parent.width; spacing: 2
                            Text { width: parent.width; text: textOr(modelData.class, "PCI device") + " — " + modelData.slot; color: colText; font.family: fontFamily; font.pixelSize: 12; font.weight: Font.DemiBold; elide: Text.ElideRight }
                            Text { text: "vendor " + textOr(modelData.vendor_id, "?") + " device " + textOr(modelData.device_id, "?") + " • driver " + textOr(modelData.driver, "unknown"); color: colMuted; font.family: monoFamily; font.pixelSize: 11 }
                        }
                    }
                    Repeater {
                        model: root.inv.displays || []
                        Text { text: modelData.connector + ": " + modelData.status + " (" + modelData.modes + " mode(s))"; color: colMuted; font.family: monoFamily; font.pixelSize: 11 }
                    }
                    Text { visible: (root.inv.gpus || []).length === 0 && (root.inv.displays || []).length === 0; text: "No graphics adapters or display connectors were reported."; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                }
                Card {
                    width: (parent.width - 16) / 2
                    visible: backend.available
                    title: "Network interfaces"
                    badge: String((root.inv.network || []).length) + " interface(s)"
                    ok: true
                    Repeater {
                        model: root.inv.network || []
                        Column {
                            width: parent.width; spacing: 2
                            Row {
                                spacing: 8
                                Text { text: modelData.name; color: colText; font.family: monoFamily; font.pixelSize: 12; font.bold: true }
                                Pill { label: textOr(modelData.state, "unknown"); ok: modelData.state === "up" }
                                Pill { visible: modelData.wireless; label: "wi-fi"; ok: true }
                                Pill { visible: modelData.virtual_interface; label: "virtual"; ok: false }
                            }
                            Text { text: "MAC " + textOr(modelData.mac, "unknown") + " • driver " + textOr(modelData.driver, "unknown") + (modelData.speed_mbps ? " • " + modelData.speed_mbps + " Mb/s" : ""); color: colMuted; font.family: monoFamily; font.pixelSize: 10 }
                        }
                    }
                    Text { visible: (root.inv.network || []).length === 0; text: "No network interfaces were reported."; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                }
            }

            // Two-column: USB + Audio/Bluetooth/Printers
            Row {
                width: parent.width; spacing: 16
                Card {
                    width: (parent.width - 16) / 2
                    visible: backend.available
                    title: "USB devices"
                    badge: String((root.inv.usb || []).length) + " device(s)"
                    ok: true
                    Repeater {
                        model: root.inv.usb || []
                        Text {
                            width: parent.width
                            text: textOr(modelData.product, "USB device") + " — " + textOr(modelData.manufacturer, "unknown vendor") + " [" + textOr(modelData.vendor_id, "?") + ":" + textOr(modelData.product_id, "?") + "] bus " + modelData.bus + " device " + modelData.device
                            color: colMuted; font.family: fontFamily; font.pixelSize: 11; wrapMode: Text.WrapAnywhere
                        }
                    }
                    Text { visible: (root.inv.usb || []).length === 0; text: "No USB devices were reported."; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                }
                Card {
                    width: (parent.width - 16) / 2
                    visible: backend.available
                    title: "Audio, Bluetooth and printers"
                    badge: "live"
                    ok: true
                    Repeater {
                        model: root.inv.audio || []
                        Text { text: "Audio card " + textOr(modelData.id, "?") + ": " + textOr(modelData.name, "unknown"); color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                    }
                    Repeater {
                        model: (root.inv.bluetooth && root.inv.bluetooth.adapters) ? root.inv.bluetooth.adapters : []
                        Text { text: "Bluetooth adapter: " + textOr(modelData.name, textOr(modelData.id, "unknown")); color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                    }
                    Repeater {
                        model: root.inv.printers || []
                        Text { text: "Printer: " + textOr(modelData.name, "unnamed"); color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                    }
                    Text { visible: (root.inv.audio || []).length === 0 && (root.inv.printers || []).length === 0 && !(root.inv.bluetooth && root.inv.bluetooth.adapters && root.inv.bluetooth.adapters.length > 0); text: "No audio cards, Bluetooth adapters or printers were reported."; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                }
            }

            // Firmware delegation
            Card {
                title: "Firmware updates"
                badge: root.fw.available ? "fwupd available" : "delegated to fwupd"
                ok: root.fw.available === true
                InfoRow { label: "Backend"; value: textOr(root.fw.backend, "fwupd") }
                InfoRow { label: "Device count"; value: String(root.fw.devices || 0) }
                Text { width: parent.width; wrapMode: Text.WordWrap; text: textOr(root.fw.detail, "mzansi-hwd never applies firmware updates itself; fwupd remains the authority."); color: colMuted; font.family: fontFamily; font.pixelSize: 12; lineHeight: 1.25 }
                Text { width: parent.width; wrapMode: Text.WordWrap; text: "Windows drivers are never loaded or installed through Wine applications. Linux drivers and firmware stay under the operating system's control."; color: colGold; font.family: fontFamily; font.pixelSize: 11 }
            }
        }
    }

    Rectangle {
        id: footer
        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom; height: 44; color: "#0a1c2f"; border.width: 1; border.color: colBorder
        Text { anchors.left: parent.left; anchors.leftMargin: 28; anchors.verticalCenter: parent.verticalCenter; text: "Read-only view from real sysfs/procfs/DMI/fwupd data. No hardware data is fabricated and no drivers are changed here."; color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
        Rectangle {
            anchors.right: parent.right; anchors.rightMargin: 28; anchors.verticalCenter: parent.verticalCenter; width: 86; height: 30; radius: 8
            color: mouseClose.containsMouse ? "#26ffffff" : "#14ffffff"; border.width: 1; border.color: colBorder
            Text { anchors.centerIn: parent; text: "Close"; color: colText; font.family: fontFamily; font.pixelSize: 13; font.weight: Font.DemiBold }
            MouseArea { id: mouseClose; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Qt.quit() }
        }
    }
}
