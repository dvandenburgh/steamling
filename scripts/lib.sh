#!/usr/bin/env bash
# Shared helpers for steamling build scripts. Source this first:
#   source "$(dirname "$0")/lib.sh"
# It resolves STEAMLING_ROOT, loads config/steamling.conf, and defines utilities.

# Every script sources this file, and most of what it sets is for them, not for this file, so
# "assigned but unused" is noise here.
# shellcheck disable=SC2034
set -euo pipefail

# --- locate project root (parent of scripts/) ------------------------------
_lib_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STEAMLING_ROOT="$(cd "${_lib_dir}/.." && pwd)"
export STEAMLING_ROOT

# Your own settings first (config/local.conf, never committed): steamling.conf only fills in
# what's still unset, so anything there wins. config/local.conf.example says what goes in it.
# The command line beats both: a value already set when we get here (build.sh's --device, or
# DEVICE=... make image) is put back after local.conf, which would otherwise overwrite it.
if [ -f "${STEAMLING_ROOT}/config/local.conf" ]; then
  _lc_keep=()
  while IFS= read -r _lc_name; do
    [ -n "${!_lc_name+x}" ] && _lc_keep+=("${_lc_name}=${!_lc_name}")
  done < <(sed -nE 's/^[[:space:]]*(export[[:space:]]+)?([A-Za-z_][A-Za-z0-9_]*)=.*/\2/p' \
             "${STEAMLING_ROOT}/config/local.conf")
  source "${STEAMLING_ROOT}/config/local.conf"
  for _lc_kv in "${_lc_keep[@]}"; do printf -v "${_lc_kv%%=*}" '%s' "${_lc_kv#*=}"; done
  unset _lc_keep _lc_name _lc_kv
fi
# shellcheck source=../config/steamling.conf
source "${STEAMLING_ROOT}/config/steamling.conf"
# STEAMLING_BASE_SNAPSHOT=live builds straight from Arch Linux ARM's own repos, nothing frozen: ":="
# can't take an empty value from local.conf or the environment, so "live" is how you say none.
# STEAMLING_BASE_LIVE carries the choice through sudo, where an empty value would pin it again.
if [ "${STEAMLING_BASE_SNAPSHOT}" = live ] || [ "${STEAMLING_BASE_LIVE:-}" = 1 ]; then
  STEAMLING_BASE_SNAPSHOT=""
  export STEAMLING_BASE_LIVE=1
  # A cut base also pins the rootfs tarball to its own dated copy (make snapshot); live starts
  # from ALARM's latest instead. A tarball you chose yourself is left alone.
  case "${STEAMLING_ALARM_TARBALL_URL}" in
    "${STEAMLING_BASE_URL}"/*)
      ALARM_TARBALL=ArchLinuxARM-aarch64-latest.tar.gz
      STEAMLING_ALARM_SHA256=""
      STEAMLING_ALARM_TARBALL_URL="${ALARM_MIRROR}/${ALARM_TARBALL}" ;;
  esac
fi
# STEAMLING_BASE_URL is where a frozen base's pacman repo is hosted (it serves <repo>.db),
# not Arch Linux ARM's tarball. Pointing it there 404s halfway through, so say so up front.
case "${STEAMLING_BASE_URL:-}" in
  *.tar.gz|*.tar.xz|*.tar|*os.archlinuxarm.org*)
    printf 'error STEAMLING_BASE_URL=%s is not a frozen base. To build from live Arch Linux ARM,\n' "${STEAMLING_BASE_URL}" >&2
    printf '      remove that line and set STEAMLING_BASE_SNAPSHOT=live in config/local.conf instead.\n' >&2
    exit 1 ;;
esac

# --- device profile + per-SoC kernel pins -----------------------------------
# The device profile (devices/<name>/profile.conf) declares what differs per family: SoC,
# boot style, kernel cmdline, GPU sensor. It sets SOC, which selects the per-SoC kernel tree
# and its source pins (kernel/<soc>/kernel.conf).
if [ ! -f "${STEAMLING_ROOT}/devices/${DEVICE}/profile.conf" ]; then
  printf 'error: unknown DEVICE=%s — available: %s\n' \
    "${DEVICE}" "$(ls "${STEAMLING_ROOT}/devices" 2>/dev/null | tr '\n' ' ')" >&2
  exit 1
fi
# Profile defaults that derive from the profile's own keys, so they run after it; a profile
# sets any of them to override. The SoC-neutral ones live in config/steamling.conf instead,
# because a profile expands them (ROOT_LABEL in its cmdline) while it is being sourced, so a
# profile overrides those with a plain X=value.
profile_defaults() {
  : "${KERNEL_CMDLINE:=${KERNEL_CMDLINE_ROOT} ${KERNEL_CMDLINE_EXTRA}}"
  : "${DEVICE_BSP_PKG:=steamling-bsp-${SOC}}"
  : "${DEVICE_META_PKG:=steamling-device-${SOC}}"
  : "${KERNEL_PKG:=linux-steamling-${SOC}}"
}
# shellcheck source=/dev/null  # picked per device at run time
source "${STEAMLING_ROOT}/devices/${DEVICE}/profile.conf"
profile_defaults
# shellcheck source=/dev/null  # picked per device at run time
source "${STEAMLING_ROOT}/kernel/${SOC}/kernel.conf"
# Per-SoC userspace compiler tuning: the tuned packages/soc PKGBUILDs read these
# (build-packages.sh injects them into every packages/soc makepkg environment).
# shellcheck source=/dev/null  # picked per device at run time
source "${STEAMLING_ROOT}/devices/${DEVICE}/tuning.conf"

# Paths derived from the profile (must come after it):
: "${DEVICE_DIR:=${STEAMLING_ROOT}/devices/${DEVICE}}"
: "${KERNEL_DIR:=${STEAMLING_ROOT}/kernel/${SOC}}"
: "${ROCKNIX_DEVICE_DIR:=${ROCKNIX_PROJECT_DIR}/devices/${ROCKNIX_SOC:-}}"
# The SoC's pacman repo ([steamling]) and the shared one ([steamling-shared]), kept from when
# Steamling built several chips: handhelds already point at both.
: "${LOCALREPO_DIR:=${BUILD_DIR}/localrepo/${SOC}}"
: "${LOCALREPO_SHARED_DIR:=${BUILD_DIR}/localrepo/shared}"
# Publish staging area (stage-repo.sh): a mirror of the LIVE repo with only the
# intended packages swapped in — publish-repo.sh publishes THIS, never the
# raw localrepo (which parallel sessions fill with unvalidated builds).
: "${STAGE_DIR:=${BUILD_DIR}/stage/${SOC}}"
# Where the published repos can be read, for the publish tools: STEAMLING_REPO_URL once set,
# or GitHub's download address while the first publish is still being made. Images only get
# a [steamling] stanza from STEAMLING_REPO_URL itself.
STEAMLING_REPO_PUBLIC="${STEAMLING_REPO_URL:-${STEAMLING_REPO_GITHUB:+https://github.com/${STEAMLING_REPO_GITHUB}/releases/download}}"
# Steamling's own copies of the files packages download from the Arch Linux Archive
# (publish-sources.sh uploads them, build-packages.sh reads them before makepkg does).
STEAMLING_SOURCES_URL="${STEAMLING_SOURCES_URL:-${STEAMLING_REPO_GITHUB:+https://github.com/${STEAMLING_REPO_GITHUB}/releases/download/sources}}"

# Which repo tree stage-repo.sh/publish-repo.sh operate on: the per-SoC
# [steamling] tree (default) or the SoC-neutral [steamling-shared] tree
# (make stage-shared / publish-shared). The db filename must equal the repo
# tag, hence REPO_NAME drives both the stanza and the *.db names.
: "${STEAMLING_REPO_SCOPE:=soc}"
if [ "${STEAMLING_REPO_SCOPE}" = "shared" ]; then
  REPO_NAME="steamling-shared"; REPO_SEG="shared"
  REPO_LOCALREPO_DIR="${LOCALREPO_SHARED_DIR}"
  REPO_STAGE_DIR="${BUILD_DIR}/stage/shared"
else
  REPO_NAME="steamling"; REPO_SEG="${SOC}"
  REPO_LOCALREPO_DIR="${LOCALREPO_DIR}"
  REPO_STAGE_DIR="${STAGE_DIR}"
fi
# Per-SoC kernel + image outputs, so switching families never forces a kernel rebuild
# or mixes one family's out/ with another's. (build/cache and build/rootfs stay shared:
# the cache is SoC-neutral downloads, the rootfs is wiped by bootstrap.sh on every build.)
: "${KERNEL_BUILD_DIR:=${BUILD_DIR}/kernel/${SOC}}"
: "${IMAGE_DIR:=${BUILD_DIR}/image/${SOC}}"

# --- logging ---------------------------------------------------------------
_c_blue=$'\033[1;34m'; _c_grn=$'\033[1;32m'; _c_yel=$'\033[1;33m'
_c_red=$'\033[1;31m';  _c_rst=$'\033[0m'
log()  { printf '%s==>%s %s\n'  "$_c_blue" "$_c_rst" "$*"; }
ok()   { printf '%s ok%s %s\n'  "$_c_grn"  "$_c_rst" "$*"; }
warn() { printf '%swarn%s %s\n' "$_c_yel"  "$_c_rst" "$*" >&2; }
die()  { printf '%serror%s %s\n' "$_c_red" "$_c_rst" "$*" >&2; exit 1; }

# --- guards ----------------------------------------------------------------
need_root() { [ "$(id -u)" -eq 0 ] || die "must run as root (chroot/mount needed): try 'sudo make $1'"; }
need_linux() { [ "$(uname -s)" = "Linux" ] || die "the image build must run on a Linux host (current: $(uname -s)). Use a Linux box or container."; }
have()     { command -v "$1" >/dev/null 2>&1; }
need_tool(){ have "$1" || die "missing required tool: $1"; }

# --- on/off knobs ------------------------------------------------------------
# The switches take 1/on/yes/true and 0/off/no/false in any case. Anything else dies: a typo like
# SD_SSH=1 used to read as "off" and only showed up as a refused login on the device.
onoff() {  # <name> <value> -> "on" or "off"
  case "${2,,}" in
    1|on|yes|y|true) printf on ;;
    0|off|no|n|false|"") printf off ;;
    *) die "$1='$2': expected on or off (1/0, yes/no and true/false work too)" ;;
  esac
}
# SSH=1 is the short spelling of SD_SSH=on (make image SSH=1, ./build.sh --ssh) and wins when both
# are set. A non-boolean SSH (some shells export it as a command name) is not ours: it is ignored.
case "${SSH:-}" in
  "") SD_SSH="$(onoff SD_SSH "${SD_SSH}")" ;;
  *)
    case "${SSH,,}" in
      1|0|on|off|y|n|yes|no|true|false) SD_SSH="$(onoff SSH "${SSH}")" ;;
      *) warn "ignoring SSH='${SSH}' (not on/off); SD_SSH=${SD_SSH} decides"
         SD_SSH="$(onoff SD_SSH "${SD_SSH}")" ;;
    esac ;;
esac

# --- reading the config ----------------------------------------------------
# A variable as one family's build resolves it (local.conf, steamling.conf, its profile, the defaults), in a
# clean environment: everything assigns with ":=", so the selected DEVICE's values would win.
profile_get() {  # $1 = devices/<soc> dir, $2 = variable name
  env -i STEAMLING_ROOT="${STEAMLING_ROOT}" bash -c "$(declare -f profile_defaults)"'
    { [ ! -f "${STEAMLING_ROOT}/config/local.conf" ] || . "${STEAMLING_ROOT}/config/local.conf"; } &&
    . "${STEAMLING_ROOT}/config/steamling.conf" && . "$1/profile.conf" && profile_defaults && printf "%s" "${!2:-}"' sh "$1" "$2"
}

# awk $1, not sed 's/#.*//': sed keeps the whitespace before an inline comment and
# pacman then can't match the name.
read_pkglist() {
  awk '{ sub(/#.*/, ""); if ($1 != "") print $1 }' "$1"
}

# --- the rest of the library -------------------------------------------------
# By subject, all of it loaded for every script: nothing below runs until it's called.
source "${_lib_dir}/lib-chroot.sh"     # mounting, unmounting and running inside a chroot
source "${_lib_dir}/lib-base.sh"       # the Arch Linux ARM base: its tarball and pacman.conf
source "${_lib_dir}/lib-packages.sh"   # which packages there are, their order, which are stale
source "${_lib_dir}/lib-progress.sh"   # the status file and the time each step took before
