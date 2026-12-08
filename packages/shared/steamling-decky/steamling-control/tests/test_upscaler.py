from tests.helpers import TempDirCase
from steamling_control import upscaler


def tweaks(backend, sharpness="", enabled=True):
    return {"global": {}, "games": {"5": {"enabled": enabled, "upscaler": backend, "upscalerSharpness": sharpness}}}


class UpscalerTest(TempDirCase):
    def test_merge_follows_the_enabled_switch(self):
        self.assertEqual(upscaler.upscaler_for(tweaks("fsr3", "40"), "5"), ("fsr3", "40"))
        self.assertEqual(upscaler.upscaler_for(tweaks("fsr3", enabled=False), "5"), ("", ""))
        self.assertEqual(upscaler.upscaler_for(tweaks("dlss"), "5"), ("", ""))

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

    def test_status_only_while_fresh(self):
        path = self.write("status/5.txt", "enabled=1\nactive=1\nbackend_tag=FSR3.1-GPU\nrender=1280x720\n"
                                          "output=1920x1080\ngpu_us=3240\nreason=ok\n")
        mtime = path.stat().st_mtime
        status = upscaler.upscaler_status("5", base=self.tmp, now=mtime + 1)
        self.assertEqual(status, {"enabled": True, "active": True, "backend": "FSR3.1-GPU", "render": "1280x720",
                                  "output": "1920x1080", "gpuMs": 3.2, "reason": "ok"})
        self.assertIsNone(upscaler.upscaler_status("5", base=self.tmp, now=mtime + 10))
        self.assertIsNone(upscaler.upscaler_status("6", base=self.tmp, now=mtime))
