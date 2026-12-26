import QtQuick
import QtQuick.Layouts

import org.kde.plasma.plasmoid
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.kirigami as Kirigami

PlasmoidItem {
    id: root

    preferredRepresentation: fullRepresentation
    toolTipMainText: i18n("Mzansi Start")
    toolTipSubText: i18n("Open the Mzansi OS application menu")

    // The executable data engine launches the fixed command "mzansi-start"
    // without a shell. Clicking the button while the menu is open sends a
    // toggle signal through mzansi-start's single-instance socket.
    Plasma5Support.DataSource {
        id: launcher
        engine: "executable"
        connectedSources: []
        onNewData: function (sourceName, data) {
            disconnectSource(sourceName);
        }
    }

    fullRepresentation: Item {
        implicitWidth: 46
        implicitHeight: 38
        Layout.minimumWidth: 46
        Layout.minimumHeight: 38

        Rectangle {
            id: button
            anchors.fill: parent
            anchors.margins: 3
            radius: 8
            color: pointer.containsMouse || pointer.pressed ? "#332e86a8" : "transparent"
            border.width: pointer.containsMouse ? 1 : 0
            border.color: "#80f4b942"

            Behavior on color {
                ColorAnimation { duration: 90 }
            }

            Kirigami.Icon {
                anchors.centerIn: parent
                source: "mzansi-logo"
                width: 30
                height: 30
                smooth: true
            }

            MouseArea {
                id: pointer
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton
                cursorShape: Qt.PointingHandCursor
                onClicked: launcher.connectSource("mzansi-start")
            }
        }
    }
}
