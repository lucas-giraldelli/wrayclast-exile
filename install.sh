#!/usr/bin/env bash
# Install Wrayclast Exile from an unpacked release, for the current user only:
#   ~/.local/share/wrayclast-exile/   the program (bin/, shell/, scripts/, assets/)
#   ~/.local/bin/wrayclast            a link to the CLI
#   ~/.config/autostart/              starts the tray (and with it the overlay) at login
# ./install.sh --uninstall removes all of that (your config in ~/.config/wrayclast stays).
set -eu

src="$(cd "$(dirname "$0")" && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
dest="$data/wrayclast-exile"
bin="$HOME/.local/bin"
autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/wrayclast-tray.desktop"
app_id="io.github.lucas_giraldelli.WrayclastExile"

stop_running() {
    # only the installed copy: a tray or overlay run from elsewhere is left alone
    pkill -f "^$dest/bin/wrayclast tray" 2>/dev/null || true
    if command -v qs >/dev/null 2>&1 && [ -d "$dest/shell" ]; then
        qs kill -p "$dest/shell" >/dev/null 2>&1 || true
    fi
}

if [ "${1:-}" = "--uninstall" ]; then
    stop_running
    rm -rf "$dest"
    [ -L "$bin/wrayclast" ] && rm -f "$bin/wrayclast"
    rm -f "$autostart" \
        "$data/applications/$app_id.desktop" \
        "$data/icons/hicolor/64x64/apps/$app_id.png"
    echo "Wrayclast Exile removed. Your settings are still in ~/.config/wrayclast."
    exit 0
fi

if [ ! -x "$src/bin/wrayclast" ] || [ ! -f "$src/shell/shell.qml" ]; then
    echo "Run this from an unpacked release (bin/wrayclast and shell/ next to it)." >&2
    exit 1
fi

missing=""
command -v qs >/dev/null 2>&1 || missing="$missing quickshell"
command -v wl-copy >/dev/null 2>&1 || missing="$missing wl-clipboard"
if [ -n "$missing" ]; then
    echo "Missing:$missing. Install them with your package manager, then run this again." >&2
    exit 1
fi

stop_running
rm -rf "$dest"
mkdir -p "$dest" "$bin" "$(dirname "$autostart")"
cp -r "$src/bin" "$src/shell" "$src/scripts" "$src/assets" "$dest/"
cp "$src/README.md" "$src/LICENSE" "$src/THIRD_PARTY.md" "$dest/" 2>/dev/null || true
ln -sfn "$dest/bin/wrayclast" "$bin/wrayclast"

cat > "$autostart" <<EOF
[Desktop Entry]
Type=Application
Name=Wrayclast Exile
Comment=Path of Exile 2 price check (tray)
Exec=$dest/bin/wrayclast tray
Icon=$data/icons/hicolor/64x64/apps/$app_id.png
Terminal=false
X-GNOME-Autostart-enabled=true
EOF

# start it now when there is a desktop session to show it in
if [ -n "${WAYLAND_DISPLAY:-}" ]; then
    (setsid "$dest/bin/wrayclast" tray >/dev/null 2>&1 &)
fi

echo "Installed to $dest."
fc-list 2>/dev/null | grep -qi 'Fontin' || echo "
The overlay is drawn in Fontin (the game's typeface), which is not installed: it
falls back to your default font. Fontin is free from exljbris; put its .ttf files
in ~/.local/share/fonts to get the intended look."
if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && ! command -v uwsm >/dev/null 2>&1; then
    echo "
Hyprland only runs ~/.config/autostart entries through uwsm. Without it, start
the tray from your config:
    hl.exec_cmd(\"$dest/bin/wrayclast tray\")"
fi
echo "
In game, hover an item and press Ctrl+D. Change the hotkey from the tray icon."
