"""steamling-card-trim: a microSD card is trimmed once a week, in steps, and never under a game."""
import os
import time
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-sdcard-automount/steamling-card-trim"
GB = 1 << 30


@needs_userns
class CardTrim(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        sb.stub("findmnt", 'printf "%s\\n" "/dev/sda19 aaaa /home" '
                           '"/dev/mmcblk0p1 bbbb /run/media/deck/MY\\\\x20CARD"')
        sb.stub("fstrim", 'echo "/x: 1 GiB (1000000000 bytes) trimmed"')
        sb.stub("pgrep", "exit 1")
        sb.stub("sleep")
        sb.write("block/mmcblk0/stat", "1 0 100 0 1 0 100 0 0 0 0\n")
        sb.write("block/mmcblk0/queue/discard_max_bytes", "1000000\n")
        sb.write("class/mmcblk0p1/size", f"{(GB * 2 + 512) // 512}\n")
        self.stamp = sb.path("stamps/bbbb")

    def run_it(self, *args, want="stdout"):
        out = self.sb.run(SCRIPT, *args, rewrite={"/sys/block": self.sb.at("block"),
                                                 "/sys/class/block": self.sb.at("class"),
                                                 "/var/lib/steamling/card-trim": self.sb.at("stamps")})
        self.assertEqual(out.returncode, 0, out.stderr)
        return getattr(out, want)

    def test_the_card_in_steps_and_only_the_card(self):
        out = self.run_it()
        self.assertEqual(self.sb.calls("fstrim"),
                         [f"fstrim -v -o {i * GB} -l {GB} /run/media/deck/MY CARD" for i in range(3)])
        self.assertIn("3 GB of it", out)
        self.assertTrue(self.stamp.exists())

    def test_once_a_week(self):
        self.stamp.touch()
        self.run_it()
        self.assertEqual(self.sb.calls("fstrim"), [])
        os.utime(self.stamp, (time.time() - 8 * 86400,) * 2)
        self.run_it()
        self.assertEqual(len(self.sb.calls("fstrim")), 3)
        self.assertLess(time.time() - self.stamp.stat().st_mtime, 60)

    def test_not_under_a_game(self):
        self.sb.stub("pgrep")
        self.run_it()
        self.assertEqual(self.sb.calls("fstrim"), [])
        self.assertFalse(self.stamp.exists())

    def test_a_game_that_starts_meanwhile_stops_it(self):
        self.sb.stub("pgrep", f"[ $(grep -c ^fstrim {self.sb.log}) -ge 1 ]")
        self.run_it()
        self.assertEqual(len(self.sb.calls("fstrim")), 1)
        self.assertFalse(self.stamp.exists())

    def test_not_while_a_download_writes_to_it(self):
        stat = self.sb.at("block/mmcblk0/stat")
        self.sb.stub("sleep", f"echo 1 0 100 0 1 0 90000 0 0 0 0 > {stat}")
        self.run_it()
        self.assertEqual(self.sb.calls("fstrim"), [])
        self.run_it("now")
        self.assertEqual(len(self.sb.calls("fstrim")), 3)

    def test_a_card_that_cannot(self):
        self.sb.write("block/mmcblk0/queue/discard_max_bytes", "0\n")
        self.run_it("now")
        self.assertEqual(self.sb.calls("fstrim"), [])

    def test_a_failure_is_tried_again_and_says_why(self):
        self.sb.stub("fstrim", 'echo "fstrim: Input/output error" >&2; exit 1')
        self.assertIn("Input/output error", self.run_it(want="stderr"))
        self.assertEqual(len(self.sb.calls("fstrim")), 1)
        self.assertFalse(self.stamp.exists())

    def test_a_filesystem_that_ends_before_its_partition(self):
        self.sb.stub("fstrim", '[ "$3" = 0 ] && exit 0; echo "fstrim: Invalid argument" >&2; exit 1')
        self.run_it()
        self.assertEqual(len(self.sb.calls("fstrim")), 2)
        self.assertTrue(self.stamp.exists())


if __name__ == "__main__":
    unittest.main()
