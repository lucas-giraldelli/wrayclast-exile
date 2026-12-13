import QtQuick
import QtQuick.Layouts
import ".."
import "../services"

// "Change hotkey": shows the current combination and waits for the next one.
Rectangle {
    id: root
    implicitWidth: 380
    implicitHeight: col.implicitHeight + 2 * Theme.pad + 8
    color: Theme.bg
    border.color: Theme.edge
    focus: true
    Keys.onPressed: event => {
        Hotkey.press(event);
        event.accepted = true;
    }

    ColumnLayout {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: Theme.pad + 4 }
        spacing: 12

        Txt {
            text: "Price check hotkey"
            color: Theme.gold
            font.pixelSize: 20
        }
        Txt {
            text: "Press the new keys"
            color: Theme.muted
            font.pixelSize: 15
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 48
            color: Theme.row
            border.color: Theme.goldDim
            Txt {
                anchors.centerIn: parent
                caps: false
                font.pixelSize: 24
                text: Hotkey.held || Hotkey.pretty(Config.hotkey)
                color: Hotkey.held ? Theme.tier1 : Theme.text
            }
        }
        Txt {
            Layout.fillWidth: true
            visible: Hotkey.problem !== ""
            text: Hotkey.problem
            color: Theme.warn
            font.pixelSize: 15
            wrapMode: Text.WordWrap
        }
        RowLayout {
            Layout.fillWidth: true
            Item { Layout.fillWidth: true }
            Rectangle {
                implicitWidth: cancelLabel.implicitWidth + 22
                implicitHeight: 28
                color: "transparent"
                border.color: Theme.goldDim
                Txt {
                    id: cancelLabel
                    anchors.centerIn: parent
                    text: "Cancel"
                    color: Theme.gold
                    font.pixelSize: 15
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Hotkey.cancel()
                }
            }
        }
    }
}
