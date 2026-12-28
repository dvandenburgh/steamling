#!/bin/sh
# /usr/bin/heroic. Nothing in game mode tells a program how large the screen is, so Heroic drew
# itself as for a monitor, with tiny text. It gets the scale desktop mode would give it: 1.5 on a
# screen of 1080 lines. In desktop mode it finds that out by itself.
if [ -n "${GAMESCOPE_WAYLAND_DISPLAY:-}" ]; then
  for modes in "${STEAMLING_DRM:-/sys/class/drm}"/card*-DSI-*/modes; do
    IFS=x read -r width height 2>/dev/null < "${modes}" || continue
    height=${height%%[!0-9]*}
    [ "${width:-0}" -gt 0 ] && [ "${height:-0}" -gt 0 ] || continue
    [ "${width}" -lt "${height}" ] && height=${width} # the panel is mounted on its side
    percent=$((height * 100 / 720))
    [ "${percent}" -le 100 ] && break
    set -- "--force-device-scale-factor=$((percent / 100)).$(printf '%02d' $((percent % 100)))" "$@"
    break
  done
fi
exec "${STEAMLING_HEROIC:-/opt/heroic/heroic}" "$@"
