#!/usr/bin/env bash
# check-packages.sh — the package half of make check: where each package lives, its license, what it
# replaces, and the versions and copies that have to agree between packages. check.sh sources it
# and gives it note, fail and lib.sh; the checks on what a built package needs are check-depends.py.
# shellcheck disable=SC2034  # check.sh reads fail
[ -n "${STEAMLING_ROOT:-}" ] && declare -F note >/dev/null || { echo "check.sh runs this: make check" >&2; exit 2; }

# --- package placement: shared/ vs soc/ -------------------------------------
# The dir names the build scope: shared/ builds once into [steamling-shared], soc/ per SoC
# gated by ./socs. A PKGBUILD elsewhere is invisible to the build, a missing or unknown gate
# silently drops a package from every repo, and a gate file in shared/ means the package
# sits in the wrong dir.
while IFS= read -r p; do
  note "package: ${p#"${STEAMLING_ROOT}"/}" "OUTSIDE shared/ and soc/: never built"; fail=1
done < <(find "${STEAMLING_ROOT}/packages" -maxdepth 3 -name PKGBUILD \
           ! -path "*/packages/shared/*" ! -path "*/packages/soc/*" 2>/dev/null)
for p in "${STEAMLING_ROOT}"/packages/soc/*/; do
  [ -d "${p}" ] || continue
  n="$(basename "${p}")"
  if [ ! -f "${p}/socs" ]; then
    note "soc pkg: ${n}" "MISSING socs file"; fail=1; continue
  fi
  read -r _socs < "${p}/socs" || true
  [ -n "${_socs}" ] || { note "soc pkg: ${n}" "empty socs file"; fail=1; continue; }
  bad=0
  # "all" = every kernel/<soc>, so a new SoC needs no socs edits; it never mixes with names.
  if [ "${_socs}" = all ]; then note "soc pkg: ${n}" "socs: all"; continue; fi
  for s in ${_socs}; do
    [ -f "${STEAMLING_ROOT}/kernel/${s}/kernel.conf" ] || { note "soc pkg: ${n}" "unknown SoC '${s}' in socs"; fail=1; bad=1; }
  done
  [ "${bad}" -eq 0 ] && note "soc pkg: ${n}" "socs: ${_socs}"
done
for p in "${STEAMLING_ROOT}"/packages/shared/*/socs; do
  [ -e "${p}" ] || continue
  note "shared pkg: $(basename "$(dirname "${p}")")" "has a socs file (shared builds are SoC-blind: move it to packages/soc/, or delete the file)"; fail=1
done

# A package we author ships under the repo's license; repackaged third-party content keeps
# its upstream license and names it in a comment on the license= line.
_lic=""
while IFS= read -r _f; do
  _l="$(grep -n '^license=' "${STEAMLING_ROOT}/${_f}" | head -1)"
  case "${_l#*:}" in "license=('GPL-2.0-or-later')"|*"#"*) continue ;; esac
  _lic="${_lic} ${_f}:${_l%%:*}"
done < <(git -C "${STEAMLING_ROOT}" grep -l -F 'url="https://github.com/Steamling/steamling"' \
           -- 'packages/shared/*/PKGBUILD' 'packages/soc/*/PKGBUILD' 'devices/*/PKGBUILD')
if [ -z "${_lic}" ]; then note "package licenses" "ok"
else note "package licenses" "not GPL-2.0-or-later and no '# <third-party>' note:${_lic}"; fail=1; fi

# Prints "<field>=<entry>" for each replaces=/conflicts= entry in PKGBUILD $1. Shared PKGBUILDs
# run nothing at top level and have no split bodies, so sourcing reads them exactly.
pkg_relations() {
  # shellcheck disable=SC1090,SC2154  # a PKGBUILD, which sets replaces/conflicts itself
  ( set +eu; . "$1" >/dev/null 2>&1
    printf 'replaces=%s\n' "${replaces[@]}"; printf 'conflicts=%s\n' "${conflicts[@]}" ) | grep -v '=$' || true
}

# Prints one problem per line: a relation in shared dir $1 with no row in allow file $2, or a
# row whose relation is gone. $1/$2 let the self-test point it at doctored copies.
check_shared_relations() {  # $1 = packages/shared dir, $2 = allow file
  local f p e r rest rows="" have=""
  while IFS= read -r r; do
    case "${r}" in ''|'#'*) continue ;; esac
    p="${r%% :: *}"; rest="${r#* :: }"; e="${rest%% :: *}"
    case "${rest}" in *' :: '?*) rows="${rows}${p} ${e}"$'\n' ;; *) echo "${2##*/}: malformed row '${r}'" ;; esac
  done < "$2"
  for f in "$1"/*/PKGBUILD; do
    p="${f%/PKGBUILD}"; p="${p##*/}"
    for e in $(pkg_relations "${f}"); do
      have="${have}${p} ${e}"$'\n'
      grep -qxF "${p} ${e}" <<< "${rows}" || echo "${p}: ${e} has no row in ${2##*/}"
    done
  done
  while read -r p e; do
    grep -qxF "${p} ${e}" <<< "${have}" || echo "${2##*/}: '${p} :: ${e}' matches no PKGBUILD entry"
  done < <(printf '%s' "${rows}")
}

# [steamling-shared] reaches every SoC's fleet in one publish, and replaces= uninstalls on -Syu, so
# each such entry in a shared package names its reason in scripts/shared-conflicts.allow.
_allow="${STEAMLING_ROOT}/scripts/shared-conflicts.allow"
_bad="$(check_shared_relations "${STEAMLING_ROOT}/packages/shared" "${_allow}" | paste -sd ';' -)"
if [ -z "${_bad}" ]; then note "shared replaces/conflicts" "ok"
else note "shared replaces/conflicts" "${_bad}"; fail=1; fi
_t="$(mktemp -d)"
mkdir -p "${_t}/stray"
printf "pkgname=stray\nreplaces=('gone'\n  # a comment\n  'old<1')\n" > "${_t}/stray/PKGBUILD"
_out="$(check_shared_relations "${_t}" "${_allow}")"
if grep -q '^stray: replaces=old<1 has no row' <<< "${_out}"; then
  note "shared replaces/conflicts self-test" "ok"
else note "shared replaces/conflicts self-test" "a shared replaces= with no allow row went unflagged"; fail=1; fi
rm -rf "${_t}"

# --- versions between our own packages -------------------------------------
# Renumbering a package (a pkgrel bump, a fork's .1) can strand a sibling's versioned depends= or
# pull it into a conflicts= range; pacman only says so at the rootfs step.
if out="$(python3 "${STEAMLING_ROOT}/scripts/check-pkg-versions.py" "${ROOTFS_DIR}" 2>&1)"; then
  note "package versions" "ok"
else
  note "package versions" "BROKEN"
  fail=1
fi
if [ -n "${out}" ]; then printf '%s\n' "${out}" | sed 's/^/    /'; fi

# steamling-turnip-x86 ships only the icd.json catalog; the drivers it names live in fex-rootfs's
# image. A version in one list and not the other is offered with no driver behind it.
_vk() { (cd "${STEAMLING_ROOT}/packages/shared/$1" && bash -c ". ./PKGBUILD >/dev/null 2>&1; printf '%s\\n' \"\${$2[@]}\" | sort") ; }
if [ "$(_vk fex-rootfs _vkvers)" = "$(_vk steamling-turnip-x86 _versions)" ]; then note "x86 Turnip catalog vs fex-rootfs" "ok"
else note "x86 Turnip catalog vs fex-rootfs" "MISMATCH (_versions vs _vkvers)"; fail=1; fi

# --- depends a package is known to lack (config/packages/depends-pending.list) -----------
# check-depends.py tolerates those only at the listed version. A PKGBUILD that moved on is being
# rebuilt anyway, so that is when they go into its depends.
_pkgdir_of() {  # <pkgname> -> the folder whose PKGBUILD builds it
  local f
  for f in "${STEAMLING_ROOT}"/packages/*/*/PKGBUILD "${STEAMLING_ROOT}"/devices/*/packages/*/PKGBUILD; do
    grep -qE "^pkgname=(\(.*)?['\"]?$1['\"]?([ )]|$)" "${f}" && { dirname "${f}"; return; }
  done
}
_pend=""
while read -r _p _want _deps; do
  case "${_p}" in ''|'#'*) continue ;; esac
  _d="$(_pkgdir_of "${_p}")"
  [ -n "${_d}" ] || { _pend+="${_p}: in depends-pending.list but no PKGBUILD builds it"$'\n'; continue; }
  read -r _ver _have < <(cd "${_d}" && bash -c '. ./PKGBUILD >/dev/null 2>&1
    d=("${depends[@]}")
    if declare -f "package_$1" >/dev/null; then
      l="$(declare -f "package_$1" | grep -E "^\s*depends=\(" | head -1)"; [ -z "$l" ] || { eval "$l"; d=("${depends[@]}"); }
    fi
    printf "%s %s\n" "${epoch:+${epoch}:}${pkgver}-${pkgrel}" "${d[*]%%[<>=]*}"' _ "${_p}")
  _lack=""
  for _x in ${_deps}; do grep -qw -- "${_x}" <<< "${_have}" || _lack+=" ${_x}"; done
  if [ "${_ver}" != "${_want}" ] && [ -n "${_lack}" ]; then
    _pend+="${_p} is at ${_ver} now: add${_lack} to its depends and drop its line from depends-pending.list"$'\n'
  elif [ -z "${_lack}" ]; then
    _pend+="${_p} declares everything depends-pending.list lists for it: drop its line"$'\n'
  fi
done < "${CONFIG_DIR}/packages/depends-pending.list"
if [ -z "${_pend}" ]; then note "pending depends" "ok"
else note "pending depends" "DUE"; printf '%s' "${_pend}" | sed 's/^/    /'; fail=1; fi

# --- downloads nothing vouches for, or the source cache could mix up ----------------------
# A download needs a checksum, or a full commit in its address, which always names the same file.
# build-packages.sh keeps every download in one cache and reuses a file by name. A source with
# no checksum (SKIP) whose name doesn't carry its pin is never fetched again when the pin moves:
# the old Stella core kept shipping that way after its pin was changed.
_cache=""
for _f in "${STEAMLING_ROOT}"/packages/*/*/PKGBUILD "${STEAMLING_ROOT}"/devices/*/packages/*/PKGBUILD; do
  _cache+="$(cd "$(dirname "${_f}")" && bash -c '. ./PKGBUILD >/dev/null 2>&1
    sums=("${sha256sums[@]}"); [ "${#sums[@]}" -gt 0 ] || sums=("${sha512sums[@]}"); [ "${#sums[@]}" -gt 0 ] || sums=("${b2sums[@]}")
    for i in "${!source[@]}"; do
      s="${source[$i]}"; [ "${sums[$i]:-}" = SKIP ] || continue
      case "$s" in *::git+*|*::svn+*|*::hg+*|git+*|svn+*|hg+*|*"://"*"#commit="*) continue ;; *"://"*) ;; *) continue ;; esac
      url="${s#*::}"; name="${s%%::*}"; [ "$name" != "$s" ] || name="${url##*/}"
      grep -qE "[0-9a-f]{40}" <<< "$url" || { printf "%s: %s has no checksum, and no full commit in its address\n" "${PWD##*/}" "$url"; continue; }
      for pin in $(grep -oE "[0-9a-f]{7,40}" <<< "$url" | sort -u); do
        [[ "$name" == *"${pin:0:7}"* ]] || { printf "%s: %s is saved as %s, without its pin %s\n" "${PWD##*/}" "$url" "$name" "${pin:0:12}"; break; }
      done
    done' || true)"$'\n'
done
_cache="$(sed '/^$/d' <<< "${_cache}")"
if [ -z "${_cache}" ]; then note "cached downloads" "ok"
else note "cached downloads" "UNCHECKED OR STALE"; printf '%s\n' "${_cache}" | sed 's/^/    /'; fail=1; fi

# fex-rootfs bakes neuralscale's x86 layer into its image, so a neuralscale bump has to come
# with a fex-rootfs rebuild, or x86 games keep the old layer next to the new assets.
_nsv="$(cd "${STEAMLING_ROOT}/packages/shared/neuralscale" && bash -c '. ./PKGBUILD >/dev/null 2>&1; echo "${pkgver}-${pkgrel}"')"
_nsp="$(cd "${STEAMLING_ROOT}/packages/shared/fex-rootfs" && bash -c '. ./PKGBUILD >/dev/null 2>&1; echo "${_nsver:-}"')"
if [ "${_nsv}" = "${_nsp}" ]; then note "fex-rootfs neuralscale pin" "ok (${_nsv})"
else note "fex-rootfs neuralscale pin" "${_nsp:-none}, but neuralscale is ${_nsv}: bump fex-rootfs's _nsver and pkgrel"; fail=1; fi

# makepkg sees only the package dir, so each AppImage package carries its own _appimage_icon;
# a fix to one copy (the binfmt marker, a new runtime) has to reach every AppImage package.
appimage_icon_body() { sed -n '/^_appimage_icon()/,/^}/p' "$1"; }
_ref=""; _drift=""
for _f in $(grep -l '^_appimage_icon()' "${STEAMLING_ROOT}"/packages/*/*/PKGBUILD); do
  [ -n "${_ref}" ] || _ref="$(appimage_icon_body "${_f}")"
  [ "$(appimage_icon_body "${_f}")" = "${_ref}" ] || _drift="${_drift} ${_f#"${STEAMLING_ROOT}"/}"
done
_raw="$(grep -l -- '--appimage-extract' "${STEAMLING_ROOT}"/packages/*/*/PKGBUILD | xargs -r grep -L '^_appimage_icon()' || true)"
if [ -z "${_drift}${_raw}" ]; then note "AppImage _appimage_icon copies" "identical"
else note "AppImage _appimage_icon copies" "differ:${_drift}${_raw:+ (runs --appimage-extract without it: ${_raw//${STEAMLING_ROOT}\//})}"; fail=1; fi

# A device package's root/ is copied as is, so the git mode is the installed mode: a script
# committed 644 installs 644 and never runs.
_mode=""
while read -r _m _ _ _f; do
  [ "$(head -c2 "${STEAMLING_ROOT}/${_f}" 2>/dev/null)" = '#!' ] && _want=100755 || _want=100644
  [ "${_m}" = "${_want}" ] || _mode="${_mode} ${_f}"
done < <(git -C "${STEAMLING_ROOT}" ls-files -s -- 'devices/*/packages/*/root/*' | grep -v '^120000 ')
if [ -z "${_mode}" ]; then note "device root/ modes" "ok"
else note "device root/ modes" "shebang and exec bit disagree:${_mode}"; fail=1; fi
