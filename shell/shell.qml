import QtQuick
import Quickshell
import Quickshell.Wayland
import "components"
import "services"

// Entry point: one full-screen, transparent layer surface on the Overlay layer
// (above the game). Only the panel takes input (the mask): everything else on
// the screen keeps going to the game. Blur and the dim around the panel come
// from Hyprland layer rules on the "wrayclast" namespace.
ShellRoot {
    PanelWindow {
        id: window

        visible: Pricer.open
        // a named output (config "screen"), or the compositor's choice
        screen: Config.screen ? Quickshell.screens.find(s => s.name === Config.screen) || null : null
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"

        WlrLayershell.namespace: "wrayclast"
        WlrLayershell.layer: WlrLayer.Overlay
        // the keyboard only after a click on the panel, so Esc closes it
        // without the game losing its keys on open
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand

        // explicit geometry: a Region bound to an item does not follow the item
        // when it moves, so the clicks went to wherever the panel first opened
        mask: Region {
            x: panel.x
            y: panel.y
            width: panel.width
            height: panel.height
        }

        // dims the game while the panel is open; the column under the cursor
        // (the hovered item and the game's own tooltip) stays lit
        Item {
            id: dim
            anchors.fill: parent
            readonly property real holeL: Math.max(0, Pricer.cursorX - Config.tooltipHalfWidth)
            readonly property real holeR: Math.min(width, Pricer.cursorX + Config.tooltipHalfWidth)
            readonly property color shade: Qt.rgba(0, 0, 0, Config.dim)
            Rectangle { x: 0; width: dim.holeL; height: dim.height; color: dim.shade }
            Rectangle { x: dim.holeR; width: dim.width - dim.holeR; height: dim.height; color: dim.shade }
        }

        PricePanel {
            id: panel

            // beside the game's tooltip: to the left of it when the item is on
            // the right half of the screen (inventory), to the right otherwise (stash)
            readonly property bool leftSide: Pricer.cursorX > window.width / 2
            readonly property real autoX: leftSide
                ? Pricer.cursorX - Config.tooltipHalfWidth - 14 - width
                : Pricer.cursorX + Config.tooltipHalfWidth + 14
            readonly property real autoY: Pricer.cursorY - 160
            // kept on screen
            x: Math.max(8, Math.min(window.width - width - 8, autoX))
            y: Math.max(8, Math.min(window.height - height - 8, autoY))

            focus: true
            Keys.onEscapePressed: Pricer.close()
        }
    }
}
