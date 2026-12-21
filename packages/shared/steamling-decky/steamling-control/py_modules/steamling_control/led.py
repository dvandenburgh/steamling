import copy
import json
import threading
from pathlib import Path

from .system import atomically_write

# Stick RGB rings are multicolor LED-class devices; sysfs resets on reboot, so state is
# persisted here and re-applied from Plugin._main on load. The RP6 names four ring segments per
# stick, rgb:l1..l4 and rgb:r1..r4 (the Nova too); a board without them gets no controls.
LED_CONFIG = Path("/etc/steamling/led.json")
LED_CLASS_DIR = Path("/sys/class/leds")
POWER_SUPPLY_DIR = Path("/sys/class/power_supply")

# The QAM flushes both sticks' pending edits in one tick on close, so setters land concurrently.
_LOCK = threading.Lock()


def _segments(side, led_dir=None):
    # Probed per call, not at import: plugin load can precede the LED driver.
    return sorted((led_dir or LED_CLASS_DIR).glob(f"rgb:{side[0]}[0-9]*"))


def _available():
    return bool(_segments("left") or _segments("right"))


DEFAULTS = {
    "enabled": False,
    # The rings keep the chosen colours while the charge is healthy and show the battery instead
    # once it runs low or while it charges.
    "battery": False,
    "linked": True,
    "left": {"r": 0, "g": 200, "b": 255, "brightness": 180},
    "right": {"r": 0, "g": 200, "b": 255, "brightness": 180},
}


def _clamp_byte(value):
    try:
        n = int(value)
    except (TypeError, ValueError):
        return 0
    return max(0, min(255, n))


def _rgb(side):
    return (side["r"], side["g"], side["b"])


def _sanitize(data):
    clean = copy.deepcopy(DEFAULTS)
    if not isinstance(data, dict):
        return clean
    clean["enabled"] = bool(data.get("enabled", DEFAULTS["enabled"]))
    clean["battery"] = bool(data.get("battery", DEFAULTS["battery"]))
    clean["linked"] = bool(data.get("linked", DEFAULTS["linked"]))
    for side in ("left", "right"):
        src = data.get(side)
        if isinstance(src, dict):
            clean[side] = {
                "r": _clamp_byte(src.get("r", DEFAULTS[side]["r"])),
                "g": _clamp_byte(src.get("g", DEFAULTS[side]["g"])),
                "b": _clamp_byte(src.get("b", DEFAULTS[side]["b"])),
                "brightness": _clamp_byte(src.get("brightness", DEFAULTS[side]["brightness"])),
            }
    return clean


def _load():
    try:
        return _sanitize(json.loads(LED_CONFIG.read_text(encoding="utf-8")))
    except (OSError, ValueError):
        return copy.deepcopy(DEFAULTS)


def _save(data):
    atomically_write(LED_CONFIG, json.dumps(data, indent=2, sort_keys=True) + "\n", 0o644)


def _write_segment(led, rgb, brightness):
    # multi_intensity is laid out in the channel order named by multi_index, which
    # isn't always R G B (the Retroid Pocket 6 is blue green red).
    try:
        names = (led / "multi_index").read_text(encoding="utf-8").split()
    except OSError:
        names = ["red", "green", "blue"]
    named = {"red": rgb[0], "green": rgb[1], "blue": rgb[2]}
    intensity = " ".join(str(named.get(name, 0)) for name in names)
    try:
        max_brightness = int((led / "max_brightness").read_text(encoding="utf-8").strip())
    except (OSError, ValueError):
        max_brightness = 255
    value = max(0, min(max_brightness, brightness))
    (led / "multi_intensity").write_text(intensity + "\n", encoding="utf-8")
    (led / "brightness").write_text(f"{value}\n", encoding="utf-8")


def _set_blink(led, blink):
    # The kernel's timer trigger blinks at the set brightness, half a second on and off, with no
    # wakeups here. Leaving a trigger turns the LED off, so this goes before the colour is written.
    try:
        current = (led / "trigger").read_text(encoding="utf-8")
    except OSError:
        return
    active = "[timer]" in current
    if blink != active:
        try:
            (led / "trigger").write_text("timer\n" if blink else "none\n", encoding="utf-8")
        except OSError:
            pass


def _apply_side(segments, rgb, brightness, blink=False):
    for led in segments:
        try:
            if not blink:
                _set_blink(led, False)
            _write_segment(led, rgb, brightness)
            if blink:
                _set_blink(led, True)
        except OSError:
            pass


# Battery colours, as ROCKNIX shows them on these rings: yellow, orange and red as the charge runs
# down, red blinking at 10% and below, amber while charging. Where ROCKNIX shows green (a healthy
# charge, or nearly full on the charger) the rings keep the colours picked in Governor.
YELLOW, ORANGE, RED = (255, 125, 0), (255, 20, 0), (255, 0, 0)


def battery_state(supply_dir=None):
    """(capacity, charging) of the battery, or None when there is none to read."""
    for supply in sorted((supply_dir or POWER_SUPPLY_DIR).glob("*")):
        try:
            if (supply / "type").read_text(encoding="utf-8").strip() != "Battery":
                continue
            capacity = int((supply / "capacity").read_text(encoding="utf-8").strip())
            status = (supply / "status").read_text(encoding="utf-8").strip()
        except (OSError, ValueError):
            continue
        return capacity, status in ("Charging", "Full")
    return None


def battery_look(capacity, charging):
    """(rgb, blink) for a charge level; rgb None means the picked colours."""
    if charging:
        return (None if capacity >= 95 else ORANGE), False
    if capacity <= 10:
        return RED, True
    if capacity <= 20:
        return RED, False
    if capacity <= 30:
        return ORANGE, False
    if capacity <= 40:
        return YELLOW, False
    return None, False


def _sides(data):
    left = data["left"]
    return left, (left if data["linked"] else data["right"])


# What the rings show now, so the periodic battery check writes only when that changes.
_shown = None


def _apply_config(data, supply_dir=None):
    global _shown
    left_leds = _segments("left")
    right_leds = _segments("right")
    if not data["enabled"]:
        for led in left_leds + right_leds:
            _set_blink(led, False)
            try:
                (led / "brightness").write_text("0\n", encoding="utf-8")
            except OSError:
                pass
        _shown = None
        return
    left, right = _sides(data)
    look = battery_look(*battery_state(supply_dir) or (100, False)) if data["battery"] else (None, False)
    _shown = look
    rgb, blink = look
    # Each ring warns at its own brightness, as it shows its colour.
    _apply_side(left_leds, rgb or _rgb(left), left["brightness"], blink)
    _apply_side(right_leds, rgb or _rgb(right), right["brightness"], blink)


def _with_available(data):
    data["available"] = _available()
    return data


def led_config():
    return _with_available(_load())


def set_led(side, r, g, b, brightness):
    if side not in ("left", "right", "both"):
        raise ValueError(f"unknown led side: {side!r}")
    rgb = {"r": _clamp_byte(r), "g": _clamp_byte(g), "b": _clamp_byte(b), "brightness": _clamp_byte(brightness)}
    with _LOCK:
        data = _load()
        if side == "both":
            data["left"] = copy.deepcopy(rgb)
            data["right"] = copy.deepcopy(rgb)
        else:
            data[side] = rgb
        _save(data)
        _apply_config(data)
        return _with_available(data)


def set_led_linked(linked):
    with _LOCK:
        data = _load()
        data["linked"] = bool(linked)
        if data["linked"]:
            data["right"] = copy.deepcopy(data["left"])
        _save(data)
        _apply_config(data)
        return _with_available(data)


def set_led_enabled(enabled):
    with _LOCK:
        data = _load()
        data["enabled"] = bool(enabled)
        _save(data)
        _apply_config(data)
        return _with_available(data)


def set_led_battery(on):
    with _LOCK:
        data = _load()
        data["battery"] = bool(on)
        _save(data)
        _apply_config(data)
        return _with_available(data)


def refresh_battery_led(supply_dir=None):
    """Repaint the rings when the battery has moved to another colour; a no-op otherwise."""
    with _LOCK:
        data = _load()
        if not (data["enabled"] and data["battery"] and _available()):
            return
        state = battery_state(supply_dir)
        if state is None:
            return
        # Colour and brightness changes repaint on their own, so only the battery's look counts.
        if _shown != battery_look(*state):
            _apply_config(data, supply_dir)


def restore_led():
    with _LOCK:
        if _available():
            _apply_config(_load())
