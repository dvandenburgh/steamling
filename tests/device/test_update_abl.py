"""steamling-update-abl: flashing OpenABL onto both abl slots, and every reason it refuses to."""
import hashlib
import os
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-bsp-common/steamling-update-abl"
SLOT = 65536
TAG_AT, TAG_LEN = 6656, 40


@needs_userns
class UpdateAbl(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.elf = os.urandom(20000)
        self.kit(version="1.2")
        self.a, self.b = sb.path("dev/abl_a"), sb.path("dev/abl_b")
        self.stock = b"\x5a" * SLOT
        for slot in (self.a, self.b):
            slot.write_bytes(self.stock)
            sb.block_device(slot)
        sb.stub("blkid", f'case "$*" in *abl_a*) echo {self.a} ;; *abl_b*) echo {self.b} ;; esac')
        self.slot_size(SLOT)
        sb.stub("mountpoint", "exit 0")
        sb.path("flash", folder=True)
        sb.bind("power", "/sys/class/power_supply")
        self.power(battery=80, charging=False)
        sb.empty("/run")
        self.env = {"STEAMLING_ABL_KIT": str(sb.dir / "kit"), "STEAMLING_ABL_BACKUP_DIR": str(sb.dir / "flash/openabl")}

    def kit(self, version):
        self.sb.write("kit/version", version + "\n")
        self.sb.path("kit/abl_signed-sm8550.elf").write_bytes(self.elf)

    def slot_size(self, size):
        self.sb.stub("blockdev", f"echo {size}")

    def power(self, battery, charging):
        self.sb.write("power/battery/type", "Battery\n")
        self.sb.write("power/battery/capacity", f"{battery}\n")
        self.sb.write("power/usb/type", "USB\n")
        self.sb.write("power/usb/online", "1\n" if charging else "0\n")

    def run_it(self, *args, stdin=None):
        return self.sb.run(SCRIPT, *args, env=self.env, stdin=stdin)

    def status(self):
        out = self.run_it("--status")
        self.assertEqual(out.returncode, 0, out.stderr)
        return dict(l.split("=", 1) for l in out.stdout.split())

    def flashed(self, slot):
        return slot.read_bytes()[:len(self.elf)] == self.elf

    def test_status_reports_a_stock_device(self):
        s = self.status()
        self.assertEqual((s["state"], s["soc"], s["shipped_version"]), ("differs", "sm8550", "1.2"))
        self.assertEqual(s["shipped_sum"], hashlib.sha256(self.elf[:TAG_AT] + bytes(TAG_LEN) + self.elf[TAG_AT + TAG_LEN:]).hexdigest()[:7])

    def test_status_without_a_kit(self):
        os.remove(self.sb.dir / "kit/abl_signed-sm8550.elf")
        self.assertEqual(self.status(), {"state": "nokit"})

    def test_status_without_abl_partitions(self):
        self.sb.stub("blkid")
        self.assertEqual(self.status(), {"state": "nopart"})

    def test_flashes_both_slots_and_backs_up_the_stock_ones(self):
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertTrue(self.flashed(self.a) and self.flashed(self.b))
        for s in "ab":
            self.assertEqual((self.sb.dir / f"flash/openabl/abl_{s}.img").read_bytes(), self.stock, s)
        self.assertEqual(self.status()["state"], "uptodate")
        again = self.run_it("--yes")
        self.assertIn("already up to date", again.stdout)

    def test_never_overwrites_an_existing_backup(self):
        self.sb.write("flash/openabl/abl_a.img", "the real stock one")
        self.assertEqual(self.run_it("--yes").returncode, 0)
        self.assertEqual((self.sb.dir / "flash/openabl/abl_a.img").read_text(), "the real stock one")

    def test_a_backup_that_fails_leaves_nothing_behind_and_flashes_nothing(self):
        # The boot partition fills up halfway through abl_b.
        self.sb.stub("dd", 'case "$*" in *abl_b.img.part*) echo half > "' + str(self.sb.dir) +
                     '/flash/openabl/abl_b.img.part"; exit 1 ;; esac; exec /usr/bin/dd "$@"')
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("Nothing was flashed", out.stderr)
        self.assertEqual((self.a.read_bytes(), self.b.read_bytes()), (self.stock, self.stock))
        self.assertEqual(sorted(p.name for p in (self.sb.dir / "flash/openabl").iterdir()), ["abl_a.img"])
        self.sb.stub("dd", 'exec /usr/bin/dd "$@"')
        self.assertEqual(self.run_it("--yes").returncode, 0)
        self.assertEqual((self.sb.dir / "flash/openabl/abl_b.img").read_bytes(), self.stock)

    def test_reads_each_slot_back_from_the_storage(self):
        self.assertEqual(self.run_it("--yes").returncode, 0)
        flushed = [c for c in self.sb.calls("blockdev") if "--flushbufs" in c]
        self.assertEqual(flushed, [f"blockdev --flushbufs {self.a}", f"blockdev --flushbufs {self.b}"])

    def test_a_bad_write_stops_before_the_other_slot(self):
        # The storage gives back something else than what was written.
        self.sb.stub("blockdev", f'case "$1" in --flushbufs) printf x > "$2" ;; *) echo {SLOT} ;; esac')
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("abl_a verify FAILED", out.stderr)
        self.assertEqual(self.b.read_bytes(), self.stock)

    def test_a_slot_that_already_has_it_is_left_alone(self):
        self.a.write_bytes(self.elf + self.stock[len(self.elf):])
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("abl_a already has it", out.stdout)
        self.assertNotIn(f"of={self.a}", out.stdout + "".join(self.sb.calls()))
        self.assertTrue(self.flashed(self.b))

    def test_a_tagged_restore_image_counts_as_up_to_date(self):
        # The recovery guide's 1.2 carries an OABLIMG1 tag in padding no signature covers.
        tagged = self.elf[:TAG_AT] + b"OABLIMG1".ljust(TAG_LEN, b"\0") + self.elf[TAG_AT + TAG_LEN:]
        for slot in (self.a, self.b):
            slot.write_bytes(tagged + self.stock[len(tagged):])
        self.assertEqual(self.status()["state"], "uptodate")

    def test_refuses_on_low_battery(self):
        self.power(battery=20, charging=False)
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("battery 20%", out.stderr)
        self.assertFalse(self.flashed(self.a) or self.flashed(self.b))

    def test_low_battery_is_fine_on_a_charger(self):
        self.power(battery=20, charging=True)
        self.assertEqual(self.run_it("--yes").returncode, 0)

    def test_refuses_a_slot_too_small(self):
        self.slot_size(4096)
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("does not fit", out.stderr)
        self.assertFalse(self.flashed(self.a))

    def test_refuses_1_3_without_a_boot_entry(self):
        # 1.3 and later only boot Boot Loader Spec entries; /flash has none here.
        self.kit(version="1.3")
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("Boot Loader Spec", out.stderr)
        self.assertFalse(self.flashed(self.a))

    def test_asks_first_and_stops_on_anything_but_flash(self):
        out = self.run_it(stdin="yes\n")
        self.assertEqual(out.returncode, 1)
        self.assertIn("aborted", out.stderr)
        self.assertFalse(self.flashed(self.a))
        self.assertEqual(self.run_it(stdin="FLASH\n").returncode, 0)
        self.assertTrue(self.flashed(self.b))

    def test_flashes_without_backup_when_flash_is_not_mounted(self):
        self.sb.stub("mountpoint", "exit 1")
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("flashing without a backup", out.stdout)
        self.assertFalse((self.sb.dir / "flash/openabl").exists())


if __name__ == "__main__":
    unittest.main()
