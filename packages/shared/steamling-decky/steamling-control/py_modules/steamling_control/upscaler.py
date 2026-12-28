import json
import os
import shutil
import time
from pathlib import Path

from .tweaks import load_tweaks

# NeuralScale's live control. steamling-game-launch writes ctrl/<appid>.txt when it starts a game
# with the upscaler layer, and the layer re-reads it ten times a second, so a pick saved here
# reaches the running game straight away. The layer writes status/<appid>.txt while it works.
BASE = Path("/home/deck/.cache/steamling-neuralscale")
BACKENDS = ("auto", "fsr4_1_lite_gpu", "fsr3", "sgsr2", "steamling", "fsr4_1_lite_npu")
# Automatic (upscalerAuto, for every game): the upscaler a game gets by itself when it ships DLSS,
# FSR or XeSS and has no pick of its own. steamling-game-launch finds out at launch and notes the
# answer in dlss.json, which this reads.
AUTO_BACKENDS = ("fsr4_1_lite_gpu", "fsr3", "sgsr2", "steamling")
# How often a game may fail to get going before Automatic leaves it alone, as in the launcher.
TRIALS = 2
# The status file is rewritten at least four times a second while the game upscales.
LIVE_SECONDS = 3
# steamling-game-launch ends the control file with this when the game's Steam launch options
# picked the upscaler; those win over Governor's settings, so it leaves that file alone.
FROM_LAUNCH_OPTIONS = "source=launch-options"


def found_in(appid, base=BASE):
    # What the game's last launch found in its folder, or None if it hasn't been launched since it
    # was installed or updated.
    try:
        entry = json.loads((base / "dlss.json").read_text(encoding="utf-8")).get(str(appid))
    except (OSError, ValueError, AttributeError):
        return None
    return entry if isinstance(entry, dict) and isinstance(entry.get("dlss"), bool) else None


def suits_automatic(appid, base=BASE):
    # True, False, or None if it isn't known yet. The same rule as steamling-game-launch: next to
    # anti-cheat only DLSS counts.
    found = found_in(appid, base)
    return found and (found["dlss"] or (bool(found.get("others")) and found.get("antiCheat") is not True))


def gave_up(appid, base=BASE):
    # The game never got going with the upscaler Automatic turned on, a few times in a row, so
    # steamling-game-launch started it without.
    try:
        return int((base / "trial" / str(appid)).read_text().split("\n")[0]) > TRIALS
    except (OSError, ValueError):
        return False


def automatic_says(appid, base=BASE):
    if gave_up(appid, base):
        return "gave-up"
    suits = suits_automatic(appid, base)
    # there's an upscaler, and only the anti-cheat keeps Automatic from it
    return "anti-cheat" if suits is False and found_in(appid, base).get("others") else suits


def upscaler_for(tweaks, appid, base=BASE):
    # Same merge as steamling-game-launch: per-game values only count while the game is enabled,
    # and Automatic only fills in for a game with no Upscaler pick of its own.
    settings = dict(tweaks.get("global") or {})
    game = (tweaks.get("games") or {}).get(str(appid))
    if isinstance(game, dict) and game.get("enabled") is True:
        settings.update(game)
    if "upscaler" in settings:
        backend = str(settings.get("upscaler") or "")
    else:
        auto = str(settings.get("upscalerAuto") or "")
        backend = auto if auto in AUTO_BACKENDS and suits_automatic(appid, base) else ""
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
    text = ctrl_text(*upscaler_for(tweaks if tweaks is not None else load_tweaks(), running_appid, base))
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
