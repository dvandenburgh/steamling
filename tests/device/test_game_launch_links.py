"""steamling-game-launch: prefix links into another Proton's Wine go before launch, everything
else in the prefix stays, and the prefix is only walked when the Proton changed."""
import importlib.machinery
import importlib.util
import os
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "packages/shared/steamling-steam/steamling-game-launch"


def load():
    loader = importlib.machinery.SourceFileLoader("steamling_game_launch", str(SCRIPT))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class ForeignBuiltinLinks(unittest.TestCase):
    def setUp(self):
        self.launch = load()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = self.root = Path(tmp.name)
        self.current, self.other = root / "current", root / "other"
        for tool in (self.current, self.other):
            (tool / "files/lib/wine/aarch64-windows").mkdir(parents=True)
            (tool / "files/share/default_pfx_arm64/drive_c/windows/system32").mkdir(parents=True)
            (tool / "proton").write_text("")
        (self.current / "files/share/default_pfx_arm64/drive_c/windows/system32/kernel32.dll").write_text("")
        self.compat = root / "compatdata"
        self.sys32 = self.compat / "pfx/drive_c/windows/system32"
        (self.sys32 / "drivers").mkdir(parents=True)
        os.symlink(self.current, root / "current-link")
        self.foreign = {
            # only another Proton ships these: they go, even when that Proton is gone
            "wpcap.dll": f"{self.other}/files/lib/wine/aarch64-windows/wpcap.dll",
            "drivers/wdfldr.sys": f"{root}/removed/files/lib/wine/aarch64-windows/wdfldr.sys",
            "umu.exe": f"{root}/old/files/lib64/wine/umu.exe",
        }
        self.kept = {
            # the running Proton's own link, also through a symlinked path
            "winepulse.drv": f"{root}/current-link/files/lib/wine/aarch64-windows/winepulse.drv",
            "icuuc68.dll": f"{self.current}/files/lib/wine/icu/aarch64-windows/icuuc68.dll",
            # in the running Proton's template, so Proton relinks it itself
            "kernel32.dll": f"{self.other}/files/lib/wine/aarch64-windows/kernel32.dll",
            # not a Wine builtin
            "game.dll": "/opt/somewhere/game.dll",
        }
        for rel, target in {**self.foreign, **self.kept}.items():
            os.symlink(target, self.sys32 / rel)
        (self.sys32 / "native.dll").write_text("")

    def run_it(self, tool):
        with mock.patch.dict(os.environ, {"STEAM_COMPAT_DATA_PATH": str(self.compat)}):
            self.launch.drop_foreign_builtin_links(tool)

    def present(self, rel):
        return os.path.lexists(self.sys32 / rel)

    def test_links_into_another_wine_go(self):
        self.run_it(self.current)
        self.assertFalse(any(self.present(rel) for rel in self.foreign))
        self.assertTrue(all(self.present(rel) for rel in [*self.kept, "native.dll"]))

    def test_the_same_proton_again_skips_the_walk(self):
        self.run_it(self.current)
        os.symlink(f"{self.root}/third/files/lib/wine/aarch64-windows/x.dll", self.sys32 / "late.dll")
        self.run_it(self.current)
        self.assertTrue(self.present("late.dll"))

    def test_another_proton_walks_again(self):
        self.run_it(self.current)
        os.symlink(f"{self.root}/third/files/lib/wine/aarch64-windows/x.dll", self.sys32 / "late.dll")
        self.run_it(self.other)
        self.assertFalse(self.present("late.dll"))

    def test_a_prefix_not_made_yet_only_records_the_proton(self):
        shutil.rmtree(self.compat / "pfx")
        self.run_it(self.current)
        self.assertEqual((self.compat / ".steamling-last-proton").read_text().strip(),
                         os.path.realpath(self.current))

    def test_no_proton_leaves_the_prefix_alone(self):
        self.run_it(None)
        self.assertTrue(self.present("wpcap.dll"))

    def test_a_proton_without_its_template_leaves_the_prefix_alone(self):
        shutil.rmtree(self.current / "files/share/default_pfx_arm64")
        self.run_it(self.current)
        self.assertTrue(self.present("wpcap.dll"))


if __name__ == "__main__":
    unittest.main()
