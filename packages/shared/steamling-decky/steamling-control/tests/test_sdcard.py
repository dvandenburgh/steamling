import json
import os
from types import SimpleNamespace
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import cardfolders, sdcard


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


class CardFoldersTest(TempDirCase):
    def setUp(self):
        super().setUp()
        self.calls = []
        self.answer = SimpleNamespace(returncode=0, stderr="")

        def host(args, timeout):
            self.calls.append(args)
            return self.answer

        for name, value in {
            "CONF": self.tmp / "etc/card.conf",
            "STORES": self.tmp / "cards",
            "_host": host,
            "installed_games": lambda: [{"appid": "613830", "name": "CHRONO TRIGGER"}],
        }.items():
            patch = mock.patch.object(cardfolders, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def test_on_until_turned_off(self):
        self.assertEqual(cardfolders.folders_status("u-1"), {"on": True, "here": 0, "card": 0, "busy": "", "note": ""})
        self.write("etc/card.conf", "OTHER=1\n")
        cardfolders.set_folders(False, "mmcblk0p1")
        self.assertEqual((self.tmp / "etc/card.conf").read_text(), "OTHER=1\nWINDOWS_FOLDERS=card\n")
        self.assertFalse(cardfolders.folders_status("")["on"])
        cardfolders.set_folders(True, None)
        self.assertEqual((self.tmp / "etc/card.conf").read_text(), "OTHER=1\nWINDOWS_FOLDERS=handheld\n")
        self.assertTrue(cardfolders.folders_status("u-1")["on"])
        self.assertEqual(self.calls, [[cardfolders.MOUNTER, "folders", "mmcblk0p1"]])

    def test_how_far_it_is(self):
        self.write("cards/u-1/status", json.dumps({"on": True, "here": 3, "card": 16, "busy": "613830", "note": ""}))
        status = cardfolders.folders_status("u-1")
        self.assertEqual((status["here"], status["card"], status["busy"]), (3, 16, "CHRONO TRIGGER"))
        self.write("cards/u-1/status", "half a fi")
        self.assertEqual(cardfolders.folders_status("u-1")["here"], 0)

    def test_a_failure_says_what_happens_now(self):
        self.answer.returncode = 1
        with self.assertRaises(RuntimeError):
            cardfolders.set_folders(False, "mmcblk0p1")
        self.assertFalse(cardfolders.folders_status("u-1")["on"])
