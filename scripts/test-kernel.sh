#!/usr/bin/env bash
# test-kernel.sh — start a built kernel in a virtual machine with the boot options the handheld
# gives it, and load its modules. build-kernel.sh runs it on every kernel before it is packaged:
# a kernel that hangs before it can show anything looks the same on the handheld as a dead board.
#
#   scripts/test-kernel.sh IMAGE "BOOT OPTIONS" [MODULES DIR]
#
# MODULES DIR is the usr/lib/modules/<version> directory modules_install made. The virtual machine
# has none of the handheld's own hardware, so this proves the kernel starts and its modules fit it,
# not that every driver works.

source "$(dirname "$0")/lib.sh"

IMAGE="${1:?usage: test-kernel.sh IMAGE \"BOOT OPTIONS\" [MODULES DIR]}"
OPTIONS="${2:?usage: test-kernel.sh IMAGE \"BOOT OPTIONS\" [MODULES DIR]}"
MODULES="${3:-}"
: "${BOOT_TEST_TIMEOUT:=300}"

QEMU="$(command -v qemu-system-aarch64 || true)"
[ -n "${QEMU}" ] || die "no qemu-system-aarch64 to start the kernel with: run make host-setup"
[ -f "${IMAGE}" ] || die "no kernel at ${IMAGE}"
CC_TEST=gcc
[ "$(uname -m)" = aarch64 ] || CC_TEST="${CROSS:-aarch64-linux-gnu-}gcc"

work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
root="${work}/root"
mkdir -p "${root}"/{dev,proc,sys,modules}
"${CC_TEST}" -Os -static -nostdlib -ffreestanding -fno-stack-protector -fno-builtin \
  -mbranch-protection=none -o "${root}/init" "${STEAMLING_ROOT}/tests/kernel/init.c" \
  || die "the boot test's init did not compile"

# modules.dep names what each module needs, the ones to load first last. Every module goes after
# all of those, once.
if [ -n "${MODULES}" ]; then
  [ -f "${MODULES}/modules.dep" ] || die "no modules.dep in ${MODULES}"
  awk -F: '
    { name[NR] = $1; n = split($2, w, " "); need[$1] = ""
      for (i = n; i > 0; i--) need[$1] = need[$1] " " w[i] }
    function load(m,   w, n, i) {
      if (m in done) return
      done[m] = 1; n = split(need[m], w, " ")
      for (i = 1; i <= n; i++) load(w[i])
      print m
    }
    END { for (i = 1; i <= NR; i++) load(name[i]) }' "${MODULES}/modules.dep" > "${work}/order"
  while read -r m; do
    cp "${MODULES}/${m}" "${root}/modules/${m##*/}"
    printf '/modules/%s\n' "${m##*/}"
  done < "${work}/order" > "${root}/modules/list"
fi
( cd "${root}" && find . | cpio -o -H newc --quiet ) > "${work}/initramfs"

# Two processors, one with everything the Arm architecture has and one with little of it, take
# different paths through the start of the kernel. The options go in as they are and with one more
# after them, which moves what is on the stack while they are read. The test's own come last: a
# program's output goes to the last console= there is, and the handheld's (its screen, and quiet)
# would make a kernel that starts look like one that doesn't.
runs=(
  "max,pauth-impdef=on|${OPTIONS}"
  "cortex-a76|${OPTIONS} boot_test=1"
)
bad=0
for run in "${runs[@]}"; do
  cpu="${run%%|*}"
  log "starting the kernel on a virtual ${cpu%%,*}"
  timeout "${BOOT_TEST_TIMEOUT}" "${QEMU}" -M virt,gic-version=3 -cpu "${cpu}" -smp 4 -m 1536 \
    -nographic -nodefaults -no-reboot \
    -device virtio-serial-device -chardev stdio,id=c -device virtconsole,chardev=c \
    -kernel "${IMAGE}" -initrd "${work}/initramfs" \
    -append "${run#*|} console=hvc0 loglevel=5 panic=-1" < /dev/null 2>&1 \
    | tr -d '\r' > "${work}/log" || true
  why=""
  if ! grep -q '^boot-test: started' "${work}/log"; then why="it never got as far as running a program"
  elif ! grep -q '^boot-test: finished' "${work}/log"; then why="it stopped while its modules loaded"
  elif grep -q '^boot-test: module failed' "${work}/log"; then why="not every module loaded"
  elif grep -qE 'cut here|BUG: |Internal error|Oops|Unable to handle|Call trace:' "${work}/log"; then
    why="it reported an error of its own"
  fi
  [ -n "${why}" ] || { log "  $(sed -n 's/^boot-test: modules/modules/p' "${work}/log")"; continue; }
  bad=1
  warn "the kernel failed on ${cpu%%,*}: ${why}"
  if grep -q '[^[:space:]]' "${work}/log"; then tail -n 60 "${work}/log" >&2
  else warn "  it said nothing at all, not even an error"; fi
done
[ "${bad}" = 0 ] || die "this kernel failed its boot test (scripts/test-kernel.sh), so it is not packaged"
ok "the kernel starts with the handheld's boot options and loads its modules"
