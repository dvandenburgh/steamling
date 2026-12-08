import json
import unittest
from pathlib import Path

from tests.helpers import TempDirCase
from steamling_control import paddles


def targets(profile, source):
    return [m["target_events"] for m in profile["mapping"] if m["source_event"] == {"gamepad": {"button": source}}]


class ProfileTest(unittest.TestCase):
    def test_no_remap_is_the_stock_profile(self):
        profile = paddles.build_profile("", "")
        self.assertEqual(profile["mapping"], paddles.STOCK_MAPPINGS)

    def test_left_paddle_to_a(self):
        profile = paddles.build_profile("South", "")
        self.assertEqual(targets(profile, "LeftPaddle1"), [[{"gamepad": {"button": "South"}}]])
        # the LeftTop alias follows the remap instead of the stock LeftTop -> LeftPaddle1
        self.assertEqual(targets(profile, "LeftTop"), [[{"gamepad": {"button": "South"}}]])
        self.assertEqual(targets(profile, "RightTop"), [[{"gamepad": {"button": "RightPaddle1"}}]])
        self.assertEqual(targets(profile, "RightPaddle1"), [])

    def test_profile_is_plain_json_inputplumber_can_read(self):
        text = json.dumps(paddles.build_profile("LeftStick", "RightStick"))
        self.assertIn('"kind": "DeviceProfile"', text)


class FaceSwapTest(unittest.TestCase):
    def test_swap_mirrors_both_pairs(self):
        profile = paddles.build_profile("", "", swap_face=True)
        for source, target in (("South", "East"), ("East", "South"), ("North", "West"), ("West", "North")):
            self.assertEqual(targets(profile, source), [[{"gamepad": {"button": target}}]])
        # everything stock is still there
        for mapping in paddles.STOCK_MAPPINGS:
            self.assertIn(mapping, profile["mapping"])

    def test_swap_keeps_paddle_targets_positional(self):
        profile = paddles.build_profile("South", "", swap_face=True)
        self.assertEqual(targets(profile, "LeftPaddle1"), [[{"gamepad": {"button": "South"}}]])
        self.assertEqual(paddles.load_from(profile), {"left": "South", "right": ""})

    def test_no_swap_without_the_flag(self):
        self.assertEqual(targets(paddles.build_profile("", ""), "South"), [])


class SyncCase(TempDirCase):
    LETTERS = ""
    DEFAULTS = {"left": "", "right": ""}

    def setUp(self):
        super().setUp()
        self.saved = {k: getattr(paddles, k) for k in ("PROFILE", "MENU_PROFILE", "MENU_ACTIVE", "SHORTCUT_PROFILE",
                                                      "SHORTCUT_ACTIVE", "_pads", "_load_profile", "pad_letters",
                                                      "paddle_defaults")}
        paddles.PROFILE = self.tmp / "profile.json"
        paddles.MENU_PROFILE = self.tmp / "menu.json"
        paddles.MENU_ACTIVE = self.tmp / "run" / "menu"
        paddles.SHORTCUT_PROFILE = self.tmp / "shortcut.json"
        paddles.SHORTCUT_ACTIVE = self.tmp / "run" / "shortcut"
        self.loaded = []
        paddles._pads = lambda: ["/pad0"]
        paddles._load_profile = lambda pad, path: self.loaded.append(path) or True
        paddles.pad_letters = lambda paths=None: self.LETTERS
        paddles.paddle_defaults = lambda paths=None: dict(self.DEFAULTS)

    def tearDown(self):
        for key, value in self.saved.items():
            setattr(paddles, key, value)
        super().tearDown()


class FaceSyncTest(SyncCase):
    def test_menu_then_game_then_menu(self):
        paddles.set_face_unified(True)
        self.assertEqual(self.loaded[-1], str(paddles.MENU_PROFILE))
        self.assertTrue(paddles.MENU_ACTIVE.exists())
        paddles.sync_layout("12345")
        self.assertEqual(self.loaded[-1], str(paddles.PROFILE))
        self.assertFalse(paddles.MENU_ACTIVE.exists())
        paddles.sync_layout(None)
        self.assertEqual(self.loaded[-1], str(paddles.MENU_PROFILE))

    def test_nothing_to_do_when_off(self):
        paddles.sync_layout(None)
        paddles.sync_layout("12345")
        paddles.sync_layout(str(0x80000001))
        self.assertEqual(self.loaded, [])

    def test_turning_off_goes_back_to_the_paddle_profile(self):
        paddles.set_paddles("East", "")
        paddles.set_face_unified(True)
        paddles.set_face_unified(False)
        self.assertEqual(self.loaded[-1], str(paddles.PROFILE))
        self.assertFalse(paddles.MENU_PROFILE.exists())
        self.assertFalse(paddles.MENU_ACTIVE.exists())

    def test_paddle_change_in_the_menu_keeps_the_swap(self):
        paddles.set_face_unified(True)
        paddles.set_paddles("North", "")
        self.assertEqual(self.loaded[-1], str(paddles.MENU_PROFILE))
        menu = json.loads(paddles.MENU_PROFILE.read_text())
        self.assertEqual(targets(menu, "South"), [[{"gamepad": {"button": "East"}}]])
        self.assertEqual(targets(menu, "LeftPaddle1"), [[{"gamepad": {"button": "North"}}]])


class MeaningTest(SyncCase):
    LETTERS = "nintendo"
    SHORTCUT = str(0x80000001)

    def test_steam_buttons_in_steam(self):
        paddles.set_paddles("Back", "Confirm")
        main = json.loads(paddles.PROFILE.read_text())
        self.assertEqual(targets(main, "RightPaddle1"), [[{"gamepad": {"button": "South"}}]])
        self.assertEqual(targets(main, "LeftPaddle1"), [[{"gamepad": {"button": "East"}}]])
        self.assertEqual(paddles.load(), {"left": "Back", "right": "Confirm"})

    def test_same_buttons_in_a_shortcut(self):
        # Emulators follow the print, but the paddles stay on Steam's A and B there too, so a
        # paddle never changes sides when a game starts.
        paddles.set_paddles("Back", "Confirm")
        self.assertFalse(paddles.SHORTCUT_PROFILE.exists())
        before = len(self.loaded)
        paddles.sync_layout(self.SHORTCUT)
        paddles.sync_layout("12345")
        self.assertEqual(len(self.loaded), before)
        self.assertFalse(paddles.SHORTCUT_ACTIVE.exists())

    def test_an_old_shortcut_profile_goes(self):
        paddles.set_paddles("Back", "Confirm")
        paddles.SHORTCUT_PROFILE.write_text("{}")
        paddles.SHORTCUT_ACTIVE.parent.mkdir(parents=True, exist_ok=True)
        paddles.SHORTCUT_ACTIVE.touch()
        paddles.sync_layout(self.SHORTCUT)
        self.assertFalse(paddles.SHORTCUT_PROFILE.exists())
        self.assertFalse(paddles.SHORTCUT_ACTIVE.exists())
        self.assertEqual(self.loaded[-1], str(paddles.PROFILE))

    def test_menus_following_the_letters_keep_steams_confirm(self):
        paddles.set_face_unified(True)
        paddles.set_paddles("Back", "Confirm")
        menu = json.loads(paddles.MENU_PROFILE.read_text())
        self.assertEqual(targets(menu, "RightPaddle1"), [[{"gamepad": {"button": "South"}}]])

    def test_change_inside_a_shortcut_applies_at_once(self):
        paddles.set_paddles("Back", "Confirm", self.SHORTCUT)
        self.assertEqual(self.loaded[-1], str(paddles.PROFILE))

    def test_plain_buttons_need_no_shortcut_profile(self):
        paddles.set_paddles("South", "East")
        self.assertFalse(paddles.SHORTCUT_PROFILE.exists())


class DefaultsTest(SyncCase):
    LETTERS = "nintendo"
    DEFAULTS = {"left": "Back", "right": "Confirm"}

    def test_shown_before_anything_is_written(self):
        self.assertEqual(paddles.load(), self.DEFAULTS)
        self.assertFalse(paddles.PROFILE.exists())

    def test_first_sync_writes_and_loads_them(self):
        paddles.sync_layout(None)
        self.assertEqual(self.loaded, [str(paddles.PROFILE)])
        main = json.loads(paddles.PROFILE.read_text())
        self.assertEqual(targets(main, "RightPaddle1"), [[{"gamepad": {"button": "South"}}]])
        self.assertFalse(paddles.SHORTCUT_PROFILE.exists())
        paddles.sync_layout(None)  # once only
        self.assertEqual(len(self.loaded), 1)

    def test_back_buttons_chosen_by_hand_stay(self):
        paddles.set_paddles("", "")
        paddles.sync_layout(None)
        self.assertEqual(paddles.load(), {"left": "", "right": ""})
        self.assertEqual(targets(json.loads(paddles.PROFILE.read_text()), "RightPaddle1"), [])


class BoardKeysTest(TempDirCase):
    def test_defaults_come_through_the_dispatcher(self):
        board = self.write("rp6.conf", "STEAMLING_PADDLE_LEFT=Back\nSTEAMLING_PADDLE_RIGHT=Confirm\n")
        dispatcher = self.write("device.conf", f". {board}\n")
        self.assertEqual(paddles.paddle_defaults((dispatcher,)), {"left": "Back", "right": "Confirm"})

    def test_unknown_default_is_a_back_button(self):
        board = self.write("odd.conf", "STEAMLING_PADDLE_LEFT=Turbo\n")
        self.assertEqual(paddles.paddle_defaults((board,)), {"left": "", "right": ""})


class XboxLettersTest(SyncCase):
    def test_no_shortcut_profile(self):
        paddles.set_paddles("Back", "Confirm")
        self.assertFalse(paddles.SHORTCUT_PROFILE.exists())
        paddles.sync_layout(str(0x80000001))
        self.assertEqual(self.loaded[-1], str(paddles.PROFILE))


class LettersTest(TempDirCase):
    def test_etc_overrides_the_board(self):
        board = self.write("usr.conf", "STEAMLING_PAD_LETTERS=nintendo\n")
        self.assertEqual(paddles.pad_letters((board,)), "nintendo")
        # the shipped device.conf is a dispatcher that sources the board's own file
        dispatcher = self.write("device.conf", f". {board}\n")
        self.assertEqual(paddles.pad_letters((dispatcher,)), "nintendo")
        local = self.write("etc.conf", "# owner's unit\nSTEAMLING_PAD_LETTERS='xbox'\n")
        self.assertEqual(paddles.pad_letters((board, local)), "xbox")
        self.assertEqual(paddles.pad_letters((self.tmp / "none",)), "")


class LoadTest(TempDirCase):
    def test_round_trip(self):
        path = self.write("p.json", json.dumps(paddles.build_profile("East", "Start")))
        self.assertEqual(paddles.load(path), {"left": "East", "right": "Start"})

    def test_missing_or_junk(self):
        self.assertEqual(paddles.load(self.tmp / "none.json"), {"left": "", "right": ""})
        path = self.write("bad.json", "[1,2]")
        self.assertEqual(paddles.load(path), {"left": "", "right": ""})

    def test_unknown_target_rejected(self):
        with self.assertRaises(ValueError):
            paddles.set_paddles("Turbo", "")


if __name__ == "__main__":
    unittest.main()


class BuiltinPadTest(unittest.TestCase):
    def test_name_matches_the_composite_device_file(self):
        # paddles.BUILTIN_NAME finds the handheld's pad by the name InputPlumber gives it, which
        # comes from the BSP's CompositeDevice file.
        root = Path(__file__).resolve().parents[5]
        yaml = root / "devices/sm8550/packages/steamling-bsp-sm8550/root/usr/share/inputplumber/devices/01-rsinput-controller.yaml"
        names = [line.split(":", 1)[1].strip() for line in yaml.read_text().splitlines() if line.startswith("name:")]
        self.assertEqual(names, [paddles.BUILTIN_NAME])

