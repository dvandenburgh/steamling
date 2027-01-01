#!/usr/bin/env bash
# build-sd-image.sh - flashable SD image, laid out the way the device's ABL expects:
#   p1 fat32 "${SD_BOOT_PARTNAME}": /KERNEL, the OpenABL kit (openabl/) and, with BOOT_BLS=1,
#      the Boot Loader Spec entry OpenABL 1.3 boots (steamling/Image, dtbs/, loader/entries/)
#   p2 btrfs "${ROOT_LABEL}": subvols @ @home @snapshots @pacman-cache @var-log
# The kernel mounts root by PARTUUID (no initramfs) and boots the btrfs DEFAULT subvol: the
# cmdline and fstab must never name one, that is what lets steamling-rollback switch roots.
# Prereqs: `sudo make build` + `make kernel`. Run as root (loop + mount).

source "$(dirname "$0")/lib.sh"
need_linux
need_root sd-image
for t in parted sgdisk mkfs.vfat mkfs.btrfs btrfs losetup rsync chroot truncate du; do need_tool "$t"; done   # sgdisk: gptfdisk pkg

KERNEL_IMG="${IMAGE_DIR}/KERNEL"
KOUT="${KERNEL_BUILD_DIR}/out"   # per-SoC (set in lib.sh)
OUT="${IMAGE_DIR}/steamling-${SOC}-sd.img"   # one image per SoC family -> name it so

[ -f "${KERNEL_IMG}" ] || die "no ${KERNEL_IMG} — run 'make kernel' first"
[ -d "${ROOTFS_DIR}" ] || die "no rootfs at ${ROOTFS_DIR} — run 'sudo make build' first"
[ ! -e "${ROOTFS_DIR}.incomplete" ] \
  || die "the rootfs at ${ROOTFS_DIR} is from a build that stopped part way — run 'sudo make build' again first"

LOOP=""; MNT=""; PARTIAL=""
cleanup() {
  # -R: the root mount carries the subvol mounts (@home etc.) beneath it
  [ -n "${MNT}" ] && mountpoint -q "${MNT}" && umount -R "${MNT}" 2>/dev/null || true
  [ -n "${MNT}" ] && rmdir "${MNT}" 2>/dev/null || true
  [ -n "${LOOP}" ] && losetup -d "${LOOP}" 2>/dev/null || true
  # A build that stopped part way leaves an image that looks finished but doesn't boot; it must
  # not sit under the name people flash and publish-image.sh compresses.
  if [ -n "${PARTIAL}" ]; then
    rm -f "${PARTIAL}"
    warn "SD image build stopped part way; removed the unfinished ${PARTIAL##*/}"
  fi
}
trap cleanup EXIT

# `make build` may predate the kernel, so the modules land here (idempotent).
ensure_kernel_in_rootfs() {
  if [ -f "${KOUT}/soc" ] && [ "$(cat "${KOUT}/soc")" != "${SOC}" ]; then
    die "${KOUT} was built for SOC=$(cat "${KOUT}/soc"), not ${SOC} — run 'make kernel DEVICE=${DEVICE}' first"
  fi
  if [ -d "${KOUT}/modroot/lib/modules" ]; then
    local kver; kver="$(cat "${KOUT}/kernelrelease" 2>/dev/null)"
    log "syncing steamling modules (${kver}) into rootfs + removing generic kernel"
    chroot "${ROOTFS_DIR}" pacman -Rdd --noconfirm linux-aarch64 2>/dev/null || true
    # host-owned build output; rsync -a would carry uid 1000 into the rootfs (gate in main)
    rsync -a --chown=root:root "${KOUT}/modroot/lib/modules/" "${ROOTFS_DIR}/usr/lib/modules/"
    [ -n "${kver}" ] && chroot "${ROOTFS_DIR}" depmod "${kver}" 2>/dev/null || true
  else
    warn "no kernel modules in ${KOUT} — rootfs may lack matching modules"
  fi
}

# ABL kit at the FAT root: stock Android mounts this FAT, so a factory device is provisioned
# from the SD alone. Inert at boot.
copy_abl_kit() {
  local mnt="$1" kit="${ROOTFS_DIR}/usr/share/steamling/bootloader/openabl"
  [ -f "${kit}/abl_signed-${SOC^^}.elf" ] \
    || die "${kit#${ROOTFS_DIR}}/abl_signed-${SOC^^}.elf missing from the rootfs — is steamling-bootloader-${SOC} built and installed? (make packages + make build)"
  # The kit contains regular files. FAT supplies ownership and permissions from its mount options.
  rsync -rt "${kit}" "${mnt}/"
}

# What belongs to one machine only, and was made on this one. The keyring's secret key above all:
# pacman trusts it fully, so with it in a public image anyone could sign packages for every
# handheld. steamling-keyring makes each its own a minute after its first boot; until then the
# public half still checks signatures. The machine id and the random seed are made at boot.
drop_build_secrets() {
  local root="$1" ring="$1/etc/pacman.d/gnupg"
  [ -s "${ring}/pubring.gpg" ] || [ -s "${ring}/pubring.kbx" ] \
    || die "the image has no pacman keyring at /etc/pacman.d/gnupg, so it could never update"
  [ -x "${root}/usr/lib/steamling/steamling-keyring" ] \
    || die "steamling-keyring is not in the rootfs (rebuild steamling-base), so handhelds would never get a pacman key of their own"
  find "${ring}/private-keys-v1.d" "${ring}/openpgp-revocs.d" -type f -delete 2>/dev/null || true
  rm -f "${ring}"/S.* "${ring}/secring.gpg" "${ring}/steamling-own-key" \
    "${root}"/etc/ssh/ssh_host_*_key{,.pub} \
    "${root}/var/lib/systemd/random-seed" "${root}/var/lib/systemd/credential.secret" \
    "${root}/var/lib/NetworkManager/secret_key"
  : > "${root}/etc/machine-id"
  # Checked, not assumed: this can't be taken back once an image is out.
  [ -z "$(find "${ring}" -name '*.key' -print -quit)" ] \
    || die "a secret pacman key is still in the image's /etc/pacman.d/gnupg"
}

firstboot_config() {
  local root="$1"
  log "configuring first boot (root login, fstab, sshd_config, network, hostname)"
  progress_detail "configuring first boot"
  echo "root:${SD_ROOT_PASSWORD}" | chroot "${root}" chpasswd
  cat > "${root}/etc/fstab" <<EOF
# steamling
# The root line names NO subvol on purpose: the kernel boots the btrfs DEFAULT subvolume,
# which is how steamling-rollback switches roots without touching boot config.
# noatime + zstd:1 keep the device's own writes cheap; the image was populated at zstd:3.
PARTUUID=${SD_ROOT_PARTUUID}  /                  btrfs  rw,noatime,compress=zstd:1                       0 0
PARTUUID=${SD_ROOT_PARTUUID}  /home              btrfs  rw,noatime,compress=zstd:1,subvol=@home          0 0
PARTUUID=${SD_ROOT_PARTUUID}  /.snapshots        btrfs  rw,noatime,compress=zstd:1,subvol=@snapshots     0 0
PARTUUID=${SD_ROOT_PARTUUID}  /var/cache/pacman  btrfs  rw,noatime,compress=zstd:1,subvol=@pacman-cache  0 0
PARTUUID=${SD_ROOT_PARTUUID}  /var/log           btrfs  rw,noatime,compress=zstd:1,subvol=@var-log       0 0
PARTUUID=${SD_BOOT_PARTUUID}  /flash             vfat   rw,noatime,nofail                                0 2
EOF
  echo "steamling" > "${root}/etc/hostname"
  # ALARM ships no /etc/localtime; without the symlink, timezone changes in the UI have nothing
  # to land in and silently stay UTC.
  chroot "${root}" ln -sfn "/usr/share/zoneinfo/${SD_TIMEZONE:-UTC}" /etc/localtime

  if [ -d "${STEAMLING_ROOT}/overlay" ]; then
    log "installing overlay (image-only seeds)"
    # --chown is REQUIRED: rsync -a would stamp / and /etc with the host user's uid 1000, and
    # capability-bounded services (timedated) then cannot write there. The gate in main catches it.
    # A checkout's ignored Python caches are not image content.
    rsync -a --chown=root:root --exclude=__pycache__ "${STEAMLING_ROOT}/overlay/" "${root}/"
  fi

  # Steam shows its first-run setup (language, time zone, Wi-Fi) only while this file exists;
  # without it a fresh image opens on the sign-in screen with no network. steamling-oobe-marker
  # removes it once setup is done.
  : > "${root}/etc/steamos-oobe-image"

  # PipeWire refuses root and Proton's bwrap wants a normal user. uid 1001 stays: installed
  # devices carry it and the SD idmap keys on it.
  log "creating non-root 'deck' session user (audio + Proton need a normal user)"
  chroot "${root}" useradd -m -u 1001 -U -s /bin/bash -G video,render,input,audio,seat,wheel deck 2>/dev/null || true
  echo "deck:${SD_DECK_PASSWORD:-${SD_ROOT_PASSWORD}}" | chroot "${root}" chpasswd
  # The compute DSP's node and DMA heap belong to fastrpc (the fastrpc package's sysusers group).
  # Apart from the useradd, so a group that isn't there can't stop deck being created.
  chroot "${root}" usermod -aG fastrpc deck 2>/dev/null || true
  # ALARM's default login (password `alarm`, wheel) is a known root credential once SSH is on.
  chroot "${root}" userdel -r alarm 2>/dev/null || true
  # XDG dirs exist from first boot, before xdg-user-dirs writes its config at first login.
  for d in Desktop Documents Downloads Music Pictures Videos; do
    mkdir -p "${root}/home/deck/${d}"
  done
  # useradd -m skips /etc/skel when the home already exists (the overlay made it).
  chroot "${root}" cp -n /etc/skel/.bash_profile /etc/skel/.bashrc /home/deck/ 2>/dev/null || true
  # includes the Steam tree build-image.sh pre-extracted as root
  chroot "${root}" chown -R deck:deck /home/deck
  # The launcher has no network fallback: without the baked client, first boot fails.
  [ -x "${root}/home/deck/.local/share/Steam/steamrtarm64/steam" ] \
    || die "Steam client not pre-extracted in the rootfs (/home/deck/.local/share/Steam) — run 'sudo make build' first."

  chroot "${root}" systemctl --global enable pipewire.socket pipewire-pulse.socket wireplumber.service 2>/dev/null || true
  chroot "${root}" systemctl enable steamling-fancontrol.service 2>/dev/null || true
  chroot "${root}" systemctl enable steamling-decky-sync.service steamling-decky-loader.service steamling-decky-ui.path 2>/dev/null || true
  # steamling-flathub.service deliberately absent: at boot it fails on DNS (the NM dispatcher starts it).

  # iwd must not run its own netconfig or it fights NM for DHCP.
  install -d -m 755 "${root}/etc/NetworkManager/conf.d"
  # Country stays for 5 GHz regdom
  install -d -m 755 "${root}/etc/iwd"
  {
    echo "[General]"
    [ -n "${SD_WIFI_COUNTRY}" ] && echo "Country=${SD_WIFI_COUNTRY}"
    echo "EnableNetworkConfiguration=false"
  } > "${root}/etc/iwd/main.conf"
  ln -sf /run/systemd/resolve/stub-resolv.conf "${root}/etc/resolv.conf"

  # ALARM enables networkd; managing no interface here, its wait-online holds
  # network-online.target for the full 120 s on every boot. resolved stays (NM uses it).
  chroot "${root}" systemctl disable systemd-networkd.service systemd-networkd.socket \
        systemd-networkd-wait-online.service \
        systemd-networkd-varlink.socket systemd-networkd-resolve-hook.socket \
        systemd-networkd-varlink-metrics.socket >/dev/null 2>&1 || true

  if [ -n "${SD_WIFI_SSID}" ]; then
    # an empty PSK only surfaces as an association failure on the device
    [ -n "${SD_WIFI_PSK}" ] || die "SD_WIFI_SSID='${SD_WIFI_SSID}' is set but SD_WIFI_PSK is empty. Pass SD_WIFI_PSK='<password>' (note: 'sudo VAR=… make' must not drop it)."
    log "pre-seeding Wi-Fi (NetworkManager + iwd backend) for SSID '${SD_WIFI_SSID}'${SD_WIFI_COUNTRY:+, country ${SD_WIFI_COUNTRY}}"
    install -d -m 700 "${root}/etc/NetworkManager/system-connections"
    cat > "${root}/etc/NetworkManager/system-connections/${SD_WIFI_SSID}.nmconnection" <<EOF
[connection]
id=${SD_WIFI_SSID}
type=wifi
interface-name=wlan0
autoconnect=true

[wifi]
mode=infrastructure
ssid=${SD_WIFI_SSID}

[wifi-security]
key-mgmt=wpa-psk
psk=${SD_WIFI_PSK}

[ipv4]
method=auto

[ipv6]
method=auto
EOF
    chmod 600 "${root}/etc/NetworkManager/system-connections/${SD_WIFI_SSID}.nmconnection"

    # NM 1.56's iwd backend never hands the keyfile PSK to iwd (activation dead-ends at
    # need-auth), so iwd gets the passphrase directly and NM reflects its connection.
    # Plain-ASCII SSIDs only: iwd hex-encodes other names as =<hex>.psk.
    install -d -m 700 "${root}/var/lib/iwd"
    cat > "${root}/var/lib/iwd/${SD_WIFI_SSID}.psk" <<EOF
[Security]
Passphrase=${SD_WIFI_PSK}
EOF
    chmod 600 "${root}/var/lib/iwd/${SD_WIFI_SSID}.psk"
    [ -z "${SD_WIFI_COUNTRY}" ] && warn "SD_WIFI_COUNTRY unset — world regdom; 5 GHz won't associate"
  fi

  # One unit per call: systemctl enable is all-or-nothing, so in a batch one missing unit would
  # quietly leave every other one off too. What game mode can't run without is fatal: the session
  # and the root expansion, the network Steam signs in over, and the controller. The rest only
  # warn (seatd included: the session's seat comes from logind, through its PAM login).
  # upower + udisks2 are D-Bus-activatable, but Steam queries them once at startup and never
  # retries. fstrim: btrfs already discards freed space as it goes (discard=async, the kernel's
  # default on flash), but it skips small extents, and the /flash FAT doesn't discard at all; the
  # weekly trim catches both. No USB gadget on purpose.
  local u
  for u in steamling-session.service steamling-expand-root.service \
           NetworkManager.service iwd.service inputplumber.service; do
    chroot "${root}" systemctl enable "${u}" >/dev/null \
      || die "could not enable ${u} in the image (is the package that ships it installed?)"
  done
  for u in seatd.service systemd-resolved.service bluetooth.service upower.service udisks2.service \
           fstrim.timer steamling-lavd.service; do
    chroot "${root}" systemctl enable "${u}" >/dev/null 2>&1 || warn "could not enable ${u} in the image"
  done
  # A well-known password is baked in, so sshd ships off. ALARM enables it: disable, not skip.
  if [ "${SD_SSH}" = on ]; then
    warn "SSH is on — this image accepts SSH logins with the baked-in password"
    chroot "${root}" systemctl enable sshd >/dev/null 2>&1 || true
  else
    for u in sshd.service sshd.socket; do
      chroot "${root}" systemctl disable "${u}" >/dev/null 2>&1 || true
    done
  fi
  for u in pipewire.socket pipewire-pulse.socket wireplumber.service steamling-proton-prep.service; do
    chroot "${root}" systemctl --global enable "${u}" >/dev/null 2>&1 \
      || warn "could not enable the ${u} user unit in the image"
  done
}

main() {
  ensure_kernel_in_rootfs

  local root_mib img_mib boot_end
  root_mib=$(( $(du -sm "${ROOTFS_DIR}" | cut -f1) + SD_SLACK_MIB ))
  img_mib=$(( 1 + SD_BOOT_MIB + root_mib + 1 ))
  boot_end=$(( 1 + SD_BOOT_MIB ))
  log "creating ${OUT} (~${img_mib} MiB = ${SD_BOOT_MIB} boot + ${root_mib} root)"
  progress_detail "partitioning a ${img_mib} MiB image"
  mkdir -p "${IMAGE_DIR}"
  rm -f "${OUT}"
  PARTIAL="${OUT}"
  truncate -s "${img_mib}M" "${OUT}"

  log "partitioning (GPT: ${SD_BOOT_PARTNAME} fat32 + ${ROOT_LABEL} btrfs)"
  parted -s "${OUT}" mklabel gpt
  parted -s "${OUT}" mkpart "${SD_BOOT_PARTNAME}" fat32 1MiB "${boot_end}MiB"
  parted -s "${OUT}" mkpart "${ROOT_LABEL}"        btrfs "${boot_end}MiB" 100%
  parted -s "${OUT}" set 1 legacy_boot on
  # Fixed GUIDs: the image fstab pins them, so an internal install with the same partition
  # name and label can never steal the SD boot's root.
  sgdisk --partition-guid=1:"${SD_BOOT_PARTUUID}" \
         --partition-guid=2:"${SD_ROOT_PARTUUID}" "${OUT}" >/dev/null

  LOOP="$(losetup --show -fP "${OUT}")"
  log "loop: ${LOOP}"
  udevadm settle 2>/dev/null || sleep 1
  [ -e "${LOOP}p1" ] && [ -e "${LOOP}p2" ] || die "loop partitions ${LOOP}p1/p2 did not appear"

  mkfs.vfat -F 32 -n "${SD_FAT_LABEL}" "${LOOP}p1" >/dev/null
  mkfs.btrfs -f -q -L "${ROOT_LABEL}" "${LOOP}p2"   # defaults: DUP metadata (SD cards eat metadata), 16K nodes

  MNT="$(mktemp -d)"
  mount "${LOOP}p1" "${MNT}"
  cp "${KERNEL_IMG}" "${MNT}/KERNEL"
  ( cd "${MNT}" && md5sum KERNEL > KERNEL.md5 )
  # The Boot Loader Spec entry OpenABL 1.3 needs, from the rootfs's own kernel and cmdline, the
  # way the device writes it after an update (the profile's BOOT_BLS turns it on).
  if [ "${BOOT_BLS:-0}" = 1 ]; then
    log "writing the Boot Loader Spec entry (steamling/Image, dtbs/, loader/entries/)"
    "${ROOTFS_DIR}/usr/lib/steamling/steamling-bls" write "${MNT}" "${ROOTFS_DIR}" \
      || die "steamling-bls could not write the boot entry onto the card"
  fi
  copy_abl_kit "${MNT}"
  sync; umount "${MNT}"

  # @ becomes the fs DEFAULT subvol, which is what the kernel boots (see the header).
  # zstd:3 here costs the device nothing: the level is encoder-side only.
  log "creating btrfs subvolumes (@ @home @snapshots @pacman-cache @var-log)"
  mount -o compress=zstd:3 "${LOOP}p2" "${MNT}"
  local sv
  for sv in @ @home @snapshots @pacman-cache @var-log; do
    btrfs subvolume create "${MNT}/${sv}" >/dev/null
  done
  btrfs subvolume set-default "$(btrfs inspect-internal rootid "${MNT}/@")" "${MNT}"
  umount "${MNT}"
  mount -o compress=zstd:3,subvol=@ "${LOOP}p2" "${MNT}"
  mkdir -p "${MNT}/home" "${MNT}/.snapshots" "${MNT}/var/cache/pacman" "${MNT}/var/log"
  for sv in @home:home @snapshots:.snapshots @pacman-cache:var/cache/pacman @var-log:var/log; do
    mount -o "compress=zstd:3,subvol=${sv%%:*}" "${LOOP}p2" "${MNT}/${sv#*:}"
  done

  log "copying rootfs -> root partition (takes a bit)"
  progress_detail "copying the rootfs into the image"
  rsync -aHAX --numeric-ids "${ROOTFS_DIR}/" "${MNT}/"
  # No sync dbs in the image: the build's unsigned localrepo db is "not newer" than the live
  # one on first -Sy, so pacman keeps it and pairs it with the live .sig = "signature is invalid".
  rm -f "${MNT}/var/lib/pacman/sync/"*.db "${MNT}/var/lib/pacman/sync/"*.db.sig
  firstboot_config "${MNT}"
  drop_build_secrets "${MNT}"
  # Ownership gate: a host->rootfs copy without --chown leaks uid 1000 and silently breaks
  # capability-bounded services. Each subvol is its own st_dev, so -xdev needs every one
  # listed; @home is skipped on purpose.
  local gate
  for gate in "${MNT}" "${MNT}/var/log" "${MNT}/var/cache/pacman" "${MNT}/.snapshots"; do
    leaked="$(find "${gate}" -xdev \( -uid 1000 -o -gid 1000 \) -print -quit)"
    [ -z "${leaked}" ] || die "host-owned (uid/gid 1000) path leaked into the image: ${leaked#${MNT}} — a host->rootfs rsync needs --chown=root:root"
  done
  # The size formula uses uncompressed du and trusts zstd to outweigh DUP metadata; catch it
  # here rather than ENOSPC on first boot.
  local free_kib
  free_kib="$(df --output=avail -k "${MNT}" | tail -1 | tr -d ' ')"
  [ "${free_kib}" -ge $(( 512 * 1024 )) ] \
    || die "btrfs root has only $(( free_kib / 1024 )) MiB free after populate (< 512 MiB) — raise SD_SLACK_MIB or check compression"
  sync; umount -R "${MNT}"; rmdir "${MNT}"; MNT=""
  losetup -d "${LOOP}"; LOOP=""; PARTIAL=""
  trap - EXIT

  ok "SD image ready -> ${OUT}  ($(du -h "${OUT}" | cut -f1))"
  echo
  log "Flash it (DOUBLE-CHECK the device with lsblk first!):"
  echo "    sudo dd if=${OUT} of=/dev/sdX bs=4M conv=fsync status=progress"
  log "Then insert into the device (${DEVICE_PRETTY:-${DEVICE}}) and boot. root password: ${SD_ROOT_PASSWORD}"
  [ "${SD_SSH}" = on ] || log "SSH is OFF in this image (build with --ssh or SSH=1, or turn it on in Steamling Tools)."
  log "Internal ROCKNIX is untouched; remove the SD to boot it again."
}
main "$@"
