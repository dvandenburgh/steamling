"""steamling-game-launch: FEX settings Proton would have written itself (Steam's per-game values,
Proton's per-game overrides), and where FEX keeps its code cache for a game on another drive."""
import importlib.machinery
import importlib.util
import json
import os
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "packages/shared/steamling-steam/steamling-game-launch"
PROTON_SCRIPT = '''#!/usr/bin/env python3
import os
fex_application_profiles = {
    "292030" : { # The Witcher 3: Wild Hunt
        "setup*": {
            "X87ReducedPrecision": "0"
        }
    }
}
def main():
    pass
'''


def load():
    loader = importlib.machinery.SourceFileLoader("steamling_game_launch_fex", str(SCRIPT))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class Base(unittest.TestCase):
    def setUp(self):
        self.launch = load()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        # an ARM Proton: is_arm() looks for aarch64-windows builtins
        self.tool = self.root / "Proton 11.0 (ARM64)"
        (self.tool / "files/lib/wine/aarch64-windows").mkdir(parents=True)
        (self.tool / "proton").write_text(PROTON_SCRIPT)

    def env(self, **values):
        clean = {k: v for k, v in os.environ.items()
                 if not k.startswith(("STEAM_FEX_", "STEAM_COMPAT_", "FEX_", "SteamGameId"))}
        clean.update(values)
        return mock.patch.dict(os.environ, clean, clear=True)


class SteamValues(Base):
    def test_appinfo_values_count(self):
        with self.env(STEAM_FEX_TSOENABLED="0", STEAM_FEX_MULTIBLOCK="1"):
            self.assertEqual(self.launch.steam_fex_values(), {"TSOEnabled": "0", "Multiblock": "1"})

    def test_a_pick_in_steam_wins_over_appinfo(self):
        with self.env(STEAM_FEX_TSOENABLED="1", STEAM_COMPAT_FEX_CONFIG="TSOEnabled:0,Multiblock:1"):
            self.assertEqual(self.launch.steam_fex_values(), {"TSOEnabled": "0", "Multiblock": "1"})

    def test_nothing_from_steam_changes_nothing(self):
        with self.env(STEAM_COMPAT_FEX_CONFIG=""):
            self.assertEqual(self.launch.steam_fex_values(), {})


class ProtonOverrides(Base):
    def test_the_games_entry_is_read_from_the_running_proton(self):
        self.assertEqual(self.launch.proton_fex_overrides(self.tool, "292030"),
                         {"setup*": {"X87ReducedPrecision": "0"}})

    def test_other_games_and_odd_scripts_get_nothing(self):
        self.assertEqual(self.launch.proton_fex_overrides(self.tool, "613830"), {})
        (self.tool / "proton").write_text("this is not python (")
        self.assertEqual(self.launch.proton_fex_overrides(self.tool, "292030"), {})
        self.assertEqual(self.launch.proton_fex_overrides(None, "292030"), {})


class WrittenConfig(Base):
    def run_apply(self, profile_id, **env):
        base = self.root / "Config.json"
        base.write_text(json.dumps({"Config": {"RootFS": "x"}}))
        profiles = {
            "default": {"config": {"TSOEnabled": "1", "Multiblock": "1"}, "steam": "TSOEnabled:1,Multiblock:1"},
            "fast": {"config": {"TSOEnabled": "0", "Multiblock": "1"}, "steam": "TSOEnabled:0,Multiblock:1"},
        }
        with self.env(XDG_CACHE_HOME=str(self.root / "cache"), **env), \
                mock.patch.object(self.launch, "BASE_FEX_CONFIG", base):
            self.launch.apply_fex({"fexProfile": profile_id}, "292030", profiles, self.tool)
            return json.loads(Path(os.environ["FEX_APP_CONFIG"]).read_text())

    def test_default_takes_steams_values_and_protons_overrides(self):
        config = self.run_apply("default", STEAM_FEX_TSOENABLED="0", SteamGameId="292030")
        self.assertEqual(config["Config"]["TSOEnabled"], "0")
        self.assertEqual(config["AppOverrides"], {"setup*": {"X87ReducedPrecision": "0"}})

    def test_a_governor_pick_wins_over_steam(self):
        config = self.run_apply("fast", STEAM_FEX_TSOENABLED="1", SteamGameId="292030")
        self.assertEqual(config["Config"]["TSOEnabled"], "0")
        self.assertIn("AppOverrides", config)


class DiskCache(Base):
    def run_place(self, other_drive, game_id="613830", **env):
        home = self.root / "home"
        home.mkdir(exist_ok=True)
        shader = self.root / "sdcard/steamapps/shadercache" / game_id
        with self.env(STEAM_COMPAT_SHADER_PATH=str(shader), **env), \
                mock.patch.object(Path, "home", return_value=home), \
                mock.patch.object(self.launch, "same_drive", return_value=not other_drive):
            self.launch.place_fex_disk_cache(game_id, self.tool)
            return os.environ.get("FEX_APP_CACHE_LOCATION"), home

    def test_a_game_on_another_drive_caches_on_internal_storage(self):
        where, home = self.run_place(True)
        self.assertEqual(where, f"{home}/.cache/steamling-fex-cache/613830/")
        self.assertTrue(Path(where).is_dir())

    def test_a_game_on_internal_storage_keeps_steams_folder(self):
        where, _ = self.run_place(False)
        self.assertIsNone(where)

    def test_a_location_already_set_is_kept(self):
        where, _ = self.run_place(True, FEX_APP_CACHE_LOCATION="/somewhere/")
        self.assertEqual(where, "/somewhere/")

    def test_caches_of_games_not_run_for_a_while_go(self):
        base = self.root / "home/.cache/steamling-fex-cache"
        old, recent = base / "100", base / "200"
        for d in (old, recent):
            (d / "DiskCache").mkdir(parents=True)
        long_ago = time.time() - 90 * 86400
        os.utime(old, (long_ago, long_ago))
        self.run_place(True)
        self.assertFalse(old.exists())
        self.assertTrue(recent.exists())

    def test_the_drive_check_follows_the_nearest_existing_folder(self):
        here = self.root / "a"
        here.mkdir()
        self.assertTrue(self.launch.same_drive(here / "not/yet/made", self.root))


if __name__ == "__main__":
    unittest.main()
