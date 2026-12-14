"""log.sh's try: a failing step is logged and the script carries on, in sh and in bash."""
import shutil
import subprocess
import tempfile
import unittest
import pathlib

from harness import REPO

LOG = REPO / "packages/shared/steamling-base/log.sh"


class Try(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp(prefix="steamling-test-"))
        self.addCleanup(shutil.rmtree, self.dir, ignore_errors=True)
        bin_ = self.dir / "bin"
        bin_.mkdir()
        # logger records what it was asked to log
        self.logged = self.dir / "logged"
        (bin_ / "logger").write_text(f'#!/bin/sh\nprintf "%s\\n" "$*" >> {self.logged}\n')
        (bin_ / "logger").chmod(0o755)
        self.path = f"{bin_}:/usr/bin:/bin"

    def sh(self, shell, body):
        script = self.dir / "steamling-thing"
        script.write_text(f"set -eu\n. {LOG}\n{body}\n")
        out = subprocess.run([shell, str(script)], capture_output=True, text=True,
                             env={"PATH": self.path}, timeout=30)
        logged = self.logged.read_text() if self.logged.exists() else ""
        return out, logged

    def shells(self):
        return [s for s in ("sh", "bash", "dash") if shutil.which(s)]

    def test_a_failure_is_logged_and_the_script_goes_on(self):
        for shell in self.shells():
            with self.subTest(shell=shell):
                self.logged.unlink(missing_ok=True)
                out, logged = self.sh(shell, "try sh -c 'echo to stdout; echo it broke >&2; exit 3'\necho after")
                self.assertEqual(out.returncode, 0, out.stderr)
                self.assertEqual(out.stdout, "to stdout\nafter\n")
                self.assertIn("-t steamling-thing", logged)
                self.assertIn("failed (exit 3): it broke", logged)

    def test_success_logs_nothing_and_passes_stdout(self):
        for shell in self.shells():
            with self.subTest(shell=shell):
                self.logged.unlink(missing_ok=True)
                out, logged = self.sh(shell, 'x="$(try echo captured)"; echo "x=$x"')
                self.assertEqual(out.stdout, "x=captured\n")
                self.assertEqual(logged, "")

    def test_write(self):
        target = self.dir / "knob"
        out, logged = self.sh("sh", f'try write {target} 120\ntry write {self.dir}/no/such/dir/knob 1')
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(target.read_text(), "120\n")
        self.assertIn("failed (exit", logged)

    def test_without_a_journal_it_goes_to_stderr(self):
        (self.dir / "bin/logger").write_text("#!/bin/sh\nexit 1\n")
        out, _ = self.sh("sh", "try false")
        self.assertEqual(out.returncode, 0)
        self.assertIn("steamling-thing: 'false' failed (exit 1)", out.stderr)


if __name__ == "__main__":
    unittest.main()
