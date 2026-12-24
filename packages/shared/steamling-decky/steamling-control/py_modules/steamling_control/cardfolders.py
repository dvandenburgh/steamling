import json
import re
from pathlib import Path

from .sharing import _host
from .steam import installed_games
from .system import atomically_write

# Each card game's Windows folder (Steam's compatdata) is kept on the handheld, unless this says
# "card". sdcard-mount.sh and steamlingd (cardprefix.rs) read it, and do the moving.
CONF = Path("/etc/steamling/card.conf")
KEY = "WINDOWS_FOLDERS"
STORES = Path("/home/deck/.local/share/steamling/cards")
MOUNTER = "/usr/lib/hwsupport/sdcard-mount.sh"


def _on():
    try:
        found = re.findall(rf'(?m)^{KEY}="?(\w+)', CONF.read_text(encoding="utf-8"))
    except OSError:
        return True
    return not found or found[-1] != "card"


def folders_status(uuid):
    """How far the moving is, for the card with this filesystem."""
    status = {"on": _on(), "here": 0, "card": 0, "busy": "", "note": ""}
    try:
        told = json.loads((STORES / uuid / "status").read_text(encoding="utf-8")) if uuid else {}
    except (OSError, ValueError):
        told = {}
    status.update({k: told[k] for k in ("here", "card", "note") if k in told})
    busy = told.get("busy")
    if busy:
        status["busy"] = next((g["name"] for g in installed_games() if g["appid"] == busy), busy)
    return status


def set_folders(on, partition):
    try:
        lines = CONF.read_text(encoding="utf-8").splitlines()
    except OSError:
        lines = []
    lines = [line for line in lines if not line.startswith(f"{KEY}=")]
    atomically_write(CONF, "\n".join([*lines, f"{KEY}={'handheld' if on else 'card'}"]) + "\n", 0o644)
    if partition:
        # it only starts the moving, which goes on by itself
        proc = _host([MOUNTER, "folders", partition], timeout=60)
        if proc is None or proc.returncode != 0:
            raise RuntimeError("Saved. It takes effect the next time the card goes in.")
