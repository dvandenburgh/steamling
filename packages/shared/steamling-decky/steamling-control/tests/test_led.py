from tests.helpers import TempDirCase
from steamling_control import led


class LedTest(TempDirCase):
    def test_segments_are_the_rp6_rings(self):
        for name in ("rgb:l2", "rgb:l1", "rgb:r1", "white:status"):
            (self.tmp / name).mkdir()
        self.assertEqual([p.name for p in led._segments("left", self.tmp)], ["rgb:l1", "rgb:l2"])
        self.assertEqual([p.name for p in led._segments("right", self.tmp)], ["rgb:r1"])

    def test_channels_follow_multi_index(self):
        seg = self.tmp / "rgb:l1"
        self.write("rgb:l1/multi_index", "blue green red\n")
        self.write("rgb:l1/max_brightness", "100\n")
        led._write_segment(seg, (10, 20, 30), 180)
        self.assertEqual((seg / "multi_intensity").read_text(), "30 20 10\n")
        self.assertEqual((seg / "brightness").read_text(), "100\n")

    def test_old_side_setting_is_dropped(self):
        clean = led._sanitize({"enabled": True, "sides": False})
        self.assertNotIn("sides", clean)
        self.assertTrue(clean["enabled"])
