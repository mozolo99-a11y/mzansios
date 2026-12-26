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

    Image {
        anchors.fill: parent
        source: "file:///usr/share/backgrounds/mzansi/mzansi-default.png"
        fillMode: Image.PreserveAspectCrop
        asynchronous: false
    }
    Rectangle {
        anchors.fill: parent
        color: "#77071521"
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#33071521" }
            GradientStop { position: 1.0; color: "#cc071521" }
        }
    }
    Column {
        anchors.centerIn: parent
        width: Math.min(parent.width * 0.78, 560)
        spacing: 16
        opacity: 1.0
        id: textBlock
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(parent.width, 440)
            height: width * 0.58
            source: "file:///usr/share/mzansi/branding/mzansi-lockup.png"
            fillMode: Image.PreserveAspectFit
            smooth: true
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: "Installing an operating system built for South Africans and everyone who wants a fast, private, local-first desktop."
            color: "#f4f1de"
            font.pixelSize: 15
            lineHeight: 1.3
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: "Your desktop, applications and files stay under your control.\nNo telemetry by default. No antivirus claim. No locked-in store."
            color: "#c7d2df"
            font.pixelSize: 12
            lineHeight: 1.35
        }
    }
    NumberAnimation on opacity { id: fade; from: 0.0; to: 1.0; duration: 600; easing.type: Easing.OutCubic }
}
