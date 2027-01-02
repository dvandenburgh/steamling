import copy
import json
import re
import threading
from pathlib import Path

from .system import atomically_write

# The tweaks file is consumed at game launch by steamling-game-launch; the profile contract ships
# with it, so the plugin-dir copy is only a fallback for a missing steamling-steam.
TWEAKS_CONFIG = Path("/etc/steamling/game-tweaks.json")
FEX_PROFILES_CONFIG = Path("/usr/share/steamling/fex-profiles.json")
TURNIP_DIRS = {"arm": Path("/usr/share/steamling/vk-arm"), "x86": Path("/usr/share/steamling/vk-x86")}
CONTAINER_VK_LIST = Path("/usr/share/fex-emu/vk-x86-container.list")
MOUNTED_VK = Path("/usr/share/guestos/fex-mesa/usr/share/steamling/vk-x86")
# Upscaler names that settings may still have, and what they get, as steamling-game-launch's
# NS_RETIRED has it.
RETIRED_UPSCALERS = (("fsr4_1_full_gpu", "fsr4_1_lite_gpu"), ("ssr", "steamling"))


def mesa_versions():
    # One entry per series ("25.2"); steamling-game-launch resolves the point release per Proton
    # flavor. x86 SLR captures graphics from the FEX rootfs, so an x86 payload not embedded in
    # the image would be a pin it refuses at launch.
    try:
        embedded = set(CONTAINER_VK_LIST.read_text().split())
    except OSError:
        embedded = set()
    series = {}
    for arch, base in TURNIP_DIRS.items():
        try:
            versions = [p.name for p in base.iterdir() if (p / "icd.json").is_file()]
        except OSError:
            continue
        for v in versions:
            if arch == "x86":
                guest = MOUNTED_VK / v
                if (v not in embedded or not (guest / "icd.json").is_file()
                        or not (guest / "libvulkan_freedreno.so").is_file()):
                    continue
            m = re.match(r"([0-9]+)\.([0-9]+)", v)
            if not m:
                continue
            entry = series.setdefault(f"{m.group(1)}.{m.group(2)}", {"archs": set(), "rc": True, "devel": True})
            entry["archs"].add(arch)
            entry["rc"] = entry["rc"] and "rc" in v
            entry["devel"] = entry["devel"] and "devel" in v
    choices = []
    for key, entry in series.items():
        # "git" marks an unreleased main snapshot, so a devel payload can't read as a
        # shipped release (the series key alone would show a bare "26.3").
        label = key + (" RC" if entry["rc"] else "") + (" git" if entry["devel"] else "")
        if entry["archs"] != {"arm", "x86"}:
            label += f" ({'ARM' if 'arm' in entry['archs'] else 'x86'} only)"
        choices.append({"data": key, "label": label})
    return sorted(choices, key=lambda c: tuple(int(x) for x in c["data"].split(".")))


def load_fex_contract():
    # steamling-steam owns the profiles (the package depends on it); steamling-game-launch reads
    # the same file, so the plugin and the launcher can never disagree.
    with FEX_PROFILES_CONFIG.open(encoding="utf-8") as f:
        contract = json.load(f)
    profiles = contract.get("profiles")
    if not isinstance(contract.get("defaults"), dict) or not isinstance(profiles, dict) or "default" not in profiles:
        raise ValueError("invalid FEX profile contract")
    for profile in profiles.values():
        if not isinstance(profile, dict) or not isinstance(profile.get("config"), dict):
            raise ValueError("invalid FEX profile contract")
    return contract


def fex_profile_labels(contract):
    # "steam" = the profile's STEAM_COMPAT_FEX_CONFIG string (exported by steamling-game-launch).
    return {
        name: {
            "label": profile.get("label", name.title()),
            "config": profile.get("config", {}),
            "steam": profile.get("steam", ""),
        }
        for name, profile in contract["profiles"].items()
        if isinstance(profile, dict)
    }


def load_tweaks():
    contract = load_fex_contract()
    try:
        with TWEAKS_CONFIG.open(encoding="utf-8") as f:
            loaded = json.load(f)
    except (OSError, ValueError):
        return copy.deepcopy(contract["defaults"])
    data = copy.deepcopy(contract["defaults"])
    if isinstance(loaded, dict):
        if isinstance(loaded.get("global"), dict):
            data["global"].update(loaded["global"])
        if isinstance(loaded.get("games"), dict):
            data["games"] = {
                str(k): v for k, v in loaded["games"].items()
                if str(k).isdigit() and isinstance(v, dict)
            }
    for game in data["games"].values():
        if not isinstance(game, dict):
            continue
        game["enabled"] = bool(game.get("enabled", False))
    for settings in (data["global"], *data["games"].values()):
        for key in ("upscaler", "upscalerAuto"):
            for old, new in RETIRED_UPSCALERS:
                if settings.get(key) == old:
                    settings[key] = new
    return data


def sanitize_tweaks(data):
    # steamling-game-launch reads this at every launch, so a bad key here breaks launching.
    if not isinstance(data, dict):
        raise ValueError("tweaks must be an object")
    if len(json.dumps(data)) > 256 * 1024:
        raise ValueError("tweaks payload too large")
    clean = {"global": {}, "games": {}}
    if isinstance(data.get("global"), dict):
        clean["global"] = data["global"]
    raw_games = data.get("games")
    if isinstance(raw_games, dict):
        for gid, game in raw_games.items():
            if str(gid).isdigit() and isinstance(game, dict):
                clean["games"][str(gid)] = game
    return clean


def save_tweaks(data):
    atomically_write(TWEAKS_CONFIG, json.dumps(sanitize_tweaks(data), indent=2, sort_keys=True) + "\n", 0o644)


_one_game = threading.Lock()


def save_game(appid, game):
    """One game's settings; everything else stays as it is on the disk by now."""
    if not str(appid).isdigit() or not isinstance(game, dict):
        raise ValueError("not a game's settings")
    with _one_game:
        tweaks = load_tweaks()
        tweaks["games"][str(appid)] = game
        save_tweaks(tweaks)
