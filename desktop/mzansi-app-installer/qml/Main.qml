import QtQuick
import QtQuick.Window

Window {
    id: root
    width: 900
    height: 680
    minimumWidth: 780
    minimumHeight: 580
    visible: !initialFullscreen
    title: "Mzansi App Installer"
    color: "#081827"

    readonly property string fontFamily: "Noto Sans"
    readonly property string monoFamily: "DejaVu Sans Mono"
    readonly property color colText: "#f4f1de"
    readonly property color colMuted: "#9fb3c8"
    readonly property color colGold: "#f4b942"
    readonly property color colTeal: "#1b998b"
    readonly property color colCoral: "#e07a5f"
    readonly property color colCard: "#14ffffff"
    readonly property color colCardStrong: "#1cf4b942"
    readonly property color colBorder: "#26ffffff"
    readonly property color colPanel: "#0d2237"
    readonly property color colPanelDeep: "#091a2b"

    readonly property string state: backend.state
    readonly property bool reviewing: state === "review"
    readonly property bool busy: state === "installing"
    readonly property bool succeeded: state === "success"
    readonly property bool failed: state === "error" || state === "inspectFailed" || state === "cancelled"

    component MzButton: Rectangle {
        id: button
        property string label: ""
        property bool primary: false
        property bool enabled: true
        signal clicked()
        implicitWidth: Math.max(132, buttonLabel.implicitWidth + 44)
        implicitHeight: 42
        radius: 8
        opacity: enabled ? 1.0 : 0.45
        color: primary
            ? (mouse.containsMouse && enabled ? "#ffd166" : colGold)
            : (mouse.containsMouse && enabled ? "#26ffffff" : "#14ffffff")
        border.width: 1
        border.color: primary ? "#ffe6a3" : colBorder
        Text {
            id: buttonLabel
            anchors.centerIn: parent
            text: button.label
            font.family: fontFamily
            font.pixelSize: 14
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

    component MzCheck: Rectangle {
        id: check
        property string label: ""
        property string hint: ""
        property bool checked: false
        signal toggled()
        width: parent ? parent.width : 400
        height: hint.length > 0 ? 52 : 30
        color: "transparent"
        Rectangle {
            id: box
            x: 0
            y: 4
            width: 22
            height: 22
            radius: 5
            color: check.checked ? colGold : "transparent"
            border.width: 2
            border.color: check.checked ? colGold : colMuted
            Text {
                anchors.centerIn: parent
                visible: check.checked
                text: "✓"
                color: "#081827"
                font.pixelSize: 15
                font.bold: true
            }
        }
        Column {
            anchors.left: box.right
            anchors.leftMargin: 12
            anchors.right: parent.right
            anchors.verticalCenter: box.verticalCenter
            spacing: 2
            Text {
                text: check.label
                color: colText
                font.family: fontFamily
                font.pixelSize: 13
                wrapMode: Text.WordWrap
                width: parent.width
            }
            Text {
                visible: check.hint.length > 0
                text: check.hint
                color: colMuted
                font.family: fontFamily
                font.pixelSize: 11
                wrapMode: Text.WordWrap
                width: parent.width
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: check.toggled()
        }
    }

    component StepPill: Rectangle {
        property string label: ""
        property int number: 1
        property bool active: false
        property bool done: false
        width: stepText.implicitWidth + 46
        height: 30
        radius: 15
        color: active ? colCardStrong : "transparent"
        border.width: 1
        border.color: active ? colGold : colBorder
        Rectangle {
            x: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 20
            height: 20
            radius: 10
            color: done ? colTeal : (active ? colGold : "#1a3850")
            Text {
                anchors.centerIn: parent
                text: done ? "✓" : parent.parent.number
                color: done || active ? "#081827" : colMuted
                font.family: fontFamily
                font.pixelSize: 11
                font.bold: true
            }
        }
        Text {
            id: stepText
            anchors.left: parent.left
            anchors.leftMargin: 32
            anchors.verticalCenter: parent.verticalCenter
            text: label
            color: active || done ? colText : colMuted
            font.family: fontFamily
            font.pixelSize: 12
            font.weight: active ? Font.DemiBold : Font.Normal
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

    // ------------------------------------------------------------- Header ---
    Rectangle {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 78
        color: "#0a1c2f"
        border.color: colBorder
        border.width: 1
        Rectangle {
            x: 28
            anchors.verticalCenter: parent.verticalCenter
            width: 42
            height: 42
            radius: 12
            color: colGold
            Text {
                anchors.centerIn: parent
                text: "M"
                color: "#081827"
                font.family: fontFamily
                font.pixelSize: 24
                font.weight: Font.Black
            }
        }
        Column {
            anchors.left: parent.left
            anchors.leftMargin: 84
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Text {
                text: "Mzansi App Installer"
                color: colText
                font.family: fontFamily
                font.pixelSize: 20
                font.weight: Font.DemiBold
            }
            Text {
                text: "Install Windows applications safely in an isolated prefix"
                color: colMuted
                font.family: fontFamily
                font.pixelSize: 12
            }
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 28
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            StepPill { number: 1; label: "Inspect"; active: reviewing || state === "inspectFailed"; done: busy || succeeded || state === "error" || state === "cancelled" }
            StepPill { number: 2; label: "Install"; active: busy; done: succeeded || state === "error" || state === "cancelled" }
            StepPill { number: 3; label: "Launch"; active: succeeded; done: false }
        }
    }

    // -------------------------------------------------------------- Empty ---
    Item {
        anchors.fill: parent
        anchors.topMargin: header.height
        visible: state === "empty"
        Column {
            anchors.centerIn: parent
            width: 480
            spacing: 14
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 76
                height: 76
                radius: 22
                color: "#14f4b942"
                border.width: 1
                border.color: "#55f4b942"
                Text { anchors.centerIn: parent; text: "EXE"; color: colGold; font.family: monoFamily; font.pixelSize: 21; font.bold: true }
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Open a Windows installer"
                color: colText
                font.family: fontFamily
                font.pixelSize: 22
                font.weight: Font.DemiBold
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: "Double-click an .exe or .msi file in Mzansi Explorer, or run:\n mzansi-app-installer <installer>"
                color: colMuted
                font.family: fontFamily
                font.pixelSize: 13
                lineHeight: 1.3
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: "Installers are inspected before anything runs and execute as your user inside Bubblewrap. No terminal or Wine configuration is needed; no antivirus engine is included or claimed."
                color: colMuted
                opacity: 0.8
                font.family: fontFamily
                font.pixelSize: 11
            }
        }
    }

    // ------------------------------------------------------------- Review ---
    Item {
        anchors.fill: parent
        anchors.topMargin: header.height
        visible: reviewing
        Flickable {
            id: reviewFlick
            anchors.fill: parent
            anchors.margins: 28
            contentWidth: width
            contentHeight: reviewColumn.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: reviewColumn
                width: reviewFlick.width
                spacing: 16

                // File summary card
                Rectangle {
                    width: parent.width
                    height: 108
                    radius: 14
                    color: colCard
                    border.width: 1
                    border.color: colBorder
                    Rectangle {
                        x: 18
                        anchors.verticalCenter: parent.verticalCenter
                        width: 58
                        height: 58
                        radius: 14
                        color: backend.kind === "msi" ? "#1f7a74" : "#2a5b8c"
                        Text {
                            anchors.centerIn: parent
                            text: backend.kind === "msi" ? "MSI" : "EXE"
                            color: colText
                            font.family: monoFamily
                            font.pixelSize: 16
                            font.bold: true
                        }
                    }
                    Column {
                        anchors.left: parent.left
                        anchors.leftMargin: 94
                        anchors.right: parent.right
                        anchors.rightMargin: 20
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4
                        Text {
                            width: parent.width
                            text: backend.fileName
                            color: colText
                            font.family: fontFamily
                            font.pixelSize: 19
                            font.weight: Font.DemiBold
                            elide: Text.ElideMiddle
                        }
                        Row {
                            spacing: 8
                            Text {
                                text: (backend.architecture || "unknown").toUpperCase()
                                color: colGold
                                font.family: monoFamily
                                font.pixelSize: 11
                                font.bold: true
                            }
                            Text { text: "•"; color: colMuted }
                            Text {
                                text: backend.installerHint
                                color: colMuted
                                font.family: fontFamily
                                font.pixelSize: 12
                            }
                            Text { text: "•"; color: colMuted }
                            Text {
                                text: backend.productName.length > 0 ? backend.productName : (backend.publisher.length > 0 ? backend.publisher : "Metadata not provided")
                                color: colMuted
                                font.family: fontFamily
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }
                        }
                        Text {
                            width: parent.width
                            text: "SHA-256  " + backend.sha256
                            color: colMuted
                            opacity: 0.78
                            font.family: monoFamily
                            font.pixelSize: 10
                            elide: Text.ElideMiddle
                        }
                    }
                }

                // Runtime / architecture status
                Rectangle {
                    width: parent.width
                    height: 54
                    radius: 12
                    color: backend.runtimeAvailable && backend.architectureSupported ? "#141b998b" : "#2ae07a5f"
                    border.width: 1
                    border.color: backend.runtimeAvailable && backend.architectureSupported ? "#551b998b" : "#66e07a5f"
                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: 18
                        anchors.verticalCenter: parent.verticalCenter
                        text: backend.runtimeAvailable && backend.architectureSupported ? "✓" : "!"
                        color: backend.runtimeAvailable && backend.architectureSupported ? colTeal : colCoral
                        font.pixelSize: 20
                        font.bold: true
                    }
                    Column {
                        anchors.left: parent.left
                        anchors.leftMargin: 48
                        anchors.right: parent.right
                        anchors.rightMargin: 16
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 1
                        Text {
                            text: backend.runtimeAvailable && backend.architectureSupported
                                ? "Compatible runtime: " + backend.runtimeId + " (Wine 10, isolated prefix)"
                                : (!backend.runtimeAvailable ? "No compatible Wine runtime is installed" : "The installer architecture is not supported on this computer")
                            color: colText
                            font.family: fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        Text {
                            width: parent.width
                            text: backend.runtimeAvailable && backend.architectureSupported
                                ? "32-bit x86 programs use Wine's WoW64 support; Wine is not a security sandbox, so Mzansi adds Bubblewrap and a per-app prefix."
                                : "Install the signed mzansi-wine-runtime package through Mzansi Software and try again. Nothing is run unsandboxed as a fallback."
                            color: colMuted
                            font.family: fontFamily
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                }

                // Signature and compatibility cards
                Row {
                    width: parent.width
                    spacing: 16
                    Rectangle {
                        width: (parent.width - 16) / 2
                        height: 128
                        radius: 14
                        color: colCard
                        border.width: 1
                        border.color: colBorder
                        Column {
                            anchors.fill: parent
                            anchors.margins: 18
                            spacing: 6
                            Text { text: "DIGITAL SIGNATURE"; color: colMuted; font.family: fontFamily; font.pixelSize: 10; font.letterSpacing: 1.2; font.bold: true }
                            Text {
                                text: backend.signatureState === "unsigned" ? "Not digitally signed" : "Certificate present — not verified"
                                color: backend.signatureState === "unsigned" ? colCoral : colGold
                                font.family: fontFamily
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                            }
                            Text {
                                width: parent.width
                                wrapMode: Text.WordWrap
                                text: backend.signatureState === "unsigned"
                                    ? "This installer has no Authenticode signature. Its publisher cannot be verified."
                                    : "An Authenticode certificate table was found, but cryptographic verification is not implemented yet. The publisher is not shown as verified."
                                color: colMuted
                                font.family: fontFamily
                                font.pixelSize: 11
                                lineHeight: 1.25
                            }
                        }
                    }
                    Rectangle {
                        width: (parent.width - 16) / 2
                        height: 128
                        radius: 14
                        color: colCard
                        border.width: 1
                        border.color: colBorder
                        Column {
                            anchors.fill: parent
                            anchors.margins: 18
                            spacing: 6
                            Text { text: "COMPATIBILITY"; color: colMuted; font.family: fontFamily; font.pixelSize: 10; font.letterSpacing: 1.2; font.bold: true }
                            Text {
                                text: backend.compatibilityStatus === "tested"
                                    ? "Tested: " + backend.compatibilityRating
                                    : "Untested"
                                color: backend.compatibilityStatus === "tested" ? colTeal : colGold
                                font.family: fontFamily
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                            }
                            Text {
                                width: parent.width
                                wrapMode: Text.WordWrap
                                text: backend.compatibilityStatus === "tested"
                                    ? "A recorded test matches this exact installer, computer architecture and runtime."
                                    : "No recorded test matches this exact file. It may work, fail to install, or run with problems — no compatibility is promised."
                                color: colMuted
                                font.family: fontFamily
                                font.pixelSize: 11
                                lineHeight: 1.25
                            }
                        }
                    }
                }

                // Consent and options
                Rectangle {
                    width: parent.width
                    height: optionsColumn.height + 32
                    radius: 14
                    color: colCard
                    border.width: 1
                    border.color: colBorder
                    Column {
                        id: optionsColumn
                        x: 18
                        y: 16
                        width: parent.width - 36
                        spacing: 10
                        Text { text: "YOUR CHOICE"; color: colMuted; font.family: fontFamily; font.pixelSize: 10; font.letterSpacing: 1.2; font.bold: true }
                        MzCheck {
                            visible: backend.requiresConsent
                            label: backend.signatureState === "unsigned"
                                ? "I understand this installer is not digitally signed and want to continue"
                                : "I understand the signature could not be verified and want to continue"
                            hint: "Required before Mzansi will run an installer whose publisher cannot be verified."
                            checked: backend.allowUnsigned
                            onToggled: backend.allowUnsigned = !backend.allowUnsigned
                        }
                        MzCheck {
                            label: "Allow this installer to use the network"
                            hint: "Off by default. The network is denied unless you enable it; you can change this later for the installed app."
                            checked: backend.network
                            onToggled: backend.network = !backend.network
                        }
                        MzCheck {
                            label: "Create a desktop shortcut"
                            hint: "A shortcut is always added to Mzansi Start and the application menu."
                            checked: backend.desktopShortcut
                            onToggled: backend.desktopShortcut = !backend.desktopShortcut
                        }
                    }
                }

                // Notes from the inspector
                Rectangle {
                    width: parent.width
                    height: notesColumn.height + 28
                    radius: 14
                    color: colPanelDeep
                    border.width: 1
                    border.color: colBorder
                    Column {
                        id: notesColumn
                        x: 18
                        y: 14
                        width: parent.width - 36
                        spacing: 6
                        Text { text: "WHAT WILL HAPPEN"; color: colMuted; font.family: fontFamily; font.pixelSize: 10; font.letterSpacing: 1.2; font.bold: true }
                        Repeater {
                            model: backend.notes
                            Text {
                                width: notesColumn.width
                                text: "•  " + modelData
                                color: colMuted
                                font.family: fontFamily
                                font.pixelSize: 11
                                wrapMode: Text.WordWrap
                                lineHeight: 1.2
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 76
            color: "#0a1c2f"
            border.width: 1
            border.color: colBorder
            Text {
                anchors.left: parent.left
                anchors.leftMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 390
                wrapMode: Text.WordWrap
                text: backend.canInstall
                    ? "The installer will run as you, in a private mount namespace with its own Wine prefix."
                    : (backend.requiresConsent && !backend.allowUnsigned
                        ? "Confirm the warning above to enable installation."
                        : "Installation is unavailable until a compatible runtime is present.")
                color: colMuted
                font.family: fontFamily
                font.pixelSize: 12
            }
            Row {
                anchors.right: parent.right
                anchors.rightMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12
                MzButton { label: "Close"; onClicked: Qt.quit() }
                MzButton {
                    label: "Install application"
                    primary: true
                    enabled: backend.canInstall
                    onClicked: backend.install()
                }
            }
        }
    }

    // --------------------------------------------------------- Installing ---
    Item {
        anchors.fill: parent
        anchors.topMargin: header.height
        visible: busy
        Column {
            anchors.centerIn: parent
            width: 620
            spacing: 18
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Installing " + (backend.productName.length > 0 ? backend.productName : backend.fileName)
                color: colText
                font.family: fontFamily
                font.pixelSize: 23
                font.weight: Font.DemiBold
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: backend.phase
                color: colGold
                font.family: fontFamily
                font.pixelSize: 14
            }
            Rectangle {
                width: parent.width
                height: 16
                radius: 8
                color: "#14ffffff"
                border.width: 1
                border.color: colBorder
                Rectangle {
                    width: Math.max(16, parent.width * Math.max(0, Math.min(100, backend.progress)) / 100)
                    height: parent.height
                    radius: 8
                    color: colGold
                    Behavior on width { NumberAnimation { duration: 180 } }
                }
            }
            Row {
                width: parent.width
                Text { text: backend.progress + "%"; color: colText; font.family: fontFamily; font.pixelSize: 13; font.bold: true }
                Item { width: parent.width - 160; height: 1 }
                Text { text: "sandboxed as your user"; color: colMuted; font.family: fontFamily; font.pixelSize: 12 }
            }
            Rectangle {
                width: parent.width
                height: 176
                radius: 12
                color: "#06121e"
                border.width: 1
                border.color: colBorder
                Text {
                    anchors.fill: parent
                    anchors.margins: 14
                    text: backend.logTail.length > 0 ? backend.logTail : "The installer is running in its own prefix. Complete its wizard to continue; Mzansi waits for the whole sandbox to finish before registering anything."
                    color: colMuted
                    font.family: monoFamily
                    font.pixelSize: 11
                    wrapMode: Text.WrapAnywhere
                    verticalAlignment: Text.AlignBottom
                    clip: true
                }
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: "Cancelling stops the entire sandbox cgroup and removes the unfinished prefix. Nothing is registered unless the installer succeeds."
                color: colMuted
                font.family: fontFamily
                font.pixelSize: 11
            }
            MzButton { anchors.horizontalCenter: parent.horizontalCenter; label: "Cancel installation"; onClicked: backend.cancel() }
        }
    }

    // ------------------------------------------------------------ Success ---
    Item {
        anchors.fill: parent
        anchors.topMargin: header.height
        visible: succeeded
        Column {
            anchors.centerIn: parent
            width: 560
            spacing: 16
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 84
                height: 84
                radius: 42
                color: "#221b998b"
                border.width: 2
                border.color: colTeal
                Text { anchors.centerIn: parent; text: "✓"; color: colTeal; font.pixelSize: 42; font.bold: true }
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Installed " + backend.installedName
                color: colText
                font.family: fontFamily
                font.pixelSize: 25
                font.weight: Font.DemiBold
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "App ID  " + backend.installedAppId
                color: colGold
                font.family: monoFamily
                font.pixelSize: 12
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: backend.notice
                color: colMuted
                font.family: fontFamily
                font.pixelSize: 13
                lineHeight: 1.3
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: "The application has its own Wine prefix and starts again in the same sandbox from Mzansi Start. Network access is " + (backend.network ? "allowed" : "blocked") + "."
                color: colMuted
                opacity: 0.8
                font.family: fontFamily
                font.pixelSize: 11
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                MzButton { label: "Launch application"; primary: true; onClicked: backend.launchInstalled() }
                MzButton { label: "Done"; onClicked: Qt.quit() }
            }
        }
    }

    // -------------------------------------------------------------- Error ---
    Item {
        anchors.fill: parent
        anchors.topMargin: header.height
        visible: failed
        Flickable {
            anchors.fill: parent
            anchors.margins: 32
            contentWidth: width
            contentHeight: errorColumn.height
            clip: true
            Column {
                id: errorColumn
                width: parent.width
                spacing: 14
                Rectangle {
                    width: 62
                    height: 62
                    radius: 18
                    color: "#2ae07a5f"
                    border.width: 1
                    border.color: "#66e07a5f"
                    Text { anchors.centerIn: parent; text: state === "cancelled" ? "×" : "!"; color: colCoral; font.pixelSize: 32; font.bold: true }
                }
                Text {
                    text: state === "cancelled" ? "Installation cancelled" : (state === "inspectFailed" ? "Cannot install this file" : backend.errorMessage)
                    color: colText
                    font.family: fontFamily
                    font.pixelSize: 23
                    font.weight: Font.DemiBold
                }
                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: state === "cancelled" ? backend.notice : backend.errorDetail
                    color: colMuted
                    font.family: fontFamily
                    font.pixelSize: 13
                    lineHeight: 1.3
                }
                Rectangle {
                    width: parent.width
                    height: 54
                    radius: 12
                    color: colCard
                    border.width: 1
                    border.color: colBorder
                    Text {
                        anchors.fill: parent
                        anchors.margins: 12
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.WordWrap
                        text: "No application was registered. Failed or cancelled installations leave no prefix behind; you can fix the problem and retry."
                        color: colMuted
                        font.family: fontFamily
                        font.pixelSize: 12
                    }
                }
                Rectangle {
                    visible: backend.logTail.length > 0
                    width: parent.width
                    height: 150
                    radius: 12
                    color: "#06121e"
                    border.width: 1
                    border.color: colBorder
                    Text {
                        anchors.fill: parent
                        anchors.margins: 12
                        text: backend.logTail
                        color: colMuted
                        font.family: monoFamily
                        font.pixelSize: 10
                        wrapMode: Text.WrapAnywhere
                        clip: true
                    }
                }
                Row {
                    spacing: 12
                    MzButton { visible: backend.kind === "exe" || backend.kind === "msi"; label: "Back"; onClicked: backend.backToReview() }
                    MzButton { label: "Close"; primary: true; onClicked: Qt.quit() }
                }
            }
        }
    }
}
