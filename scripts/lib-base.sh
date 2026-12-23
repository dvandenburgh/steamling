#!/usr/bin/env bash
# lib-base.sh — the Arch Linux ARM base everything installs from: its rootfs tarball, and the
# pacman.conf that points at the frozen copy or at ALARM itself. Part of lib.sh.
# shellcheck disable=SC2034,SC2154  # shares its variables with lib.sh and the scripts

# Fetch + verify the ALARM base tarball into CACHE_DIR. One implementation for
# bootstrap.sh (rootfs) and build-packages.sh (build chroot), so the two bases cannot diverge.
fetch_alarm_tarball() {
  local tarball="${CACHE_DIR}/${ALARM_TARBALL}" md5=""
  mkdir -p "${CACHE_DIR}"
  # Unpinned: ALARM's rolling "latest" keeps its name when it moves, so the cached copy is
  # checked against the .md5 ALARM publishes beside it and fetched again when it differs.
  if [ -z "${STEAMLING_ALARM_SHA256}" ]; then
    md5="$(curl -fsSL --retry 3 "${STEAMLING_ALARM_TARBALL_URL}.md5" 2>/dev/null | awk 'NR==1{print $1}')"
    if [ -z "${md5}" ]; then
      warn "could not read ${STEAMLING_ALARM_TARBALL_URL}.md5 — using the tarball as is"
    elif [ -f "${tarball}" ] && ! echo "${md5}  ${tarball}" | md5sum -c - >/dev/null 2>&1; then
      log "ALARM has published a new ${ALARM_TARBALL}; replacing the cached copy"
      rm -f "${tarball}"
    fi
  fi
  if [ ! -f "${tarball}" ]; then
    log "downloading ALARM rootfs: ${STEAMLING_ALARM_TARBALL_URL}"
    # Into a .part first, so an interrupted download never sits in the cache under the real name.
    curl -fL --retry 3 -o "${tarball}.part" "${STEAMLING_ALARM_TARBALL_URL}" || die "ALARM rootfs download failed"
    mv -f "${tarball}.part" "${tarball}"
  else
    log "using cached ALARM rootfs: ${tarball}"
  fi
  if [ -n "${STEAMLING_ALARM_SHA256}" ]; then
    echo "${STEAMLING_ALARM_SHA256}  ${tarball}" | sha256sum -c - >/dev/null \
      || { rm -f "${tarball}"; die "ALARM tarball sha256 mismatch — refusing to build; removed the cached copy, run again to download it afresh (if it fails again, check STEAMLING_ALARM_SHA256)"; }
    ok "ALARM tarball checksum verified"
  else
    if [ -n "${md5}" ]; then
      echo "${md5}  ${tarball}" | md5sum -c - >/dev/null \
        || die "ALARM tarball does not match ${STEAMLING_ALARM_TARBALL_URL}.md5 (truncated download?) — delete ${tarball} and retry"
      ok "ALARM tarball matches its published md5"
    fi
    warn "STEAMLING_ALARM_SHA256 is unset — build is NOT reproducible (pin it for releases)"
  fi
}

# A base package's file name as the base hosts it: letters, digits, '.', '_' and '-' only. GitHub
# renames release assets with anything else in them (ALARM's epochs put a ':' in over a hundred
# names, and '+' is common), and pacman downloads exactly the name the repo db records, so the
# files are renamed before repo-add writes the db. The ALARM signatures still match: they sign
# the bytes, not the name.
base_file_name() { printf '%s' "$1" | tr -c 'A-Za-z0-9._-' '_'; }

# pacman's sync-upgrade flags for a base chroot: with a frozen base pinned, -Syuu, so packages
# the ALARM tarball carries at other versions are moved onto exactly what the base serves
# (downgrades included); live ALARM: plain -Syu.
base_sync_flags() {
  if [ -n "${STEAMLING_BASE_SNAPSHOT}" ]; then printf -- '-Syuu'; else printf -- '-Syu'; fi
}

# The repo name every base we cut ourselves goes by (the borrowed one is [pocknix-base]).
STEAMLING_OWN_BASE_REPO=steamling-base

# The base section of pacman.conf. A base spread over GitHub releases lists the parts after the
# first as CacheServers: pacman tries those first, passes over a 404 from one without a word and
# never asks them for the db, so every package is found whichever part holds it.
# steamling-lock-migrate writes the same section on devices; keep the two in step.
base_stanza() {
  local i
  printf '[%s]\nSigLevel = Required DatabaseOptional\n' "${STEAMLING_BASE_REPO}"
  for ((i = 2; i <= ${STEAMLING_BASE_PARTS:-1}; i++)); do printf 'CacheServer = %s-%d\n' "${STEAMLING_BASE_URL}" "${i}"; done
  printf 'Server = %s\n' "${STEAMLING_BASE_URL}"
}

# Render the base pacman.conf: with a pinned snapshot, the only package source
# is the frozen base repo (ALARM's per-package .sig files are kept in
# the snapshot, so package SigLevel stays Required; the repo-add DB is unsigned,
# which DatabaseOptional permits). Without a pin: live ALARM. Shared
# by the rootfs and the build chroot so both always install from the SAME base.
render_base_pacman_conf() {
  local out="$1"
  if [ -n "${STEAMLING_BASE_SNAPSHOT}" ]; then
    # keep the template's [options] block, replace every repo with the snapshot
    sed '/^\[core\]$/,$d' "${CONFIG_DIR}/pacman.conf.in" > "${out}"
    base_stanza >> "${out}"
  else
    cp -f "${CONFIG_DIR}/pacman.conf.in" "${out}"
  fi
}
