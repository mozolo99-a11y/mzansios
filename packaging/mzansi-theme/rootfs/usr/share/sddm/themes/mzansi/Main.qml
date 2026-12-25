import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Window 2.15

Rectangle {
    id: root
    width: Screen.width > 0 ? Screen.width : 1280
    height: Screen.height > 0 ? Screen.height : 800
    color: "#071521"

    property string clockText: Qt.formatDateTime(new Date(), "hh:mm")
    property string dateText: Qt.formatDateTime(new Date(), "dddd, d MMMM yyyy")
    property string messageText: ""

    Image {
        anchors.fill: parent
        source: "file:///usr/share/backgrounds/mzansi/mzansi-dev.svg"
        fillMode: Image.PreserveAspectCrop
        asynchronous: false
    }

    Rectangle {
        anchors.fill: parent
        color: "#44071521"
    }

    Timer {
        interval: 1000
        repeat: true
        running: true
        onTriggered: {
            root.clockText = Qt.formatDateTime(new Date(), "hh:mm")
            root.dateText = Qt.formatDateTime(new Date(), "dddd, d MMMM yyyy")
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        spacing: 12

        Text {
            text: root.clockText
            color: "#f4f1de"
            font.pixelSize: Math.max(54, Math.round(root.height * 0.075))
            font.weight: Font.DemiBold
            Layout.alignment: Qt.AlignHCenter
        }
        Text {
            text: root.dateText
            color: "#c7d2df"
            font.pixelSize: 18
            Layout.alignment: Qt.AlignHCenter
        }

        Rectangle {
            Layout.preferredWidth: 360
            Layout.preferredHeight: 236
            Layout.topMargin: 18
            radius: 18
            color: "#cc0b1f33"
            border.color: "#44f4f1de"
            border.width: 1

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 22
                spacing: 12

                Text {
                    text: "Mzansi OS"
                    color: "#f4f1de"
                    font.pixelSize: 28
                    font.weight: Font.Bold
                    Layout.alignment: Qt.AlignHCenter
                }
                Text {
                    text: "Our OS. Our Way."
                    color: "#f4b942"
                    font.pixelSize: 14
                    Layout.alignment: Qt.AlignHCenter
                }

                TextField {
                    id: userField
                    Layout.fillWidth: true
                    placeholderText: qsTr("Username")
                    text: userModel.lastUser !== "" ? userModel.lastUser : "mzansi"
                    selectByMouse: true
                    onAccepted: passwordField.forceActiveFocus()
                }
                TextField {
                    id: passwordField
                    Layout.fillWidth: true
                    placeholderText: qsTr("Password")
                    echoMode: TextInput.Password
                    selectByMouse: true
                    onAccepted: sddm.login(userField.text, passwordField.text, sessionModel.lastIndex)
                }
                Button {
                    Layout.fillWidth: true
                    text: qsTr("Sign In")
                    onClicked: sddm.login(userField.text, passwordField.text, sessionModel.lastIndex)
                }
                Text {
                    text: root.messageText
                    color: "#ffb4a2"
                    font.pixelSize: 13
                    Layout.alignment: Qt.AlignHCenter
                }
            }
        }
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.messageText = qsTr("Sign in failed. Check your details and try again.")
            passwordField.text = ""
            passwordField.forceActiveFocus()
        }
        function onLoginSucceeded() {
            root.messageText = ""
        }
    }

    Component.onCompleted: {
        if (userField.text === "") {
            userField.forceActiveFocus()
        } else {
            passwordField.forceActiveFocus()
        }
    }
}
