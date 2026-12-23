// steamling-gamepad-calibration-restore: the gamepad driver comes back at its compiled-in defaults
// every boot, so this replays the calibration Governor saved, then Governor's stick response on top.
// Governor runs it with --tuning after a change, so the maths has one home.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CONF: &str = "/etc/steamling/gamepad-calibration.conf";
const TUNING: &str = "/etc/steamling/gamepad-tuning.conf";
/// Probe-time values for Governor's Reset; per board (devicetree overrides at probe).
const DEFAULTS: &str = "/run/steamling/gamepad-calibration.defaults";

/// The parameters of a driver that can be calibrated.
fn driver(modules: &Path) -> Option<PathBuf> {
    crate::sys::list(modules)
        .into_iter()
        .map(|m| modules.join(m).join("parameters"))
        .find(|p| p.join("axis_leftx_max").exists() && p.join("update_params").exists())
}

/// key=number lines, in order, as Governor reads them: a comment or a value that isn't a number is
/// skipped. Plain parameter names only: a key with a path in it would write anywhere root can.
fn values(text: &str) -> Vec<(String, i64)> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            let (k, v) = (k.trim(), v.trim());
            let plain = !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !plain {
                if !k.starts_with('#') {
                    eprintln!("ignoring malformed key {k}");
                }
                return None;
            }
            v.parse().ok().map(|n| (k.to_string(), n))
        })
        .collect()
}

fn read(path: &Path) -> Vec<(String, i64)> {
    fs::read_to_string(path).map(|t| values(&t)).unwrap_or_default()
}

fn save_defaults(params: &Path, path: &Path) -> std::io::Result<()> {
    let kept = |n: &str| {
        (n.starts_with("axis_") || n.starts_with("trigger_"))
            && ["_max", "_min", "_center", "_deadzone", "_antideadzone"].iter().any(|s| n.ends_with(s))
    };
    let text: String = crate::sys::list(params)
        .iter()
        .filter(|n| kept(n))
        .filter_map(|n| Some(format!("{n}={}\n", crate::sys::read(params.join(n)).ok()?)))
        .collect();
    crate::sys::atomic_write(path, &text)
}

/// The stick response: a bigger or smaller dead zone round the centre, and full tilt reached before
/// the stick hits its edge, in percent of `base` (the saved calibration, else the boot-time defaults).
/// Scaled from those, never from the live value, so a second run can't compound it.
fn tuned(tuning: &[(String, i64)], base: &HashMap<String, i64>) -> Vec<(String, i64)> {
    let setting = |key: String, allowed: &[i64]| {
        tuning.iter().rev().find(|(k, _)| *k == key).map(|&(_, v)| v).filter(|v| allowed.contains(v)).unwrap_or(100)
    };
    let mut out = Vec::new();
    for stick in ["left", "right"] {
        let dead = setting(format!("{stick}_deadzone"), &[50, 75, 100, 150, 200, 300]);
        let outer = setting(format!("{stick}_outer"), &[100, 95, 90, 85, 80]);
        for axis in ["x", "y"] {
            for (part, percent) in [("deadzone", dead), ("antideadzone", dead), ("max", outer), ("min", outer)] {
                let key = format!("axis_{stick}{axis}_{part}");
                if let Some(v) = base.get(&key) {
                    out.push((key, v * percent / 100));
                }
            }
        }
    }
    out
}

/// Writes the parameters the driver has; true if any took.
fn write(params: &Path, values: &[(String, i64)]) -> bool {
    let mut any = false;
    for (key, value) in values {
        let path = params.join(key);
        if !path.exists() {
            eprintln!("unknown parameter {key}, skipped");
        } else if let Err(e) = fs::write(&path, value.to_string()) {
            eprintln!("failed to write {key}: {e}");
        } else {
            any = true;
        }
    }
    any
}

fn restore(params: &Path, conf: &Path, tuning: &Path, defaults: &Path, tuning_only: bool) -> std::io::Result<()> {
    // Only once per boot: a second run must not record calibrated values as the driver's own.
    if !defaults.exists() {
        save_defaults(params, defaults)?;
    }
    let saved = read(conf);
    let mut wrote = !tuning_only && write(params, &saved);
    let mut base: HashMap<String, i64> = read(defaults).into_iter().collect();
    base.extend(saved);
    let live = |k: &str| crate::sys::read(params.join(k)).ok().and_then(|v| v.parse::<i64>().ok());
    let changed: Vec<_> = tuned(&read(tuning), &base).into_iter().filter(|(k, v)| live(k) != Some(*v)).collect();
    wrote |= write(params, &changed);
    // The driver only picks up the new values when told to re-read them.
    if wrote {
        fs::write(params.join("update_params"), "1")?;
    }
    Ok(())
}

pub fn run(args: &[&str]) -> i32 {
    let tuning_only = args == ["--tuning"];
    // A gamepad driver built as a module loads on device probe, so the parameters can appear after
    // this unit is ordered to run. InputPlumber waits on it, so it looks often; 10 s at most.
    let mut params = driver(Path::new("/sys/module"));
    for _ in 0..if tuning_only { 0 } else { 200 } {
        if params.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        params = driver(Path::new("/sys/module"));
    }
    let Some(params) = params else {
        eprintln!("no calibratable gamepad driver found, calibration not applied");
        return tuning_only as i32;
    };
    match restore(&params, Path::new(CONF), Path::new(TUNING), Path::new(DEFAULTS), tuning_only) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("steamling-gamepad-calibration-restore: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pad(PathBuf);

    impl Pad {
        fn new(name: &str) -> Pad {
            let d = std::env::temp_dir().join(format!("steamlingd-pad-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            let p = d.join("module/rsinput/parameters");
            fs::create_dir_all(&p).unwrap();
            fs::create_dir_all(d.join("module/other/parameters")).unwrap();
            for (k, v) in [
                ("axis_leftx_max", 1000),
                ("axis_leftx_min", -1000),
                ("axis_leftx_deadzone", 100),
                ("axis_leftx_antideadzone", 80),
                ("axis_leftx_center", 3),
                ("trigger_left_max", 900),
                ("debug", 1),
                ("update_params", 0),
            ] {
                fs::write(p.join(k), v.to_string()).unwrap();
            }
            Pad(d)
        }
        fn file(&self, name: &str, text: &str) {
            fs::write(self.0.join(name), text).unwrap();
        }
        fn run(&self, tuning_only: bool) {
            let params = driver(&self.0.join("module")).unwrap();
            fs::write(params.join("update_params"), "0").unwrap();
            restore(&params, &self.0.join("conf"), &self.0.join("tuning"), &self.0.join("defaults"), tuning_only)
                .unwrap();
        }
        fn get(&self, key: &str) -> i64 {
            crate::sys::read_int(self.0.join("module/rsinput/parameters").join(key), i64::MIN)
        }
    }

    impl Drop for Pad {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn replays_the_calibration_and_the_stick_response() {
        let p = Pad::new("replay");
        p.file(
            "conf",
            "# Written by Governor\naxis_leftx_max=1200\n../../evil=1\ntrigger_left_max=850\nnope=3\nbad=x\n",
        );
        p.file("tuning", "left_deadzone=150\nleft_outer=90\nright_deadzone=9999\n");
        p.run(false);
        assert_eq!((p.get("axis_leftx_max"), p.get("axis_leftx_min")), (1080, -900));
        assert_eq!((p.get("axis_leftx_deadzone"), p.get("axis_leftx_antideadzone")), (150, 120));
        assert_eq!((p.get("trigger_left_max"), p.get("update_params"), p.get("axis_leftx_center")), (850, 1, 3));
        // a second run scales the same base, and the defaults stay what the driver came up with
        p.run(false);
        assert_eq!(p.get("axis_leftx_max"), 1080);
        let defaults = fs::read_to_string(p.0.join("defaults")).unwrap();
        assert!(defaults.contains("axis_leftx_max=1000\n") && !defaults.contains("debug"));
    }

    #[test]
    fn back_to_neutral_restores_the_base() {
        let p = Pad::new("neutral");
        p.file("tuning", "left_deadzone=200\nleft_outer=80\n");
        p.run(true);
        assert_eq!((p.get("axis_leftx_deadzone"), p.get("axis_leftx_max")), (200, 800));
        p.file("tuning", "left_deadzone=100\nleft_outer=100\n");
        p.run(true);
        assert_eq!((p.get("axis_leftx_deadzone"), p.get("axis_leftx_max"), p.get("update_params")), (100, 1000, 1));
        // nothing to change, so the driver isn't told to re-read
        p.run(true);
        assert_eq!(p.get("update_params"), 0);
    }

    #[test]
    fn tuning_alone_leaves_the_rest_of_the_calibration() {
        // Governor shows a new calibration before it is saved: the saved triggers must not come back
        let p = Pad::new("alone");
        p.file("conf", "trigger_left_max=850\n");
        p.run(true);
        assert_eq!(p.get("trigger_left_max"), 900);
    }
}
