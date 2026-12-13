"""steamling-install-internal: its probe (--detect), its refusals and its --dry-run plan.

The partitioning itself isn't run here; these cover every decision made before it, which is
where a wrong answer would repartition the wrong disk or leave too little room.
"""
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-tools/steamling-install-internal"
GiB = 1024 ** 3


def parted_table(parts, disk="/dev/sda"):
    """`parted -m -s DISK unit B print` output for [(name, start GiB, end GiB)]."""
    lines = ["BYT;", f"{disk}:256060514304B:scsi:4096:4096:gpt:KIOXIA THGJFGT1E45BAIL:;"]
    for n, (name, start, end) in enumerate(parts, 1):
        s, e = int(start * GiB), int(end * GiB) - 1
        lines.append(f"{n}:{s}B:{e}B:{e - s + 1}B::{name}:;")
    return "\n".join(lines) + "\n"


STOCK = [("xbl", 0.001, 0.01), ("abl_a", 0.01, 0.02), ("modem", 0.02, 0.5), ("userdata", 1, 101)]


@needs_userns
class InstallInternal(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.disk = sb.path("dev/sda")
        self.disk.touch()
        sb.block_device(self.disk)
        sb.bind("sysblock", "/sys/block")
        sb.write("sysblock/sda/removable", "0\n")
        sb.stub("id", "echo 0")
        for tool in ("partprobe", "blkid", "blockdev", "mkfs.vfat", "mkfs.ext4", "rsync", "du"):
            sb.stub(tool)
        self.set_root("/dev/mmcblk0p2")
        self.set_table(STOCK)
        self.set_used(20)

    def set_root(self, source, fstype="ext4"):
        self.sb.stub("findmnt", f'case "$*" in *SOURCE*) echo {source} ;; *) echo {fstype} ;; esac')

    def set_table(self, parts):
        self.sb.write("parted.out", parted_table(parts, str(self.disk)))
        self.sb.stub("parted", f'cat {self.sb.dir}/parted.out')

    def set_used(self, gib):
        self.sb.stub("df", f'echo Used; echo {int(gib * GiB)}')

    def run_it(self, *args, stdin=None):
        return self.sb.run(SCRIPT, "--device", str(self.disk), *args, stdin=stdin)

    def detect(self):
        out = self.run_it("--detect")
        self.assertEqual(out.returncode, 0, out.stderr)
        return dict(l.split("=", 1) for l in out.stdout.split())

    def test_detect_fresh(self):
        # userdata 100 GiB; the SD uses 20 GiB, + 2 GiB headroom: Android keeps at most 77. Its
        # current size reads 99: parted's end is the partition's last byte, so it rounds down a MiB.
        self.assertEqual(self.detect(), {"mode": "fresh", "android_min_gib": "1", "android_max_gib": "77",
                                         "android_current_gib": "99", "sd_used_gib": "20"})

    def test_detect_root_minimum_caps_android(self):
        # A tiny SD still leaves steamling its 8 GiB minimum plus the 512 MiB boot partition.
        self.set_used(1)
        self.assertEqual(self.detect()["android_max_gib"], "91")

    def test_detect_occupied(self):
        self.set_table(STOCK[:-1] + [("userdata", 1, 50), ("STEAMLING", 50, 50.5), ("STEAMLING_ROOT", 50.5, 101)])
        d = self.detect()
        self.assertEqual((d["mode"], d["android_gib"], d["steamling_gib"]), ("occupied", "49", "51"))

    def test_detect_foreign(self):
        self.set_table(STOCK[:-1] + [("userdata", 1, 50), ("ROCKNIX", 50, 51), ("STORAGE", 51, 101)])
        self.assertEqual(self.detect(), {"mode": "foreign"})

    def test_detect_userdata_not_last(self):
        self.set_table(STOCK + [("vendor_extra", 101, 102)])
        self.assertEqual(self.detect(), {"mode": "foreign"})

    def test_detect_too_small(self):
        self.set_table(STOCK[:-1] + [("userdata", 1, 9)])
        self.assertEqual(self.detect()["mode"], "toosmall")

    def test_detect_sd_does_not_fit(self):
        self.set_used(95)
        d = self.detect()
        self.assertEqual((d["mode"], d["sd_used_gib"], d["steamling_max_gib"]), ("nofit", "95", "98"))
        self.assertGreater(int(d["free_gib"]), 0)

    def test_refuses_a_removable_disk(self):
        self.sb.write("sysblock/sda/removable", "1\n")
        out = self.run_it("--dry-run", "--yes", "--userdata-gib", "50")
        self.assertEqual(out.returncode, 1)
        self.assertIn("removable", out.stderr)

    def test_refuses_the_disk_it_booted_from(self):
        self.set_root(f"{self.disk}2")
        out = self.run_it("--dry-run", "--yes", "--userdata-gib", "50")
        self.assertEqual(out.returncode, 1)
        self.assertIn("the disk we booted from", out.stderr)

    def test_refuses_a_missing_disk(self):
        out = self.sb.run(SCRIPT, "--device", str(self.sb.dir / "dev/nothing"), "--detect")
        self.assertEqual(out.returncode, 1)
        self.assertIn("not found", out.stderr)

    def test_refuses_without_root(self):
        self.sb.stub("id", "echo 1000")
        out = self.run_it("--detect")
        self.assertEqual(out.returncode, 1)
        self.assertIn("must run as root", out.stderr)

    def test_refuses_an_existing_install(self):
        self.set_table(STOCK[:-1] + [("userdata", 1, 50), ("STEAMLING", 50, 50.5), ("STEAMLING_ROOT", 50.5, 101)])
        out = self.run_it("--dry-run", "--yes", "--userdata-gib", "40")
        self.assertEqual(out.returncode, 1)
        self.assertIn("existing install", out.stderr)

    def test_refuses_userdata_out_of_range(self):
        out = self.run_it("--dry-run", "--yes", "--userdata-gib", "78")
        self.assertEqual(out.returncode, 1)
        self.assertIn("out of range (1..77)", out.stderr)

    def test_dry_run_plans_and_writes_nothing(self):
        out = self.run_it("--dry-run", "--yes", "--userdata-gib", "50")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("PLAN for", out.stdout)
        self.assertIn("1024..52224 MiB    (Android, 50 GiB", out.stdout)
        self.assertIn("no changes made", out.stdout)
        # parted only ever printed the table; nothing was made, resized or synced to the disk
        for call in self.sb.calls("parted"):
            self.assertTrue(call.endswith(" print"), call)
        for tool in ("mkfs.vfat", "mkfs.ext4", "rsync", "partprobe"):
            self.assertEqual(self.sb.calls(tool), [], tool)


if __name__ == "__main__":
    unittest.main()
