import QtQuick 2.0
import calamares.slideshow 1.0

Presentation {
    id: presentation
    anchors.fill: parent

    Rectangle {
        id: slide1
        anchors.fill: parent
        color: "#10202b"

        Text {
            anchors.centerIn: parent
            text: "AetherOS 0.0.1\n\nA calm, honest desktop.\nInstall to disk with a real user account."
            color: "#f2f5f7"
            font.pixelSize: 22
            horizontalAlignment: Text.AlignHCenter
        }
    }
}
