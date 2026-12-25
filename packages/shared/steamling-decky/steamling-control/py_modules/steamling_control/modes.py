from pathlib import Path

from .system import atomically_write, run_cmd
from .tweaks import load_tweaks

# Both mode files live in /var/lib/steamling and hold one bare word; both daemons treat an
# unknown/absent value as the default, so a bad write degrades gracefully.
FAN_MODE_FILE = Path("/var/lib/steamling/fan-mode")
LAVD_MODE_FILE = Path("/var/lib/steamling/lavd-mode")

FAN_MODES = ("quiet", "moderate", "performance")
FAN_DEFAULT = "quiet"
LAVD_MODES = ("autopilot", "performance")
LAVD_DEFAULT = "autopilot"
# "<pid> <fan> <lavd> <appid>" of the game that runs, written by steamling-game-launch; "-" = the
# modes above. Both daemons look at it every few seconds.
GAME_MODE_FILE = Path("/run/steamling/game-mode")


def _read_mode(path, allowed, default):
    try:
        mode = path.read_text(encoding="utf-8").strip()
    except OSError:
        return default
    return mode if mode in allowed else default


def fan_mode():
    return _read_mode(FAN_MODE_FILE, FAN_MODES, FAN_DEFAULT)


def lavd_mode():
    # steamling-lavd-mode also accepts balanced/powersave for experiments; the UI only
    # offers autopilot/performance, so map anything else back to the default.
    return _read_mode(LAVD_MODE_FILE, LAVD_MODES, LAVD_DEFAULT)


def set_fan_mode(mode):
    if mode not in FAN_MODES:
        raise ValueError(f"unknown fan mode: {mode!r}")
    # steamling-fancontrol re-reads this file every curve tick (~3s); no restart needed.
    atomically_write(FAN_MODE_FILE, mode + "\n", 0o644)


def set_lavd_mode(mode):
    if mode not in LAVD_MODES:
        raise ValueError(f"unknown lavd mode: {mode!r}")
    # The helper persists the mode and restarts steamling-lavd.service (live scheduler swap).
    proc = run_cmd(["/usr/bin/steamling-lavd-mode", mode], timeout=30)
    if proc is None or proc.returncode != 0:
        detail = ((proc.stderr if proc else "") or "").strip()[-300:]
        raise RuntimeError(f"Couldn't switch the CPU scheduler: {detail or 'no answer'}")


def sync_modes(running_appid, path=None):
    """Give the running game the picks it has now, not those it was started with."""
    path = path or GAME_MODE_FILE
    try:
        pid, *_, appid = words = path.read_text(encoding="utf-8").split()
    except (OSError, ValueError):
        return
    if len(words) != 4 or not running_appid or appid != str(running_appid) or not Path("/proc", pid).is_dir():
        return
    # Same merge as steamling-game-launch: per-game values only count while the game is enabled.
    tweaks = load_tweaks()
    settings = dict(tweaks.get("global") or {})
    game = (tweaks.get("games") or {}).get(appid)
    if isinstance(game, dict) and game.get("enabled") is True:
        settings.update(game)
    fan, lavd = settings.get("fanMode"), settings.get("lavdMode")
    now = [pid, fan if fan in FAN_MODES else "-", lavd if lavd in LAVD_MODES else "-", appid]
    if now != words:
        try:
            # in place, so the file stays the launcher's to write
            path.write_text(" ".join(now) + "\n", encoding="utf-8")
        except OSError as exc:
            print(f"steamling-control: failed to set the game's modes: {exc}")
