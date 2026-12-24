// steamlingd - Steamling's resident helpers in one binary, one systemd service each, except the
// power button helper, which game mode's launcher runs as the deck user:
//   steamlingd power-log       battery, temperature and clock log (steamling-power-report)
//   steamlingd dsu             the motion sensor for emulators (cemuhook/DSU on 127.0.0.1)
//   steamlingd volumed         the volume rocker in game mode
//   steamlingd perfd           power profiles behind Steam's performance controls (D-Bus)
//   steamlingd perfd --reset-stock
//   steamlingd powerbuttond    the power button in game mode, handed to Steam
//   steamlingd fancontrol      the fan curve
//   steamlingd lavd            keeps scx_lavd running in the picked power mode
//   steamlingd rt-ladder       realtime priorities for the GPU, display and audio kernel threads
// and, under the names of the scripts they replaced (symlinks to this binary):
//   steamling-gamepad-target   which virtual pad InputPlumber publishes
//   steamling-perf             command-line client for perfd
//   steamling-x-window-size    the X screen's size and some windows' (game mode's splash)
//   steamling-steam-sync       ES-DE, its favorites and the streaming apps as Steam shortcuts
//   steamling-seed-merge       emulator config seeds merged into the user's files
//   steamling-roms-sync        one games list for ES-DE from the handheld and any microSD card
//   steamling-cemu-profile     Cemu's controller profile, bound to the pad that's connected
//   steamling-gamepad-calibration-restore   the saved stick calibration and response, at boot
//   steamling-panel-calibration             the panel's refresh rate, trimmed to its nominal one
//   steamling-steam-splash     game mode's splash, and Steam's parent under gamescope
//   steamling-game-launch      the launch-option prefix Governor puts before every Steam game
// They were Python daemons, the first four about 65 MB between them; the shared binary's pages
// count once.
mod board;
mod cemuprofile;
mod dsu;
mod evdev;
mod fan;
mod gamelaunch;
mod lavd;
mod padcal;
mod padtarget;
mod panelcal;
mod perf;
mod perfcli;
mod powerbutton;
mod powerlog;
mod py;
mod pylit;
mod pyre;
mod romsync;
mod rt;
mod seedmerge;
mod steamsplash;
mod steamsync;
mod sys;
mod volumed;
mod xml;
mod xwin;

use std::process::ExitCode;

const USAGE: &str = "usage: steamlingd power-log | dsu | volumed | perfd [--reset-stock] | powerbuttond | fancontrol | lavd | rt-ladder | gamepad-target <kind>|--apply|--dock";

/// Names this binary answers to besides its own, and the subcommand each runs.
const APPLETS: [(&str, &str); 9] = [
    ("steamling-gamepad-target", "gamepad-target"),
    ("steamling-perf", "perf"),
    ("steamling-x-window-size", "x-window-size"),
    ("steamling-steam-sync", "steam-sync"),
    ("steamling-seed-merge", "seed-merge"),
    ("steamling-roms-sync", "roms-sync"),
    ("steamling-cemu-profile", "cemu-profile"),
    ("steamling-gamepad-calibration-restore", "gamepad-calibration"),
    ("steamling-panel-calibration", "panel-calibration"),
];

fn main() -> ExitCode {
    let raw: Vec<std::ffi::OsString> = std::env::args_os().collect();
    // A command line to run may hold any bytes, so the launchers get theirs as it came.
    let argv0 = raw.first().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    match (argv0.rsplit('/').next(), raw.get(1).and_then(|a| a.to_str())) {
        (Some("steamling-game-launch"), _) => return ExitCode::from(gamelaunch::run(&raw[1..]) as u8),
        (Some("steamling-steam-splash"), _) => return ExitCode::from(steamsplash::run(&raw[1..]) as u8),
        (_, Some("game-launch")) => return ExitCode::from(gamelaunch::run(&raw[2..]) as u8),
        (_, Some("steam-splash")) => return ExitCode::from(steamsplash::run(&raw[2..]) as u8),
        _ => {}
    }
    let argv: Vec<String> = raw.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let name = argv.first().map(|a| a.rsplit('/').next().unwrap_or(a)).unwrap_or("");
    let mut args: Vec<&str> = argv.iter().skip(1).map(String::as_str).collect();
    if let Some((_, sub)) = APPLETS.iter().find(|(n, _)| *n == name) {
        args.insert(0, sub);
    }
    let result = match args.as_slice() {
        ["gamepad-target", rest @ ..] => return ExitCode::from(padtarget::run(rest) as u8),
        ["perf", rest @ ..] => return ExitCode::from(perfcli::run(rest) as u8),
        ["x-window-size", rest @ ..] => return ExitCode::from(xwin::run(rest) as u8),
        ["steam-sync", rest @ ..] => return ExitCode::from(steamsync::run(rest) as u8),
        ["seed-merge", rest @ ..] => return ExitCode::from(seedmerge::run(rest) as u8),
        ["roms-sync", rest @ ..] => return ExitCode::from(romsync::run(rest) as u8),
        ["cemu-profile"] => return ExitCode::from(cemuprofile::run() as u8),
        ["gamepad-calibration", rest @ ..] => return ExitCode::from(padcal::run(rest) as u8),
        ["panel-calibration", rest @ ..] => return ExitCode::from(panelcal::run(rest) as u8),
        ["rt-ladder"] => rt::run(),
        ["power-log"] => powerlog::run(),
        ["dsu"] => dsu::run(),
        ["volumed"] => volumed::run(),
        ["perfd"] => perf::daemon::run(),
        ["perfd", "--reset-stock"] => perf::daemon::reset_stock(),
        ["powerbuttond"] => powerbutton::run(),
        ["fancontrol"] => fan::run(),
        ["lavd"] => lavd::run(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("steamlingd {}: {e}", args.first().unwrap_or(&""));
            ExitCode::FAILURE
        }
    }
}
