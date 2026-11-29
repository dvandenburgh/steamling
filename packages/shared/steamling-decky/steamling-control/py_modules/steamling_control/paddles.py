import json
import threading
from pathlib import Path

from .system import atomically_write, run_cmd

# Back paddles are remapped with an InputPlumber device profile, so the change happens before
# any app sees the pad: in game mode, desktop mode and emulators outside Steam alike.
# steamling-gamepad-target --apply loads the same file again whenever InputPlumber restarts.
PROFILE = Path("/etc/steamling/gamepad-profile.json")
# "Follow the letters": the same mapping with the face buttons swapped, loaded only while Steam's
# own menus are up. Its existence is the setting. steamling-gamepad-target reads both files.
MENU_PROFILE = Path("/etc/steamling/gamepad-menu-profile.json")
# Present while the menu profile is the one loaded, so an InputPlumber restart can put it back.
MENU_ACTIVE = Path("/run/steamling/gamepad-menu")
# A paddle set to Confirm or Back presses whichever button confirms or goes back in the app in
# front. Steam's menus and Steam games use Steam's (A at the bottom, B on the right), but ES-DE,
# RetroArch and the emulators follow the print, which on a Nintendo-lettered pad puts A on the
# right. This profile has the paddles on the printed letters, for non-Steam shortcuts; it exists
# only when it differs from the main one. SHORTCUT_ACTIVE marks it as the one loaded.
SHORTCUT_PROFILE = Path("/etc/steamling/gamepad-shortcut-profile.json")
SHORTCUT_ACTIVE = Path("/run/steamling/gamepad-shortcut")
DEVICE_CONF = (Path("/usr/lib/steamling/device.conf"), Path("/etc/steamling/device.conf"))
STOCK_PROFILE = "/usr/share/inputplumber/profiles/default.yaml"
SERVICE = "org.shadowblip.InputPlumber"
IFACE = "org.shadowblip.Input.CompositeDevice"

# "" keeps the paddle as the Steam Deck back button (L4/R4), what game mode expects by default.
# Confirm and Back are meanings rather than buttons; see SHORTCUT_PROFILE.
MEANINGS = {"Confirm": "South", "Back": "East"}
TARGETS = ("", *MEANINGS, "South", "East", "West", "North", "LeftBumper", "RightBumper",
           "LeftStick", "RightStick", "Select", "Start")
PADDLES = {"left": "LeftPaddle1", "right": "RightPaddle1"}
# Some controllers report their back buttons as LeftTop/RightTop, which InputPlumber's stock
# profile turns into the paddles; a remap has to catch those too.
TOP_ALIASES = {"left": "LeftTop", "right": "RightTop"}

# Nintendo lettering puts A on the right and B at the bottom, X on top and Y on the left: the
# mirror of what Steam's menus read. Swapping both pairs makes every printed letter do what the
# on-screen prompt with that letter says.
FACE_SWAP = {"South": "East", "East": "South", "North": "West", "West": "North"}

_lock = threading.Lock()


def _button(name):
    return {"gamepad": {"button": name}}


# InputPlumber's own default profile, which ours replaces, so it is carried over as is.
STOCK_MAPPINGS = [
    {"name": "LeftTop", "source_event": _button("LeftTop"), "target_events": [_button("LeftPaddle1")]},
    {"name": "RightTop", "source_event": _button("RightTop"), "target_events": [_button("RightPaddle1")]},
    {"name": "Keyboard", "source_event": _button("Keyboard"), "target_events": [_button("Guide"), _button("North")]},
    {"name": "QuickAccess2", "source_event": _button("QuickAccess2"), "target_events": [_button("Screenshot")]},
] + [
    {"name": f"{side} Dial {turn}",
     "source_event": {"gamepad": {"dial": {"name": f"{side}StickDial", "direction": turn}}},
     "target_events": [{"keyboard": key}]}
    for side, turn, key in (("Left", "counter-clockwise", "KeyVolumeDown"), ("Left", "clockwise", "KeyVolumeUp"),
                            ("Right", "counter-clockwise", "KeyBrightnessDown"), ("Right", "clockwise", "KeyBrightnessUp"))
]


def button_for(choice, printed=False):
    """The button a paddle choice presses. Confirm and Back are Steam's A and B; printed, they are
    the buttons lettered A and B on a Nintendo-lettered pad, which sit the other way round."""
    if choice not in MEANINGS:
        return choice
    return FACE_SWAP[MEANINGS[choice]] if printed else MEANINGS[choice]


def _paddle_name(source, choice):
    # A meaning goes in the mapping's name, as the button alone can't tell Confirm from A.
    return f"Steamling {source} as {choice}" if choice in MEANINGS else f"Steamling {source}"


def build_profile(left, right, swap_face=False, printed=False):
    remap = {"left": left, "right": right}
    mappings = []
    if swap_face:
        for source, target in FACE_SWAP.items():
            mappings.append({"name": f"Steamling face {source}", "source_event": _button(source),
                             "target_events": [_button(target)]})
    for mapping in STOCK_MAPPINGS:
        side = next((s for s, alias in TOP_ALIASES.items() if mapping["name"] == alias), None)
        if side and remap[side]:
            continue
        mappings.append(mapping)
    for side, target in remap.items():
        if not target:
            continue
        for source in (PADDLES[side], TOP_ALIASES[side]):
            mappings.append({"name": _paddle_name(source, target), "source_event": _button(source),
                             "target_events": [_button(button_for(target, printed))]})
    return {"version": 1, "kind": "DeviceProfile", "name": "Steamling", "mapping": mappings}


def load(path=None):
    """The paddle choices: the profile's, or before anyone has picked, the board's defaults."""
    try:
        data = json.loads((path or PROFILE).read_text())
    except FileNotFoundError:
        return paddle_defaults() if path is None else {"left": "", "right": ""}
    except (OSError, ValueError):
        return {"left": "", "right": ""}
    return load_from(data)


def load_from(data):
    out = {"left": "", "right": ""}
    for mapping in data.get("mapping", []) if isinstance(data, dict) else []:
        name = mapping.get("name", "")
        for side, paddle in PADDLES.items():
            if name == f"Steamling {paddle}":
                target = (mapping.get("target_events") or [{}])[0].get("gamepad", {}).get("button", "")
                out[side] = target if target in TARGETS else ""
            elif name.startswith(f"Steamling {paddle} as "):
                meaning = name.rsplit(" ", 1)[-1]
                out[side] = meaning if meaning in MEANINGS else ""
    return out


def _host(args, timeout=10):
    return run_cmd(["systemd-run", "--quiet", "--collect", "--wait", "--pipe", *args], timeout=timeout)


def _composites():
    proc = _host(["busctl", "--list", "tree", SERVICE])
    if proc is None or proc.returncode != 0:
        return []
    return [p for p in proc.stdout.split() if p.rsplit("/", 1)[-1].startswith("CompositeDevice")]


def _has_paddles(path):
    proc = _host(["busctl", "--json=short", "get-property", SERVICE, path, IFACE, "Capabilities"])
    if proc is None or proc.returncode != 0:
        return False
    try:
        caps = json.loads(proc.stdout).get("data", [])
    except ValueError:
        return False
    return any(f"Gamepad:Button:{p}" in caps for p in PADDLES.values())


def _pads():
    return [p for p in _composites() if _has_paddles(p)]


def _load_profile(path, profile_path):
    proc = _host(["busctl", "call", SERVICE, path, IFACE, "LoadProfilePath", "s", profile_path])
    return proc is not None and proc.returncode == 0


def board_pad(paths=DEVICE_CONF):
    """The board's pad keys. device.conf only picks the board file and sources it, so it is
    sourced the way the shell scripts do it, with /etc/steamling/device.conf last to win."""
    script = ('for f in "$@"; do [ -r "$f" ] && . "$f" >/dev/null 2>&1; done; printf "%s\\n%s\\n%s\\n" '
              '"${STEAMLING_PAD_LETTERS:-}" "${STEAMLING_PADDLE_LEFT:-}" "${STEAMLING_PADDLE_RIGHT:-}"')
    proc = run_cmd(["sh", "-c", script, "sh", *map(str, paths)])
    lines = proc.stdout.split("\n") if proc is not None and proc.returncode == 0 else []
    letters, left, right = (lines + ["", "", ""])[:3]
    return {"letters": letters.strip(), "left": left.strip(), "right": right.strip()}


def pad_letters(paths=DEVICE_CONF):
    """The board's STEAMLING_PAD_LETTERS: "nintendo" when A is printed on the right."""
    return board_pad(paths)["letters"]


def paddle_defaults(paths=DEVICE_CONF):
    """What the paddles do until someone picks: STEAMLING_PADDLE_LEFT/RIGHT, else back buttons."""
    pad = board_pad(paths)
    return {side: pad[side] if pad[side] in TARGETS else "" for side in PADDLES}


def _seed_defaults():
    """Write the board's defaults out the first time, so they reach InputPlumber (and desktop
    mode, through steamling-gamepad-target) like a choice made in Governor."""
    if PROFILE.exists():
        return False
    defaults = paddle_defaults()
    if not (defaults["left"] or defaults["right"]):
        return False
    _write_profiles(defaults["left"], defaults["right"], face_unified())
    return True


def face_unified():
    return MENU_PROFILE.exists()


def _positional_path():
    return str(PROFILE) if PROFILE.exists() else STOCK_PROFILE


def _write(path, profile):
    atomically_write(path, json.dumps(profile, indent=2) + "\n", 0o644)


def _write_profiles(left, right, unified):
    # Written even with both paddles left as back buttons, so the choice outlasts the defaults.
    _write(PROFILE, build_profile(left, right))
    if unified:
        _write(MENU_PROFILE, build_profile(left, right, swap_face=True))
    else:
        MENU_PROFILE.unlink(missing_ok=True)
    if pad_letters() == "nintendo" and (left in MEANINGS or right in MEANINGS):
        _write(SHORTCUT_PROFILE, build_profile(left, right, printed=True))
    else:
        SHORTCUT_PROFILE.unlink(missing_ok=True)


def is_shortcut(appid):
    """Non-Steam shortcuts (ES-DE, emulators, games added by hand) have appids from 2^31 up."""
    try:
        return int(appid) >= 0x80000000
    except (TypeError, ValueError):
        return False


def _wanted_path(running_appid):
    if not running_appid:
        return str(MENU_PROFILE) if MENU_PROFILE.exists() else _positional_path()
    if is_shortcut(running_appid) and SHORTCUT_PROFILE.exists():
        return str(SHORTCUT_PROFILE)
    return _positional_path()


def _loaded_path():
    if MENU_ACTIVE.exists():
        return str(MENU_PROFILE)
    if SHORTCUT_ACTIVE.exists():
        return str(SHORTCUT_PROFILE)
    return _positional_path()


def _flag(path, on):
    if on:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.touch()
    else:
        path.unlink(missing_ok=True)


def _apply(running_appid):
    path = _wanted_path(running_appid)
    _flag(MENU_ACTIVE, path == str(MENU_PROFILE))
    _flag(SHORTCUT_ACTIVE, path == str(SHORTCUT_PROFILE))
    return [p for p in _pads() if not _load_profile(p, path)]


def paddle_status():
    return {"available": bool(_pads()), **load(), "unified": face_unified(),
            "letters": pad_letters(), "defaults": paddle_defaults()}


def set_paddles(left, right, running_appid=None):
    if left not in TARGETS or right not in TARGETS:
        raise ValueError("unsupported paddle mapping")
    with _lock:
        _write_profiles(left, right, face_unified())
        failed = _apply(running_appid)
    if failed:
        raise RuntimeError("InputPlumber did not take the new mapping; it applies after a restart")
    return paddle_status()


def set_face_unified(unified, running_appid=None):
    """Follow the letters in Steam's menus. Games still get the pad positionally (A at the
    bottom, as every Steam game and its Steam Input layout expect), and so do emulators,
    whose seeds already place Nintendo's A on the right."""
    with _lock:
        current = load()
        _write_profiles(current["left"], current["right"], bool(unified))
        failed = _apply(running_appid)
    if failed:
        raise RuntimeError("InputPlumber did not take the new mapping; it applies after a restart")
    return paddle_status()


def sync_layout(running_appid):
    """Called whenever a game starts or stops, and when Steam's UI (re)loads the plugin: Steam's
    menus, a Steam game and a non-Steam shortcut can each want their own profile."""
    with _lock:
        seeded = _seed_defaults()
        path = _wanted_path(running_appid)
        if not seeded and path == _loaded_path():
            return path
        failed = _apply(running_appid)
    if failed:
        print("steamling-control: could not switch the controller layout")
    return path
