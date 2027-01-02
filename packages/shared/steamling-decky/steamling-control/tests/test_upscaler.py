import re
from pathlib import Path
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import tweaks as saved_tweaks
from steamling_control import upscaler

LAUNCHER = Path(__file__).resolve().parents[3] / "steamlingd" / "crate" / "gamelaunch" / "upscaler.rs"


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


class UpscalerTest(TempDirCase):
    @mock.patch("steamling_control.upscaler.subprocess.run")
    def test_only_a_game_with_a_control_file_needs_the_launcher(self, run):
        for appid in (None, "", "5", "../5"):
            upscaler.sync_upscaler(appid, base=self.tmp)
        run.assert_not_called()
        self.write("ctrl/5.txt", "enabled=1\n")
        upscaler.sync_upscaler("5", base=self.tmp)
        run.assert_called_once()
        self.assertEqual(run.call_args.args[0], ["/usr/lib/steamling/steamlingd", "upscaler-sync", "5"])
        self.assertEqual(run.call_args.kwargs["env"]["XDG_CACHE_HOME"], str(self.tmp.parent))

    def test_fsr_and_xess_count_too(self):
        # anti-cheat makes no difference
        self.write("dlss.json", '{"5": {"dlss": false, "others": ["/g/libxess.dll"]},'
                   ' "6": {"dlss": false, "others": ["/g/libxess.dll"], "antiCheat": true},'
                   ' "7": {"dlss": false, "others": []}}')
        self.assertIs(upscaler.suits_automatic("5", base=self.tmp), True)
        self.assertIs(upscaler.suits_automatic("6", base=self.tmp), True)
        self.assertIs(upscaler.suits_automatic("7", base=self.tmp), False)

    def test_a_game_that_never_got_going(self):
        self.write("dlss.json", '{"5": {"dlss": true}, "6": {"dlss": true}}')
        self.write("trial/5", "3\n20261207-1 100 /proton\n")
        self.write("trial/6", "2\n20261207-1 100 /proton\n")
        self.assertEqual(upscaler.automatic_says("5", base=self.tmp), "gave-up")
        self.assertIs(upscaler.automatic_says("6", base=self.tmp), True)
        self.assertIsNone(upscaler.automatic_says("7", base=self.tmp))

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
        self.assertEqual(upscaler.TRIALS, int(launcher("NS_TRIALS")))
        self.assertEqual(launcher("NS_RETIRED"), saved_tweaks.RETIRED_UPSCALERS)
        self.assertEqual(launcher("NS_FROM_LAUNCH_OPTIONS"), upscaler.FROM_LAUNCH_OPTIONS + "\n")
