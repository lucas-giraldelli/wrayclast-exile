pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// ~/.config/wrayclast/config.json merged over the defaults below (key by key),
// reloaded live when the file changes.
Singleton {
    id: root

    readonly property var defaults: ({
        league: "Conquerors of Wraeclast",
        // the CLI; a bare name is looked up on PATH
        cli: "wrayclast",
        // the item text the hotkey script saves (scripts/price-check.sh)
        itemFile: Quickshell.env("XDG_RUNTIME_DIR") + "/wrayclast/item.txt",
        // half the width of the game's own item tooltip at 1440p: the panel
        // docks this far left of the cursor so it sits beside the tooltip
        tooltipHalfWidth: 320,
        // "instant" (merchant tabs, default), "all" or "ninja"
        source: "instant",
        // how dark the game gets while the panel is open (0 = off)
        dim: 0.55,
        // output name to show the panel on (e.g. "DP-2"); empty = the focused one
        screen: "",
        // the price-check hotkey, in Hyprland's form; the compositor config reads
        // it (see README), the tray and the "Change hotkey" panel write it
        hotkey: "CTRL + D"
    })

    property var user: ({})
    readonly property var data: {
        const out = {};
        for (const k in defaults)
            out[k] = defaults[k];
        for (const k in user)
            out[k] = user[k];
        return out;
    }

    readonly property string league: data.league
    readonly property string cli: data.cli
    readonly property string itemFile: data.itemFile
    readonly property int tooltipHalfWidth: data.tooltipHalfWidth
    readonly property string source: data.source
    readonly property real dim: data.dim
    readonly property string screen: data.screen
    readonly property string hotkey: data.hotkey

    // write one key into config.json, keeping everything else the user set
    function set(key, value) {
        const next = {};
        for (const k in user)
            next[k] = user[k];
        next[key] = value;
        user = next;
        file.setText(JSON.stringify(next, null, 2) + "\n");
    }

    FileView {
        id: file
        atomicWrites: true
        path: Quickshell.env("HOME") + "/.config/wrayclast/config.json"
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                root.user = JSON.parse(text());
            } catch (e) {
                console.warn("wrayclast: bad config.json:", e);
            }
        }
        onLoadFailed: root.user = {}
    }
}
