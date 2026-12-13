#!/usr/bin/env bash
# Make the compositor use the hotkey just saved to config.json ($1, e.g.
# "CTRL + D"). On Hyprland the config reads it from config.json (see README), so
# a reload is enough. Elsewhere the compositor's own shortcut settings hold it.
set -u
if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && command -v hyprctl >/dev/null 2>&1; then
    hyprctl reload >/dev/null
else
    notify-send "Wrayclast Exile" "Bind scripts/price-check.sh to ${1:-the new hotkey} in your compositor's shortcut settings." 2>/dev/null || true
fi
