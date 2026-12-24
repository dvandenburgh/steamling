"""steamling-storage: what the handheld's disks are set to as they appear. The microSD card gets a
write batch of its own, so a game's reads don't wait behind a row of slow writes."""
import unittest

from harness import REPO, Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-bsp-common/steamling-storage"
CONF = "packages/shared/steamling-bsp-common/steamling-storage.conf"


@needs_userns
class Storage(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        sb.stub("logger")
        for disk in ("sda", "mmcblk0"):
            sb.write(f"block/{disk}/queue/scheduler", "none [mq-deadline] kyber adios bfq\n")
            sb.write(f"block/{disk}/queue/read_ahead_kb", "128\n")
            sb.write(f"block/{disk}/queue/iosched/fifo_batch", "16\n")
        sb.write("storage.conf", (REPO / CONF).read_text())

    def apply(self, disk):
        out = self.sb.run(SCRIPT, "apply", disk, rewrite={
            "/sys/block/": self.sb.at("block/"),
            "/usr/share/steamling/storage.conf": self.sb.at("storage.conf"),
            "/etc/steamling/storage.conf": self.sb.at("mine.conf")})
        self.assertEqual(out.returncode, 0, out.stderr)

    def value(self, disk, rel):
        return (self.sb.dir / f"block/{disk}/queue/{rel}").read_text().strip()

    def test_the_card_serves_a_read_after_every_write(self):
        self.apply("mmcblk0")
        self.assertEqual(self.value("mmcblk0", "iosched/fifo_batch"), "1")
        self.assertEqual(self.value("mmcblk0", "read_ahead_kb"), "256")

    def test_the_handhelds_own_storage_keeps_the_kernels(self):
        self.apply("sda")
        self.assertEqual(self.value("sda", "iosched/fifo_batch"), "16")
        self.assertEqual(self.value("sda", "scheduler"), "mq-deadline")

    def test_another_scheduler_has_no_such_thing(self):
        (self.sb.dir / "block/mmcblk0/queue/iosched/fifo_batch").unlink()
        self.apply("mmcblk0")
        self.assertFalse((self.sb.dir / "block/mmcblk0/queue/iosched/fifo_batch").exists())
        self.assertEqual(self.sb.calls("logger"), [])


if __name__ == "__main__":
    unittest.main()
