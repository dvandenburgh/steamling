"""steamling-x-window-size: the X screen's size and each window's, under Xvfb; a window that is
gone is left out instead of ending the program."""
import ctypes
import os
import shutil
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HELPER = ROOT / "packages/shared/steamling-steam/steamling-x-window-size"
MAKE_WINDOW = r'''
import ctypes, sys, time
x = ctypes.cdll.LoadLibrary("libX11.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
d = x.XOpenDisplay(None)
x.XDefaultRootWindow.restype = ctypes.c_ulong
x.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x.XCreateSimpleWindow.restype = ctypes.c_ulong
x.XCreateSimpleWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_int] * 2 + [ctypes.c_uint] * 3 + [ctypes.c_ulong] * 2
w = x.XCreateSimpleWindow(d, x.XDefaultRootWindow(d), 0, 0, int(sys.argv[1]), int(sys.argv[2]), 0, 0, 0)
x.XFlush.argtypes = [ctypes.c_void_p]
x.XFlush(d)
print(hex(w), flush=True)
time.sleep(30)
'''


def have_x11():
    try:
        ctypes.cdll.LoadLibrary("libX11.so.6")
        return True
    except OSError:
        return False


@unittest.skipUnless(shutil.which("Xvfb") and have_x11(), "needs Xvfb and libX11")
class XWindowSize(unittest.TestCase):
    def setUp(self):
        # Xvfb picks a free display and writes its number to the pipe once it accepts clients.
        read_fd, write_fd = os.pipe()
        self.xvfb = subprocess.Popen(["Xvfb", "-displayfd", str(write_fd), "-screen", "0", "1920x1080x24",
                                      "-nolisten", "tcp"], pass_fds=(write_fd,),
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(write_fd)
        self.addCleanup(self.xvfb.wait)
        self.addCleanup(self.xvfb.kill)
        with os.fdopen(read_fd) as f:
            number = f.readline().strip()
        self.assertTrue(number.isdigit(), "Xvfb did not start")
        self.env = dict(os.environ, DISPLAY=f":{number}")

    def window(self, w, h):
        p = subprocess.Popen(["python3", "-c", MAKE_WINDOW, str(w), str(h)], env=self.env,
                             stdout=subprocess.PIPE, text=True)
        self.addCleanup(p.stdout.close)
        self.addCleanup(p.wait)
        self.addCleanup(p.kill)
        return p.stdout.readline().strip()

    def sizes(self, *ids):
        out = subprocess.run(["python3", str(HELPER), *ids], env=self.env, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout.splitlines()

    def test_screen_and_window_sizes(self):
        small, full = self.window(1280, 800), self.window(1920, 1080)
        self.assertEqual(self.sizes(small, full), ["screen 1920 1080", f"{small} 1280 800", f"{full} 1920 1080"])

    def test_a_missing_window_is_left_out(self):
        self.assertEqual(self.sizes("0x7777777", "not-a-window"), ["screen 1920 1080"])

    def test_no_display_exits_1(self):
        env = dict(self.env, DISPLAY=":4242")
        self.assertEqual(subprocess.run(["python3", str(HELPER)], env=env, capture_output=True).returncode, 1)


if __name__ == "__main__":
    unittest.main()
