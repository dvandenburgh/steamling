// What some Windows games need to start or run right on these handhelds, and Proton doesn't do for
// them. Armada worked out most of these on the same Adreno 740, for its own Proton (armada-proton's
// game fixes); here they come with every Proton. The user's own settings win over them, and the
// launch option STEAMLING_GAME_FIXES=0 turns them off.
use std::path::Path;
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
            for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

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
    fn sonys_library_is_found_in_the_games_folder() {
        let t = Tmp::new("sony");
        t.write("Engine/deep/down/here/install_pspc_sdk_runtime.bat", "");
        assert_eq!(of("1", "game.exe", &t.0).env, [DOTNET]);
        t.write("Redist/PSPC/Install_PSPC_SDK_Runtime.bat", "");
        assert_eq!(of("1", "game.exe", &t.0).env, [DOTNET, EXACT_X87]);
        assert!(!has_file(&t.0, SONY_FILE, SONY_DEPTH, Instant::now() - Duration::from_secs(1)));
    }
}
