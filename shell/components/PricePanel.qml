import QtQuick
import QtQuick.Layouts
import Quickshell
import ".."
import "../services"

// Layout A of the design prototype: docked beside the game's item tooltip,
// mods in the tooltip's order, the price on top and the listings below.
Rectangle {
    id: root

    width: Theme.width
    implicitHeight: col.implicitHeight + 2
    color: Theme.bg
    border.color: Theme.edge
    border.width: 1

    function fmtEx(ex) {
        if (ex === null || ex === undefined)
            return "?";
        return (ex >= 10 ? Math.round(ex) : Math.round(ex * 10) / 10) + " ex";
    }
    function currencyName(c) {
        const names = { exalted: "ex", chaos: "chaos", alch: "alch", divine: "div", regal: "regal", transmute: "transmute", aug: "aug", annul: "annul", vaal: "vaal" };
        return names[c] || c;
    }

    // inner hairline, as on the game's own panels
    Rectangle {
        anchors.fill: parent
        anchors.margins: 3
        color: "transparent"
        border.color: Qt.rgba(200 / 255, 169 / 255, 106 / 255, 0.12)
    }

    ColumnLayout {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 1 }
        spacing: 0

        // header: name, base, item level, close. Dragging it moves the panel (the
        // offset is remembered); a double click puts it back beside the tooltip.
        RowLayout {
            Layout.fillWidth: true
            MouseArea {
                parent: root
                x: 0
                y: 0
                width: root.width - 40
                height: 44
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                property real px
                property real py
                onPressed: mouse => {
                    px = mouse.x;
                    py = mouse.y;
                }
                // the surface moves with the pointer, so the point under it stays
                // put: each move adds just the step since the last one
                onPositionChanged: mouse => {
                    Pricer.dragX += mouse.x - px;
                    Pricer.dragY += mouse.y - py;
                }
                onReleased: Pricer.saveOffset()
                onDoubleClicked: Pricer.resetOffset()
            }
            Layout.margins: Theme.pad
            Layout.bottomMargin: 8
            spacing: 10
            Txt {
                text: Pricer.item ? (Pricer.item.name || Pricer.item.base_type || "") : ""
                color: Theme.gold
                font.pixelSize: 19
            }
            Txt {
                Layout.fillWidth: true
                elide: Text.ElideRight
                // rares and uniques: base type under its own name; a magic item's name already holds the base
                text: Pricer.item ? ((Pricer.item.name && (Pricer.item.rarity === "Rare" || Pricer.item.rarity === "Unique") ? Pricer.item.base_type + " · " : "") + "ilvl " + Pricer.item.item_level) : ""
                color: Theme.muted
                font.pixelSize: 15
            }
            Item {
                implicitWidth: 16
                implicitHeight: 16
                Canvas {
                    anchors.fill: parent
                    onPaint: {
                        const c = getContext("2d");
                        c.strokeStyle = Theme.muted;
                        c.lineWidth = 1.6;
                        c.beginPath();
                        c.moveTo(3, 3); c.lineTo(13, 13);
                        c.moveTo(13, 3); c.lineTo(3, 13);
                        c.stroke();
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Pricer.close()
                }
            }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }

        // price block: source tabs, median, histogram, hints
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Theme.pad
            spacing: 6
            opacity: Pricer.busy ? 0.45 : 1

            RowLayout {
                Layout.fillWidth: true
                spacing: 0
            Row {
                spacing: -1
                Repeater {
                    model: [["instant", "Instant buyout"], ["all", "All listings"], ["ninja", "poe.ninja"]]
                    Rectangle {
                        required property var modelData
                        readonly property bool on: Pricer.source === modelData[0]
                        width: tabLabel.implicitWidth + 20
                        height: 26
                        color: on ? Qt.rgba(200 / 255, 169 / 255, 106 / 255, 0.12) : "transparent"
                        border.color: on ? Theme.goldDim : Theme.line
                        z: on ? 1 : 0
                        Txt {
                            id: tabLabel
                            anchors.centerIn: parent
                            text: modelData[1]
                            font.pixelSize: 15
                            color: parent.on ? "#ffffff" : Theme.muted
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Pricer.setSource(modelData[0])
                        }
                    }
                }
            }

                Item { Layout.fillWidth: true }
                // searches only on demand: every search spends the trade API's budget
                Rectangle {
                    visible: Pricer.source !== "ninja"
                    readonly property bool primary: !Pricer.result || Pricer.dirty
                    implicitWidth: searchLabel.implicitWidth + 22
                    implicitHeight: 26
                    color: primary ? Theme.gold : "transparent"
                    border.color: primary ? Theme.gold : Theme.goldDim
                    opacity: Pricer.busy ? 0.5 : 1
                    Txt {
                        id: searchLabel
                        anchors.centerIn: parent
                        font.pixelSize: 15
                        text: Pricer.busy ? "Searching" : (Pricer.result ? "Search again" : "Search")
                        color: parent.primary ? "#000000" : Theme.gold
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: !Pricer.busy
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Pricer.search(false)
                    }
                }
            }

            Txt {
                visible: Pricer.source === "ninja"
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                caps: false
                font.pixelSize: 16
                color: Theme.muted
                text: "poe.ninja only prices uniques, gems and currency. A rare like this has no index there: use the trade listings."
            }

            RowLayout {
                visible: Pricer.source !== "ninja"
                Layout.fillWidth: true
                Txt {
                    text: Pricer.median !== null ? root.fmtEx(Pricer.median).toUpperCase() : (Pricer.busy ? "..." : "")
                    font.pixelSize: 34
                    color: "#ffffff"
                }
                Txt {
                    text: Pricer.listings.length ? "median" : (Pricer.busy ? "" : (Pricer.result ? "no listings" : "pick the mods, then Search"))
                    font.pixelSize: 17
                    color: Theme.muted
                    Layout.alignment: Qt.AlignBottom
                    Layout.bottomMargin: 4
                }
                Item { Layout.fillWidth: true }
                // one bar per listing, the median one lit
                Row {
                    spacing: 2
                    Layout.alignment: Qt.AlignBottom
                    readonly property real maxEx: {
                        let m = 1;
                        for (let i = 0; i < Pricer.listings.length; i++)
                            if (Pricer.listings[i].ex > m)
                                m = Pricer.listings[i].ex;
                        return m;
                    }
                    Repeater {
                        model: Pricer.listings
                        Rectangle {
                            required property var modelData
                            required property int index
                            width: 7
                            anchors.bottom: parent.bottom
                            height: 8 + 28 * (modelData.ex || 0) / parent.maxEx
                            color: index === Math.floor(Pricer.listings.length / 3) ? Theme.gold : Theme.goldDim
                        }
                    }
                }
            }

            Row {
                visible: Pricer.source !== "ninja" && Pricer.listings.length > 0
                spacing: 6
                Txt {
                    font.pixelSize: 15
                    color: Theme.muted
                    textFormat: Text.StyledText
                    text: "cheapest <font color='" + Theme.text + "'>" + root.fmtEx(Pricer.listings.length ? Pricer.listings[0].ex : null)
                        + "</font> · " + Pricer.listings.length + " of <font color='" + Theme.text + "'>" + (Pricer.result ? Pricer.result.total : 0) + "</font> similar ·"
                }
                Rectangle {
                    width: confLabel.implicitWidth + 12
                    height: confLabel.implicitHeight + 2
                    color: "transparent"
                    border.color: confLabel.color
                    radius: 3
                    Txt {
                        id: confLabel
                        anchors.centerIn: parent
                        caps: false
                        font.pixelSize: 13
                        text: Pricer.solid ? "solid price" : "thin data"
                        color: Pricer.solid ? Theme.good : Theme.warn
                    }
                }
            }

            Txt {
                visible: Pricer.error !== ""
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                caps: false
                font.pixelSize: 15
                color: Theme.warn
                text: Pricer.error
            }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }

        // mod rows: click toggles the filter and the search runs again
        ColumnLayout {
            Layout.fillWidth: true
            Layout.topMargin: 6
            Layout.bottomMargin: 6
            spacing: 0
            Repeater {
                model: Pricer.rows
                Rectangle {
                    id: modRow
                    required property var modelData
                    required property int index
                    // a label over the first row of the damage and the totals groups
                    readonly property string group: modelData.kind === "dps" ? "Damage" : (modelData.pseudo ? "Totals" : "")
                    readonly property bool firstOfGroup: group !== "" && (index === 0 || (Pricer.rows[index - 1].kind === "dps" ? "Damage" : (Pricer.rows[index - 1].pseudo ? "Totals" : "")) !== group)
                    Layout.fillWidth: true
                    implicitHeight: rowLine.implicitHeight + 10 + (firstOfGroup ? totalsLabel.implicitHeight + 8 : 0)
                    color: hover.containsMouse ? Theme.row : "transparent"

                    Txt {
                        id: totalsLabel
                        visible: modRow.firstOfGroup
                        x: Theme.pad
                        y: 4
                        text: modRow.group.toUpperCase()
                        caps: false
                        font.pixelSize: 12
                        font.letterSpacing: 1
                        color: Theme.muted
                    }

                    RowLayout {
                        id: rowLine
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 5; leftMargin: Theme.pad; rightMargin: Theme.pad }
                        spacing: 10
                        Rectangle {
                            implicitWidth: 16
                            implicitHeight: 16
                            color: modRow.modelData.on ? Theme.gold : "transparent"
                            border.color: modRow.modelData.on ? Theme.gold : Theme.goldDim
                            Canvas {
                                anchors.fill: parent
                                visible: modRow.modelData.on
                                onPaint: {
                                    const c = getContext("2d");
                                    c.strokeStyle = "#000000";
                                    c.lineWidth = 2;
                                    c.beginPath();
                                    c.moveTo(3, 8.5); c.lineTo(6.5, 12); c.lineTo(13, 4);
                                    c.stroke();
                                }
                            }
                        }
                        Txt {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: modRow.modelData.text
                            color: modRow.modelData.kind === "dps" ? (modRow.modelData.on ? Theme.text : Theme.muted) : (modRow.modelData.pseudo ? Theme.pseudo : (modRow.modelData.on ? Theme.magic : Theme.magicOff))
                        }
                        // tier chip (advanced copy only); "pseudo" for totals; non-explicit kinds named
                        Rectangle {
                            readonly property string label: modRow.modelData.pseudo ? "pseudo" : (modRow.modelData.tier ? modRow.modelData.tiers.map(t => "T" + t).join(" + ") : (modRow.modelData.kind !== "explicit" && modRow.modelData.kind !== "dps" ? modRow.modelData.kind : ""))
                            visible: label !== ""
                            implicitWidth: tagLabel.implicitWidth + 10
                            implicitHeight: tagLabel.implicitHeight + 2
                            color: "transparent"
                            radius: 3
                            border.color: modRow.modelData.tier === 1 ? "#6b5630" : Theme.line
                            Txt {
                                id: tagLabel
                                anchors.centerIn: parent
                                caps: false
                                font.pixelSize: 12
                                text: parent.label
                                color: modRow.modelData.tier === 1 ? Theme.tier1 : Theme.muted
                            }
                        }
                    }
                    MouseArea {
                        id: hover
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Pricer.toggle(modRow.modelData.key)
                    }
                }
            }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line; visible: list.visible }

        // listings: the price in exalted, the seller's own price beside it
        ListView {
            id: list
            visible: Pricer.source !== "ninja" && Pricer.listings.length > 0
            Layout.fillWidth: true
            implicitHeight: Math.min(contentHeight, 340)
            clip: true
            opacity: Pricer.busy ? 0.45 : 1
            model: Pricer.listings
            header: Item {
                width: list.width
                height: 32
                Txt { x: Theme.pad; anchors.verticalCenter: parent.verticalCenter; text: "Price"; font.pixelSize: 16; color: Theme.muted }
                Txt { x: 250; anchors.verticalCenter: parent.verticalCenter; text: "iLvl"; font.pixelSize: 16; color: Theme.muted }
                Txt { x: 330; anchors.verticalCenter: parent.verticalCenter; text: "Listed"; font.pixelSize: 16; color: Theme.muted }
            }
            delegate: Rectangle {
                required property var modelData
                required property int index
                width: list.width
                height: 34
                color: index % 2 ? Theme.row : "transparent"
                Row {
                    x: Theme.pad
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 7
                    // instant buyout: a bolt; otherwise the seller's online dot
                    Canvas {
                        width: 10
                        height: 14
                        anchors.verticalCenter: parent.verticalCenter
                        property bool instant: modelData.instant
                        property bool online: modelData.online
                        onPaint: {
                            const c = getContext("2d");
                            c.reset();
                            if (instant) {
                                c.fillStyle = Theme.gold;
                                c.beginPath();
                                c.moveTo(6, 0); c.lineTo(0, 8); c.lineTo(4, 8); c.lineTo(3, 14); c.lineTo(10, 5); c.lineTo(6, 5);
                                c.closePath();
                                c.fill();
                            } else {
                                c.fillStyle = online ? Theme.good : Theme.warn;
                                c.beginPath();
                                c.arc(4, 7, 3.5, 0, Math.PI * 2);
                                c.fill();
                            }
                        }
                    }
                    Txt {
                        caps: false
                        font.pixelSize: 18
                        color: "#ffffff"
                        text: modelData.ex !== null ? root.fmtEx(modelData.ex) : modelData.amount + " " + root.currencyName(modelData.currency)
                    }
                    Txt {
                        visible: modelData.currency !== "exalted" && modelData.ex !== null
                        anchors.baseline: parent.children[1].baseline
                        caps: false
                        font.pixelSize: 15
                        color: Theme.muted
                        text: modelData.amount + " " + root.currencyName(modelData.currency)
                    }
                }
                Txt { x: 250; anchors.verticalCenter: parent.verticalCenter; caps: false; font.pixelSize: 18; text: modelData.ilvl || "" }
                Txt {
                    x: 330
                    anchors.verticalCenter: parent.verticalCenter
                    caps: false
                    font.pixelSize: 18
                    text: {
                        if (!modelData.indexed)
                            return "";
                        const mins = Math.max(1, Math.round((Date.now() - Date.parse(modelData.indexed)) / 60000));
                        if (mins < 60)
                            return mins + " min ago";
                        const h = Math.round(mins / 60);
                        return h < 48 ? h + " hr ago" : Math.round(h / 24) + " days ago";
                    }
                }
            }
        }

        // footer: open the same search on the trade site
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
        Item {
            Layout.fillWidth: true
            implicitHeight: 44
            Rectangle {
                anchors { right: parent.right; rightMargin: Theme.pad; verticalCenter: parent.verticalCenter }
                width: tradeLabel.implicitWidth + 18
                height: 28
                color: "transparent"
                border.color: Theme.goldDim
                radius: 3
                Txt {
                    id: tradeLabel
                    anchors.centerIn: parent
                    font.pixelSize: 15
                    color: Theme.gold
                    text: Pricer.source === "ninja" ? "Open on poe.ninja" : "Open on trade"
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (Pricer.source === "ninja")
                            Qt.openUrlExternally("https://poe.ninja/poe2/economy");
                        else if (Pricer.result && Pricer.result.url)
                            Qt.openUrlExternally(Pricer.result.url);
                    }
                }
            }
        }
    }
}
