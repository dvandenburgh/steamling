"""An interrupted GitHub upload must leave the checked stage usable."""
from pathlib import Path
import subprocess
import tempfile
import unittest


SCRIPTS = Path(__file__).resolve().parents[2] / "scripts"


class Publish(unittest.TestCase):
    def test_database_goes_last_and_retries_before_pruning(self):
        with tempfile.TemporaryDirectory() as d:
            result = subprocess.check_output(["bash", "-euc", r'''
                source "$1/repo-github.sh"
                cd "$2"
                touch new.pkg.tar.zst repo.files repo.db repo.db.sig
                GHR_REPO=test
                log() { :; }
                warn() { :; }
                sleep() { :; }
                die() { exit 1; }
                ghr_exists() { return 0; }
                ghr_assets() { echo 'old.pkg.tar.zst 1'; }
                gh() {
                    echo "$2 ${!#}" >> .calls
                    if [[ $* == *repo.db.sig* && ! -f .failed ]]; then
                        touch .failed
                        return 1
                    fi
                }
                ghr_publish shared . test
                cat .calls
            ''', "bash", SCRIPTS, d], text=True)
            self.assertEqual(result.splitlines(), [
                "upload ./new.pkg.tar.zst", "upload ./repo.files", "upload ./repo.db.sig",
                "upload ./repo.db.sig", "delete-asset --yes",
            ])

    def test_missing_database_with_a_stage(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, "stage/shared").mkdir(parents=True)
            Path(d, "stage/shared/.staged-ok").write_text("repo=shared\n")
            result = subprocess.run(["bash", "-eu", "-c", r'''
                source <(sed -n '/^publish_tree() {/,/^}/p' "$1/publish-changed.sh")
                BUILD_DIR=$2 LOCALREPO_SHARED_DIR=$2
                live_versions() { return 1; }
                die() { echo "$*"; exit 1; }
                publish_tree shared
            ''', "bash", SCRIPTS, d], text=True, capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn("make publish-shared", result.stdout)
