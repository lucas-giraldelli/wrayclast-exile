pragma Singleton

import QtQuick
import Quickshell

// Design tokens from the approved prototype (design/prototype/index.html).
// The panel is 85% opaque so the Hyprland blur behind it shows. Text colours
// pass WCAG AA against that panel over bright sand (#28201c, the worst case):
// muted 4.51:1, magicOff 4.58:1, minOff 4.61:1.
Singleton {
    readonly property color bg: Qt.rgba(12 / 255, 10 / 255, 8 / 255, 0.85)
    readonly property color row: Qt.rgba(1, 240 / 255, 210 / 255, 0.035)
    readonly property color line: "#3b3125"
    readonly property color edge: "#6a6259"
    readonly property color gold: "#c8a96a"
    readonly property color goldDim: "#8a7550"
    readonly property color text: "#d8cfc0"
    readonly property color muted: "#908777"
    readonly property color magic: "#8a8aff"
    readonly property color magicOff: "#8685b2"
    readonly property color minOff: "#8d8985"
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
