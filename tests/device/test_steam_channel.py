"""steamling-steam-channel: which channel package/beta holds, which client Steam runs with
-clientbeta, and which manifest sits under package/beta's name for Steam's updater."""
import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "packages/shared/steamling-steam/steamling-steam-channel"


class SteamChannel(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.steam = Path(tmp.name) / "Steam"
        self.pkg = self.steam / "package"
        self.pkg.mkdir(parents=True)
        self.tick = time.time() - 1000

    def run_it(self):
        out = subprocess.run(["bash", str(SCRIPT), str(self.steam)], capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout.strip()

    def beta(self):
        return (self.pkg / "beta").read_text().strip()

    def install(self, channel, version):
        # Each install is newer than the last, as Steam's own would be.
        self.tick += 10
        (self.pkg / f"steam_client_{channel}_linuxarm64.manifest").write_text(f'"version" "{version}"\n')
        installed = self.pkg / f"steam_client_{channel}_linuxarm64.installed"
        installed.write_text("")
        os.utime(installed, (self.tick, self.tick))

    def mirrored(self, beta):
        p = self.pkg / f"steam_client_{beta}_linuxarm64.manifest"
        return p.read_text() if p.exists() else None

    def test_fresh_home_gets_stable(self):
        self.pkg.rmdir()
        self.assertEqual(self.run_it(), "linux_arm64_stable")
        self.assertEqual(self.beta(), "steamdeck_stable")
        self.assertIsNone(self.mirrored("steamdeck_stable"))

    def test_a_stray_channel_is_replaced(self):
        (self.pkg / "beta").write_text("publicbeta\n")
        self.assertEqual(self.run_it(), "linux_arm64_stable")
        self.assertEqual(self.beta(), "steamdeck_stable")

    def test_an_old_beta_install_keeps_the_beta(self):
        (self.pkg / "beta").write_text("")
        self.install("linux_arm64_publicbeta", 43)
        self.assertEqual(self.run_it(), "linux_arm64_publicbeta")
        self.assertEqual(self.beta(), "steamdeck_publicbeta")

    def test_an_old_steamdeck_install_keeps_its_own_manifest(self):
        (self.pkg / "beta").write_text("steamdeck_stable\n")
        self.install("steamdeck_stable", 1792618285)
        self.assertEqual(self.run_it(), "linux_arm64_stable")
        self.assertIn("1792618285", self.mirrored("steamdeck_stable"))

    def test_the_newest_client_manifest_goes_under_the_beta_name(self):
        (self.pkg / "beta").write_text("steamdeck_stable\n")
        self.install("steamdeck_stable", 1792618285)
        self.install("linux_arm64_stable", 1797451042)
        self.run_it()
        self.assertIn("1797451042", self.mirrored("steamdeck_stable"))

    def test_the_beta_picked_in_steam_runs_the_beta_client(self):
        (self.pkg / "beta").write_text("steamdeck_publicbeta")
        self.install("linux_arm64_stable", 42)
        self.assertEqual(self.run_it(), "linux_arm64_publicbeta")
        # The stable client is the newest install, which isn't the beta's: no copy under its name.
        self.assertIsNone(self.mirrored("steamdeck_publicbeta"))
        self.install("linux_arm64_publicbeta", 43)
        self.run_it()
        self.assertIn("43", self.mirrored("steamdeck_publicbeta"))

    def test_back_to_stable_drops_the_stale_copy(self):
        (self.pkg / "beta").write_text("steamdeck_stable\n")
        self.install("linux_arm64_stable", 42)
        self.run_it()
        self.install("linux_arm64_publicbeta", 43)
        self.run_it()
        # The beta client is newest, so the stable copy would claim a client that isn't current.
        self.assertIsNone(self.mirrored("steamdeck_stable"))
        self.install("linux_arm64_stable", 44)
        self.run_it()
        self.assertIn("44", self.mirrored("steamdeck_stable"))


if __name__ == "__main__":
    unittest.main()
