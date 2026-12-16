# Wrayclast Exile

A native Wayland price-check overlay for Path of Exile 2: hover an item,
press Ctrl+D, and the panel opens beside the game's tooltip with the instant-buyout price.

- `cli/`: `wrayclast`, a Rust CLI that parses the item text the game copies with Ctrl+C
  (or the advanced Ctrl+Alt+C) and queries the official trade2 API.
- `shell/`: the Quickshell (QML) layer-shell overlay.
- `scripts/price-check.sh`: the Ctrl+D hotkey; copies the hovered item and opens the panel.
- `data/`: stat translations and base items from Exiled Exchange 2, embedded into the binary.
- `design/prototype/`: the approved HTML mockup of the overlay. It uses the Fontin fonts
  installed on the system.

## Install

Needs a Wayland session with layer-shell (Hyprland 0.57+, KDE Plasma, Sway, niri...;
not GNOME), [Quickshell](https://quickshell.org) and `wl-clipboard`. On Arch:
`pacman -S quickshell wl-clipboard`.

Download the latest `wrayclast-exile-*-x86_64-linux.tar.gz` from
[Releases](https://github.com/lucas-giraldelli/wrayclast-exile/releases), then:

```sh
tar xzf wrayclast-exile-*-x86_64-linux.tar.gz
cd wrayclast-exile-*-x86_64-linux
./install.sh
```

It installs to `~/.local/share/wrayclast-exile` (no root), links `~/.local/bin/wrayclast`,
starts the tray and adds it to `~/.config/autostart`. The tray starts the overlay and binds
Ctrl+D while the game has focus; its menu changes the hotkey. `./install.sh --uninstall`
removes it. The overlay is drawn in Fontin, the game's typeface: install it (free, from
exljbris) for the intended look, otherwise your default font is used.

Plain Hyprland (without uwsm) does not run `~/.config/autostart`: add
`hl.exec_cmd("~/.local/share/wrayclast-exile/bin/wrayclast tray")` to your config.

## Releasing

Push a `v*` tag; the `release` workflow tests, builds and publishes the archive.

## CLI

```sh
cd cli
cargo build --release

# Parse an item (JSON: base type, category, properties, mods with trade ids, pseudo totals)
wl-paste | ./target/release/wrayclast parse

# Search the trade site (instant buyout only by default)
wl-paste | ./target/release/wrayclast search --league "Conquerors of Wraeclast"
wl-paste | ./target/release/wrayclast search --all-listings --select 0,3,pseudo_total_life
wl-paste | ./target/release/wrayclast search --dry-run   # print the query only

# Currency rates to Exalted Orbs from poe.ninja, cached 30 minutes
./target/release/wrayclast rates
```

`search` selects by default the pseudo totals the item has (total elemental and chaos
resistance, life, mana, all attributes) plus explicit mods of tier 1 or 2 when the advanced
copy shows tiers. Each selected stat searches for at least 90% of the item's value. Affixes that
grant the same stat are added up into one, as the game's tooltip and the trade site do. Mod indexes
for `--select` are the `index` fields printed by `parse`.

The CLI respects the trade API rate limits: when a limit is reached or a 429 arrives, it stops
and says how many seconds to wait, and remembers that across runs
(`$XDG_CACHE_HOME/wrayclast/trade-blocked-until`).

Tests: `cargo test` in `cli/`.

## Credits

The stat and item data, and the stat-matching and pseudo-stat rules ported to Rust, come from
[Exiled Exchange 2](https://github.com/Kvan7/Exiled-Exchange-2) and
[Awakened PoE Trade](https://github.com/SnosMe/awakened-poe-trade), both MIT licensed.
See `THIRD_PARTY.md`.

This project is not affiliated with Grinding Gear Games.

## Tray and hotkey

The tray installs a "Wrayclast Exile" launcher entry, so app launchers can start
it; it also starts the overlay when it is not running, and a second launch only
does that. It waits for the bar's tray host, so it can start before the bar.

`wrayclast tray` puts an icon in the system tray (StatusNotifierItem). Its menu
shows the price-check hotkey and has "Change hotkey...", which opens a panel that
takes the next key combination (a letter or digit with Ctrl, Alt or Shift, or an
F key) and saves it as `"hotkey"` in `~/.config/wrayclast/config.json`, in
Hyprland's form (`"CTRL + D"`). The tray binds it and follows config.json:

- **Hyprland 0.57+** (Lua config): a runtime bind through `hyprctl eval`, put back
  after every config reload. It runs only while Path of Exile 2 has focus and lets
  the keys through, so Ctrl+D still reaches every other app. To bind the script
  yourself instead (in a game submap, say), set `"bind": false` in config.json and
  read the hotkey in your config; the hotkey panel reloads Hyprland after a change:

```lua
local function wrayclastHotkey()
    local f = io.open(os.getenv("HOME") .. "/.config/wrayclast/config.json", "r")
    if not f then return "CTRL + D" end
    local text = f:read("a")
    f:close()
    return text:match('"hotkey"%s*:%s*"([^"]+)"') or "CTRL + D"
end
hl.bind(wrayclastHotkey(), hl.dsp.exec_cmd("/path/to/wrayclast-exile/scripts/price-check.sh"))
```

- **Sway**: `swaymsg bindsym` at runtime.
- **KDE Plasma and others with the GlobalShortcuts portal**: a portal shortcut
  ("Price check the hovered item") under the app id
  `io.github.lucas_giraldelli.WrayclastExile`, whose `.desktop` file and icon the
  tray writes to `~/.local/share`. Where the portal can open the desktop's own
  shortcut settings (portal version 2, e.g. Plasma), "Change hotkey..." opens
  those instead of the overlay's panel. A portal shortcut is global: it also fires
  outside the game.
- **niri and others without either**: set the keys in their config.

## Compositors

The panel is a layer-shell surface, so it runs on any compositor that implements
wlr-layer-shell: Hyprland, KDE Plasma (KWin), Sway, niri, river, Wayfire, COSMIC.
GNOME (Mutter) has no layer-shell and is not supported.

The hotkey runs `scripts/price-check.sh`. On Hyprland it uses
`hyprctl` to send Ctrl+Alt+C to the game and read the cursor. On other Wayland
compositors the CLI does it (`wrayclast cursor`, `wrayclast copy-item`): the game
runs under Xwayland in every Wayland session, so it is reached through Xwayland's
XTEST with no compositor tool. `ydotool` is the last resort. Tested on Hyprland.
