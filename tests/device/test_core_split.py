"""steamling-core-split-generator: background services get the small cores as their affinity, from
the same core split games are pinned by; a board where the split can't be told gets nothing."""
import unittest

from harness import REPO, Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-bsp-common/steamling-core-split-generator"
CORES = "packages/shared/steamling-bsp-common/cores.sh"


@needs_userns
class CoreSplit(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        sb.stub("udevadm")
        self.out = sb.path("out", folder=True)

    def board(self, big_cores=None, capacities=(1024,) * 8):
        for n, cap in enumerate(capacities):
            self.sb.write(f"cpu/cpu{n}/cpu_capacity", f"{cap}\n")
        self.sb.write("device.conf", f'STEAMLING_BIG_CORES="{big_cores}"\n' if big_cores else "")
        text = (REPO / CORES).read_text()
        text = text.replace("/usr/lib/steamling/device.conf /etc/steamling/device.conf",
                            self.sb.at("device.conf"))
        text = text.replace("/sys/devices/system/cpu/cpu", self.sb.at("cpu") + "/cpu")
        self.sb.write("cores.sh", text)

    def run_it(self):
        out = self.sb.run(SCRIPT, str(self.out),
                          rewrite={". /usr/lib/steamling/cores.sh": f". {self.sb.at('cores.sh')}"})
        self.assertEqual(out.returncode, 0, out.stderr)

    def dropin(self, unit):
        p = self.out / f"{unit}.d/50-steamling-small-cores.conf"
        return p.read_text() if p.exists() else None

    def test_services_get_the_small_cores(self):
        self.board("3-7")
        self.run_it()
        self.assertEqual(self.dropin("inputplumber.service"), "[Service]\nCPUAffinity=0 1 2\n")
        self.assertEqual(self.dropin("steamling-decky-loader.service"), "[Service]\nCPUAffinity=0 1 2\n")
        # the session that runs Steam and the games is never pinned
        self.assertIsNone(self.dropin("steamling-session.service"))

    def test_a_board_without_the_key_goes_by_core_capacity(self):
        self.board(None, capacities=(400, 400, 400, 900, 900, 900, 900, 1024))
        self.run_it()
        self.assertEqual(self.dropin("inputplumber.service"), "[Service]\nCPUAffinity=0 1 2\n")

    def test_equal_cores_pin_nothing(self):
        self.board(None)
        self.run_it()
        self.assertEqual(list(self.out.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
