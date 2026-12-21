import os
from pathlib import Path
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import upscaler

# The launcher writes the first control file and the plugin rewrites it mid-game, so the two
# have to agree on the backends and the file's lines.
LAUNCHER = Path(__file__).resolve().parents[3] / "steamling-steam" / "steamling-game-launch"


def launcher():
    namespace = {"__name__": "steamling_game_launch"}
    exec(compile(LAUNCHER.read_text(), str(LAUNCHER), "exec"), namespace)
    return namespace


def tweaks(backend, sharpness="", enabled=True):
    return {"global": {}, "games": {"5": {"enabled": enabled, "upscaler": backend, "upscalerSharpness": sharpness}}}


class UpscalerTest(TempDirCase):
    def test_merge_follows_the_enabled_switch(self):
        self.assertEqual(upscaler.upscaler_for(tweaks("fsr3", "40"), "5"), ("fsr3", "40"))
        self.assertEqual(upscaler.upscaler_for(tweaks("fsr3", enabled=False), "5"), ("", ""))
        self.assertEqual(upscaler.upscaler_for(tweaks("dlss"), "5"), ("", ""))

    def test_automatic_fills_in_for_a_game_with_dlss_and_no_pick(self):
        auto = {"global": {"upscalerAuto": "fsr4_1_lite_gpu"}, "games": {"5": {"enabled": True}}}
        self.assertEqual(upscaler.upscaler_for(auto, "5", base=self.tmp), ("", ""))
        self.write("dlss.json", '{"5": {"path": "/g", "build": "1", "dlss": false}, "6": {"dlss": true}}')
        self.assertEqual(upscaler.upscaler_for(auto, "5", base=self.tmp), ("", ""))
        self.assertEqual(upscaler.upscaler_for(auto, "6", base=self.tmp), ("fsr4_1_lite_gpu", ""))
        self.assertIs(upscaler.ships_dlss("6", base=self.tmp), True)
        self.assertIsNone(upscaler.ships_dlss("7", base=self.tmp))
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

    def test_automatic_upscalers_match_the_launcher(self):
        launch = launcher()
        self.assertEqual(upscaler.AUTO_BACKENDS, launch["NS_AUTO_BACKENDS"])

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
        launch = launcher()
        self.assertEqual(tuple(launch["NS_BACKENDS"]), upscaler.BACKENDS)
        for backend in ("", "fsr3", "sgsr2"):
            for sharpness in ("", "0", "40", "100", "250", "x"):
                self.assertEqual(launch["ns_ctrl_text"](backend, sharpness), upscaler.ctrl_text(backend, sharpness))
        self.assertEqual(launch["NS_FROM_LAUNCH_OPTIONS"], upscaler.FROM_LAUNCH_OPTIONS + "\n")

    def test_launch_options_win_over_the_saved_settings(self):
        launch = launcher()
        saved = {"upscaler": "fsr3", "upscalerSharpness": "40"}
        with mock.patch.dict("os.environ", {"NEURALSCALE": "sgsr2", "NEURALSCALE_COLOR": "pq"}):
            self.assertEqual(launch["ns_launch_options"](saved),
                             ({"upscaler": "sgsr2", "upscalerSharpness": "40", "upscalerColor": "pq"}, True))
        with mock.patch.dict("os.environ", {"NEURALSCALE": "off"}):
            self.assertEqual(launch["ns_launch_options"](saved)[0]["upscaler"], "")
        with mock.patch.dict("os.environ", {}, clear=True):
            self.assertEqual(launch["ns_launch_options"](saved), (saved, False))

    def test_detailed_log_goes_to_a_file(self):
        launch = launcher()
        with mock.patch.dict("os.environ", {"XDG_CACHE_HOME": str(self.tmp)}, clear=True):
            launch["ns_game_fixes"]({"upscalerLog": True})
            self.assertEqual(os.environ["PROTON_LOG"], "1")
            self.assertEqual(os.environ["PROTON_LOG_DIR"], str(self.tmp / "steamling-neuralscale" / "logs"))
            self.assertEqual(os.environ["WINLATOR_FSR4_LOG"], "2")
            self.assertTrue((self.tmp / "steamling-neuralscale" / "logs").is_dir())

    def test_detailed_log_from_a_launch_option_goes_to_a_file_too(self):
        launch = launcher()
        with mock.patch.dict("os.environ", {"XDG_CACHE_HOME": str(self.tmp), "NEURALSCALE_LOG": "2"}, clear=True):
            launch["ns_game_fixes"]({})
            self.assertEqual(os.environ["PROTON_LOG"], "1")
            self.assertEqual(os.environ["PROTON_LOG_DIR"], str(self.tmp / "steamling-neuralscale" / "logs"))
            self.assertEqual(os.environ["WINLATOR_FSR4_LOG"], "2")
