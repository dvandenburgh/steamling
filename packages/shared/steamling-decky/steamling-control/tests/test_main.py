import asyncio
import unittest
from unittest import mock

from tests.helpers import TempDirCase  # noqa: F401  (puts py_modules on the path)
import main


class MainTest(unittest.TestCase):
    def setUp(self):
        self.seen = {}
        for name in ("sync_touch", "sync_gamepad", "sync_layout"):
            step = mock.Mock(side_effect=lambda appid, name=name: self.seen.__setitem__(name, appid))
            step.__name__ = name
            self._patch(name, step)
        self._patch("reassert_in_background", mock.Mock())
        self.plugin = main.Plugin()

    def _patch(self, name, value):
        patcher = mock.patch.object(main, name, value)
        patcher.start()
        self.addCleanup(patcher.stop)

    def _applied(self, call):
        asyncio.run(call)
        self.assertEqual(len(set(self.seen.values())), 1, self.seen)
        return self.seen["sync_touch"]

    def test_the_game_before_gets_its_settings_back(self):
        self.assertEqual(self._applied(self.plugin.game_lifetime("5", True)), "5")
        self.assertEqual(self._applied(self.plugin.game_lifetime("7", True)), "7")
        # told twice, as a reloaded frontend does
        self.assertEqual(self._applied(self.plugin.game_lifetime("7", True)), "7")
        self.assertEqual(self._applied(self.plugin.game_lifetime("7", False)), "5")
        self.assertIsNone(self._applied(self.plugin.game_lifetime("5", False)))

    def test_one_that_ends_in_the_background_changes_nothing(self):
        self._applied(self.plugin.game_lifetime("5", True))
        self._applied(self.plugin.game_lifetime("7", True))
        self.assertEqual(self._applied(self.plugin.game_lifetime("5", False)), "7")

    def test_a_game_that_went_down_with_steam_is_over(self):
        self._applied(self.plugin.game_lifetime("5", True))
        self.assertIsNone(self._applied(self.plugin.running_game("")))
        self.assertEqual(self._applied(self.plugin.running_game("7")), "7")

    def test_one_that_fails_does_not_hold_up_the_rest(self):
        main.sync_touch.side_effect = OSError("gone")
        with mock.patch("builtins.print") as said:
            asyncio.run(self.plugin.game_lifetime("5", True))
        self.assertEqual(self.seen, {"sync_gamepad": "5", "sync_layout": "5"})
        self.assertIn("sync_touch failed: gone", said.call_args.args[0])


if __name__ == "__main__":
    unittest.main()
