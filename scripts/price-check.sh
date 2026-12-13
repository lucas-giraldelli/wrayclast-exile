#!/usr/bin/env bash
# Hotkey entry point: bind it to Ctrl+D in your compositor, active while the game
# has focus.
# 1. Ask the game to copy the hovered item with its advanced text (Ctrl+Alt+C:
#    mod tiers and roll ranges).
# 2. Wait for the clipboard to change, save the text for the shell.
# 3. Tell the shell to open the panel at the cursor.
# The clipboard is restored afterwards so the hotkey does not eat what was there.
#
# Works on any compositor with layer-shell (KDE, Sway, niri, Hyprland...). The
# game runs under Xwayland, so the CLI reads the pointer and presses the keys
# through X11 (XTEST), with no compositor tool needed. On Hyprland, hyprctl is
# used instead (WRAYCLAST_BACKEND=x11 forces the portable path anywhere).
set -u

dir="${XDG_RUNTIME_DIR:-/tmp}/wrayclast"
mkdir -p "$dir"
root="$(cd "$(dirname "$0")/.." && pwd)"
shell_dir="$root/shell"
have() { command -v "$1" >/dev/null 2>&1; }

# the CLI: $WRAYCLAST_CLI, the "cli" set in the config, an installed release
# (bin/ next to scripts/), a local build, or PATH
config="${XDG_CONFIG_HOME:-$HOME/.config}/wrayclast/config.json"
cli="${WRAYCLAST_CLI:-}"
if [ -z "$cli" ] && [ -f "$config" ]; then
    cli="$(sed -n 's/.*"cli"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$config" | head -n1)"
fi
if [ -z "$cli" ] && [ -x "$root/bin/wrayclast" ]; then
    cli="$root/bin/wrayclast"
fi
if [ -z "$cli" ] && [ -x "$root/cli/target/release/wrayclast" ]; then
    cli="$root/cli/target/release/wrayclast"
fi
cli="${cli:-wrayclast}"

backend="${WRAYCLAST_BACKEND:-}"
if [ -z "$backend" ]; then
    if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && have hyprctl; then
        backend=hyprland
    else
        backend=x11
    fi
fi

cursor() {
    case "$backend" in
        hyprland) hyprctl cursorpos | tr -d ',' ;;
        *) "$cli" cursor 2>/dev/null || echo "0 0" ;;
    esac
}

copy_item() {
    case "$backend" in
        hyprland)
            hyprctl dispatch 'hl.dsp.send_shortcut({ mods = "CTRL ALT", key = "C" })' >/dev/null
            ;;
        *)
            "$cli" copy-item && return
            if have ydotool; then
                # 29 = left Ctrl, 56 = left Alt, 46 = C (Linux input event codes)
                ydotool key 29:1 56:1 46:1 46:0 56:0 29:0
            else
                echo "price-check: could not send Ctrl+Alt+C to the game" >&2
                exit 1
            fi
            ;;
    esac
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
if [ "$backend" = hyprland ]; then
    sleep 0.15
    hyprctl dispatch "hl.dsp.cursor.move({ x = $((cx + 1)), y = $cy })" >/dev/null
    hyprctl dispatch "hl.dsp.cursor.move({ x = $cx, y = $cy })" >/dev/null
fi
