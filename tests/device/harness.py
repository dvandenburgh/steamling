"""Run a handheld script against a fake system, so the ones that wipe or flash can be tested.

Each test gets a sandbox folder. The script under test is copied into it and run in its own user
and mount namespace (unshare -rm), where folders of the sandbox are bind-mounted over the real
paths the script uses (/home, /etc, /sys/block...). Nothing outside the sandbox can be touched:
the script runs as an unprivileged user that only looks like root inside the namespace.

Commands the script would run on the device (systemctl, parted, blkid...) are stubs in the
sandbox's bin folder, first on PATH. Every stub logs its arguments, so a test can check what
would have been run. `[ -b path ]` is true for paths marked with block_device(), since a user
namespace can't make real device nodes.

Where unprivileged user namespaces are off (some Ubuntu setups), every test here is skipped.
"""
import functools
import os
import pathlib
import shlex
import shutil
import subprocess
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parents[2]


@functools.lru_cache(maxsize=None)
def userns_works():
    try:
        return subprocess.run(["unshare", "-rm", "true"], capture_output=True, timeout=10).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False


def needs_userns(cls):
    return unittest.skipUnless(userns_works(), "unprivileged user namespaces are off here")(cls)


class Sandbox:
    def __init__(self, test):
        self.dir = pathlib.Path(tempfile.mkdtemp(prefix="steamling-test-"))
        test.addCleanup(shutil.rmtree, self.dir, ignore_errors=True)
        self.bin = self.path("bin", folder=True)
        self.log = self.dir / "calls.log"
        self.log.touch()
        self.binds = []       # (sandbox folder, real path)
        self.tmpfs = []       # real paths that get an empty tmpfs
        self.blockdevs = set()

    def path(self, rel, folder=False):
        """A path inside the sandbox, its parent folders made."""
        p = self.dir / rel
        (p if folder else p.parent).mkdir(parents=True, exist_ok=True)
        return p

    def at(self, rel):
        """The absolute path of rel in the sandbox, as text (a trailing / is kept)."""
        return str(self.dir / rel) + ("/" if rel.endswith("/") else "")

    def write(self, rel, text="", mode=None):
        p = self.path(rel)
        p.write_text(text)
        if mode is not None:
            p.chmod(mode)
        return p

    def stub(self, name, body="exit 0"):
        """A fake command: logs `name args...` to calls.log, then runs body (bash)."""
        self.write(f"bin/{name}",
                   f'#!/bin/bash\nprintf "%s\\n" "{name} $*" >> {shlex.quote(str(self.log))}\n{body}\n',
                   mode=0o755)

    def bind(self, rel, real):
        """Show sandbox folder rel at the real path while the script runs."""
        self.path(rel, folder=True)
        self.binds.append((self.dir / rel, real))

    def empty(self, real):
        """An empty, writable folder at the real path while the script runs."""
        self.tmpfs.append(real)

    def block_device(self, path):
        self.blockdevs.add(str(path))

    def fake_etc(self, rel="etc"):
        """A small /etc: enough for the dynamic linker and name lookups, plus a skel folder."""
        etc = self.path(rel, folder=True)
        for f in ("ld.so.cache", "ld.so.conf", "passwd", "group", "nsswitch.conf"):
            if os.path.isfile(f"/etc/{f}"):
                shutil.copy(f"/etc/{f}", etc / f)
        if os.path.isdir("/etc/ld.so.conf.d"):
            shutil.copytree("/etc/ld.so.conf.d", etc / "ld.so.conf.d", dirs_exist_ok=True)
        (etc / "skel").mkdir(exist_ok=True)
        self.bind(rel, "/etc")
        return etc

    def copy(self, script, rel, rewrite=None):
        """Copy a repo file into the sandbox, with absolute paths in it pointed into the sandbox.

        For paths no mount can stand in for, because nothing exists there on the machine running
        the test (/usr/lib/steamling, /flash): {"/usr/lib/steamling/": sb.at("usr/lib/steamling/")}.
        Plain text replacement, so include enough of the line to be unambiguous.
        """
        text = (REPO / script).read_text()
        # The shared shell helper, from the tree as a handheld would have it installed. Copied in:
        # the checkout may sit under a path a test mounts over (/home).
        log = self.dir / "lib/log.sh"
        if not log.exists():
            log.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / "packages/shared/steamling-base/log.sh", log)
        text = text.replace(". /usr/lib/steamling/log.sh", f". {log}")
        for old, new in (rewrite or {}).items():
            # A rewrite that no longer matches would run the script against the real path.
            if old not in text:
                raise AssertionError(f"{script} no longer contains {old!r}")
            text = text.replace(old, new)
        dest = self.write(rel, text)
        dest.chmod(0o755)
        return dest

    def calls(self, name=None):
        lines = self.log.read_text().splitlines()
        return [l for l in lines if name is None or l.split(" ", 1)[0] == name]

    def run(self, script, *args, env=None, stdin=None, rewrite=None):
        """Run the repo's script (path from the repo root) in the sandbox; rewrite as copy()."""
        copy = self.copy(script, "script/" + pathlib.Path(script).name, rewrite)
        bash_env = self.write("bash_env", (
            "BLOCKDEVS=(" + " ".join(shlex.quote(b) for b in sorted(self.blockdevs)) + ")\n"
            "function [ {\n"
            "  if builtin [ \"$#\" -ge 3 ] && builtin [ \"$1\" = -b ]; then\n"
            "    local d; for d in \"${BLOCKDEVS[@]}\"; do builtin [ \"$2\" = \"$d\" ] && return 0; done\n"
            "  fi\n"
            "  builtin [ \"$@\"\n"
            "}\n"))
        setup = "set -e\n"
        setup += "".join(f"mount -t tmpfs steamling-test {shlex.quote(r)}\n" for r in self.tmpfs)
        setup += "".join(f"mount --bind {shlex.quote(str(s))} {shlex.quote(r)}\n" for s, r in self.binds)
        setup += 'exec "$@"\n'
        environ = {"PATH": f"{self.bin}:/usr/local/bin:/usr/bin:/bin", "HOME": "/root", "LANG": "C.UTF-8",
                   "BASH_ENV": str(bash_env)}
        environ.update(env or {})
        # setsid: the script gets no controlling terminal, so one that writes to /dev/tty (the
        # session supervisor's messages, its screen clearing) can't reach the terminal running
        # the tests, which is the build's when check.sh runs inside ./build.sh.
        cmd = ["unshare", "-rm", "setsid", "--wait", "bash", "-c", setup, "_", "env", "-i",
               *(f"{k}={v}" for k, v in environ.items()), "bash", str(copy), *args]
        return subprocess.run(cmd, capture_output=True, text=True, input=stdin, timeout=120)
