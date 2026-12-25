"""steamling-decky-sync: the Decky Loader that runs on the installed Steam UI goes in (3.x on the
webpack UI, 4.x on the Vite UI), and a newer one Decky updated itself to is kept."""
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-decky/steamling-decky-sync"
AARCH64 = b"\x7fELF" + bytes(14) + b"\xb7\x00"
X86_64 = b"\x7fELF" + bytes(14) + b"\x3e\x00"
VITE_INDEX = '<html><script type="module" crossorigin src="./assets/index.js"></script></html>'
WEBPACK_INDEX = '<html><script src="./library.js"></script></html>'
WEBPACK_LIBRARY = '(self.webpackChunksteamui = self.webpackChunksteamui || []).push([[1], {}]);'


@needs_userns
class DeckySync(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        sb.bind("home", "/home")
        for c in ("systemctl", "chown"):
            sb.stub(c)
        etc = sb.fake_etc()
        for name, line in (("passwd", "deck:x:1000:1000::/home/deck:/bin/bash\n"), ("group", "deck:x:1000:\n")):
            (etc / name).write_text(line)
        for ui, tag in (("webpack", "v3.3.1"), ("vite", "v4.0.0")):
            self.loader(f"bundled/{ui}", tag)
        sb.write("plugins/SteamlingControl/plugin.json", "{}")
        self.services = sb.path("home/deck/homebrew/services", folder=True)
        self.rewrite = {"bundled=/usr/share/decky-loader": f"bundled={sb.at('bundled')}",
                        "src=/usr/share/decky-plugins": f"src={sb.at('plugins')}",
                        "foreign_unit=/etc/systemd/system/plugin_loader.service":
                            f"foreign_unit={sb.at('etc/plugin_loader.service')}"}

    def loader(self, rel, tag, elf=AARCH64):
        p = self.sb.path(f"{rel}/PluginLoader")
        p.write_bytes(elf + tag.encode())
        p.chmod(0o755)
        self.sb.write(f"{rel}/.loader.version", tag + "\n")

    def steam_ui(self, ui):
        if ui == "vite":
            self.sb.write("home/deck/.local/share/Steam/steamui/index.html", VITE_INDEX)
            self.sb.write("home/deck/.local/share/Steam/steamui/library.js", "export const x = 1;")
        elif ui == "webpack":
            self.sb.write("home/deck/.local/share/Steam/steamui/index.html", WEBPACK_INDEX)
            self.sb.write("home/deck/.local/share/Steam/steamui/library.js", WEBPACK_LIBRARY)
        elif ui == "vite, no library.js":
            self.sb.write("home/deck/.local/share/Steam/steamui/index.html", VITE_INDEX)
        elif ui == "vite, old library.js":
            self.sb.write("home/deck/.local/share/Steam/steamui/index.html", VITE_INDEX)
            self.sb.write("home/deck/.local/share/Steam/steamui/library.js", WEBPACK_LIBRARY)
        elif ui == "mid-update":
            self.sb.write("home/deck/.local/share/Steam/steamui/index.html", WEBPACK_INDEX)

    def run_sync(self, *args):
        out = self.sb.run(SCRIPT, *args, rewrite=self.rewrite, env={"STEAMLING_DECKY_SETTLE": "0"})
        self.assertEqual(out.returncode, 0, out.stderr)
        return out

    def installed(self):
        return (self.services / ".loader.version").read_text().strip()

    def test_fresh_install_on_each_ui(self):
        self.steam_ui("webpack")
        self.run_sync()
        self.assertEqual(self.installed(), "v3.3.1")
        self.assertTrue((self.sb.dir / "home/deck/homebrew/plugins/SteamlingControl/plugin.json").is_file())

    def test_a_plugin_is_put_back_as_shipped_only_when_it_differs(self):
        self.run_sync()
        plugin = self.sb.dir / "home/deck/homebrew/plugins/SteamlingControl"
        self.sb.write("home/deck/homebrew/plugins/Mine/plugin.json", "{}")
        (plugin / "__pycache__").mkdir()
        before = (plugin / "plugin.json").stat().st_ino
        self.run_sync()
        self.assertEqual((plugin / "plugin.json").stat().st_ino, before)
        for change in (lambda: (plugin / "plugin.json").write_text("changed"), lambda: (plugin / "old.py").touch(),
                       lambda: self.sb.write("plugins/SteamlingControl/dist/index.js", "new")):
            change()
            self.run_sync()
            shipped, there = ({str(p.relative_to(d)): p.is_file() and p.read_text() for p in d.rglob("*")}
                              for d in (self.sb.dir / "plugins/SteamlingControl", plugin))
            self.assertEqual(shipped, there)
        self.assertTrue((plugin.parent / "Mine/plugin.json").is_file())

    def test_only_what_is_not_the_users_changes_hands(self):
        self.run_sync()
        # in the namespace everything is root's
        given = " ".join(self.sb.calls("chown"))
        self.assertIn("homebrew/plugins/SteamlingControl/plugin.json", given)
        self.assertIn("homebrew/services/PluginLoader", given)
        for name in ("passwd", "group"):
            etc = self.sb.dir / "etc" / name
            etc.write_text(etc.read_text().replace("root:x:0:", "nobody:x:9:").replace(":1000", ":0"))
        self.sb.log.write_text("")
        self.run_sync()
        self.assertEqual(self.sb.calls("chown"), [])

    def test_fresh_install_on_vite(self):
        self.steam_ui("vite")
        self.run_sync()
        self.assertEqual(self.installed(), "v4.0.0")

    def test_a_ui_not_known_yet_gets_the_webpack_loader(self):
        self.run_sync()
        self.assertEqual(self.installed(), "v3.3.1")

    def test_decky_4_on_the_webpack_ui_goes_back_to_3(self):
        # Decky's own updater offers 4.x on a webpack Steam, where it can't draw anything.
        self.steam_ui("webpack")
        self.loader("home/deck/homebrew/services", "v4.0.0")
        self.run_sync()
        self.assertEqual(self.installed(), "v3.3.1")

    def test_decky_3_on_the_vite_ui_moves_to_4(self):
        self.steam_ui("vite")
        self.loader("home/deck/homebrew/services", "v3.3.1")
        self.run_sync()
        self.assertEqual(self.installed(), "v4.0.0")

    def test_the_vite_ui_is_known_without_library_js(self):
        self.steam_ui("vite, no library.js")
        self.loader("home/deck/homebrew/services", "v3.3.1")
        self.run_sync()
        self.assertEqual(self.installed(), "v4.0.0")

    def test_the_vite_ui_is_known_next_to_an_old_library_js(self):
        self.steam_ui("vite, old library.js")
        self.loader("home/deck/homebrew/services", "v3.3.1")
        self.run_sync("--check")
        self.assertEqual(self.installed(), "v4.0.0")

    def test_a_newer_loader_decky_updated_to_is_kept(self):
        self.steam_ui("vite")
        self.loader("home/deck/homebrew/services", "v4.0.2")
        self.run_sync()
        self.assertEqual(self.installed(), "v4.0.2")

    def test_an_older_loader_on_the_right_ui_is_replaced(self):
        self.steam_ui("webpack")
        self.loader("home/deck/homebrew/services", "v3.2.0")
        self.run_sync()
        self.assertEqual(self.installed(), "v3.3.1")

    def test_an_x86_build_is_replaced_by_the_native_one(self):
        self.steam_ui("webpack")
        self.loader("home/deck/homebrew/services", "v3.3.1", elf=X86_64)
        self.run_sync()
        self.assertEqual((self.services / "PluginLoader").read_bytes()[18:20], b"\xb7\x00")

    def test_a_ui_mid_update_keeps_what_is_there(self):
        self.steam_ui("mid-update")
        self.loader("home/deck/homebrew/services", "v4.0.0")
        self.run_sync()
        self.assertEqual(self.installed(), "v4.0.0")

    def test_check_swaps_and_restarts_only_when_needed(self):
        self.steam_ui("webpack")
        self.loader("home/deck/homebrew/services", "v3.3.1")
        self.run_sync("--check")
        self.assertEqual(self.sb.calls("systemctl"), [])
        self.steam_ui("vite")
        self.run_sync("--check")
        self.assertEqual(self.installed(), "v4.0.0")
        self.assertEqual(self.sb.calls("systemctl"), ["systemctl stop steamling-decky-loader.service",
                                                      "systemctl start steamling-decky-loader.service"])


if __name__ == "__main__":
    unittest.main()
