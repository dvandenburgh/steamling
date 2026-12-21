"""steamling-game-launch: FEX settings Proton would have written itself (Steam's per-game values,
Proton's per-game overrides), and where Steam's per-game caches go for a game on another drive."""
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
        profiles = {
            "default": {"config": {"TSOEnabled": "1", "Multiblock": "1"}, "steam": "TSOEnabled:1,Multiblock:1"},
            "fast": {"config": {"TSOEnabled": "0", "Multiblock": "1"}, "steam": "TSOEnabled:0,Multiblock:1"},
        }
        with self.env(XDG_CACHE_HOME=str(self.root / "cache"), **env):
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

    def test_protons_own_tuning_is_left_alone(self):
        # Only the profile's keys go in: Proton's MaxInst and the system FEX's RootFS stay out.
        config = self.run_apply("default")
        self.assertEqual(config["Config"], {"TSOEnabled": "1", "Multiblock": "1"})

    def test_fex_logs_into_a_proton_log(self):
        self.assertEqual(self.run_apply("default", PROTON_LOG="1")["Config"]["SilentLog"], "0")
        self.assertNotIn("SilentLog", self.run_apply("default", PROTON_LOG="0")["Config"])


class SteamCaches(Base):
    def run_relocate(self, other_drive, game_id="613830", **env):
        home = self.root / "home"
        home.mkdir(exist_ok=True)
        shader = f"{self.root}/sdcard/steamapps/shadercache/{game_id}"
        values = {"STEAM_COMPAT_SHADER_PATH": shader,
                  "MESA_SHADER_CACHE_DIR": shader,
                  "DXVK_STATE_CACHE_PATH": f"{shader}/DXVK_state_cache",
                  "STEAM_COMPAT_DATA_PATH": f"{self.root}/sdcard/steamapps/compatdata/{game_id}"}
        values.update(env)
        with self.env(**values), \
                mock.patch.object(Path, "home", return_value=home), \
                mock.patch.object(self.launch, "same_drive", return_value=not other_drive):
            self.launch.relocate_steam_caches(game_id)
            return dict(os.environ), home

    def test_a_game_on_another_drive_caches_on_internal_storage(self):
        env, home = self.run_relocate(True)
        cache = f"{home}/.cache/steamling-steam-cache/613830"
        self.assertEqual(env["STEAM_COMPAT_SHADER_PATH"], cache)
        self.assertEqual(env["MESA_SHADER_CACHE_DIR"], cache)
        self.assertEqual(env["DXVK_STATE_CACHE_PATH"], f"{cache}/DXVK_state_cache")
        self.assertTrue(Path(cache).is_dir())
        # The prefix, with the game's saves, stays on the card.
        self.assertEqual(env["STEAM_COMPAT_DATA_PATH"], f"{self.root}/sdcard/steamapps/compatdata/613830")

    def test_a_game_on_internal_storage_keeps_steams_folder(self):
        env, _ = self.run_relocate(False)
        self.assertEqual(env["STEAM_COMPAT_SHADER_PATH"], f"{self.root}/sdcard/steamapps/shadercache/613830")

    def test_a_similar_path_is_not_rewritten(self):
        other = f"{self.root}/sdcard/steamapps/shadercache/6138300"
        env, _ = self.run_relocate(True, OTHER_CACHE=other)
        self.assertEqual(env["OTHER_CACHE"], other)

    def test_the_fex_cache_an_earlier_build_kept_moves_in(self):
        old = self.root / "home/.cache/steamling-fex-cache/613830/DiskCache/abc"
        old.mkdir(parents=True)
        (old / "RWCacheDB.foz").write_text("x")
        _, home = self.run_relocate(True)
        moved = home / ".cache/steamling-steam-cache/613830/fex-emu/DiskCache/abc/RWCacheDB.foz"
        self.assertEqual(moved.read_text(), "x")

    def test_caches_of_games_not_run_for_a_while_go(self):
        base = self.root / "home/.cache/steamling-steam-cache"
        old, recent = base / "100", base / "200"
        stale_fex = self.root / "home/.cache/steamling-fex-cache/300"
        for d in (old, recent, stale_fex):
            (d / "x").mkdir(parents=True)
        long_ago = time.time() - 90 * 86400
        for d in (old, stale_fex):
            os.utime(d, (long_ago, long_ago))
        self.run_relocate(True)
        self.assertFalse(old.exists())
        self.assertFalse(stale_fex.exists())
        self.assertTrue(recent.exists())

    def test_the_drive_check_follows_the_nearest_existing_folder(self):
        here = self.root / "a"
        here.mkdir()
        self.assertTrue(self.launch.same_drive(here / "not/yet/made", self.root))


if __name__ == "__main__":
    unittest.main()
