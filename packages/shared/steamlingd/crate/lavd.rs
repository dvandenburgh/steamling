// lavd - keeps scx_lavd running in the power mode picked in Governor (/var/lib/steamling/lavd-mode)
// or, while a game with its own pick runs, that game's mode. Tasks fall back to EEVDF for the
// moment scx_lavd is down.
//   steamlingd lavd                          runs the scheduler (steamling-lavd.service)
//   steamling-lavd-mode [MODE|toggle]        prints the saved mode, or saves another and has the
//                                            running scheduler switch to it at once
use crate::fan::GAME_MODE_FILE;
use crate::sys::{self, Result};
use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::time::Duration;

const MODE_FILE: &str = "/var/lib/steamling/lavd-mode";
const SCX_LAVD: &str = "/usr/bin/scx_lavd";
const DEFAULT: &str = "autopilot";
const MODES: [&str; 4] = ["autopilot", "performance", "balanced", "powersave"];
const TICK: Duration = Duration::from_secs(3);
const UNIT: &str = "steamling-lavd.service";

/// The saved mode; anything else would start `scx_lavd --<garbage>` and crash-loop.
fn saved(text: Option<&str>) -> &str {
    let m = text.and_then(|t| t.lines().next()).unwrap_or("");
    MODES.into_iter().find(|&v| v == m).unwrap_or(DEFAULT)
}

/// A running game's own mode ("<pid> <fan> <lavd> <appid>"), else the saved one.
fn wanted(game: Option<&str>, saved_text: Option<&str>, alive: impl Fn(&str) -> bool) -> String {
    if let Some(line) = game.and_then(|t| t.lines().next()) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let (Some(pid), Some(m)) = (words.first(), words.get(2)) {
            if MODES.contains(m) && alive(pid) {
                return m.to_string();
            }
        }
    }
    saved(saved_text).to_string()
}

fn stop(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        // SAFETY: a plain kill of our own child; TERM lets scx_lavd detach cleanly.
        unsafe { libc::kill(c.id() as libc::pid_t, libc::SIGTERM) };
        let _ = c.wait();
    }
}

pub fn run() -> Result<()> {
    sys::catch_stop();
    // steamling-lavd-mode's way to say the mode changed
    sys::catch_wake();
    let alive = |pid: &str| pid.bytes().all(|b| b.is_ascii_digit()) && Path::new("/proc").join(pid).is_dir();
    let mut child: Option<Child> = None;
    let mut running = String::new();
    while !sys::stopping() {
        let game = fs::read_to_string(GAME_MODE_FILE).ok();
        let saved_text = fs::read_to_string(MODE_FILE).ok();
        let want = wanted(game.as_deref(), saved_text.as_deref(), alive);
        // scx_lavd ending on its own (a BPF load that fails on this kernel, or the kernel ejecting
        // it) ends the unit too, so systemd's restart limit applies instead of a reload every 3 s.
        if want == running {
            if let Some(Ok(Some(status))) = child.as_mut().map(|c| c.try_wait()) {
                return Err(format!("scx_lavd --{running} exited ({status})").into());
            }
        } else {
            stop(&mut child);
            // 0.5 ms slices while a pinned task waits (every game is pinned); deadline order even
            // on lightly loaded CPUs instead of FIFO.
            child = Some(
                Command::new(SCX_LAVD)
                    .args([format!("--{want}").as_str(), "--pinned-slice-us", "500", "--lb-local-dsq-util-pct", "0"])
                    .spawn()
                    .map_err(|e| format!("{SCX_LAVD}: {e}"))?,
            );
            running = want;
        }
        sys::sleep_unless_stopped(TICK);
    }
    stop(&mut child);
    Ok(())
}

/// steamling-lavd-mode: only the running scheduler is told, the unit is never restarted. systemd
/// lets it start five times in two minutes, and a few clicks in Governor would use that up and
/// leave the handheld without the scheduler until the next boot.
pub fn mode(args: &[&str]) -> i32 {
    mode_in(args, Path::new(MODE_FILE), &tell)
}

fn mode_in(args: &[&str], file: &Path, tell: &dyn Fn()) -> i32 {
    let current = || saved(fs::read_to_string(file).ok().as_deref()).to_string();
    let pick = match args {
        [] => {
            println!("{}", current());
            return 0;
        }
        ["toggle"] => {
            if current() == "performance" {
                DEFAULT
            } else {
                "performance"
            }
        }
        [m] if MODES.contains(m) => m,
        _ => {
            eprintln!("usage: steamling-lavd-mode [{}|toggle]", MODES.join("|"));
            return 2;
        }
    };
    if let Err(e) = sys::atomic_write(file, &format!("{pick}\n")) {
        eprintln!("steamling-lavd-mode: cannot write {} (run as root): {e}", file.display());
        return 1;
    }
    tell();
    println!("scx_lavd mode: {pick}");
    0
}

/// Has the running scheduler look at the mode now, or starts it if it isn't running.
fn tell() {
    let systemctl = |args: &[&str]| Command::new("systemctl").args(args).status().is_ok_and(|s| s.success());
    if systemctl(&["is-active", "--quiet", UNIT]) {
        systemctl(&["kill", "--kill-whom=main", "--signal=SIGUSR1", UNIT]);
    } else {
        // down after too many starts, it would stay down until the next boot
        systemctl(&["reset-failed", UNIT]);
        systemctl(&["start", "--no-block", UNIT]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mode_is_saved_and_the_scheduler_told() {
        let dir = std::env::temp_dir().join(format!("steamlingd-lavd-mode-{}", std::process::id()));
        let file = dir.join("lavd-mode");
        let told = std::cell::Cell::new(0);
        let run = |args: &[&str]| mode_in(args, &file, &|| told.set(told.get() + 1));
        assert_eq!(run(&[]), 0);
        assert_eq!(run(&["toggle"]), 0);
        assert_eq!(fs::read_to_string(&file).unwrap(), "performance\n");
        assert_eq!(run(&["toggle"]), 0);
        assert_eq!(fs::read_to_string(&file).unwrap(), "autopilot\n");
        assert_eq!(run(&["powersave"]), 0);
        assert_eq!((run(&["turbo"]), run(&["a", "b"])), (2, 2));
        assert_eq!((fs::read_to_string(&file).unwrap().as_str(), told.get()), ("powersave\n", 3));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn modes() {
        let alive = |p: &str| p == "42";
        assert_eq!(wanted(None, None, alive), "autopilot");
        assert_eq!(wanted(None, Some("powersave\n"), alive), "powersave");
        assert_eq!(wanted(None, Some("turbo\n"), alive), "autopilot");
        assert_eq!(wanted(Some("42 quiet performance\n"), Some("powersave"), alive), "performance");
        assert_eq!(wanted(Some("41 quiet performance\n"), Some("powersave"), alive), "powersave");
        // an unknown or "-" game value falls back to the saved mode, not the default
        assert_eq!(wanted(Some("42 - - 730\n"), Some("powersave"), alive), "powersave");
        assert_eq!(wanted(Some("42 quiet -\n"), Some("balanced"), alive), "balanced");
        assert_eq!(wanted(Some("42 quiet turbo\n"), Some("balanced"), alive), "balanced");
    }
}
