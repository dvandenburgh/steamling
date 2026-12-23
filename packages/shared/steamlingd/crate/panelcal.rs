// SPDX-License-Identifier: GPL-2.0
// Copyright (C) 2026-present ROCKNIX (https://github.com/ROCKNIX)
//
// steamling-panel-calibration - trim a DSI panel's refresh rate to its nominal value through the
// panel driver's frame_len_<rate> attributes (the RP6's), and keep the result.
// Panels leave the factory a little fast or slow; emulators that pace to the display then drift
// against their audio. The measuring loop is ROCKNIX's rocknix-panel-calibration.
//
//   steamling-panel-calibration status    JSON: available, the rates, current and saved values
//   steamling-panel-calibration run       calibrate the mode the panel is running now, then save
//   steamling-panel-calibration restore   write the saved values (boot, steamling-panel-calibration.service)
//   steamling-panel-calibration reset     put the driver's own values back and forget the saved ones
//
// The conf keeps frame_len_<rate> (applied at boot) and default_frame_len_<rate>, the value the
// driver had before the first calibration, so a reset needs no reboot.
// Only the running mode is calibrated: game mode owns the display, so the mode is not switched.
use crate::sys;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CONF: &str = "/etc/steamling/panel-calibration.conf";
const DEVICES: &str = "/sys/bus/mipi-dsi/devices";
/// The built-in panel's DRM connector. A dock's display is DP-N, so it is never measured by mistake.
const PANEL_CONNECTOR: &str = "DSI-1";
const STEP: i64 = 4;

fn panel(devices: &Path) -> Option<PathBuf> {
    sys::list(devices).into_iter().map(|n| devices.join(n)).find(|d| !rates(d).is_empty())
}

fn rates(dev: &Path) -> Vec<i64> {
    let mut out: Vec<i64> = sys::list(dev).iter().filter_map(|n| n.strip_prefix("frame_len_")?.parse().ok()).collect();
    out.sort();
    out
}

fn attr(dev: &Path, rate: i64) -> PathBuf {
    dev.join(format!("frame_len_{rate}"))
}

/// A number as the kernel prints it, decimal or 0x hex.
fn number(s: &str) -> Option<i64> {
    let s = s.trim();
    s.strip_prefix("0x").map_or_else(|| s.parse().ok(), |hex| i64::from_str_radix(hex, 16).ok())
}

fn read_attr(dev: &Path, rate: i64) -> io::Result<i64> {
    number(&sys::read(attr(dev, rate))?).ok_or_else(|| io::Error::other("not a number"))
}

type Saved = BTreeMap<String, i64>;

fn load(conf: &Path) -> Saved {
    fs::read_to_string(conf)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (k, v) = l.trim().split_once('=')?;
            (k.contains("frame_len_") && !k.starts_with('#')).then_some(())?;
            Some((k.to_string(), number(v)?))
        })
        .collect()
}

/// (rate, value) for the keys restore writes.
fn applied(saved: &Saved) -> Vec<(i64, i64)> {
    let mut out: Vec<_> =
        saved.iter().filter_map(|(k, &v)| Some((k.strip_prefix("frame_len_")?.parse().ok()?, v))).collect();
    out.sort();
    out
}

fn store(conf: &Path, saved: &Saved) -> io::Result<()> {
    let mut text = "# steamling-panel-calibration: measured frame lengths, written to the panel at boot\n".to_string();
    for (k, v) in saved {
        text += &format!("{k}={v}\n");
    }
    sys::atomic_write(conf, &text)
}

fn write_all(dev: &Path, values: &[(i64, i64)]) {
    for (rate, value) in values {
        if let Err(e) = fs::write(attr(dev, *rate), value.to_string()) {
            eprintln!("steamling-panel-calibration: frame_len_{rate}={value}: {e}");
        }
    }
}

// ------------------------------------------------------------------------------ the display

const fn drm_iowr<T>(nr: u64) -> u64 {
    (3 << 30) | ((std::mem::size_of::<T>() as u64) << 16) | (0x64 << 8) | nr
}

#[repr(C)]
struct WaitVblank {
    kind: u32,
    sequence: u32,
    sec: i64,
    usec: i64,
}

#[repr(C)]
#[derive(Default)]
struct GetResources {
    fbs: u64,
    crtcs: u64,
    connectors: u64,
    encoders: u64,
    count_fbs: u32,
    count_crtcs: u32,
    count_connectors: u32,
    count_encoders: u32,
    limits: [u32; 4],
}

#[repr(C)]
#[derive(Default)]
struct GetEncoder {
    encoder: u32,
    kind: u32,
    crtc: u32,
    possible: [u32; 2],
}

#[repr(C)]
#[derive(Default)]
struct GetConnector {
    encoders: u64,
    modes: u64,
    props: u64,
    prop_values: u64,
    count_modes: u32,
    count_props: u32,
    count_encoders: u32,
    encoder: u32,
    connector: u32,
    rest: [u32; 7],
}

/// struct drm_mode_modeinfo's size.
const MODEINFO: usize = 68;

fn ioctl<T>(card: &File, nr: u64, arg: &mut T) -> io::Result<()> {
    // SAFETY: arg is the struct this ioctl number was built for, and any pointers in it are to
    // buffers of the sizes the struct says.
    if unsafe { libc::ioctl(card.as_raw_fd(), drm_iowr::<T>(nr) as _, arg as *mut T) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Waits for the pipe's next vertical blank; when it came, in seconds.
fn wait(card: &File, pipe: u32) -> io::Result<f64> {
    let mut v = WaitVblank { kind: 1 | pipe << 1, sequence: 1, sec: 0, usec: 0 };
    ioctl(card, 0x3a, &mut v)?;
    Ok(v.sec as f64 + v.usec as f64 / 1e6)
}

fn open(card: &str) -> io::Result<File> {
    fs::OpenOptions::new().read(true).write(true).open(Path::new("/dev/dri").join(card))
}

fn panel_connectors() -> Vec<String> {
    sys::list("/sys/class/drm")
        .into_iter()
        .filter(|n| n.starts_with("card") && n.ends_with(&format!("-{PANEL_CONNECTOR}")))
        .collect()
}

/// The CRTC index driving a connector, so a docked handheld measures its own panel and not the TV.
fn connector_pipe(name: &str) -> io::Result<(File, u32)> {
    let id = sys::read_int(format!("/sys/class/drm/{name}/connector_id"), 0) as u32;
    let card = open(name.split('-').next().unwrap_or(name))?;
    // One mode slot: with none the kernel would reprobe the connector.
    let mut mode = [0u8; MODEINFO];
    let mut c = GetConnector { modes: mode.as_mut_ptr() as u64, count_modes: 1, connector: id, ..Default::default() };
    ioctl(&card, 0xa7, &mut c)?;
    let mut e = GetEncoder { encoder: c.encoder, ..Default::default() };
    ioctl(&card, 0xa6, &mut e)?;
    let mut r = GetResources::default();
    ioctl(&card, 0xa0, &mut r)?;
    let mut crtcs = vec![0u32; r.count_crtcs as usize];
    let mut r = GetResources { crtcs: crtcs.as_mut_ptr() as u64, count_crtcs: r.count_crtcs, ..Default::default() };
    ioctl(&card, 0xa0, &mut r)?;
    let pipe =
        crtcs.iter().position(|&c| c != 0 && c == e.crtc).ok_or_else(|| io::Error::other("connector off"))? as u32;
    wait(&card, pipe)?;
    Ok((card, pipe))
}

fn find_crtc() -> Result<(File, u32), String> {
    let connectors = panel_connectors();
    if let Some(found) = connectors.iter().find_map(|n| connector_pipe(n).ok()) {
        return Ok(found);
    }
    // The panel is there but drives no pipe: game mode moved to a dock's display and turned the
    // built-in screen off. The first pipe that ticks would then be the TV, which no frame length on
    // the panel can bring to its rate.
    if !connectors.is_empty() {
        return Err("the built-in screen is off; undock to calibrate it".into());
    }
    for name in sys::list("/dev/dri").into_iter().filter(|n| n.starts_with("card")) {
        let Ok(card) = open(&name) else { continue };
        if let Some(pipe) = (0..8).find(|&p| wait(&card, p).is_ok()) {
            return Ok((card, pipe));
        }
    }
    Err("no active display".into())
}

fn measure(card: &File, pipe: u32) -> io::Result<f64> {
    let end = sys::monotonic() + Duration::from_millis(500);
    let first = wait(card, pipe)?;
    let (mut last, mut frames) = (first, 0);
    while sys::monotonic() < end || frames == 0 {
        last = wait(card, pipe)?;
        frames += 1;
    }
    Ok(frames as f64 / (last - first))
}

// ------------------------------------------------------------------------------ calibrating

struct Calibrated {
    from: i64,
    to: i64,
    before: f64,
    after: f64,
}

/// Nudges the frame length until the measured rate settles just at or above the nominal one. The
/// panel's own value goes back if it never does. `now` and `sleep` are the clock.
fn calibrate(
    rate: i64,
    start: i64,
    mut write: impl FnMut(i64) -> io::Result<()>,
    mut measure: impl FnMut() -> io::Result<f64>,
    now: impl Fn() -> Duration,
) -> Option<Calibrated> {
    // How far above nominal a calibrated rate may land, and the error that takes a double step.
    let (tolerance, big_error) = if rate == 60 { (0.05, 0.1) } else { (0.2, 0.4) };
    let mut attempt = || -> io::Result<Option<Calibrated>> {
        let before = measure()?;
        let deadline = now() + Duration::from_secs(60);
        let mut adjust_until = now() + Duration::from_secs(15);
        let mut value = start.div_euclid(STEP) * STEP;
        write(value)?;
        while now() < deadline {
            let delta = measure()? - rate as f64;
            let settled = (0.0..=tolerance).contains(&delta);
            if now() < adjust_until {
                if !settled {
                    let step = if delta.abs() < big_error { STEP } else { 2 * STEP };
                    value += if delta > 0.0 { step } else { -step };
                    write(value)?;
                }
            } else if settled {
                return Ok(Some(Calibrated { from: start, to: value, before, after: rate as f64 + delta }));
            } else {
                adjust_until = now() + Duration::from_millis(3750);
            }
        }
        Ok(None)
    };
    let done = attempt().ok().flatten();
    if done.is_none() {
        let _ = write(start);
    }
    done
}

fn run_calibration(dev: &Path, conf: &Path) -> Result<Value, String> {
    // SAFETY: sets this process's own scheduling; the parameter struct is fully initialised.
    unsafe { libc::sched_setscheduler(0, libc::SCHED_FIFO, &libc::sched_param { sched_priority: 10 }) };
    let (card, pipe) = find_crtc()?;
    let text = |e: io::Error| e.to_string();
    let measured = measure(&card, pipe).map_err(text)?;
    let rate = rates(dev)
        .into_iter()
        .min_by(|a, b| (*a as f64 - measured).abs().total_cmp(&(*b as f64 - measured).abs()))
        .ok_or("the panel has no frame lengths")?;
    if (rate as f64 - measured).abs() > 5.0 {
        return Err(format!("running at {measured:.2} Hz, no frame_len for it"));
    }
    let start = read_attr(dev, rate).map_err(text)?;
    let set = |v: i64| {
        fs::write(attr(dev, rate), v.to_string())?;
        std::thread::sleep(Duration::from_millis(500));
        Ok(())
    };
    let c = calibrate(rate, start, set, || measure(&card, pipe), sys::monotonic)
        .ok_or_else(|| format!("{rate} Hz: no stable value in range"))?;
    let mut saved = load(conf);
    saved.entry(format!("default_frame_len_{rate}")).or_insert(c.from);
    saved.insert(format!("frame_len_{rate}"), c.to);
    store(conf, &saved).map_err(text)?;
    let round = |x: f64| (x * 1000.0).round() / 1000.0;
    Ok(json!({"rate": rate, "from": c.from, "to": c.to, "before": round(c.before), "after": round(c.after)}))
}

fn status(dev: Option<&Path>, conf: &Path) -> Value {
    let map = |v: Vec<(i64, i64)>| {
        Value::Object(v.into_iter().map(|(k, v)| (k.to_string(), v.into())).collect::<Map<_, _>>())
    };
    let Some(dev) = dev else { return json!({"available": false, "rates": [], "current": {}, "saved": {}}) };
    let rates = rates(dev);
    let current = rates.iter().filter_map(|&r| Some((r, read_attr(dev, r).ok()?))).collect();
    json!({"available": true, "rates": rates, "current": map(current), "saved": map(applied(&load(conf)))})
}

fn reset(dev: &Path, conf: &Path) -> io::Result<()> {
    let saved = load(conf);
    let own: Vec<_> =
        rates(dev).into_iter().filter_map(|r| Some((r, *saved.get(&format!("default_frame_len_{r}"))?))).collect();
    write_all(dev, &own);
    fs::remove_file(conf).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

pub fn run(args: &[&str]) -> i32 {
    let (devices, conf) = (Path::new(DEVICES), Path::new(CONF));
    let cmd = args.first().copied().unwrap_or("status");
    let mut dev = panel(devices);
    // At boot the DSI devices appear when the display driver binds, which can trail the unit.
    for _ in 0..if cmd == "restore" { 200 } else { 0 } {
        if dev.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        dev = panel(devices);
    }
    let result = match (cmd, &dev) {
        ("status", _) => Ok(Some(status(dev.as_deref(), conf))),
        ("restore" | "reset", None) => Ok(None),
        ("run", None) => return 1,
        ("restore", Some(d)) => {
            write_all(d, &applied(&load(conf)));
            Ok(None)
        }
        ("reset", Some(d)) => reset(d, conf).map(|()| None).map_err(|e| e.to_string()),
        ("run", Some(d)) => run_calibration(d, conf).map(Some),
        _ => {
            eprintln!("usage: steamling-panel-calibration status|run|restore|reset");
            return 2;
        }
    };
    match result {
        Ok(out) => {
            if let Some(v) = out {
                println!("{v}");
            }
            0
        }
        Err(e) => {
            eprintln!("steamling-panel-calibration: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn ioctl_numbers_are_the_kernels() {
        assert_eq!(drm_iowr::<WaitVblank>(0x3a), 0xC018643A);
        assert_eq!(drm_iowr::<GetResources>(0xa0), 0xC04064A0);
        assert_eq!(drm_iowr::<GetEncoder>(0xa6), 0xC01464A6);
        assert_eq!(drm_iowr::<GetConnector>(0xa7), 0xC05064A7);
    }

    fn device(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("steamlingd-panel-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("devices/other")).unwrap();
        fs::create_dir_all(d.join("devices/panel")).unwrap();
        fs::write(d.join("devices/panel/frame_len_60"), "2400\n").unwrap();
        fs::write(d.join("devices/panel/frame_len_120"), "0x960\n").unwrap();
        d
    }

    #[test]
    fn saves_restores_and_resets() {
        let d = device("conf");
        let (dev, conf) = (panel(&d.join("devices")).unwrap(), d.join("conf"));
        assert_eq!(
            status(Some(&dev), &conf).to_string(),
            r#"{"available":true,"rates":[60,120],"current":{"60":2400,"120":2400},"saved":{}}"#
        );
        store(&conf, &BTreeMap::from([("frame_len_120".into(), 2412), ("default_frame_len_120".into(), 2400)]))
            .unwrap();
        write_all(&dev, &applied(&load(&conf)));
        assert_eq!(read_attr(&dev, 120).unwrap(), 2412);
        assert_eq!(status(Some(&dev), &conf)["saved"], json!({"120": 2412}));
        reset(&dev, &conf).unwrap();
        assert_eq!(read_attr(&dev, 120).unwrap(), 2400);
        assert!(!conf.exists());
        reset(&dev, &conf).unwrap();
        let _ = fs::remove_dir_all(d);
    }

    /// A pretend panel whose rate follows its frame length, on a clock the calls move along.
    fn simulate(true_len_for_120: f64, start: i64) -> (Option<(i64, f64)>, i64) {
        let (clock, len) = (Cell::new(0.0f64), Cell::new(start));
        let done = calibrate(
            120,
            start,
            |v| {
                len.set(v);
                clock.set(clock.get() + 0.5);
                Ok(())
            },
            || {
                clock.set(clock.get() + 0.5);
                Ok(120.0 * true_len_for_120 / len.get() as f64)
            },
            || Duration::from_secs_f64(clock.get()),
        );
        (done.map(|c| (c.to, c.after)), len.get())
    }

    #[test]
    fn settles_at_or_just_above_nominal() {
        for true_len in [2391.0, 2400.0, 2418.0] {
            let (done, len) = simulate(true_len, 2402);
            let (to, after) = done.unwrap();
            assert!(to == len && to % STEP == 0 && (120.0..=120.2).contains(&after), "{true_len}: {to} {after}");
        }
        // one that can't be brought into range gets its own value back
        assert_eq!(simulate(9000.0, 2402), (None, 2402));
    }

    #[test]
    fn a_panel_that_stops_answering_gets_its_value_back() {
        let len = Cell::new(2400);
        let done = calibrate(
            60,
            2400,
            |v| {
                len.set(v);
                Ok(())
            },
            || {
                if len.get() == 2400 {
                    Ok(61.0)
                } else {
                    Err(io::Error::other("gone"))
                }
            },
            || Duration::ZERO,
        );
        assert!(done.is_none() && len.get() == 2400);
    }
}
