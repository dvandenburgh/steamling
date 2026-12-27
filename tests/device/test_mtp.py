"""steamling-mtp: what a computer gets to see over USB."""
import os
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-tools/steamling-mtp"


@needs_userns
class Mtp(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        for name in ("modprobe", "mountpoint", "mount"):
            sb.stub(name)
        sb.stub("systemd-id128", "echo 0123456789abcdef")
        sb.stub("getent", "echo deck:x:1001:1001::/home/deck:/bin/bash")
        sb.stub("id", "[ $# = 2 ] && echo 1001 || echo 0")
        # configfs makes the folders above (strings, configs, functions) by itself
        sb.stub("mkdir", '/usr/bin/mkdir -p "$@"')
        sb.path("gadget", folder=True)
        sb.path("run", folder=True)

    def conf(self, *mounts):
        lines = " ".join(f"'{m}'" for m in mounts)
        self.sb.stub("findmnt", f'[ "$1" = -rn ] && printf "%s\\n" {lines} || echo /dev/sda19')
        out = self.sb.run(SCRIPT, "setup", rewrite={"/sys/kernel/config/usb_gadget": self.sb.at("gadget"),
                                                   "/dev/ffs-mtp": self.sb.at("ffs"),
                                                   "/run/steamling-mtp": self.sb.at("run")})
        self.assertEqual(out.returncode, 0, out.stderr)
        return (self.sb.dir / "run/umtprd.conf").read_text()

    def test_a_card_with_a_space_in_its_name(self):
        conf = self.conf("/dev/sda19 /", r"/dev/mmcblk0p1 /run/media/deck/MY\x20CARD",
                         r"/dev/mmcblk0p1[/steamapps/compatdata] /run/media/deck/MY\x20CARD/steamapps/compatdata.card")
        self.assertEqual(os.readlink(self.sb.dir / "run/sdcard"), "/run/media/deck/MY CARD")
        self.assertIn('"SD Card" "rw,removable"', conf)

    def test_no_card(self):
        conf = self.conf("/dev/sda19 /")
        self.assertIn('storage "/home/deck" "Home" "rw"', conf)
        self.assertNotIn("SD Card", conf)
        self.assertFalse(os.path.lexists(self.sb.dir / "run/sdcard"))
