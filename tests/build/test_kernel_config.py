"""The resolved config must still run the FEX guest and start the DSPs after root."""
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


class KernelConfigTest(unittest.TestCase):
    def check_config(self, changes, expect):
        config = {"OVERLAY_FS": "m", "QCOM_Q6V5_PAS": "m", "ZRAM": "m"}
        for family in ("common", "sm8550"):
            for line in (ROOT / "kernel" / family / "config-assert").read_text().splitlines():
                for symbol in line.partition("#")[0].split():
                    config[symbol] = "y"
        config.update(changes)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / ".config"
            path.write_text("".join(f"CONFIG_{k}={v}\n" for k, v in config.items() if v))
            result = subprocess.run(["bash", ROOT / "scripts/check-kernel-config.sh", "sm8550", path],
                                    capture_output=True, text=True)
        self.assertEqual(result.returncode, int(bool(expect)), result.stderr)
        for key in expect:
            self.assertIn("CONFIG_" + key + "=", result.stderr)

    def test_overlay_can_load_after_boot(self):
        self.check_config({}, [])
        self.check_config({"OVERLAY_FS": "y", "ZRAM": "y"}, [])

    def test_compressed_swap_and_reclaim_are_available(self):
        bad = dict.fromkeys(("ZRAM", "ZRAM_MULTI_COMP", "ZRAM_BACKEND_LZ4", "ZRAM_BACKEND_ZSTD",
                             "SWAP", "LRU_GEN", "LRU_GEN_ENABLED", "TRANSPARENT_HUGEPAGE", "CPU_FREQ_GOV_SCHEDUTIL"), "")
        self.check_config(bad, bad)

    def test_missing_and_wrongly_linked_options_are_reported_together(self):
        bad = {"QCOM_Q6V5_PAS": "y", "ARM64_4K_PAGES": "", "QCOM_FASTRPC": "m",
               "BLK_DEV_LOOP": "", "USERFAULTFD": "", "OVERLAY_FS": "", "TMPFS": ""}
        self.check_config(bad, bad)
