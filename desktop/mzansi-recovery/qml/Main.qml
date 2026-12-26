import QtQuick
import QtQuick.Window

Window {
    id: root
    width: 1080
    height: 820
    minimumWidth: 920
    minimumHeight: 680
    visible: !initialFullscreen
    title: "Mzansi Recovery Manager"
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

    property string snapshotReason: ""
    property string backupRepo: ""
    property string backupPassphrase: ""
    property string backupPaths: "/home/mzansi/Documents"
    property string restoreTarget: "/home/mzansi/Restore"

    component MzButton: Rectangle {
        id: button
        property string label: ""
        property bool primary: false
        property bool danger: false
        property bool enabled: true
        signal clicked()
        implicitWidth: Math.max(112, buttonLabel.implicitWidth + 36)
        implicitHeight: 38
        radius: 8
        opacity: enabled ? 1.0 : 0.4
        color: primary
            ? (mouse.containsMouse && enabled ? "#ffd166" : colGold)
            : (danger ? (mouse.containsMouse && enabled ? "#f08f77" : "#2ae07a5f") : (mouse.containsMouse && enabled ? "#26ffffff" : "#14ffffff"))
        border.width: 1
        border.color: primary ? "#ffe6a3" : (danger ? "#66e07a5f" : colBorder)
        Text {
            id: buttonLabel
            anchors.centerIn: parent
            text: button.label
            font.family: fontFamily
            font.pixelSize: 13
            font.weight: Font.DemiBold
            color: button.primary ? "#081827" : colText
        }
        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            enabled: button.enabled
            cursorShape: Qt.PointingHandCursor
            onClicked: button.clicked()
        }
    }

    component TextField: Rectangle {
        id: field
        property string placeholder: ""
        property alias text: input.text
        property bool password: false
        width: parent ? parent.width : 300
        height: 38
        radius: 8
        color: "#0a1c2f"
        border.width: 1
        border.color: input.activeFocus ? colGold : colBorder
        TextInput {
            id: input
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            verticalAlignment: TextInput.AlignVCenter
            color: colText
            font.family: fontFamily
            font.pixelSize: 13
            selectionColor: colGold
            selectedTextColor: "#081827"
            echoMode: field.password ? TextInput.Password : TextInput.Normal
            clip: true
            onAccepted: field.accepted()
            onTextChanged: field.edited(text)
        }
        signal accepted()
        signal edited(string value)
        Text {
            anchors.left: parent.left
            anchors.leftMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            visible: input.text.length === 0
            text: field.placeholder
            color: colMuted
            opacity: 0.65
            font.family: fontFamily
            font.pixelSize: 13
        }
    }

    component SectionTitle: Row {
        property string title: ""
        property string badge: ""
        property bool ok: true
        spacing: 10
        Rectangle { width: 4; height: 22; radius: 2; color: ok ? colTeal : colGold }
        Text { text: title; color: colText; font.family: fontFamily; font.pixelSize: 18; font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
        Rectangle {
            visible: badge.length > 0
            width: badgeText.implicitWidth + 20
            height: 24
            radius: 12
            color: ok ? "#1f1b998b" : "#2ae07a5f"
            border.width: 1
            border.color: ok ? "#661b998b" : "#66e07a5f"
            anchors.verticalCenter: parent.verticalCenter
            Text { id: badgeText; anchors.centerIn: parent; text: badge; color: ok ? colTeal : colCoral; font.family: fontFamily; font.pixelSize: 11; font.weight: Font.DemiBold }
        }
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#0b2238" }
            GradientStop { position: 0.55; color: "#081827" }
            GradientStop { position: 1.0; color: "#06131f" }
        }
    }

    // Header
    Rectangle {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 78
        color: "#0a1c2f"
        border.width: 1
        border.color: colBorder
        Rectangle {
            x: 28
            anchors.verticalCenter: parent.verticalCenter
            width: 42
            height: 42
            radius: 12
            color: colTeal
            Text { anchors.centerIn: parent; text: "R"; color: "#081827"; font.family: fontFamily; font.pixelSize: 24; font.weight: Font.Black }
        }
        Column {
            anchors.left: parent.left
            anchors.leftMargin: 84
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Text { text: "Mzansi Recovery Manager"; color: colText; font.family: fontFamily; font.pixelSize: 20; font.weight: Font.DemiBold }
            Text { text: "Snapshots, encrypted backups, diagnostics and recovery status"; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 28
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12
            Rectangle {
                width: 128
                height: 30
                radius: 15
                color: "#14ffffff"
                border.width: 1
                border.color: backend.serviceAvailable ? "#661b998b" : "#66e07a5f"
                Text {
                    anchors.centerIn: parent
                    text: backend.serviceAvailable ? "mzansi-recd connected" : "mzansi-recd unavailable"
                    color: backend.serviceAvailable ? colTeal : colCoral
                    font.family: fontFamily
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
            }
            MzButton { label: backend.busy ? "Working..." : "Refresh"; enabled: !backend.busy; onClicked: backend.refresh() }
        }
    }

    // Message / error strips
    Rectangle {
        id: notice
        visible: backend.errorMessage.length > 0 || backend.message.length > 0
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.leftMargin: 26
        anchors.rightMargin: 26
        anchors.topMargin: 14
        height: visible ? 44 : 0
        radius: 10
        color: backend.errorMessage.length > 0 ? "#2ae07a5f" : "#1f1b998b"
        border.width: 1
        border.color: backend.errorMessage.length > 0 ? "#66e07a5f" : "#551b998b"
        Text {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            verticalAlignment: Text.AlignVCenter
            text: backend.errorMessage.length > 0 ? backend.errorMessage : backend.message
            color: colText
            font.family: fontFamily
            font.pixelSize: 12
            elide: Text.ElideRight
        }
    }

    Flickable {
        id: flick
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: notice.visible ? notice.bottom : header.bottom
        anchors.bottom: footer.top
        anchors.margins: 26
        contentWidth: width
        contentHeight: content.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: content
            width: flick.width
            spacing: 16

            // Always-visible caveat
            Rectangle {
                width: parent.width
                height: caveatColumn.height + 28
                radius: 12
                color: "#1cf4b942"
                border.width: 1
                border.color: "#55f4b942"
                Column {
                    id: caveatColumn
                    x: 18
                    y: 14
                    width: parent.width - 36
                    spacing: 6
                    Text { text: "SNAPSHOT CAVEAT — READ FIRST"; color: colGold; font.family: fontFamily; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.1 }
                    Repeater {
                        model: backend.caveats.length > 0 ? backend.caveats : ["Root snapshots cover only the root Btrfs subvolume. User data on separate subvolumes or mounts (@home), external drives, swap and LUKS keys are not included. Snapshots are not backups. Rollback is validated in M6."]
                        Text { width: caveatColumn.width; text: modelData; color: colText; font.family: fontFamily; font.pixelSize: 12; wrapMode: Text.WordWrap; lineHeight: 1.25 }
                    }
                }
            }

            // Snapshots
            Rectangle {
                width: parent.width
                height: snapshotColumn.height + 36
                radius: 14
                color: colCard
                border.width: 1
                border.color: colBorder
                Column {
                    id: snapshotColumn
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 12
                    SectionTitle {
                        title: "Root snapshots"
                        badge: backend.snapshotReady ? "Btrfs ready" : "Unavailable"
                        ok: backend.snapshotReady
                    }
                    Text {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        text: backend.serviceAvailable ? backend.snapshotSupportDetail : "mzansi-recd is not reachable. Snapshot state cannot be shown."
                        color: backend.snapshotReady ? colMuted : colCoral
                        font.family: fontFamily
                        font.pixelSize: 12
                        lineHeight: 1.25
                    }
                    Text {
                        visible: backend.snapshotsDir.length > 0
                        text: "Snapshot directory: " + backend.snapshotsDir + "   •   " + backend.snapshotCount + " recorded"
                        color: colMuted
                        opacity: 0.8
                        font.family: monoFamily
                        font.pixelSize: 11
                    }
                    Row {
                        width: parent.width
                        spacing: 10
                        TextField {
                            width: parent.width - createButton.width - 10
                            placeholder: "Reason for this snapshot (for example: before update)"
                            text: root.snapshotReason
                            onEdited: (value) => root.snapshotReason = value
                        }
                        MzButton {
                            id: createButton
                            label: "Create snapshot"
                            primary: true
                            enabled: backend.snapshotReady && !backend.busy
                            onClicked: backend.createSnapshot(root.snapshotReason)
                        }
                    }
                    Rectangle { width: parent.width; height: 1; color: colBorder }
                    Text {
                        visible: backend.snapshots.length === 0
                        text: backend.snapshotReady ? "No snapshots have been created by mzansi-recd yet." : "No snapshots can be created on this root filesystem. Nothing is simulated."
                        color: colMuted
                        font.family: fontFamily
                        font.pixelSize: 12
                    }
                    Repeater {
                        model: backend.snapshots
                        Rectangle {
                            width: snapshotColumn.width
                            height: 58
                            radius: 10
                            color: colPanelDeep
                            border.width: 1
                            border.color: colBorder
                            Column {
                                anchors.left: parent.left
                                anchors.leftMargin: 14
                                anchors.right: deleteButton.left
                                anchors.rightMargin: 10
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 2
                                Text { text: modelData.name + "  •  read-only"; color: colText; font.family: monoFamily; font.pixelSize: 12; font.bold: true }
                                Text {
                                    width: parent.width
                                    text: "Created " + modelData.created_at + (modelData.reason.length > 0 ? " — " + modelData.reason : "")
                                    color: colMuted
                                    font.family: fontFamily
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                }
                            }
                            MzButton {
                                id: deleteButton
                                anchors.right: parent.right
                                anchors.rightMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                label: "Delete"
                                danger: true
                                enabled: !backend.busy
                                onClicked: backend.pruneSnapshot(modelData.name)
                            }
                        }
                    }
                }
            }

            // Backup & restore
            Rectangle {
                width: parent.width
                height: backupColumn.height + 36
                radius: 14
                color: colCard
                border.width: 1
                border.color: colBorder
                Column {
                    id: backupColumn
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10
                    SectionTitle {
                        title: "Backup and restore"
                        badge: backend.backupAvailable ? "restic " + backend.backupVersion.replace("restic ", "") : "restic unavailable"
                        ok: backend.backupAvailable
                    }
                    Text { width: parent.width; wrapMode: Text.WordWrap; text: backend.backupDetail; color: colMuted; font.family: fontFamily; font.pixelSize: 12; lineHeight: 1.25 }
                    Text { text: "Repository directory (for example an encrypted folder on an external drive)"; color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                    TextField { placeholder: "/media/mzansi/Backup/mzansi-restic"; text: root.backupRepo; onEdited: (value) => root.backupRepo = value }
                    Text { text: "Source paths, one per line or separated by ':'"; color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                    TextField { placeholder: "/home/mzansi/Documents"; text: root.backupPaths; onEdited: (value) => root.backupPaths = value }
                    Text { text: "Repository passphrase (sent only to mzansi-recd; kept in memory for this session)"; color: colMuted; font.family: fontFamily; font.pixelSize: 11 }
                    TextField { placeholder: "Passphrase"; password: true; text: root.backupPassphrase; onEdited: (value) => root.backupPassphrase = value }
                    Row {
                        spacing: 10
                        MzButton {
                            label: backend.busy ? "Working..." : "Create encrypted backup"
                            primary: true
                            enabled: backend.backupAvailable && !backend.busy && root.backupRepo.length > 0 && root.backupPassphrase.length > 0
                            onClicked: backend.createBackup(root.backupRepo, root.backupPaths, root.backupPassphrase)
                        }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: "Then restore latest snapshot to:"; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                        TextField { width: 230; placeholder: "/home/mzansi/Restore"; text: root.restoreTarget; onEdited: (value) => root.restoreTarget = value }
                        MzButton {
                            label: "Restore latest"
                            enabled: backend.backupAvailable && !backend.busy && root.backupRepo.length > 0 && root.restoreTarget.length > 0 && root.backupPassphrase.length > 0
                            onClicked: backend.restoreBackup(root.backupRepo, root.restoreTarget, root.backupPassphrase)
                        }
                    }
                }
            }

            // Diagnostics
            Rectangle {
                width: parent.width
                height: diagnosticsColumn.height + 34
                radius: 14
                color: colCard
                border.width: 1
                border.color: colBorder
                Column {
                    id: diagnosticsColumn
                    x: 20
                    y: 17
                    width: parent.width - 40
                    spacing: 8
                    SectionTitle { title: "Diagnostics bundle"; badge: backend.tarAvailable ? "tar available" : "tar unavailable"; ok: backend.tarAvailable }
                    Text { width: parent.width; wrapMode: Text.WordWrap; text: backend.diagnosticsDetail; color: colMuted; font.family: fontFamily; font.pixelSize: 12; lineHeight: 1.25 }
                    Row {
                        spacing: 14
                        MzButton { label: backend.busy ? "Working..." : "Create diagnostics bundle"; primary: true; enabled: backend.tarAvailable && !backend.busy; onClicked: backend.createDiagnostics() }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: backend.diagnosticsDir.length > 0 ? "Saved under " + backend.diagnosticsDir : "Bundle directory is reported by mzansi-recd"; color: colMuted; font.family: monoFamily; font.pixelSize: 11; elide: Text.ElideMiddle; width: diagnosticsColumn.width - 300 }
                    }
                }
            }

            // M6 hooks
            Row {
                width: parent.width
                spacing: 16
                Rectangle {
                    width: (parent.width - 16) / 2
                    height: 142
                    radius: 14
                    color: colCard
                    border.width: 1
                    border.color: colBorder
                    Column {
                        anchors.fill: parent
                        anchors.margins: 18
                        spacing: 6
                        SectionTitle { title: "Boot repair"; badge: "M6 validation"; ok: false }
                        Text { width: parent.width; wrapMode: Text.WordWrap; text: backend.bootRepairReason; color: colMuted; font.family: fontFamily; font.pixelSize: 12; lineHeight: 1.25 }
                        Text { text: "No boot-loader changes can be made from this preview."; color: colCoral; font.family: fontFamily; font.pixelSize: 11 }
                    }
                }
                Rectangle {
                    width: (parent.width - 16) / 2
                    height: 142
                    radius: 14
                    color: colCard
                    border.width: 1
                    border.color: colBorder
                    Column {
                        anchors.fill: parent
                        anchors.margins: 18
                        spacing: 6
                        SectionTitle { title: "Recovery USB"; badge: "M6 validation"; ok: false }
                        Text { width: parent.width; wrapMode: Text.WordWrap; text: backend.usbReason; color: colMuted; font.family: fontFamily; font.pixelSize: 12; lineHeight: 1.25 }
                        Text { text: "No removable device is written from this preview."; color: colCoral; font.family: fontFamily; font.pixelSize: 11 }
                    }
                }
            }

            // History
            Rectangle {
                width: parent.width
                height: historyColumn.height + 34
                radius: 14
                color: colCard
                border.width: 1
                border.color: colBorder
                Column {
                    id: historyColumn
                    x: 20
                    y: 17
                    width: parent.width - 40
                    spacing: 8
                    SectionTitle { title: "Recent recovery operations"; badge: backend.history.length + " entries"; ok: true }
                    Text { visible: backend.history.length === 0; text: "No recovery operations have been recorded yet."; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
                    Repeater {
                        model: backend.history
                        Rectangle {
                            width: historyColumn.width
                            height: 42
                            radius: 8
                            color: colPanelDeep
                            border.width: 1
                            border.color: colBorder
                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 12
                                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; radius: 4; color: modelData.success ? colTeal : colCoral }
                                Text { anchors.verticalCenter: parent.verticalCenter; width: 130; text: modelData.action; color: colGold; font.family: monoFamily; font.pixelSize: 11; font.bold: true }
                                Text { anchors.verticalCenter: parent.verticalCenter; width: historyColumn.width - 390; text: modelData.summary; color: colText; font.family: fontFamily; font.pixelSize: 12; elide: Text.ElideRight }
                                Text { anchors.verticalCenter: parent.verticalCenter; width: 150; horizontalAlignment: Text.AlignRight; text: modelData.at; color: colMuted; font.family: monoFamily; font.pixelSize: 10 }
                            }
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        id: footer
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 46
        color: "#0a1c2f"
        border.width: 1
        border.color: colBorder
        Text {
            anchors.left: parent.left
            anchors.leftMargin: 28
            anchors.verticalCenter: parent.verticalCenter
            text: "Root snapshots are not backups and exclude separate user-data volumes. Operations are authorized through polkit; no secrets are logged."
            color: colMuted
            font.family: fontFamily
            font.pixelSize: 11
        }
        MzButton { anchors.right: parent.right; anchors.rightMargin: 28; anchors.verticalCenter: parent.verticalCenter; label: "Close"; onClicked: Qt.quit() }
    }
}
