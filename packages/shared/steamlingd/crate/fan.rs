// fancontrol - the fan curve, run as root. Nothing else takes PWM control of the fan, so without
// this it never spins and the device cooks. /var/lib/steamling/fan-mode is re-read every tick,
// so switching curves is a bare file write with no service restart.
//   steamlingd fancontrol           the curve (steamling-fancontrol.service)
//   steamling-fan-mode [MODE]       prints the saved curve, or saves another
use crate::sys::{self, Result};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MODE_FILE: &str = "/var/lib/steamling/fan-mode";
const MODES: [&str; 3] = ["quiet", "moderate", "performance"];
/// Per-game override, "<pid> <fan> <lavd> <appid>" from steamling-game-launch, and from Governor
/// when a pick is changed while the game runs; "-" = not overridden. The
/// pid IS the game session, so a dead pid means no override and exits need no cleanup step.
pub const GAME_MODE_FILE: &str = "/run/steamling/game-mode";
const TICK: Duration = Duration::from_secs(3);
/// PWM 0-255 against millidegC, highest first; only the thresholds differ per mode.
const SPEEDS: [u32; 8] = [255, 204, 153, 119, 102, 77, 51, 0];
/// A step only drops once the temp is this far (millidegC) below the threshold that chose it, so
/// a temp hovering on a boundary can't start and stop the fan every tick.
const HYST: i64 = 5000;
/// The curves go by the average, but the kernel cuts the GPU's clock as soon as one of its eight
/// sensors reaches its passive trip. So on the performance curve the fan runs at least this fast when
/// it's this close to the trip (millidegC). The other two put quiet first and only go by the average.
/// The CPU's trips don't count: a core gets near one for a moment all the time.
const NEAR_TRIP: [(i64, u32); 3] = [(3000, 255), (6000, 204), (10000, 153)];
/// How many ticks the distance to a trip is averaged over.
const TRIP_TICKS: usize = 3;
/// With no sensor to go by the fan stays as it was for this many ticks, and then runs at full speed.
const BLIND_TICKS: u32 = 5;

fn curve(mode: &str) -> [i64; 8] {
    match mode {
        "performance" => [80000, 75000, 70000, 65000, 60000, 55000, 50000, 0],
        "moderate" => [85000, 80000, 75000, 70000, 65000, 60000, 55000, 0],
        _ => [95000, 85000, 80000, 75000, 70000, 65000, 60000, 0], // quiet (default)
    }
}

/// steamling-fan-mode: the curve is looked at every tick, so saving it is all there is to do.
pub fn mode(args: &[&str]) -> i32 {
    mode_in(args, Path::new(MODE_FILE))
}

fn mode_in(args: &[&str], file: &Path) -> i32 {
    match args {
        [] => {
            let saved = fs::read_to_string(file).unwrap_or_default();
            println!("{}", saved.lines().next().map(str::trim).filter(|m| MODES.contains(m)).unwrap_or(MODES[0]));
            0
        }
        [m] if MODES.contains(m) => match sys::atomic_write(file, &format!("{m}\n")) {
            Ok(()) => {
                println!("fan mode: {m}");
                0
            }
            Err(e) => {
                eprintln!("steamling-fan-mode: cannot write {} (run as root): {e}", file.display());
                1
            }
        },
        _ => {
            eprintln!("usage: steamling-fan-mode [{}]", MODES.join("|"));
            2
        }
    }
}

/// The game's override while its process lives, else the saved mode ("" when there is none).
fn effective(game_mode: Option<&str>, saved: Option<&str>, alive: impl Fn(&str) -> bool) -> String {
    if let Some(line) = game_mode.and_then(|t| t.lines().next()) {
        let mut words = line.split_whitespace();
        if let (Some(pid), Some(mode)) = (words.next(), words.next()) {
            if MODES.contains(&mode) && alive(pid) {
                return mode.to_string();
            }
        }
    }
    saved.and_then(|t| t.lines().next()).unwrap_or("").to_string()
}

/// One tick's speed: the first step whose threshold the temperature is above, held while it's
/// still within HYST of the step that was chosen before (same mode only).
#[derive(Default)]
struct Curve {
    last: Option<(u32, i64)>,
    last_mode: String,
}

impl Curve {
    fn pick(&mut self, mode: &str, temp: i64) -> u32 {
        let temps = curve(mode);
        let (mut speed, mut th) = (0, 0);
        if let Some(i) = temps.iter().position(|&t| temp > t) {
            (speed, th) = (SPEEDS[i], temps[i]);
        }
        // A mode change skips the hold: an ended per-game performance override must not keep its step.
        if let Some((last, last_th)) = self.last {
            if mode == self.last_mode && speed < last && temp >= last_th - HYST {
                (speed, th) = (last, last_th);
            }
        }
        self.last = Some((speed, th));
        self.last_mode = mode.to_string();
        speed
    }
}

/// The slowest the fan may run for the sensor closest to its trip, with the curve's hold.
#[derive(Default)]
struct NearTrip {
    left: VecDeque<i64>,
    last: Option<(i64, u32)>,
}

impl NearTrip {
    fn pick(&mut self, left: Option<i64>) -> u32 {
        let Some(left) = left else { return 0 };
        self.left.push_back(left);
        if self.left.len() > TRIP_TICKS {
            self.left.pop_front();
        }
        let left = self.left.iter().sum::<i64>() / self.left.len() as i64;
        let now = NEAR_TRIP.into_iter().find(|&(near, _)| left <= near);
        self.last = match (now, self.last) {
            (now, Some((near, speed))) if now.is_none_or(|(_, s)| s < speed) && left <= near + HYST => {
                Some((near, speed))
            }
            (now, _) => now,
        };
        self.last.map_or(0, |(_, speed)| speed)
    }
}

/// The fan's speed for a mode, the mean temperature and how far the GPU is from its trip.
#[derive(Default)]
struct Fan {
    curve: Curve,
    near_trip: NearTrip,
    speed: u32,
    /// Ticks in a row without a temperature.
    blind: u32,
}

impl Fan {
    /// One tick's speed. No sensor that can be read isn't a cold handheld.
    fn tick(&mut self, mode: &str, heat: Option<(i64, Option<i64>)>) -> u32 {
        match heat {
            Some((mean, left)) => (self.blind, self.speed) = (0, self.pick(mode, mean, left)),
            None if self.blind == BLIND_TICKS => self.speed = SPEEDS[0],
            None => {
                self.blind += 1;
                if self.blind == BLIND_TICKS {
                    println!("steamlingd fancontrol: no temperature can be read, running at full speed");
                }
            }
        }
        self.speed
    }

    fn pick(&mut self, mode: &str, mean: i64, left: Option<i64>) -> u32 {
        let speed = self.curve.pick(mode, mean);
        if mode != "performance" {
            self.near_trip = NearTrip::default();
            return speed;
        }
        speed.max(self.near_trip.pick(left))
    }
}

struct Sensor {
    temp: PathBuf,
    /// Where the GPU starts slowing down for this sensor: its lowest passive trip. None for the CPU's.
    trip: Option<i64>,
}

fn number(path: impl AsRef<Path>) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// The CPU's and GPU's thermal zones; sm8550 names its GPU zones gpuss-N-thermal.
fn sensors(thermal: &str) -> Vec<Sensor> {
    let trip = |zone: &Path| {
        let passive = |i: &usize| sys::read_or(zone.join(format!("trip_point_{i}_type")), "") == "passive";
        let trips = (0..).take_while(|i| zone.join(format!("trip_point_{i}_type")).exists());
        trips.filter(passive).filter_map(|i| number(zone.join(format!("trip_point_{i}_temp")))).filter(|&t| t > 0).min()
    };
    let sensor = |zone: PathBuf| {
        let kind = sys::read_or(zone.join("type"), "");
        let gpu = kind.starts_with("gpu");
        (gpu || kind.starts_with("cpu"))
            .then(|| Sensor { temp: zone.join("temp"), trip: if gpu { trip(&zone) } else { None } })
    };
    sys::list_paths(thermal, |n| n.starts_with("thermal_zone")).into_iter().filter_map(sensor).collect()
}

/// The mean of the readable sensors, and how far the one closest to its trip is from it, both in
/// millidegC. None if none can be read.
fn read(sensors: &[Sensor]) -> Option<(i64, Option<i64>)> {
    let temps: Vec<(i64, Option<i64>)> = sensors.iter().filter_map(|s| Some((number(&s.temp)?, s.trip))).collect();
    let mean = temps.iter().map(|(temp, _)| temp).sum::<i64>().checked_div(temps.len() as i64)?;
    Some((mean, temps.iter().filter_map(|(temp, trip)| Some((*trip)? - temp)).min()))
}

fn pid_alive(pid: &str) -> bool {
    !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) && Path::new("/proc").join(pid).is_dir()
}

pub fn run() -> Result<()> {
    let Some(pwm) = sys::list("/sys/class/hwmon")
        .into_iter()
        .map(|h| Path::new("/sys/class/hwmon").join(h).join("pwm1"))
        .find(|p| p.exists())
    else {
        println!("steamlingd fancontrol: no hwmon pwm1 fan found, exiting");
        return Ok(());
    };
    let sensors = sensors("/sys/devices/virtual/thermal");
    if sensors.is_empty() {
        println!("steamlingd fancontrol: no cpu/gpu thermal zones, exiting");
        return Ok(());
    }
    // pwm1_enable: 1 = manual. pwm-fan's 3 is manual AND drops the fan supply at duty 0 and across
    // suspend; other hwmon drivers read 2+ as automatic, so only pwmfan gets 3.
    let dir = pwm.parent().unwrap_or(Path::new("/"));
    let manual = if sys::read_or(dir.join("name"), "") == "pwmfan" { "3" } else { "1" };
    let enable = dir.join("pwm1_enable");
    if enable.exists() {
        let _ = fs::write(&enable, manual);
    }
    sys::catch_stop();
    let (mut fan, mut last) = (Fan::default(), None);
    while !sys::stopping() {
        let game = fs::read_to_string(GAME_MODE_FILE).ok();
        let saved = fs::read_to_string(MODE_FILE).ok();
        let mode = effective(game.as_deref(), saved.as_deref(), pid_alive);
        let speed = fan.tick(&mode, read(&sensors));
        // Only a speed that went in counts as set, so a write that fails is tried again next tick.
        if last != Some(speed) && fs::write(&pwm, format!("{speed}\n")).is_ok() {
            last = Some(speed);
        }
        sys::sleep_unless_stopped(TICK);
    }
    // Stopped, this leaves the fan at full speed, since nothing else will turn it up once the
    // device heats. pwm1_enable 0 is no way out: the hwmon ABI calls it full speed, but pwm-fan,
    // the driver behind every fan Steamling supports, switches the fan off. A shutdown leaves the
    // fan as it is, so powering off doesn't spin it up for its last second.
    let state = std::process::Command::new("systemctl")
        .arg("is-system-running")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    if state != "stopping" {
        let _ = fs::write(&pwm, "255\n");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_is_saved() {
        let dir = std::env::temp_dir().join(format!("steamlingd-fan-mode-{}", std::process::id()));
        let file = dir.join("fan-mode");
        assert_eq!(mode_in(&["moderate"], &file), 0);
        assert_eq!(fs::read_to_string(&file).unwrap(), "moderate\n");
        assert_eq!((mode_in(&[], &file), mode_in(&["loud"], &file)), (0, 2));
        assert_eq!(fs::read_to_string(&file).unwrap(), "moderate\n");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn steps_and_modes() {
        let mut c = Curve::default();
        assert_eq!(c.pick("", 59000), 0);
        assert_eq!(c.pick("", 61000), 51);
        assert_eq!(c.pick("", 96000), 255);
        for (mode, speed) in [("performance", 102), ("moderate", 77), ("unknown", 51)] {
            assert_eq!(Curve::default().pick(mode, 61000), speed, "{mode}");
        }
    }

    #[test]
    fn hysteresis_holds_a_step_until_well_below_it() {
        let mut c = Curve::default();
        assert_eq!(c.pick("", 81000), 153); // above 80000
        assert_eq!(c.pick("", 78000), 153); // under it, within 5000
        assert_eq!(c.pick("", 75500), 153);
        assert_eq!(c.pick("", 74000), 102); // 5000+ below: drops to the step for 74000
                                            // a mode change skips the hold
        let mut m = Curve::default();
        m.pick("performance", 81000);
        assert_eq!(m.pick("", 79000), 119);
    }

    #[test]
    fn the_fan_speeds_up_near_a_trip() {
        let settle = |n: &mut NearTrip, left: i64| (0..TRIP_TICKS).map(|_| n.pick(Some(left))).last().unwrap();
        let mut n = NearTrip::default();
        assert_eq!(settle(&mut n, 30000), 0);
        assert_eq!(settle(&mut n, 10001), 0);
        assert_eq!(settle(&mut n, 10000), 153);
        assert_eq!(settle(&mut n, 6000), 204);
        assert_eq!(settle(&mut n, 3000), 255);
        assert_eq!(settle(&mut n, -2000), 255);
        // held until 5 degrees past the step that chose it, then the step for that distance
        assert_eq!(settle(&mut n, 8000), 255);
        assert_eq!(settle(&mut n, 8001), 153);
        assert_eq!(settle(&mut n, 15000), 153);
        assert_eq!(settle(&mut n, 15001), 0);
        // a sensor without a trip asks for nothing
        assert_eq!(NearTrip::default().pick(None), 0);
    }

    #[test]
    fn only_the_performance_curve_watches_the_trip() {
        let mut fan = Fan::default();
        for (mode, speed) in [("quiet", 77), ("", 77), ("moderate", 102), ("performance", 153), ("quiet", 77)] {
            assert_eq!(fan.pick(mode, 66000, Some(8000)), speed, "{mode}");
        }
    }

    #[test]
    fn one_hot_moment_is_not_near_a_trip() {
        let mut n = NearTrip::default();
        for left in [25000, 25000, 25000, 4000, 25000, 25000] {
            assert_eq!(n.pick(Some(left)), 0, "{left}");
        }
    }

    #[test]
    fn sensors_come_with_the_trip_the_chip_slows_down_at() {
        let t = std::env::temp_dir().join(format!("steamlingd-fan-{}", std::process::id()));
        let zone = |n: u32, kind: &str, temp: &str, trips: &[(&str, &str)]| {
            let dir = t.join(format!("thermal_zone{n}"));
            fs::create_dir_all(&dir).unwrap();
            let write = |name: &str, value: &str| fs::write(dir.join(name), format!("{value}\n")).unwrap();
            write("type", kind);
            write("temp", temp);
            for (i, (kind, temp)) in trips.iter().enumerate() {
                write(&format!("trip_point_{i}_type"), kind);
                write(&format!("trip_point_{i}_temp"), temp);
            }
        };
        zone(0, "cpu0-thermal", "70000", &[("passive", "90000"), ("passive", "95000"), ("critical", "110000")]);
        zone(1, "gpuss-3-thermal", "80000", &[("hot", "90000"), ("passive", "85000"), ("critical", "110000")]);
        zone(2, "cpuss0-thermal", "72000", &[("hot", "115000"), ("critical", "125000")]);
        zone(3, "video-thermal", "84000", &[("passive", "85000")]);
        zone(4, "gpuss-4-thermal", "", &[("passive", "85000")]); // a sensor that can't be read now
        let found = sensors(t.to_str().unwrap());
        assert_eq!(found.len(), 4);
        let mut trips: Vec<_> = found.iter().map(|s| s.trip).collect();
        trips.sort();
        assert_eq!(trips, [None, None, Some(85000), Some(85000)]);
        assert_eq!(read(&found), Some((74000, Some(5000))));
        assert_eq!((read(&found[3..]), read(&[])), (None, None));
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn no_temperature_is_not_a_cold_one() {
        let mut fan = Fan::default();
        assert_eq!(fan.tick("", Some((76000, None))), 119);
        // it stays as it was, as after waking up, when the sensors may take a moment
        assert!((1..BLIND_TICKS).all(|_| fan.tick("", None) == 119));
        assert_eq!(fan.tick("", Some((76000, None))), 119);
        // for good, it's full speed
        assert!((0..BLIND_TICKS).all(|_| fan.tick("", None) == 119));
        assert_eq!((fan.tick("", None), fan.tick("", None)), (255, 255));
        assert_eq!(fan.tick("", Some((50000, None))), 0);
    }

    #[test]
    fn a_game_override_counts_while_its_process_lives() {
        let alive = |p: &str| p == "42";
        assert_eq!(effective(Some("42 performance autopilot\n"), Some("quiet\n"), alive), "performance");
        assert_eq!(effective(Some("41 performance -\n"), Some("moderate\n"), alive), "moderate");
        for line in ["42 - balanced\n", "42\n", "42 loud -\n", ""] {
            assert_eq!(effective(Some(line), Some("moderate"), alive), "moderate", "{line}");
        }
        assert_eq!(effective(None, None, alive), "");
    }

    #[test]
    fn a_new_mode_brings_its_own_thresholds() {
        let mut curve = Curve::default();
        // 102 in both, from 60 °C in the first and from 70 °C in the second
        assert_eq!(curve.pick("performance", 62000), 102);
        assert_eq!(curve.pick("quiet", 71000), 102);
        assert_eq!(curve.pick("quiet", 66000), 102);
        assert_eq!(curve.pick("quiet", 64000), 51);
    }
}
