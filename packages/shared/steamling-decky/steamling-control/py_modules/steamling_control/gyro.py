from pathlib import Path

from .system import atomically_write, run_cmd

# The gyro reaches Steam through InputPlumber's FastRPC IMU source, which steamling-ssc switches
# on each time InputPlumber starts (it reads /etc/steamling/gyro.conf then). So turning it off
# or on rewrites STEAMLING_GYRO in that file, keeping any axis correction line, and restarts
# InputPlumber; the paddle profile goes back on by itself when InputPlumber comes up.
CONF = Path("/etc/steamling/gyro.conf")
SSC = Path("/usr/share/steamling/ssc")
DEVICE_CONF = (Path("/usr/lib/steamling/device.conf"), Path("/etc/steamling/device.conf"))


def _board(paths=DEVICE_CONF):
    script = 'for f in "$@"; do [ -r "$f" ] && . "$f" >/dev/null 2>&1; done; printf %s "${STEAMLING_DEVICE}"'
    proc = run_cmd(["sh", "-c", script, "sh", *map(str, paths)])
    return proc.stdout.strip() if proc is not None and proc.returncode == 0 else ""


def _lines(conf):
    try:
        return conf.read_text(encoding="utf-8").splitlines()
    except OSError:
        return []


def gyro_status(conf=CONF, ssc=SSC, board=None):
    # Only boards whose firmware package ships sensor core data have a gyro to switch (the
    # Nova's isn't captured yet).
    board = _board() if board is None else board
    enabled = not any(line.strip() == "STEAMLING_GYRO=0" for line in _lines(conf))
    return {"available": bool(board) and (ssc / board).is_dir(), "enabled": enabled}


def _restart_inputplumber():
    proc = run_cmd(["systemd-run", "--quiet", "--collect", "--wait", "--pipe",
                    "/usr/bin/systemctl", "restart", "inputplumber.service"], timeout=60)
    return proc is not None and proc.returncode == 0


def set_gyro(enabled, conf=CONF, restart=_restart_inputplumber, **status_args):
    kept = [line for line in _lines(conf) if not line.strip().startswith("STEAMLING_GYRO=")]
    if not enabled:
        kept.append("STEAMLING_GYRO=0")
    if any(line.strip() for line in kept):
        atomically_write(conf, "\n".join(kept) + "\n", 0o644)
    else:
        conf.unlink(missing_ok=True)
    if not restart():
        raise RuntimeError("Saved, but the controller didn't restart. It takes effect after a restart of the handheld.")
    return gyro_status(conf, **status_args)
