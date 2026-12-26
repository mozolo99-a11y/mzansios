import QtQuick
import QtQuick.Window

Rectangle {
    id: slide
    width: parent ? parent.width : 640
    height: parent ? parent.height : 400
    color: "#081827"

    property int apiVersion: 2
    function onActivate() { fade.restart() }
    function onLeave() { }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#0b2238" }
            GradientStop { position: 0.55; color: "#081827" }
            GradientStop { position: 1.0; color: "#06131f" }
        }
    }
    Rectangle {
        anchors.left: parent.left; anchors.top: parent.top; anchors.margins: 34
        width: 8; height: 64; radius: 4; color: "#f4b942"
    }
    Column {
        anchors.left: parent.left; anchors.leftMargin: 60; anchors.right: parent.right; anchors.rightMargin: 40
        anchors.verticalCenter: parent.verticalCenter
        spacing: 14
        opacity: 1.0
        id: textBlock
        Text {
            text: "Mzansi OS"
            color: "#f4f1de"
            font.pixelSize: 42
            font.bold: true
        }
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            text: "Installing an operating system built for South Africans and everyone who wants a fast, private, local-first desktop."
            color: "#9fb3c8"
            font.pixelSize: 16
            lineHeight: 1.3
        }
        Rectangle { width: 92; height: 3; radius: 2; color: "#1b998b"; anchors.topMargin: 8 }
        Text {
            text: "Your desktop, applications and files stay under your control.\nNo telemetry by default. No antivirus claim. No locked-in store."
            color: "#9fb3c8"
            font.pixelSize: 13
            lineHeight: 1.35
        }
    }
    NumberAnimation on opacity { id: fade; from: 0.0; to: 1.0; duration: 600; easing.type: Easing.OutCubic }
}
