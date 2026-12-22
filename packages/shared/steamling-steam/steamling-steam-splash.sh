#!/bin/bash
# steamling-steam-splash.sh <WxH> -- <steam command...>: the shell version of steamling-steam-splash
# (steamlingd), which steamling-steam falls back to for the start after one where that never got
# Steam running. Plays the boot animation until Big Picture is up, runs Steam, and once Steam exits
# stops whatever it left running, so gamescope can close and the session bring Steam back.
#
# Under gamescope -e only windows with a Steam app id can take focus, and nothing is focused until
# GAMESCOPECTRL_BASELAYER_APPID names one. So the window is tagged STEAM_GAME=769 (Steam's own id)
# and the base layer claimed if free; Big Picture is also 769 and maps later, so it outranks the
# splash by map order and the watcher reaps ffplay once another 769 window exists.
set -u

TAG=steamling-steam-splash
THEME=/usr/share/plymouth/themes/steamling
WATERMARK="${THEME}/watermark.png"
WINDOW_NAME=steamling-steam-splash
STEAM_APPID=769

SIZE="${1:-}"; shift || true
[ "${1:-}" = "--" ] && shift
if [ -z "${SIZE}" ] || [ $# -eq 0 ]; then
  echo "usage: ${TAG} <WxH> -- <command...>" >&2
  exit 2
fi

_t="${EPOCHREALTIME//[!0-9]/}"
T0="${STEAMLING_STEAM_T0:-$(( _t / 1000 ))}"

# two-step draws the watermark DeviceScale-times its size, placed by truncated logical-pixel maths,
# on its BackgroundStartColor, and its throbber frames centred on the animation alignment; read
# all of it back so the boot animation carries on in the same place once gamescope has the panel.
# Unset alignments take two-step's defaults; a missing DeviceScale falls back to 1 (never off-screen).
ply_key() {  # <key> <file>: plymouth allows spaces around the "=", so this does too
  sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*\(.*[^[:space:]]\)[[:space:]]*$/\1/p" "$2" 2>/dev/null \
    | tail -n 1
}
num_or() { [[ "$1" =~ ^[0-9]*\.?[0-9]+$ ]] && printf '%s' "$1" || printf '%s' "$2"; }
SCALE="$(ply_key DeviceScale /etc/plymouth/plymouthd.conf)"
[[ "${SCALE}" =~ ^[1-9]$ ]] || SCALE=1
HALIGN="$(num_or "$(ply_key WatermarkHorizontalAlignment "${THEME}/steamling.plymouth")" 1.0)"
VALIGN="$(num_or "$(ply_key WatermarkVerticalAlignment "${THEME}/steamling.plymouth")" 0.5)"
THALIGN="$(num_or "$(ply_key HorizontalAlignment "${THEME}/steamling.plymouth")" 0.5)"
TVALIGN="$(num_or "$(ply_key VerticalAlignment "${THEME}/steamling.plymouth")" 0.5)"
BG="$(ply_key BackgroundStartColor "${THEME}/steamling.plymouth")"
[[ "${BG}" =~ ^0x[0-9A-Fa-f]{6}$ ]] || BG=0x202126

mark() {
  local t="${EPOCHREALTIME//[!0-9]/}" msg
  local ms=$(( t / 1000 - T0 ))
  printf -v msg '+%d.%03ds: %s' $(( ms / 1000 )) $(( ms % 1000 )) "$*"
  echo "[${TAG}] ${msg}" >&2
  logger -t "${TAG}" -- "${msg}" 2>/dev/null || true
}

# GAMESCOPE_FOCUSABLE_WINDOWS is [window, appid, pid] triplets: steam_ids prints the Steam windows
# in the xprop lines on its input that pid $1 (the splash) doesn't own.
steam_ids() {
  awk -F'[=,]' -v app="${STEAM_APPID}" -v me="$1" \
    '{ for (i = 3; i + 1 <= NF; i += 3) if ($i + 0 == app && $(i + 1) + 0 != me) print $(i - 1) + 0 }'
}
# The same for the list as it is now; 2 = the X connection is gone.
steam_windows() {
  local list
  list="$(xprop -root -notype GAMESCOPE_FOCUSABLE_WINDOWS 2>/dev/null)" || return 2
  printf '%s\n' "${list}" | steam_ids "$1"
}

# Whether one of the given windows is as big as the X screen. Steam maps its window before it has
# its final size, and gamescope showed it scaled into the middle of the screen until it resized.
fills_screen() {
  /usr/lib/steamling/steamling-x-window-size "$@" 2>/dev/null |
    awk '$1 == "screen" { w = $2; h = $3; next } w && $2 == w && $3 == h { found = 1 } END { exit !found }'
}

# User services started from here on (KDE's file picker portal, which game mode's portals use)
# need Steam's X display; without it the portal backend aborted at its first start. Set before
# anything below can start the portal. xcb: the user manager can still hold the desktop's
# WAYLAND_DISPLAY from an earlier desktop session. steamling-steam takes both back on its way out.
systemctl --user set-environment DISPLAY="${DISPLAY:-}" QT_QPA_PLATFORM=xcb 2>/dev/null \
  || mark "couldn't give user services the display"
systemctl --user reset-failed plasma-xdg-desktop-portal-kde.service 2>/dev/null || :

if [ -r "${WATERMARK}" ] && command -v ffplay >/dev/null 2>&1 && command -v xprop >/dev/null 2>&1; then
  # The still ends after one frame; overlay's default eof_action=repeat keeps it on screen.
  # SDL_VIDEODRIVER=x11: the app-id tag is an X property. -fs, not -x/-y: gamescope fits it.
  # format=rgb: the default yuv420 path shifts the ground colour and smears thin lines.
  # Plymouth stops drawing the moment the session takes the panel, and Steam needs a good while
  # after that to show anything, so the theme's own frames keep playing here: the same 30 a
  # second plymouth draws them at, looped, over the still. A theme without frames shows the still.
  rate=1
  [ -r "${THEME}/throbber-0001.png" ] && rate=30
  graph="color=c=${BG}:s=${SIZE}:r=${rate},format=rgb24[bg];"
  graph+="movie=${WATERMARK},scale=iw*${SCALE}:ih*${SCALE}:flags=bilinear[wm];"
  graph+="[bg][wm]overlay=format=rgb"
  graph+=":x=${SCALE}*trunc((W-w)/${SCALE}*${HALIGN}):y=${SCALE}*trunc((H-h)/${SCALE}*${VALIGN})"
  if [ "${rate}" = 30 ]; then
    graph+="[still];movie=filename=${THEME}/throbber-%04d.png:f=image2:loop=0,setpts=N/${rate}/TB,"
    graph+="scale=iw*${SCALE}:ih*${SCALE}:flags=bilinear[frames];[still][frames]overlay=format=rgb"
    graph+=":x=${SCALE}*trunc(W/${SCALE}*${THALIGN}-w/${SCALE}/2):y=${SCALE}*trunc(H/${SCALE}*${TVALIGN}-h/${SCALE}/2)"
  fi

  # Steam's own start-up movie is made for the Steam Deck's screen and plays small inside its
  # window on any other size, so Steam gets ours instead: the same picture as this splash, one
  # 2 s loop of the throbber, at this screen's size. Steam reads it from its uioverrides folder
  # (where start-up movie tools put theirs too) when it starts, so it is made in the background
  # and a new one shows from the next start. A movie someone put there themselves is left alone,
  # and so is the spot after they deleted ours: the marker says what we wrote.
  startup_movie() {
    local dir="${HOME}/.local/share/Steam/config/uioverrides/movies" movie marker key tmp
    movie="${dir}/deck_startup.webm"; marker="${dir}/.steamling-startup-movie"
    key="1 $(printf '%s' "${graph}" | sha256sum | cut -c1-16)"
    if [ -e "${marker}" ]; then
      [ -e "${movie}" ] || return 0
      [ "$(sha256sum < "${movie}" | cut -c1-64)" = "$(sed -n 2p "${marker}")" ] || return 0
      [ "$(sed -n 1p "${marker}")" != "${key}" ] || return 0
    elif [ -e "${movie}" ]; then
      return 0
    fi
    mkdir -p "${dir}" && tmp="$(mktemp "${dir}/.startup.XXXXXX.webm")" || return 0
    if nice -n 10 ffmpeg -hide_banner -loglevel error -nostats -y -f lavfi -i "${graph}" -t 2 -an \
         -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -row-mt 1 -crf 30 -b:v 0 \
         -pix_fmt yuv420p "${tmp}" </dev/null && [ -s "${tmp}" ]; then
      chmod 644 "${tmp}"; mv -f "${tmp}" "${movie}"
      printf '%s\n%s\n' "${key}" "$(sha256sum < "${movie}" | cut -c1-64)" > "${marker}"
      mark "made Steam's start-up movie (${SIZE}); it shows from the next start"
    else
      rm -f "${tmp}"
      mark "couldn't make Steam's start-up movie"
    fi
  }
  ( ( startup_movie ) & )

  # Double fork: Steam (exec'd below) never reaps inherited children, so orphan these to
  # gamescopereaper rather than leave zombies under Steam.
  ( (
    SDL_VIDEODRIVER=x11 ffplay -hide_banner -loglevel error -nostats \
      -fs -noborder -an -sn -window_title "${WINDOW_NAME}" -f lavfi -i "${graph}" \
      >/dev/null 2>&1 &
    splash_pid=$!

    for _ in $(seq 1 50); do
      kill -0 "${splash_pid}" 2>/dev/null || exit 0
      xprop -name "${WINDOW_NAME}" -f STEAM_GAME 32c -set STEAM_GAME "${STEAM_APPID}" 2>/dev/null && break
      sleep 0.2
    done
    # A Steam that is already up owns the base layer.
    if ! xprop -root GAMESCOPECTRL_BASELAYER_APPID 2>/dev/null | grep -q '= [0-9]'; then
      xprop -root -f GAMESCOPECTRL_BASELAYER_APPID 32c -set GAMESCOPECTRL_BASELAYER_APPID "${STEAM_APPID}" 2>/dev/null || true
    fi
    mark "splash up (pid ${splash_pid})"

    # No timeout until Steam has a window: a stuck Steam update should keep the splash, not go
    # black. Steam takes a good while to map one, and the CPU is busiest then, so this waits on X
    # rather than polling: xprop -spy prints the window list now and again each time it changes.
    # The timed read still checks once a second that the splash is up.
    coproc SPY { exec xprop -spy -root -notype GAMESCOPE_FOCUSABLE_WINDOWS 2>/dev/null; }
    spy_pid="${SPY_PID}" spy_fd="${SPY[0]}"
    while kill -0 "${splash_pid}" 2>/dev/null; do
      if IFS= read -r -t 1 line <&"${spy_fd}"; then
        [ -n "$(printf '%s\n' "${line}" | steam_ids "${splash_pid}")" ] && break
      elif [ $? -le 128 ]; then
        break  # xprop has gone, and with it the X connection
      fi
    done
    kill "${spy_pid}" 2>/dev/null || true
    wait "${spy_pid}" 2>/dev/null || true
    # Once Steam has a window, the splash stays until the window fills the screen and has had half
    # a second to draw, or 8 s have passed, so a window that never matches can't hold it up.
    seen=""
    while kill -0 "${splash_pid}" 2>/dev/null; do
      windows="$(steam_windows "${splash_pid}")" || break
      if [ -n "${windows}" ]; then
        if [ -z "${seen}" ]; then
          seen="${SECONDS}"
          mark "Steam window mapped; waiting for it to fill the screen"
        fi
        # shellcheck disable=SC2086  # one window id per word
        if fills_screen ${windows}; then
          sleep 0.5
          mark "Steam window fills the screen; dropping the splash"
          kill "${splash_pid}" 2>/dev/null || true
          break
        fi
        if (( SECONDS - seen >= 8 )); then
          mark "Steam window didn't fill the screen within 8 s; dropping the splash anyway"
          kill "${splash_pid}" 2>/dev/null || true
          break
        fi
      fi
      sleep 0.25
    done
    wait "${splash_pid}" 2>/dev/null
  ) & )
else
  mark "splash skipped (need ${WATERMARK}, ffplay, xprop)"
fi

# Steam's screen reader is orca, started by SteamOS Manager as orca.service, which reads the
# display to watch from this file, as Valve's session writes it. Steam's X display is ours.
rt="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
if printf 'DISPLAY=%s\nGAMESCOPE_WAYLAND_DISPLAY=%s\nXDG_CURRENT_DESKTOP=gamescope\n' \
     "${DISPLAY:-}" "${GAMESCOPE_WAYLAND_DISPLAY:-}" >"${rt}/gamescope-environment.new" 2>/dev/null; then
  mv -f "${rt}/gamescope-environment.new" "${rt}/gamescope-environment"
fi

# gamescopereaper (our parent) is a subreaper and only exits once every process under it has, so
# anything Steam leaves behind when it quits (Wine's winedevice.exe and wineserver from a Proton
# game, say) is reparented to it and holds gamescope open: a Steam restart for a client update or
# a channel switch then sat on "Shutting down" for good. So Steam runs as our child, and when it
# is gone the reaper's other children get TERM, then KILL after 3 s.
"$@" &
steam_pid=$!
trap 'kill -TERM "${steam_pid}" 2>/dev/null' TERM INT HUP
while :; do
  wait "${steam_pid}"; rc=$?
  kill -0 "${steam_pid}" 2>/dev/null || break   # still running: a signal cut the wait short
done
reaper="${PPID}"
# Zombies are already dead; the reaper collects them.
leftovers() { ps -o pid=,stat= --ppid "${reaper}" | awk -v me="$$" '$2 !~ /^Z/ && $1 != me { print $1 }'; }
left="$(leftovers)"
if [ -n "${left}" ]; then
  mark "Steam exited (${rc}); stopping what it left running: $(echo ${left})"
  # Orphans of what dies here land on the reaper too, so each pass catches the next level.
  for i in $(seq 1 30); do
    left="$(leftovers)"
    [ -n "${left}" ] || break
    if [ "${i}" -lt 30 ]; then kill -TERM ${left} 2>/dev/null; else kill -KILL ${left} 2>/dev/null; fi
    sleep 0.1
  done
fi
exit "${rc}"
