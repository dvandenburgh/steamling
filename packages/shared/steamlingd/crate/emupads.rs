// steamlingd emulator-pads desktop|game - the controller Eden and Ryujinx are set up for. Both find a
// controller by its id, and the handheld's buttons have another id per session: game mode gets Steam's
// virtual pad, desktop mode InputPlumber's xb360. Both number their buttons and sticks alike, so only the
// id has to change. Each session sets its own as it starts, for an emulator that is opened directly, and
// the launchers look once more at what's connected (emulaunch.rs). A controller set up by hand has another
// id and is left alone.
use crate::{cemuprofile, sys};
use std::fs;
use std::path::{Path, PathBuf};

/// One pad's id as Eden's settings spell it, and as Ryujinx's do behind the number of the pad.
#[derive(Debug, PartialEq)]
struct Pad {
    eden: &'static str,
    ryujinx: &'static str,
}

const STEAM: Pad =
    Pad { eden: "guid:03000000de280000ff11000001000000", ryujinx: "-00000003-28de-0000-ff11-000001000000\"" };
const XB360: Pad =
    Pad { eden: "guid:030000005e0400008e02000001000000", ryujinx: "-00000003-045e-0000-8e02-000001000000\"" };

/// The text bound to `to` instead of the other pad, or None if nothing has to change. A file that already
/// has both was set up for two controllers.
fn rebound(text: &str, to: &Pad) -> Option<String> {
    let from = if *to == STEAM { &XB360 } else { &STEAM };
    let (old, new) = [(from.eden, to.eden), (from.ryujinx, to.ryujinx)].into_iter().find(|(o, _)| text.contains(o))?;
    (!text.contains(new)).then(|| text.replace(old, new))
}

/// The settings that name a controller: the emulators' own, and those kept per game or as a profile.
fn files(config: &Path) -> Vec<PathBuf> {
    let mut out = vec![config.join("eden/qt-config.ini"), config.join("Ryujinx/Config.json")];
    for folder in ["eden/custom", "eden/input"] {
        let folder = config.join(folder);
        out.extend(sys::list(&folder).into_iter().filter(|n| n.ends_with(".ini")).map(|n| folder.join(n)));
    }
    let games = config.join("Ryujinx/games");
    out.extend(sys::list(&games).into_iter().map(|n| games.join(n).join("Config.json")));
    out
}

fn bind(config: &Path, to: &Pad) -> bool {
    let mut fine = true;
    for file in files(config) {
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
    let there = |pad: &Pad| guids.iter().any(|g| pad.eden.strip_prefix("guid:") == Some(g));
    match (there(&STEAM), there(&XB360)) {
        (true, false) => Some(&STEAM),
        (false, true) => Some(&XB360),
        (true, true) if from_steam => Some(&STEAM),
        (true, true) => Some(&XB360),
        (false, false) => None,
    }
}

fn config() -> PathBuf {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(crate::py::passwd_home);
    Path::new(&home).join(".config")
}

/// Before a start: whichever pad is there now. True unless a file couldn't be written.
pub fn before_start() -> bool {
    // SDL adds a checksum of the pad's name to its id, which neither emulator keeps.
    let guids: Vec<String> = cemuprofile::guids()
        .into_iter()
        .map(|mut g| {
            g.replace_range(4..8, "0000");
            g
        })
        .collect();
    let from_steam = std::env::var_os("SteamGameId").is_some() || std::env::var_os("SteamAppId").is_some();
    connected(&guids, from_steam).is_none_or(|pad| bind(&config(), pad))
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
    i32::from(!bind(&config(), pad))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDEN: &str = "player_0_button_a=\"button:1,engine:sdl,guid:03000000de280000ff11000001000000,port:0\"\n\
        player_0_motionleft=\"engine:cemuhookudp,guid:0000000000000000000000007f000001,motion:0,pad:0,port:26760\"\n";
    const RYUJINX: &str = "{\"id\": \"0-00000003-28de-0000-ff11-000001000000\"}";

    #[test]
    fn the_ids_change_and_nothing_else() {
        for text in [EDEN, RYUJINX] {
            let desktop = rebound(text, &XB360).unwrap();
            assert_ne!(desktop, text);
            assert_eq!(rebound(&desktop, &XB360), None);
            assert_eq!(rebound(&desktop, &STEAM).as_deref(), Some(text));
        }
        assert!(rebound(EDEN, &XB360).unwrap().contains("guid:030000005e0400008e02000001000000,port:0"));
    }

    #[test]
    fn a_setup_by_hand_stays() {
        assert_eq!(rebound("a=\"engine:sdl,guid:030000004c050000e60c000011810000,port:0\"", &XB360), None);
        // player 1 on one pad and player 2 on the other
        let both = format!("{EDEN}player_1_button_a=\"button:1,{}\"", XB360.eden);
        assert_eq!((rebound(&both, &XB360), rebound(&both, &STEAM)), (None, None));
    }

    #[test]
    fn the_pad_that_is_there_is_used() {
        let [steam, xb360] = [&STEAM, &XB360].map(|p| p.eden["guid:".len()..].to_string());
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
        assert!(eden.contains(STEAM.eden) && ryujinx.contains(STEAM.ryujinx));
        assert!(eden.matches("engine:sdl").count() == eden.matches(STEAM.eden).count());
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
        put("elsewhere.json", RYUJINX);
        put("Ryujinx/games/0100/Config.json", RYUJINX);
        std::os::unix::fs::symlink(dir.join("elsewhere.json"), dir.join("Ryujinx/Config.json")).unwrap();
        assert!(bind(&dir, &XB360));
        for file in ["eden/qt-config.ini", "eden/input/Mine.ini", "elsewhere.json", "Ryujinx/games/0100/Config.json"] {
            let text = fs::read_to_string(dir.join(file)).unwrap();
            assert!(text.contains(XB360.eden) || text.contains(XB360.ryujinx), "{file}");
        }
        assert!(fs::symlink_metadata(dir.join("Ryujinx/Config.json")).unwrap().is_symlink());
        fs::remove_dir_all(&dir).unwrap();
    }
}
