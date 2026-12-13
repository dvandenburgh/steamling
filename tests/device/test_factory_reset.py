"""steamling-factory-reset: wipes /home at boot, keeping only the Steam client."""
import os
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-steamos-shim/steamling-factory-reset"


@needs_userns
class FactoryReset(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.home = sb.path("home", folder=True)
        self.etc = sb.fake_etc()
        sb.bind("home", "/home")
        sb.stub("getent", 'echo "deck:x:1000:1000::/home/deck:/bin/bash"')
        sb.stub("id", "echo 1000")
        for c in ("systemctl", "chown", "sync"):
            sb.stub(c)
        (self.etc / "skel" / ".bashrc").write_text("# skel\n")

        steam = "home/deck/.local/share/Steam"
        for f in ("steam.sh", "ubuntu12_32/steamui.so", "package/beta",   # the client: kept
                  "userdata/1/config.vdf", "steamapps/common/Game/game", "config/config.vdf",
                  "registry.vdf", "ssfn123", "logs/x.txt"):                # the user's: gone
            sb.write(f"{steam}/{f}", f)
        sb.write("home/deck/.steam/registry.vdf", "r")
        sb.write("home/deck/.steam/steam.pid", "1")
        os.symlink("/home/deck/.local/share/Steam", sb.path("home/deck/.steam/root"))
        sb.write("home/deck/Documents/letter.txt", "mine")
        sb.write("home/deck/.config/app.conf", "mine")
        sb.write("home/guest/notes", "theirs")

    def steam(self, rel):
        return self.home / "deck/.local/share/Steam" / rel

    def assertReset(self, out):
        self.assertEqual(out.returncode, 0, out.stderr)
        for kept in ("steam.sh", "ubuntu12_32/steamui.so", "package/beta"):
            self.assertTrue(self.steam(kept).is_file(), kept)
        for gone in ("userdata", "steamapps", "config", "registry.vdf", "ssfn123", "logs"):
            self.assertFalse(self.steam(gone).exists(), gone)
        dot = self.home / "deck/.steam"
        self.assertTrue(os.path.islink(dot / "root"))
        self.assertFalse((dot / "registry.vdf").exists())
        self.assertFalse((dot / "steam.pid").exists())
        self.assertFalse((self.home / "deck/Documents/letter.txt").exists())
        self.assertFalse((self.home / "deck/.config").exists())
        self.assertFalse((self.home / "guest").exists())
        for d in ("Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"):
            self.assertTrue((self.home / "deck" / d).is_dir(), d)
        self.assertEqual((self.home / "deck/.bashrc").read_text(), "# skel\n")
        self.assertEqual(sorted(os.listdir(self.home)), ["deck"])   # flag and holding folder gone
        self.assertTrue((self.etc / "steamos-oobe-image").exists())
        self.assertEqual(oct((self.home / "deck").stat().st_mode & 0o777), "0o700")

    def test_does_nothing_without_the_flag(self):
        out = self.sb.run(SCRIPT)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertTrue((self.home / "deck/Documents/letter.txt").exists())
        self.assertTrue(self.steam("userdata/1/config.vdf").exists())
        self.assertEqual(self.sb.calls(), [])

    def test_resets_home_and_keeps_the_client(self):
        self.sb.write("home/.steamling-factory-reset", "2026-12-13")
        self.assertReset(self.sb.run(SCRIPT))
        self.assertIn("systemctl stop user@1000.service", self.sb.calls())

    def test_resumes_after_power_loss_with_the_client_set_aside(self):
        # A run cut off after setting the client aside and wiping /home: the client exists only
        # in the holding folder and must come back, not be replaced by an empty set-aside.
        sb = self.sb
        sb.write("home/.steamling-factory-reset", "2026-12-13")
        hold = "home/.steamling-factory-reset-client"
        for f in ("Steam/steam.sh", "Steam/ubuntu12_32/steamui.so", "Steam/package/beta"):
            sb.write(f"{hold}/{f}", f)
        sb.path(f"{hold}/dotsteam", folder=True)
        os.symlink("/home/deck/.local/share/Steam", sb.path(f"{hold}/dotsteam/root"))
        import shutil
        shutil.rmtree(self.home / "deck")
        shutil.rmtree(self.home / "guest")
        self.assertReset(sb.run(SCRIPT))

    def test_resumes_when_cut_off_mid_set_aside(self):
        # Cut off while moving the client: a half-filled .new is redone from what is left.
        sb = self.sb
        sb.write("home/.steamling-factory-reset", "2026-12-13")
        sb.path("home/.steamling-factory-reset-client/.new/Steam", folder=True)
        os.replace(self.steam("steam.sh"), sb.path("home/.steamling-factory-reset-client/.new/Steam/steam.sh"))
        self.assertReset(sb.run(SCRIPT))


if __name__ == "__main__":
    unittest.main()
