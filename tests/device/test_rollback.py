"""steamling-rollback: switching the default btrfs root to a copy of a pre-update snapshot.

btrfs is a stub here that keeps subvolumes as plain folders: a snapshot is a copy, read-only is
a list, and the default subvolume is a file. What's tested is the order of things: nothing is
committed (set-default) until the copy is made and any changed kernel is staged, and a failure
before that leaves the system as it was.
"""
import json
import shutil
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-snapshots/steamling-rollback"
LIB = "packages/shared/steamling-snapshots/snapshot-lib.sh"

BTRFS = r'''
S="$(dirname "$(dirname "$0")")"
case "$1 $2" in
  "subvolume get-default") echo "ID 256 gen 10 top level 5 path $(cat "$S/default")" ;;
  "subvolume snapshot")    cp -a "$3" "$4" ;;
  "subvolume set-default") echo "$3" > "$S/set-default" ;;
  "property get")          grep -qxF "$4" "$S/ro.list" && echo ro=true || echo ro=false ;;
  "inspect-internal rootid") echo 300 ;;
  *) echo "btrfs stub: $*" >&2; exit 1 ;;
esac
'''

# The fs top is a sandbox folder; mounting it at the rollback's mount point is a link.
MOUNT = r'''
S="$(dirname "$(dirname "$0")")"
case "$*" in *subvolid=5*) t="${@: -1}"; rmdir "$t" 2>/dev/null; ln -sfn "$S/fs" "$t" ;; esac
exit 0
'''


@needs_userns
@unittest.skipUnless(shutil.which("jq"), "needs jq, which steamling-rollback reads its snapshots with")
class Rollback(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.fs = sb.path("fs", folder=True)
        sb.bind("run", "/run")
        sb.write("default", "@")
        sb.write("ro.list", "")
        sb.stub("btrfs", BTRFS)
        sb.stub("mount", MOUNT)
        sb.stub("umount", 'rm -f "${@: -1}" 2>/dev/null; exit 0')
        sb.stub("mountpoint", "exit 0")
        sb.stub("id", "echo 0")
        sb.stub("findmnt", 'case "$*" in *FSTYPE*) echo btrfs ;; *) echo "/dev/mmcblk0p2[/@]" ;; esac')
        sb.stub("steamling-snapshots")
        sb.stub("sync")
        sb.path("flash", folder=True)
        lib = sb.at("usr/lib/steamling/")
        self.rewrite = {". /usr/lib/steamling/snapshot-lib.sh": f". {lib}snapshot-lib.sh",
                        "regen=/usr/lib/steamling/": f"regen={lib}",
                        "FLASH=/flash": f"FLASH={sb.at('flash')}"}
        sb.copy(LIB, "usr/lib/steamling/snapshot-lib.sh",
                {"SNAP_DIR=/.snapshots": f"SNAP_DIR={self.fs}/@snapshots", "/etc/steamling/": sb.at("etc/steamling/")})
        self.root("@", kernel="kernel 7.3.8")

    def root(self, path, kernel, cmdline="root=PARTLABEL=STEAMLING_ROOT"):
        self.sb.write(f"fs/{path}/boot/Image", kernel)
        self.sb.write(f"fs/{path}/usr/lib/steamling/kernel-cmdline", cmdline)

    def snapshot(self, sid, kernel="kernel 7.3.8", ro=True, info=True):
        base = f"@snapshots/{sid}"
        self.root(f"{base}/snapshot", kernel)
        self.sb.write(f"fs/{base}/snapshot/var/lib/pacman/db.lck", "")
        if info:
            self.sb.write(f"fs/{base}/info.json", json.dumps({
                "id": sid, "created": "2026-12-13T12:00:00Z", "transaction_ok": True,
                "kernel_in_transaction": False, "targets_head": ["mesa"], "targets_count": 1}))
        if ro:
            with open(self.sb.dir / "ro.list", "a") as f:
                f.write(f"{self.fs}/{base}/snapshot\n")

    def deploy(self, body):
        self.sb.write("usr/lib/steamling/steamling-boot-deploy",
                      '#!/bin/bash\n[ "${1:-}" = --style ] && { echo qcom-abl; exit 0; }\n' + body + "\n", mode=0o755)

    def run_it(self, *args, stdin=None):
        return self.sb.run(SCRIPT, *args, stdin=stdin, rewrite=self.rewrite)

    def committed(self):
        p = self.sb.dir / "set-default"
        return p.read_text().strip() if p.exists() else None

    def new_roots(self):
        return sorted(p.name for p in self.fs.iterdir() if p.name.startswith("@rb-"))

    def test_rolls_back_to_the_newest_snapshot(self):
        self.snapshot("0001")
        self.snapshot("0002")
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("from snapshot 0002", out.stdout)
        [new] = self.new_roots()
        self.assertEqual(self.committed(), "300")
        self.assertFalse((self.fs / new / "var/lib/pacman/db.lck").exists())
        info = json.loads((self.fs / new / "var/lib/steamling/rollback-info.json").read_text())
        self.assertEqual((info["from_snapshot"], info["previous_default"]), ("0002", "@"))
        self.assertIn("steamling-snapshots prune --quiet", self.sb.calls())

    def test_refuses_a_writable_snapshot(self):
        self.snapshot("0001", ro=False)
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("not read-only", out.stderr)
        self.assertIsNone(self.committed())
        self.assertEqual(self.new_roots(), [])

    def test_refuses_a_missing_snapshot(self):
        self.snapshot("0001")
        out = self.run_it("--yes", "--to", "0009")
        self.assertEqual(out.returncode, 1)
        self.assertIn("'0009' not found", out.stderr)
        self.assertIsNone(self.committed())

    def test_no_snapshots_yet(self):
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("no snapshots exist yet", out.stderr)

    def test_cancelling_at_the_prompt_changes_nothing(self):
        self.snapshot("0001")
        out = self.run_it(stdin="n\n")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("Cancelled", out.stdout)
        self.assertIsNone(self.committed())
        self.assertEqual(self.new_roots(), [])

    def test_a_different_kernel_is_staged_then_swapped_in(self):
        self.snapshot("0001", kernel="kernel 7.3.7")
        self.sb.write("flash/KERNEL", "kernel 7.3.8 boot image")
        self.deploy('printf "boot image of %s" "$(cat "$SRCROOT/boot/Image")" > "$FLASH/KERNEL$OUT_SUFFIX"\n'
                    'echo md5 > "$FLASH/KERNEL.md5$OUT_SUFFIX"')
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(self.committed(), "300")
        self.assertEqual((self.sb.dir / "flash/KERNEL").read_text(), "boot image of kernel 7.3.7")
        self.assertFalse((self.sb.dir / "flash/KERNEL.new").exists())

    def test_a_failed_kernel_staging_commits_nothing(self):
        self.snapshot("0001", kernel="kernel 7.3.7")
        self.sb.write("flash/KERNEL", "kernel 7.3.8 boot image")
        self.deploy("exit 1")
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("NOTHING was committed", out.stderr)
        self.assertIsNone(self.committed())
        self.assertEqual((self.sb.dir / "flash/KERNEL").read_text(), "kernel 7.3.8 boot image")

    def test_one_rollback_at_a_time(self):
        self.snapshot("0001")
        self.sb.path("run/steamling/rollback.lock", folder=True)
        out = self.run_it("--yes")
        self.assertEqual(out.returncode, 1)
        self.assertIn("already running", out.stderr)
        self.assertIsNone(self.committed())


if __name__ == "__main__":
    unittest.main()
