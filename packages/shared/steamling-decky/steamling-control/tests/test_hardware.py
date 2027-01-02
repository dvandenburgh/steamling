from tests.helpers import TempDirCase
from steamling_control import hardware


class HardwareTest(TempDirCase):
    def test_fan_needs_a_pwm(self):
        self.write("hwmon/hwmon0/temp1_input", "40000")
        self.assertFalse(hardware.has_fan(self.tmp / "hwmon"))
        self.write("hwmon/hwmon2/pwm1", "0")
        self.assertTrue(hardware.has_fan(self.tmp / "hwmon"))

    def test_scheduler_needs_binary_kernel_and_helper(self):
        binary, helper = self.tmp / "scx_lavd", self.tmp / "steamling-lavd-mode"
        sched_ext = self.tmp / "sched_ext"
        self.assertFalse(hardware.has_scheduler(binary, sched_ext, helper))
        binary.write_text("")
        helper.write_text("")
        self.assertFalse(hardware.has_scheduler(binary, sched_ext, helper))
        sched_ext.mkdir()
        self.assertTrue(hardware.has_scheduler(binary, sched_ext, helper))

    def test_memory_from_meminfo(self):
        meminfo = self.write("meminfo", "MemTotal:       11714512 kB\nMemFree:          802344 kB\n")
        self.assertEqual(hardware.memory_mb(meminfo), 11439)
        self.assertEqual(hardware.memory_mb(self.tmp / "missing"), 0)

    def test_screen_the_way_it_is_held(self):
        conf = self.write("device.conf", "STEAMLING_PANEL_W=1080\nSTEAMLING_PANEL_H=1920\n")
        self.assertEqual(hardware.screen((conf,)), [1920, 1080])
        mine = self.write("mine.conf", "STEAMLING_PANEL_W=1280\nSTEAMLING_PANEL_H=960\n")
        self.assertEqual(hardware.screen((conf, mine)), [1280, 960])
        self.assertEqual(hardware.screen((self.tmp / "missing",)), [])
        self.assertEqual(hardware.screen((self.write("odd.conf", "STEAMLING_PANEL_W=wide\n"),)), [])

    def test_npu_upscaler_needs_the_package_fastrpc_the_dsp_and_a_runtime(self):
        data, fastrpc, runtime = self.tmp / "VERSION", self.tmp / "libcdsprpc.so.1", self.tmp / "libQnnHtp.so"
        node = self.tmp / "fastrpc-cdsp"
        skel = self.tmp / "adsp" / "libQnnHtpV73Skel.so"
        fastrpc.write_text("rpc")
        runtime.write_text("htp")
        node.write_text("")
        self.assertFalse(hardware.has_upscaler(data))
        self.assertFalse(hardware.has_npu_upscaler(data, fastrpc, runtime, node))
        data.write_text("20261207-1")
        self.assertTrue(hardware.has_upscaler(data))
        self.assertFalse(hardware.has_npu_upscaler(data, fastrpc, runtime, node))
        skel.parent.mkdir()
        skel.write_text("skel")
        for library in ("libQnnHtpV73Stub.so", "libQnnHtpPrepare.so", "libQnnSystem.so"):
            self.assertFalse(hardware.has_npu_upscaler(data, fastrpc, runtime, node))
            (self.tmp / library).write_text("library")
        self.assertTrue(hardware.has_npu_upscaler(data, fastrpc, runtime, node))
        skel.write_text("")
        self.assertFalse(hardware.has_npu_upscaler(data, fastrpc, runtime, node))
        skel.write_text("skel")
        node.unlink()
        self.assertFalse(hardware.has_npu_upscaler(data, fastrpc, runtime, node))
        node.write_text("")
        runtime.unlink()
        self.assertFalse(hardware.has_npu_upscaler(data, fastrpc, runtime, node))

    def test_pad_switch_needs_inputplumber_and_the_helper(self):
        daemon, tool = self.tmp / "inputplumber", self.tmp / "steamling-gamepad-target"
        tool.write_text("")
        self.assertFalse(hardware.has_pad_switch(daemon, tool))
        daemon.write_text("")
        self.assertTrue(hardware.has_pad_switch(daemon, tool))
