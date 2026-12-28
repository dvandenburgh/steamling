"""scripts/base-upgrade.py: what a new base does to a handheld running the old one.

The bases are small repo databases written here, and "compiled" packages hold one arm64 ELF file
that names the libraries it loads. The two stories are Steamling's own: Cemu left behind when Boost
moved, and opencv, dropped from the base, whose GStreamer pin stopped every update.
"""
import io
import os
import struct
import subprocess
import sys
import tarfile
import tempfile
import unittest

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../.."))
SCRIPT = os.path.join(ROOT, "scripts/base-upgrade.py")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import alpm  # noqa: E402


def elf(*libraries, extra=b"", machine=183):
    """An ELF file with nothing but the names of the libraries it needs."""
    strings, tags = b"\0", b""
    for name in libraries:
        tags += struct.pack("<qQ", 1, len(strings))
        strings += name.encode() + b"\0"
    tags += struct.pack("<qQ", 0, 0)
    at_strings, at_tags = 64, 64 + len(strings)
    at_sections = at_tags + len(tags)
    header = b"\x7fELF\x02\x01\x01" + bytes(9)
    header += struct.pack("<HHIQQQIHHHHHH", 3, machine, 1, 0, 0, at_sections, 0, 64, 56, 0, 64, 3, 0)
    section = "<IIQQQQIIQQ"
    sections = bytes(64)
    sections += struct.pack(section, 0, 3, 0, 0, at_strings, len(strings), 0, 0, 1, 0)
    sections += struct.pack(section, 0, 6, 0, 0, at_tags, len(tags), 1, 0, 8, 16)
    return header + strings + tags + sections + extra


class Upgrade(unittest.TestCase):
    def setUp(self):
        self._dir = tempfile.TemporaryDirectory()
        self.addCleanup(self._dir.cleanup)
        self.dir = self._dir.name
        self.built = []

    def add(self, tar, name, data):
        info = tarfile.TarInfo(name)
        info.size = len(data)
        tar.addfile(info, io.BytesIO(data))

    def database(self, name, packages):
        """packages: {name: (version, {field: [values]})}, FILES among the fields"""
        for kind in ("db", "files"):
            with tarfile.open(os.path.join(self.dir, f"{name}.{kind}"), "w:gz") as tar:
                for pkg, (version, fields) in packages.items():
                    desc = {"NAME": [pkg], "VERSION": [version], **fields}
                    files = desc.pop("FILES", [])
                    text = "".join(f"%{k}%\n" + "\n".join(v) + "\n\n" for k, v in desc.items())
                    self.add(tar, f"{pkg}-{version}/desc", text.encode())
                    if kind == "files":
                        self.add(tar, f"{pkg}-{version}/files", ("%FILES%\n" + "\n".join(files) + "\n").encode())
        return f"{self.dir}/{name}.db:{self.dir}/{name}.files"

    def package(self, name, *programs, arch="aarch64"):
        path = os.path.join(self.dir, f"{name}-1-1-{arch}.pkg.tar.zst")
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode="w") as tar:
            self.add(tar, ".PKGINFO", f"pkgname = {name}\npkgver = 1-1\n".encode())
            for i, data in enumerate(programs):
                self.add(tar, f"usr/bin/{name}{i}", data)
        with open(path, "wb") as f:
            f.write(subprocess.run(["zstd", "-qc"], input=raw.getvalue(), capture_output=True, check=True).stdout)
        self.built.append(f"{self.dir}/pkgs/{name}|{name}|{path}")

    def check(self, old, new, ours=None, roots=()):
        listed = os.path.join(self.dir, "roots")
        with open(listed, "w", encoding="utf-8") as f:
            f.writelines(f"{r}  # why\n" for r in roots)
        out = os.path.join(self.dir, "again")
        r = subprocess.run([sys.executable, SCRIPT, "check", "--old", self.database("old", old),
                            "--new", self.database("new", new), "--ours", self.database("ours", ours or {}),
                            "--roots", listed, "--rerelease", out],
                           input="".join(f"{b}\n" for b in self.built), capture_output=True, text=True)
        self.assertEqual(r.stderr, "")
        with open(out, encoding="utf-8") as f:
            return r.returncode, r.stdout, [os.path.basename(line.strip()) for line in f]

    BOOST = staticmethod(lambda v: (f"1.{v}.0-1", {"FILES": ["usr/", "usr/lib/", f"usr/lib/libboost_url.so.1.{v}.0"]}))

    def test_only_what_links_the_moved_library_needs_a_release(self):
        self.package("cemu", elf("libc.so.6"), elf("libboost_url.so.1.93.0", "libc.so.6"))
        self.package("gamescope", elf("libc.so.6"))
        self.package("notes", elf("libboost_url.so.1.93.0"), arch="any")
        glibc = ("2.43-1", {"FILES": ["usr/lib/libc.so.6"]})
        rc, out, again = self.check({"boost-libs": self.BOOST(92), "glibc": glibc},
                                    {"boost-libs": self.BOOST(93), "glibc": glibc})
        self.assertEqual((rc, again), (0, ["cemu"]))
        self.assertIn("cemu: libboost_url.so.1.93.0", out)

    def test_nothing_moved(self):
        self.package("cemu", elf("libboost_url.so.1.92.0"))
        base = {"boost-libs": self.BOOST(92)}
        rc, out, again = self.check(base, base)
        self.assertEqual((rc, again), (0, []))
        self.assertIn("no new release numbers needed", out)

    def test_a_library_of_our_own_is_not_the_bases_move(self):
        self.package("cemu", elf("libwx_base.so.3.3"))
        self.package("wxwidgets", elf("libc.so.6"))
        rc, _, again = self.check({}, {"other": ("1-1", {"FILES": ["usr/lib/libwx_base.so.3.3"]})},
                                  {"wxwidgets": ("3.3-1", {"FILES": ["usr/lib/libwx_base.so.3.3"]}), "cemu": ("1-1", {})})
        self.assertEqual((rc, again), (0, []))

    def test_x86_files_do_not_count(self):
        self.package("fex-rootfs", elf("libboost_url.so.1.93.0", machine=62))
        _, _, again = self.check({"boost-libs": self.BOOST(92)}, {"boost-libs": self.BOOST(93)})
        self.assertEqual(again, [])

    def test_qt_private_interface(self):
        self.package("plasma-mobile", elf("libQt6Gui.so.6", extra=b"Qt_6_PRIVATE_API\0"))
        self.package("moonlight-qt", elf("libQt6Gui.so.6"))
        qt = lambda v: {"qt6-base": (v, {"FILES": ["usr/lib/libQt6Gui.so.6"]})}  # noqa: E731
        self.assertEqual(self.check(qt("6.12.1-2"), qt("6.12.2-1"))[2], [])
        self.assertEqual(self.check(qt("6.12.1-2"), qt("6.13.0-1"))[2], ["plasma-mobile"])

    def test_files_for_another_python(self):
        self.package("tool", arch="any")
        python = lambda v: {"python": (f"{v}.1-1", {"FILES": [f"usr/lib/python{v}/os.py"]})}  # noqa: E731
        ours = {"tool": ("1-1", {"FILES": ["usr/lib/python3.14/site-packages/tool.py"]})}
        self.assertEqual(self.check(python("3.14"), python("3.14"), ours)[2], [])
        self.assertEqual(self.check(python("3.14"), python("3.15"), ours)[2], ["tool"])

    GST = staticmethod(lambda v: (f"{v}-1", {}))
    OPENCV = ("5.0.0-9", {"DEPENDS": ["gstreamer=1.28.8"]})

    def test_a_dropped_package_with_a_pin_stops_the_update(self):
        rc, out, _ = self.check({"gstreamer": self.GST("1.28.8"), "opencv": self.OPENCV}, {"gstreamer": self.GST("1.28.9")},
                                roots=["opencv"])
        self.assertEqual(rc, 3)
        self.assertIn("opencv 5.0.0-9: needs gstreamer=1.28.8", out)
        self.assertIn("'opencv<=5.0.0-9'", out)

    def test_replaces_takes_it_out(self):
        self.package("steamling-base-lock", arch="any")
        lock = {"steamling-base-lock": ("1-1", {"REPLACES": ["opencv<5.0.0-10"]})}
        rc, _, _ = self.check({"gstreamer": self.GST("1.28.8"), "opencv": self.OPENCV}, {"gstreamer": self.GST("1.28.9")},
                              lock, roots=["opencv"])
        self.assertEqual(rc, 0)

    def test_a_build_tool_no_handheld_has_does_not_matter(self):
        rc, _, _ = self.check({"gstreamer": self.GST("1.28.8"), "opencv": self.OPENCV}, {"gstreamer": self.GST("1.28.9")},
                              roots=["gstreamer"])
        self.assertEqual(rc, 0)

    def test_a_dropped_package_nothing_minds_stays(self):
        old = {"gstreamer": self.GST("1.28.8"), "libavif": ("1.4-1", {"DEPENDS": ["gstreamer"], "FILES": ["usr/", "usr/lib/a"]})}
        rc, _, _ = self.check(old, {"gstreamer": ("1.28.9-1", {"FILES": ["usr/", "usr/lib/b"]})}, roots=["libavif", "gstreamer"])
        self.assertEqual(rc, 0)

    def test_renamed_with_the_same_files(self):
        rc, out, _ = self.check({"mbedtls": ("3.6-1", {"FILES": ["usr/lib/libmbedtls.so.21"]}), "obs": ("1-1", {"DEPENDS": ["mbedtls"]})},
                                {"mbedtls3": ("3.6-2", {"FILES": ["usr/lib/libmbedtls.so.21"]}), "obs": ("1-2", {"DEPENDS": ["mbedtls3"]})},
                                roots=["obs"])
        self.assertEqual(rc, 3)
        self.assertIn("mbedtls 3.6-1: owns files mbedtls3 now ships", out)

    def test_conflicts_without_replaces(self):
        rc, out, _ = self.check({"jack": ("1-1", {}), "sound": ("1-1", {"DEPENDS": ["jack"]})},
                                {"pipewire-jack": ("1-1", {"CONFLICTS": ["jack"]}), "sound": ("2-1", {"DEPENDS": ["pipewire-jack"]})},
                                roots=["sound"])
        self.assertEqual(rc, 3)
        self.assertIn("jack 1-1: conflicts with pipewire-jack 1-1", out)

    def test_an_older_version_is_only_mentioned(self):
        rc, out, _ = self.check({"curl": ("8.24-1", {})}, {"curl": ("8.23-2", {})}, roots=["curl"])
        self.assertEqual(rc, 0)
        self.assertIn("Older in the new base: curl 8.24-1 -> 8.23-2", out)

    def test_bump(self):
        text = "pkgname=a\npkgver=1\npkgrel={}\n_other=pkgrel=9\n"
        for was, now in (("4", "5"), ("9", "10"), ("4.1", "4.2"), ("6.21", "6.22")):
            d = os.path.join(self.dir, f"p{was}")
            os.makedirs(d)
            with open(os.path.join(d, "PKGBUILD"), "w", encoding="utf-8") as f:
                f.write(text.format(was))
            subprocess.run([sys.executable, SCRIPT, "bump", d], check=True, capture_output=True)
            with open(os.path.join(d, "PKGBUILD"), encoding="utf-8") as f:
                self.assertEqual(f.read(), text.format(now))


class Pacman(unittest.TestCase):
    def test_versions(self):
        for a, b, want in (("1.0-1", "1.0-2", -1), ("1.0", "1.0-2", 0), ("1:1.0-1", "2.0-1", 1), ("1.0rc1-1", "1.0-1", -1),
                           ("1.0.1-1", "1.0-1", 1), ("2.43+r22+g8362-2", "2.44+r95+ga19-1", -1), ("1.10", "1.9", 1),
                           ("6.8.4-1", "6.8.90", -1), ("1.0.a", "1.0", 1), ("1.0a", "1.0.1", -1)):
            self.assertEqual((alpm.vercmp(a, b), alpm.vercmp(b, a)), (want, -want), (a, b))

    def test_dependencies(self):
        p = alpm.Package("libplasma", "6.8.4-1", provides=["libPlasma.so=7-64", "plasma-framework"])
        for dep, want in (("libplasma", True), ("libplasma>=6.8", True), ("libplasma<6.8.90", True), ("libplasma>=6.9", False),
                          ("libPlasma.so=7-64", True), ("libPlasma.so=8-64", False), ("libPlasma.so", True),
                          ("plasma-framework", True), ("plasma-framework>=1", False), ("kwin", False)):
            self.assertEqual(p.matches(dep), want, dep)


if __name__ == "__main__":
    unittest.main()
