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
// They were Python daemons, the first four about 65 MB between them; the shared binary's pages
// count once.
mod dsu;
mod evdev;
mod fan;
mod lavd;
mod perf;
mod powerbutton;
mod powerlog;
mod rt;
mod sys;
mod volumed;

use std::process::ExitCode;

const USAGE: &str = "usage: steamlingd power-log | dsu | volumed | perfd [--reset-stock] | powerbuttond | fancontrol | lavd | rt-ladder";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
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
