import unittest
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import tuning


class ApplyTest(unittest.TestCase):
    def run_with(self, params, proc):
        with mock.patch.object(tuning.calibration, "_driver", return_value=(None, None, params)), \
             mock.patch.object(tuning, "run_cmd", return_value=proc) as run:
            return tuning.apply(), run

    def test_the_restore_tool_does_the_maths(self):
        done, run = self.run_with("/sys/module/pad/parameters", mock.Mock(returncode=0))
        self.assertTrue(done)
        run.assert_called_once_with([tuning.TOOL, "--tuning"])

    def test_no_driver_is_no_error(self):
        done, run = self.run_with(None, None)
        self.assertFalse(done)
        run.assert_not_called()

    def test_a_failure_is_reported(self):
        for proc in (None, mock.Mock(returncode=1)):
            with self.assertRaises(RuntimeError):
                self.run_with("/sys/module/pad/parameters", proc)


class FileTest(TempDirCase):
    def test_load_rejects_odd_values(self):
        path = self.write("tuning.conf", "left_deadzone=150\nleft_outer=42\nright_deadzone=9999\n")
        self.assertEqual(tuning.load(path), {"left": {"deadzone": 150, "outer": 100},
                                             "right": {"deadzone": 100, "outer": 100}})

    def test_set_writes_and_applies(self):
        path = self.tmp / "tuning.conf"
        with mock.patch.object(tuning, "TUNING", path), \
             mock.patch.object(tuning, "apply") as apply, \
             mock.patch.object(tuning.calibration, "_driver", return_value=(None, None, None)):
            tuning.set_tuning("right", 150, 95)
            with self.assertRaises(ValueError):
                tuning.set_tuning("middle", 100, 100)
        self.assertIn("right_deadzone=150", path.read_text())
        self.assertIn("right_outer=95", path.read_text())
        apply.assert_called_once_with()


if __name__ == "__main__":
    unittest.main()
