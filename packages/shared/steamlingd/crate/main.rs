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
//   steamlingd zram-recompress pack cold swap pages on the small cores
// and two that only answer a question:
//   steamlingd game-cores      the cores games run on, for steamling-steam-env
//   steamlingd emulators       each emulator and where it is
//   steamlingd upscaler-look   which upscalers a game has, when its launch had no time to find out
//   steamlingd upscaler-sync   apply a Governor pick to a running game
// one for scripts to sleep in:
//   steamlingd wait            until a file is there or a process has ended
// and, under the names of the scripts they replaced (symlinks to this binary):
//   steamling-gamepad-target   which virtual pad InputPlumber publishes
//   steamling-lavd-mode        the CPU scheduler's mode, saved and switched to at once
//   steamling-fan-mode         the fan curve
//   steamling-perf             command-line client for perfd
//   steamling-x-window-size    the X screen's size and some windows' (game mode's splash)
//   steamling-steam-sync       ES-DE, its favorites and the streaming apps as Steam shortcuts
//   steamling-steam-channel    Steam's update channel, settled before Steam starts
//   steamling-proton-prep      our Proton builds in Steam's list of compatibility tools
//   steamling-seed-merge       emulator config seeds merged into the user's files
//   steamling-roms-init        the emulators' folders and settings, at each login
//   steamling-roms-sync        one games list for ES-DE from the handheld and any microSD card
//   steamling-play, es-*       emulated games, from a Steam shortcut and from ES-DE
//   steamling-sleep            what happens around the handheld's sleep
//   steamling-gamepad-calibration-restore   the saved stick calibration and response, at boot
//   steamling-panel-calibration             the panel's refresh rate, trimmed to its nominal one
//   steamling-plymouth-handoff the screen, from the boot splash to the session
//   steamling-storage          the I/O scheduler, readahead and DMA flushing of each disk
//   steamling-card-prefixes    a microSD card's Windows folders, kept on the handheld
//   steamling-core-split-generator          background services kept off the cores games run on
//   steamling-steam-splash     game mode's splash, and Steam's parent under gamescope
//   steamling-game-launch      the launch-option prefix Governor puts before every Steam game
// They were Python daemons, the first four about 65 MB between them; the shared binary's pages
// count once.
mod board;
mod cardprefix;
mod cemuprofile;
mod coresplit;
mod dsu;
mod emulaunch;
mod emupads;
mod evdev;
mod fan;
mod gamefixes;
mod gamelaunch;
mod handoff;
mod lavd;
mod lowgraphics;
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
mod quitcombo;
mod rescue;
mod romsinit;
mod romsync;
mod rt;
mod seedmerge;
mod sleep;
mod squash;
mod steamprep;
mod steamsplash;
mod steamsync;
mod storage;
mod sys;
mod volumed;
mod wait;
mod xml;
mod xwin;
mod zram;

use std::process::ExitCode;

const USAGE: &str = "usage: steamlingd power-log | dsu | volumed | perfd [--reset-stock] | powerbuttond | fancontrol | lavd | rt-ladder | game-cores | emulators | emulator-pads desktop|game | wait | gamepad-target <kind>|--apply|--dock";

/// Names this binary answers to besides its own, and the subcommand each runs.
const APPLETS: [(&str, &str); 15] = [
    ("steamling-gamepad-target", "gamepad-target"),
    ("steamling-lavd-mode", "lavd-mode"),
    ("steamling-fan-mode", "fan-mode"),
    ("steamling-perf", "perf"),
    ("steamling-x-window-size", "x-window-size"),
    ("steamling-steam-sync", "steam-sync"),
    ("steamling-steam-channel", "steam-channel"),
    ("steamling-proton-prep", "proton-prep"),
    ("steamling-seed-merge", "seed-merge"),
    ("steamling-roms-init", "roms-init"),
    ("steamling-roms-sync", "roms-sync"),
    ("steamling-gamepad-calibration-restore", "gamepad-calibration"),
    ("steamling-panel-calibration", "panel-calibration"),
    ("steamling-plymouth-handoff", "plymouth-handoff"),
    ("steamling-storage", "storage"),
];

fn main() -> ExitCode {
    let raw: Vec<std::ffi::OsString> = std::env::args_os().collect();
    // A command line to run may hold any bytes, so the launchers get theirs as it came.
    let argv0 = raw.first().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    let (name, rest) = (argv0.rsplit('/').next().unwrap_or(""), raw.get(1..).unwrap_or(&[]));
    if let Some(code) = emulaunch::wrapper(name, rest) {
        return ExitCode::from(code as u8);
    }
    match (Some(name), raw.get(1).and_then(|a| a.to_str())) {
        (Some("steamling-game-launch"), _) => return ExitCode::from(gamelaunch::run(&raw[1..]) as u8),
        (Some("steamling-steam-splash"), _) => return ExitCode::from(steamsplash::run(&raw[1..]) as u8),
        (Some("steamling-card-prefixes"), _) => return ExitCode::from(cardprefix::run(rest) as u8),
        (Some("steamling-core-split-generator"), _) => return ExitCode::from(coresplit::run(rest) as u8),
        (Some("steamling-play"), _) => return ExitCode::from(emulaunch::play(rest) as u8),
        // By its arguments too, since systemd may run the program a hook links to under its own name.
        (Some("steamling-sleep"), _) | (_, Some("pre" | "post")) => return ExitCode::from(sleep::run(rest) as u8),
        (_, Some("squash-hold")) => return ExitCode::from(squash::hold(&raw[2..]) as u8),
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
        ["lavd-mode", rest @ ..] => return ExitCode::from(lavd::mode(rest) as u8),
        ["fan-mode", rest @ ..] => return ExitCode::from(fan::mode(rest) as u8),
        ["perf", rest @ ..] => return ExitCode::from(perfcli::run(rest) as u8),
        ["x-window-size", rest @ ..] => return ExitCode::from(xwin::run(rest) as u8),
        ["steam-sync", rest @ ..] => return ExitCode::from(steamsync::run(rest) as u8),
        ["steam-channel", rest @ ..] => return ExitCode::from(steamprep::print_channel(rest) as u8),
        ["proton-prep", ..] => return ExitCode::from(steamprep::proton_prep() as u8),
        ["game-cores"] => return ExitCode::from(steamprep::print_game_cores() as u8),
        ["seed-merge", rest @ ..] => return ExitCode::from(seedmerge::run(rest) as u8),
        ["roms-init", rest @ ..] => return ExitCode::from(romsinit::run(rest) as u8),
        ["roms-sync", rest @ ..] => return ExitCode::from(romsync::run(rest) as u8),
        ["upscaler-look", rest @ ..] => return ExitCode::from(gamelaunch::look(rest) as u8),
        ["upscaler-sync", rest @ ..] => return ExitCode::from(gamelaunch::sync_upscaler(rest) as u8),
        ["emulator-pads", rest @ ..] => return ExitCode::from(emupads::run(rest) as u8),
        ["emulators"] => return ExitCode::from(emulaunch::list() as u8),
        ["wait", rest @ ..] => return ExitCode::from(wait::run(rest) as u8),
        ["gamepad-calibration", rest @ ..] => return ExitCode::from(padcal::run(rest) as u8),
        ["panel-calibration", rest @ ..] => return ExitCode::from(panelcal::run(rest) as u8),
        ["storage", rest @ ..] => return ExitCode::from(storage::run(rest) as u8),
        ["plymouth-handoff", rest @ ..] => return ExitCode::from(handoff::run(rest) as u8),
        ["rt-ladder"] => rt::run(),
        ["zram-recompress"] => zram::run(),
        ["power-log"] => powerlog::run(),
        ["dsu"] => dsu::run(),
        ["volumed"] => volumed::run(),
        ["rescue"] => rescue::run(),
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
