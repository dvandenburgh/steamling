// Governor's Lower Graphics: what a console port of a game would turn down, done with settings.
//
// Unreal Engine games read them from Engine.ini in the game's Windows folder, and most of them go
// well below what their own menu offers. steamling-game-launch writes them there before every start,
// because some games write the file anew, and takes them out again when the setting is off. Other
// games only get what the Direct3D translation layers and NeuralScale can turn down for any game.
//
// The Unreal settings are the engine's own, from its scalability groups. The game's menu can't undo
// them: Engine.ini counts for more than the menu's quality levels.
use crate::sys::list;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Low,
    Lowest,
}

impl Level {
    pub fn of(name: &str) -> Option<Level> {
        match name {
            "low" => Some(Level::Low),
            "lowest" => Some(Level::Lowest),
            _ => None,
        }
    }
}

/// Name, Low, Lowest; "" leaves it to the game. Not the render scale: that's Steam's Game
/// Resolution's job or the upscaler's, and set here it would break the game's own upscaling.
const UNREAL: [(&str, &str, &str); 46] = [
    // Shadows: smaller, closer, and none for small things.
    ("r.Shadow.MaxResolution", "1024", "512"),
    ("r.Shadow.MaxCSMResolution", "1024", "512"),
    ("r.Shadow.CSM.MaxCascades", "2", "1"),
    ("r.Shadow.CSM.TransitionScale", "0", "0"),
    ("r.Shadow.DistanceScale", "0.7", "0.4"),
    ("r.Shadow.RadiusThreshold", "0.05", "0.08"),
    ("r.Shadow.Virtual.Enable", "", "0"),
    ("r.Shadow.Virtual.ResolutionLodBiasDirectional", "1", "2"),
    ("r.Shadow.Virtual.ResolutionLodBiasLocal", "2", "3"),
    ("r.DistanceFieldShadowing", "0", "0"),
    ("r.ContactShadows", "0", "0"),
    ("r.CapsuleShadows", "", "0"),
    ("r.LightFunctionQuality", "", "0"),
    // Lighting. Unreal Engine 5's Lumen is the most expensive thing in the games that have it. Low
    // keeps a cheap one; without any, a game that was lit for it is darker or flatter in places.
    ("r.Lumen.DiffuseIndirect.Allow", "", "0"),
    ("r.Lumen.Reflections.Allow", "0", "0"),
    ("r.Lumen.TraceMeshSDFs", "0", "0"),
    ("r.Lumen.ScreenProbeGather.DownsampleFactor", "32", "32"),
    ("r.Lumen.TranslucencyVolume.GridPixelSize", "64", "64"),
    ("r.Lumen.HardwareRayTracing", "0", "0"),
    ("r.DistanceFieldAO", "0", "0"),
    ("r.AmbientOcclusionLevels", "1", "0"),
    ("r.SSR.Quality", "1", "0"),
    ("r.SSGI.Enable", "0", "0"),
    ("r.VolumetricFog", "", "0"),
    ("r.VolumetricFog.GridPixelSize", "16", "16"),
    ("r.VolumetricFog.GridSizeZ", "64", "64"),
    ("r.TranslucencyLightingVolumeDim", "32", "24"),
    // What a camera adds.
    ("r.MotionBlurQuality", "0", "0"),
    ("r.LensFlareQuality", "0", "0"),
    ("r.SceneColorFringeQuality", "0", "0"),
    ("r.DepthOfFieldQuality", "1", "0"),
    ("r.BloomQuality", "", "2"),
    ("r.SSS.Quality", "0", "0"),
    ("r.SSS.Scale", "", "0"),
    ("r.TSR.History.ScreenPercentage", "100", "100"),
    // How much there is to draw, which also costs the CPU.
    // Leave view distance and detail mode to the game. Either can hide whole objects.
    ("r.StaticMeshLODDistanceScale", "1.5", "2.5"),
    ("r.SkeletalMeshLODBias", "1", "2"),
    ("r.Nanite.MaxPixelsPerEdge", "2", "4"),
    ("foliage.DensityScale", "0.5", "0.2"),
    ("grass.DensityScale", "0.5", "0.2"),
    ("r.EmitterSpawnRateScale", "0.5", "0.25"),
    ("r.ParticleLightQuality", "0", "0"),
    ("fx.Niagara.QualityLevel", "1", "0"),
    // Textures, which share the handheld's memory with everything else.
    ("r.Streaming.PoolSize", "1500", "800"),
    ("r.MaxAnisotropy", "2", "1"),
    ("r.RayTracing.ForceAllRayTracingEffects", "0", "0"),
];

const SECTION: &str = "[SystemSettings]";
const BEGIN: &str = "; Steamling: Governor's Lower Graphics. Written before every start, gone when it's off.";
const END: &str = "; Steamling: end";
/// Names the files that were changed, kept beside the game's Windows folder. It goes along with the
/// saves to a microSD card (cardprefix.rs), since the files do.
pub const RECORD: &str = "steamling-lower-graphics.txt";
const CONFIG_FOLDERS: [&str; 3] = ["Windows", "WindowsNoEditor", "WinGDK"];

fn settings(level: Level) -> impl Iterator<Item = (&'static str, &'static str)> {
    UNREAL
        .iter()
        .map(move |&(name, low, lowest)| (name, if level == Level::Low { low } else { lowest }))
        .filter(|(_, v)| !v.is_empty())
}

/// How an Engine.ini is stored. Unreal writes UTF-16 once a value needs it. In the other two, bytes
/// that aren't UTF-8 come back as they were.
#[derive(Clone, Copy)]
enum Stored {
    Utf16,
    Utf8Mark,
    Plain,
}

const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";

fn read(bytes: &[u8]) -> io::Result<(Vec<u8>, Stored)> {
    if let Some(rest) = bytes.strip_prefix(b"\xff\xfe") {
        let (units, tail) = rest.as_chunks::<2>();
        if !tail.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "truncated UTF-16"));
        }
        let text: String = char::decode_utf16(units.iter().copied().map(u16::from_le_bytes))
            .collect::<Result<_, _>>()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        return Ok((text.into_bytes(), Stored::Utf16));
    }
    Ok(match bytes.strip_prefix(UTF8_MARK) {
        Some(rest) => (rest.to_vec(), Stored::Utf8Mark),
        None => (bytes.to_vec(), Stored::Plain),
    })
}

fn stored(text: &[u8], how: Stored) -> Vec<u8> {
    match how {
        Stored::Plain => text.to_vec(),
        Stored::Utf8Mark => [UTF8_MARK, text].concat(),
        Stored::Utf16 => {
            let text = String::from_utf8_lossy(text);
            [0xfeff].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect()
        }
    }
}

fn is(line: &[u8], what: &str) -> bool {
    line.trim_ascii() == what.as_bytes()
}

/// Whether a line is one of our settings with one of our values.
fn ours(line: &[u8]) -> bool {
    let line = line.trim_ascii();
    let Some(at) = line.iter().position(|&b| b == b'=') else { return false };
    let (name, value) = (line[..at].trim_ascii(), line[at + 1..].trim_ascii());
    // Also remove earlier presets when Unreal has rewritten the file without comments.
    let retired = [("r.ViewDistanceScale", "0.7", "0.4"), ("r.DetailMode", "1", "0")];
    UNREAL.iter().chain(&retired).any(|(n, low, lowest)| {
        name.eq_ignore_ascii_case(n.as_bytes())
            && !value.is_empty()
            && [low, lowest].iter().any(|v| v.as_bytes() == value)
    })
}

/// The file without our settings. `known`: they were in there. If they're no longer between our two
/// comments, the game has written the file anew, with them among its own, and each line that is one
/// of ours goes. In a file we never changed, such a line is the user's.
fn without(text: &[u8], known: bool) -> Vec<u8> {
    let lines: Vec<&[u8]> = text.split_inclusive(|&b| b == b'\n').collect();
    if let Some(from) = lines.iter().position(|l| is(l, BEGIN)) {
        // An end that is missing means somebody edited the file: only our own lines go then.
        let to = match lines[from..].iter().position(|l| is(l, END)) {
            Some(n) => from + n + 1,
            None => from + 1 + lines[from + 1..].iter().take_while(|l| is(l, SECTION) || ours(l)).count(),
        };
        let mut kept = Vec::with_capacity(text.len());
        for line in lines[..from].iter().chain(&lines[to..]) {
            kept.extend_from_slice(line);
        }
        return kept;
    }
    if !known {
        return text.to_vec();
    }
    let mut kept: Vec<&[u8]> = Vec::new();
    // where our section starts in `kept`, and whether something of ours was in it
    let mut section = None;
    for line in lines.into_iter().map(Some).chain([None]) {
        if line.is_none_or(|l| l.trim_ascii().starts_with(b"[")) {
            if let Some((at, true)) = section {
                if kept[at + 1..].iter().all(|l| l.trim_ascii().is_empty()) {
                    kept.truncate(at); // it held nothing else
                }
            }
            section = line.filter(|l| is(l, SECTION)).map(|_| (kept.len(), false));
        }
        let Some(line) = line else { break };
        match &mut section {
            Some((_, found)) if ours(line) => *found = true,
            _ => kept.push(line),
        }
    }
    kept.concat()
}

/// The file with our settings. They go first, so a line the user or a mod has for the same thing
/// comes later and wins.
fn with(text: &[u8], known: bool, level: Level) -> Vec<u8> {
    let mut out = format!("{BEGIN}\r\n{SECTION}\r\n");
    for (name, value) in settings(level) {
        out.push_str(&format!("{name}={value}\r\n"));
    }
    out.push_str(&format!("{END}\r\n"));
    let mut out = out.into_bytes();
    if !known && !text.split(|&b| b == b'\n').any(|line| is(line, BEGIN)) {
        out.extend_from_slice(text);
    } else {
        out.extend(without(text, known));
    }
    out
}

/// Writes the file whole or not at all, with the permissions it had.
fn replace(file: &Path, content: &[u8]) -> io::Result<()> {
    let tmp = file.with_extension("ini.steamling");
    fs::write(&tmp, content)?;
    if let Ok(was) = fs::metadata(file) {
        fs::set_permissions(&tmp, fs::Permissions::from_mode(was.permissions().mode()))?;
    }
    fs::rename(&tmp, file).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// The project folder of an Unreal game: the one with the packed content, next to the engine's.
fn unreal_project(install: &Path) -> Option<PathBuf> {
    let inside = |dir: &Path| {
        if !dir.join("Engine").is_dir() {
            return None;
        }
        list(dir).into_iter().filter(|n| n != "Engine").map(|n| dir.join(n)).find(|p| p.join("Content/Paks").is_dir())
    };
    // A game added to Steam by hand starts in its program's folder, Project/Binaries/Win64.
    let above = || {
        let project = install.parent().filter(|d| d.ends_with("Binaries"))?.parent()?;
        (project.join("Content/Paks").is_dir() && project.with_file_name("Engine").is_dir()).then(|| project.into())
    };
    inside(install).or_else(|| list(install).into_iter().find_map(|n| inside(&install.join(n)))).or_else(above)
}

/// A file that the note names. The game's folder may have moved since, to another drive or handheld,
/// so only the part inside it counts, and a note from a card can't name anything else.
fn noted(compat: &Path, line: &str) -> Option<PathBuf> {
    let inside = Path::new(&line[line.find("pfx/drive_c/")?..]);
    let plain = inside.components().all(|c| matches!(c, Component::Normal(_)));
    (plain && inside.ends_with("Engine.ini")).then(|| compat.join(inside))
}

/// Where a game that was played keeps its Engine.ini. `user` is the user's folder on its C drive.
fn played(user: &Path, project: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for home in ["AppData/Local", "Documents/My Games", "Documents", "Saved Games"] {
        for game in list(user.join(home)) {
            // Documents can be shared across prefixes. Never take another game's
            // Saved/Config as evidence that this game has already run.
            if belongs(&game, project) {
                let config = user.join(home).join(game).join("Saved/Config");
                found.extend(CONFIG_FOLDERS.iter().map(|f| config.join(f)).filter(|p| p.is_dir()));
            }
        }
    }
    found
}

fn belongs(game: &str, project: &Path) -> bool {
    [Some(project), project.parent()]
        .into_iter()
        .flatten()
        .filter_map(|p| p.file_name()?.to_str())
        .any(|name| game.eq_ignore_ascii_case(name))
}

fn config_folders(user: &Path, project: &Path) -> Vec<PathBuf> {
    let mut found = played(user, project);
    if found.is_empty() {
        // Not played yet. Unreal Engine 5 looks in the first and 4 in the second.
        let name = |p: &Path| p.file_name().unwrap_or_default().to_owned();
        let saved = if name(project) == "End" {
            // Final Fantasy VII Remake and Rebirth
            user.join("Documents/My Games").join(name(project.parent().unwrap_or(project)))
        } else {
            user.join("AppData/Local").join(name(project))
        };
        found.extend(CONFIG_FOLDERS[..2].iter().map(|f| saved.join("Saved/Config").join(f)));
    }
    found
}

/// Puts the settings in an Unreal game's Engine.ini, or takes them out with `None`. `compat` is
/// Steam's folder for the game's Windows data. Returns what there is to say about it.
pub fn unreal(compat: &Path, install: &Path, level: Option<Level>) -> io::Result<Option<String>> {
    let record = compat.join(RECORD);
    let user = compat.join("pfx/drive_c/users/steamuser");
    if !install.is_absolute() {
        return Ok(None);
    }
    let Some(project) = unreal_project(install) else { return Ok(None) };
    // Proton must create the prefix itself on the first launch.
    if !user.is_dir() {
        return Ok(level.map(|_| "the game has to start once before its graphics can be lowered".into()));
    }
    let note = match fs::read_to_string(&record) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        other => other?,
    };
    // In a shared prefix, keep the other projects' records for their own launches.
    let (mut before, others): (Vec<PathBuf>, Vec<PathBuf>) =
        note.lines().filter_map(|line| noted(compat, line)).partition(|file| {
            file.ancestors().nth(4).and_then(|p| p.file_name()?.to_str()).is_some_and(|name| belongs(name, &project))
        });
    if before.is_empty() && level.is_none() {
        // Steam's cloud, or a copy of the saves, brings the file without the note.
        let lowered = |f: &PathBuf| {
            fs::read(f).and_then(|b| read(&b)).is_ok_and(|(text, _)| text.split(|&b| b == b'\n').any(|l| is(l, BEGIN)))
        };
        before = played(&user, &project).into_iter().map(|d| d.join("Engine.ini")).filter(lowered).collect();
    }
    let files: Vec<PathBuf> = match level {
        Some(_) => config_folders(&user, &project).into_iter().map(|d| d.join("Engine.ini")).collect(),
        None => Vec::new(),
    };
    if before.is_empty() && files.is_empty() {
        return Ok(None);
    }
    let remember = |ours: &[PathBuf]| {
        let all = others.iter().chain(ours).map(|f| f.strip_prefix(compat).unwrap_or(f));
        replace(&record, all.map(|f| format!("{}\n", f.display())).collect::<String>().as_bytes())
    };
    for file in before.iter().filter(|f| !files.contains(f)) {
        let old = match fs::read(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            other => other?,
        };
        let (text, how) = read(&old)?;
        let new = without(&text, true);
        if new.trim_ascii().is_empty() {
            fs::remove_file(file)?;
        } else if new != text {
            replace(file, &stored(&new, how))?;
        }
    }
    let Some(level) = level.filter(|_| !files.is_empty()) else {
        if !others.is_empty() {
            remember(&[])?;
            return Ok(None);
        }
        return match fs::remove_file(&record) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(None),
        };
    };
    for file in &files {
        let old = match fs::read(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            // one that's there and can't be read has the game's settings in it
            old => old?,
        };
        let (text, how) = read(&old)?;
        let new = stored(&with(&text, before.contains(file), level), how);
        // An unreadable file was never ours. Record it only after decoding succeeds,
        // before the first write, so a later launch can still undo our settings.
        if !before.contains(file) {
            before.push(file.clone());
            remember(&before)?;
        }
        if new != old {
            fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
            replace(file, &new)?;
        }
    }
    Ok(Some(format!("lowered in {} Engine.ini file(s)", files.len())))
}

/// What NeuralScale can: how coarse the textures get, in a game on any API, and how many percent of
/// the width and height a game with an upscaler draws at most. Low is a step below what games call
/// Quality, and Lowest one below Performance.
pub fn neuralscale(level: Level) -> (&'static str, &'static str) {
    match level {
        Level::Low => ("low", "58"),
        Level::Lowest => ("lowest", "42"),
    }
}

/// The video memory a game gets to see. Many choose their textures by it, and what they put there is
/// memory the rest of the game can't have. Hardly any game asks for more than this.
pub const VRAM_MB: &str = "4096";

/// What DXVK can turn down in any Direct3D 9, 10 or 11 game, for DXVK_CONFIG.
pub fn dxvk(level: Level) -> &'static str {
    match level {
        Level::Low => "d3d11.maxTessFactor=8",
        Level::Lowest => {
            "d3d11.maxTessFactor=8;d3d11.samplerAnisotropy=0;d3d9.samplerAnisotropy=0;d3d11.disableMsaa=True"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game(PathBuf);

    impl Game {
        /// An installed Unreal game that has been started once.
        fn new(name: &str, install: &str, project: &str) -> Game {
            let g = Game(std::env::temp_dir().join(format!("steamling-low-{name}-{}", std::process::id())));
            let _ = fs::remove_dir_all(&g.0);
            for d in [
                format!("common/{install}/Engine/Binaries"),
                format!("common/{install}/{project}/Content/Paks"),
                "data/pfx/drive_c/users/steamuser".into(),
            ] {
                fs::create_dir_all(g.0.join(d)).unwrap();
            }
            g
        }
        fn user(&self, rel: &str) -> PathBuf {
            self.0.join("data/pfx/drive_c/users/steamuser").join(rel)
        }
        fn write(&self, rel: &str, text: impl AsRef<[u8]>) -> PathBuf {
            let p = self.user(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
        fn set(&self, install: &str, level: Option<Level>) -> Option<String> {
            unreal(&self.0.join("data"), &self.0.join("common").join(install), level).unwrap()
        }
    }

    impl Drop for Game {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const INI: &str = "AppData/Local/Sandfall/Saved/Config/Windows/Engine.ini";

    #[test]
    fn every_setting_is_named_once_and_lowest_changes_all_that_low_does() {
        for (i, (name, low, lowest)) in UNREAL.iter().enumerate() {
            assert!(!lowest.is_empty(), "{name}");
            assert!(!UNREAL[..i].iter().any(|(n, ..)| n.eq_ignore_ascii_case(name)), "{name} twice");
            assert!(low.is_empty() || low.parse::<f64>().is_ok(), "{name}");
            assert!(lowest.parse::<f64>().is_ok(), "{name}");
        }
    }

    #[test]
    fn turned_on_down_and_off_again() {
        let g = Game::new("round", "Expedition 33", "Sandfall");
        let own =
            "[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\nr.Shadow.MaxResolution=2048\r\n";
        let ini = g.write(INI, own);
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        let low = fs::read_to_string(&ini).unwrap();
        assert!(
            low.contains("\r\nr.Shadow.MaxResolution=1024\r\n") && !low.contains("r.Lumen.DiffuseIndirect.Allow"),
            "{low}"
        );
        // the user's own line comes later, so it wins
        assert!(low.find("MaxResolution=1024").unwrap() < low.find("MaxResolution=2048").unwrap());
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        assert_eq!(fs::read_to_string(&ini).unwrap(), low, "the same again");
        g.set("Expedition 33", Some(Level::Lowest)).unwrap();
        let lowest = fs::read_to_string(&ini).unwrap();
        assert!(lowest.contains("r.Lumen.DiffuseIndirect.Allow=0") && !lowest.contains("=1024\r\n"), "{lowest}");
        assert_eq!(g.set("Expedition 33", None), None);
        assert_eq!(fs::read_to_string(&ini).unwrap(), own);
        assert!(!g.0.join("data").join(RECORD).exists());
    }

    #[test]
    fn a_start_that_changes_nothing_writes_nothing() {
        let g = Game::new("quiet", "Expedition 33", "Sandfall");
        let ini = g.write(INI, "[Core.System]\r\n");
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        let record = g.0.join("data").join(RECORD);
        let written = || [&ini, &record].map(|f| fs::metadata(f).unwrap().modified().unwrap());
        let before = written();
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        assert_eq!(written(), before);
        // a link to itself: it's there, and reading it fails
        fs::remove_file(&ini).unwrap();
        std::os::unix::fs::symlink(&ini, &ini).unwrap();
        assert!(unreal(&g.0.join("data"), &g.0.join("common/Expedition 33"), Some(Level::Low)).is_err());
        assert!(fs::read_link(&ini).is_ok());
    }

    #[test]
    fn a_file_the_game_wrote_anew_is_cleaned_too() {
        let g = Game::new("rewritten", "Expedition 33", "Sandfall");
        let ini = g.write(INI, "");
        g.set("Expedition 33", Some(Level::Lowest)).unwrap();
        // comments gone, sections in its own order, ours among its own
        let lines: String = settings(Level::Lowest).map(|(n, v)| format!("{n}={v}\r\n")).collect();
        fs::write(
            &ini,
            format!(
                "[Audio]\r\nVolume=1\r\n\r\n[SystemSettings]\r\n{lines}r.Mine=3\r\n\r\n[Other]\r\nr.SSR.Quality=0\r\n"
            ),
        )
        .unwrap();
        g.set("Expedition 33", None);
        assert_eq!(
            fs::read_to_string(&ini).unwrap(),
            "[Audio]\r\nVolume=1\r\n\r\n[SystemSettings]\r\nr.Mine=3\r\n\r\n[Other]\r\nr.SSR.Quality=0\r\n"
        );
        fs::write(g.0.join("data").join(RECORD), format!("{}\n", ini.display())).unwrap();
        fs::write(&ini, format!("[SystemSettings]\r\n{lines}\r\n[Audio]\r\nVolume=1\r\n")).unwrap();
        g.set("Expedition 33", None);
        assert_eq!(fs::read_to_string(&ini).unwrap(), "[Audio]\r\nVolume=1\r\n");
    }

    #[test]
    fn moved_to_another_drive_it_still_goes() {
        let g = Game::new("moved", "Expedition 33", "Sandfall");
        let own = "[SystemSettings]\r\nr.Mine=1\r\n";
        let ini = g.write(INI, own);
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        // the game wrote it anew, so only the note tells
        let plain = fs::read_to_string(&ini).unwrap().replace(BEGIN, "").replace(END, "");
        fs::write(&ini, plain).unwrap();
        let there = Game(g.0.with_extension("card"));
        fs::rename(&g.0, &there.0).unwrap();
        there.set("Expedition 33", None);
        let now = fs::read_to_string(there.user(INI)).unwrap();
        assert!(now.contains("r.Mine=1") && !now.contains("r.SSR.Quality"), "{now}");
        // the note is gone, or was never there
        there.set("Expedition 33", Some(Level::Lowest)).unwrap();
        fs::remove_file(there.0.join("data").join(RECORD)).unwrap();
        assert_eq!(there.set("Expedition 33", None), None);
        assert_eq!(fs::read_to_string(there.user(INI)).unwrap(), now);
    }

    #[test]
    fn a_note_only_names_the_games_own_files() {
        let compat = Path::new("/c/7");
        let ini = "pfx/drive_c/users/steamuser/AppData/Local/G/Saved/Config/Windows/Engine.ini";
        for line in [ini.to_string(), format!("/old/place/7/{ini}")] {
            assert_eq!(noted(compat, &line), Some(compat.join(ini)));
        }
        for line in ["/etc/Engine.ini", "pfx/drive_c/../../../Engine.ini", "pfx/drive_c/users/save.dat", ""] {
            assert_eq!(noted(compat, line), None, "{line}");
        }
    }

    #[test]
    fn what_the_user_had_before_comes_back() {
        // the very lines we write, but written by the user
        let g = Game::new("same", "Expedition 33", "Sandfall");
        let own = "[SystemSettings]\r\nr.MotionBlurQuality=0\r\nr.SSR.Quality=0\r\n";
        let ini = g.write(INI, own);
        for level in [Some(Level::Lowest), Some(Level::Low), None, None] {
            g.set("Expedition 33", level);
        }
        assert_eq!(fs::read_to_string(&ini).unwrap(), own);
    }

    #[test]
    fn half_a_block_takes_nothing_of_the_games_along() {
        let text = format!("{BEGIN}\n{SECTION}\nr.SSR.Quality=0\nr.Own=1\n[A]\nb=c\n");
        assert_eq!(without(text.as_bytes(), true), b"r.Own=1\n[A]\nb=c\n");
    }

    #[test]
    fn utf16_and_odd_bytes_stay_as_they_are() {
        let g = Game::new("utf16", "Game", "Proj");
        let wide =
            |s: &str| [0xfeffu16].into_iter().chain(s.encode_utf16()).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let ini = g.write("AppData/Local/Proj/Saved/Config/WindowsNoEditor/Engine.ini", wide("[A]\r\nName=ﾌﾞ\r\n"));
        g.set("Game", Some(Level::Low)).unwrap();
        let (text, _) = read(&fs::read(&ini).unwrap()).unwrap();
        assert!(String::from_utf8(text).unwrap().starts_with(BEGIN));
        g.set("Game", None);
        assert_eq!(fs::read(&ini).unwrap(), wide("[A]\r\nName=ﾌﾞ\r\n"));
        fs::write(&ini, b"\xef\xbb\xbf[A]\nName=\x93x\x94\n").unwrap();
        g.set("Game", Some(Level::Low)).unwrap();
        assert!(fs::read(&ini).unwrap().starts_with(b"\xef\xbb\xbf; Steamling"));
        g.set("Game", None);
        assert_eq!(fs::read(&ini).unwrap(), b"\xef\xbb\xbf[A]\nName=\x93x\x94\n");
    }

    #[test]
    fn a_game_that_was_never_started() {
        let g = Game::new("fresh", "Game", "Proj");
        g.set("Game", Some(Level::Low)).unwrap();
        let made = |f: &str| g.user(&format!("AppData/Local/Proj/Saved/Config/{f}/Engine.ini"));
        assert!(made("Windows").is_file() && made("WindowsNoEditor").is_file());
        g.set("Game", None);
        assert!(!made("Windows").exists() && !made("WindowsNoEditor").exists());
        // before Proton has made its folder, nothing is put there
        let g = Game::new("before", "Game", "Proj");
        fs::remove_dir_all(g.0.join("data/pfx")).unwrap();
        assert!(g.set("Game", Some(Level::Low)).unwrap().contains("start once"));
        assert!(!g.0.join("data/pfx").exists() && !g.0.join("data").join(RECORD).exists());
    }

    #[test]
    fn shared_prefix_and_engine_paks_do_not_pick_another_game() {
        let g = Game::new("shared", "Expedition 33", "Sandfall");
        fs::create_dir_all(g.0.join("common/Expedition 33/Engine/Content/Paks")).unwrap();
        let other =
            g.write("Documents/My Games/Other/Saved/Config/Windows/Engine.ini", "[SystemSettings]\nr.SSR.Quality=0\n");
        let record = g.0.join("data").join(RECORD);
        fs::write(&record, format!("{}\n", other.display())).unwrap();
        g.set("Expedition 33", Some(Level::Lowest)).unwrap();
        let text = fs::read_to_string(g.user(INI)).unwrap();
        assert!(!text.contains("r.ViewDistanceScale") && !text.contains("r.DetailMode"));
        g.set("Expedition 33", None);
        assert!(fs::read_to_string(record).unwrap().contains("Other/Saved"));
        assert_eq!(fs::read_to_string(other).unwrap(), "[SystemSettings]\nr.SSR.Quality=0\n");
    }

    #[test]
    fn malformed_utf16_is_left_alone_and_cleanup_can_retry() {
        let g = Game::new("broken", "Expedition 33", "Sandfall");
        let ini = g.write(INI, "[Audio]\n");
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        let saved = fs::read(&ini).unwrap();
        for bytes in [b"\xff\xfeX".as_slice(), b"\xff\xfe\x00\xd8"] {
            fs::write(&ini, bytes).unwrap();
            assert!(unreal(&g.0.join("data"), &g.0.join("common/Expedition 33"), None).is_err());
            assert_eq!(fs::read(&ini).unwrap(), bytes);
            assert!(g.0.join("data").join(RECORD).is_file());
        }
        fs::write(&ini, saved).unwrap();
        g.set("Expedition 33", None);
        assert_eq!(fs::read_to_string(ini).unwrap(), "[Audio]\n");
    }

    #[test]
    fn final_fantasy_keeps_it_elsewhere() {
        let name = "FINAL FANTASY VII REMAKE";
        let g = Game::new("ff7", name, "End");
        g.set(name, Some(Level::Low)).unwrap();
        assert!(g.user(&format!("Documents/My Games/{name}/Saved/Config/WindowsNoEditor/Engine.ini")).is_file());
        assert!(!g.user("AppData").exists());
    }

    #[test]
    fn other_games_are_left_alone() {
        let g = Game::new("other", "Game", "Proj");
        fs::remove_dir_all(g.0.join("common/Game/Engine")).unwrap();
        g.write("AppData/Local/Proj/Saved/Config/Windows/Engine.ini", "[A]\n");
        assert_eq!(g.set("Game", Some(Level::Lowest)), None);
        assert_eq!(unreal_project(&g.0.join("nowhere")), None);
        // one that was added to Steam by hand
        assert_eq!(unreal_project(&g.0.join("common/Game/Proj/Binaries/Win64")), None);
        fs::create_dir_all(g.0.join("common/Game/Engine")).unwrap();
        fs::create_dir_all(g.0.join("common/Game/Proj/Binaries/Win64")).unwrap();
        for start in ["Proj/Binaries/Win64", "Proj/Binaries/Win64/", ""] {
            assert_eq!(unreal_project(&g.0.join("common/Game").join(start)), Some(g.0.join("common/Game/Proj")));
        }
        fs::remove_dir_all(g.0.join("common/Game/Engine")).unwrap();
        // a game one folder down
        fs::create_dir_all(g.0.join("common/Game/WindowsNoEditor/Engine")).unwrap();
        fs::create_dir_all(g.0.join("common/Game/WindowsNoEditor/Deep/Content/Paks")).unwrap();
        assert_eq!(unreal_project(&g.0.join("common/Game")), Some(g.0.join("common/Game/WindowsNoEditor/Deep")));
    }

    #[test]
    fn a_locked_file_stays_locked() {
        let g = Game::new("locked", "Expedition 33", "Sandfall");
        let ini = g.write(INI, "[SystemSettings]\r\nr.Mine=1\r\n");
        fs::set_permissions(&ini, fs::Permissions::from_mode(0o444)).unwrap();
        g.set("Expedition 33", Some(Level::Low)).unwrap();
        assert!(fs::read_to_string(&ini).unwrap().contains(BEGIN));
        assert_eq!(fs::metadata(&ini).unwrap().permissions().mode() & 0o777, 0o444);
        g.set("Expedition 33", None);
        assert_eq!(fs::read_to_string(&ini).unwrap(), "[SystemSettings]\r\nr.Mine=1\r\n");
    }
}
