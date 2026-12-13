#!/usr/bin/env bash
# Hotkey entry point: bind it to Ctrl+D in your compositor, active while the game
# has focus.
# 1. Ask the game to copy the hovered item with its advanced text (Ctrl+Alt+C:
#    mod tiers and roll ranges).
# 2. Wait for the clipboard to change, save the text for the shell.
# 3. Tell the shell to open the panel at the cursor.
# The clipboard is restored afterwards so the hotkey does not eat what was there.
#
# Works on any compositor with layer-shell. Hyprland is used directly when it is
# running; elsewhere the game is reached through X11, since PoE2 runs under
# Xwayland: xdotool sends the keys and reads the pointer (or ydotool sends them).
set -u

dir="${XDG_RUNTIME_DIR:-/tmp}/wrayclast"
mkdir -p "$dir"
shell_dir="$(cd "$(dirname "$0")/../shell" && pwd)"
have() { command -v "$1" >/dev/null 2>&1; }

cursor() {
    if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && have hyprctl; then
        hyprctl cursorpos | tr -d ','
    elif have xdotool; then
        # the pointer is over the game, an X11 window, so X knows where it is
        eval "$(xdotool getmouselocation --shell)" && echo "$X $Y"
    else
        echo "0 0"
    fi
}

copy_item() {
    if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && have hyprctl; then
        hyprctl dispatch 'hl.dsp.send_shortcut({ mods = "CTRL ALT", key = "C" })' >/dev/null
    elif have xdotool; then
        xdotool key --clearmodifiers ctrl+alt+c
    elif have ydotool; then
        # 29 = left Ctrl, 56 = left Alt, 46 = C (Linux input event codes)
        ydotool key 29:1 56:1 46:1 46:0 56:0 29:0
    else
        echo "price-check: need hyprctl, xdotool or ydotool to send Ctrl+Alt+C" >&2
        exit 1
    fi
}

before="$(wl-paste -n 2>/dev/null || true)"
read -r cx cy < <(cursor)

copy_item

# the game answers within a few frames; give it up to ~600 ms
text=""
for _ in $(seq 1 30); do
    now="$(wl-paste -n 2>/dev/null || true)"
    if [ "$now" != "$before" ] && [[ "$now" == Item\ Class:* ]]; then
        text="$now"
        break
    fi
    sleep 0.02
done

# restore the clipboard the hotkey overwrote
if [ -n "$before" ]; then
    printf '%s' "$before" | wl-copy
fi

[ -n "$text" ] || exit 0
printf '%s\n' "$text" > "$dir/item.txt"
qs ipc -p "$shell_dir" call wrayclast check "$cx" "$cy"

# Hyprland does not hand the pointer to a layer surface that appears under an
# idle cursor while the game holds it: the panel took no clicks until the
# pointer focus was recomputed (switching workspaces did it). Nudging the cursor
# once the panel is mapped makes the compositor look again.
if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && have hyprctl; then
    sleep 0.15
    hyprctl dispatch "hl.dsp.cursor.move({ x = $((cx + 1)), y = $cy })" >/dev/null
    hyprctl dispatch "hl.dsp.cursor.move({ x = $cx, y = $cy })" >/dev/null
fi
