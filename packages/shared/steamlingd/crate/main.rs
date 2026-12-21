// steamlingd - Steamling's resident helpers in one binary, one systemd service each:
//   steamlingd power-log       battery, temperature and clock log (steamling-power-report)
//   steamlingd dsu             the motion sensor for emulators (cemuhook/DSU on 127.0.0.1)
//   steamlingd volumed         the volume rocker in game mode
// Each was a Python daemon of its own; the shared binary's pages count once.
mod dsu;
mod powerlog;
mod sys;
mod volumed;

use std::process::ExitCode;

const USAGE: &str = "usage: steamlingd power-log | dsu | volumed";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["power-log"] => powerlog::run(),
        ["dsu"] => dsu::run(),
        ["volumed"] => volumed::run(),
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
