// steamlingd rescue: takes back the last update when both volume buttons are held as the handheld
// starts. For an update that leaves the screen dark or game mode broken, where Governor, a terminal
// and SSH may all be out of reach. steamling-rescue.service runs it.
//
// Nothing may be on the screen, so the motor says what happens:
//   one short buzz    both buttons are held; let go now and nothing happens
//   one long buzz     it's rolling back, and the handheld restarts by itself
//   three short ones  it couldn't, and nothing has changed
//
// Only for the first minutes. After that nobody is waiting for a screen to come on, and the buttons are
// the volume's alone.
//
// Which buttons are down is asked, a few times a second, and not read as events: InputPlumber takes the
// events of one of the two for itself, and one that was pressed before this started sent its event then.
use crate::evdev::{self, Dev};
use crate::sys::{self, monotonic, Result};
use crate::wait::Process;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const KEYS: [u16; 2] = [115, 114]; // volume up, volume down
const WINDOW: Duration = Duration::from_secs(180);
const LOOK_EVERY: Duration = Duration::from_millis(200);
/// Buttons turn up late: InputPlumber puts one of its own in the place of one it takes.
const RESCAN: Duration = Duration::from_secs(2);
const WARN_AFTER: Duration = Duration::from_secs(2);
const GO_AFTER: Duration = Duration::from_secs(8);

const SNAPSHOTS: &str = "/.snapshots";
const ROLLED_BACK: &str = "/var/lib/steamling/rollback-info.json";

#[derive(Debug, PartialEq)]
enum Step {
    Warn,
    Go,
}

/// How long both have been down.
#[derive(Default)]
struct Hold {
    since: Option<Duration>,
    warned: bool,
}

impl Hold {
    fn look(&mut self, both: bool, now: Duration) -> Option<Step> {
        if !both {
            *self = Hold::default();
            return None;
        }
        let held = now - *self.since.get_or_insert(now);
        if held >= GO_AFTER {
            return Some(Step::Go);
        }
        if held >= WARN_AFTER && !self.warned {
            self.warned = true;
            return Some(Step::Warn);
        }
        None
    }
}

#[derive(Default)]
struct Buttons {
    devices: HashMap<String, Dev>,
}

impl Buttons {
    fn scan(&mut self) {
        for name in sys::list("/dev/input") {
            if !name.starts_with("event") || self.devices.contains_key(&name) || !evdev::may_have_any_key(&name, &KEYS)
            {
                continue;
            }
            if let Some(dev) = Dev::open(&format!("/dev/input/{name}")).filter(|d| d.has_any_key(&KEYS)) {
                self.devices.insert(name, dev);
            }
        }
    }

    fn both(&mut self) -> bool {
        self.devices.retain(|_, d| d.key_down(KEYS[0]).is_some());
        KEYS.iter().all(|&k| self.devices.values().any(|d| d.key_down(k) == Some(true)))
    }
}

/// Runs the motor `times` times, `ms` each. Without a motor there's just nothing to feel.
fn buzz(times: u32, ms: u16) {
    if let Err(e) = try_buzz(times, ms) {
        eprintln!("steamlingd: rescue: no buzz: {e}");
    }
}

fn try_buzz(times: u32, ms: u16) -> std::io::Result<()> {
    const EV_FF: u16 = 0x15;
    const FF_CONSTANT: u16 = 0x52;
    // _IOW('E', 0x80, struct ff_effect)
    const EVIOCSFF: libc::c_ulong =
        ((1u32 << 30) | ((size_of::<libc::ff_effect>() as u32) << 16) | ((b'E' as u32) << 8) | 0x80) as libc::c_ulong;
    // The motor itself. The gamepad runs it too, but InputPlumber has that.
    let motor = sys::list("/sys/class/input")
        .into_iter()
        .find(|n| sys::read_or(format!("/sys/class/input/{n}/device/name"), "").trim() == "qcom-hv-haptics")
        .ok_or_else(|| std::io::Error::other("no motor"))?;
    let mut file = fs::OpenOptions::new().read(true).write(true).open(format!("/dev/input/{motor}"))?;
    let length = Duration::from_millis(ms.into());
    for _ in 0..times {
        // SAFETY: plain numbers, for which all zeros are a value.
        let mut effect: libc::ff_effect = unsafe { std::mem::zeroed() };
        effect.type_ = FF_CONSTANT;
        effect.id = -1;
        effect.replay.length = ms;
        effect.u[0] = 0x7fff; // the level, as strong as it goes; no fading in or out
                              // SAFETY: the request is for a struct of this size, which outlives the call.
        if unsafe { libc::ioctl(file.as_raw_fd(), EVIOCSFF as _, &mut effect) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut play = [0u8; evdev::EVENT_SIZE];
        play[16..18].copy_from_slice(&EV_FF.to_ne_bytes());
        play[18..20].copy_from_slice(&(effect.id as u16).to_ne_bytes());
        play[20..24].copy_from_slice(&1i32.to_ne_bytes());
        file.write_all(&play)?;
        std::thread::sleep(length + Duration::from_millis(200));
    }
    Ok(())
}

/// The snapshot to go back to: the newest, or the one before it where that has been done already and
/// still wasn't enough. An id is a number with zeros in front, four digits or more.
fn target(mut ids: Vec<String>, rolled_back_to: Option<&str>) -> Option<String> {
    let number = |id: &str| id.parse::<u64>().ok().filter(|_| id.len() >= 4);
    let limit = rolled_back_to.and_then(number).unwrap_or(u64::MAX);
    ids.retain(|id| number(id).is_some_and(|n| n < limit));
    ids.into_iter().max_by_key(|id| number(id))
}

fn roll_back() -> std::result::Result<(), String> {
    if Process::named("pacman").is_some() {
        return Err("an update is being installed right now".into());
    }
    let info = fs::read_to_string(ROLLED_BACK).unwrap_or_default();
    let info: serde_json::Value = serde_json::from_str(&info).unwrap_or_default();
    let whole = |id: &String| Path::new(SNAPSHOTS).join(id).join("snapshot").is_dir();
    let ids = sys::list(SNAPSHOTS).into_iter().filter(whole).collect();
    let id = target(ids, info["from_snapshot"].as_str()).ok_or("there's no older snapshot to go back to")?;
    println!("steamlingd: rescue: both volume buttons were held, rolling back to snapshot {id}");
    let done = Command::new("steamling-rollback").args(["--yes", "--to", &id]).status();
    match done {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("steamling-rollback: {s}")),
        Err(e) => Err(format!("steamling-rollback: {e}")),
    }
}

pub fn run() -> Result<()> {
    let (started, mut scanned) = (monotonic(), None);
    let (mut buttons, mut hold) = (Buttons::default(), Hold::default());
    loop {
        let now = monotonic();
        // One that's being held when the time is up still counts.
        if now - started >= WINDOW && hold.since.is_none() {
            return Ok(());
        }
        if scanned.is_none_or(|t| now - t >= RESCAN) {
            buttons.scan();
            scanned = Some(now);
        }
        match hold.look(buttons.both(), now) {
            Some(Step::Warn) => buzz(1, 200),
            Some(Step::Go) => {
                buzz(1, 1200);
                if let Err(why) = roll_back() {
                    eprintln!("steamlingd: rescue: {why}; nothing has changed");
                    buzz(3, 200);
                    // Not again for the same press.
                    while buttons.both() {
                        std::thread::sleep(LOOK_EVERY);
                    }
                    hold = Hold::default();
                    continue;
                }
                let _ = Command::new("systemctl").args(["--no-block", "reboot"]).status();
                return Ok(());
            }
            None => {}
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(looks: &[(u64, bool)]) -> Vec<(u64, Step)> {
        let mut hold = Hold::default();
        looks.iter().filter_map(|&(ms, both)| Some((ms, hold.look(both, Duration::from_millis(ms))?))).collect()
    }

    #[test]
    fn it_takes_eight_seconds_with_a_warning_on_the_way() {
        let held: Vec<(u64, bool)> = (0..=40).map(|i| (1000 + i * 200, true)).collect();
        assert_eq!(steps(&held), [(3000, Step::Warn), (9000, Step::Go)]);
    }

    #[test]
    fn letting_go_starts_it_over() {
        let mut looks: Vec<(u64, bool)> = (0..39).map(|i| (i * 200, true)).collect();
        looks.push((7800, false));
        looks.extend((0..39).map(|i| (8000 + i * 200, true)));
        assert_eq!(steps(&looks), [(2000, Step::Warn), (10000, Step::Warn)]);
        assert_eq!(steps(&[(0, false), (9000, false), (9200, true), (10000, true)]), []);
    }

    #[test]
    fn each_time_goes_one_further_back() {
        let ids = || ["0099", "0101", "0100", "factory", "12", "10000"].map(String::from).to_vec();
        assert_eq!(target(ids(), None).as_deref(), Some("10000"));
        assert_eq!(target(ids(), Some("10000")).as_deref(), Some("0101"));
        assert_eq!(target(ids(), Some("0101")).as_deref(), Some("0100"));
        assert_eq!(target(ids(), Some("0099")), None);
        // what it was rolled back to has been cleaned up since
        assert_eq!(target(ids(), Some("0102")).as_deref(), Some("0101"));
        assert_eq!(target(vec!["factory".into()], None), None);
    }

    #[test]
    fn the_effect_is_what_the_kernel_expects() {
        assert_eq!(size_of::<libc::ff_effect>(), 48);
        assert_eq!(std::mem::offset_of!(libc::ff_effect, u), 16);
    }
}
