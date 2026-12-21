// volumed - makes the volume rocker change the volume in game mode.
//
// The rocker sends plain KEY_VOLUMEUP / KEY_VOLUMEDOWN. Steam's gamepadui shows its volume OSD
// for these but leaves the volume alone: its volume action is tied to the Deck controller's own
// buttons. Its Settings > Audio slider does work, because that talks to PipeWire directly. So
// this watches the keys without grabbing them (Steam still draws the OSD) and sets deck's
// PipeWire volume with wpctl.
//
// Game mode only. In the Plasma session plasma-pa already changes the volume and repeats on hold,
// so acting there too would count every press twice. It only acts while gamescope is the running
// compositor, where nothing else handles the rocker.
//
// Holding a key ramps the volume, as it does in Plasma. The repeat is our own rather than the
// kernel's: a press steps once, then after REPEAT_DELAY steps every REPEAT_INTERVAL until the
// release. Kernel autorepeat events (value 2) are ignored, so they can't race the timer.
//
// Staying alive and cheap:
//  - Devices are matched by what they report (the volume keys), not by name: on sm8550
//    InputPlumber grabs gpio-keys and re-emits the keys on its virtual keyboard, so that copy is
//    the one seen here.
//  - With no device present yet it keeps rescanning rather than exiting.
//  - InputPlumber's virtual keyboard comes and goes (the suspend hook stops InputPlumber). A
//    hung-up fd would make poll() return at once forever, so a fd is dropped the moment it errors
//    and the next rescan picks up its replacement.
//  - wpctl runs under a timeout, so a stuck PipeWire call can't hold up key handling.
use crate::sys::{self, Result};
use std::collections::HashMap;
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Command, Stdio};
use std::time::Duration;

const KEY_VOLUMEDOWN: u16 = 114;
const KEY_VOLUMEUP: u16 = 115;
const EV_KEY: u16 = 0x01;
const KEY_MAX: usize = 0x2ff;
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const STEP: &str = "5%";
const REPEAT_DELAY: Duration = Duration::from_millis(350); // hold this long before auto-repeat (keyboard-like)
const REPEAT_INTERVAL: Duration = Duration::from_millis(120); // then step this often while held (~40%/s at 5%)
const RESCAN: Duration = Duration::from_secs(5); // re-enumerate devices that (dis)appeared
const WPCTL_TIMEOUT: Duration = Duration::from_secs(2); // never let a stuck wpctl block the key loop

// ioctl numbers: _IOC(_IOC_READ, 'E', nr, len)
const fn eviocg(nr: u32, len: usize) -> libc::c_ulong {
    ((2u32 << 30) | ((len as u32) << 16) | ((b'E' as u32) << 8) | nr) as libc::c_ulong
}
const KEY_BYTES: usize = KEY_MAX / 8 + 1;

fn bit(bits: &[u8], code: u16) -> bool {
    bits.get(code as usize / 8).is_some_and(|b| b >> (code % 8) & 1 == 1)
}

struct Dev {
    fd: OwnedFd,
}

impl Dev {
    fn open(path: &str) -> Option<Dev> {
        let c = std::ffi::CString::new(path).ok()?;
        // SAFETY: open returns a new descriptor or -1.
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        // SAFETY: fd is ours alone.
        (fd >= 0).then(|| Dev { fd: unsafe { OwnedFd::from_raw_fd(fd) } })
    }

    fn ioctl_bits(&self, req: libc::c_ulong) -> Option<[u8; KEY_BYTES]> {
        let mut bits = [0u8; KEY_BYTES];
        // SAFETY: the request names this buffer's length.
        let r = unsafe { libc::ioctl(self.fd.as_raw_fd(), req as _, bits.as_mut_ptr()) };
        (r >= 0).then_some(bits)
    }

    fn has_volume_keys(&self) -> bool {
        // EVIOCGBIT(EV_KEY, len)
        self.ioctl_bits(eviocg(0x20 + EV_KEY as u32, KEY_BYTES))
            .is_some_and(|b| bit(&b, KEY_VOLUMEUP) || bit(&b, KEY_VOLUMEDOWN))
    }

    /// Whether `code` is down now (EVIOCGKEY); None if the device has gone.
    fn key_down(&self, code: u16) -> Option<bool> {
        self.ioctl_bits(eviocg(0x18, KEY_BYTES)).map(|b| bit(&b, code))
    }
}

/// Check sysfs first: opening a gamepad node tells KWin's game controller plugin that a game took
/// the pad (it pauses until the close), and this rescans every RESCAN.
pub fn sysfs_may_have_volume_keys(words: Option<&str>) -> bool {
    let Some(words) = words else { return true };
    // Hex words, most significant first, each a C long (64 bits here).
    let words: Vec<&str> = words.split_whitespace().collect();
    let n = words.len();
    let test = |code: u16| {
        let (w, b) = (code as usize / 64, code as u32 % 64);
        w < n && u64::from_str_radix(words[n - 1 - w], 16).is_ok_and(|v| v >> b & 1 == 1)
    };
    test(KEY_VOLUMEUP) || test(KEY_VOLUMEDOWN)
}

fn may_have_volume_keys(name: &str) -> bool {
    let caps = fs::read_to_string(format!("/sys/class/input/{name}/device/capabilities/key")).ok();
    sysfs_may_have_volume_keys(caps.as_deref())
}

/// Open any new device that reports the volume keys (keyed by path, so held ones aren't reopened).
fn scan(devs: &mut HashMap<String, Dev>) {
    for name in sys::list("/dev/input") {
        if !name.starts_with("event") {
            continue;
        }
        let path = format!("/dev/input/{name}");
        if devs.contains_key(&path) || !may_have_volume_keys(&name) {
            continue;
        }
        if let Some(dev) = Dev::open(&path) {
            if dev.has_volume_keys() {
                devs.insert(path, dev);
            }
        }
    }
}

/// Game mode means gamescope is the running compositor; in Plasma (kwin_wayland) plasma-pa owns
/// the rocker. The prefix matters: the compositor's comm is 'gamescope-wl', and
/// 'gamescopereaper' starts the same way.
fn in_game_mode() -> bool {
    let Ok(rd) = fs::read_dir("/proc") else { return false };
    rd.flatten().any(|e| {
        e.file_name().to_str().is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit()))
            && fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.starts_with("gamescope"))
    })
}

struct Wpctl {
    runtime_dir: String,
}

impl Wpctl {
    fn new() -> Self {
        // deck is 1001 on steamling images; look it up anyway, so a renumbered install still works.
        let uid = sys::uid_of("deck").unwrap_or(1001);
        Wpctl { runtime_dir: format!("/run/user/{uid}") }
    }

    /// Root can open deck's PipeWire socket directly. Bounded by a timeout.
    fn run(&self, args: &[&str]) {
        let Ok(mut child) = Command::new("wpctl").args(args).env("XDG_RUNTIME_DIR", &self.runtime_dir)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return };
        let deadline = sys::monotonic() + WPCTL_TIMEOUT;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if sys::monotonic() < deadline => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
            }
        }
    }

    fn step(&self, delta: &str) {
        self.run(&["set-volume", "-l", "1.0", SINK, delta]);
    }
}

fn delta(code: u16) -> Option<String> {
    match code {
        KEY_VOLUMEUP => Some(format!("{STEP}+")),
        KEY_VOLUMEDOWN => Some(format!("{STEP}-")),
        _ => None,
    }
}

struct Held {
    delta: String,
    next: Duration,
    path: String,
}

pub fn run() -> Result<()> {
    let wp = Wpctl::new();
    let mut devs: HashMap<String, Dev> = HashMap::new();
    let mut held: HashMap<u16, Held> = HashMap::new();
    let mut last_scan: Option<Duration> = None;
    // struct input_event on a 64-bit kernel: timeval (16), type u16, code u16, value i32
    const EV_SIZE: usize = 24;
    let mut buf = [0u8; EV_SIZE * 64];

    loop {
        let now = sys::monotonic();
        if last_scan.is_none_or(|t| now - t >= RESCAN) {
            scan(&mut devs);
            last_scan = Some(now);
        }
        if devs.is_empty() {
            std::thread::sleep(Duration::from_secs(1)); // nothing to watch yet: wait, never exit
            continue;
        }

        let paths: Vec<String> = devs.keys().cloned().collect();
        let mut fds: Vec<libc::pollfd> = paths.iter()
            .map(|p| libc::pollfd { fd: devs[p].fd.as_raw_fd(), events: libc::POLLIN, revents: 0 })
            .collect();
        // Poll fast while a key is held (to drive the repeat), idle otherwise.
        let timeout = if held.is_empty() { RESCAN.as_millis() as i32 } else { 50 };
        // SAFETY: fds is a valid array of pollfd for its length.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if n < 0 {
            continue; // EINTR
        }

        for (pfd, path) in fds.iter().zip(&paths) {
            if pfd.revents == 0 {
                continue;
            }
            let mut gone = pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0;
            loop {
                // SAFETY: reads into a buffer of the length given.
                let r = unsafe { libc::read(pfd.fd, buf.as_mut_ptr().cast(), buf.len()) };
                if r < 0 {
                    gone |= std::io::Error::last_os_error().kind() != std::io::ErrorKind::WouldBlock;
                    break;
                }
                if r == 0 {
                    gone = true;
                    break;
                }
                for ev in buf[..r as usize].chunks_exact(EV_SIZE) {
                    let typ = u16::from_ne_bytes([ev[16], ev[17]]);
                    let code = u16::from_ne_bytes([ev[18], ev[19]]);
                    let value = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
                    let Some(d) = (typ == EV_KEY).then(|| delta(code)).flatten() else { continue };
                    if value == 1 {
                        // press: one step now, then arm the repeat (Plasma handles its own)
                        if in_game_mode() {
                            if code == KEY_VOLUMEUP {
                                // Turning it up brings a muted speaker back, as on a Deck or in
                                // Plasma; otherwise the OSD climbs while nothing plays.
                                wp.run(&["set-mute", SINK, "0"]);
                            }
                            wp.step(&d);
                            held.insert(code, Held { delta: d, next: sys::monotonic() + REPEAT_DELAY, path: path.clone() });
                        }
                    } else if value == 0 {
                        held.remove(&code); // release: stop repeating
                    }
                    // value 2 (kernel autorepeat) is ignored: the repeat is timed here.
                }
                if (r as usize) < buf.len() {
                    break;
                }
            }
            if gone {
                // The device went away (InputPlumber tore down its virtual keyboard, say): drop
                // the dead fd now so poll() stops returning it at once.
                devs.remove(path);
            }
        }

        // Fire the repeat for any still-held key whose interval has passed. The key must still be
        // down on the device it was pressed on: a device that goes away mid-press never sends the
        // release, and the volume would otherwise keep stepping until it hit 0 or 100%.
        let now = sys::monotonic();
        held.retain(|code, h| {
            if now < h.next {
                return true;
            }
            if !devs.get(&h.path).and_then(|d| d.key_down(*code)).unwrap_or(false) {
                return false;
            }
            wp.step(&h.delta);
            h.next = now + REPEAT_INTERVAL;
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_numbers() {
        // EVIOCGKEY(96) and EVIOCGBIT(EV_KEY, 96), as <linux/input.h> builds them
        assert_eq!(eviocg(0x18, 96), 0x8060_4518);
        assert_eq!(eviocg(0x21, 96), 0x8060_4521);
    }

    #[test]
    fn sysfs_bits() {
        // KEY_VOLUMEUP (115) is bit 51 of the second word from the end, KEY_VOLUMEDOWN bit 50
        assert!(sysfs_may_have_volume_keys(Some("8000000000000 0")));
        assert!(sysfs_may_have_volume_keys(Some("1 4000000000000 ffff")));
        assert!(!sysfs_may_have_volume_keys(Some("8000000000000")));
        assert!(!sysfs_may_have_volume_keys(Some("ffff 0")));
        assert!(!sysfs_may_have_volume_keys(Some("")));
        assert!(sysfs_may_have_volume_keys(None));
    }
}
