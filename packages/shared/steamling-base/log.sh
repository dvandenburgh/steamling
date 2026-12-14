# shellcheck shell=sh
# log.sh — sourced by Steamling's shell scripts (sh or bash): the steps a script runs that may fail
# without stopping it, but whose failure must not disappear either.
#
#   try <command...>          run it; if it fails, log the exit code and what it printed to
#                             stderr to the journal under the script's name, and carry on
#   try write <file> <text>   the same for writing one line to a file (sysfs knobs, state files)
#
# Find what failed with `journalctl -t <script name>`. stdout is passed through untouched, so
# `x="$(try cmd)"` works. The command runs in a subshell: use it for programs and file writes,
# not for shell functions that set variables.
#
# Keep using `2>/dev/null || true` for probes whose failure is an answer (a service that isn't
# running, an optional file that isn't there): logging those would bury the real failures.

write() { printf '%s\n' "$2" > "$1"; }

try() {
  # stdout goes straight out through fd 3; only stderr is captured. && || keeps set -e out of it.
  { _try_err="$( { "$@" 2>&1 1>&3 3>&-; } )" && _try_rc=0 || _try_rc=$?; } 3>&1
  [ "${_try_rc}" -eq 0 ] && return 0
  _try_msg="'$*' failed (exit ${_try_rc})${_try_err:+: ${_try_err}}"
  logger -t "${STEAMLING_LOG_TAG:-${0##*/}}" -p user.warning -- "${_try_msg}" 2>/dev/null \
    || printf '%s: %s\n' "${STEAMLING_LOG_TAG:-${0##*/}}" "${_try_msg}" >&2
  return 0
}
