from tests.helpers import TempDirCase
from steamling_control import led


class LedTest(TempDirCase):
    def test_segments_are_the_rp6_rings(self):
        for name in ("rgb:l2", "rgb:l1", "rgb:r1", "white:status"):
            (self.tmp / name).mkdir()
        self.assertEqual([p.name for p in led._segments("left", self.tmp)], ["rgb:l1", "rgb:l2"])
        self.assertEqual([p.name for p in led._segments("right", self.tmp)], ["rgb:r1"])

    def test_channels_follow_multi_index(self):
        seg = self.tmp / "rgb:l1"
        self.write("rgb:l1/multi_index", "blue green red\n")
        self.write("rgb:l1/max_brightness", "100\n")
        led._write_segment(seg, (10, 20, 30), 180)
        self.assertEqual((seg / "multi_intensity").read_text(), "30 20 10\n")
        self.assertEqual((seg / "brightness").read_text(), "100\n")

    def test_old_side_setting_is_dropped(self):
        clean = led._sanitize({"enabled": True, "sides": False})
        self.assertNotIn("sides", clean)
        self.assertTrue(clean["enabled"])


class BatteryLedTest(TempDirCase):
    def setUp(self):
        super().setUp()
        self.leds = self.tmp / "leds"
        self.supplies = self.tmp / "power_supply"
        for name in ("rgb:l1", "rgb:r1"):
            self.write(f"leds/{name}/multi_index", "blue green red\n")
            self.write(f"leds/{name}/max_brightness", "255\n")
            self.write(f"leds/{name}/trigger", "[none] timer\n")
        self.write("power_supply/usb/type", "USB\n")
        self.write("power_supply/battery/type", "Battery\n")
        self.charge(80, "Discharging")
        self.config = self.tmp / "led.json"
        self._saved = (led.LED_CONFIG, led.LED_CLASS_DIR, led.POWER_SUPPLY_DIR, led.atomically_write)
        led.LED_CONFIG, led.LED_CLASS_DIR, led.POWER_SUPPLY_DIR = self.config, self.leds, self.supplies
        led.atomically_write = lambda path, text, mode: path.write_text(text)
        led._shown = None

    def tearDown(self):
        led.LED_CONFIG, led.LED_CLASS_DIR, led.POWER_SUPPLY_DIR, led.atomically_write = self._saved
        super().tearDown()

    def charge(self, capacity, status):
        self.write("power_supply/battery/capacity", f"{capacity}\n")
        self.write("power_supply/battery/status", f"{status}\n")

    def ring(self, name="rgb:l1"):
        return (self.leds / name / "multi_intensity").read_text().strip()

    def test_levels(self):
        self.assertEqual(led.battery_look(80, False), (led.GREEN, False))
        self.assertEqual(led.battery_look(35, False), (led.YELLOW, False))
        self.assertEqual(led.battery_look(25, False), (led.ORANGE, False))
        self.assertEqual(led.battery_look(15, False), (led.RED, False))
        self.assertEqual(led.battery_look(10, False), (led.RED, True))
        self.assertEqual(led.battery_look(50, True), (led.ORANGE, False))
        self.assertEqual(led.battery_look(96, True), (led.GREEN, False))

    def test_reads_the_battery_not_the_charger(self):
        self.assertEqual(led.battery_state(self.supplies), (80, False))

    def test_battery_mode_paints_both_rings(self):
        led.set_led_enabled(True)
        led.set_led_battery(True)
        # blue green red order on the RP6
        self.assertEqual(self.ring("rgb:l1"), "0 255 0")
        self.assertEqual(self.ring("rgb:r1"), "0 255 0")

    def test_refresh_follows_the_charge_and_blinks_when_low(self):
        led.set_led_enabled(True)
        led.set_led_battery(True)
        self.charge(25, "Discharging")
        led.refresh_battery_led()
        self.assertEqual(self.ring(), "0 20 255")
        self.charge(8, "Discharging")
        led.refresh_battery_led()
        self.assertEqual((self.leds / "rgb:l1" / "trigger").read_text(), "timer\n")

    def test_refresh_writes_nothing_while_the_colour_holds(self):
        led.set_led_enabled(True)
        led.set_led_battery(True)
        (self.leds / "rgb:l1" / "multi_intensity").write_text("sentinel\n")
        self.charge(79, "Discharging")
        led.refresh_battery_led()
        self.assertEqual(self.ring(), "sentinel")

    def test_refresh_does_nothing_in_colour_mode(self):
        led.set_led_enabled(True)
        (self.leds / "rgb:l1" / "multi_intensity").write_text("sentinel\n")
        led.refresh_battery_led()
        self.assertEqual(self.ring(), "sentinel")

    def test_battery_setting_survives_a_reload(self):
        led.set_led_battery(True)
        self.assertTrue(led._load()["battery"])
