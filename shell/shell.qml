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

        mask: Region { item: panel }

        PricePanel {
            id: panel

            // beside the game's tooltip: to the left of it when the item is on
            // the right half of the screen (inventory), to the right otherwise (stash)
            readonly property bool leftSide: Pricer.cursorX > window.width / 2
            x: leftSide
                ? Math.max(8, Pricer.cursorX - Config.tooltipHalfWidth - 14 - width)
                : Math.min(window.width - width - 8, Pricer.cursorX + Config.tooltipHalfWidth + 14)
            y: Math.max(8, Math.min(window.height - height - 8, Pricer.cursorY - 160))

            focus: true
            Keys.onEscapePressed: Pricer.close()
        }
    }
}
