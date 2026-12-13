#!/usr/bin/env bash
# Hotkey entry point (bound in Hyprland while the game has focus).
# 1. Ask the game to copy the hovered item with its advanced text (Ctrl+Alt+C:
#    mod tiers and roll ranges).
# 2. Wait for the clipboard to change, save the text for the shell.
# 3. Tell the shell to open the panel at the cursor.
# The clipboard is restored afterwards so the hotkey does not eat what was there.
set -u

dir="${XDG_RUNTIME_DIR:-/tmp}/wrayclast"
mkdir -p "$dir"
shell_dir="$(cd "$(dirname "$0")/../shell" && pwd)"

before="$(wl-paste -n 2>/dev/null || true)"
read -r cx cy < <(hyprctl cursorpos | tr -d ',')

hyprctl dispatch 'hl.dsp.send_shortcut({ mods = "CTRL ALT", key = "C" })' >/dev/null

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
