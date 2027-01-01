// powerbuttond - game mode hands the power button to Steam, as on a Deck: a tap asks Steam to
// suspend (it pauses the game and shows its own suspend screen first), a hold opens Steam's power
// menu. steamling-steam runs this as the deck user under a logind handle-power-key inhibitor for
// the life of the game-mode session; desktop mode keeps logind or the desktop's power manager.
// Exits with no power key, which releases the inhibitor and hands the key back to logind.
use crate::evdev::{self, Dev};
use crate::sys::{self, Result};
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const KEY_POWER: u16 = 116;
// A hold past LONG opens the power menu without waiting for the release. The failsafe keeps the
// promise logind makes outside game mode (a 5 s hold powers off) for a hung Steam.
const LONG: Duration = Duration::from_secs(1);
const FAILSAFE: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq)]
enum Action {
    Tap,
    Hold,
    PowerOff,
}

/// The button's state between events: when it went down, and whether the hold was sent.
#[derive(Default)]
struct Button {
    pressed_at: Option<Duration>,
    hold_sent: bool,
}

impl Button {
    /// When the press needs acting on if the key stays down; None while it's up.
    fn deadline(&self) -> Option<Duration> {
        self.pressed_at.map(|t| t + if self.hold_sent { FAILSAFE } else { LONG })
    }

    fn press(&mut self, now: Duration) {
        if self.pressed_at.is_none() {
            self.pressed_at = Some(now);
            self.hold_sent = false;
        }
    }

    fn release(&mut self) -> Option<Action> {
        // A release with no press seen is the tail of a wake and is ignored.
        let pressed = self.pressed_at.take().is_some();
        (pressed && !self.hold_sent).then_some(Action::Tap)
    }

    /// The key is still down: the hold once LONG has passed, then the failsafe.
    fn tick(&mut self, now: Duration) -> Option<Action> {
        if now < self.deadline()? {
            return None;
        }
        if self.hold_sent {
            self.pressed_at = None;
            Some(Action::PowerOff)
        } else {
            self.hold_sent = true;
            Some(Action::Hold)
        }
    }
}

/// Event nodes of real hardware that can send KEY_POWER. Virtual devices (InputPlumber targets,
/// uinput) are skipped: they re-emit, so reading them would act on one press twice.
fn power_keys() -> Vec<Dev> {
    sys::list("/dev/input")
        .into_iter()
        .filter(|name| name.starts_with("event"))
        .filter(|name| {
            fs::canonicalize(format!("/sys/class/input/{name}/device"))
                .is_ok_and(|p| !p.to_string_lossy().contains("/virtual/"))
        })
        .filter(|name| evdev::may_have_any_key(name, &[KEY_POWER]))
        .filter_map(|name| Dev::open(&format!("/dev/input/{name}")))
        .filter(|dev| dev.has_any_key(&[KEY_POWER]))
        .inspect(|dev| dev.only_keys(&[KEY_POWER]))
        .collect()
}

fn steam_running() -> bool {
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    let Ok(rd) = fs::read_dir("/proc") else { return false };
    rd.flatten().any(|e| {
        e.file_name().to_str().is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit()))
            && e.metadata().is_ok_and(|m| m.uid() == uid)
            && fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim_end() == "steam")
    })
}

/// Starts a command without waiting for it, in a session of its own: a slow Steam must not delay
/// reading the next press. Finished ones are reaped on later calls.
fn spawn(children: &mut Vec<Child>, cmd: &[&str]) {
    children.retain_mut(|c| !matches!(c.try_wait(), Ok(Some(_))));
    let mut command = Command::new(cmd[0]);
    command.args(&cmd[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    match command.spawn() {
        Ok(child) => children.push(child),
        Err(e) => eprintln!("steamlingd powerbuttond: {}: {e}", cmd[0]),
    }
}

fn act(children: &mut Vec<Child>, action: Action) {
    // With no Steam to ask, do what logind would have done.
    let (url, fallback) = match action {
        Action::Tap => ("steam://shortpowerpress", Some("suspend")),
        Action::Hold => ("steam://longpowerpress", None), // no Steam: the failsafe powers off
        Action::PowerOff => return spawn(children, &["systemctl", "poweroff"]),
    };
    if steam_running() {
        spawn(children, &["steam", "-ifrunning", url]);
    } else if let Some(verb) = fallback {
        spawn(children, &["systemctl", verb]);
    }
}

pub fn run() -> Result<()> {
    // Outliving the inhibitor would have logind and Steam both act on every press.
    // SAFETY: plain prctl and getppid calls.
    unsafe {
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
        if libc::getppid() == 1 {
            return Ok(());
        }
    }

    let mut devs = power_keys();
    if devs.is_empty() {
        eprintln!("steamlingd powerbuttond: no power key, leaving it to logind");
        return Ok(());
    }

    let mut button = Button::default();
    let mut children = Vec::new();
    let mut buf = [0u8; evdev::EVENT_SIZE * 64];
    loop {
        let mut fds: Vec<libc::pollfd> =
            devs.iter().map(|d| libc::pollfd { fd: d.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        // Wake for the hold or the failsafe while the key is down, rounded up so the deadline
        // has passed when poll returns; otherwise wait for the next event.
        let timeout = button.deadline().map_or(-1, |d| {
            let left = d.saturating_sub(sys::monotonic());
            left.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32
        });
        // SAFETY: fds is a valid array of pollfd for its length.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if n < 0 {
            continue; // EINTR
        }

        let mut gone = Vec::new();
        for (i, pfd) in fds.iter().enumerate() {
            if pfd.revents == 0 {
                continue;
            }
            let mut dead = pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0;
            loop {
                // SAFETY: reads into a buffer of the length given.
                let r = unsafe { libc::read(pfd.fd, buf.as_mut_ptr().cast(), buf.len()) };
                if r <= 0 {
                    dead |= r == 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::WouldBlock;
                    break;
                }
                for (code, value) in evdev::key_events(&buf[..r as usize]) {
                    if code != KEY_POWER {
                        continue;
                    }
                    match value {
                        1 => button.press(sys::monotonic()),
                        0 => {
                            if let Some(a) = button.release() {
                                act(&mut children, a);
                            }
                        }
                        _ => {} // kernel autorepeat
                    }
                }
                if (r as usize) < buf.len() {
                    break;
                }
            }
            if dead {
                gone.push(i);
            }
        }
        for i in gone.into_iter().rev() {
            devs.remove(i);
        }
        if let Some(a) = button.tick(sys::monotonic()) {
            act(&mut children, a);
        }
        if devs.is_empty() {
            eprintln!("steamlingd powerbuttond: power key gone, leaving it to logind");
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn tap() {
        let mut b = Button::default();
        b.press(ms(0));
        assert_eq!(b.tick(ms(500)), None);
        assert_eq!(b.release(), Some(Action::Tap));
        assert_eq!(b.deadline(), None);
    }

    #[test]
    fn hold_then_release() {
        let mut b = Button::default();
        b.press(ms(0));
        assert_eq!(b.deadline(), Some(LONG));
        assert_eq!(b.tick(ms(1000)), Some(Action::Hold));
        assert_eq!(b.tick(ms(1001)), None);
        // Letting go after the menu opened does nothing more.
        assert_eq!(b.release(), None);
        assert_eq!(b.deadline(), None);
    }

    #[test]
    fn failsafe() {
        let mut b = Button::default();
        b.press(ms(0));
        assert_eq!(b.tick(ms(1000)), Some(Action::Hold));
        assert_eq!(b.deadline(), Some(ms(5000)));
        assert_eq!(b.tick(ms(4999)), None);
        assert_eq!(b.tick(ms(5000)), Some(Action::PowerOff));
        assert_eq!(b.release(), None);
    }

    #[test]
    fn release_from_a_wake_is_ignored() {
        let mut b = Button::default();
        assert_eq!(b.release(), None);
        b.press(ms(10));
        assert_eq!(b.release(), Some(Action::Tap));
    }

    #[test]
    fn a_second_press_while_down_keeps_the_first() {
        let mut b = Button::default();
        b.press(ms(0));
        b.press(ms(800));
        assert_eq!(b.tick(ms(1000)), Some(Action::Hold));
    }

    #[test]
    fn a_new_press_after_a_hold_starts_over() {
        let mut b = Button::default();
        b.press(ms(0));
        assert_eq!(b.tick(ms(1000)), Some(Action::Hold));
        assert_eq!(b.release(), None);
        b.press(ms(3000));
        assert_eq!(b.release(), Some(Action::Tap));
    }
}
