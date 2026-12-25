// lavd - keeps scx_lavd running in the power mode picked in Governor (/var/lib/steamling/lavd-mode)
// or, while a game with its own pick runs, that game's mode. Tasks fall back to EEVDF for the
// moment scx_lavd is down. steamling-lavd-mode reads and sets the mode; this runs the scheduler.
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

#[cfg(test)]
mod tests {
    use super::*;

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
