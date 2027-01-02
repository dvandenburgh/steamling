import json
import unittest
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import tweaks
from steamling_control.touch import touch_disabled_for

CONTRACT = {
    "defaults": {"global": {"disableXalia": True}, "games": {}},
    "profiles": {
        "default": {"label": "Default", "config": {"TSOEnabled": "1"}},
        "fast": {"label": "Fast", "config": {"TSOEnabled": "0"}, "steam": "TSOEnabled:0"},
    },
}


class TweaksTest(TempDirCase):
    def setUp(self):
        super().setUp()
        self.contract = self.write("fex-profiles.json", json.dumps(CONTRACT))
        self.tweaks = self.tmp / "game-tweaks.json"
        patches = [mock.patch.object(tweaks, "FEX_PROFILES_CONFIG", self.contract),
                   mock.patch.object(tweaks, "TWEAKS_CONFIG", self.tweaks)]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)

    def test_x86_mesa_needs_the_driver_in_the_running_guest(self):
        dirs = {arch: self.tmp / arch for arch in ("arm", "x86")}
        self.write("arm/26.3.3/icd.json", "{}")
        self.write("x86/26.3.1/icd.json", "{}")
        versions = self.write("installed", "26.3.1\n")
        with mock.patch.multiple(tweaks, TURNIP_DIRS=dirs, CONTAINER_VK_LIST=versions, MOUNTED_VK=self.tmp / "guest"):
            self.write("guest/26.3.1/icd.json", "{}")
            self.assertEqual(tweaks.mesa_versions()[0]["label"], "26.3 (ARM only)")
            self.write("guest/26.3.1/libvulkan_freedreno.so", "driver")
            self.assertEqual(tweaks.mesa_versions()[0]["label"], "26.3")
            versions.write_text("26.2.4\n")
            self.assertEqual(tweaks.mesa_versions()[0]["label"], "26.3 (ARM only)")

    def test_missing_file_gives_the_contract_defaults(self):
        self.assertEqual(tweaks.load_tweaks(), CONTRACT["defaults"])

    def test_one_game_saved_leaves_the_rest_alone(self):
        self.tweaks.write_text(json.dumps({"global": {"fexProfile": "fast"}, "games": {"5": {"enabled": True}}}))
        tweaks.save_game("7", {"enabled": True, "envVars": "A=1"})
        self.assertEqual(tweaks.load_tweaks(), {
            "global": {"disableXalia": True, "fexProfile": "fast"},
            "games": {"5": {"enabled": True}, "7": {"enabled": True, "envVars": "A=1"}},
        })
        for appid, game in (("x", {}), ("7", None)):
            with self.assertRaises(ValueError):
                tweaks.save_game(appid, game)

    def test_saved_values_merge_over_defaults_and_bad_games_are_dropped(self):
        self.tweaks.write_text(json.dumps({
            "global": {"fexProfile": "fast"},
            "games": {"123": {"enabled": 1}, "not-an-id": {"enabled": True}, "456": "junk"},
        }))
        loaded = tweaks.load_tweaks()
        self.assertEqual(loaded["global"], {"disableXalia": True, "fexProfile": "fast"})
        self.assertEqual(loaded["games"], {"123": {"enabled": True}})

    def test_old_upscaler_names_still_work(self):
        for old, new in tweaks.RETIRED_UPSCALERS:
            self.tweaks.write_text(json.dumps({"global": {"upscalerAuto": old},
                                               "games": {"1": {"upscaler": old}, "2": {"upscaler": "fsr3"}}}))
            loaded = tweaks.load_tweaks()
            self.assertEqual(loaded["global"]["upscalerAuto"], new)
            self.assertEqual([game["upscaler"] for game in loaded["games"].values()], [new, "fsr3"])

    def test_corrupt_file_falls_back_to_defaults(self):
        self.tweaks.write_text("{not json")
        self.assertEqual(tweaks.load_tweaks(), CONTRACT["defaults"])

    def test_sanitize_rejects_non_objects_and_huge_payloads(self):
        with self.assertRaises(ValueError):
            tweaks.sanitize_tweaks([])
        with self.assertRaises(ValueError):
            tweaks.sanitize_tweaks({"global": {"x": "y" * 300000}})

    def test_save_round_trips(self):
        tweaks.save_tweaks({"global": {"audioLatency": "90"}, "games": {"7": {"enabled": True}, "x": {}}})
        saved = json.loads(self.tweaks.read_text())
        self.assertEqual(saved, {"global": {"audioLatency": "90"}, "games": {"7": {"enabled": True}}})

    def test_profile_labels_carry_the_steam_string(self):
        labels = tweaks.fex_profile_labels(tweaks.load_fex_contract())
        self.assertEqual(labels["fast"]["steam"], "TSOEnabled:0")
        self.assertEqual(labels["default"]["steam"], "")


class TouchMergeTest(unittest.TestCase):
    def test_per_game_value_only_counts_while_enabled(self):
        data = {"global": {"touchDisabled": False}, "games": {"1": {"enabled": False, "touchDisabled": True}}}
        self.assertFalse(touch_disabled_for(data, "1"))
        data["games"]["1"]["enabled"] = True
        self.assertTrue(touch_disabled_for(data, "1"))

    def test_no_game_means_touch_on(self):
        self.assertFalse(touch_disabled_for({"global": {"touchDisabled": True}}, None))


if __name__ == "__main__":
    unittest.main()
