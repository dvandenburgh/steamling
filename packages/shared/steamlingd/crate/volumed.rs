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
//    InputPlumber grabs gpio-keys and re-emits volume up on its virtual keyboard, so that copy is
//    the one seen here, while volume down comes straight from the PMIC's key.
//  - With no device present yet it keeps rescanning rather than exiting.
//  - InputPlumber's virtual keyboard comes and goes (the suspend hook stops InputPlumber). A
//    hung-up fd would make poll() return at once forever, so a fd is dropped the moment it errors
//    and the next rescan picks up its replacement.
//  - wpctl runs under a timeout, so a stuck PipeWire call can't hold up key handling.
use crate::evdev::{self, Dev};
use crate::sys::{self, Result};
use std::collections::HashMap;
use std::fs;
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::time::Duration;

const KEY_VOLUMEDOWN: u16 = 114;
const KEY_VOLUMEUP: u16 = 115;
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const STEP: &str = "5%";
const REPEAT_DELAY: Duration = Duration::from_millis(350); // hold this long before auto-repeat (keyboard-like)
const REPEAT_INTERVAL: Duration = Duration::from_millis(120); // then step this often while held (~40%/s at 5%)
const RESCAN: Duration = Duration::from_secs(60); // insurance against missed device changes
const RETRY: Duration = Duration::from_secs(5);
const WPCTL_TIMEOUT: Duration = Duration::from_secs(2); // never let a stuck wpctl block the key loop

const VOLUME_KEYS: [u16; 2] = [KEY_VOLUMEUP, KEY_VOLUMEDOWN];

/// Open any new device that reports the volume keys (keyed by path, so held ones aren't reopened).
fn scan(devs: &mut HashMap<String, Dev>) {
    for name in sys::list("/dev/input") {
        if !name.starts_with("event") {
            continue;
        }
        let path = format!("/dev/input/{name}");
        if devs.contains_key(&path) || !evdev::may_have_any_key(&name, &VOLUME_KEYS) {
            continue;
        }
        if let Some(dev) = Dev::open(&path) {
            if dev.has_any_key(&VOLUME_KEYS) {
                dev.only_keys(&VOLUME_KEYS);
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
        let Ok(mut child) = Command::new("wpctl")
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.runtime_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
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

/// Sleep until the next repeat or rescan, whichever comes first.
fn poll_ms(now: Duration, scan: Duration, held: &HashMap<u16, Held>) -> i32 {
    let deadline = held.values().map(|h| h.next).fold(scan, Duration::min);
    deadline.saturating_sub(now).as_micros().div_ceil(1000) as i32
}

#[test]
fn repeat_deadlines_wake_the_rocker_before_the_next_scan() {
    let mut held = HashMap::new();
    assert_eq!(poll_ms(Duration::ZERO, RESCAN, &held), 60_000);
    held.insert(KEY_VOLUMEUP, Held { delta: String::new(), next: REPEAT_DELAY, path: String::new() });
    assert_eq!(poll_ms(Duration::ZERO, RESCAN, &held), 350);
    assert_eq!(poll_ms(REPEAT_DELAY, RESCAN, &held), 0);
    assert_eq!(poll_ms(Duration::ZERO, REPEAT_INTERVAL, &held), 120);
}

pub fn run() -> Result<()> {
    let wp = Wpctl::new();
    let mut devs: HashMap<String, Dev> = HashMap::new();
    let mut held: HashMap<u16, Held> = HashMap::new();
    let mut changes = None;
    let mut next_scan = Duration::ZERO;
    let mut buf = [0u8; evdev::EVENT_SIZE * 64];

    loop {
        let now = sys::monotonic();
        if now >= next_scan {
            if changes.is_none() || !next_scan.is_zero() {
                changes = evdev::new_devices();
            }
            scan(&mut devs);
            next_scan = now + if changes.is_none() || devs.is_empty() { RETRY } else { RESCAN };
        }

        let paths: Vec<String> = devs.keys().cloned().collect();
        let mut fds: Vec<libc::pollfd> = paths
            .iter()
            .map(|p| libc::pollfd { fd: devs[p].fd.as_raw_fd(), events: libc::POLLIN, revents: 0 })
            .collect();
        if let Some(fd) = &changes {
            fds.push(libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 });
        }
        let timeout = poll_ms(sys::monotonic(), next_scan, &held);
        // SAFETY: fds is a valid array of pollfd for its length.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if n < 0 {
            continue; // EINTR
        }

        if let Some(fd) = &changes {
            if fds[paths.len()].revents != 0 {
                evdev::drain_changes(fd);
                next_scan = Duration::ZERO;
            }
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
                for (code, value) in evdev::key_events(&buf[..r as usize]) {
                    let Some(d) = delta(code) else { continue };
                    if value == 1 {
                        // press: one step now, then arm the repeat (Plasma handles its own)
                        if in_game_mode() {
                            if code == KEY_VOLUMEUP {
                                // Turning it up brings a muted speaker back, as on a Deck or in
                                // Plasma; otherwise the OSD climbs while nothing plays.
                                wp.run(&["set-mute", SINK, "0"]);
                            }
                            wp.step(&d);
                            held.insert(
                                code,
                                Held { delta: d, next: sys::monotonic() + REPEAT_DELAY, path: path.clone() },
                            );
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
                next_scan = next_scan.min(sys::monotonic() + RETRY);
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
