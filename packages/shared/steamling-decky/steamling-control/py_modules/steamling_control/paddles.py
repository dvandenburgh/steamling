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
DEVICE_CONF = (Path("/usr/lib/steamling/device.conf"), Path("/etc/steamling/device.conf"))
STOCK_PROFILE = "/usr/share/inputplumber/profiles/default.yaml"
SERVICE = "org.shadowblip.InputPlumber"
IFACE = "org.shadowblip.Input.CompositeDevice"

# "" keeps the paddle as the Steam Deck back button (L4/R4), what game mode expects by default.
TARGETS = ("", "South", "East", "West", "North", "LeftBumper", "RightBumper",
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


def build_profile(left, right, swap_face=False):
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
            mappings.append({"name": f"Steamling {source}", "source_event": _button(source),
                             "target_events": [_button(target)]})
    return {"version": 1, "kind": "DeviceProfile", "name": "Steamling", "mapping": mappings}


def load(path=None):
    try:
        data = json.loads((path or PROFILE).read_text())
    except (OSError, ValueError):
        return {"left": "", "right": ""}
    return load_from(data)


def load_from(data):
    out = {"left": "", "right": ""}
    for mapping in data.get("mapping", []) if isinstance(data, dict) else []:
        for side, paddle in PADDLES.items():
            if mapping.get("name") == f"Steamling {paddle}":
                target = (mapping.get("target_events") or [{}])[0].get("gamepad", {}).get("button", "")
                out[side] = target if target in TARGETS else ""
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


def pad_letters(paths=DEVICE_CONF):
    """The board's STEAMLING_PAD_LETTERS. device.conf only picks the board file and sources it, so
    it is sourced the way the shell scripts do it, with /etc/steamling/device.conf last to win."""
    script = ('for f in "$@"; do [ -r "$f" ] && . "$f" >/dev/null 2>&1; done; '
              'printf %s "${STEAMLING_PAD_LETTERS:-}"')
    proc = run_cmd(["sh", "-c", script, "sh", *map(str, paths)])
    return proc.stdout.strip() if proc is not None and proc.returncode == 0 else ""


def face_unified():
    return MENU_PROFILE.exists()


def _positional_path():
    return str(PROFILE) if PROFILE.exists() else STOCK_PROFILE


def _write_profiles(left, right, unified):
    if left or right:
        atomically_write(PROFILE, json.dumps(build_profile(left, right), indent=2) + "\n", 0o644)
    else:
        PROFILE.unlink(missing_ok=True)
    if unified:
        atomically_write(MENU_PROFILE, json.dumps(build_profile(left, right, True), indent=2) + "\n", 0o644)
    else:
        MENU_PROFILE.unlink(missing_ok=True)


def _wanted_path(in_menu):
    return str(MENU_PROFILE) if in_menu and MENU_PROFILE.exists() else _positional_path()


def _apply(in_menu):
    path = _wanted_path(in_menu)
    if path == str(MENU_PROFILE):
        MENU_ACTIVE.parent.mkdir(parents=True, exist_ok=True)
        MENU_ACTIVE.touch()
    else:
        MENU_ACTIVE.unlink(missing_ok=True)
    return [p for p in _pads() if not _load_profile(p, path)]


def paddle_status():
    return {"available": bool(_pads()), **load(), "unified": face_unified(),
            "letters": pad_letters()}


def set_paddles(left, right):
    if left not in TARGETS or right not in TARGETS:
        raise ValueError("unsupported paddle mapping")
    with _lock:
        _write_profiles(left, right, face_unified())
        failed = _apply(MENU_ACTIVE.exists())
    if failed:
        raise RuntimeError("InputPlumber did not take the new mapping; it applies after a restart")
    return paddle_status()


def set_face_unified(unified, in_menu):
    """Follow the letters in Steam's menus. Games still get the pad positionally (A at the
    bottom, as every Steam game and its Steam Input layout expect), and so do emulators,
    whose seeds already place Nintendo's A on the right."""
    with _lock:
        current = load()
        _write_profiles(current["left"], current["right"], bool(unified))
        failed = _apply(in_menu)
    if failed:
        raise RuntimeError("InputPlumber did not take the new mapping; it applies after a restart")
    return paddle_status()


def sync_face(running_appid):
    """Called whenever a game starts or stops, and when Steam's UI (re)loads the plugin."""
    if not MENU_PROFILE.exists() and not MENU_ACTIVE.exists():
        return None
    in_menu = not running_appid
    if MENU_ACTIVE.exists() == (in_menu and MENU_PROFILE.exists()):
        return in_menu
    with _lock:
        failed = _apply(in_menu)
    if failed:
        print("steamling-control: could not switch the face-button layout")
    return in_menu
