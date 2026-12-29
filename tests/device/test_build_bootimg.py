"""steamling-build-bootimg: writing the kernel OpenABL starts, and saying so when it can't."""
import hashlib
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-bsp-common/steamling-build-bootimg"


@needs_userns
class BuildBootimg(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.flash = sb.path("flash", folder=True)
        self.root = sb.path("root", folder=True)
        sb.write("root/boot/Image", "a kernel")
        sb.write("root/usr/lib/steamling/kernel-cmdline", "quiet splash\n")
        sb.write("root/usr/lib/steamling/kernelrelease", "7.4.0\n")
        sb.write("lib/mkbootimg/mkbootimg.py")
        sb.write("lib/steamling-mkkernel", '#!/bin/bash\ncat "$1" > "$5"\necho " with $3" >> "$5"\n', mode=0o755)
        sb.write("flash/KERNEL", "the old kernel")
        sb.write("flash/KERNEL.md5", "old  KERNEL\n")
        sb.empty("/run")
        self.new = "a kernel with quiet splash\n"
        sb.stub("mountpoint", f'[ -e {sb.at("mounted")} ]')
        sb.stub("mount", "exit 0")
        sb.stub("logger")
        sb.stub("systemd-detect-virt", "exit 1")
        sb.write("mounted")

    def run_it(self, booted=True, **env):
        rewrite = {"/usr/lib/steamling/mkbootimg": self.sb.at("lib/mkbootimg"),
                   "/usr/lib/steamling/steamling-mkkernel": self.sb.at("lib/steamling-mkkernel"),
                   "[ ! -d /run/systemd/system ]": "false" if booted else "true"}
        return self.sb.run(SCRIPT, env={"FLASH": str(self.flash), "SRCROOT": str(self.root), **env}, rewrite=rewrite)

    def files(self):
        return {p.name: p.read_text() for p in self.flash.iterdir()}

    def test_writes_the_kernel_its_sum_and_keeps_the_old_one(self):
        out = self.run_it()
        self.assertEqual(out.returncode, 0, out.stderr)
        md5 = hashlib.md5(self.new.encode()).hexdigest()
        self.assertEqual(self.files(), {"KERNEL": self.new, "KERNEL.md5": f"{md5}  KERNEL\n", "KERNEL.bak": "the old kernel"})

    def test_staged_for_a_rollback_it_leaves_the_live_ones(self):
        self.assertEqual(self.run_it(OUT_SUFFIX=".new").returncode, 0)
        files = self.files()
        self.assertEqual((files["KERNEL"], files["KERNEL.new"]), ("the old kernel", self.new))
        self.assertNotIn("KERNEL.bak", files)

    def test_a_copy_that_went_wrong_never_becomes_the_kernel(self):
        self.sb.stub("cmp", "exit 1")
        out = self.run_it()
        self.assertEqual(out.returncode, 1)
        self.assertEqual(self.files()["KERNEL"], "the old kernel")
        self.assertFalse([n for n in self.files() if n.endswith(".part")])

    def test_mounts_the_boot_partition_when_it_is_not(self):
        (self.sb.dir / "mounted").unlink()
        self.sb.stub("mount", f'touch {self.sb.at("mounted")}')
        self.assertEqual(self.run_it().returncode, 0)
        self.assertIn(f"mount {self.flash}", self.sb.calls("mount"))
        self.assertEqual(self.files()["KERNEL"], self.new)

    def test_says_so_when_the_boot_partition_cannot_be_mounted(self):
        (self.sb.dir / "mounted").unlink()
        out = self.run_it()
        self.assertEqual(out.returncode, 1)
        self.assertIn("still starts its old kernel", out.stderr)
        self.assertEqual(self.files()["KERNEL"], "the old kernel")

    def test_an_image_build_is_not_a_failure(self):
        (self.sb.dir / "mounted").unlink()
        out = self.run_it(booted=False)
        self.assertEqual((out.returncode, self.sb.calls("mount")), (0, []))
        self.assertIn("skipping", out.stdout)


if __name__ == "__main__":
    unittest.main()
