import QtQuick
import ".."

// Text in the game's typeface: small caps for labels, plain Fontin for numbers.
Text {
    property bool caps: true
    font.family: caps ? Theme.caps : Theme.body
    font.pixelSize: 17
    color: Theme.text
    renderType: Text.NativeRendering
    // Fontin's ligatures (ffi, fl...) have no small-caps glyphs: "Effigial" lost its "ffi"
    font.features: ({ "liga": 0, "clig": 0 })
}
