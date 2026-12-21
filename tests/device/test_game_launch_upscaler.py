"""steamling-game-launch: NeuralScale's Automatic setting, which turns the upscaler on by itself in
a game that ships DLSS, and the look through the game's folder that decides it."""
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


def load():
    loader = importlib.machinery.SourceFileLoader("steamling_game_launch_upscaler", str(SCRIPT))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class Base(unittest.TestCase):
    def setUp(self):
        self.launch = load()
        self.launch.log = lambda msg: None
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        steamapps = self.root / "library/steamapps"
        self.game = steamapps / "common/Some Game"
        (self.game / "Engine/Binaries/ThirdParty/NVIDIA/NGX/Win64").mkdir(parents=True)
        (self.game / "Game.exe").write_text("")
        self.manifest = steamapps / "appmanifest_1091500.acf"
        self.manifest.write_text('"AppState"\n{\n\t"appid"\t\t"1091500"\n\t"buildid"\t\t"100"\n}\n')
        self.cache = self.root / "cache"
        # an ARM Proton with NeuralScale installed
        self.tool = self.root / "Proton 11.0 (ARM64)"
        (self.tool / "files/lib/wine/aarch64-windows").mkdir(parents=True)
        data = self.root / "neuralscale"
        (data / "dll").mkdir(parents=True)
        (data / "VERSION").write_text("20261207-1\n")
        layer = self.root / "layer.json"
        layer.write_text("{}")
        for name, value in (("NS_DATA", data), ("NS_LAYER_ARM", layer)):
            patcher = mock.patch.object(self.launch, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(self.launch, "ns_cache_dir", return_value=self.cache)
        patcher.start()
        self.addCleanup(patcher.stop)

    def ship_dlss(self, name="nvngx_dlss.dll"):
        (self.game / "Engine/Binaries/ThirdParty/NVIDIA/NGX/Win64" / name).write_text("")

    def env(self, **values):
        clean = {k: v for k, v in os.environ.items()
                 if not k.startswith(("STEAM_COMPAT_", "WINLATOR_", "NEURALSCALE", "VK_INSTANCE_LAYERS",
                                      "NVIDIA_WINE", "PROTON_", "DXVK_", "WINE_HIDE"))}
        clean["STEAM_COMPAT_INSTALL_PATH"] = str(self.game)
        clean.update(values)
        return mock.patch.dict(os.environ, clean, clear=True)


class FindDlss(Base):
    def test_found_deep_in_the_folder_whatever_its_case(self):
        self.ship_dlss("NVNGX_DLSS.DLL")
        self.assertIs(self.launch.ns_find_dlss(self.game, time.monotonic() + 5), True)

    def test_frame_generation_alone_is_not_dlss(self):
        self.ship_dlss("nvngx_dlssg.dll")
        self.assertIs(self.launch.ns_find_dlss(self.game, time.monotonic() + 5), False)

    def test_out_of_time_is_no_answer(self):
        for i in range(600):
            (self.game / f"file{i}.pak").write_text("")
        self.assertIsNone(self.launch.ns_find_dlss(self.game, time.monotonic() - 1))


class ShipsDlss(Base):
    def test_the_answer_is_kept_for_the_build(self):
        self.ship_dlss()
        with self.env():
            self.assertIs(self.launch.ns_ships_dlss("1091500", self.cache), True)
            with mock.patch.object(self.launch, "ns_find_dlss", side_effect=AssertionError("looked again")):
                self.assertIs(self.launch.ns_ships_dlss("1091500", self.cache), True)
        saved = json.loads((self.cache / "dlss.json").read_text())
        self.assertEqual(saved["1091500"], {"path": str(self.game), "build": "100", "dlss": True})

    def test_an_update_looks_again(self):
        with self.env():
            self.assertIs(self.launch.ns_ships_dlss("1091500", self.cache), False)
            self.ship_dlss()
            self.assertIs(self.launch.ns_ships_dlss("1091500", self.cache), False)
            self.manifest.write_text(self.manifest.read_text().replace('"100"', '"101"'))
            self.assertIs(self.launch.ns_ships_dlss("1091500", self.cache), True)

    def test_a_game_steam_did_not_install_is_not_looked_through(self):
        self.manifest.unlink()
        self.ship_dlss()
        with self.env():
            self.assertIsNone(self.launch.ns_ships_dlss("1091500", self.cache))
        with self.env(STEAM_COMPAT_INSTALL_PATH=""):
            self.assertIsNone(self.launch.ns_ships_dlss("1091500", self.cache))

    def test_a_slow_folder_is_tried_a_few_times_then_left(self):
        with self.env(), mock.patch.object(self.launch, "ns_find_dlss", return_value=None) as find:
            for _ in range(5):
                self.assertIsNone(self.launch.ns_ships_dlss("1091500", self.cache))
        self.assertEqual(find.call_count, self.launch.NS_DLSS_TRIES)


class Automatic(Base):
    def run_launch(self, settings, **env):
        with self.env(**env):
            self.launch.apply_upscaler(settings, "1091500", self.tool)
            return dict(os.environ)

    def test_on_by_itself_in_a_game_with_dlss(self):
        self.ship_dlss()
        env = self.run_launch({"upscalerAuto": "fsr4_1_lite_gpu"})
        self.assertEqual(env.get("WINLATOR_FSR4_BACKEND"), "fsr4_1_lite_gpu")
        self.assertIn("VK_LAYER_WINLATOR_fsr4_npu", env.get("VK_INSTANCE_LAYERS", ""))
        ctrl = (self.cache / "ctrl/1091500.txt").read_text()
        self.assertIn("backend=fsr4_1_lite_gpu", ctrl)

    def test_not_in_a_game_without_dlss(self):
        env = self.run_launch({"upscalerAuto": "fsr4_1_lite_gpu"})
        self.assertNotIn("WINLATOR_FSR4_BACKEND", env)
        self.assertNotIn("VK_INSTANCE_LAYERS", env)

    def test_the_games_own_pick_wins_off_included(self):
        self.ship_dlss()
        self.assertNotIn("WINLATOR_FSR4_BACKEND", self.run_launch({"upscalerAuto": "fsr3", "upscaler": ""}))
        env = self.run_launch({"upscalerAuto": "fsr3", "upscaler": "sgsr2"})
        self.assertEqual(env.get("WINLATOR_FSR4_BACKEND"), "sgsr2")

    def test_launch_options_win(self):
        self.ship_dlss()
        self.assertNotIn("WINLATOR_FSR4_BACKEND", self.run_launch({"upscalerAuto": "fsr3"}, NEURALSCALE="off"))

    def test_only_the_gpu_upscalers_and_only_with_proton(self):
        self.ship_dlss()
        self.assertNotIn("WINLATOR_FSR4_BACKEND", self.run_launch({"upscalerAuto": "fsr4_1_lite_npu"}))
        with self.env():
            self.launch.apply_upscaler({"upscalerAuto": "fsr3"}, "1091500", None)
            self.assertNotIn("WINLATOR_FSR4_BACKEND", os.environ)
        self.assertFalse((self.cache / "dlss.json").exists())


if __name__ == "__main__":
    unittest.main()
