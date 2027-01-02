#!/usr/bin/env bash
# check.sh — sanity-check the project + (when present) the built artifacts.

source "$(dirname "$0")/lib.sh"

fail=0
note() { printf '  %-44s %s\n' "$1" "$2"; }
# A check this machine can't run is only noted here, but fails on GitHub (which sets CI), where
# nobody would see that it never ran.
skipped() { note "$1" "skipped ($2)"; [ -z "${CI:-}" ] || fail=1; }

log "steamling preflight"

# The slowest checks need nothing from the others, so they start here in the background and each
# reports in its usual place below: shellcheck over scripts/ and packages/, the device script
# tests, the depends, comment and docs checks. Plain bash 3 (macOS): no associative arrays.
_bg="$(mktemp -d)"
trap 'rm -rf "${_bg}"' EXIT
bg_start() {  # <name> <command...>: output and exit status kept under <name>
  local name="$1"; shift
  ( set +e; "$@" >"${_bg}/${name}.out" 2>&1; echo "$?" >"${_bg}/${name}.rc" ) &
  printf -v "_bg_pid_${name}" '%s' "$!"
}
bg_result() {  # <name>: waits for it, puts its output in _out and returns its status
  local pid="_bg_pid_$1"
  [ -z "${!pid:-}" ] || wait "${!pid}" 2>/dev/null || true
  _out="$(cat "${_bg}/$1.out" 2>/dev/null)"
  return "$(cat "${_bg}/$1.rc" 2>/dev/null || echo 1)"
}
if have python3; then
  bg_start deps python3 "${STEAMLING_ROOT}/scripts/check-base-deps.py"
  bg_start comments python3 "${STEAMLING_ROOT}/scripts/check-comments.py"
  bg_start device_tests sh -c 'cd "$1/tests/device" && PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .' sh "${STEAMLING_ROOT}"
  bg_start build_tests sh -c 'cd "$1/tests/build" && PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .' sh "${STEAMLING_ROOT}"
fi
bg_start docs "${STEAMLING_ROOT}/scripts/check-docs.sh"
# Package scripts too: a stray quote in a message once left a whole notice blank. Libraries
# without a shebang are read as bash (their consumers are bash or plain sh), and a first comment
# line in one is not a broken shebang. Left out: dynamic sources ShellCheck can't follow
# (SC1090/SC1091), variables a library sets for whoever sources it (SC2034), ls | grep over
# snapshot numbers (SC2010) and local x=$(...) (SC2155).
if have shellcheck; then
  bg_start sc_scripts sh -c 'cd "$1" && shellcheck -S warning scripts/*.sh' sh "${STEAMLING_ROOT}"
  _sc_ex=SC1090,SC1091,SC2034,SC2010,SC2155
  _sc_run=() _sc_lib=() _sc_ins=()
  while IFS= read -r -d '' _f; do
    case "${_f}" in
      *.patch|*/dist/*|*.py|*.json|*.md|*/PKGBUILD) ;;
      *.install) _sc_ins+=("${_f}") ;;
      *) _first=""; IFS= read -r _first < "${STEAMLING_ROOT}/${_f}" || true
         case "${_first}" in
           '#!/bin/sh'*|'#!/bin/bash'*|'#!/usr/bin/env bash'*|'#!/usr/bin/bash'*) _sc_run+=("${_f}") ;;
           *) case "${_f}" in *.sh) _sc_lib+=("${_f}") ;; esac ;;
         esac ;;
    esac
  done < <(cd "${STEAMLING_ROOT}" && git ls-files -z -- packages)
  sc_packages() {
    local rc=0
    cd "${STEAMLING_ROOT}" || return 1
    shellcheck -S warning -e "${_sc_ex}" "${_sc_run[@]}" || rc=1
    shellcheck -S warning -s bash -e "${_sc_ex}" "${_sc_ins[@]}" || rc=1
    shellcheck -S warning -s bash -e "${_sc_ex},SC1113,SC2096" "${_sc_lib[@]}" || rc=1
    return "${rc}"
  }
  bg_start sc_packages sc_packages
fi

# --- host tooling ----------------------------------------------------------
for t in bash sed rsync curl tar; do
  if have "$t"; then note "host tool: $t" "ok"; else note "host tool: $t" "MISSING"; fail=1; fi
done
if [ "$(uname -s)" = "Linux" ]; then note "host os" "Linux ok"
else note "host os" "$(uname -s) (image build needs Linux)"; fi

# Image-build readiness on this host; notes only, so the preflight still passes anywhere. On a
# non-aarch64 host the kernel cross-compiles and the chroots run under qemu-user (binfmt_misc).
if [ "$(uname -s)" = "Linux" ]; then
  if [ "$(uname -m)" = "aarch64" ]; then
    note "host arch" "aarch64 (native)"
  else
    note "host arch" "$(uname -m) (kernel cross-compiles, chroots run under qemu-user)"
    cc="${CROSS_COMPILE:-aarch64-linux-gnu-}gcc"
    have "${cc}" && note "cross compiler" "${cc} ok" || note "cross compiler" "MISSING ${cc} (make kernel)"
    bf="$(grep -l '^magic 7f454c46020101.*0200b700$' /proc/sys/fs/binfmt_misc/* 2>/dev/null | head -n 1 || true)"
    if [ -z "${bf}" ]; then
      note "qemu aarch64 binfmt" "MISSING (qemu-user-static, or qemu-user-binfmt on Ubuntu 26.04+, and its binfmt registration)"
    elif ! grep -qx enabled "${bf}"; then
      note "qemu aarch64 binfmt" "${bf##*/} disabled (sudo systemctl restart systemd-binfmt)"
    elif grep -q '^flags: .*C' "${bf}"; then
      note "qemu aarch64 binfmt" "$(sed -n 's/^flags: //p' "${bf}") ok"
    else
      note "qemu aarch64 binfmt" "$(sed -n 's/^flags: //p' "${bf}") lacks C (makepkg's sudo fails in the chroot)"
    fi
  fi
  have qemu-system-aarch64 && note "kernel boot test" "qemu-system-aarch64 ok" \
    || note "kernel boot test" "MISSING qemu-system-aarch64 (make kernel)"
  # A Windows drive under WSL (9p) or another non-POSIX fs can't hold the chroots' owners and modes.
  fs="$(stat -f -c %T "${STEAMLING_ROOT}" 2>/dev/null || true)"
  case "${fs}" in
    v9fs|9p|drvfs|fuseblk|ntfs*|vfat|msdos|exfat) note "checkout filesystem" "${fs}: build from a Linux filesystem instead" ;;
    *) note "checkout filesystem" "${fs:-?} ok" ;;
  esac
  grep -qw btrfs /proc/filesystems 2>/dev/null || PATH="${PATH}:/usr/sbin:/sbin" modprobe -n btrfs 2>/dev/null \
    && note "btrfs (make sd-image)" "ok" || note "btrfs (make sd-image)" "MISSING in this kernel"
  have ccache && note "ccache (make kernel)" "ok" \
    || note "ccache (make kernel)" "not installed (optional: kernel rebuilds recompile everything)"
fi

# --- project layout --------------------------------------------------------
for d in config config/packages scripts packages/shared packages/soc "devices/${DEVICE}"; do
  [ -d "${STEAMLING_ROOT}/${d}" ] && note "dir: ${d}/" "ok" || { note "dir: ${d}/" "MISSING"; fail=1; }
done

for f in config/steamling.conf config/pacman.conf.in config/makepkg.conf.in config/packages/base.list \
         "devices/${DEVICE}/profile.conf" "kernel/${SOC}/kernel.conf"; do
  [ -f "${STEAMLING_ROOT}/${f}" ] && note "file: ${f}" "ok" || { note "file: ${f}" "MISSING"; fail=1; }
done
note "device" "${DEVICE} (${DEVICE_PRETTY:-?}) on ${SOC}"

# --- scripts executable ----------------------------------------------------
for s in build-all.sh build-status.sh sync.sh bootstrap.sh build-image.sh build-kernel.sh build-packages.sh \
         build-sd-image.sh stage-repo.sh stage-check.sh publish-repo.sh install.sh check.sh check-docs.sh render-bsp.sh; do
  [ -x "${STEAMLING_ROOT}/scripts/${s}" ] && note "exec: scripts/${s}" "ok" || { note "exec: scripts/${s}" "not +x"; fail=1; }
done

# --- steamling-perfd factory profiles ---------------------------------------
if out="$(python3 "${STEAMLING_ROOT}/scripts/check-power-profiles.py" 2>&1)"; then note "power profiles" "ok"
else note "power profiles" "BROKEN"; printf '%s\n' "${out}" | sed 's/^/    /'; fail=1; fi

# --- steamlingd's tests, its perfd against steamling_perf.py among them ------------------------
# Optional: needs cargo (Ubuntu's versioned cargo-1.NN lives in /usr/lib/rust-1.NN/bin). The crates
# download on the first run.
_cargo="$(command -v cargo || { ls -d /usr/lib/rust-*/bin/cargo 2>/dev/null || true; } | sort -V | tail -n 1)"
if [ -z "${_cargo}" ]; then skipped "steamlingd tests" "no cargo"
else
  _ct="${STEAMLING_ROOT}/build/cache/steamlingd-test"
  mkdir -p "${_ct}" 2>/dev/null && [ -w "${_ct}" ] || _ct="${TMPDIR:-/tmp}/steamlingd-test-$(id -u)"
  if out="$(PATH="$(dirname "${_cargo}"):${PATH}" CARGO_TARGET_DIR="${_ct}" "${_cargo}" test -q \
            --manifest-path "${STEAMLING_ROOT}/packages/shared/steamlingd/Cargo.toml" 2>&1)"; then
    note "steamlingd tests" "ok"
  else note "steamlingd tests" "FAILED"; printf '%s\n' "${out}" | tail -n 30 | sed 's/^/    /'; fail=1; fi
fi

# --- packages, then SoC families and boards ---------------------------------
source "${STEAMLING_ROOT}/scripts/check-packages.sh"
source "${STEAMLING_ROOT}/scripts/check-boards.sh"

# --- every depends/makedepends resolves against the pinned base or our own packages ---------
# Without this a dependency the base lacks only shows up partway through a real build.
if bg_result deps; then note "depends vs the base" "${_out}"
else note "depends vs the base" "MISSING"; printf '%s\n' "${_out}" | sed 's/^/    /'; fail=1; fi

# --- PATCHES.md's upstream table names patches that still exist ----------------------------
# A patch upstream took is dropped; its row has to go with it, or the table lists work that's done.
_up=""
while read -r _f; do
  [ -f "${STEAMLING_ROOT}/${_f}" ] || _up+="${_f}"$'\n'
done < <(sed -n '/^## Sending our patches upstream/,$p' "${STEAMLING_ROOT}/PATCHES.md" | grep -o '`[^`]*\.patch`' | tr -d '`')
if [ -z "${_up}" ]; then note "upstream table in PATCHES.md" "ok ($(sed -n '/^## Sending our patches upstream/,$p' "${STEAMLING_ROOT}/PATCHES.md" | grep -c '| not sent'))"
else note "upstream table in PATCHES.md" "STALE (no such patch; drop the row)"; printf '%s' "${_up}" | sed 's/^/    /'; fail=1; fi

# --- code comments: no dead repo paths, provenance or ledger facts ------------
if bg_result comments; then note "code comments" "ok"
else note "code comments" "STALE"; printf '%s\n' "${_out}" | sed 's/^/    /'; fail=1; fi

# --- branding: every image of the steamling is generated from steamling-figure.svg ----------
if out="$(python3 "${STEAMLING_ROOT}/scripts/render-branding.py" --check 2>&1)"; then note "branding images" "ok"
else note "branding images" "STALE"; printf '%s\n' "${out}" | sed 's/^/    /'; fail=1; fi

# --- the guides on the handheld: steamling-docs carries a text-only copy of docs/ -------------
if out="$(python3 "${STEAMLING_ROOT}/scripts/render-os-docs.py" --check 2>&1)"; then note "handheld guide copy" "ok"
else note "handheld guide copy" "STALE"; printf '%s\n' "${out}" | sed 's/^/    /'; fail=1; fi

# Governor's backend has unit tests (stdlib unittest, nothing to install); they run
# in a second or two, so every check runs them.
_plug="${STEAMLING_ROOT}/packages/shared/steamling-decky/steamling-control"
if command -v python3 >/dev/null; then
  if _out="$(cd "${_plug}" && PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -t . 2>&1)"; then
    note "Governor unit tests" "ok ($(grep -o 'Ran [0-9]* tests' <<< "${_out}" | grep -o '[0-9]*'))"
  else
    note "Governor unit tests" "FAILED"; printf '%s\n' "${_out}" | tail -20 | sed 's/^/    /'; fail=1
  fi
else
  skipped "Governor unit tests" "no python3"
fi

# The handheld scripts that wipe, flash, switch roots or run the session (factory reset, install to
# internal, bootloader update, rollback, session supervisor) run against a fake system: tests/device/.
if command -v python3 >/dev/null; then
  if bg_result device_tests; then
    _n="$(grep -o 'Ran [0-9]* tests' <<< "${_out}" | grep -o '[0-9]*')"
    if grep -q 'skipped=' <<< "${_out}"; then skipped "device script tests" "no unprivileged user namespaces here"
    else note "device script tests" "ok (${_n})"; fi
  else
    note "device script tests" "FAILED"; printf '%s\n' "${_out}" | tail -30 | sed 's/^/    /'; fail=1
  fi
else
  skipped "device script tests" "no python3"
fi

# The build's own checks that can't be tried on a real base: tests/build/.
if command -v python3 >/dev/null; then
  if bg_result build_tests; then note "build script tests" "ok ($(grep -o 'Ran [0-9]* tests' <<< "${_out}" | grep -o '[0-9]*'))"
  else note "build script tests" "FAILED"; printf '%s\n' "${_out}" | tail -30 | sed 's/^/    /'; fail=1; fi
else
  skipped "build script tests" "no python3"
fi

# steamling-decky ships the committed dist/index.js, so a src/ change nobody rebuilt would never
# reach a handheld: npm run build stamps dist/ with a hash of its inputs, checked here.
if command -v python3 >/dev/null; then
  if _out="$(python3 "${STEAMLING_ROOT}/scripts/governor-src-hash.py" --check 2>&1)"; then
    note "Governor bundle matches src/" "ok"
  else
    note "Governor bundle matches src/" "FAILED"; printf '    %s\n' "${_out}"; fail=1
  fi
fi

# The build scripts stay clean at ShellCheck's warning level (GitHub's lint job runs this file too).
if have shellcheck; then
  if bg_result sc_scripts; then
    note "shellcheck scripts/" "ok"
  else
    note "shellcheck scripts/" "WARNINGS"; printf '%s\n' "${_out}" | grep -E '^In |SC[0-9]{4}' | head -20 | sed 's/^/    /'; fail=1
  fi
else
  skipped "shellcheck scripts/" "not installed"
fi

# Package scripts (started at the top).
if have shellcheck; then
  if bg_result sc_packages; then
    note "shellcheck packages/ (${#_sc_run[@]} scripts, ${#_sc_lib[@]} libraries, ${#_sc_ins[@]} hooks)" "ok"
  else
    note "shellcheck packages/" "WARNINGS"; printf '%s\n' "${_out}" | grep -E '^In |SC[0-9]{4}' | head -20 | sed 's/^/    /'; fail=1
  fi
else
  skipped "shellcheck packages/" "not installed"
fi

# Docs name only what the tree has; structural READMEs follow their dirs and keep no versions.
if bg_result docs; then [ -z "${_out}" ] || printf '%s\n' "${_out}"; note "docs match the tree" "ok"
else printf '%s\n' "${_out}"; note "docs match the tree" "see the lines above"; fail=1; fi

# --- kernel enablement present? (committed; refreshable via sync) -----------
_npatch=$(find "${KERNEL_DIR}/patches" "${STEAMLING_ROOT}/kernel/common/patches" -name '*.patch' 2>/dev/null | wc -l | tr -d ' ')
if [ "${_npatch:-0}" -gt 0 ]; then
  note "kernel: enablement (kernel/${SOC}/ + common/)" "${_npatch} patches"
else
  note "kernel: enablement (kernel/${SOC}/ + common/)" "run 'make sync'"
fi
# vendor/ is sync reference only (gitignored); no build reads it
if [ -d "${VENDOR_DIR}/rocknix-${SOC}/reference" ]; then
  note "vendor: reference" "synced"
else
  note "vendor: reference" "run 'make sync' (build host)"
fi

# --- built artifacts (only checked if they exist) --------------------------
if [ -f "${KERNEL_BUILD_DIR}/linux-obj/.config" ]; then
  if bash "${STEAMLING_ROOT}/scripts/check-kernel-config.sh" "${SOC}" "${KERNEL_BUILD_DIR}/linux-obj/.config"; then
    note "resolved kernel config" "ok"
  else
    note "resolved kernel config" "FAILED"
    fail=1
  fi
fi
if [ -d "${KERNEL_BUILD_DIR}/out" ]; then
  note "kernel build" "$(cat "${KERNEL_BUILD_DIR}/out/kernelrelease" 2>/dev/null || echo present)"
else
  note "kernel build" "run 'make kernel'"
fi
if [ -f "${IMAGE_DIR}/KERNEL" ]; then
  note "boot image KERNEL" "$(du -h "${IMAGE_DIR}/KERNEL" | cut -f1) (qcom-abl)"
else
  note "boot image KERNEL" "not built (make kernel)"
fi
[ -d "${ROOTFS_DIR}" ] && note "rootfs" "present"

echo
[ "$fail" -eq 0 ] && ok "preflight passed" || die "preflight found problems (see above)"
