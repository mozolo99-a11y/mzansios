import QtQuick
import QtQuick.Window

Window {
    id: root
    width: 1180
    height: 760
    minimumWidth: 940
    minimumHeight: 580
    visible: !initialFullscreen
    title: "Mzansi Explorer — " + backend.displayUrl
    color: "#081827"

    readonly property string fontFamily: "Noto Sans"
    readonly property color colText: "#f4f1de"
    readonly property color colMuted: "#9fb3c8"
    readonly property color colGold: "#f4b942"
    readonly property color colTeal: "#1b998b"
    readonly property color colCoral: "#e07a5f"
    readonly property color colCard: "#14ffffff"
    readonly property color colCardHover: "#22ffffff"
    readonly property color colBorder: "#26ffffff"
    readonly property color colSidebar: "#091a2b"
    readonly property color colTopBar: "#0b1f33"
    readonly property color colSelected: "#362e86a8"
    readonly property color colField: "#0f2538"
    readonly property real topBarHeight: 62
    readonly property real sidebarWidth: 238
    readonly property real colSizeWidth: 84
    readonly property real colModifiedWidth: 140

    property var entriesModel: backend.entries
    property var selectedUrls: ({})
    property int selectedCount: 0
    property bool editingLocation: false
    property string contextMode: ""
    property var contextEntry: null
    property real contextX: 0
    property real contextY: 0
    property string dialogMode: ""
    property string dialogInput: ""
    property var dialogProperties: ({})
    property string dialogTargetName: ""

    // Called from backend signals and UI actions.
    function clearSelection() {
        selectedUrls = ({});
        selectedCount = 0;
    }
    function updateSelectionCount() {
        selectedCount = Object.keys(selectedUrls).length;
    }
    function selectEntry(entry, additive) {
        var next = additive ? Object.assign({}, selectedUrls) : ({});
        if (additive && next[entry.url]) {
            delete next[entry.url];
        } else {
            next[entry.url] = true;
        }
        selectedUrls = next;
        updateSelectionCount();
    }
    function selectOnlyUrl(url) {
        var next = {};
        next[url] = true;
        selectedUrls = next;
        updateSelectionCount();
    }
    function selectedUrlList() {
        return Object.keys(selectedUrls);
    }
    function firstSelectedEntry() {
        for (var i = 0; i < entriesModel.length; ++i) {
            if (selectedUrls[entriesModel[i].url]) {
                return entriesModel[i];
            }
        }
        return null;
    }
    function pruneSelection() {
        var existing = {};
        for (var i = 0; i < entriesModel.length; ++i) {
            existing[entriesModel[i].url] = true;
        }
        var next = {};
        var keys = Object.keys(selectedUrls);
        var changed = false;
        for (var k = 0; k < keys.length; ++k) {
            if (existing[keys[k]]) {
                next[keys[k]] = true;
            } else {
                changed = true;
            }
        }
        if (changed) {
            selectedUrls = next;
            updateSelectionCount();
        }
    }

    function editLocation() {
        locationInput.text = backend.locationEditText;
        editingLocation = true;
        Qt.callLater(function () {
            locationInput.forceActiveFocus();
            locationInput.selectAll();
        });
    }
    function commitLocation() {
        var text = locationInput.text.trim();
        editingLocation = false;
        if (text.length > 0) {
            backend.openUrl(text);
        }
        fileList.forceActiveFocus();
    }
    function focusSearch() {
        searchInput.forceActiveFocus();
        searchInput.selectAll();
    }
    function submitSearch() {
        var text = searchInput.text.trim();
        if (text.length > 0) {
            backend.search(text);
        }
        fileList.forceActiveFocus();
    }

    function openContext(entry, x, y) {
        contextEntry = entry;
        contextX = x;
        contextY = y;
        contextMode = "context";
    }
    function closeContext() {
        contextMode = "";
    }
    function contextAction(action) {
        var entry = contextEntry;
        var urls = selectedUrlList();
        closeContext();
        if (entry === null) {
            return;
        }
        if (action === "open") {
            backend.openEntry(entry.url, entry.isDir);
        } else if (action === "containing") {
            backend.openContainingFolder(entry.url);
        } else if (action === "copy") {
            backend.copyEntries(urls);
        } else if (action === "cut") {
            backend.cutEntries(urls);
        } else if (action === "rename") {
            openRenameDialog(entry);
        } else if (action === "trash") {
            backend.trashEntries(urls);
        } else if (action === "delete") {
            openDeleteDialog();
        } else if (action === "properties") {
            openPropertiesDialog(entry);
        }
    }

    function openNewFolderDialog() {
        dialogTargetName = "";
        dialogMode = "newFolder";
        dialogField.text = "";
        dialogInput = "";
        dialogCard.forceActiveFocus();
        Qt.callLater(function () { dialogField.forceActiveFocus(); });
    }
    function openRenameDialog(entry) {
        dialogTargetName = entry.url;
        dialogMode = "rename";
        dialogField.text = entry.name;
        dialogInput = entry.name;
        dialogCard.forceActiveFocus();
        Qt.callLater(function () {
            dialogField.forceActiveFocus();
            dialogField.selectAll();
        });
    }
    function openDeleteDialog() {
        if (selectedCount === 0) {
            return;
        }
        dialogMode = "delete";
        dialogCard.forceActiveFocus();
    }
    function openPropertiesDialog(entry) {
        var props = backend.properties(entry.url);
        dialogProperties = props;
        dialogTargetName = entry.url;
        dialogMode = "properties";
        dialogCard.forceActiveFocus();
    }
    function closeDialog() {
        dialogMode = "";
        fileList.forceActiveFocus();
    }
    function confirmDialog() {
        if (dialogMode === "newFolder") {
            var folder = dialogInput.trim();
            dialogMode = "";
            backend.createFolder(folder);
        } else if (dialogMode === "rename") {
            var target = dialogTargetName;
            var newName = dialogInput.trim();
            dialogMode = "";
            backend.renameEntry(target, newName);
        } else if (dialogMode === "delete") {
            var urls = selectedUrlList();
            dialogMode = "";
            backend.deleteEntries(urls);
        } else {
            closeDialog();
        }
    }

    Connections {
        target: backend
        function onLocationChanged() {
            root.clearSelection();
            root.closeContext();
            root.editingLocation = false;
            if (root.dialogMode.length > 0) {
                root.dialogMode = "";
            }
            if (backend.isSearch) {
                searchInput.text = backend.searchQuery;
            } else {
                searchInput.text = "";
            }
        }
        function onEntriesChanged() {
            root.pruneSelection();
        }
    }

    Shortcut {
        sequence: "Ctrl+L"
        onActivated: {
            if (root.dialogMode.length === 0) {
                root.editLocation();
            }
        }
    }
    Shortcut {
        sequence: "Ctrl+F"
        onActivated: {
            if (root.dialogMode.length === 0) {
                root.focusSearch();
            }
        }
    }
    Shortcut {
        sequence: "Ctrl+H"
        onActivated: backend.showHidden = !backend.showHidden
    }
    Shortcut {
        sequence: "F5"
        onActivated: backend.refresh()
    }
    Shortcut {
        sequence: "Alt+Left"
        onActivated: backend.back()
    }
    Shortcut {
        sequence: "Alt+Right"
        onActivated: backend.forward()
    }
    Shortcut {
        sequence: "Alt+Up"
        onActivated: backend.up()
    }

    component MenuItem: Rectangle {
        property string label
        property string actionName
        property bool danger: false
        property bool showsSeparator: false
        width: contextColumn.width
        height: visible ? (33 + (showsSeparator ? 9 : 0)) : 0
        radius: 8
        color: menuMouse.containsMouse ? root.colCardHover : "transparent"
        Text {
            x: 12
            anchors.verticalCenter: parent.verticalCenter
            text: label
            color: danger ? root.colCoral : root.colText
            font.family: root.fontFamily
            font.pixelSize: 13
        }
        MouseArea {
            id: menuMouse
            anchors.fill: parent
            anchors.bottomMargin: showsSeparator ? 9 : 0
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.contextAction(actionName)
        }
        Rectangle {
            visible: showsSeparator
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: "#1affffff"
        }
    }

    Item {
        id: appRoot
        anchors.fill: parent

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#0c2134" }
                GradientStop { position: 0.55; color: "#091b2c" }
                GradientStop { position: 1.0; color: "#06131f" }
            }
        }

        // ------------------------------------------------------------ Top bar
        Rectangle {
            id: topBar
            x: 0
            y: 0
            width: parent.width
            height: root.topBarHeight
            color: root.colTopBar
            z: 10

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: "#1fffffff"
            }

            Image {
                x: 20
                anchors.verticalCenter: parent.verticalCenter
                width: 28
                height: 28
                source: "qrc:/icons/mzansi.png"
                sourceSize.width: 28
                sourceSize.height: 28
                smooth: true
            }
            Text {
                x: 56
                anchors.verticalCenter: parent.verticalCenter
                text: "Mzansi Explorer"
                color: root.colText
                font.family: root.fontFamily
                font.pixelSize: 17
                font.weight: Font.Bold
            }

            Row {
                id: navRow
                x: 214
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4

                Repeater {
                    model: [
                        { icon: "back", tip: "Back (Alt+Left)", enabled: backend.canGoBack, action: "back" },
                        { icon: "forward", tip: "Forward (Alt+Right)", enabled: backend.canGoForward, action: "forward" },
                        { icon: "up", tip: "Up (Alt+Up)", enabled: backend.canGoUp, action: "up" },
                        { icon: "refresh", tip: "Refresh (F5)", enabled: true, action: "refresh" },
                        { icon: "home", tip: "Home", enabled: true, action: "home" }
                    ]
                    delegate: Rectangle {
                        width: 34
                        height: 34
                        radius: 9
                        color: modelData.enabled && (navMouse.containsMouse || activeFocus) ? root.colCardHover : "transparent"
                        opacity: modelData.enabled ? 1.0 : 0.35
                        activeFocusOnTab: modelData.enabled
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.tip
                        Image {
                            anchors.centerIn: parent
                            width: 19
                            height: 19
                            source: "qrc:/icons/" + modelData.icon + ".png"
                            sourceSize.width: 19
                            sourceSize.height: 19
                            smooth: true
                        }
                        MouseArea {
                            id: navMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (!modelData.enabled) {
                                    return;
                                }
                                if (modelData.action === "back") {
                                    backend.back();
                                } else if (modelData.action === "forward") {
                                    backend.forward();
                                } else if (modelData.action === "up") {
                                    backend.up();
                                } else if (modelData.action === "refresh") {
                                    backend.refresh();
                                } else {
                                    backend.goHome();
                                }
                            }
                        }
                        Keys.onReturnPressed: {
                            if (modelData.enabled) {
                                navMouse.clicked(null);
                            }
                        }
                    }
                }
            }

            // Location bar: breadcrumbs, or an editable URL field after a click / Ctrl+L.
            Rectangle {
                id: locationBar
                anchors.left: navRow.right
                anchors.leftMargin: 12
                anchors.right: searchBar.left
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                height: 38
                radius: 10
                color: root.colField
                border.width: 1
                border.color: locationInput.activeFocus ? "#b3f4b942" : "#33ffffff"
                Behavior on border.color { ColorAnimation { duration: 100 } }

                MouseArea {
                    anchors.fill: parent
                    enabled: !root.editingLocation
                    cursorShape: Qt.IBeamCursor
                    onClicked: root.editLocation()
                }

                Flickable {
                    id: crumbFlick
                    visible: !root.editingLocation
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    clip: true
                    interactive: false
                    contentWidth: crumbRow.width
                    contentHeight: height
                    boundsBehavior: Flickable.StopAtBounds
                    onWidthChanged: contentX = Math.max(0, contentWidth - width)

                    Row {
                        id: crumbRow
                        height: crumbFlick.height
                        spacing: 4

                        Repeater {
                            model: backend.breadcrumbs
                            delegate: Item {
                                height: crumbFlick.height
                                width: crumbText.implicitWidth + (index > 0 ? crumbSep.implicitWidth + 8 : 0)

                                Text {
                                    id: crumbSep
                                    visible: index > 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: "›"
                                    color: "#668fa8bd"
                                    font.family: root.fontFamily
                                    font.pixelSize: 14
                                }
                                Text {
                                    id: crumbText
                                    x: index > 0 ? crumbSep.implicitWidth + 6 : 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.text
                                    color: crumbMouse.containsMouse ? root.colGold
                                           : (index === backend.breadcrumbs.length - 1 ? root.colText : root.colMuted)
                                    font.family: root.fontFamily
                                    font.pixelSize: 13
                                    font.weight: index === backend.breadcrumbs.length - 1 ? Font.DemiBold : Font.Normal
                                    elide: Text.ElideMiddle
                                    width: Math.min(implicitWidth, 260)
                                }
                                MouseArea {
                                    id: crumbMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (modelData.url.length > 0 && modelData.url !== backend.currentUrl) {
                                            backend.openUrl(modelData.url);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                TextInput {
                    id: locationInput
                    visible: root.editingLocation
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    color: root.colText
                    selectionColor: root.colTeal
                    selectedTextColor: "#ffffff"
                    font.family: root.fontFamily
                    font.pixelSize: 13
                    selectByMouse: true
                    clip: true
                    Accessible.role: Accessible.EditableText
                    Accessible.name: "Location"
                    onAccepted: root.commitLocation()
                    Keys.onEscapePressed: function (event) {
                        root.editingLocation = false;
                        fileList.forceActiveFocus();
                        event.accepted = true;
                    }
                }
            }

            // Search-in-folder field.
            Rectangle {
                id: searchBar
                anchors.right: parent.right
                anchors.rightMargin: 20
                anchors.verticalCenter: parent.verticalCenter
                width: 236
                height: 38
                radius: 10
                color: root.colField
                border.width: 1
                border.color: searchInput.activeFocus ? "#b3f4b942" : "#33ffffff"
                Behavior on border.color { ColorAnimation { duration: 100 } }

                Image {
                    x: 12
                    anchors.verticalCenter: parent.verticalCenter
                    width: 15
                    height: 15
                    source: "qrc:/icons/search.png"
                    sourceSize.width: 15
                    sourceSize.height: 15
                    smooth: true
                    opacity: 0.9
                }
                TextInput {
                    id: searchInput
                    x: 36
                    height: parent.height
                    width: parent.width - 36 - 32
                    verticalAlignment: TextInput.AlignVCenter
                    color: root.colText
                    selectionColor: root.colTeal
                    selectedTextColor: "#ffffff"
                    font.family: root.fontFamily
                    font.pixelSize: 13
                    selectByMouse: true
                    clip: true
                    Accessible.role: Accessible.EditableText
                    Accessible.name: "Search this folder"
                    onAccepted: root.submitSearch()
                    Keys.onEscapePressed: function (event) {
                        text = "";
                        fileList.forceActiveFocus();
                        event.accepted = true;
                    }
                }
                Text {
                    anchors.left: searchInput.left
                    anchors.verticalCenter: parent.verticalCenter
                    visible: searchInput.text.length === 0
                    text: "Search this folder"
                    color: "#7f9fb3c8"
                    font.family: root.fontFamily
                    font.pixelSize: 13
                }
                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    visible: searchInput.text.length > 0
                    text: "×"
                    color: clearSearchMouse.containsMouse ? root.colText : root.colMuted
                    font.family: root.fontFamily
                    font.pixelSize: 17
                    MouseArea {
                        id: clearSearchMouse
                        anchors.fill: parent
                        anchors.margins: -8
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

        // ------------------------------------------------------------ Sidebar
        Rectangle {
            id: sidebar
            x: 0
            y: root.topBarHeight
            width: root.sidebarWidth
            height: root.height - root.topBarHeight
            color: root.colSidebar

            Rectangle {
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: 1
                color: "#1affffff"
            }

            // User card
            Item {
                id: userCard
                x: 14
                y: 12
                width: sidebar.width - 28
                height: 44

                Rectangle {
                    x: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 32
                    height: 32
                    radius: 16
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
                    x: 50
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 50
                    spacing: 1
                    Text {
                        width: parent.width
                        text: backend.userName
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width
                        text: backend.hostName
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }
            }
            Rectangle {
                id: userDivider
                x: 14
                y: userCard.y + userCard.height + 8
                width: sidebar.width - 28
                height: 1
                color: "#14ffffff"
            }

            Flickable {
                id: placesFlick
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: userDivider.bottom
                anchors.topMargin: 6
                anchors.bottom: parent.bottom
                clip: true
                contentWidth: width
                contentHeight: placesColumn.height + 20
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: placesColumn
                    x: 10
                    y: 2
                    width: placesFlick.width - 20
                    spacing: 0

                    Repeater {
                        model: backend.places
                        delegate: Item {
                            id: placeEntry
                            width: placesColumn.width
                            height: modelData.kind === "group" ? 26 : 36
                            readonly property bool isPlace: modelData.kind === "place"
                            readonly property bool selected: isPlace && backend.currentUrl === modelData.url

                            Text {
                                visible: !placeEntry.isPlace
                                x: 10
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 4
                                text: modelData.kind === "group" ? modelData.text.toUpperCase() : ""
                                color: root.colMuted
                                font.family: root.fontFamily
                                font.pixelSize: 10
                                font.letterSpacing: 1.2
                                font.weight: Font.DemiBold
                            }

                            Rectangle {
                                visible: placeEntry.isPlace
                                anchors.fill: parent
                                anchors.topMargin: 1
                                anchors.bottomMargin: 1
                                radius: 9
                                color: placeEntry.selected ? "#26f4b942" : (placeMouse.containsMouse ? "#14ffffff" : "transparent")
                                border.width: activeFocus && !placeEntry.selected ? 1 : 0
                                border.color: "#80f4b942"
                                activeFocusOnTab: placeEntry.isPlace
                                Accessible.role: Accessible.Button
                                Accessible.name: placeEntry.isPlace ? modelData.text : ""
                                Behavior on color { ColorAnimation { duration: 90 } }

                                Image {
                                    x: 12
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 18
                                    height: 18
                                    source: placeEntry.isPlace ? "image://theme/" + modelData.icon : ""
                                    sourceSize.width: 18
                                    sourceSize.height: 18
                                    smooth: true
                                }
                                Text {
                                    x: 40
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 40 - (modelData.ejectable ? 34 : 8)
                                    text: placeEntry.isPlace ? modelData.text : ""
                                    color: placeEntry.selected ? root.colGold : root.colText
                                    font.family: root.fontFamily
                                    font.pixelSize: 13
                                    font.weight: placeEntry.selected ? Font.DemiBold : Font.Normal
                                    elide: Text.ElideRight
                                }
                                MouseArea {
                                    id: placeMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (placeEntry.isPlace) {
                                            backend.activatePlace(modelData.url);
                                        }
                                    }
                                }
                                Keys.onReturnPressed: if (placeEntry.isPlace) backend.activatePlace(modelData.url)
                                Keys.onEnterPressed: if (placeEntry.isPlace) backend.activatePlace(modelData.url)

                                Rectangle {
                                    visible: placeEntry.isPlace && modelData.ejectable
                                    anchors.right: parent.right
                                    anchors.rightMargin: 4
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 26
                                    height: 26
                                    radius: 7
                                    color: ejectMouse.containsMouse ? "#26ffffff" : "transparent"
                                    Image {
                                        anchors.centerIn: parent
                                        width: 15
                                        height: 15
                                        source: "qrc:/icons/eject.png"
                                        sourceSize.width: 15
                                        sourceSize.height: 15
                                        smooth: true
                                    }
                                    MouseArea {
                                        id: ejectMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: backend.ejectPlace(modelData.url)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // --------------------------------------------------------- Main area
        Item {
            id: contentArea
            x: root.sidebarWidth
            y: root.topBarHeight
            width: root.width - root.sidebarWidth
            height: root.height - root.topBarHeight

            // Error / permission-denied banner
            Rectangle {
                id: errorBanner
                visible: backend.errorMessage.length > 0
                x: 20
                y: 12
                width: parent.width - 44
                height: errorText.implicitHeight + 24
                radius: 12
                color: "#2be07a5f"
                border.width: 1
                border.color: "#99e07a5f"
                z: 5

                Rectangle {
                    x: 14
                    anchors.verticalCenter: parent.verticalCenter
                    width: 20
                    height: 20
                    radius: 10
                    color: root.colCoral
                    Text {
                        anchors.centerIn: parent
                        text: "!"
                        color: "#1b1006"
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        font.weight: Font.Bold
                    }
                }
                Text {
                    id: errorText
                    x: 44
                    y: 12
                    width: parent.width - 44 - 44
                    text: backend.errorMessage
                    color: "#ffe9d6"
                    font.family: root.fontFamily
                    font.pixelSize: 13
                    lineHeight: 1.25
                    wrapMode: Text.WordWrap
                }
                Rectangle {
                    anchors.right: parent.right
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    width: 28
                    height: 28
                    radius: 8
                    color: dismissErrorMouse.containsMouse ? "#26ffffff" : "transparent"
                    Text {
                        anchors.centerIn: parent
                        text: "×"
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 18
                    }
                    MouseArea {
                        id: dismissErrorMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: backend.clearError()
                    }
                }
            }

            // Toolbar
            Item {
                id: toolbar
                anchors.top: errorBanner.visible ? errorBanner.bottom : parent.top
                anchors.topMargin: errorBanner.visible ? 10 : 12
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 20
                anchors.rightMargin: 24
                height: 34

                Row {
                    id: toolbarButtons
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    // New folder
                    Rectangle {
                        width: 118
                        height: 34
                        radius: 9
                        color: newFolderMouse.containsMouse ? root.colCardHover : root.colCard
                        border.width: 1
                        border.color: root.colBorder
                        opacity: backend.isSearch ? 0.4 : 1.0
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: "New folder"
                        Behavior on color { ColorAnimation { duration: 90 } }
                        Image {
                            x: 10
                            anchors.verticalCenter: parent.verticalCenter
                            width: 16
                            height: 16
                            source: "qrc:/icons/newfolder.png"
                            sourceSize.width: 16
                            sourceSize.height: 16
                            smooth: true
                        }
                        Text {
                            x: 32
                            anchors.verticalCenter: parent.verticalCenter
                            text: "New folder"
                            color: root.colText
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: newFolderMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (!backend.isSearch) {
                                    root.openNewFolderDialog();
                                }
                            }
                        }
                        Keys.onReturnPressed: if (!backend.isSearch) root.openNewFolderDialog()
                    }

                    // Open terminal
                    Rectangle {
                        width: 138
                        height: 34
                        radius: 9
                        color: terminalMouse.containsMouse ? root.colCardHover : root.colCard
                        border.width: 1
                        border.color: root.colBorder
                        opacity: backend.isLocalFolder ? 1.0 : 0.4
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: "Open terminal here"
                        Behavior on color { ColorAnimation { duration: 90 } }
                        Image {
                            x: 10
                            anchors.verticalCenter: parent.verticalCenter
                            width: 16
                            height: 16
                            source: "qrc:/icons/terminal.png"
                            sourceSize.width: 16
                            sourceSize.height: 16
                            smooth: true
                        }
                        Text {
                            x: 32
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Terminal here"
                            color: root.colText
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: terminalMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: backend.openInTerminal()
                        }
                        Keys.onReturnPressed: backend.openInTerminal()
                    }

                    // Show hidden
                    Rectangle {
                        width: 112
                        height: 34
                        radius: 9
                        color: hiddenMouse.containsMouse ? root.colCardHover : (backend.showHidden ? "#1f1b998b" : root.colCard)
                        border.width: 1
                        border.color: backend.showHidden ? "#801b998b" : root.colBorder
                        activeFocusOnTab: true
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: "Show hidden files"
                        Accessible.checkable: true
                        Accessible.checked: backend.showHidden
                        Behavior on color { ColorAnimation { duration: 90 } }
                        Rectangle {
                            x: 11
                            anchors.verticalCenter: parent.verticalCenter
                            width: 14
                            height: 14
                            radius: 4
                            color: backend.showHidden ? root.colTeal : "transparent"
                            border.width: 1
                            border.color: backend.showHidden ? root.colTeal : root.colMuted
                            Text {
                                anchors.centerIn: parent
                                visible: backend.showHidden
                                text: "✓"
                                color: "#ffffff"
                                font.family: root.fontFamily
                                font.pixelSize: 10
                                font.weight: Font.Bold
                            }
                        }
                        Text {
                            x: 32
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Show hidden"
                            color: root.colText
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: hiddenMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: backend.showHidden = !backend.showHidden
                        }
                        Keys.onReturnPressed: backend.showHidden = !backend.showHidden
                    }

                    // Paste
                    Rectangle {
                        visible: backend.hasClipboard
                        width: 96
                        height: 34
                        radius: 9
                        color: pasteMouse.containsMouse ? "#33f4b942" : "#1ff4b942"
                        border.width: 1
                        border.color: "#66f4b942"
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: backend.clipboardIsCut ? "Move items here" : "Paste items here"
                        Behavior on color { ColorAnimation { duration: 90 } }
                        Text {
                            anchors.centerIn: parent
                            text: "Paste"
                            color: root.colGold
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: pasteMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: backend.paste()
                        }
                        Keys.onReturnPressed: backend.paste()
                    }
                }

                Text {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, parent.width - toolbarButtons.width - 16)
                    text: {
                        if (root.selectedCount > 0) {
                            return root.selectedCount === 1 ? "1 selected" : root.selectedCount + " selected";
                        }
                        if (backend.hasClipboard) {
                            return backend.clipboardCount + (backend.clipboardIsCut ? " item cut" : " item copied");
                        }
                        return "";
                    }
                    color: root.colMuted
                    font.family: root.fontFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignRight
                }
            }

            // File list card
            Rectangle {
                id: listCard
                anchors.top: toolbar.bottom
                anchors.topMargin: 8
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 20
                anchors.rightMargin: 24
                anchors.bottom: statusBar.top
                anchors.bottomMargin: 8
                radius: 14
                color: root.colCard
                border.width: 1
                border.color: root.colBorder
                clip: true

                // Column header
                Rectangle {
                    id: listHeader
                    x: 0
                    y: 0
                    width: parent.width
                    height: 34
                    color: "#0affffff"
                    radius: 14
                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: 15
                        color: "#0affffff"
                    }
                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: 1
                        color: "#14ffffff"
                    }
                    Text {
                        x: 46
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Name"
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.6
                    }
                    Text {
                        anchors.right: modifiedHeader.left
                        anchors.rightMargin: 16
                        anchors.verticalCenter: parent.verticalCenter
                        width: root.colSizeWidth
                        horizontalAlignment: Text.AlignRight
                        text: "Size"
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.6
                    }
                    Text {
                        id: modifiedHeader
                        anchors.right: parent.right
                        anchors.rightMargin: 18
                        anchors.verticalCenter: parent.verticalCenter
                        width: root.colModifiedWidth
                        horizontalAlignment: Text.AlignRight
                        text: "Modified"
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.6
                    }
                }

                // Indeterminate loading bar
                Rectangle {
                    id: loadingBar
                    visible: backend.loading
                    y: listHeader.height
                    width: listCard.width / 3
                    height: 2
                    radius: 1
                    color: root.colGold
                    z: 6
                    NumberAnimation on x {
                        from: -listCard.width / 3
                        to: listCard.width
                        duration: 1100
                        loops: Animation.Infinite
                        running: loadingBar.visible
                    }
                }

                ListView {
                    id: fileList
                    anchors.top: listHeader.bottom
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    clip: true
                    focus: true
                    boundsBehavior: Flickable.StopAtBounds
                    cacheBuffer: 900
                    model: root.entriesModel
                    spacing: 0
                    highlightMoveDuration: 0
                    keyNavigationEnabled: true

                    Keys.onReturnPressed: {
                        if (currentIndex >= 0 && currentIndex < root.entriesModel.length) {
                            var entry = root.entriesModel[currentIndex];
                            backend.openEntry(entry.url, entry.isDir);
                        }
                    }
                    Keys.onEnterPressed: {
                        if (currentIndex >= 0 && currentIndex < root.entriesModel.length) {
                            var entry = root.entriesModel[currentIndex];
                            backend.openEntry(entry.url, entry.isDir);
                        }
                    }
                    Keys.onDeletePressed: {
                        if (root.selectedCount !== 1 && currentIndex >= 0 && currentIndex < root.entriesModel.length) {
                            root.selectOnlyUrl(root.entriesModel[currentIndex].url);
                        }
                        if (root.selectedCount > 0) {
                            root.openDeleteDialog();
                        }
                    }
                    Keys.onPressed: function (event) {
                        if (event.key === Qt.Key_Backspace && event.modifiers === Qt.NoModifier) {
                            backend.up();
                            event.accepted = true;
                        } else if (event.key === Qt.Key_F2) {
                            if (root.selectedCount === 0 && currentIndex >= 0 && currentIndex < root.entriesModel.length) {
                                root.selectOnlyUrl(root.entriesModel[currentIndex].url);
                            }
                            var entry = root.firstSelectedEntry();
                            if (entry !== null && !backend.isSearch) {
                                root.openRenameDialog(entry);
                            }
                            event.accepted = true;
                        } else if (event.key === Qt.Key_A && (event.modifiers & Qt.ControlModifier)) {
                            var all = {};
                            for (var i = 0; i < root.entriesModel.length; ++i) {
                                all[root.entriesModel[i].url] = true;
                            }
                            root.selectedUrls = all;
                            root.updateSelectionCount();
                            event.accepted = true;
                        } else if (event.key === Qt.Key_C && (event.modifiers & Qt.ControlModifier)) {
                            backend.copyEntries(root.selectedUrlList());
                            event.accepted = true;
                        } else if (event.key === Qt.Key_X && (event.modifiers & Qt.ControlModifier)) {
                            backend.cutEntries(root.selectedUrlList());
                            event.accepted = true;
                        } else if (event.key === Qt.Key_V && (event.modifiers & Qt.ControlModifier)) {
                            backend.paste();
                            event.accepted = true;
                        }
                    }

                    delegate: Rectangle {
                        id: row
                        readonly property bool selected: root.selectedUrls[modelData.url] === true
                        readonly property bool hasLocation: modelData.location.length > 0
                        readonly property real nameWidth: listCard.width - 46 - 12 - root.colSizeWidth - 16 - root.colModifiedWidth - 18
                        width: fileList.width
                        height: hasLocation ? 48 : 38
                        color: selected ? root.colSelected : (rowMouse.containsMouse ? "#12ffffff" : "transparent")
                        Behavior on color { ColorAnimation { duration: 70 } }

                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 1
                            color: "#0fffffff"
                        }
                        Rectangle {
                            visible: row.selected
                            x: 0
                            y: 6
                            width: 3
                            height: parent.height - 12
                            radius: 2
                            color: root.colGold
                        }

                        Image {
                            x: 14
                            anchors.verticalCenter: parent.verticalCenter
                            width: 22
                            height: 22
                            source: "image://theme/" + modelData.icon
                            sourceSize.width: 22
                            sourceSize.height: 22
                            smooth: true
                        }
                        Column {
                            x: 46
                            anchors.verticalCenter: parent.verticalCenter
                            width: row.nameWidth
                            spacing: 2
                            Text {
                                width: parent.width
                                text: modelData.name
                                color: root.colText
                                font.family: root.fontFamily
                                font.pixelSize: 14
                                font.weight: modelData.isDir ? Font.DemiBold : Font.Normal
                                elide: Text.ElideRight
                            }
                            Text {
                                visible: row.hasLocation
                                width: parent.width
                                text: modelData.location
                                color: root.colMuted
                                font.family: root.fontFamily
                                font.pixelSize: 11
                                elide: Text.ElideMiddle
                            }
                        }
                        Text {
                            anchors.right: modifiedCol.left
                            anchors.rightMargin: 16
                            anchors.verticalCenter: parent.verticalCenter
                            width: root.colSizeWidth
                            horizontalAlignment: Text.AlignRight
                            text: modelData.sizeText
                            color: root.colMuted
                            font.family: root.fontFamily
                            font.pixelSize: 12
                        }
                        Text {
                            id: modifiedCol
                            anchors.right: parent.right
                            anchors.rightMargin: 18
                            anchors.verticalCenter: parent.verticalCenter
                            width: root.colModifiedWidth
                            horizontalAlignment: Text.AlignRight
                            text: modelData.modifiedText
                            color: root.colMuted
                            font.family: root.fontFamily
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: rowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: function (mouse) {
                                fileList.forceActiveFocus();
                                fileList.currentIndex = index;
                                if (mouse.button === Qt.RightButton) {
                                    if (!row.selected) {
                                        root.selectEntry(modelData, false);
                                    }
                                    var p = rowMouse.mapToItem(appRoot, mouse.x, mouse.y);
                                    root.openContext(modelData, p.x, p.y);
                                } else {
                                    root.closeContext();
                                    root.selectEntry(modelData, (mouse.modifiers & Qt.ControlModifier) !== 0);
                                }
                            }
                            onDoubleClicked: function (mouse) {
                                if (mouse.button === Qt.LeftButton) {
                                    root.selectEntry(modelData, false);
                                    backend.openEntry(modelData.url, modelData.isDir);
                                }
                            }
                        }
                    }
                }

                // Empty state
                Item {
                    visible: root.entriesModel.length === 0 && !backend.loading
                    anchors.top: listHeader.bottom
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom

                    Image {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: Math.max(40, parent.height * 0.26)
                        width: 54
                        height: 54
                        source: backend.isSearch ? "qrc:/icons/search.png" : "image://theme/folder"
                        sourceSize.width: 54
                        sourceSize.height: 54
                        smooth: true
                        opacity: 0.85
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        anchors.topMargin: Math.max(40, parent.height * 0.26) + 70
                        text: backend.isSearch ? "No files match “" + backend.searchQuery + "”"
                                               : (backend.errorMessage.length > 0 ? "This location could not be opened"
                                                                                  : "This folder is empty")
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        anchors.topMargin: Math.max(40, parent.height * 0.26) + 98
                        width: Math.min(parent.width - 80, 460)
                        horizontalAlignment: Text.AlignHCenter
                        text: backend.isSearch ? "Search looks at file names in the folder and its subfolders. Try a shorter or different word."
                                               : (backend.isLocalFolder ? "Use “New folder” to create one, or open another location from the sidebar."
                                                                        : "")
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                        visible: text.length > 0 && backend.errorMessage.length === 0
                    }
                }
            }

            // Status bar
            Item {
                id: statusBar
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.leftMargin: 24
                anchors.rightMargin: 26
                height: 30

                Text {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width * 0.55
                    text: backend.loading ? "Loading…" : backend.statusMessage
                    color: root.colMuted
                    font.family: root.fontFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
                Text {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width * 0.42
                    horizontalAlignment: Text.AlignRight
                    text: {
                        var parts = [];
                        if (root.selectedCount > 0) {
                            parts.push(root.selectedCount === 1 ? "1 selected" : root.selectedCount + " selected");
                        }
                        if (backend.hasClipboard) {
                            parts.push(backend.clipboardCount + (backend.clipboardIsCut ? " cut" : " copied") + " — Ctrl+V to paste");
                        }
                        return parts.join("  ·  ");
                    }
                    color: root.colMuted
                    font.family: root.fontFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }
        }

        // ------------------------------------------------------- Context menu
        Item {
            id: contextOverlay
            visible: root.contextMode === "context" && root.contextEntry !== null
            anchors.fill: parent
            z: 200

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: root.closeContext()
            }

            Rectangle {
                id: contextMenu
                readonly property int menuWidth: 224
                readonly property int itemHeight: 33
                width: menuWidth
                height: contextColumn.height + 12
                x: Math.max(8, Math.min(root.contextX, appRoot.width - menuWidth - 8))
                y: Math.max(8, Math.min(root.contextY, appRoot.height - height - 8))
                radius: 12
                color: "#f5162c40"
                border.width: 1
                border.color: root.colBorder

                Column {
                    id: contextColumn
                    x: 6
                    y: 6
                    width: contextMenu.menuWidth - 12

                    MenuItem { label: root.contextEntry && root.contextEntry.isDir ? "Open folder" : (root.contextEntry && root.contextEntry.isArchive ? "Open in Archive Manager" : "Open with default app"); actionName: "open"; showsSeparator: true }
                    MenuItem { visible: root.contextEntry !== null && root.contextEntry.location.length > 0; label: "Open containing folder"; actionName: "containing" }
                    MenuItem { label: "Copy"; actionName: "copy" }
                    MenuItem { label: "Cut"; actionName: "cut" }
                    MenuItem { visible: root.selectedCount === 1 && !backend.isSearch; label: "Rename…"; actionName: "rename" }
                    MenuItem { label: "Move to Trash"; actionName: "trash" }
                    MenuItem { label: "Delete permanently…"; actionName: "delete"; danger: true; showsSeparator: true }
                    MenuItem { label: "Properties"; actionName: "properties" }
                }
            }
        }

        // ------------------------------------------------------------- Dialogs
        Item {
            id: dialogOverlay
            visible: root.dialogMode.length > 0
            anchors.fill: parent
            z: 300

            Rectangle {
                anchors.fill: parent
                color: "#a6051220"
                MouseArea {
                    anchors.fill: parent
                    onClicked: root.closeDialog()
                }
            }

            Rectangle {
                id: dialogCard
                anchors.centerIn: parent
                width: root.dialogMode === "properties" ? 560 : 440
                height: dialogContent.height + 36
                radius: 16
                color: "#12283e"
                border.width: 1
                border.color: "#4df4b942"
                focus: true

                Keys.onEscapePressed: root.closeDialog()
                Keys.onReturnPressed: {
                    if (root.dialogMode === "delete") {
                        root.confirmDialog();
                    } else if (root.dialogMode === "newFolder" || root.dialogMode === "rename") {
                        root.confirmDialog();
                    } else {
                        root.closeDialog();
                    }
                }

                Column {
                    id: dialogContent
                    x: 24
                    y: 22
                    width: parent.width - 48
                    spacing: 14

                    Text {
                        width: parent.width
                        text: {
                            if (root.dialogMode === "newFolder") return "New folder";
                            if (root.dialogMode === "rename") return "Rename";
                            if (root.dialogMode === "delete") return "Delete permanently?";
                            if (root.dialogMode === "properties") return "Properties";
                            return "";
                        }
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 19
                        font.weight: Font.Bold
                    }

                    // New folder / rename input
                    Rectangle {
                        visible: root.dialogMode === "newFolder" || root.dialogMode === "rename"
                        width: parent.width
                        height: 42
                        radius: 10
                        color: root.colField
                        border.width: 1
                        border.color: dialogField.activeFocus ? "#b3f4b942" : "#33ffffff"

                        TextInput {
                            id: dialogField
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            verticalAlignment: TextInput.AlignVCenter
                            color: root.colText
                            selectionColor: root.colTeal
                            selectedTextColor: "#ffffff"
                            font.family: root.fontFamily
                            font.pixelSize: 14
                            selectByMouse: true
                            clip: true
                            onTextChanged: root.dialogInput = text
                            onAccepted: root.confirmDialog()
                            Keys.onEscapePressed: function (event) {
                                root.closeDialog();
                                event.accepted = true;
                            }
                        }
                    }

                    Text {
                        visible: root.dialogMode === "newFolder" || root.dialogMode === "rename"
                        width: parent.width
                        text: root.dialogMode === "newFolder"
                              ? "Create a folder inside “" + backend.displayUrl + "”."
                              : "Enter a new name for “" + root.dialogTargetName.split("/").pop() + "”."
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        visible: root.dialogMode === "delete"
                        width: parent.width
                        text: "Permanently delete " + (root.selectedCount === 1 ? "the selected item" : root.selectedCount + " selected items") + "? This cannot be undone and does not use the Trash."
                        color: "#f2d7c9"
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        lineHeight: 1.3
                        wrapMode: Text.WordWrap
                    }

                    // Properties rows
                    Column {
                        visible: root.dialogMode === "properties"
                        width: parent.width
                        spacing: 0

                        Repeater {
                            model: root.dialogProperties.rows ? root.dialogProperties.rows : []
                            delegate: Item {
                                width: dialogContent.width
                                height: rowValue.wrapMode === Text.NoWrap ? 38 : Math.max(38, rowValue.implicitHeight + 16)
                                Text {
                                    x: 0
                                    y: rowValue.wrapMode === Text.NoWrap ? (parent.height - implicitHeight) / 2 : 8
                                    width: 134
                                    text: modelData.label
                                    color: root.colMuted
                                    font.family: root.fontFamily
                                    font.pixelSize: 13
                                }
                                Text {
                                    id: rowValue
                                    x: 140
                                    y: rowValue.wrapMode === Text.NoWrap ? (parent.height - implicitHeight) / 2 : 8
                                    width: parent.width - 140
                                    text: modelData.value
                                    color: root.colText
                                    font.family: root.fontFamily
                                    font.pixelSize: 13
                                    wrapMode: modelData.value.length > 46 ? Text.WrapAnywhere : Text.NoWrap
                                    elide: modelData.value.length > 46 ? Text.ElideNone : Text.ElideMiddle
                                }
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    height: 1
                                    color: "#12ffffff"
                                }
                            }
                        }
                    }

                    Row {
                        width: parent.width
                        spacing: 10
                        layoutDirection: Qt.RightToLeft

                        // Primary / close button
                        Rectangle {
                            width: root.dialogMode === "properties" ? 96 : 112
                            height: 38
                            radius: 10
                            color: primaryMouse.containsMouse ? (root.dialogMode === "delete" ? "#f08b70" : "#ffd166") : (root.dialogMode === "delete" ? root.colCoral : root.colGold)
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Text {
                                anchors.centerIn: parent
                                text: {
                                    if (root.dialogMode === "newFolder") return "Create";
                                    if (root.dialogMode === "rename") return "Rename";
                                    if (root.dialogMode === "delete") return "Delete";
                                    return "Close";
                                }
                                color: "#14202d"
                                font.family: root.fontFamily
                                font.pixelSize: 13
                                font.weight: Font.Bold
                            }
                            MouseArea {
                                id: primaryMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.confirmDialog()
                            }
                        }

                        // Cancel (not needed for properties)
                        Rectangle {
                            visible: root.dialogMode !== "properties"
                            width: 96
                            height: 38
                            radius: 10
                            color: cancelMouse.containsMouse ? root.colCardHover : "transparent"
                            border.width: 1
                            border.color: root.colBorder
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Text {
                                anchors.centerIn: parent
                                text: "Cancel"
                                color: root.colText
                                font.family: root.fontFamily
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                id: cancelMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.closeDialog()
                            }
                        }
                    }
                }
            }
        }
    }
}
