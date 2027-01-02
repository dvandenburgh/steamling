import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from tests.helpers import TempDirCase  # noqa: F401  (puts py_modules on the path)
from steamling_control import configio


class ConfigIoTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        self.tweaks = {"global": {}, "games": {}}
        for target, value in (("EXPORT_DIR", self.dir),
                              ("STEAM_CONFIG_VDF", self.dir / "none.vdf"),
                              ("load_tweaks", lambda: json.loads(json.dumps(self.tweaks))),
                              ("save_tweaks", self._save)):
            patcher = mock.patch.object(configio, target, value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def _save(self, tweaks):
        self.tweaks = tweaks

    def test_controller_type_and_touchscreen_travel(self):
        self.tweaks["games"]["10"] = {"enabled": True, "name": "Game", "gamepadType": "ds5",
                                      "touchDisabled": True, "fanMode": "quiet"}
        path = configio.export_config("10", "Game")["path"]
        data = json.loads(Path(path).read_text())
        entry = data["games"]["10"]
        self.assertEqual(entry["gamepadType"], "ds5")
        self.assertIs(entry["touchDisabled"], True)
        self.assertNotIn("fanMode", entry)

    def test_import_keeps_this_handhelds_fan_curve(self):
        self.tweaks["games"]["10"] = {"enabled": True, "name": "Game", "gamepadType": "xb360"}
        path = configio.export_config("10", "Game")["path"]
        self.tweaks["games"]["20"] = {"enabled": True, "name": "Other", "fanMode": "performance",
                                      "envVars": "OLD=1"}
        configio.apply_config(path, "10", "20", "Other")
        entry = self.tweaks["games"]["20"]
        self.assertEqual(entry["fanMode"], "performance")
        self.assertEqual(entry["gamepadType"], "xb360")
        self.assertNotIn("envVars", entry)

    def test_no_upscaler_is_a_pick_too(self):
        # without the key the game would get the automatic one
        for game, expected in (({"upscaler": ""}, ""), ({"upscaler": "fsr3"}, "fsr3"), ({}, None)):
            self.tweaks["games"]["10"] = {"enabled": True, "name": "Game", "envVars": "", **game}
            path = configio.export_config("10", "Game", allow_overwrite=True)["path"]
            configio.apply_config(path, "10", "20", "Other")
            self.assertEqual(self.tweaks["games"]["20"].get("upscaler"), expected)
            self.assertNotIn("envVars", self.tweaks["games"]["20"])

    def test_graphics_off_survives_sharing(self):
        self.tweaks["games"]["10"] = {"enabled": True, "lowerGraphics": ""}
        path = configio.export_config("10", "Game")["path"]
        configio.apply_config(path, "10", "20", "Other")
        self.assertEqual(self.tweaks["games"]["20"]["lowerGraphics"], "")

    def test_a_file_of_something_else_is_named_as_such(self):
        for text in ("not json", "[]", '{"games": {}}'):
            (self.dir / "x.json").write_text(text)
            with self.assertRaisesRegex(ValueError, "wasn't exported from Governor"):
                configio.read_config(self.dir / "x.json")

    def test_a_look_at_the_file_shows_its_environment_variables(self):
        self.tweaks["games"]["10"] = {"enabled": True, "name": "Game", "envVars": "A=1 B=2"}
        path = configio.export_config("10", "Game")["path"]
        self.assertEqual(configio.read_config(path)["games"][0]["envVars"], "A=1 B=2")
        self.tweaks["games"]["10"].pop("envVars")
        path = configio.export_config("10", "Game", allow_overwrite=True)["path"]
        self.assertEqual(configio.read_config(path)["games"][0]["envVars"], "")

    def test_importing_turns_them_on(self):
        self.tweaks["games"]["10"] = {"enabled": False, "name": "Game", "gamepadType": "xb360"}
        path = configio.export_config("10", "Game")["path"]
        configio.apply_config(path, "10", "20", "Other")
        self.assertIs(self.tweaks["games"]["20"]["enabled"], True)


if __name__ == "__main__":
    unittest.main()
