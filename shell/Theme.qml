pragma Singleton

import QtQuick
import Quickshell

// Design tokens from the approved prototype (design/prototype/index.html).
// Text colours passed a WCAG AA audit against the panel over bright sand:
// magicOff 4.59:1, minOff 4.54:1, edge 3.08:1 (UI).
Singleton {
    readonly property color bg: Qt.rgba(12 / 255, 10 / 255, 8 / 255, 0.94)
    readonly property color row: Qt.rgba(1, 240 / 255, 210 / 255, 0.035)
    readonly property color line: "#3b3125"
    readonly property color edge: "#6a6259"
    readonly property color gold: "#c8a96a"
    readonly property color goldDim: "#8a7550"
    readonly property color text: "#d8cfc0"
    readonly property color muted: "#8d8373"
    readonly property color magic: "#8a8aff"
    readonly property color magicOff: "#7b7aab"
    readonly property color minOff: "#79746f"
    readonly property color pseudo: "#6fb3c9"
    readonly property color good: "#7fc77f"
    readonly property color warn: "#d9a54a"
    readonly property color tier1: "#ffd27a"

    // Fontin is the typeface family the game uses (installed in ~/.local/share/fonts)
    readonly property string caps: "Fontin SmallCaps"
    readonly property string body: "Fontin"

    readonly property int width: 470
    readonly property int pad: 14
}
