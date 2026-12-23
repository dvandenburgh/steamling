"""steamling-keyring: a pacman key of the handheld's own, in place of the one its image came with.

gpg and pacman-key are stubs over a text file of "<fingerprint> <validity>" lines per keyring.
What's tested is when it acts and what it leaves behind: a failure anywhere must leave the old
keyring as it was, because without a working one a handheld can't update at all.
"""
import time
import unittest

from harness import Sandbox, needs_userns

SCRIPT = "packages/shared/steamling-base/steamling-keyring"
ALARM, OURS, THEIRS, UNTRUSTED = "A" * 40, "B" * 40, "C" * 40, "D" * 40

GPG = r'''
home=""; list=0; export=0; show=0; last="${@: -1}"
for a in "$@"; do
  [ "$prev" = --homedir ] && home="$a"; prev="$a"
  case "$a" in --list-keys) list=1 ;; --export) export=1 ;; --show-keys) show=1 ;; esac
done
if [ $show = 1 ]; then read -r fpr made < "$last"; printf 'pub:-:0:1:X:%s:::\nfpr:::::::::%s:\n' "$made" "$fpr"
elif [ $export = 1 ]; then echo "$last 1"
elif [ $list = 1 ]; then
  while read -r fpr v; do
    case "$last" in --list-keys|"$fpr") printf 'pub:%s:0:1:X:1:::\nfpr:::::::::%s:\n' "$v" "$fpr" ;; esac
  done < "$home/keys"
fi
'''

PACMAN_KEY = r'''
S="$(dirname "$(dirname "$0")")"
dir="$2"; shift 2
[ ! -e "$S/break-$1" ] || exit 1
case "$1" in
  --init) echo "MASTER u" > "$dir/keys" ;;
  --populate) echo "$(cut -d: -f1 "/usr/share/pacman/keyrings/$2-trusted") f" >> "$dir/keys" ;;
  --add) read -r fpr _ < "$2"; echo "$fpr -" >> "$dir/keys" ;;
  --lsign-key) sed -i "s/^$2 .*/$2 f/" "$dir/keys" ;;
esac
'''

# Older coreutils, as on the build machine, has no --exchange.
MV = r'''
[ "$1" = --exchange ] || exec /bin/mv "$@"
/bin/mv -T "$3" "$3.x" && /bin/mv -T "$4" "$3" && /bin/mv -T "$3.x" "$4"
'''


@needs_userns
class Keyring(unittest.TestCase):
    def setUp(self):
        sb = self.sb = Sandbox(self)
        self.ring = sb.path("etc/pacman.d/gnupg", folder=True)
        self.old = f"BAKED u\n{ALARM} f\n{OURS} f\n{THEIRS} f\n{UNTRUSTED} -\n"
        (self.ring / "keys").write_text(self.old)
        for name, fpr in (("archlinuxarm", ALARM), ("archlinux", "E" * 40)):
            sb.write(f"share/pacman/keyrings/{name}.gpg", f"{fpr} 1000\n")
            sb.write(f"share/pacman/keyrings/{name}-trusted", f"{fpr}:4:\n")
        self.repo_key = sb.write("share/steamling/steamling-repo.gpg", f"{OURS} 2000\n")
        sb.stub("gpg", GPG)
        sb.stub("pacman-key", PACMAN_KEY.replace("/usr/share/", sb.at("share/")))
        sb.stub("mv", MV)
        for quiet in ("gpgconf", "systemctl", "sync"):
            sb.stub(quiet)
        self.lock = sb.path("db.lck")
        etc = sb.at("etc/pacman.d/")
        self.rewrite = {"RING=/etc/pacman.d/": f"RING={etc}", "NEW=/etc/pacman.d/": f"NEW={etc}",
                        "/usr/share/steamling/": sb.at("share/steamling/"),
                        "/usr/share/pacman/": sb.at("share/pacman/"),
                        "LOCK=/var/lib/pacman/db.lck": f"LOCK={self.lock}"}

    def run_it(self):
        return self.sb.run(SCRIPT, rewrite=self.rewrite)

    def keys(self):
        return dict(l.split() for l in (self.ring / "keys").read_text().splitlines())

    def assertUntouched(self):
        self.assertEqual((self.ring / "keys").read_text(), self.old)
        self.assertFalse((self.ring / "steamling-own-key").exists())
        self.assertEqual([p.name for p in self.ring.parent.iterdir()], ["gnupg"])

    def test_new_master_same_trust(self):
        r = self.run_it()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.keys(), {"MASTER": "u", ALARM: "f", OURS: "f", THEIRS: "f"})
        self.assertTrue((self.ring / "steamling-own-key").exists())
        self.assertEqual([p.name for p in self.ring.parent.iterdir()], ["gnupg"])

    def test_runs_once(self):
        self.run_it()
        before = len(self.sb.calls("pacman-key"))
        self.assertEqual(self.run_it().returncode, 0)
        self.assertEqual(len(self.sb.calls("pacman-key")), before)

    def test_waits_for_pacman(self):
        self.lock.touch()
        self.assertEqual(self.run_it().returncode, 0)
        self.assertUntouched()

    def test_waits_for_pacman_started_meanwhile(self):
        self.sb.stub("sync", f"touch {self.lock}")
        self.assertEqual(self.run_it().returncode, 0)
        self.assertUntouched()

    def test_waits_for_the_clock(self):
        self.repo_key.write_text(f"{OURS} {int(time.time()) + 86400}\n")
        self.assertEqual(self.run_it().returncode, 0)
        self.assertUntouched()

    def test_any_failure_keeps_the_old_keyring(self):
        for step in ("--init", "--populate", "--add", "--lsign-key"):
            with self.subTest(step=step):
                flag = self.sb.write(f"break-{step}")
                self.assertNotEqual(self.run_it().returncode, 0)
                self.assertUntouched()
                flag.unlink()


if __name__ == "__main__":
    unittest.main()
