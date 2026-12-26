import QtQuick
import QtQuick.Window

Window {
    id: root
    width: 1180
    height: 840
    minimumWidth: 980
    minimumHeight: 640
    visible: !initialFullscreen
    title: "Mzansi Settings"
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

    readonly property var emptyPage: ({
        id: "", group: "", title: "", subtitle: "", icon: "mzansi", kind: "modules",
        overview: "", notice: "", keywords: "", modules: []
    })
    readonly property real sidebarWidth: 272
    readonly property real topBarHeight: 66

    property var pages: backend.pages
    property var groups: backend.groups
    property string query: ""
    property string currentPageId: initialPage.length > 0 ? initialPage : "display"

    property var currentPage: {
        for (var i = 0; i < pages.length; ++i) {
            if (pages[i].id === currentPageId) {
                return pages[i];
            }
        }
        return pages.length > 0 ? pages[0] : emptyPage;
    }

    readonly property bool searching: query.trim().length > 0

    // ----------------------------------------------------------- Sidebar ---
    function buildSidebar() {
        var items = [];
        for (var g = 0; g < groups.length; ++g) {
            var group = groups[g];
            items.push({ kind: "group", id: group.id, title: group.title });
            for (var p = 0; p < pages.length; ++p) {
                if (pages[p].group !== group.id) {
                    continue;
                }
                items.push({ kind: "page", id: pages[p].id, title: pages[p].title, icon: pages[p].icon });
            }
        }
        return items;
    }
    property var sidebarModel: buildSidebar()

    // ------------------------------------------------------------ Search ---
    function computeSearch(needle) {
        var result = { pages: [], modules: [] };
        var q = needle.trim().toLowerCase();
        if (q.length === 0) {
            return result;
        }
        var terms = q.split(/\s+/);
        function matches(haystack) {
            for (var t = 0; t < terms.length; ++t) {
                if (haystack.indexOf(terms[t]) === -1) {
                    return false;
                }
            }
            return true;
        }
        for (var i = 0; i < pages.length; ++i) {
            var p = pages[i];
            var pageText = [p.title, p.subtitle, p.keywords, p.overview, p.notice].join(" ").toLowerCase();
            if (matches(pageText)) {
                result.pages.push({ id: p.id, title: p.title, subtitle: p.subtitle, icon: p.icon });
            }
            for (var j = 0; j < (p.modules ? p.modules.length : 0); ++j) {
                var m = p.modules[j];
                var moduleText = [m.title, m.description, m.keywords, p.title].join(" ").toLowerCase();
                if (matches(moduleText)) {
                    result.modules.push({
                        id: m.id, title: m.title, description: m.description, available: m.available,
                        pageId: p.id, pageTitle: p.title, pageIcon: p.icon
                    });
                }
            }
        }
        return result;
    }
    property var searchResults: computeSearch(query)

    property var searchList: {
        var result = [];
        var s = searchResults;
        if (s.pages.length > 0) {
            result.push({ kind: "heading", title: s.pages.length === 1 ? "PAGE" : "PAGES" });
            for (var i = 0; i < s.pages.length; ++i) {
                result.push({ kind: "page", id: s.pages[i].id, title: s.pages[i].title,
                              subtitle: s.pages[i].subtitle, icon: s.pages[i].icon });
            }
        }
        if (s.modules.length > 0) {
            result.push({ kind: "heading", title: s.modules.length === 1 ? "SETTINGS MODULE" : "SETTINGS MODULES" });
            for (var j = 0; j < s.modules.length; ++j) {
                var m = s.modules[j];
                result.push({
                    kind: "module", id: m.id, title: m.title, subtitle: m.description,
                    context: "in " + m.pageTitle, icon: m.pageIcon, available: m.available
                });
            }
        }
        return result;
    }
    readonly property int resultCount: searchResults.pages.length + searchResults.modules.length

    // ------------------------------------------------------------ Accents --
    function pageAccent(pageId) {
        switch (pageId) {
        case "display": return "#3b82c4";
        case "sound": return "#1b998b";
        case "network": return "#1b998b";
        case "bluetooth": return "#3b82c4";
        case "keyboard": return "#f4b942";
        case "mouse": return "#f4b942";
        case "printers": return "#9fb3c8";
        case "users": return "#3b82c4";
        case "power": return "#f4b942";
        case "region": return "#e07a5f";
        case "appearance": return "#e07a5f";
        case "notifications": return "#f4b942";
        case "accessibility": return "#1b998b";
        case "apps": return "#1b998b";
        case "privacy": return "#1b998b";
        case "about": return "#f4b942";
        default: return "#1b998b";
        }
    }
    function countAvailable(modules) {
        var n = 0;
        for (var i = 0; i < modules.length; ++i) {
            if (modules[i].available) {
                ++n;
            }
        }
        return n;
    }
    readonly property int currentAvailable: countAvailable(currentPage.modules)
    readonly property int currentTotal: currentPage.modules.length

    // ------------------------------------------------------------ Actions --
    function selectPage(id) {
        currentPageId = id;
        query = "";
        searchInput.text = "";
        contentFlick.contentY = 0;
        contentFlick.contentX = 0;
    }
    function openModule(id) {
        backend.openModule(id);
    }

    Connections {
        target: backend
        function onErrorMessageChanged() {
            if (backend.errorMessage.length > 0) {
                errorToastTimer.restart();
            }
        }
    }
    Timer {
        id: errorToastTimer
        interval: 6000
        onTriggered: backend.clearError()
    }
    Shortcut {
        sequence: "Ctrl+F"
        onActivated: {
            searchInput.forceActiveFocus();
            searchInput.selectAll();
        }
    }

    // --------------------------------------------------------- Background --
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#0c2134" }
            GradientStop { position: 0.55; color: "#091b2c" }
            GradientStop { position: 1.0; color: "#06131f" }
        }
    }

    // ------------------------------------------------------------- Top bar --
    Rectangle {
        id: topBar
        x: 0
        y: 0
        width: parent.width
        height: root.topBarHeight
        color: root.colTopBar

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: "#1fffffff"
        }

        Image {
            x: 24
            anchors.verticalCenter: parent.verticalCenter
            width: 32
            height: 32
            source: "qrc:/icons/mzansi.png"
            sourceSize.width: 32
            sourceSize.height: 32
            smooth: true
        }
        Text {
            x: 66
            anchors.verticalCenter: parent.verticalCenter
            text: "Mzansi Settings"
            color: root.colText
            font.family: root.fontFamily
            font.pixelSize: 19
            font.weight: Font.Bold
        }

        Text {
            id: userChip
            anchors.right: parent.right
            anchors.rightMargin: 24
            anchors.verticalCenter: parent.verticalCenter
            text: backend.headerText
            color: root.colMuted
            font.family: root.fontFamily
            font.pixelSize: 13
        }

        Rectangle {
            id: searchBar
            anchors.right: userChip.left
            anchors.rightMargin: 24
            anchors.verticalCenter: parent.verticalCenter
            width: 380
            height: 40
            radius: 12
            color: "#0f2538"
            border.width: 1
            border.color: searchInput.activeFocus ? "#b3f4b942" : "#33ffffff"
            Behavior on border.color { ColorAnimation { duration: 100 } }

            Image {
                x: 13
                anchors.verticalCenter: parent.verticalCenter
                width: 17
                height: 17
                source: "qrc:/icons/search.png"
                sourceSize.width: 17
                sourceSize.height: 17
                smooth: true
                opacity: 0.9
            }

            TextInput {
                id: searchInput
                x: 40
                height: parent.height
                width: parent.width - 40 - 38
                text: initialQuery
                verticalAlignment: TextInput.AlignVCenter
                color: root.colText
                selectionColor: root.colTeal
                selectedTextColor: "#ffffff"
                font.family: root.fontFamily
                font.pixelSize: 15
                selectByMouse: true
                clip: true
                Accessible.role: Accessible.EditableText
                Accessible.name: "Search settings"
                onTextChanged: root.query = text
                Keys.onEscapePressed: function (event) {
                    if (text.length > 0) {
                        text = "";
                    } else {
                        focus = false;
                    }
                    event.accepted = true;
                }
                Keys.onReturnPressed: function (event) {
                    if (root.searching && root.searchResults.pages.length > 0) {
                        root.selectPage(root.searchResults.pages[0].id);
                    } else if (root.searching && root.searchResults.modules.length > 0) {
                        backend.openModule(root.searchResults.modules[0].id);
                    }
                    event.accepted = true;
                }
                Keys.onEnterPressed: function (event) {
                    if (root.searching && root.searchResults.pages.length > 0) {
                        root.selectPage(root.searchResults.pages[0].id);
                    } else if (root.searching && root.searchResults.modules.length > 0) {
                        backend.openModule(root.searchResults.modules[0].id);
                    }
                    event.accepted = true;
                }
            }
            Text {
                anchors.left: searchInput.left
                anchors.verticalCenter: parent.verticalCenter
                visible: searchInput.text.length === 0
                text: "Search settings..."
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

    // ------------------------------------------------------------- Sidebar --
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

        Flickable {
            id: sidebarFlick
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: sidebarFooter.top
            clip: true
            contentWidth: width
            contentHeight: sideColumn.height + 24
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: sideColumn
                x: 12
                y: 6
                width: sidebarFlick.width - 24
                spacing: 0

                Repeater {
                    model: root.sidebarModel
                    delegate: Item {
                        id: sidebarEntry
                        width: sideColumn.width
                        height: modelData.kind === "group" ? 26 : 37
                        readonly property bool isPage: modelData.kind === "page"
                        readonly property bool selected: isPage && root.currentPageId === modelData.id && !root.searching

                        Text {
                            visible: !sidebarEntry.isPage
                            x: 12
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 3
                            text: modelData.title.toUpperCase()
                            color: root.colMuted
                            font.family: root.fontFamily
                            font.pixelSize: 11
                            font.letterSpacing: 1.3
                            font.weight: Font.DemiBold
                        }

                        Rectangle {
                            id: navButton
                            visible: sidebarEntry.isPage
                            anchors.fill: parent
                            anchors.topMargin: 1
                            anchors.bottomMargin: 1
                            radius: 10
                            color: sidebarEntry.selected ? "#26f4b942" : (navMouse.containsMouse ? "#14ffffff" : "transparent")
                            border.width: activeFocus && !sidebarEntry.selected ? 1 : 0
                            border.color: "#80f4b942"
                            activeFocusOnTab: sidebarEntry.isPage
                            Accessible.role: Accessible.PageTab
                            Accessible.name: sidebarEntry.isPage ? modelData.title : ""
                            Accessible.selected: sidebarEntry.selected
                            Behavior on color { ColorAnimation { duration: 90 } }

                            Rectangle {
                                x: 0
                                y: 8
                                width: 3
                                height: 19
                                radius: 2
                                color: root.colGold
                                visible: sidebarEntry.selected
                            }
                            Image {
                                x: 16
                                anchors.verticalCenter: parent.verticalCenter
                                width: 20
                                height: 20
                                source: sidebarEntry.isPage ? "qrc:/icons/" + modelData.icon + ".png" : ""
                                sourceSize.width: 20
                                sourceSize.height: 20
                                smooth: true
                            }
                            Text {
                                x: 46
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 46 - 10
                                text: sidebarEntry.isPage ? modelData.title : ""
                                color: sidebarEntry.selected ? root.colGold : root.colText
                                font.family: root.fontFamily
                                font.pixelSize: 13
                                font.weight: sidebarEntry.selected ? Font.DemiBold : Font.Medium
                                elide: Text.ElideRight
                            }
                            MouseArea {
                                id: navMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.selectPage(modelData.id)
                            }
                            Keys.onReturnPressed: root.selectPage(modelData.id)
                            Keys.onEnterPressed: root.selectPage(modelData.id)
                            Keys.onSpacePressed: root.selectPage(modelData.id)
                        }
                    }
                }
            }
        }

        Rectangle {
            id: sidebarFooter
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 46
            color: "#6606131f"
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: "#14ffffff"
            }
            Row {
                anchors.left: parent.left
                anchors.leftMargin: 24
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Rectangle {
                    width: 8
                    height: 8
                    radius: 4
                    anchors.verticalCenter: parent.verticalCenter
                    color: backend.availableModuleCount === backend.totalModuleCount && backend.totalModuleCount > 0
                           ? root.colTeal : root.colGold
                }
                Text {
                    text: "KDE modules available: " + backend.availableModuleCount + " of " + backend.totalModuleCount
                    color: root.colMuted
                    font.family: root.fontFamily
                    font.pixelSize: 12
                }
            }
        }
    }

    // -------------------------------------------------------- Search results
    Item {
        id: searchView
        x: root.sidebarWidth
        y: root.topBarHeight
        width: root.width - root.sidebarWidth
        height: root.height - root.topBarHeight
        visible: root.searching

        Text {
            id: searchTitle
            x: 36
            y: 28
            text: "Search results"
            color: root.colText
            font.family: root.fontFamily
            font.pixelSize: 26
            font.weight: Font.Bold
        }
        Text {
            x: 36
            y: 66
            width: parent.width - 72
            text: root.resultCount === 0 ? "No matches"
                  : (root.resultCount === 1 ? "1 result for “" : root.resultCount + " results for “")
                    + root.query.trim() + "”"
            color: root.colMuted
            font.family: root.fontFamily
            font.pixelSize: 14
            elide: Text.ElideRight
        }

        Flickable {
            id: searchFlick
            anchors.top: parent.top
            anchors.topMargin: 100
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            clip: true
            contentWidth: width
            contentHeight: searchColumn.height + 40
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: searchColumn
                x: 36
                y: 0
                width: searchFlick.width - 72
                spacing: 8

                Rectangle {
                    visible: root.resultCount === 0
                    width: parent.width
                    height: 150
                    radius: 16
                    color: root.colCard
                    border.width: 1
                    border.color: root.colBorder
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 36
                        text: "No settings match “" + root.query.trim() + "”"
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 17
                        font.weight: Font.DemiBold
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 74
                        width: parent.width - 60
                        horizontalAlignment: Text.AlignHCenter
                        text: "Try a different word, or browse the categories in the sidebar such as Display, Network, Sound, Appearance or Privacy."
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                }

                Repeater {
                    model: root.searching ? root.searchList : []
                    delegate: Item {
                        width: searchColumn.width
                        height: modelData.kind === "heading" ? 34 : (modelData.kind === "page" ? 68 : 84)

                        Text {
                            visible: modelData.kind === "heading"
                            anchors.left: parent.left
                            anchors.leftMargin: 4
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 6
                            text: modelData.kind === "heading" ? modelData.title : ""
                            color: root.colGold
                            font.family: root.fontFamily
                            font.pixelSize: 11
                            font.letterSpacing: 1.3
                            font.weight: Font.DemiBold
                        }

                        Rectangle {
                            visible: modelData.kind !== "heading"
                            anchors.fill: parent
                            anchors.topMargin: 3
                            anchors.bottomMargin: 3
                            radius: 12
                            color: hitMouse.containsMouse ? root.colCardHover : root.colCard
                            border.width: 1
                            border.color: hitMouse.containsMouse ? "#66f4b942" : root.colBorder
                            opacity: modelData.kind === "module" && !modelData.available ? 0.7 : 1.0
                            Behavior on color { ColorAnimation { duration: 90 } }

                            Image {
                                x: 18
                                anchors.verticalCenter: parent.verticalCenter
                                width: 24
                                height: 24
                                source: modelData.kind !== "heading" ? "qrc:/icons/" + modelData.icon + ".png" : ""
                                sourceSize.width: 24
                                sourceSize.height: 24
                                smooth: true
                            }
                            Column {
                                x: 56
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 56 - 130
                                spacing: 3
                                Text {
                                    width: parent.width
                                    text: modelData.kind !== "heading" ? modelData.title : ""
                                    color: root.colText
                                    font.family: root.fontFamily
                                    font.pixelSize: 15
                                    font.weight: Font.DemiBold
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    text: modelData.kind !== "heading"
                                          ? (modelData.kind === "module" ? modelData.context + "  ·  " + modelData.subtitle : modelData.subtitle)
                                          : ""
                                    color: root.colMuted
                                    font.family: root.fontFamily
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                }
                            }
                            Text {
                                anchors.right: parent.right
                                anchors.rightMargin: 20
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.kind === "module" && !modelData.available ? "Not installed" : "Open  ›"
                                color: modelData.kind === "module" && !modelData.available ? root.colGold : root.colMuted
                                font.family: root.fontFamily
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                id: hitMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (modelData.kind === "page") {
                                        root.selectPage(modelData.id);
                                    } else if (modelData.kind === "module") {
                                        root.openModule(modelData.id);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // --------------------------------------------------------------- Page --
    Item {
        id: pageView
        x: root.sidebarWidth
        y: root.topBarHeight
        width: root.width - root.sidebarWidth
        height: root.height - root.topBarHeight
        visible: !root.searching

        readonly property color accent: root.pageAccent(root.currentPage.id)

        Flickable {
            id: contentFlick
            anchors.fill: parent
            clip: true
            contentWidth: width
            contentHeight: pageColumn.height + 56
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: pageColumn
                x: 36
                y: 28
                width: contentFlick.width - 72
                spacing: 18

                // ---- Page header ----
                Item {
                    width: parent.width
                    height: 78

                    Rectangle {
                        x: 0
                        y: 4
                        width: 68
                        height: 68
                        radius: 18
                        color: "#14293f"
                        border.width: 1
                        border.color: Qt.rgba(pageView.accent.r, pageView.accent.g, pageView.accent.b, 0.55)
                        Image {
                            anchors.centerIn: parent
                            width: 40
                            height: 40
                            source: "qrc:/icons/" + root.currentPage.icon + ".png"
                            sourceSize.width: 40
                            sourceSize.height: 40
                            smooth: true
                        }
                    }
                    Text {
                        x: 88
                        y: 2
                        width: parent.width - 88 - 220
                        text: root.currentPage.title
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 30
                        font.weight: Font.Bold
                        elide: Text.ElideRight
                    }
                    Text {
                        x: 90
                        y: 46
                        width: parent.width - 90 - 220
                        text: root.currentPage.subtitle
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 14
                        elide: Text.ElideRight
                    }

                    Rectangle {
                        id: kdeButton
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: 196
                        height: 38
                        radius: 10
                        color: kdeMouse.containsMouse ? root.colCardHover : root.colCard
                        border.width: 1
                        border.color: root.colBorder
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: "Open KDE System Settings"
                        Behavior on color { ColorAnimation { duration: 90 } }
                        Text {
                            anchors.centerIn: parent
                            text: "KDE System Settings  ↗"
                            color: root.colText
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: kdeMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: backend.openSystemSettings()
                        }
                        Keys.onReturnPressed: backend.openSystemSettings()
                        Keys.onEnterPressed: backend.openSystemSettings()
                    }
                }

                // ---- Overview card ----
                Rectangle {
                    width: parent.width
                    height: overviewText.implicitHeight + 40
                    radius: 14
                    color: root.colCard
                    border.width: 1
                    border.color: root.colBorder

                    Rectangle {
                        x: 0
                        y: 14
                        width: 4
                        height: parent.height - 28
                        radius: 2
                        color: pageView.accent
                    }
                    Text {
                        id: overviewText
                        x: 24
                        y: 20
                        width: parent.width - 48
                        text: root.currentPage.overview
                        color: "#dbe6f0"
                        font.family: root.fontFamily
                        font.pixelSize: 14
                        lineHeight: 1.35
                        wrapMode: Text.WordWrap
                    }
                }

                // ---- Honest preview notice (privacy skeleton) ----
                Rectangle {
                    visible: root.currentPage.notice.length > 0
                    width: parent.width
                    height: noticeRow.height + 32
                    radius: 14
                    color: "#1af4b942"
                    border.width: 1
                    border.color: "#66f4b942"
                    Row {
                        id: noticeRow
                        x: 20
                        y: 16
                        width: parent.width - 40
                        spacing: 12
                        Rectangle {
                            width: 74
                            height: 22
                            radius: 11
                            color: "#33f4b942"
                            anchors.top: parent.top
                            anchors.topMargin: 1
                            Text {
                                anchors.centerIn: parent
                                text: "PREVIEW"
                                color: root.colGold
                                font.family: root.fontFamily
                                font.pixelSize: 10
                                font.letterSpacing: 1.0
                                font.weight: Font.Bold
                            }
                        }
                        Text {
                            width: parent.width - 74 - 12
                            text: root.currentPage.notice
                            color: "#f2e3bf"
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            lineHeight: 1.3
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                // ---- About Mzansi OS ----
                Rectangle {
                    visible: root.currentPage.kind === "about"
                    width: parent.width
                    height: 164
                    radius: 16
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: "#183651" }
                        GradientStop { position: 1.0; color: "#0c2237" }
                    }
                    border.width: 1
                    border.color: "#33f4b942"

                    Image {
                        x: 30
                        anchors.verticalCenter: parent.verticalCenter
                        width: 84
                        height: 84
                        source: "qrc:/icons/mzansi.png"
                        sourceSize.width: 84
                        sourceSize.height: 84
                        smooth: true
                    }
                    Text {
                        x: 138
                        y: 34
                        text: "Mzansi OS"
                        color: root.colText
                        font.family: root.fontFamily
                        font.pixelSize: 36
                        font.weight: Font.Bold
                    }
                    Text {
                        x: 141
                        y: 86
                        text: "OUR OS. OUR WAY."
                        color: root.colGold
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        font.letterSpacing: 2.2
                        font.weight: Font.DemiBold
                    }
                    Text {
                        x: 141
                        y: 112
                        width: parent.width - 141 - 30
                        text: "Built on Ubuntu 26.04 LTS, KDE Plasma and a Rust system engine."
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    visible: root.currentPage.kind === "about"
                    width: parent.width
                    height: aboutColumn.height + 8
                    radius: 14
                    color: root.colCard
                    border.width: 1
                    border.color: root.colBorder

                    Column {
                        id: aboutColumn
                        x: 24
                        y: 4
                        width: parent.width - 48
                        Repeater {
                            model: backend.aboutRows
                            delegate: Item {
                                width: aboutColumn.width
                                height: 46
                                Text {
                                    x: 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 170
                                    text: modelData.label
                                    color: root.colMuted
                                    font.family: root.fontFamily
                                    font.pixelSize: 13
                                }
                                Text {
                                    x: 176
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 176
                                    text: modelData.value
                                    color: root.colText
                                    font.family: root.fontFamily
                                    font.pixelSize: 14
                                    font.weight: Font.Medium
                                    elide: Text.ElideRight
                                }
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    height: 1
                                    color: "#14ffffff"
                                    visible: index < backend.aboutRows.length - 1
                                }
                            }
                        }
                    }
                }

                Item {
                    visible: root.currentPage.kind === "about"
                    width: parent.width
                    height: 44

                    Rectangle {
                        id: privacyLink
                        width: 224
                        height: 40
                        radius: 10
                        color: privacyLinkMouse.containsMouse ? root.colCardHover : root.colCard
                        border.width: 1
                        border.color: root.colBorder
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: "Review privacy settings"
                        Behavior on color { ColorAnimation { duration: 90 } }
                        Text {
                            anchors.centerIn: parent
                            text: "Review privacy settings  →"
                            color: root.colText
                            font.family: root.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: privacyLinkMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.selectPage("privacy")
                        }
                        Keys.onReturnPressed: root.selectPage("privacy")
                        Keys.onEnterPressed: root.selectPage("privacy")
                    }
                    Text {
                        anchors.left: privacyLink.right
                        anchors.leftMargin: 16
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - privacyLink.width - 16
                        text: "Development preview 0.1.0 — live image only. Installer and services arrive later."
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                }

                // ---- Module section ----
                Item {
                    visible: root.currentPage.kind !== "about" && root.currentTotal > 0
                    width: parent.width
                    height: 24
                    Text {
                        x: 4
                        anchors.verticalCenter: parent.verticalCenter
                        text: "SETTINGS IN THIS SECTION"
                        color: root.colGold
                        font.family: root.fontFamily
                        font.pixelSize: 11
                        font.letterSpacing: 1.3
                        font.weight: Font.DemiBold
                    }
                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 4
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.currentAvailable + " of " + root.currentTotal + " available on this system"
                        color: root.colMuted
                        font.family: root.fontFamily
                        font.pixelSize: 12
                    }
                }

                Flow {
                    id: moduleFlow
                    visible: root.currentPage.kind !== "about" && root.currentTotal > 0
                    width: parent.width
                    spacing: 14

                    Repeater {
                        model: root.currentPage.modules
                        delegate: Rectangle {
                            id: moduleCard
                            readonly property bool available: modelData.available
                            width: (moduleFlow.width - moduleFlow.spacing) / 2
                            height: 124
                            radius: 14
                            color: available ? (cardMouse.containsMouse ? root.colCardHover : root.colCard) : "#0affffff"
                            border.width: 1
                            border.color: available && (cardMouse.containsMouse || activeFocus) ? "#66f4b942" : root.colBorder
                            opacity: available ? 1.0 : 0.78
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.title + (available ? "" : " (not installed)")
                            Accessible.description: modelData.description
                            Behavior on color { ColorAnimation { duration: 90 } }

                            Rectangle {
                                x: 20
                                y: 23
                                width: 10
                                height: 10
                                radius: 5
                                color: moduleCard.available ? pageView.accent : "#5c6f80"
                            }
                            Text {
                                x: 40
                                y: 14
                                width: parent.width - 40 - (moduleCard.available ? 70 : 112)
                                text: modelData.title
                                color: moduleCard.available ? root.colText : root.colMuted
                                font.family: root.fontFamily
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            Text {
                                visible: moduleCard.available
                                anchors.right: parent.right
                                anchors.rightMargin: 18
                                y: 17
                                text: "Open  ›"
                                color: cardMouse.containsMouse ? root.colGold : root.colMuted
                                font.family: root.fontFamily
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }
                            Rectangle {
                                visible: !moduleCard.available
                                anchors.right: parent.right
                                anchors.rightMargin: 14
                                y: 13
                                width: 86
                                height: 22
                                radius: 11
                                color: "#26f4b942"
                                Text {
                                    anchors.centerIn: parent
                                    text: "Not installed"
                                    color: root.colGold
                                    font.family: root.fontFamily
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                }
                            }
                            Text {
                                x: 20
                                y: 46
                                width: parent.width - 40
                                height: 68
                                text: modelData.description
                                color: root.colMuted
                                font.family: root.fontFamily
                                font.pixelSize: 13
                                lineHeight: 1.25
                                wrapMode: Text.WordWrap
                                elide: Text.ElideRight
                                maximumLineCount: 3
                            }
                            MouseArea {
                                id: cardMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.openModule(modelData.id)
                            }
                            Keys.onReturnPressed: root.openModule(modelData.id)
                            Keys.onEnterPressed: root.openModule(modelData.id)
                        }
                    }
                }
            }
        }
    }

    // --------------------------------------------------------------- Toast --
    Rectangle {
        id: errorToast
        visible: backend.errorMessage.length > 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 26
        z: 100
        width: Math.min(parent.width - 80, errorText.implicitWidth + 56)
        height: 46
        radius: 13
        color: "#f5182c40"
        border.width: 1
        border.color: "#b3e07a5f"
        opacity: visible ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 120 } }

        Text {
            id: errorText
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.parent.width - 140)
            text: backend.errorMessage
            color: root.colText
            font.family: root.fontFamily
            font.pixelSize: 13
            elide: Text.ElideRight
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: backend.clearError()
        }
    }
}
