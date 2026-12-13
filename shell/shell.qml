import QtQuick
import Quickshell
import Quickshell.Wayland
import "components"
import "services"

// Two layer surfaces on the Overlay layer (above the game):
// - the panel, a surface exactly the panel's size placed beside the item, so it
//   takes clicks without any input mask (a full-screen surface with a mask kept
//   handing the clicks to the game);
// - a full-screen dim behind it that takes no input at all.
// Blur behind the panel comes from a compositor layer rule on "wrayclast".
ShellRoot {
    id: shell

    readonly property var screenObj: {
        const list = Quickshell.screens;
        if (Config.screen)
            for (let i = 0; i < list.length; i++)
                if (list[i].name === Config.screen)
                    return list[i];
        return list.length ? list[0] : null;
    }
    readonly property int sw: screenObj ? screenObj.width : 2560
    readonly property int sh: screenObj ? screenObj.height : 1440

    // beside the game's tooltip: to the left of it when the item is on the right
    // half of the screen (inventory), to the right otherwise (stash); kept on screen
    readonly property bool leftSide: Pricer.cursorX > sw / 2
    // plus the offset the user dragged it by
    readonly property int panelX: Math.round(Math.max(8, Math.min(sw - Theme.width - 8, Pricer.dragX + (leftSide
        ? Pricer.cursorX - Config.tooltipHalfWidth - 14 - Theme.width
        : Pricer.cursorX + Config.tooltipHalfWidth + 14))))
    readonly property int panelY: Math.round(Math.max(8, Math.min(sh - panel.implicitHeight - 8, Pricer.dragY + Pricer.cursorY - 160)))

    PanelWindow {
        screen: shell.screenObj
        visible: Pricer.open && Config.dim > 0
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "wrayclast-dim"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        // no input anywhere: every click goes to the game
        mask: Region {}

        // the whole game darkened evenly; the panel sits above it, lit
        Rectangle {
            anchors.fill: parent
            color: Qt.rgba(0, 0, 0, Config.dim)
        }
    }

    // The panel maps a moment after the dim: surfaces on the same layer stack in
    // the order they appear, and the dim must sit under the panel, not over it.
    property bool panelShown: false
    Connections {
        target: Pricer
        function onOpenChanged() {
            shell.panelShown = false;
            if (Pricer.open)
                showPanel.restart();
        }
    }
    Timer {
        id: showPanel
        interval: 40
        onTriggered: shell.panelShown = Pricer.open
    }

    PanelWindow {
        screen: shell.screenObj
        visible: shell.panelShown
        anchors { top: true; left: true }
        margins { left: shell.panelX; top: shell.panelY }
        implicitWidth: Theme.width
        implicitHeight: panel.implicitHeight
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "wrayclast"
        WlrLayershell.layer: WlrLayer.Overlay
        // The panel takes the keyboard while it is open. The game (Xwayland) holds
        // a pointer constraint while it has keyboard focus, and the compositor
        // routes every click to it until it loses that focus: with OnDemand the
        // panel only got clicks after a workspace switch. Esc or the X gives the
        // keyboard back to the game.
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

        PricePanel {
            id: panel
            anchors.fill: parent
            focus: true
            Keys.onEscapePressed: Pricer.close()
        }
    }

    // "Change hotkey", centred, holding the keyboard while it waits for the keys
    PanelWindow {
        screen: shell.screenObj
        visible: Hotkey.capturing
        implicitWidth: hotkeyPanel.implicitWidth
        implicitHeight: hotkeyPanel.implicitHeight
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "wrayclast"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

        HotkeyPanel {
            id: hotkeyPanel
            anchors.fill: parent
        }
    }
}
