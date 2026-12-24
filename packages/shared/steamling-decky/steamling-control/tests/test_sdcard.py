import os

from tests.helpers import TempDirCase
from steamling_control import sdcard


class FreeSpaceTest(TempDirCase):
    def setUp(self):
        super().setUp()
        dev = os.stat(self.tmp).st_dev
        self.devno = f"{os.major(dev)}:{os.minor(dev)}"

    def test_what_is_left(self):
        fs = os.statvfs(self.tmp)
        free = sdcard._free_bytes(str(self.tmp), self.devno)
        self.assertAlmostEqual(free, fs.f_bavail * fs.f_frsize, delta=1 << 28)

    def test_a_folder_that_is_not_the_card_says_nothing(self):
        self.assertIsNone(sdcard._free_bytes(str(self.tmp), "179:1"))

    def test_no_card_in_use(self):
        self.assertIsNone(sdcard._free_bytes("", self.devno))
        self.assertIsNone(sdcard._free_bytes(str(self.tmp / "gone"), self.devno))
