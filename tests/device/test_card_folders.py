"""sdcard-mount.sh: a card's Windows folders (compatdata) come from the handheld, and stay on the card
whenever that can't be set up."""
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-sdcard-automount/sdcard-mount.sh"
UUID = "55909568-363f-47f7-b4a6-fe045e5a2e8a"


@needs_userns
class CardFolders(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.apps = sb.path("card/steamapps/compatdata/7", folder=True).parent.parent
        sb.path("home/.local", folder=True)
        self.store = sb.dir / f"home/.local/share/steamling/cards/{UUID}"
        sb.stub("lsblk", f'case "$*" in *json*) echo \'{{"blockdevices":[{{"path":"x","label":"CARD","fstype":"ext4"}}]}}\' ;; *) echo {UUID} ;; esac')
        # the card is a folder here, and the handheld has one user; its mounts are shared, as systemd's are
        sb.stub("mount", f'case "$*" in *X-mount.idmap*) /usr/bin/mount --bind {sb.at("card")} "${{@: -1}}" && exec /usr/bin/mount --make-shared "${{@: -1}}" ;; esac; exec /usr/bin/mount "$@"')
        sb.stub("setpriv", 'while [ "$1" != env ]; do shift; done; exec "$@"')
        sb.stub("findmnt", f'[ ! -e {sb.at("in")} ] || echo {sb.at("media/CARD")}')
        sb.stub("systemctl")
        # what's mounted by the time Steam would hear of the card
        sb.stub("pgrep", f'grep -o "{sb.at("media")}[^ ]*" /proc/self/mountinfo > {sb.at("mounts")}; exit 1')
        self.helper("exit 0")

    def helper(self, body):
        self.sb.write("lib/prefixes", f'#!/bin/bash\necho "prefixes $*" >> {self.sb.log}\n{body}\n', mode=0o755)

    def run_it(self, action="add"):
        out = self.sb.run(SCRIPT, action, "mmcblk0p1", rewrite={
            "/run/media/deck": self.sb.at("media"), "STEAM_HOME=/home/deck": f"STEAM_HOME={self.sb.at('home')}",
            "/usr/lib/steamling/steamling-card-prefixes": self.sb.at("lib/prefixes"), "/bin/mount": "mount", "/bin/umount": "umount",
            "/etc/steamling/card.conf": self.sb.at("card.conf"), "/usr/bin/steamling-roms-sync": self.sb.at("none")})
        self.assertEqual(out.returncode, 0, out.stderr)
        mounts = self.sb.dir / "mounts"
        return [m.rsplit("/", 1)[-1] for m in mounts.read_text().split()] if mounts.exists() else []

    def test_the_handhelds_folder_goes_over_the_cards(self):
        self.assertEqual(self.run_it(), ["CARD", "compatdata.card", "compatdata"])
        raw = self.sb.at("media/CARD/steamapps/compatdata.card")
        self.assertIn(f"prefixes prepare {raw} {self.store}", self.sb.calls())
        self.assertEqual(self.sb.calls("systemctl"), [f"systemctl start --no-block steamling-card-prefixes@{UUID}.service"])

    def test_if_it_cannot_be_prepared_they_stay_on_the_card(self):
        self.helper("exit 1")
        self.assertEqual(self.run_it(), ["CARD"])
        self.assertEqual(self.sb.calls("systemctl"), [])

    def test_turned_off(self):
        self.sb.write("card.conf", "WINDOWS_FOLDERS=card\n")
        self.assertEqual(self.run_it(), ["CARD"])
        # until the last one is back, they have to be seen
        (self.store / "prefixes/7").mkdir(parents=True)
        self.assertEqual(self.run_it(), ["CARD", "compatdata.card", "compatdata"])

    def test_a_card_steam_has_not_used_yet(self):
        self.apps.rename(self.sb.dir / "card/other")
        self.assertEqual(self.run_it(), ["CARD"])

    def test_the_switch_does_not_mount_under_a_running_game(self):
        self.sb.write("in")
        self.sb.path("media/CARD/steamapps", folder=True)
        self.sb.stub("pgrep")
        self.run_it("folders")
        self.assertEqual(self.sb.calls("prefixes") + self.sb.calls("systemctl"), [])
        self.sb.stub("pgrep", "exit 1")
        self.run_it("folders")
        self.assertEqual(len(self.sb.calls("prefixes")), 1)


if __name__ == "__main__":
    unittest.main()
