pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import ".."

// "Change hotkey": a panel that waits for the next key combination, saves it to
// config.json (Hyprland's form, "CTRL + D") and asks the compositor to pick it up
// (scripts/apply-hotkey.sh). Opened from the tray.
Singleton {
    id: root

    property bool capturing: false
    // the combination being held, shown live, and why the last one was refused
    property string held: ""
    property string problem: ""

    function start() {
        held = "";
        problem = "";
        capturing = true;
    }

    function cancel() {
        capturing = false;
        releaseProc.running = true;
    }

    // "CTRL + ALT + D" -> "Ctrl+Alt+D"
    function pretty(hk) {
        return hk.split("+").map(p => {
            const t = p.trim();
            const map = { CTRL: "Ctrl", ALT: "Alt", SHIFT: "Shift", SUPER: "Super" };
            return map[t] || t;
        }).join("+");
    }

    function mods(m) {
        const out = [];
        if (m & Qt.ControlModifier)
            out.push("CTRL");
        if (m & Qt.AltModifier)
            out.push("ALT");
        if (m & Qt.ShiftModifier)
            out.push("SHIFT");
        if (m & Qt.MetaModifier)
            out.push("SUPER");
        return out;
    }

    // a Qt key event -> Hyprland's key name; letters, digits and F-keys only
    function keyName(k) {
        if (k >= Qt.Key_A && k <= Qt.Key_Z)
            return String.fromCharCode(k);
        if (k >= Qt.Key_0 && k <= Qt.Key_9)
            return String.fromCharCode(k);
        if (k >= Qt.Key_F1 && k <= Qt.Key_F24)
            return "F" + (k - Qt.Key_F1 + 1);
        return "";
    }

    function press(event) {
        const k = event.key;
        const m = mods(event.modifiers);
        if (k === Qt.Key_Escape && m.length === 0) {
            cancel();
            return;
        }
        if ([Qt.Key_Control, Qt.Key_Alt, Qt.Key_Shift, Qt.Key_Meta, Qt.Key_Super_L, Qt.Key_Super_R, Qt.Key_AltGr].indexOf(k) >= 0) {
            held = pretty(m.join(" + "));
            return;
        }
        const name = keyName(k);
        if (!name) {
            problem = "Use a letter, a digit or an F key";
            return;
        }
        const fkey = name.length > 1 && name[0] === "F";
        // a bare letter or digit would fire while typing in chat and shadow game keys
        if (m.length === 0 && !fkey) {
            problem = "Hold Ctrl, Alt or Shift with it";
            return;
        }
        const combo = m.concat([name]).join(" + ");
        Config.set("hotkey", combo);
        held = pretty(combo);
        capturing = false;
        applyProc.command = [decodeURIComponent(Qt.resolvedUrl("../../scripts/apply-hotkey.sh").toString().replace(/^file:\/\//, "")), combo];
        applyProc.running = true;
        releaseProc.running = true;
    }

    Process {
        id: applyProc
    }
    // the combination was pressed with the panel holding the keyboard: tap the
    // modifiers so the game does not keep them held (see Pricer.close)
    Process {
        id: releaseProc
        command: [Config.cli, "release-modifiers"]
    }
}
