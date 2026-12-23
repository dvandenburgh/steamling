#!/usr/bin/env bash
# lib-chroot.sh — mounting, unmounting and running inside the ARM chroots. Part of lib.sh.
# shellcheck disable=SC2034,SC2154  # shares its variables with lib.sh and the scripts

# Every mount only once, and the /dev binds private. On a systemd host (WSL with systemd=true
# included) every mount is shared, so a bind of /dev is a PEER of the host's /dev and whatever is
# mounted on or under it lands on the host too: a second bind over an interrupted build's leftovers
# covers the host's /dev/pts, and from then on nothing opens a terminal (sudo: "unable to allocate
# pty: No such device") until the mounts go or the machine restarts.
chroot_bind() {  # <source> <target>
  mountpoint -q "$2" && return 0
  mount --bind "$1" "$2"
  mount --make-private "$2"
}
chroot_mount() {
  local root="$1"
  chroot_bind /dev     "${root}/dev"
  chroot_bind /dev/pts "${root}/dev/pts"
  mountpoint -q "${root}/proc" || mount -t proc  proc  "${root}/proc"
  mountpoint -q "${root}/sys"  || mount -t sysfs sys   "${root}/sys"
  mountpoint -q "${root}/run"  || mount -t tmpfs tmpfs "${root}/run"
  chroot_resolv "${root}"
  # One package cache for the rootfs and every build chroot, so pacman fetches each file once
  # rather than once per chroot and per build. Files a chroot cached itself move into it.
  local pc="${root}/var/cache/pacman/pkg"
  if ! mountpoint -q "${pc}"; then
    mkdir -p "${PKG_CACHE_DIR}" "${pc}"
    find "${pc}" -maxdepth 1 -type f -name '*.pkg.tar.*' ! -name '*.part' \
      -exec mv -n -t "${PKG_CACHE_DIR}" {} + 2>/dev/null || true
    mount --bind "${PKG_CACHE_DIR}" "${pc}"
  fi
  prune_localrepo_copies
}

# pacman caches its file:// installs from build/localrepo too. A package rebuilt at the same version
# would then fail its checksum against the stale copy, so those never outlive a chroot session.
prune_localrepo_copies() {
  local f
  for f in "${LOCALREPO_DIR}"/*.pkg.tar.* "${LOCALREPO_SHARED_DIR}"/*.pkg.tar.*; do
    if [ -f "${f}" ]; then rm -f "${PKG_CACHE_DIR}/${f##*/}"; fi
  done
}

# Anything mounted below <dir>? Captured first: under pipefail a SIGPIPE'd findmnt | grep -q would
# read as "nothing mounted", and rm -rf follows bind mounts.
mounted_under() {
  local mounts
  mounts="$(findmnt -rno TARGET)" || return 0
  grep -q "^$1/" <<< "${mounts}"
}

# Give the chroot a working /etc/resolv.conf. On systemd-resolved hosts (Fedora,
# Arch, etc.) the host /etc/resolv.conf is a stub pointing at 127.0.0.53, which
# resolves nothing inside the chroot — so prefer the real upstream resolvers, and
# fall back to public DNS if only a localhost stub is available.
chroot_resolv() {
  local root="$1" src
  for src in /run/systemd/resolve/resolv.conf /etc/resolv.conf; do
    if [ -e "$src" ]; then
      rm -f "${root}/etc/resolv.conf"
      cp -L "$src" "${root}/etc/resolv.conf"
      break
    fi
  done
  # no -q on the last grep: it reads to the end, so pipefail can't see a SIGPIPE'd first grep
  if ! grep -E '^[[:space:]]*nameserver' "${root}/etc/resolv.conf" 2>/dev/null | grep -v '127\.' >/dev/null; then
    warn "no usable upstream resolver found in chroot — falling back to public DNS (1.1.1.1)"
    printf 'nameserver 1.1.1.1\nnameserver 8.8.8.8\n' > "${root}/etc/resolv.conf"
  fi
}

# Every mount below <root>, not just the ones chroot_mount makes: an interrupted build also leaves
# /localrepo{,-shared} and the Steam bake's /dev/shm, and builds before the private binds stacked
# /dev twice. Deepest first, each made private before it goes so the unmount cannot propagate to
# the host's /dev, and repeated until nothing is left (a stacked mount needs one pass per layer).
unmount_under() {  # <root>; fails if anything is still mounted below it
  local root="$1" t _
  for _ in 1 2 3 4 5 6 7 8; do
    mounted_under "${root}" || return 0
    while IFS= read -r t; do
      mount --make-private "${t}" 2>/dev/null || true
      umount -l "${t}" 2>/dev/null || true
    done < <(findmnt -rno TARGET | awk -v r="${root}/" 'index($0, r) == 1 { print length($0) "\t" $0 }' \
               | sort -rn | cut -f2-)
  done
  ! mounted_under "${root}"
}

chroot_umount() {
  local root="$1"
  unmount_under "${root}" || warn "still mounted under ${root} after unmounting: $(findmnt -rno TARGET | grep "^${root}/" | tr '\n' ' ')"
  prune_localrepo_copies
}

# Put the host's qemu-aarch64 into the rootfs when cross-building from x86_64.
maybe_install_qemu() {
  local root="$1" entry flags interp src
  [ "$(uname -m)" = "aarch64" ] && return 0   # native, nothing to do
  # The chroots run under qemu via binfmt_misc, and makepkg's `sudo pacman` only gains root if
  # the handler has flag C. Debian/Ubuntu register qemu-aarch64 without it (it shows POF).
  entry="$(grep -l '^magic 7f454c46020101.*0200b700$' /proc/sys/fs/binfmt_misc/* 2>/dev/null | head -n 1 || true)"
  { [ -n "${entry}" ] && grep -qx enabled "${entry}"; } \
    || die "no enabled aarch64 binfmt handler on $(uname -m): install qemu-user-static (qemu-user-binfmt on Ubuntu 26.04 and later) with its binfmt registration (systemd-binfmt or binfmt-support)"
  flags="$(sed -n 's/^flags: //p' "${entry}")"
  case "${flags}" in
    *C*) ;;
    *) die "binfmt ${entry##*/} has flags '${flags}', without C: sudo in the build chroot cannot gain root.
  Copy its line from /usr/lib/binfmt.d/ into /etc/binfmt.d/ with 'C' added to the flags, then run
  'systemctl restart systemd-binfmt'" ;;
  esac
  # The registration names the qemu it runs: qemu-aarch64-static on most distros, plain
  # qemu-aarch64 where qemu-user itself is static (Ubuntu 26.04, Debian's newer qemu). Copy that
  # one to the same path in the chroot, for a registration without the F flag.
  interp="$(sed -n 's/^interpreter //p' "${entry}")"
  src="${interp:-${QEMU_AARCH64_STATIC}}"
  [ -f "${src}" ] || src="${QEMU_AARCH64_STATIC}"
  [ -f "${src}" ] || die "cross-building on $(uname -m) needs ${interp:-${QEMU_AARCH64_STATIC}}, the qemu the aarch64 binfmt handler runs: reinstall qemu-user-static (qemu-user-binfmt on Ubuntu 26.04 and later)"
  install -Dm755 "${src}" "${root}${interp:-${QEMU_AARCH64_STATIC}}"
}
