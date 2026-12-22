import threading
from pathlib import Path

from . import calibration
from .system import atomically_write, run_cmd

# How the sticks respond, on top of the calibration: a bigger or smaller dead zone round the
# centre, and full tilt reached before the stick hits its edge. Stored as percentages of the
# calibrated values (or the driver's defaults when uncalibrated), so recalibrating keeps the
# preference. steamling-gamepad-calibration-restore does the maths, here and at boot.
TOOL = "/usr/bin/steamling-gamepad-calibration-restore"
TUNING = Path("/etc/steamling/gamepad-tuning.conf")
STICKS = ("left", "right")
DEADZONES = (50, 75, 100, 150, 200, 300)
OUTERS = (100, 95, 90, 85, 80)
DEFAULT = {"deadzone": 100, "outer": 100}
# Both sticks share one file: two quick changes must not each write back the other's old value.
_lock = threading.Lock()


def load(path=TUNING):
    try:
        values = calibration._parse_kv(path.read_text())
    except OSError:
        values = {}
    out = {}
    for stick in STICKS:
        dz = values.get(f"{stick}_deadzone")
        outer = values.get(f"{stick}_outer")
        out[stick] = {"deadzone": dz if dz in DEADZONES else DEFAULT["deadzone"],
                      "outer": outer if outer in OUTERS else DEFAULT["outer"]}
    return out


def apply():
    """Has the driver take the stick response on top of the calibration in force. False without a
    driver that can be calibrated."""
    if not calibration._driver()[2]:
        return False
    proc = run_cmd([TOOL, "--tuning"])
    if proc is None or proc.returncode != 0:
        raise RuntimeError("Could not apply the stick response")
    return True


def tuning_status():
    _name, _info, params = calibration._driver()
    return {"available": bool(params), **load()}


def set_tuning(stick, deadzone, outer):
    if stick not in STICKS or deadzone not in DEADZONES or outer not in OUTERS:
        raise ValueError("unsupported stick setting")
    with _lock:
        current = load()
        current[stick] = {"deadzone": deadzone, "outer": outer}
        lines = ["# Written by Governor: stick response, in percent of the calibrated values."]
        for name, values in current.items():
            lines += [f"{name}_deadzone={values['deadzone']}", f"{name}_outer={values['outer']}"]
        atomically_write(TUNING, "\n".join(lines) + "\n", 0o644)
        apply()
    return tuning_status()
