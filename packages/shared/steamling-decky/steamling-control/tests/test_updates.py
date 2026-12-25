import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from tests.helpers import TempDirCase
from steamling_control import updates


class CheckTest(TempDirCase):
    def check(self, answer):
        with mock.patch.object(updates, "CHECK_DB", Path(tempfile.mkdtemp(dir=self.tmp))), \
             mock.patch.object(updates, "_unit_running", lambda: False), \
             mock.patch.object(updates, "_pacman", lambda args, timeout: answer):
            with self.assertRaises(RuntimeError) as caught:
                updates.check_updates()
        return str(caught.exception)

    def test_a_failed_check_says_what_to_look_at(self):
        said = "error: failed retrieving file 'core.db'\nerror: failed to synchronize all databases\n"
        self.assertEqual(self.check(SimpleNamespace(returncode=1, stdout="", stderr=said)),
                         "Couldn't look for updates. Is the handheld online? (failed to synchronize all databases)")
        self.assertEqual(self.check(None), "Couldn't look for updates. Is the handheld online?")
