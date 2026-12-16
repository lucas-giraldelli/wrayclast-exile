pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import ".."

// Runs the wrayclast CLI on the item text scripts/price-check.sh saved and
// keeps what the panel shows: the parsed item, the mod rows with their
// on/off state, the search result and the currency rates.
//
// Flow: `qs ipc call wrayclast check X Y` (cursor position) -> parse -> search
// with the CLI's default selection -> the panel ticks what the CLI selected.
// Clicking a row toggles it and searches again with an explicit --select.
Singleton {
    id: root

    property bool open: false
    property int cursorX: 0
    property int cursorY: 0
    property string source: Config.source   // instant | all | ninja

    property var item: null
    // [{ key, text, kind, tier, tiers, pseudo, on }] - key is the mod index or the pseudo id;
    // tiers has one entry per affix that adds up to the stat, tier is the best of them
    property var rows: []
    property var result: null
    property var rates: null
    property bool busy: false
    property string error: ""
    // where the user dragged the panel, as an offset from its automatic spot
    // beside the tooltip; kept across checks and restarts (offset.json)
    property real dragX: 0
    property real dragY: 0
    function saveOffset() {
        offsetFile.setText(JSON.stringify({ x: Math.round(dragX), y: Math.round(dragY) }));
    }
    function resetOffset() {
        dragX = 0;
        dragY = 0;
        saveOffset();
    }

    // the selection or the source changed since the last search
    property bool dirty: false


    // listings converted to exalted, cheapest first
    readonly property var listings: {
        if (!result || !result.listings)
            return [];
        const out = [];
        for (let i = 0; i < result.listings.length; i++) {
            const l = result.listings[i];
            out.push({
                amount: l.price_amount,
                currency: l.price_currency,
                ex: toExalted(l.price_amount, l.price_currency),
                instant: l.instant_buyout,
                online: l.seller_status !== "offline" && l.seller_status !== "afk",
                ilvl: l.item_level,
                indexed: l.indexed
            });
        }
        out.sort((a, b) => (a.ex === null ? 1e9 : a.ex) - (b.ex === null ? 1e9 : b.ex));
        return out;
    }
    // the price shown big: the listing a third of the way up, so one
    // underpriced outlier does not set it
    readonly property var median: listings.length ? listings[Math.floor(listings.length / 3)].ex : null
    readonly property bool solid: listings.length > 4 && result && result.total > 30

    function toExalted(amount, currency) {
        if (amount === null || amount === undefined)
            return null;
        if (currency === "exalted")
            return amount;
        if (!rates || !rates.rates || !rates.rates[currency])
            return null;
        return amount * rates.rates[currency].exalted;
    }

    function check(x, y) {
        cursorX = x;
        cursorY = y;
        open = true;
        item = null;
        rows = [];
        result = null;
        error = "";
        dirty = false;
        busy = true;
        if (!rates)
            ratesProc.running = true;
        parseProc.running = true;
    }

    function close() {
        if (!open)
            return;
        open = false;
        releaseTimer.restart();
    }

    // The panel takes the keyboard while the hotkey's Ctrl is still down, so the
    // game never sees it released and acts as if Ctrl were held. Once the game
    // has the keyboard back, tap Ctrl and Alt in it to reset that.
    Timer {
        id: releaseTimer
        interval: 120
        onTriggered: releaseProc.running = true
    }
    Process {
        id: releaseProc
        command: [Config.cli, "release-modifiers"]
    }

    function toggle(key) {
        const next = [];
        for (let i = 0; i < rows.length; i++) {
            const r = Object.assign({}, rows[i]);
            if (r.key === key)
                r.on = !r.on;
            next.push(r);
        }
        rows = next;
        dirty = true;
    }

    function setSource(s) {
        if (s !== source && result)
            dirty = true;
        source = s;
    }

    // dry: only ask the CLI which stats it would pick (no request to the trade
    // site), to tick them. Otherwise one search plus one fetch of 10 listings:
    // the trade API blocks for minutes when it gets too many.
    function search(dry) {
        if (!item)
            return;
        const args = ["search", "--league", Config.league];
        if (dry)
            args.push("--dry-run");
        else
            args.push("--limit", "10");
        if (source === "all")
            args.push("--all-listings");
        if (!dry) {
            const keys = [];
            for (let i = 0; i < rows.length; i++)
                if (rows[i].on)
                    keys.push(String(rows[i].key));
            args.push("--select", keys.join(","));
        }
        busy = !dry;
        if (!dry) {
            dirty = false;
            error = "";
        }
        searchProc.command = ["sh", "-c", "f=$1; shift; exec \"$@\" < \"$f\"", "sh", Config.itemFile, Config.cli].concat(args);
        searchProc.dry = dry;
        searchProc.running = true;
    }

    function buildRows(it) {
        const out = [];
        // a weapon's damage per second, searched through the equipment filters
        const dps = it.dps || [];
        for (let i = 0; i < dps.length; i++)
            out.push({ key: dps[i].id, text: dps[i].value + " " + dps[i].label, kind: "dps", tier: null, pseudo: false, on: false });
        for (let i = 0; i < it.mods.length; i++) {
            const m = it.mods[i];
            if (!m.trade_id)
                continue;
            out.push({ key: m.index, text: m.text, kind: m.kind, tier: m.tier, tiers: m.tiers || [], pseudo: false, on: false });
        }
        for (let i = 0; i < it.pseudo.length; i++) {
            const p = it.pseudo[i];
            out.push({ key: p.trade_id.replace(/^pseudo\./, ""), text: p.text || p.stat_ref.replace("#", p.value), kind: "pseudo", tier: null, pseudo: true, on: false });
        }
        return out;
    }

    // tick the rows the CLI picked for its default search
    function markSelected(selected) {
        const next = [];
        for (let i = 0; i < rows.length; i++) {
            const r = Object.assign({}, rows[i]);
            r.on = selected.some(s => (s.mod_index !== null && s.mod_index !== undefined) ? s.mod_index === r.key : s.trade_id.replace(/^(pseudo|weapon)\./, "") === r.key);
            next.push(r);
        }
        rows = next;
    }

    Process {
        id: parseProc
        command: ["sh", "-c", "exec \"$1\" parse < \"$2\"", "sh", Config.cli, Config.itemFile]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    root.item = JSON.parse(text);
                    root.rows = root.buildRows(root.item);
                    root.busy = false;
                    root.search(true);
                } catch (e) {
                    root.busy = false;
                    root.error = "Could not read this item";
                }
            }
        }
        stderr: StdioCollector {
            onStreamFinished: if (text.trim())
                console.warn("wrayclast parse:", text.trim())
        }
    }

    Process {
        id: searchProc
        property bool dry: false
        stdout: StdioCollector {
            onStreamFinished: {
                root.busy = false;
                try {
                    const out = JSON.parse(text);
                    if (searchProc.dry)
                        root.markSelected(out.selected || []);
                    else
                        root.result = out;
                } catch (e) {
                    if (!searchProc.dry)
                        root.result = null;
                }
            }
        }
        stderr: StdioCollector {
            onStreamFinished: {
                const t = text.trim();
                if (t) {
                    console.warn("wrayclast search:", t);
                    const last = t.split("\n").pop();
                    const wait = last.match(/wait (\d+) seconds/);
                    root.error = wait ? "The trade site is rate limiting: try again in " + Math.ceil(wait[1] / 60) + " min" : last.replace(/^Error: /, "");
                }
            }
        }
    }

    Process {
        id: ratesProc
        command: [Config.cli, "rates", "--league", Config.league]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    root.rates = JSON.parse(text);
                } catch (e) {
                    root.rates = null;
                }
            }
        }
    }

    FileView {
        id: offsetFile
        path: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/wrayclast/offset.json"
        atomicWrites: true
        printErrors: false
        onLoaded: {
            try {
                const o = JSON.parse(text());
                root.dragX = o.x || 0;
                root.dragY = o.y || 0;
            } catch (e) {}
        }
    }

    IpcHandler {
        target: "wrayclast"
        function check(x: int, y: int): void {
            root.check(x, y);
        }
        function close(): void {
            root.close();
            if (Hotkey.capturing)
                Hotkey.cancel();
        }
        // open the "Change hotkey" panel (the tray calls this)
        function rebind(): void {
            root.close();
            Hotkey.start();
        }
    }
}
