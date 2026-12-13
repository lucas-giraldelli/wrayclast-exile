import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland
import "components"
import "services"

// Two layer surfaces on the Overlay layer (above the game):
// - the panel, a surface exactly the panel's size placed beside the item, so it
//   takes clicks without any input mask (a full-screen surface with a mask kept
//   handing the clicks to the game);
// - a full-screen vignette behind it that takes no input at all, darkening the
//   game away from the item and the panel.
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

        // clear around the item and the panel, darker towards the edges
        Shape {
            anchors.fill: parent
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: (Pricer.cursorX + shell.panelX + Theme.width / 2) / 2
                    centerY: Pricer.cursorY
                    centerRadius: Math.max(shell.sw, shell.sh) * 0.6
                    focalX: centerX
                    focalY: centerY
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 0.45; color: "transparent" }
                    GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, Config.dim) }
                }
                startX: 0; startY: 0
                PathLine { x: shell.sw; y: 0 }
                PathLine { x: shell.sw; y: shell.sh }
                PathLine { x: 0; y: shell.sh }
                PathLine { x: 0; y: 0 }
            }
        }
    }

    PanelWindow {
        screen: shell.screenObj
        visible: Pricer.open
        anchors { top: true; left: true }
        margins { left: shell.panelX; top: shell.panelY }
        implicitWidth: Theme.width
        implicitHeight: panel.implicitHeight
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "wrayclast"
        WlrLayershell.layer: WlrLayer.Overlay
        // the keyboard only after a click on the panel, so Esc closes it
        // without the game losing its keys on open
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand

        PricePanel {
            id: panel
            anchors.fill: parent
            focus: true
            Keys.onEscapePressed: Pricer.close()
        }
    }
}
