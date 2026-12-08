from tests.helpers import TempDirCase
from steamling_control import gyro


class GyroTest(TempDirCase):
    def setUp(self):
        super().setUp()
        self.conf = self.tmp / "gyro.conf"
        self.restarts = []
        (self.tmp / "ssc" / "rp6").mkdir(parents=True)

    def set(self, enabled):
        return gyro.set_gyro(enabled, conf=self.conf, restart=lambda: self.restarts.append(1) or True,
                             ssc=self.tmp / "ssc", board="rp6")

    def test_only_a_board_with_sensor_data_has_one(self):
        self.assertTrue(gyro.gyro_status(self.conf, self.tmp / "ssc", "rp6")["available"])
        self.assertFalse(gyro.gyro_status(self.conf, self.tmp / "ssc", "rpnova")["available"])

    def test_off_and_on_keep_the_axis_correction(self):
        self.conf.write_text('STEAMLING_GYRO_CORRECTION="0, 1, 0; 1, 0, 0; 0, 0, 1"\n')
        self.assertFalse(self.set(False)["enabled"])
        self.assertIn("STEAMLING_GYRO=0", self.conf.read_text())
        self.assertTrue(self.set(True)["enabled"])
        self.assertEqual(self.conf.read_text(), 'STEAMLING_GYRO_CORRECTION="0, 1, 0; 1, 0, 0; 0, 0, 1"\n')
        self.assertEqual(len(self.restarts), 2)

    def test_back_on_with_nothing_else_removes_the_file(self):
        self.set(False)
        self.set(True)
        self.assertFalse(self.conf.exists())

    def test_a_failed_restart_says_so(self):
        with self.assertRaises(RuntimeError):
            gyro.set_gyro(False, conf=self.conf, restart=lambda: False, ssc=self.tmp / "ssc", board="rp6")
