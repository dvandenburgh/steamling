// fancontrol - the fan curve, run as root. Nothing else takes PWM control of the fan, so without
// this it never spins and the device cooks. /var/lib/steamling/fan-mode is re-read every tick,
// so switching curves is a bare file write with no service restart.
use crate::sys::{self, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MODE_FILE: &str = "/var/lib/steamling/fan-mode";
/// Per-game override, "<pid> <fan> <lavd>" from steamling-game-launch; "-" = not overridden. The
/// pid IS the game session, so a dead pid means no override and exits need no cleanup step.
pub const GAME_MODE_FILE: &str = "/run/steamling/game-mode";
const TICK: Duration = Duration::from_secs(3);
/// PWM 0-255 against millidegC, highest first; only the thresholds differ per mode.
const SPEEDS: [u32; 8] = [255, 204, 153, 119, 102, 77, 51, 0];
/// A step only drops once the temp is this far (millidegC) below the threshold that chose it, so
/// a temp hovering on a boundary can't start and stop the fan every tick.
const HYST: i64 = 5000;

fn curve(mode: &str) -> [i64; 8] {
    match mode {
        "performance" => [80000, 75000, 70000, 65000, 60000, 55000, 50000, 0],
        "moderate" => [85000, 80000, 75000, 70000, 65000, 60000, 55000, 0],
        _ => [95000, 85000, 80000, 75000, 70000, 65000, 60000, 0], // quiet (default)
    }
}

/// The game's override while its process lives, else the saved mode ("" when there is none).
pub fn effective(game_mode: Option<&str>, saved: Option<&str>, alive: impl Fn(&str) -> bool, field: usize) -> String {
    if let Some(line) = game_mode.and_then(|t| t.lines().next()) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let Some(pid) = words.first() {
            let value = words.get(field).copied().unwrap_or("");
            if value != "-" && alive(pid) {
                return value.to_string();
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
    fn pick(&mut self, mode: &str, temp: i64) -> (u32, bool) {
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
        let changed = self.last.map(|(s, _)| s) != Some(speed);
        if changed {
            self.last = Some((speed, th));
        }
        self.last_mode = mode.to_string();
        (speed, changed)
    }
}

/// The mean of the readable sensors in millidegC, 0 if none.
fn average(sensors: &[PathBuf]) -> i64 {
    let temps: Vec<i64> = sensors.iter().filter_map(|s| fs::read_to_string(s).ok()?.trim().parse().ok()).collect();
    if temps.is_empty() {
        0
    } else {
        temps.iter().sum::<i64>() / temps.len() as i64
    }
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
    // gpu*: sm8550 names its GPU zones gpuss-N-thermal.
    let sensors: Vec<PathBuf> = sys::list_paths("/sys/devices/virtual/thermal", |n| n.starts_with("thermal_zone"))
        .into_iter()
        .filter(|z| {
            sys::read_or(z.join("type"), "").starts_with("cpu") || sys::read_or(z.join("type"), "").starts_with("gpu")
        })
        .map(|z| z.join("temp"))
        .collect();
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
    let mut curve = Curve::default();
    while !sys::stopping() {
        let game = fs::read_to_string(GAME_MODE_FILE).ok();
        let saved = fs::read_to_string(MODE_FILE).ok();
        let mode = effective(game.as_deref(), saved.as_deref(), pid_alive, 1);
        let (speed, changed) = curve.pick(&mode, average(&sensors));
        if changed {
            let _ = fs::write(&pwm, format!("{speed}\n"));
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
    fn steps_and_modes() {
        let mut c = Curve::default();
        assert_eq!(c.pick("", 59000), (0, true));
        assert_eq!(c.pick("", 61000), (51, true));
        assert_eq!(c.pick("", 96000), (255, true));
        let mut p = Curve::default();
        assert_eq!(p.pick("performance", 61000), (102, true));
        assert_eq!(p.pick("moderate", 61000), (77, true));
        assert_eq!(p.pick("unknown", 61000), (51, true));
    }

    #[test]
    fn hysteresis_holds_a_step_until_well_below_it() {
        let mut c = Curve::default();
        assert_eq!(c.pick("", 81000), (153, true)); // above 80000
        assert_eq!(c.pick("", 78000), (153, false)); // under it, within 5000
        assert_eq!(c.pick("", 75500), (153, false));
        assert_eq!(c.pick("", 74000), (102, true)); // 5000+ below: drops to the step for 74000
                                                    // a mode change skips the hold
        let mut m = Curve::default();
        m.pick("performance", 81000);
        assert_eq!(m.pick("", 79000), (119, true));
    }

    #[test]
    fn a_game_override_counts_while_its_process_lives() {
        let alive = |p: &str| p == "42";
        assert_eq!(effective(Some("42 performance autopilot\n"), Some("quiet\n"), alive, 1), "performance");
        assert_eq!(effective(Some("42 performance powersave\n"), None, alive, 2), "powersave");
        assert_eq!(effective(Some("41 performance -\n"), Some("moderate\n"), alive, 1), "moderate");
        assert_eq!(effective(Some("42 - balanced\n"), Some("moderate"), alive, 1), "moderate");
        assert_eq!(effective(Some("42\n"), Some("moderate"), alive, 1), "");
        assert_eq!(effective(None, None, alive, 1), "");
    }
}
