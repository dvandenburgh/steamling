#!/usr/bin/env bash
# lib-packages.sh — the package dirs, read from their PKGBUILDs without a build chroot: what each
# one builds, in what order, with which settings, and which are out of date. Part of lib.sh.
# shellcheck disable=SC2034,SC2154  # shares its variables with lib.sh and the scripts

# The files a package downloads from archive.archlinux.org, one "<cache name> <sha256>" line
# each, read from its PKGBUILD. The archive is the only place pinned old Arch packages stay,
# so when it's down nothing that needs them can build; these are the files we keep copies of.
archive_sources() {  # $1 = package dir
  (
    set +eu
    cd "$1" 2>/dev/null && . ./PKGBUILD >/dev/null 2>&1 || exit 0
    # shellcheck disable=SC2154  # source=() comes from the PKGBUILD sourced above
    for i in "${!source[@]}"; do
      s="${source[$i]}" sum="${sha256sums[$i]:-SKIP}"
      case "${s#*::}" in https://archive.archlinux.org/*) ;; *) continue ;; esac
      [ "${sum}" != SKIP ] || continue
      case "${s}" in *::*) n="${s%%::*}" ;; *) n="${s##*/}" ;; esac
      printf '%s %s\n' "${n}" "${sum}"
    done
  )
}

# Shared packages the per-SoC trees may hold a copy of too: steamling-base adds [steamling-shared]
# to a device that doesn't have it yet, which can only get it (and what it depends on) from
# [steamling].
BRIDGE_PKGS=(steamling-base steamling-base-lock)

# Files outside a package's dir that it is also built from (build_one stages what they render
# into ./staged), so editing one rebuilds it like an edit to its own dir. steamling.conf holds the
# SD labels; kernel.conf the kernel package's version and release.
pkg_extra_srcs() {  # $1 = package name
  case "$1" in
    "${DEVICE_BSP_PKG}") echo "${DEVICE_DIR}/profile.conf ${CONFIG_DIR}/steamling.conf ${STEAMLING_ROOT}/scripts/render-bsp.sh" ;;
    "steamling-bootloader-${SOC}") echo "${DEVICE_DIR}/profile.conf ${CONFIG_DIR}/steamling.conf" ;;
    # kernel/<soc>/, not KERNEL_DIR: a SoC on a shared tree keeps its kernel.conf in its own dir.
    "${KERNEL_PKG}") echo "${STEAMLING_ROOT}/kernel/${SOC}/kernel.conf" ;;
  esac
}

# The name a package dir builds as, which PKG= selects and the skip and staging key on. The
# kernel recipe is one dir for every SoC, so it takes the current SoC's package name.
pkg_name() {  # $1 = package dir
  case "${1%/}" in
    */packages/soc/linux-steamling) printf '%s' "${KERNEL_PKG}" ;;
    */packages/soc/steamling-bootloader) printf 'steamling-bootloader-%s' "${SOC}" ;;
    *) basename "$1" ;;
  esac
}

# makepkg's environment for a package dir. Every makepkg call needs it, --packagelist included:
# the kernel recipe's name and version come from it. Shared packages get the CPU tuning too, since
# every package now runs on the one chip: STEAMLING_TUNE_SHARED makes config/makepkg.conf.in
# swap ALARM's generic -march for it. A package dir with a ./notune marker opts out of the C tuning. STEAMLING_BASE_*: steamling-lock-migrate stamps
# the target snapshot URL and repo name into its script, so snapshot bumps re-target the migrator on rebuild.
pkg_env() {  # $1 = package dir
  printf ' %s=%q' STEAMLING_BASE_URL "${STEAMLING_BASE_URL}" STEAMLING_BASE_SNAPSHOT "${STEAMLING_BASE_SNAPSHOT}" \
    STEAMLING_BASE_REPO "${STEAMLING_BASE_REPO}" STEAMLING_BASE_PARTS "${STEAMLING_BASE_PARTS}" \
    STEAMLING_REPO_URL "${STEAMLING_REPO_URL}"
  case "$1" in */packages/shared/*)
    [ -f "$1/notune" ] || printf ' %s=%q' STEAMLING_TUNE_SHARED 1 STEAMLING_TUNE_CFLAGS "${STEAMLING_TUNE_CFLAGS}"
    # notune is about C: Rust code gets the tuning either way (scx_lavd's BPF is built by clang,
    # which RUSTFLAGS never reaches).
    printf ' %s=%q' STEAMLING_TUNE_RUSTFLAGS "${STEAMLING_TUNE_RUSTFLAGS:-}"
    return ;;
  esac
  printf ' %s=%q' \
    STEAMLING_SOC "${SOC}" \
    STEAMLING_TUNE_CFLAGS "${STEAMLING_TUNE_CFLAGS}" \
    STEAMLING_FEX_TUNE_CPU "${STEAMLING_FEX_TUNE_CPU}" \
    STEAMLING_BOOTLOADER "${BOOTLOADER}" \
    STEAMLING_KERNEL_PKG "${KERNEL_PKG}" \
    STEAMLING_KERNEL_VERSION "${KERNEL_VERSION}" \
    STEAMLING_KERNEL_PKGREL "${KERNEL_PKGREL:-}" \
    STEAMLING_KERNEL_LEGACY_NAMES "${KERNEL_LEGACY_NAMES:-}"
}

# A package dir with an optin file is built only when its switch is on. The file holds one word:
#   cores   ./build.sh --cores (STEAMLING_CORES=on): the source-built RetroArch cores
pkg_opted_out() {  # $1 = package dir
  local word=""
  [ -f "${1%/}/optin" ] || return 1
  read -r word < "${1%/}/optin" || true
  case "${word}" in
    cores) [ "$(onoff STEAMLING_CORES "${STEAMLING_CORES:-off}")" != on ] ;;
    *) return 0 ;;
  esac
}

# Every artifact `make build` wants for this SOC, one "repo-dir|pkg-dir|pkgname|version|arch"
# line each: build-packages.sh's dirs, socs gating and makepkg --packagelist naming, read from
# the PKGBUILDs alone so pending.sh and seed-localrepo.sh need no build chroot.
local_artifacts() {
  local d devsoc socs repo
  for d in "${PACKAGES_DIR}"/shared/*/ "${PACKAGES_DIR}"/soc/*/ "${STEAMLING_ROOT}"/devices/*/packages/*/; do
    [ -f "${d}PKGBUILD" ] || continue
    ! pkg_opted_out "${d}" || continue
    case "${d}" in */devices/*/packages/*)
      devsoc="$(unset SOC; . "${d%/packages/*}/profile.conf" >/dev/null 2>&1; printf '%s' "${SOC}")"
      [ "${devsoc}" = "${SOC}" ] || continue
    ;; esac
    case "${d}" in
      */packages/soc/*)
        socs=""; read -r socs 2>/dev/null < "${d}socs" || true
        case " ${socs} " in " all "|*" ${SOC} "*) ;; *) continue ;; esac ;;
    esac
    repo="${LOCALREPO_DIR}"
    case "${d}" in */packages/shared/*) repo="${LOCALREPO_SHARED_DIR}" ;; esac
    # PKGBUILDs are not written for set -eu, and some read ${startdir} like makepkg sets it; the
    # kernel recipe takes its name and version from pkg_env, as makepkg gets them.
    # shellcheck disable=SC2034,SC2154  # the sourced PKGBUILD sets arch, pkgname, pkgver, pkgrel
    (
      eval "export $(pkg_env "${d}")"
      cd "${d}" && set +eu && startdir="${PWD}" && source ./PKGBUILD >/dev/null 2>&1
      a=aarch64; [[ " ${arch[*]} " == *" any "* ]] && a=any
      for p in "${pkgname[@]}"; do
        printf '%s|%s|%s|%s|%s\n' "${repo}" "${d%/}" "${p}" "${epoch:+${epoch}:}${pkgver}-${pkgrel}" "${a}"
      done
    )
  done
}

# When git last changed any of these paths, in seconds, or nothing when one has uncommitted changes
# (or there is no git here).
sources_time() {  # <path>...
  local git=(git -c safe.directory='*' -C "${STEAMLING_ROOT}")
  [ -z "$("${git[@]}" status --porcelain -- "$@" 2>&1)" ] || return 0
  "${git[@]}" log -1 --format=%ct -- "$@" 2>/dev/null || true
}

# Package dirs, one per line on stdin and out, each after the ones that build what it needs.
# Ties keep the order they came in. A dependency loop is broken where it closes, with a warning;
# build-packages.sh retries failures, so a loop still builds.
build_order() {
  local d
  while IFS= read -r d; do
    d="${d%/}"
    # shellcheck disable=SC2034,SC2154  # the sourced PKGBUILD sets the arrays
    (
      eval "export $(pkg_env "${d}")"
      cd "${d}" && set +eu && startdir="${PWD}" && source ./PKGBUILD >/dev/null 2>&1
      [ -f nodeps ] && depends=()   # built with makepkg -d: only what it compiles against counts
      case "${d}" in */devices/*/packages/*) depends=() ;; esac
      printf 'D %s\n' "${d}"
      printf 'P %s\n' "${pkgname[@]}" "${provides[@]}"
      printf 'N %s\n' "${depends[@]}" "${makedepends[@]}"
    )
  done | awk '
    { name = $2; sub(/[<>=:].*/, "", name) }
    $1 == "D" { dir[++n] = $2; next }
    $1 == "P" && name != "" && !(name in from) { from[name] = n }
    $1 == "N" && name != "" { need[n] = need[n] " " name }
    function visit(i,   k, w, c) {
      if (state[i] == 2) return
      if (state[i] == 1) { print "build order: " dir[i] " depends on itself through another package" > "/dev/stderr"; return }
      state[i] = 1
      c = split(need[i], w, " ")
      for (k = 1; k <= c; k++) if ((w[k] in from) && from[w[k]] != i) visit(from[w[k]])
      state[i] = 2
      print dir[i]
    }
    END { for (i = 1; i <= n; i++) visit(i) }'
}

# The file in <repo-dir> for <name-version-arch>, never a signature or a partial download.
artifact_file() {  # <repo-dir> <name-version-arch>
  local f
  for f in "$1/$2.pkg.tar."*; do
    case "${f}" in *.sig|*.part) continue ;; esac
    [ -f "${f}" ] && { printf '%s\n' "${f}"; return 0; }
  done
  return 1
}

# build_one's skip rule for one built artifact: newer than every file in its package dir and
# every extra source (pkg_extra_srcs), and for the kernel package newer than `make kernel`'s Image.
artifact_current() {  # <artifact file> <package dir> <package name>
  local s
  [ -z "$(find "$2" -newer "$1" -print -quit)" ] || return 1
  for s in $(pkg_extra_srcs "$3"); do [ "${s}" -nt "$1" ] && return 1; done
  ! { [ "$3" = "${KERNEL_PKG}" ] && [ "${KERNEL_BUILD_DIR}/out/Image" -nt "$1" ]; }
}

# Which base each built package was linked against, kept beside (not in) the local repos so
# nothing that syncs a repo picks it up: build/built-base/<repo>/<name-ver-rel-arch> holds the id.
BUILT_BASE_DIR="${BUILD_DIR}/built-base"
built_base_file() {  # <repo dir> <artifact file or name-ver-rel-arch>
  local a="${2##*/}"
  printf '%s/%s/%s' "${BUILT_BASE_DIR}" "${1##*/}" "${a%.pkg.tar.*}"
}
stamp_built_base() {  # <repo dir> <base id> <artifact>...
  local repo="$1" b="$2" a
  shift 2
  mkdir -p "${BUILT_BASE_DIR}/${repo##*/}"
  for a in "$@"; do printf '%s\n' "${b}" > "$(built_base_file "${repo}" "${a}")"; done
  _progress_own "${BUILT_BASE_DIR}" "${BUILT_BASE_DIR}/${repo##*/}"
}
# A native package built against another base links sonames this one may not have (the protobuf
# bump that broke scx-scheds), so it counts as stale. arch=any packages carry no binaries. With no
# record yet, the build chroot's base is the best guess: it's what built the package.
artifact_on_base() {  # <repo dir> <artifact file>
  local b want="${STEAMLING_BASE_SNAPSHOT:-live}"
  case "$2" in *-any.pkg.tar.*) return 0 ;; esac
  b="$(cat "$(built_base_file "$1" "$2")" 2>/dev/null)" \
    || b="$(cat "${BUILD_DIR}/pkgbuild-root-${SOC}/.base-snapshot" 2>/dev/null)" || return 0
  [ -z "${b}" ] || [ "${b}" = "${want}" ] || grep -qxF -- "${b}" "$(base_compat_file "${want}")" 2>/dev/null
}
# The bases this SoC's build found to change nothing its chroot has (build-packages.sh
# base_keeps_chroot): a package built on one of them counts as built on <base>. Per SoC, since
# each SoC has its own chroot.
base_compat_file() { printf '%s/compat-%s-%s' "${BUILT_BASE_DIR}" "${SOC}" "$1"; }

# Every artifact of every package dir `make build` would compile, as local_artifacts lines. Its
# skip rule, read from the PKGBUILDs alone: a dir is up to date only when every artifact it names
# is in build/localrepo, newer than every file in the dir (and, for the kernel package, than
# `make kernel`'s Image). STEAMLING_FORCE_REBUILD=1 compiles everything, as it does there.
pending_artifacts() {
  local -A stale=()
  local -a want=()
  local line repo d p v a f
  mapfile -t want < <(local_artifacts)
  for line in "${want[@]}"; do
    IFS='|' read -r repo d p v a <<< "${line}"
    [ -z "${stale[${d}]:-}" ] || continue
    [ "${STEAMLING_FORCE_REBUILD:-0}" != 1 ] \
      && f="$(artifact_file "${repo}" "${p}-${v}-${a}")" \
      && artifact_current "${f}" "${d}" "${p}" \
      && artifact_on_base "${repo}" "${f}" \
      || stale[${d}]=1
  done
  for line in "${want[@]}"; do
    IFS='|' read -r repo d p v a <<< "${line}"
    [ -z "${stale[${d}]:-}" ] || printf '%s\n' "${line}"
  done
}
