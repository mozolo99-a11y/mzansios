import QtQuick
import QtQuick.Window

Window {
    id: root
    width: 680
    height: 720
    visible: false
    flags: Qt.FramelessWindowHint
    color: "transparent"
    title: "Mzansi Start"

    readonly property string fontFamily: "Noto Sans"
    readonly property color colText: "#f4f1de"
    readonly property color colMuted: "#9fb3c8"
    readonly property color colGold: "#f4b942"
    readonly property color colTeal: "#1b998b"
    readonly property real tileWidth: (width - 48 - 36) / 4

    property string query: ""

    // Reactive views over the backend's application list.
    property var apps: backend.applications
    property var pinnedApps: apps.filter(function (app) { return app.pinned; })
    property var recentApps: {
        var recent = apps.filter(function (app) { return app.recent; });
        recent.sort(function (a, b) { return a.recentIndex - b.recentIndex; });
        return recent.slice(0, 5);
    }
    property var filteredApps: {
        var needle = query.trim().toLowerCase();
        if (needle.length === 0) {
            return apps;
        }
        return apps.filter(function (app) {
            var haystack = [app.name, app.genericName, app.comment, app.keywords, app.categories]
                .join(" ").toLowerCase();
            return haystack.indexOf(needle) !== -1;
        });
    }
    property var listModel: {
        var result = [];
        var source = filteredApps;
        for (var i = 0; i < source.length; ++i) {
            var app = source[i];
            var letter = app.name.length > 0 ? app.name.charAt(0).toUpperCase() : "#";
            if (!/[A-Z]/.test(letter)) {
                letter = "#";
            }
            result.push({
                id: app.id,
                name: app.name,
                genericName: app.genericName,
                comment: app.comment,
                icon: app.icon,
                pinned: app.pinned,
                recent: app.recent,
                section: letter,
                flatIndex: i
            });
        }
        return result;
    }
    readonly property bool searching: query.trim().length > 0
    readonly property bool keyboardFocusOnList: resultsView.activeFocus
    readonly property string resultHint: searching
        ? (listModel.length === 1 ? "1 result" : listModel.length + " results")
        : (apps.length === 1 ? "1 application" : apps.length + " applications")

    function launchApp(id) {
        if (backend.launch(id)) {
            Qt.quit();
        }
    }

    function launchCurrent() {
        if (resultsView.currentIndex >= 0 && resultsView.currentIndex < filteredApps.length) {
            launchApp(filteredApps[resultsView.currentIndex].id);
        }
    }

    // Only close on focus loss after the menu has actually been active once.
    // When launched from the panel button the Wayland layer surface can be
    // shown a moment before the compositor gives it keyboard focus; closing on
    // that first inactive frame made the menu vanish immediately on slower boots.
    property bool activatedSinceShown: false
    onVisibleChanged: {
        if (visible) {
            activatedSinceShown = active;
            openAnimation.restart();
            searchInput.forceActiveFocus();
        } else {
            deactivateClose.stop();
        }
    }
    onActiveChanged: {
        if (active) {
            activatedSinceShown = true;
            deactivateClose.stop();
        } else if (visible && activatedSinceShown && !testMode) {
            deactivateClose.restart();
        }
    }

    Timer {
        id: deactivateClose
        interval: 220
        onTriggered: Qt.quit()
    }

    Connections {
        target: backend
        function onErrorMessageChanged() {
            if (backend.errorMessage.length > 0) {
                errorTimer.restart();
            }
        }
    }
    Timer {
        id: errorTimer
        interval: 5000
        onTriggered: backend.clearError()
    }

    // ------------------------------------------------------------------ UI ---
    Item {
        id: panel
        anchors.fill: parent
        opacity: 0
        scale: 0.97
        transformOrigin: Item.BottomLeft

        ParallelAnimation {
            id: openAnimation
            NumberAnimation { target: panel; property: "opacity"; from: 0; to: 1; duration: 160; easing.type: Easing.OutCubic }
            NumberAnimation { target: panel; property: "scale"; from: 0.97; to: 1; duration: 190; easing.type: Easing.OutCubic }
        }

        Rectangle {
            id: backdrop
            anchors.fill: parent
            radius: 18
            color: "#f5071624"
            border.width: 1
            border.color: "#3d6f96b8"
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#fb0c2134" }
                GradientStop { position: 0.55; color: "#f9081928" }
                GradientStop { position: 1.0; color: "#f706131f" }
            }
        }

        // Soft highlight line along the top edge for a polished glass feel.
        Rectangle {
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: 1
            height: 1
            radius: 1
            color: "#30f4f1de"
        }

        // ------------------------------------------------------------ Header --
        Item {
            id: header
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: 132

            Image {
                id: logo
                x: 24
                y: 20
                width: 40
                height: 40
                source: "image://theme/mzansi-logo"
                sourceSize.width: 40
                sourceSize.height: 40
                smooth: true
            }

            Text {
                x: 74
                y: 21
                text: "Mzansi OS"
                color: root.colText
                font.family: root.fontFamily
                font.pixelSize: 21
                font.weight: Font.Bold
            }
            Text {
                x: 75
                y: 49
                text: "OUR OS. OUR WAY."
                color: root.colGold
                font.family: root.fontFamily
                font.pixelSize: 11
                font.letterSpacing: 1.5
                font.weight: Font.DemiBold
            }

            Row {
                anchors.right: parent.right
                anchors.rightMargin: 20
                anchors.top: parent.top
                anchors.topMargin: 21
                spacing: 10

                Rectangle {
                    width: 32
                    height: 32
                    radius: 16
                    anchors.verticalCenter: parent.verticalCenter
                    color: root.colTeal
                    border.width: 1
                    border.color: "#80f4b942"
                    Text {
                        anchors.centerIn: parent
                        text: backend.avatarInitials
                        color: "#ffffff"
                        font.family: root.fontFamily
                        font.pixelSize: 12
                        font.weight: Font.Bold
                    }
                }

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 1
                    Text {
                        text: backend.fullName
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: backend.userName + "  ·  " + backend.hostName
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 11
                    }
                }

                Rectangle {
                    id: closeButton
                    width: 30
                    height: 30
                    radius: 8
                    anchors.verticalCenter: parent.verticalCenter
                    color: closeMouse.containsMouse ? "#26ffffff" : "transparent"
                    Behavior on color { ColorAnimation { duration: 90 } }
                    Text {
                        anchors.centerIn: parent
                        text: "×"
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 19
                    }
                    MouseArea {
                        id: closeMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Qt.quit()
                    }
                }
            }

            // Search field
            Rectangle {
                id: searchBar
                x: 24
                y: 82
                width: parent.width - 48
                height: 42
                radius: 12
                color: "#c20f2538"
                border.width: 1
                border.color: searchInput.activeFocus ? "#b3f4b942" : "#33ffffff"
                Behavior on border.color { ColorAnimation { duration: 100 } }

                MouseArea {
                    anchors.fill: parent
                    onClicked: searchInput.forceActiveFocus()
                }

                Image {
                    x: 14
                    anchors.verticalCenter: parent.verticalCenter
                    width: 18
                    height: 18
                    source: "qrc:/icons/search.png"
                    sourceSize.width: 18
                    sourceSize.height: 18
                    smooth: true
                    opacity: 0.95
                }

                TextInput {
                    id: searchInput
                    x: 42
                    height: parent.height
                    width: parent.width - 42 - 40
                    verticalAlignment: TextInput.AlignVCenter
                    color: root.colText
                    selectionColor: root.colTeal
                    selectedTextColor: "#ffffff"
                    font.family: root.fontFamily
                    font.pixelSize: 15
                    selectByMouse: true
                    clip: true
                    onTextChanged: {
                        root.query = text;
                        resultsView.currentIndex = 0;
                    }
                    Keys.onDownPressed: function (event) {
                        if (root.filteredApps.length > 0) {
                            resultsView.forceActiveFocus();
                            resultsView.currentIndex = Math.max(0, Math.min(resultsView.currentIndex, root.filteredApps.length - 1));
                        }
                        event.accepted = true;
                    }
                    Keys.onReturnPressed: function (event) {
                        if (root.filteredApps.length > 0) {
                            root.launchApp(root.filteredApps[0].id);
                        }
                        event.accepted = true;
                    }
                    Keys.onEnterPressed: function (event) {
                        if (root.filteredApps.length > 0) {
                            root.launchApp(root.filteredApps[0].id);
                        }
                        event.accepted = true;
                    }
                    Keys.onEscapePressed: function (event) {
                        Qt.quit();
                        event.accepted = true;
                    }
                }

                Text {
                    anchors.left: searchInput.left
                    anchors.verticalCenter: parent.verticalCenter
                    visible: searchInput.text.length === 0
                    text: "Search applications..."
                    color: "#7f9fb3c8"
                    font.family: root.fontFamily
                    font.pixelSize: 14
                }

                Rectangle {
                    anchors.right: parent.right
                    anchors.rightMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 28
                    height: 28
                    radius: 8
                    visible: searchInput.text.length > 0
                    color: clearMouse.containsMouse ? "#26ffffff" : "transparent"
                    Text {
                        anchors.centerIn: parent
                        text: "×"
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 17
                    }
                    MouseArea {
                        id: clearMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            searchInput.text = "";
                            searchInput.forceActiveFocus();
                        }
                    }
                }
            }
        }

        // ------------------------------------------------------- App list -----
        ListView {
            id: resultsView
            anchors.top: header.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: footer.top
            anchors.leftMargin: 24
            anchors.rightMargin: 24
            clip: true
            spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 900
            model: root.listModel
            section.property: "section"
            section.labelPositioning: ViewSection.InlineLabels
            section.delegate: Item {
                width: root.width - 48
                height: 34
                Text {
                    x: 2
                    anchors.verticalCenter: parent.verticalCenter
                    text: section
                    color: root.colGold
                    font.family: root.fontFamily
                    font.pixelSize: 13
                    font.weight: Font.Bold
                }
                Rectangle {
                    x: 22
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 22
                    height: 1
                    color: "#1fffffff"
                }
            }

            header: Item {
                width: resultsView.width
                height: headerColumn.implicitHeight + 6

                Column {
                    id: headerColumn
                    x: 0
                    width: parent.width
                    spacing: 12

                    // Pinned applications
                    Item {
                        width: parent.width
                        height: pinnedColumn.implicitHeight
                        visible: !root.searching

                        Column {
                            id: pinnedColumn
                            width: parent.width
                            spacing: 10

                            Item {
                                width: parent.width
                                height: 24
                                Text {
                                    anchors.left: parent.left
                                    anchors.bottom: parent.bottom
                                    text: "PINNED"
                                    color: root.colGold
                                    font.family: root.fontFamily
                                    font.pixelSize: 11
                                    font.letterSpacing: 1.2
                                    font.weight: Font.DemiBold
                                }
                                Text {
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    text: "Right-click an app to pin or unpin"
                                    color: root.colMuted
                                    font.family: root.fontFamily
                                    font.pixelSize: 11
                                    opacity: 0.85
                                }
                            }

                            Grid {
                                id: pinnedGrid
                                width: parent.width
                                columns: 4
                                columnSpacing: 12
                                rowSpacing: 12
                                Repeater {
                                    model: root.pinnedApps
                                    delegate: PinnedTile {
                                        appData: modelData
                                        onLaunch: function (id) { root.launchApp(id); }
                                        onTogglePin: function (id) { backend.togglePin(id); }
                                    }
                                }
                            }
                        }
                    }

                    // Recent applications
                    Item {
                        width: parent.width
                        height: recentColumn.implicitHeight
                        visible: !root.searching && root.recentApps.length > 0

                        Column {
                            id: recentColumn
                            width: parent.width
                            spacing: 8

                            Text {
                                text: "RECENT"
                                color: root.colGold
                                font.family: root.fontFamily
                                font.pixelSize: 11
                                font.letterSpacing: 1.2
                                font.weight: Font.DemiBold
                            }

                            Flow {
                                width: parent.width
                                spacing: 8
                                Repeater {
                                    model: root.recentApps
                                    delegate: RecentChip {
                                        appData: modelData
                                        onLaunch: function (id) { root.launchApp(id); }
                                    }
                                }
                            }
                        }
                    }

                    // Section heading for all applications/results
                    Item {
                        width: parent.width
                        height: 24

                        Text {
                            anchors.left: parent.left
                            anchors.bottom: parent.bottom
                            text: root.searching ? "SEARCH RESULTS" : "ALL APPLICATIONS"
                            color: root.colGold
                            font.family: root.fontFamily
                            font.pixelSize: 11
                            font.letterSpacing: 1.2
                            font.weight: Font.DemiBold
                        }
                        Text {
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            text: root.resultHint
                            color: root.colMuted
                            font.family: root.fontFamily
                            font.pixelSize: 11
                        }
                    }
                }
            }

            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                width: root.width - 48
                height: 54
                radius: 10
                color: {
                    if (rowMouse.containsMouse) {
                        return "#203e5a";
                    }
                    if (resultsView.currentIndex === index && (resultsView.activeFocus || root.keyboardFocusOnList)) {
                        return "#1c4a63";
                    }
                    return "transparent";
                }
                border.width: (resultsView.currentIndex === index && resultsView.activeFocus) ? 1 : 0
                border.color: "#80f4b942"
                Behavior on color { ColorAnimation { duration: 80 } }

                Image {
                    id: appIcon
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    width: 34
                    height: 34
                    source: "image://theme/" + (row.modelData.icon || "application-x-executable")
                    sourceSize.width: 34
                    sourceSize.height: 34
                    smooth: true
                    asynchronous: true
                }

                Column {
                    anchors.left: appIcon.right
                    anchors.leftMargin: 12
                    anchors.right: pinButton.left
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2

                    Text {
                        width: parent.width
                        text: row.modelData.name
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 14
                        font.weight: Font.Medium
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width
                        text: row.modelData.comment.length > 0 ? row.modelData.comment : row.modelData.genericName
                        visible: text.length > 0
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }

                // Pin toggle (click does not launch the app)
                Rectangle {
                    id: pinButton
                    anchors.right: parent.right
                    anchors.rightMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 30
                    height: 30
                    radius: 8
                    color: pinMouse.containsMouse ? "#26ffffff" : "transparent"
                    Behavior on color { ColorAnimation { duration: 80 } }
                    Text {
                        anchors.centerIn: parent
                        text: row.modelData.pinned ? "★" : "☆"
                        color: row.modelData.pinned ? root.colGold : root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 16
                    }
                    MouseArea {
                        id: pinMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: backend.togglePin(row.modelData.id)
                    }
                }

                MouseArea {
                    id: rowMouse
                    anchors.fill: parent
                    anchors.rightMargin: 42
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onEntered: {
                        resultsView.currentIndex = index;
                    }
                    onClicked: function (mouse) {
                        if (mouse.button === Qt.LeftButton) {
                            root.launchApp(row.modelData.id);
                        } else if (mouse.button === Qt.RightButton) {
                            backend.togglePin(row.modelData.id);
                        }
                    }
                }
            }

            Keys.onReturnPressed: function (event) {
                root.launchCurrent();
                event.accepted = true;
            }
            Keys.onEnterPressed: function (event) {
                root.launchCurrent();
                event.accepted = true;
            }
            Keys.onEscapePressed: function (event) {
                Qt.quit();
                event.accepted = true;
            }
            Keys.onPressed: function (event) {
                // Typing while the list has focus returns to the search field.
                if (event.text.length > 0 && event.key !== Qt.Key_Space) {
                    searchInput.forceActiveFocus();
                    searchInput.text += event.text;
                    event.accepted = true;
                }
            }
        }

        // Empty search state
        Column {
            anchors.centerIn: resultsView
            spacing: 8
            visible: root.listModel.length === 0
            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 44
                height: 44
                source: "qrc:/icons/search.png"
                sourceSize.width: 44
                sourceSize.height: 44
                smooth: true
                opacity: 0.6
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: root.searching ? "No applications match \"" + root.query.trim() + "\"" : "No applications found"
                color: root.colText
                font.family: root.fontFamily
                font.pixelSize: 14
                font.weight: Font.DemiBold
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: root.searching ? "Try a shorter name or a different keyword." : "Check that desktop entries exist in the applications directories."
                color: root.colMuted
                font.family: root.fontFamily
                font.pixelSize: 12
            }
        }

        // Thin custom scroll indicator
        Rectangle {
            id: scrollIndicator
            visible: resultsView.contentHeight > resultsView.height
            anchors.right: resultsView.right
            anchors.rightMargin: -12
            y: resultsView.y + (resultsView.contentHeight > resultsView.height
                ? (resultsView.contentY / (resultsView.contentHeight - resultsView.height)) * (resultsView.height - height)
                : 0)
            width: 4
            height: Math.max(28, resultsView.height * resultsView.height / Math.max(1, resultsView.contentHeight))
            radius: 2
            color: "#4dffffff"
        }

        // ------------------------------------------------------------ Footer --
        Item {
            id: footer
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 56

            Rectangle {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                height: 1
                color: "#1fffffff"
            }

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 18
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6

                MzButton {
                    label: "Settings"
                    iconName: "settings"
                    onActivated: {
                        // open Settings through the same launch path, closing the menu on success.
                        if (backend.launch("systemsettings.desktop")) {
                            Qt.quit();
                        }
                    }
                }
            }

            Row {
                anchors.right: parent.right
                anchors.rightMargin: 18
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5

                MzButton {
                    label: "Log Out"
                    iconName: "logout"
                    onActivated: backend.sessionLogout()
                }
                MzButton {
                    label: "Restart"
                    iconName: "restart"
                    onActivated: backend.sessionReboot()
                }
                MzButton {
                    label: "Shut Down"
                    iconName: "shutdown"
                    danger: true
                    onActivated: backend.sessionPowerOff()
                }
            }
        }

        // Error toast
        Rectangle {
            id: errorToast
            z: 50
            visible: backend.errorMessage.length > 0
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: footer.top
            anchors.bottomMargin: 12
            width: Math.min(panel.width - 72, toastText.implicitWidth + 32)
            height: 38
            radius: 10
            color: "#f7e07a5f"
            border.width: 1
            border.color: "#80ffd9cf"
            Text {
                id: toastText
                anchors.centerIn: parent
                width: Math.min(implicitWidth, panel.width - 104)
                text: backend.errorMessage
                color: "#1b0f0b"
                font.family: root.fontFamily
                font.pixelSize: 12
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
        }
    }

    // ------------------------------------------------------- Components ------
    component PinnedTile: Rectangle {
        id: tile
        property var appData: ({})
        signal launch(string id)
        signal togglePin(string id)

        width: root.tileWidth
        height: 90
        radius: 13
        color: tileMouse.containsMouse ? "#1d3f5c" : "#b8132c43"
        border.width: 1
        border.color: tileMouse.containsMouse ? "#99f4b942" : "#24ffffff"
        Behavior on color { ColorAnimation { duration: 100 } }

        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 13
            width: 38
            height: 38
            source: "image://theme/" + (tile.appData.icon || "application-x-executable")
            sourceSize.width: 38
            sourceSize.height: 38
            smooth: true
            asynchronous: true
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 56
            width: parent.width - 16
            horizontalAlignment: Text.AlignHCenter
            text: tile.appData.name || ""
            color: root.colText
            font.family: root.fontFamily
            font.pixelSize: 12
            font.weight: Font.Medium
            elide: Text.ElideRight
            maximumLineCount: 2
            wrapMode: Text.Wrap
            lineHeight: 0.92
        }
        Rectangle {
            visible: !!tile.appData.pinned
            width: 6
            height: 6
            radius: 3
            color: root.colGold
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: 9
            anchors.rightMargin: 9
        }
        MouseArea {
            id: tileMouse
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.PointingHandCursor
            onClicked: function (mouse) {
                if (mouse.button === Qt.LeftButton) {
                    tile.launch(tile.appData.id);
                } else if (mouse.button === Qt.RightButton) {
                    tile.togglePin(tile.appData.id);
                }
            }
        }
    }

    component RecentChip: Rectangle {
        id: chip
        property var appData: ({})
        signal launch(string id)

        width: Math.min(190, chipRow.implicitWidth + 22)
        height: 34
        radius: 17
        color: chipMouse.containsMouse ? "#1d3f5c" : "#b8132c43"
        border.width: 1
        border.color: chipMouse.containsMouse ? "#80f4b942" : "#1fffffff"
        Behavior on color { ColorAnimation { duration: 90 } }

        Row {
            id: chipRow
            x: 11
            anchors.verticalCenter: parent.verticalCenter
            spacing: 7
            Image {
                width: 20
                height: 20
                anchors.verticalCenter: parent.verticalCenter
                source: "image://theme/" + (chip.appData.icon || "application-x-executable")
                sourceSize.width: 20
                sourceSize.height: 20
                smooth: true
                asynchronous: true
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 140)
                text: chip.appData.name || ""
                color: root.colText
                font.family: root.fontFamily
                font.pixelSize: 12
                elide: Text.ElideRight
            }
        }
        MouseArea {
            id: chipMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: chip.launch(chip.appData.id)
        }
    }

    component MzButton: Rectangle {
        id: button
        property string label: ""
        property string iconName: ""
        property bool danger: false
        signal activated()

        width: buttonRow.implicitWidth + 24
        height: 34
        radius: 9
        color: buttonMouse.containsMouse ? (button.danger ? "#44e07a5f" : "#332e86a8") : "transparent"
        border.width: 1
        border.color: buttonMouse.containsMouse ? (button.danger ? "#80e07a5f" : "#55f4b942") : "transparent"
        Behavior on color { ColorAnimation { duration: 90 } }

        Row {
            id: buttonRow
            anchors.centerIn: parent
            spacing: 7
            Image {
                width: 17
                height: 17
                anchors.verticalCenter: parent.verticalCenter
                source: "qrc:/icons/" + button.iconName + ".png"
                sourceSize.width: 17
                sourceSize.height: 17
                smooth: true
                opacity: 0.95
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: button.label
                color: buttonMouse.containsMouse && button.danger ? "#ffe2da" : "#f4f1de"
                font.family: "Noto Sans"
                font.pixelSize: 13
                font.weight: Font.Medium
            }
        }

        MouseArea {
            id: buttonMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: button.activated()
        }
    }
}
