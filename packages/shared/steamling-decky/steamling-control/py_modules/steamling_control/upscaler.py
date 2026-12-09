import os
import shutil
import time
from pathlib import Path

from .tweaks import load_tweaks

# NeuralScale's live control. steamling-game-launch writes ctrl/<appid>.txt when it starts a game
# with the upscaler layer, and the layer re-reads it ten times a second, so a pick saved here
# reaches the running game straight away. The layer writes status/<appid>.txt while it works.
BASE = Path("/home/deck/.cache/steamling-neuralscale")
BACKENDS = ("auto", "fsr4_1_lite_gpu", "fsr4_1_full_gpu", "fsr3", "sgsr2", "fsr4_1_lite_npu", "fsr4_1_full_npu")
# The status file is rewritten at least four times a second while the game upscales.
LIVE_SECONDS = 3
# steamling-game-launch ends the control file with this when the game's Steam launch options
# picked the upscaler; those win over Governor's settings, so it leaves that file alone.
FROM_LAUNCH_OPTIONS = "source=launch-options"


def upscaler_for(tweaks, appid):
    # Same merge as steamling-game-launch: per-game values only count while the game is enabled.
    settings = dict(tweaks.get("global") or {})
    game = (tweaks.get("games") or {}).get(str(appid))
    if isinstance(game, dict) and game.get("enabled") is True:
        settings.update(game)
    backend = str(settings.get("upscaler") or "")
    sharpness = str(settings.get("upscalerSharpness") or "")
    return (backend if backend in BACKENDS else ""), sharpness


def ctrl_text(backend, sharpness):
    # The same lines steamling-game-launch writes.
    value = int(sharpness) / 100 if sharpness.isdigit() and int(sharpness) <= 100 else 0.55
    if not backend:
        return f"enabled=0\nsharpness={value:.2f}\n"
    return f"enabled=1\nbackend={backend}\nsharpness={value:.2f}\n"


def sync_upscaler(running_appid, tweaks=None, base=BASE):
    # Only for a game the launcher started with the layer: without it there is nobody to read
    # the file, and the pick waits for the next launch.
    if not running_appid:
        return None
    ctrl = base / "ctrl" / f"{running_appid}.txt"
    if not ctrl.is_file():
        return None
    text = ctrl_text(*upscaler_for(tweaks if tweaks is not None else load_tweaks(), running_appid))
    try:
        current = ctrl.read_text()
        if current == text or FROM_LAUNCH_OPTIONS in current.splitlines():
            return current
        tmp = ctrl.with_name(f".{ctrl.name}.governor")
        tmp.write_text(text)
        try:
            shutil.chown(tmp, "deck", "deck")
        except (LookupError, OSError):
            pass
        os.replace(tmp, ctrl)
    except OSError:
        return None
    return text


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
