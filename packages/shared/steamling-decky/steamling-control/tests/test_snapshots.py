from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import snapshots


class RestartTest(TempDirCase):
    def setUp(self):
        super().setUp()
        for name in ("REBOOT_REQUIRED", "ROLLBACK_PENDING"):
            patch = mock.patch.object(snapshots, name, self.tmp / name)
            patch.start()
            self.addCleanup(patch.stop)

    def test_says_what_waits_for_a_restart(self):
        status = snapshots.snapshot_status()
        self.assertEqual((status["rebootRequired"], status["rollbackPending"]), (False, False))
        self.write("REBOOT_REQUIRED", "")
        self.assertTrue(snapshots.snapshot_status()["rebootRequired"])
        self.write("ROLLBACK_PENDING", "")
        self.assertTrue(snapshots.snapshot_status()["rollbackPending"])
