#!/usr/bin/env bash
# lib-progress.sh — how far the running build is, and how long things took last time. Part of
# lib.sh; progress.sh draws the status bar from what this writes.
# shellcheck disable=SC2034,SC2154  # shares its variables with lib.sh and the scripts

# make image keeps a status file (STEAMLING_PROGRESS_FILE, exported to every step) that its status
# bar and `make status` read, and a per-host history of how long each step and each package took,
# which is where its time-left estimate comes from. Best effort throughout: no write here can fail
# a build, and outside make image the status writes do nothing.
: "${PROGRESS_DIR:=${BUILD_DIR}/progress}"
PROGRESS_HISTORY="${PROGRESS_DIR}/history-${SOC}"   # "<key> <seconds>": the last time each took

now_s() { printf '%(%s)T' -1; }
fmt_dur() {  # <seconds> -> 45s | 12m05s | 2h03m
  local s="${1:-0}"
  [[ "${s}" =~ ^[0-9]+$ ]] || s=0
  if [ "${s}" -lt 60 ]; then printf '%ds' "${s}"
  elif [ "${s}" -lt 3600 ]; then printf '%dm%02ds' $((s / 60)) $((s % 60))
  else printf '%dh%02dm' $((s / 3600)) $((s % 3600 / 60)); fi
}

# Files a root step writes here go back to whoever ran sudo: the next run's first steps run as them.
_progress_own() {
  [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_UID:-}" ] || return 0
  chown "${SUDO_UID}:${SUDO_GID:-${SUDO_UID}}" "$@" 2>/dev/null || true
}

# <file> <awk filter> <new lines>: rewrite a small state file in one rename, so a reader never
# sees half of it.
_progress_rewrite() {
  local f="$1" keep="$2" add="$3" tmp
  mkdir -p "${f%/*}" 2>/dev/null || return 0
  _progress_own "${f%/*}"
  tmp="$(mktemp "${f}.XXXXXX" 2>/dev/null)" || return 0
  if { [ ! -f "${f}" ] || awk "${keep}" "${f}"; printf '%s' "${add}"; } > "${tmp}" 2>/dev/null \
     && chmod 644 "${tmp}" && mv -f "${tmp}" "${f}"; then
    _progress_own "${f}"
  else
    rm -f "${tmp}"
  fi
  return 0
}

progress_set() {  # <KEY> <value> [<KEY> <value> ...]: update the running build's status file
  local f="${STEAMLING_PROGRESS_FILE:-}" keys="" add="" k v
  [ -n "${f}" ] || return 0
  while [ "$#" -ge 2 ]; do
    k="$1"; v="${2//$'\n'/ }"; shift 2
    keys+="${keys:+|}${k}"; add+="${k}=${v}"$'\n'
  done
  _progress_rewrite "${f}" "!/^(${keys})=/" "${add}"
}
progress_detail() { progress_set P_DETAIL "$*"; }

hist_get() {  # <key> -> seconds it took last time; nothing when it never ran here
  [ -f "${PROGRESS_HISTORY}" ] || return 0
  awk -v k="$1" '$1 == k && $2 ~ /^[0-9]+$/ { v = $2 } END { if (v != "") print v }' \
    "${PROGRESS_HISTORY}" 2>/dev/null || true
}
hist_set() {  # <key> <seconds>
  [[ "$2" =~ ^[0-9]+$ ]] || return 0
  _progress_rewrite "${PROGRESS_HISTORY}" "\$1 != \"$1\"" "$1 $2"$'\n'
}

# How long one package should take to build: its own last build here, else a guess - an arch=any
# package only lays out files, anything else compiles (several times slower under qemu).
pkg_estimate() {  # <package dir name> <any|native> -> "<seconds> <1 when guessed>"
  local h; h="$(hist_get "pkg.$1")"
  if [ -n "${h}" ]; then printf '%s 0\n' "${h}"; return 0; fi
  case "$2:$(uname -m)" in
    any:*) printf '60 1\n' ;;
    *:aarch64) printf '300 1\n' ;;
    *) printf '1200 1\n' ;;
  esac
}
