import unittest
from unittest import mock

from tests.helpers import TempDirCase  # noqa: F401  (puts py_modules on the path)
from steamling_control import calibration


class StickParamsTest(unittest.TestCase):
    def test_symmetric_stick(self):
        p = calibration.stick_params("axis_leftx", 1000, 10, -1000, -10)
        self.assertEqual(p["axis_leftx_center"], 0)
        self.assertEqual(p["axis_leftx_max"], 950)
        self.assertEqual(p["axis_leftx_min"], -950)
        # 150% of the mean rest noise, but never below 5% of the range
        self.assertEqual(p["axis_leftx_deadzone"], 47)

    def test_off_centre_stick_is_recentred(self):
        p = calibration.stick_params("axis_lefty", 1100, 110, -900, 90)
        self.assertEqual(p["axis_lefty_center"], -100)
        self.assertEqual(p["axis_lefty_max"], 950)

    def test_noisy_stick_gets_a_bigger_deadzone(self):
        p = calibration.stick_params("axis_rightx", 1000, 100, -1000, -100)
        self.assertEqual(p["axis_rightx_deadzone"], 150)
        self.assertEqual(p["axis_rightx_antideadzone"], 120)


class TriggerParamsTest(unittest.TestCase):
    def test_fixed_reference_trigger_covers_its_rest_reading(self):
        p = calibration.trigger_params("trigger_right", 1500, 100)
        # full pull comes a little before the end, so a trigger that stops short still gets there
        self.assertEqual(p["trigger_right_max"], 1425)
        self.assertEqual(p["trigger_right_deadzone"], 105)


class LiveTest(unittest.TestCase):
    INFO = {"triggers": (2, 5)}

    def live(self, axes, scale):
        with mock.patch.object(calibration, "_absinfo", lambda _fd, code: axes[code]):
            return calibration._live(None, self.INFO, scale)

    def test_full_is_what_the_driver_says(self):
        axes = {0: (950, -950, 950), 1: (-475, -950, 950), 3: (0, -950, 950), 4: (0, -950, 950),
                2: (1475, 0, 1475), 5: (0, 0, 1475)}
        self.assertEqual(self.live(axes, {}), {"lx": 1.0, "ly": -0.5, "rx": 0.0, "ry": 0.0, "lt": 1.0, "rt": 0.0})

    def test_the_room_for_measuring_does_not_shrink_the_picture(self):
        axes = {0: (950, -1900, 1900), 1: (-1100, -1900, 1900), 3: (0, -1900, 1900), 4: (0, -1900, 1900),
                2: (1552, 0, 2950), 5: (0, 0, 2950)}
        scale = {"axis_leftx": 950, "axis_lefty": 950, "axis_rightx": 950, "axis_righty": 950,
                 "trigger_left": 1475, "trigger_right": 1475}
        self.assertEqual(self.live(axes, scale), {"lx": 1.0, "ly": -1.0, "rx": 0.0, "ry": 0.0, "lt": 1.0, "rt": 0.0})


class ParseTest(unittest.TestCase):
    def test_parse_kv_skips_comments_and_junk(self):
        text = "# header\naxis_leftx_max=900\nbroken\naxis_lefty_max = 880 \nx=notanumber\n"
        self.assertEqual(calibration._parse_kv(text), {"axis_leftx_max": 900, "axis_lefty_max": 880})


if __name__ == "__main__":
    unittest.main()
