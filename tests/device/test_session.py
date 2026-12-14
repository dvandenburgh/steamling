"""steamling-session: what the supervisor does when game mode or desktop mode keeps failing.

steamling-steam and steamling-desktop are stubs that exit at once, which is what a broken
session looks like to the supervisor (it counts anything under 5 s as a failure). Each pass
would wait a second; the tests shorten that.
"""
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-session/steamling-session"


@needs_userns
class Session(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.home = sb.path("home", folder=True)
        self.run_dir = sb.path("run", folder=True)
        self.state = sb.path("home/.local/state/steamling-session")
        # The supervisor kills whatever else is in its cgroup between sessions: here that list is
        # an empty file, never the cgroup of whatever runs the tests.
        self.scope = sb.write("cgroup.procs", "")
        sb.stub("steamling-steam", 'echo "game mode output"')
        sb.stub("steamling-desktop")
        for c in ("systemctl", "find"):
            sb.stub(c)
        sb.stub("pgrep", "exit 1")
        self.env = {"HOME": str(self.home), "XDG_RUNTIME_DIR": str(self.run_dir),
                    "XDG_STATE_HOME": str(self.home / ".local/state")}
        self.rewrite = {"[ -r /etc/profile ] && . /etc/profile": ":",
                        'SCOPE="/sys/fs/cgroup$(sed -n \'s/^0:://p\' /proc/self/cgroup)/cgroup.procs"':
                            f'SCOPE="{self.scope}"',
                        "tick 1": "tick 0.05"}

    def sessions(self):
        return [c.split(" ", 1)[0] for c in self.sb.calls() if c.startswith(("steamling-steam", "steamling-desktop"))]

    def run_it(self):
        return self.sb.run(SCRIPT, env=self.env, rewrite=self.rewrite)

    def test_failing_game_mode_opens_desktop_mode_for_this_boot(self):
        out = self.run_it()
        # three game mode failures, then desktop mode for this boot; when that fails too, it stops
        self.assertEqual(self.sessions(), ["steamling-steam"] * 3 + ["steamling-desktop"] * 3)
        self.assertEqual(out.returncode, 3, out.stderr)
        self.assertIn("opening desktop mode for this boot", out.stderr)
        # desktop mode is told why it opened, with game mode's last output
        self.assertIn("game mode output", (self.run_dir / "steamling-gamemode-failed").read_text())
        # not saved: the next boot starts with game mode again
        self.assertFalse(self.state.exists())

    def test_a_switch_from_desktop_mode_goes_back_to_game_mode(self):
        # The first desktop session does what Return to Game Mode does, then ends.
        self.sb.stub("steamling-desktop", f'''
if [ ! -e {self.sb.dir}/switched ]; then
  : > {self.sb.dir}/switched
  printf 'gamescope\\n' > {self.state}
  : > {self.run_dir}/steamling-session.switch
fi''')
        self.state.parent.mkdir(parents=True, exist_ok=True)
        out = self.run_it()
        self.assertEqual(out.returncode, 3, out.stderr)
        self.assertEqual(self.sessions()[:5], ["steamling-steam"] * 3 + ["steamling-desktop", "steamling-steam"])

    def test_failing_desktop_mode_goes_back_to_game_mode(self):
        self.sb.write("home/.local/state/steamling-session", "plasma\n")
        out = self.run_it()
        self.assertEqual(out.returncode, 3, out.stderr)
        self.assertEqual(self.sessions()[:4], ["steamling-desktop"] * 3 + ["steamling-steam"])
        self.assertEqual(self.state.read_text(), "gamescope\n")


if __name__ == "__main__":
    unittest.main()
