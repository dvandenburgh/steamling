// steamlingd emulator-pads desktop|game - the controller Eden, Lichii, Ryujinx and Dolphin are set up for. They
// find a controller by its id or its name, and the handheld's buttons have another per session: game mode
// gets Steam's virtual pad, desktop mode InputPlumber's xb360. Both send the same codes for the same
// buttons and sticks, so nothing else has to change. Each session sets its own as it starts, for an
// emulator that is opened directly, and the launchers look once more at what's connected (emulaunch.rs).
// A controller set up by hand has another id and is left alone.
use crate::{cemuprofile, sys};
use std::fs;
use std::path::{Path, PathBuf};

/// What one pad is called in Eden's and Lichii's settings, in Ryujinx's (behind the number of the pad) and in
/// Dolphin's.
#[derive(Debug, PartialEq)]
struct Pad {
    guid: &'static str,
    ids: [&'static str; 3],
}

const STEAM: Pad = Pad {
    guid: "03000000de280000ff11000001000000",
    ids: [
        "guid:03000000de280000ff11000001000000",
        "-00000003-28de-0000-ff11-000001000000\"",
        "evdev/0/Microsoft X-Box 360 pad 0",
    ],
};
const XB360: Pad = Pad {
    guid: "030000005e0400008e02000001000000",
    ids: [
        "guid:030000005e0400008e02000001000000",
        "-00000003-045e-0000-8e02-000001000000\"",
        "evdev/0/Microsoft X-Box 360 pad",
    ],
};

/// The text with every `old` replaced, or None without one. A name that goes on after a space is another
/// pad's: Steam's is the xb360's with a number behind it.
fn renamed(text: &str, old: &str, new: &str) -> Option<String> {
    let mut parts = text.split(old);
    let mut out = parts.next()?.to_string();
    let mut found = false;
    for part in parts {
        let whole = !part.starts_with(' ');
        found |= whole;
        out += if whole { new } else { old };
        out += part;
    }
    found.then_some(out)
}

/// The text bound to `to` instead of the other pad, or None if nothing has to change. A file that already
/// has both was set up for two controllers.
fn rebound(text: &str, to: &Pad) -> Option<String> {
    let from = if *to == STEAM { &XB360 } else { &STEAM };
    from.ids.iter().zip(to.ids).find_map(|(old, new)| {
        let changed = renamed(text, old, new)?;
        renamed(text, new, "").is_none().then_some(changed)
    })
}

/// The settings that name a controller: the emulators' own, and those kept per game or as a profile.
fn files(config: &Path, qt: &Path) -> Vec<PathBuf> {
    let mut out = vec![config.join("Ryujinx/Config.json")];
    let mut profiles = |folder: PathBuf| {
        out.extend(sys::list(&folder).into_iter().filter(|n| n.ends_with(".ini")).map(|n| folder.join(n)));
    };
    for name in ["eden", "lichii"] {
        profiles(qt.join(name).join("custom"));
        profiles(qt.join(name).join("input"));
    }
    for name in ["GCPad", "Wiimote", "Hotkeys"] {
        profiles(config.join("dolphin-emu/Profiles").join(name));
    }
    out.extend(["eden", "lichii"].map(|name| qt.join(name).join("qt-config.ini")));
    out.extend(["GCPadNew.ini", "WiimoteNew.ini", "Hotkeys.ini"].map(|f| config.join("dolphin-emu").join(f)));
    let games = config.join("Ryujinx/games");
    out.extend(sys::list(&games).into_iter().map(|n| games.join(n).join("Config.json")));
    out
}

fn bind(config: &Path, qt: &Path, to: &Pad) -> bool {
    let mut fine = true;
    for file in files(config, qt) {
        // the file itself, where a link points somewhere else
        let Ok(file) = fs::canonicalize(file) else { continue };
        let Some(text) = fs::read_to_string(&file).ok().and_then(|t| rebound(&t, to)) else { continue };
        if let Err(e) = sys::atomic_write(&file, &text) {
            eprintln!("steamling: {}: {e}", file.display());
            fine = false;
        }
    }
    fine
}

/// Which of the two is there to be used. With both, what Steam started is only shown Steam's.
fn connected(guids: &[String], from_steam: bool) -> Option<&'static Pad> {
    let there = |pad: &Pad| guids.iter().any(|g| g == pad.guid);
    match (there(&STEAM), there(&XB360)) {
        (true, false) => Some(&STEAM),
        (false, true) => Some(&XB360),
        (true, true) if from_steam => Some(&STEAM),
        (true, true) => Some(&XB360),
        (false, false) => None,
    }
}

/// Eden and Lichii keep the pad profiles beside the settings the launcher seeds.
pub fn switch_config(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
}

fn bind_session(pad: &Pad) -> bool {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(crate::py::passwd_home);
    let home = Path::new(&home);
    bind(&home.join(".config"), &switch_config(home), pad)
}

/// Before a start: whichever pad is there now. True unless a file couldn't be written.
pub fn before_start() -> bool {
    // SDL adds a checksum of the pad's name to its id, which the emulators leave out.
    let guids: Vec<String> = cemuprofile::guids()
        .into_iter()
        .map(|mut g| {
            g.replace_range(4..8, "0000");
            g
        })
        .collect();
    let from_steam = std::env::var_os("SteamGameId").is_some() || std::env::var_os("SteamAppId").is_some();
    connected(&guids, from_steam).is_none_or(bind_session)
}

pub fn run(args: &[&str]) -> i32 {
    let pad = match args {
        ["desktop"] => &XB360,
        ["game"] => &STEAM,
        _ => {
            eprintln!("usage: steamlingd emulator-pads desktop|game");
            return 2;
        }
    };
    i32::from(!bind_session(pad))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDEN: &str = "player_0_button_a=\"button:1,engine:sdl,guid:03000000de280000ff11000001000000,port:0\"\n\
        player_0_motionleft=\"engine:cemuhookudp,guid:0000000000000000000000007f000001,motion:0,pad:0,port:26760\"\n";
    const RYUJINX: &str = "{\"id\": \"0-00000003-28de-0000-ff11-000001000000\"}";
    const DOLPHIN: &str = "Device = evdev/0/Microsoft X-Box 360 pad 0\n\
        General/Toggle Pause = F10 | @(`evdev/0/Microsoft X-Box 360 pad 0:SELECT`+`evdev/0/Microsoft X-Box 360 pad 0:WEST`)\n";

    #[test]
    fn the_ids_change_and_nothing_else() {
        for text in [EDEN, RYUJINX, DOLPHIN] {
            let desktop = rebound(text, &XB360).unwrap();
            assert_ne!(desktop, text);
            assert_eq!(rebound(&desktop, &XB360), None);
            assert_eq!(rebound(&desktop, &STEAM).as_deref(), Some(text));
        }
        assert!(rebound(EDEN, &XB360).unwrap().contains("guid:030000005e0400008e02000001000000,port:0"));
        let desktop = rebound(DOLPHIN, &XB360).unwrap();
        assert!(desktop.contains("pad\n") && desktop.contains("pad:SELECT`") && !desktop.contains("pad 0"));
    }

    #[test]
    fn a_setup_by_hand_stays() {
        assert_eq!(rebound("a=\"engine:sdl,guid:030000004c050000e60c000011810000,port:0\"", &XB360), None);
        // player 1 on one pad and player 2 on the other
        let both = format!("{EDEN}player_1_button_a=\"button:1,{}\"", XB360.ids[0]);
        assert_eq!((rebound(&both, &XB360), rebound(&both, &STEAM)), (None, None));
    }

    #[test]
    fn the_pad_that_is_there_is_used() {
        let [steam, xb360] = [&STEAM, &XB360].map(|p| p.guid.to_string());
        let own = "030000004c050000e60c000011810000".to_string();
        assert_eq!(connected(&[own.clone(), steam.clone()], true), Some(&STEAM));
        assert_eq!(connected(std::slice::from_ref(&xb360), false), Some(&XB360));
        assert_eq!(connected(&[xb360.clone(), steam.clone()], true), Some(&STEAM));
        assert_eq!(connected(&[steam, xb360], false), Some(&XB360));
        assert_eq!(connected(&[own], false), None);
    }

    #[test]
    fn the_shipped_settings_are_the_ones_it_knows() {
        let seeds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../steamling-emulation");
        // built as a package, the crate is on its own
        let Ok(eden) = fs::read_to_string(seeds.join("eden-qt-config.ini.in")) else { return };
        let ryujinx = fs::read_to_string(seeds.join("ryujinx-Config.json.in")).unwrap();
        assert!(eden.contains(STEAM.ids[0]) && ryujinx.contains(STEAM.ids[1]));
        assert!(eden.matches("engine:sdl").count() == eden.matches(STEAM.ids[0]).count());
        for name in ["GCPadNew", "WiimoteNew", "Hotkeys"] {
            let ours = fs::read_to_string(seeds.join(format!("dolphin-{name}.ini.in"))).unwrap();
            assert!(!rebound(&ours, &XB360).unwrap().contains("pad 0"), "{name}");
        }
    }

    #[test]
    fn every_file_is_bound() {
        let dir = std::env::temp_dir().join(format!("steamling-emupads-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let put = |file: &str, text: &str| {
            let file = dir.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        put("eden/qt-config.ini", EDEN);
        put("eden/input/Mine.ini", EDEN);
        put("lichii/qt-config.ini", EDEN);
        put("lichii/custom/0100.ini", EDEN);
        put("dolphin-emu/Hotkeys.ini", DOLPHIN);
        put("elsewhere.json", RYUJINX);
        put("Ryujinx/games/0100/Config.json", RYUJINX);
        std::os::unix::fs::symlink(dir.join("elsewhere.json"), dir.join("Ryujinx/Config.json")).unwrap();
        assert!(bind(&dir, &dir, &XB360));
        let changed = ["eden/qt-config.ini", "eden/input/Mine.ini", "elsewhere.json", "Ryujinx/games/0100/Config.json"];
        for file in
            changed.into_iter().chain(["lichii/qt-config.ini", "lichii/custom/0100.ini", "dolphin-emu/Hotkeys.ini"])
        {
            let text = fs::read_to_string(dir.join(file)).unwrap();
            assert!(rebound(&text, &XB360).is_none() && rebound(&text, &STEAM).is_some(), "{file}");
        }
        assert!(fs::symlink_metadata(dir.join("Ryujinx/Config.json")).unwrap().is_symlink());
        put("xdg/lichii/input/TV.ini", EDEN);
        put("xdg/eden/qt-config.ini", EDEN);
        assert!(bind(&dir, &dir.join("xdg"), &XB360));
        for file in ["xdg/lichii/input/TV.ini", "xdg/eden/qt-config.ini"] {
            assert!(rebound(&fs::read_to_string(dir.join(file)).unwrap(), &STEAM).is_some());
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
