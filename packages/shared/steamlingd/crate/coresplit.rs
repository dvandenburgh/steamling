// core-split <normal> [<early> <late>] - a systemd generator: background services run on the small
// cores. Games are pinned to the big ones (steamling-steam-env) and audio and video irqs moved to
// the small ones (rt-ladder); the services below had no placement, so their threads woke hundreds
// of times a second on the game's cores (InputPlumber's input loops, about 400 times a second each,
// on cpu3, cpu5 and cpu7). Each gets a drop-in with CPUAffinity= the small cores, which the
// controller's serial irq already sits on. A board whose cores are all alike gets nothing, and a
// unit that isn't installed ignores its drop-in.
// systemd waits for this at every boot and daemon-reload.
use crate::board::Board;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

const UNITS: [&str; 15] = [
    "inputplumber.service",
    "steamos-manager.service",
    "steamling-decky-loader.service",
    "steamling-perfd.service",
    "steamling-fancontrol.service",
    "steamling-power-log.service",
    "steamling-volumed.service",
    "steamling-ssc.service",
    "steamling-dsu.service",
    "steamling-mtp.service",
    "steamling-smb.service",
    "steam-notif-daemon.service",
    "NetworkManager.service",
    "bluetooth.service",
    "upower.service",
];

pub fn run(args: &[OsString]) -> i32 {
    if let Some(out) = args.first().filter(|o| !o.is_empty()) {
        write(Path::new(out), &Board::read().small_cores());
    }
    0
}

fn write(out: &Path, small: &[usize]) {
    if small.is_empty() {
        return;
    }
    let cores: Vec<String> = small.iter().map(usize::to_string).collect();
    let text = format!("[Service]\nCPUAffinity={}\n", cores.join(" "));
    for unit in UNITS {
        let folder = out.join(format!("{unit}.d"));
        let written =
            fs::create_dir_all(&folder).and_then(|()| fs::write(folder.join("50-steamling-small-cores.conf"), &text));
        if let Err(e) = written {
            eprintln!("{unit}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_get_the_small_cores() {
        let out = std::env::temp_dir().join(format!("steamling-core-split-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        // cores that are all alike: there are no small ones
        write(&out, &[]);
        assert!(!out.exists());
        write(&out, &[0, 1, 2]);
        let given = |unit: &str| fs::read_to_string(out.join(format!("{unit}.d/50-steamling-small-cores.conf"))).ok();
        assert_eq!(given("inputplumber.service").as_deref(), Some("[Service]\nCPUAffinity=0 1 2\n"));
        assert_eq!(given("steamling-decky-loader.service"), given("inputplumber.service"));
        // the session that runs Steam and the games is never pinned
        assert_eq!(given("steamling-session.service"), None);
        let _ = fs::remove_dir_all(&out);
    }
}
