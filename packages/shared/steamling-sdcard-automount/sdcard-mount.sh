#!/bin/bash
# sdcard-mount.sh - udev-driven SD automount. It also tells the running client over
# steam://addlibraryfolder, or a card inserted while Steam runs never appears in Storage. ext4 is
# mounted through an idmap (1000 <-> 1001) so cards roam to real SteamOS devices; a chown
# would stamp 1001 on disk instead.
. /usr/lib/steamling/log.sh

usage()
{
    echo "Usage: $0 {add|remove|folders} device_name (e.g. mmcblk0p1)"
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
MOUNT_POINT=$(findmnt -nl -o TARGET --source "${DEVICE}" 2>/dev/null | head -n 1)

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

# Each game's Windows folder (steamapps/compatdata/<id>) runs from the handheld, where its small
# files don't wait for the card; steamling-card-prefixes moves them and keeps the card's saves up to
# date. Here the handheld's folder goes over the card's, which stays reachable next to it. That one
# has to come after the card in the alphabet: Steam takes a drive's first mount point for its own.
CARD_CONF=/etc/steamling/card.conf
CARD_STORES=${STEAM_HOME}/.local/share/steamling/cards
CARD_PREFIXES=/usr/lib/steamling/steamling-card-prefixes

as_deck()
{
    setpriv --reuid "${STEAM_UID}" --regid "${STEAM_UID}" --init-groups env HOME="${STEAM_HOME}" "$@"
}

bind_folders()
{
    local apps="${MOUNT_POINT}/steamapps" uuid store
    [[ -x ${CARD_PREFIXES} && -d ${apps} ]] || return 0
    uuid=$(lsblk -no UUID -- "${DEVICE}")
    [[ ${uuid} =~ ^[0-9A-Fa-f-]+$ ]] || return 0
    /usr/bin/mountpoint -q -- "${apps}/compatdata" && return 0
    # A card that's in at boot can be quicker than /home.
    for _ in $(seq 30); do
        [[ -d ${STEAM_HOME} ]] && break
        sleep 1
    done
    store=${CARD_STORES}/${uuid}
    # Turned off, the ones that are still here have to be seen until they're back on the card.
    if grep -qsE '^WINDOWS_FOLDERS="?card"?$' "${CARD_CONF}" \
        && [[ -z $(find "${store}/prefixes" -mindepth 1 -maxdepth 1 -type d -print -quit 2>/dev/null) ]]; then
        return 0
    fi
    as_deck mkdir -p -- "${apps}/compatdata" "${apps}/compatdata.card" "${store}/prefixes" || return 0
    /bin/mount --bind -- "${apps}/compatdata" "${apps}/compatdata.card" || return 0
    # On its own, or the kernel repeats the next mount here: both are the same folder of the card, and
    # systemd has every mount shared. The card's folder would be out of reach behind the handheld's.
    if /bin/mount --make-private -- "${apps}/compatdata.card" \
        && as_deck "${CARD_PREFIXES}" prepare "${apps}/compatdata.card" "${store}" \
        && /bin/mount --bind -- "${store}/prefixes" "${apps}/compatdata"; then
        systemctl start --no-block "steamling-card-prefixes@${uuid}.service"
    else
        echo "The Windows folders stay on the card"
        /bin/umount -- "${apps}/compatdata.card"
    fi
}

# The switch in Governor was used.
do_folders()
{
    local uuid
    [[ -n ${MOUNT_POINT} ]] || return 0
    uuid=$(lsblk -no UUID -- "${DEVICE}")
    if /usr/bin/mountpoint -q -- "${MOUNT_POINT}/steamapps/compatdata"; then
        systemctl restart --no-block "steamling-card-prefixes@${uuid}.service"
    elif ! pgrep -f 'SteamLaunch AppId=' > /dev/null; then
        # under a running game it waits for the next restart
        bind_folders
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

    bind_folders
    notify_steam addlibraryfolder "$(urlencode "${MOUNT_POINT}")"
    sync_roms
    # Steam makes its folder on a card that was just formatted, and the first game may come right after.
    if [[ ! -d ${MOUNT_POINT}/steamapps ]] && pgrep -x steam > /dev/null; then
        for _ in $(seq 60); do
            sleep 1
            [[ -d ${MOUNT_POINT}/steamapps ]] && { bind_folders; break; }
        done
    fi
}

do_unmount()
{
    if [[ -z ${MOUNT_POINT} ]]; then
        echo "Warning: ${DEVICE} is not mounted"
    else
        notify_steam removelibraryfolder "$(urlencode "${MOUNT_POINT}")"
        # by its folder: the card is mounted in two places, and what's mounted on it goes along
        /bin/umount -l -- "${MOUNT_POINT}"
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
    folders)
        do_folders
        ;;
    *)
        usage
        ;;
esac
