import re
from pathlib import Path

from tests.helpers import TempDirCase
from steamling_control import tweaks as saved_tweaks
from steamling_control import upscaler

# The launcher (steamling-game-launch, in steamlingd) writes the first control file and the plugin
# rewrites it mid-game, so the two have to agree on the backends and the file's lines. Its own
# tests check its control file against the same text these expect.
LAUNCHER = Path(__file__).resolve().parents[3] / "steamlingd" / "crate" / "gamelaunch.rs"


def launcher(name):
    # one line each there: const NAME: [&str; N] = ["a", "b"]; pairs of them; or const NAME: &str = "text\n";
    value = re.search(rf"^const {name}: [^=]+= (.+);$", LAUNCHER.read_text(), re.M).group(1)
    if value.startswith("[("):
        return tuple(re.findall(r'\("([^"]*)", "([^"]*)"\)', value))
    if value.isdigit():
        return value
    if value[0] == "[":
        return tuple(re.findall(r'"([^"]*)"', value))
    return value[1:-1].replace("\\n", "\n")


def tweaks(backend, sharpness="", enabled=True):
    return {"global": {}, "games": {"5": {"enabled": enabled, "upscaler": backend, "upscalerSharpness": sharpness}}}


class UpscalerTest(TempDirCase):
    def test_merge_follows_the_enabled_switch(self):
        self.assertEqual(upscaler.upscaler_for(tweaks("fsr3", "40"), "5"), ("fsr3", "40"))
        self.assertEqual(upscaler.upscaler_for(tweaks("fsr3", enabled=False), "5"), ("", ""))
        self.assertEqual(upscaler.upscaler_for(tweaks("dlss"), "5"), ("", ""))

    def test_fsr_and_xess_count_too_but_not_next_to_anti_cheat(self):
        self.write("dlss.json", '{"5": {"dlss": false, "others": ["/g/libxess.dll"], "antiCheat": false},'
                   ' "6": {"dlss": false, "others": ["/g/libxess.dll"], "antiCheat": true},'
                   ' "7": {"dlss": false, "others": []}}')
        self.assertIs(upscaler.suits_automatic("5", base=self.tmp), True)
        self.assertIs(upscaler.suits_automatic("6", base=self.tmp), False)
        self.assertIs(upscaler.suits_automatic("7", base=self.tmp), False)
        # the player gets to know which of the two it is
        says = [upscaler.automatic_says(game, base=self.tmp) for game in "5678"]
        self.assertEqual(says, [True, "anti-cheat", False, None])

    def test_automatic_fills_in_for_a_game_with_dlss_and_no_pick(self):
        auto = {"global": {"upscalerAuto": "fsr4_1_lite_gpu"}, "games": {"5": {"enabled": True}}}
        self.assertEqual(upscaler.upscaler_for(auto, "5", base=self.tmp), ("", ""))
        self.write("dlss.json", '{"5": {"path": "/g", "build": "1", "dlss": false}, "6": {"dlss": true}}')
        self.assertEqual(upscaler.upscaler_for(auto, "5", base=self.tmp), ("", ""))
        self.assertEqual(upscaler.upscaler_for(auto, "6", base=self.tmp), ("fsr4_1_lite_gpu", ""))
        self.assertIs(upscaler.suits_automatic("6", base=self.tmp), True)
        self.assertIsNone(upscaler.suits_automatic("7", base=self.tmp))
        # the game's own pick wins, Off included; the NPU can't be automatic
        auto["games"]["6"] = {"enabled": True, "upscaler": ""}
        self.assertEqual(upscaler.upscaler_for(auto, "6", base=self.tmp), ("", ""))
        auto["games"]["6"] = {"enabled": True}
        auto["global"]["upscalerAuto"] = "fsr4_1_lite_npu"
        self.assertEqual(upscaler.upscaler_for(auto, "6", base=self.tmp), ("", ""))

    def test_sync_keeps_an_automatic_upscaler_on(self):
        self.write("dlss.json", '{"5": {"dlss": true}}')
        ctrl = self.write("ctrl/5.txt", "enabled=1\nbackend=fsr3\nsharpness=0.55\n")
        auto = {"global": {"upscalerAuto": "fsr3"}, "games": {}}
        upscaler.sync_upscaler("5", auto, base=self.tmp)
        self.assertEqual(ctrl.read_text(), "enabled=1\nbackend=fsr3\nsharpness=0.55\n")
        auto["global"]["upscalerAuto"] = ""
        upscaler.sync_upscaler("5", auto, base=self.tmp)
        self.assertEqual(ctrl.read_text(), "enabled=0\nsharpness=0.55\n")

    def test_a_game_that_never_got_going(self):
        self.write("dlss.json", '{"5": {"dlss": true}, "6": {"dlss": true}}')
        self.write("trial/5", "3\n20261207-1 100 /proton\n")
        self.write("trial/6", "2\n20261207-1 100 /proton\n")
        self.assertEqual(upscaler.automatic_says("5", base=self.tmp), "gave-up")
        self.assertIs(upscaler.automatic_says("6", base=self.tmp), True)
        self.assertIsNone(upscaler.automatic_says("7", base=self.tmp))

    def test_automatic_upscalers_match_the_launcher(self):
        self.assertEqual(upscaler.AUTO_BACKENDS, launcher("NS_AUTO_BACKENDS"))
        self.assertEqual(upscaler.TRIALS, int(launcher("NS_TRIALS")))

    def test_ctrl_text_matches_the_launcher(self):
        self.assertEqual(upscaler.ctrl_text("sgsr2", "40"), "enabled=1\nbackend=sgsr2\nsharpness=0.40\n")
        self.assertEqual(upscaler.ctrl_text("", ""), "enabled=0\nsharpness=0.55\n")
        self.assertEqual(upscaler.ctrl_text("fsr3", "250"), "enabled=1\nbackend=fsr3\nsharpness=0.55\n")

    def test_sync_only_touches_a_game_started_with_the_layer(self):
        self.assertIsNone(upscaler.sync_upscaler("5", tweaks("fsr3"), base=self.tmp))
        self.assertFalse((self.tmp / "ctrl").exists())
        ctrl = self.write("ctrl/5.txt", "enabled=1\nbackend=fsr4_1_lite_gpu\nsharpness=0.55\n")
        upscaler.sync_upscaler("5", tweaks("fsr3", "100"), base=self.tmp)
        self.assertEqual(ctrl.read_text(), "enabled=1\nbackend=fsr3\nsharpness=1.00\n")
        upscaler.sync_upscaler("5", tweaks(""), base=self.tmp)
        self.assertEqual(ctrl.read_text(), "enabled=0\nsharpness=0.55\n")
        self.assertIsNone(upscaler.sync_upscaler(None, tweaks("fsr3"), base=self.tmp))

    def test_sync_leaves_a_game_its_launch_options_set_up(self):
        text = "enabled=1\nbackend=sgsr2\nsharpness=0.55\nsource=launch-options\n"
        ctrl = self.write("ctrl/5.txt", text)
        upscaler.sync_upscaler("5", tweaks(""), base=self.tmp)
        self.assertEqual(ctrl.read_text(), text)

    def test_status_only_while_fresh(self):
        path = self.write("status/5.txt", "enabled=1\nactive=1\nbackend_tag=FSR3.1-GPU\nrender=1280x720\n"
                                          "output=1920x1080\ngpu_us=3240\nreason=ok\n")
        mtime = path.stat().st_mtime
        status = upscaler.upscaler_status("5", base=self.tmp, now=mtime + 1)
        self.assertEqual(status, {"enabled": True, "active": True, "backend": "FSR3.1-GPU", "render": "1280x720",
                                  "output": "1920x1080", "gpuMs": 3.2, "reason": "ok", "launchOptions": False})
        self.write("ctrl/5.txt", "enabled=1\nbackend=fsr3\nsharpness=0.55\nsource=launch-options\n")
        self.assertTrue(upscaler.upscaler_status("5", base=self.tmp, now=mtime + 1)["launchOptions"])
        self.assertIsNone(upscaler.upscaler_status("5", base=self.tmp, now=mtime + 10))
        self.assertIsNone(upscaler.upscaler_status("6", base=self.tmp, now=mtime))

    def test_the_launcher_agrees(self):
        self.assertEqual(launcher("NS_BACKENDS"), upscaler.BACKENDS)
        self.assertEqual(launcher("NS_RETIRED"), saved_tweaks.RETIRED_UPSCALERS)
        self.assertEqual(launcher("NS_FROM_LAUNCH_OPTIONS"), upscaler.FROM_LAUNCH_OPTIONS + "\n")
