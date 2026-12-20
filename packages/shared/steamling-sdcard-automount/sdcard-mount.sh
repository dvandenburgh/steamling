#!/bin/bash
# sdcard-mount.sh - udev-driven SD automount. It also tells the running client over
# steam://addlibraryfolder, or a card inserted while Steam runs never appears in Storage. ext4 is
# mounted through an idmap (1000 <-> 1001) so cards roam to real SteamOS devices; a chown
# would stamp 1001 on disk instead.
. /usr/lib/steamling/log.sh

usage()
{
    echo "Usage: $0 {add|remove} device_name (e.g. mmcblk0p1)"
    exit 1
}

if [[ $# -ne 2 ]]; then
    usage
fi

ACTION=$1
DEVBASE=$2
DEVICE="/dev/${DEVBASE}"

# deck is 1001 on steamling (1000 was ALARM's default login); every SteamOS device numbers deck 1000.
STEAM_UID=1001
STEAMOS_UID=1000
STEAM_HOME=/home/deck
# Native ARM client: Valve's ubuntu12_32 bootstrap is x86 and will not exec on aarch64.
STEAM_CLIENT_DIR="${STEAM_HOME}/.local/share/Steam/steamrtarm64"
STEAM_LDLP="${STEAM_CLIENT_DIR}:${STEAM_HOME}/.local/share/Steam/lib/aarch64-linux-gnu"

# findmnt, not a parse of `mount`: a label with a space in it splits there.
MOUNT_POINT=$(findmnt -n -o TARGET --source "${DEVICE}" 2>/dev/null | head -n 1)

urlencode()
{
    [ -z "$1" ] || echo -n "$@" | hexdump -v -e '/1 "%02x"' | sed 's/\(..\)/%\1/g'
}

# Run inside the deck user's systemd session so the client inherits the right DBus/pipe env.
notify_steam()
{
    local url_action=$1
    local url=$2
    if pgrep -x "steam" > /dev/null; then
        systemd-run -M ${STEAM_UID}@ --user --collect --wait \
            /bin/sh -c "cd '${STEAM_CLIENT_DIR}' && LD_LIBRARY_PATH='${STEAM_LDLP}' ./steam steam://${url_action}/${url}" \
            || echo "notify_steam: steam://${url_action} send failed (non-fatal)"
    fi
}

# With the emulation layer in, a card's Emulation/ROMs joins the ES-DE games list
# (steamling-roms-sync). Nothing to do without the layer, or with nobody logged in yet: the
# login's own steamling-roms-init catches up then.
sync_roms()
{
    [[ -x /usr/bin/steamling-roms-sync ]] || return 0
    # The ROM folders are made by the deck user, which can't write to a card whose top folder
    # belongs to root (formatted on another computer, say). Make the top two here, as root and
    # owned by deck; the per-system folders under them the sync makes itself.
    if [[ -n ${MOUNT_POINT} && ! -d ${MOUNT_POINT}/Emulation/ROMs ]] && /usr/bin/mountpoint -q -- "${MOUNT_POINT}"; then
        try /usr/bin/install -d -o "${STEAM_UID}" -g "${STEAM_UID}" -- \
            "${MOUNT_POINT}/Emulation" "${MOUNT_POINT}/Emulation/ROMs"
    fi
    # A card already in at boot is mounted before deck's user manager is up; the sync that runs
    # at login (steamling-roms-init) covers it then, so only a running manager is asked.
    if [[ -S /run/user/${STEAM_UID}/bus ]]; then
        try systemctl -M "${STEAM_UID}@" --user start --no-block steamling-roms-sync.service
    fi
}

do_mount()
{
    if [[ -n ${MOUNT_POINT} ]]; then
        echo "Warning: ${DEVICE} is already mounted at ${MOUNT_POINT}"
        exit 1
    fi

    dev_json=$(lsblk -o PATH,LABEL,FSTYPE --json -- "$DEVICE" | jq '.blockdevices[0]')
    ID_FS_LABEL=$(jq -r '.label | select(type == "string")' <<< "$dev_json")
    ID_FS_TYPE=$(jq -r '.fstype | select(type == "string")' <<< "$dev_json")

    # The label names a folder under /run/media/deck and comes off the card, so one that would
    # leave that folder ("..", or anything with a slash) is not used.
    LABEL=${ID_FS_LABEL}
    case "${LABEL}" in
        ""|.|..|*/*) LABEL=${DEVBASE} ;;
        *) /usr/bin/mountpoint -q -- "/run/media/deck/${LABEL}" && LABEL+="-${DEVBASE}" ;;
    esac
    MOUNT_POINT="/run/media/deck/${LABEL}"

    echo "Mount point: ${MOUNT_POINT}"

    /bin/mkdir -p -- "${MOUNT_POINT}"

    # identity except the 1000/1001 swap, or every other owner (lost+found) becomes nobody
    TAIL_START=$((STEAM_UID + 1))
    TAIL_COUNT=$((4294967295 - TAIL_START))
    IDMAP="u:0:0:${STEAMOS_UID} u:${STEAMOS_UID}:${STEAM_UID}:1 u:${STEAM_UID}:${STEAMOS_UID}:1 u:${TAIL_START}:${TAIL_START}:${TAIL_COUNT}"
    IDMAP+=" g:0:0:${STEAMOS_UID} g:${STEAMOS_UID}:${STEAM_UID}:1 g:${STEAM_UID}:${STEAMOS_UID}:1 g:${TAIL_START}:${TAIL_START}:${TAIL_COUNT}"
    # lazytime keeps file time updates in memory until the file's data is written anyway (or a day
    # passes, or the card is unmounted), so a game rewriting its saves and logs doesn't also cost the
    # card a metadata write each time; noatime already leaves reads alone.
    OPTS="rw,noatime,lazytime,X-mount.idmap=${IDMAP}"

    # Steam only handles ext4 external drives, which is what its own "Format" produces.
    if [[ ${ID_FS_TYPE} != "ext4" ]]; then
       echo "Error mounting ${DEVICE}: wrong fstype: ${ID_FS_TYPE} - ${dev_json}"
       /bin/rmdir -- "${MOUNT_POINT}" 2>/dev/null
       exit 2
    fi

    if ! /bin/mount -o "${OPTS}" -- "${DEVICE}" "${MOUNT_POINT}"; then
        echo "Error mounting ${DEVICE} (status = $?)"
        /bin/rmdir -- "${MOUNT_POINT}"
        exit 1
    fi

    echo "**** Mounted ${DEVICE} at ${MOUNT_POINT} ****"

    notify_steam addlibraryfolder "$(urlencode "${MOUNT_POINT}")"
    sync_roms
}

do_unmount()
{
    if [[ -z ${MOUNT_POINT} ]]; then
        echo "Warning: ${DEVICE} is not mounted"
    else
        notify_steam removelibraryfolder "$(urlencode "${MOUNT_POINT}")"
        /bin/umount -l -- "${DEVICE}"
        echo "**** Unmounted ${DEVICE}"
    fi

    for f in /run/media/deck/* ; do
        [[ -e $f ]] || continue
        if [[ -n $(/usr/bin/find "$f" -maxdepth 0 -type d -empty) ]]; then
            if ! /usr/bin/mountpoint -q -- "$f"; then
                echo "**** Removing mount point $f"
                /bin/rmdir "$f"
            fi
        fi
    done
    sync_roms
}

case "${ACTION}" in
    add)
        do_mount
        ;;
    remove)
        do_unmount
        ;;
    *)
        usage
        ;;
esac
