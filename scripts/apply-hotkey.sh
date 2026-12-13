#!/usr/bin/env bash
# Make the compositor use the hotkey just saved to config.json ($1, e.g.
# "CTRL + D"). On Hyprland the config reads it from config.json (see README), so
# a reload is enough. Elsewhere `wrayclast tray` follows config.json and rebinds
# it itself (swaymsg on Sway, the GlobalShortcuts portal on KDE and others).
set -u
if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && command -v hyprctl >/dev/null 2>&1; then
    hyprctl reload >/dev/null
fi
