import json
import os
import subprocess
import time
from pathlib import Path

from .system import _clean_env

BASE = Path("/home/deck/.cache/steamling-neuralscale")
TRIALS = 2
LIVE_SECONDS = 3
FROM_LAUNCH_OPTIONS = "source=launch-options"


def suits_automatic(appid, base=BASE):
    # True or False once the game has been launched since it was installed or updated, else None.
    # The same rule as steamling-game-launch.
    try:
        entry = json.loads((base / "dlss.json").read_text(encoding="utf-8")).get(str(appid))
    except (OSError, ValueError, AttributeError):
        return None
    dlss = entry.get("dlss") if isinstance(entry, dict) else None
    if not isinstance(dlss, bool):
        return None
    return dlss or bool(entry.get("others"))


def gave_up(appid, base=BASE):
    # The game never got going with the upscaler Automatic turned on, a few times in a row, so
    # steamling-game-launch started it without.
    try:
        return int((base / "trial" / str(appid)).read_text().split("\n")[0]) > TRIALS
    except (OSError, ValueError):
        return False


def automatic_says(appid, base=BASE):
    return "gave-up" if gave_up(appid, base) else suits_automatic(appid, base)


def sync_upscaler(running_appid, base=BASE):
    # Only on a settings save, and only when the launcher left a live control file.
    appid = str(running_appid)
    if not appid.isascii() or not appid.isdigit() or not (base / "ctrl" / f"{appid}.txt").is_file():
        return
    env = _clean_env()
    env["XDG_CACHE_HOME"] = str(base.parent)
    # Decky runs as root. The launcher and the cache belong to deck.
    identity = dict(user="deck", group="deck", extra_groups=[]) if os.geteuid() == 0 else {}
    subprocess.run(["/usr/lib/steamling/steamlingd", "upscaler-sync", appid],
                   check=True, timeout=5, env=env, **identity)


def upscaler_status(appid, base=BASE, now=None):
    # What the layer is doing in the running game, or None when it isn't upscaling it.
    path = base / "status" / f"{appid}.txt"
    try:
        if (now if now is not None else time.time()) - path.stat().st_mtime > LIVE_SECONDS:
            return None
        fields = dict(line.split("=", 1) for line in path.read_text().splitlines() if "=" in line)
    except (OSError, ValueError):
        return None
    try:
        gpu_ms = round(int(fields.get("gpu_us", "0")) / 1000, 1)
    except ValueError:
        gpu_ms = 0.0
    try:
        launch_options = FROM_LAUNCH_OPTIONS in (base / "ctrl" / f"{appid}.txt").read_text().splitlines()
    except OSError:
        launch_options = False
    return {
        "enabled": fields.get("enabled") == "1",
        "active": fields.get("active") == "1" and fields.get("enabled") == "1",
        "backend": fields.get("backend_tag", ""),
        "render": fields.get("render", ""),
        "output": fields.get("output", ""),
        "gpuMs": gpu_ms,
        "reason": fields.get("reason", ""),
        "launchOptions": launch_options,
    }
