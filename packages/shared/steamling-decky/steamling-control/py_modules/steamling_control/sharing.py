import threading
from pathlib import Path

from .system import run_cmd

# one implementation for both UIs (steamling-tools owns it)
SHARE = "/usr/bin/steamling-share"

# Polled every few seconds, so status reads the filesystem instead of spawning a transient
# unit per poll. The enable symlink and smb.service's PIDFile= are the contract.
SMBD = Path("/usr/bin/smbd")
ENABLED_LINK = Path("/etc/systemd/system/multi-user.target.wants/smb.service")
SMBD_PID = Path("/run/smbd.pid")

# Installing samba is a network operation behind a user tap; one at a time.
_install_lock = threading.Lock()


def _host(args, timeout):
    # The loader may still be the x86_64 build under FEX (steamling-decky-run), whose rootfs
    # shadows bash and systemctl: a direct call would run the aarch64 script under an x86 bash.
    # systemd-run hands it to PID 1, which works the same from the native loader (updates.py).
    return run_cmd(
        ["systemd-run", "--quiet", "--collect", "--wait", "--pipe", *args],
        timeout=timeout,
    )


def share_status():
    return {
        "installed": SMBD.exists(),
        "on": ENABLED_LINK.exists(),
        "active": SMBD_PID.exists(),
    }


def set_share(on):
    # plugin runs as root: no pkexec
    proc = _host([SHARE, "on" if on else "off"], timeout=90)
    if proc is None or proc.returncode != 0:
        detail = ((proc.stderr if proc else "") or "").strip()[-200:]
        raise RuntimeError(f"Could not turn file sharing {'on' if on else 'off'}: {detail or 'no detail'}")
    return share_status()


def install_samba():
    if not _install_lock.acquire(blocking=False):
        raise RuntimeError("An install is already running")
    try:
        # Arch has no safe way to add a package without the updates that are waiting, so those can
        # be a big download that comes along.
        proc = _host([SHARE, "install"], timeout=3600)
        if proc is None or proc.returncode != 0:
            detail = ((proc.stderr if proc else "") or "").strip()[-200:]
            raise RuntimeError(f"Couldn't install file sharing: {detail or 'it took too long. Is the handheld online?'}")
        return share_status()
    finally:
        _install_lock.release()
