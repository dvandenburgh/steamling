// What some Windows games need to start or run right on these handhelds, and Proton doesn't do for
// them. Armada worked out most of these on the same Adreno 740, for its own Proton (armada-proton's
// game fixes); here they come with every Proton. The user's own settings win over them, and the
// launch option STEAMLING_GAME_FIXES=0 turns them off.
use crate::sys::list;
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Steam's id, a variable and its value.
const GAMES: [(&str, &str, &str); 9] = [
    // These want Direct3D 12's feature level 12_0 or 12_2 and stop without it. The Adreno 740 gets
    // 11_1, because it lacks images with holes in them. They run without when told it has them.
    ("1145350", "VKD3D_FEATURE_LEVEL", "12_0"), // Hades II
    ("1004640", "VKD3D_FEATURE_LEVEL", "12_0"), // Final Fantasy Tactics: The Ivalice Chronicles
    ("292030", "VKD3D_FEATURE_LEVEL", "12_0"),  // The Witcher 3
    ("2909400", "VKD3D_FEATURE_LEVEL", "12_2"), // Final Fantasy VII Rebirth
    // With newer shaders the GPU reads memory that isn't there: speckles, stretched fur, a crash.
    ("1895880", "VKD3D_SHADER_MODEL", "6_0"), // Ratchet & Clank: Rift Apart
    // FEX's faster x87 leaves out bits that these count on.
    ("200260", EXACT_X87.0, EXACT_X87.1),  // Batman: Arkham City
    ("2322010", EXACT_X87.0, EXACT_X87.1), // God of War Ragnarök
    ("2651280", EXACT_X87.0, EXACT_X87.1), // Marvel's Spider-Man 2
    ("3489700", EXACT_X87.0, EXACT_X87.1), // Stellar Blade
];
const EXACT_X87: (&str, &str) = ("FEX_X87REDUCEDPRECISION", "0");
/// Comes with Sony's library for PC games, which needs exact x87 as well.
const SONY_FILE: &str = "install_pspc_sdk_runtime.bat";
/// How deep to look for it, and for how long: a game's folder on a microSD card can be slow.
const SONY_DEPTH: usize = 3;
const SONY_TIME: Duration = Duration::from_millis(300);

#[derive(Default, Debug, PartialEq)]
pub struct Fixes {
    pub env: Vec<(&'static str, &'static str)>,
    pub dlls: Vec<(&'static str, &'static str)>,
    /// To add to the game's own, unless one of the second list is there.
    pub args: Option<(&'static [&'static str], &'static [&'static str])>,
}

fn has_file(folder: &Path, name: &str, depth: usize, until: Instant) -> bool {
    let mut folders = vec![folder.to_path_buf()];
    for _ in 0..depth {
        let mut next = Vec::new();
        for at in folders {
            if Instant::now() > until {
                return false;
            }
            for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
                if entry.file_name().eq_ignore_ascii_case(name) {
                    return true;
                }
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    next.push(entry.path());
                }
            }
        }
        folders = next;
    }
    false
}

/// `program` is what Steam starts, in lower case and without its folder.
pub fn of(game: &str, program: &str, install: &Path) -> Fixes {
    let mut fixes = Fixes::default();
    if program == "iscriptevaluator.exe" {
        // Steam installing what a game needs. This one never finishes, and then the game doesn't
        // start (Batman: Arkham City).
        fixes.dlls.push(("amd_dcoptsetup.exe", "d"));
        return fixes;
    }
    // .NET writes its code through a second address, which FEX doesn't notice, so it can go on
    // running what was there before. Only programs with .NET read this.
    fixes.env.push(("DOTNET_EnableWriteXorExecute", "0"));
    fixes.env.extend(GAMES.iter().filter(|g| g.0 == game).map(|g| (g.1, g.2)));
    if !fixes.env.contains(&EXACT_X87)
        && install.is_absolute()
        && has_file(install, SONY_FILE, SONY_DEPTH, Instant::now() + SONY_TIME)
    {
        fixes.env.push(EXACT_X87);
    }
    if game == "2868840" && program == "slaythespire2.exe" {
        // Slay the Spire 2: Direct3D 12 needs something Wine doesn't have, and Wine's on-screen
        // keyboard crashes the game.
        fixes.args =
            Some((&["--rendering-driver", "vulkan"], &["--rendering-driver", "--rendering-method", "--", "++"]));
        fixes.dlls.push(("tabtip.exe", "d"));
    }
    fixes
}

/// `name` in a folder the way Windows would find it, whatever its case.
fn entry(folder: &Path, name: &str) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.exists() {
        return Some(exact);
    }
    list(folder).into_iter().find(|n| n.eq_ignore_ascii_case(name)).map(|n| folder.join(n))
}

/// A Windows path below a folder. None if it's not there, or leads out of the folder.
fn below(folder: &Path, path: &str) -> Option<PathBuf> {
    let path = path.trim().replace('\\', "/");
    if path.starts_with('/') || path.contains(':') {
        return None;
    }
    let mut at = folder.to_path_buf();
    for name in path.split('/').filter(|n| !matches!(*n, "" | ".")) {
        at = if name == ".." { return None } else { entry(&at, name)? };
    }
    at.is_file().then_some(at)
}

/// What a launcher that doesn't work here would start, and with what. An error says why it can't
/// be told.
type Started = Result<(PathBuf, Vec<OsString>), &'static str>;

/// Easy Anti-Cheat's launcher. EAC has nothing for ARM, so under an ARM Proton its launcher always
/// stops with "Failed to load the anti-cheat module". Started without it, a game that allows that
/// plays offline.
fn easy_anti_cheat(launcher: &Path, args: &[OsString]) -> Started {
    const OPTION: &str = "-anticheat_settings=";
    let folder = launcher.parent().ok_or("it has no folder")?;
    let settings = entry(folder, "EasyAntiCheat").ok_or("there's no EasyAntiCheat folder next to it")?;
    let mut name = "settings.json".to_string();
    let mut rest = Vec::new();
    for arg in args {
        let text = arg.to_string_lossy();
        // the launcher's own option, which the game wouldn't know
        match text.get(..OPTION.len()).filter(|t| t.eq_ignore_ascii_case(OPTION)) {
            Some(_) => name = text[OPTION.len()..].into(),
            None => rest.push(arg.clone()),
        }
    }
    let file = below(&settings, &name).ok_or("its settings aren't there")?;
    let text = fs::read_to_string(file).map_err(|_| "its settings can't be read")?;
    let program = executable(&text).ok_or("its settings don't name the game")?;
    let program = below(folder, &program).ok_or("the game its settings name isn't there")?;
    if program == launcher {
        return Err("its settings name the launcher itself");
    }
    Ok((program, rest))
}

/// "executable" in Easy Anti-Cheat's settings: JSON, but some have a comma after the last entry.
fn executable(text: &str) -> Option<String> {
    let mut strict = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for c in text.trim_start_matches('\u{feff}').chars() {
        if !quoted && matches!(c, '}' | ']') {
            let kept = strict.trim_end().len();
            if strict[..kept].ends_with(',') {
                strict.truncate(kept - 1);
            }
        }
        if c == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = quoted && c == '\\' && !escaped;
        strict.push(c);
    }
    let settings: serde_json::Value = serde_json::from_str(&strict).ok()?;
    settings.get("executable")?.as_str().filter(|e| !e.trim().is_empty()).map(String::from)
}

/// 2K's launcher never gets to the game in Wine. The game is the one program in its folder that it
/// has the name of.
fn two_k(launcher: &Path, args: &[OsString]) -> Started {
    let folder = launcher.parent().ok_or("it has no folder")?;
    let mut data = Vec::new();
    fs::File::open(launcher).and_then(|f| f.take(4 << 20).read_to_end(&mut data)).map_err(|_| "it can't be read")?;
    let own = launcher.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut found: Vec<PathBuf> = wide_strings(&data)
        .filter(|n| n.to_lowercase().ends_with(".exe") && !n.contains(['/', '\\']) && n.to_lowercase() != own)
        .filter_map(|n| below(folder, &n))
        .collect();
    found.sort_unstable();
    found.dedup();
    match found.len() {
        0 => Err("it names no program in its folder"),
        1 => Ok((found.remove(0), args.to_vec())),
        _ => Err("it names more than one program in its folder"),
    }
}

/// Text in a Windows program: Latin letters, two bytes each.
fn wide_strings(data: &[u8]) -> impl Iterator<Item = String> + '_ {
    let letter = |i: usize| matches!(data.get(i..i + 2), Some([b' '..=b'~', 0]));
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < data.len() {
            let from = at;
            while letter(at) {
                at += 2;
            }
            if at > from {
                return Some(data[from..at].iter().step_by(2).map(|&b| char::from(b)).collect());
            }
            at += 1;
        }
        None
    })
}

/// Whether Steam has an Easy Anti-Cheat for ARM by now. `runtime` is the folder it comes in.
fn anti_cheat_for_arm(runtime: &Path) -> bool {
    [runtime.to_path_buf(), runtime.join("v2")]
        .iter()
        .flat_map(list)
        .any(|n| n.contains("arm64") || n.contains("aarch64"))
}

/// For a launcher that can't start its game here: what to start instead. `arm`: Proton is an ARM one.
pub fn past_launcher(program: &Path, args: &[OsString], arm: bool, eac: &Path) -> Option<Started> {
    let name = program.file_name()?.to_string_lossy().to_lowercase();
    if name.starts_with("start_protected_game") && name.ends_with(".exe") {
        return (arm && !anti_cheat_for_arm(eac)).then(|| easy_anti_cheat(program, args));
    }
    let two_ks = name == "launcher.exe" && entry(program.parent()?, "Launcher.Content.dll").is_some();
    two_ks.then(|| two_k(program, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);

    impl Tmp {
        fn new(name: &str) -> Tmp {
            let dir = std::env::temp_dir().join(format!("steamling-fixes-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }
        fn write(&self, rel: &str, content: impl AsRef<[u8]>) -> PathBuf {
            let at = self.0.join(rel);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(&at, content).unwrap();
            at
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const DOTNET: (&str, &str) = ("DOTNET_EnableWriteXorExecute", "0");

    #[test]
    fn what_a_game_gets() {
        let nowhere = Path::new("");
        assert_eq!(of("570", "dota2.exe", nowhere), Fixes { env: vec![DOTNET], ..Default::default() });
        assert_eq!(of("292030", "witcher3.exe", nowhere).env, [DOTNET, ("VKD3D_FEATURE_LEVEL", "12_0")]);
        assert_eq!(of("3489700", "sb.exe", nowhere).env, [DOTNET, EXACT_X87]);
        let spire = of("2868840", "slaythespire2.exe", nowhere);
        assert_eq!(
            (spire.args.unwrap().0, spire.dlls),
            (&["--rendering-driver", "vulkan"][..], vec![("tabtip.exe", "d")])
        );
        // Steam's installers get none of it but their own
        let setup = of("292030", "iscriptevaluator.exe", nowhere);
        assert_eq!(setup, Fixes { dlls: vec![("amd_dcoptsetup.exe", "d")], ..Default::default() });
    }

    #[test]
    fn past_easy_anti_cheats_launcher() {
        let t = Tmp::new("eac");
        let launcher = t.write("Game/start_protected_game.exe", "MZ");
        let nowhere = Path::new("");
        let past = |arm, eac: &Path, args: &[&str]| {
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();
            past_launcher(&launcher, &args, arm, eac)
        };
        assert!(past(true, nowhere, &[]).unwrap().is_err());
        // Armored Core VI has a comma like that
        let settings = "\u{feff}{\r\n\t\"title\": \"a, }\",\r\n\t\"executable\" : \"Bin\\\\game.exe\",\r\n}\r\n";
        t.write("Game/EasyAntiCheat/Settings.json", settings);
        assert_eq!(past(true, nowhere, &[]), Some(Err("the game its settings name isn't there")));
        let game = t.write("Game/bin/Game.exe", "MZ");
        assert_eq!(past(true, nowhere, &["-a"]), Some(Ok((game.clone(), vec!["-a".into()]))));
        // an x86 Proton can have it, and so could an ARM one some day
        assert_eq!(past(false, nowhere, &[]), None);
        t.write("eac/v2/lib-arm64/easyanticheat_arm64.so", "");
        assert_eq!(past(true, &t.0.join("eac"), &[]), None);
        // other settings than the usual ones
        t.write("Game/EasyAntiCheat/other.json", r#"{"executable": "../out.exe"}"#);
        t.write("out.exe", "MZ");
        assert!(past(true, nowhere, &["-anticheat_settings=other.json"]).unwrap().is_err());
        t.write("Game/EasyAntiCheat/other.json", r#"{"executable": "./Bin/Game.exe"}"#);
        assert_eq!(past(true, nowhere, &["-AntiCheat_Settings=other.json", "-b"]), Some(Ok((game, vec!["-b".into()]))));
        assert_eq!(past_launcher(&t.0.join("Game/bin/Game.exe"), &[], true, nowhere), None);
    }

    #[test]
    fn past_2ks_launcher() {
        let t = Tmp::new("2k");
        let wide = |s: &str| s.bytes().flat_map(|b| [b, 0]).collect::<Vec<u8>>();
        let text = [&b"MZ\x01"[..], &wide("Launcher.exe"), &[1, 2, 3], &wide("BORDERLANDS2.exe"), &[0, 0]].concat();
        let launcher = t.write("Binaries/Win32/Launcher.exe", text);
        let past = || past_launcher(&launcher, &["-nolauncher".into()], true, Path::new(""));
        assert_eq!(past(), None);
        t.write("Binaries/Win32/launcher.content.dll", "");
        assert!(past().unwrap().is_err());
        let game = t.write("Binaries/Win32/Borderlands2.exe", "MZ");
        assert_eq!(past(), Some(Ok((game, vec!["-nolauncher".into()]))));
    }

    #[test]
    fn sonys_library_is_found_in_the_games_folder() {
        let t = Tmp::new("sony");
        t.write("Engine/deep/down/here/install_pspc_sdk_runtime.bat", "");
        assert_eq!(of("1", "game.exe", &t.0).env, [DOTNET]);
        t.write("Redist/PSPC/Install_PSPC_SDK_Runtime.bat", "");
        assert_eq!(of("1", "game.exe", &t.0).env, [DOTNET, EXACT_X87]);
        assert!(!has_file(&t.0, SONY_FILE, SONY_DEPTH, Instant::now() - Duration::from_secs(1)));
    }
}
