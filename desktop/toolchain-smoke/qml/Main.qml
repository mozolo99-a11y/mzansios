import QtQuick

Item {
    id: root
    objectName: "smokeRoot"
    width: 420
    height: 120

    property string coreVersion: bridge.coreVersion
    property string engineName: bridge.engineName
    property string kf6RoundTrip: bridge.kf6RoundTrip

    Text {
        objectName: "statusText"
        anchors.centerIn: parent
        text: "Mzansi OS toolchain smoke: " + root.engineName + " / " + root.coreVersion
    }
}
