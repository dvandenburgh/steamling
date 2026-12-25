import os
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import modes


class GameModesTest(TempDirCase):
    def setUp(self):
        super().setUp()
        self.file = self.tmp / "game-mode"
        self.tweaks = {"global": {}, "games": {"42": {"enabled": True, "fanMode": "quiet", "lavdMode": "bogus"}}}
        patch = mock.patch.object(modes, "load_tweaks", lambda: self.tweaks)
        patch.start()
        self.addCleanup(patch.stop)

    def after(self, line, running="42"):
        self.file.write_text(line)
        modes.sync_modes(running, self.file)
        return self.file.read_text()

    def test_a_pick_reaches_the_running_game(self):
        pid = os.getpid()
        self.assertEqual(self.after(f"{pid} - - 42\n"), f"{pid} quiet - 42\n")
        self.tweaks["games"]["42"]["enabled"] = False
        self.assertEqual(self.after(f"{pid} quiet performance 42\n"), f"{pid} - - 42\n")

    def test_only_that_game_while_it_runs(self):
        pid = os.getpid()
        for line, running in ((f"{pid} - - 7\n", "42"), (f"{pid} - - 42\n", None), ("999999999 - - 42\n", "42"),
                              (f"{pid} - -\n", "42"), ("", "42")):
            self.assertEqual(self.after(line, running), line)
        self.file.unlink()
        modes.sync_modes("42", self.file)
        self.assertFalse(self.file.exists())
