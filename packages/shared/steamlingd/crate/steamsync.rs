// steamling-steam-sync - writes ES-DE, every starred ES-DE favorite, Heroic and the game streaming
// apps (Moonlight, chiaki-ng, Greenlight) that are installed into Steam's shortcuts.vdf, per
// logged-in account (favorites as `steamling-play <system> "<rom>"` entries). MUST run while
// Steam is DOWN: Steam rewrites shortcuts.vdf wholesale on exit. Entries carry
// DevkitGameID="steamling" and each run replaces exactly that owned subset, so a user's own
// shortcuts survive, and so does what Steam and the user put in ours: when it was last played, an
// icon, whether it's hidden, launch options in front of our own.
use crate::xml;
use std::fs;
use std::path::{Path, PathBuf};

const ES_DE_EXE: &str = "\"/usr/bin/es-de\"";
const PLAY: &str = "/usr/bin/steamling-play";
// Per-game CPU scheduler / fan picks reach emulators through the launcher; Steam appends what
// follows %command% as arguments, so the ROM args ride behind it.
const LAUNCH: &str = "steamling-game-launch %command%";
const OWNER: &str = "steamling";
const TAG: &str = "Steamling";
const HEROIC: &str = "/usr/bin/heroic";
// Streaming apps get a tile once installed. Greenlight is a Flatpak (system-wide or --user, as
// the cloud gaming guide has it), so it is looked for in both places.
const STREAMERS: [(&str, &str, &str); 2] =
    [("Moonlight", "/usr/bin/moonlight", "moonlight"), ("chiaki-ng", "/usr/bin/chiaki", "chiaki-ng")];
const GREENLIGHT: &str = "io.github.unknownskl.greenlight";
const FLATPAK: &str = "/usr/bin/flatpak";
const ES_DE_ICON: &str = "/opt/steamling/es-de/icon.png";
const ES_DE_ART: &str = "/opt/steamling/es-de/steam";
/// The other apps' pictures (steamling-steam), a folder each, with its icon.
const TILES: &str = "/usr/share/steamling/steam-tiles";
/// Steam's name for each picture of a shortcut, after its appid, and ours.
const ART: [(&str, &str); 4] = [("p", "capsule"), ("", "wide"), ("_hero", "hero"), ("_logo", "logo")];
const TYPE_MAP: u8 = 0x00;
const TYPE_STR: u8 = 0x01;
const TYPE_INT: u8 = 0x02;
const END: u8 = 0x08;

/// A binary VDF value; a map keeps its keys in order, and a repeated key keeps its first place
/// with its last value, as a Python dict does.
#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Map(Vec<(String, Vdf)>),
    Str(String),
    /// Text that isn't UTF-8, in a shortcut of the user's own: it goes back as it was.
    Bytes(Vec<u8>),
    Int(i32),
}

impl Vdf {
    fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

fn insert(map: &mut Vec<(String, Vdf)>, key: String, value: Vdf) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => map.push((key, value)),
    }
}

pub fn parse_map(data: &[u8], mut pos: usize) -> Result<(Vec<(String, Vdf)>, usize), String> {
    let mut out = Vec::new();
    loop {
        let t = *data.get(pos).ok_or("index out of range")?;
        if t == END {
            return Ok((out, pos + 1));
        }
        pos += 1;
        let key_end = pos + data[pos..].iter().position(|&b| b == 0).ok_or("subsection not found")?;
        let key = String::from_utf8_lossy(&data[pos..key_end]).into_owned();
        pos = key_end + 1;
        match t {
            TYPE_MAP => {
                let (m, p) = parse_map(data, pos)?;
                insert(&mut out, key, Vdf::Map(m));
                pos = p;
            }
            TYPE_STR => {
                let end = pos + data[pos..].iter().position(|&b| b == 0).ok_or("subsection not found")?;
                let text = String::from_utf8(data[pos..end].to_vec());
                insert(&mut out, key, text.map_or_else(|e| Vdf::Bytes(e.into_bytes()), Vdf::Str));
                pos = end + 1;
            }
            TYPE_INT => {
                let b = data.get(pos..pos + 4).ok_or("unpack_from requires a buffer of at least 4 bytes")?;
                insert(&mut out, key, Vdf::Int(i32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                pos += 4;
            }
            _ => return Err(format!("unknown vdf type 0x{t:02x} at {pos}")),
        }
    }
}

pub fn dump_map(map: &[(String, Vdf)], out: &mut Vec<u8>) {
    for (k, v) in map {
        let key = |out: &mut Vec<u8>, t: u8| {
            out.push(t);
            out.extend_from_slice(k.as_bytes());
            out.push(0);
        };
        match v {
            Vdf::Map(m) => {
                key(out, TYPE_MAP);
                dump_map(m, out);
            }
            Vdf::Int(i) => {
                key(out, TYPE_INT);
                out.extend_from_slice(&i.to_le_bytes());
            }
            Vdf::Str(s) => {
                key(out, TYPE_STR);
                out.extend_from_slice(s.as_bytes());
                out.push(0);
            }
            Vdf::Bytes(b) => {
                key(out, TYPE_STR);
                out.extend_from_slice(b);
                out.push(0);
            }
        }
    }
    out.push(END);
}

/// Python's shlex.quote.
pub fn shell_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".into();
    }
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c)) {
        return s.into();
    }
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// The number Steam gives a shortcut, which also names its artwork.
fn app_id(appname: &str, exe: &str) -> u32 {
    crate::dsu::crc32(format!("{exe}{appname}").as_bytes()) | 0x8000_0000
}

fn make_entry(home: &str, appname: &str, exe: &str, launch_options: &str) -> Vdf {
    let appid = app_id(appname, exe);
    let s = |v: &str| Vdf::Str(v.to_string());
    Vdf::Map(vec![
        ("appid".into(), Vdf::Int(appid as i32)),
        ("appname".into(), s(appname)),
        ("exe".into(), s(exe)),
        ("StartDir".into(), s(&format!("\"{home}\""))),
        ("icon".into(), s("")),
        ("ShortcutPath".into(), s("")),
        ("LaunchOptions".into(), s(launch_options)),
        ("IsHidden".into(), Vdf::Int(0)),
        ("AllowDesktopConfig".into(), Vdf::Int(1)),
        ("AllowOverlay".into(), Vdf::Int(1)),
        ("OpenVR".into(), Vdf::Int(0)),
        ("Devkit".into(), Vdf::Int(0)),
        ("DevkitGameID".into(), s(OWNER)),
        ("DevkitOverrideAppID".into(), Vdf::Int(0)),
        ("LastPlayTime".into(), Vdf::Int(0)),
        ("FlatpakAppID".into(), s("")),
        ("tags".into(), Vdf::Map(vec![("0".into(), s(TAG))])),
    ])
}

/// The ROM directory is ES-DE's 'ROMDirectory' setting, the ONE knob for moving ROMs. The
/// settings file is a rootless XML fragment, so it's searched, not parsed. Empty or absent means
/// ES-DE's default ~/ROMs.
fn rom_dir(home: &str) -> String {
    let text = fs::read_to_string(format!("{home}/ES-DE/settings/es_settings.xml")).unwrap_or_default();
    match rom_setting(&text, home) {
        val if val.is_empty() => format!("{home}/ROMs"),
        val => val,
    }
}

/// The folder ES-DE's settings name, or nothing.
pub fn rom_setting(settings: &str, home: &str) -> String {
    let mut val = String::new();
    let mut rest = settings;
    while let Some(i) = rest.find("name=\"ROMDirectory\"") {
        let after = &rest[i + "name=\"ROMDirectory\"".len()..];
        let trimmed = after.trim_start();
        if trimmed.len() < after.len() {
            if let Some(v) = trimmed.strip_prefix("value=\"").and_then(|v| v.split_once('"')) {
                val = v.0.trim().to_string();
                break;
            }
        }
        rest = after;
    }
    // ES-DE writes a folder called "Me & You" as "Me &amp; You".
    val = crate::xml::unescape(&val).unwrap_or(val);
    match val.strip_prefix('~') {
        Some(r) => format!("{home}{r}"),
        None => val,
    }
}

/// Games steamling-roms-sync took out of the library because their microSD card is out, as
/// "<system>/<name>" (its ~/Emulation/Library/.away).
fn away_games(roms: &str) -> Vec<String> {
    fs::read_to_string(format!("{roms}/.away"))
        .map(|t| {
            t.lines().filter(|l| l.contains('\t')).map(|l| l.split('\t').next().unwrap_or("").to_string()).collect()
        })
        .unwrap_or_default()
}

/// os.path.normpath for absolute paths.
fn normpath(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for c in path.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(c),
        }
    }
    format!("/{}", parts.join("/"))
}

/// os.path.splitext(os.path.basename(path))[0]
fn stem(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    let lead = base.len() - base.trim_start_matches('.').len();
    match base[lead..].rfind('.') {
        Some(i) => base[..lead + i].to_string(),
        None => base.to_string(),
    }
}

fn favorites(home: &str) -> Vec<Vdf> {
    let roms = rom_dir(home);
    let away = away_games(&roms);
    let gamelists = format!("{home}/ES-DE/gamelists");
    let mut found: Vec<(String, String, String)> = Vec::new();
    let mut lists: Vec<PathBuf> = crate::sys::list(&gamelists)
        .into_iter()
        .map(|s| Path::new(&gamelists).join(s).join("gamelist.xml"))
        .filter(|p| p.is_file())
        .collect();
    lists.sort();
    for gl in lists {
        let system = gl.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("").to_string();
        // This runs on game mode's black screen, and a scraped gamelist can run to megabytes:
        // only one with a favorite in it is worth parsing.
        let Ok(data) = fs::read(&gl) else { continue };
        if !data.windows(9).any(|w| w == b"<favorite") {
            continue;
        }
        let root = match xml::gamelist(&String::from_utf8_lossy(&data)) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[steamling-steam-sync] {}: bad XML ({e}) — skipped", gl.display());
                continue;
            }
        };
        let mut games = Vec::new();
        root.iter("game", &mut games);
        for game in games {
            if game.findtext("favorite").unwrap_or("").trim().to_lowercase() != "true" {
                continue;
            }
            let mut path = game.findtext("path").unwrap_or("").trim().to_string();
            if path.is_empty() {
                continue;
            }
            if let Some(rel) = path.strip_prefix("./") {
                path = format!("{roms}/{system}/{rel}");
            }
            // A game on a microSD card that isn't in right now keeps its Steam entry: dropping
            // it would take the shortcut, its artwork and its place in the library away until a
            // later login with the card in. Its link in ~/Emulation/Library is gone by now
            // (steamling-roms-sync removes it and lists the game in .away); a link left in a
            // system folder roms-sync does not manage still points at the card.
            let norm = normpath(&path);
            let rel = norm.strip_prefix(&format!("{}/", normpath(&roms))).unwrap_or("..");
            let key = rel.split('/').take(2).collect::<Vec<_>>().join("/");
            let on_card = away.contains(&key)
                || fs::read_link(&path).is_ok_and(|t| t.to_string_lossy().starts_with("/run/media/"));
            if !Path::new(&path).exists() && !on_card && !path.starts_with("/run/media/") {
                eprintln!("[steamling-steam-sync] favorite missing on disk, skipped: {path}");
                continue;
            }
            let name = game.findtext("name").unwrap_or("").trim().to_string();
            let name = if name.is_empty() { stem(&path) } else { name };
            found.push((system.clone(), name, path));
        }
    }
    // Steam derives a shortcut's appid from its exe and name, and every favorite shares one exe,
    // so two favorites with one name (Tetris on gb and nes) would share an appid, and with it
    // their artwork and play time. Those get their system in the name; the rest keep theirs, so
    // existing shortcuts keep their appids.
    let count = |n: &str| found.iter().filter(|(_, m, _)| m == n).count();
    found
        .iter()
        .map(|(system, name, path)| {
            let title = if count(name) > 1 { format!("{name} ({system})") } else { name.clone() };
            // Steam hands the launch options to a shell, so the path is quoted for one: inside plain
            // double quotes a "$" or a backtick in a ROM's name was expanded and the ROM not found.
            make_entry(home, &title, &format!("\"{PLAY}\""), &format!("{LAUNCH} {system} {}", shell_quote(path)))
        })
        .collect()
}

/// An app's tile, and the folder of its pictures.
struct Tile {
    entry: Vdf,
    appid: u32,
    art: PathBuf,
}

impl Tile {
    fn new(home: &str, name: &str, exe: &str, options: &str, icon: &Path, art: PathBuf) -> Tile {
        let mut entry = make_entry(home, name, exe, options);
        if let (Vdf::Map(m), true) = (&mut entry, icon.is_file()) {
            insert(m, "icon".into(), Vdf::Str(icon.to_string_lossy().into_owned()));
        }
        Tile { entry, appid: app_id(name, exe), art }
    }

    fn es_de(home: &str) -> Tile {
        Tile::new(home, "ES-DE", ES_DE_EXE, LAUNCH, Path::new(ES_DE_ICON), ES_DE_ART.into())
    }

    /// One of the other apps, with its pictures in `folder` of TILES.
    fn app(home: &str, name: &str, exe: &str, options: &str, folder: &str) -> Tile {
        let art = Path::new(TILES).join(folder);
        Tile::new(home, name, &format!("\"{exe}\""), options, &art.join("icon.png"), art)
    }
}

/// Puts the pictures in `art` where Steam looks for a shortcut's own artwork. One that is there
/// already stays, whatever its type: the user may have picked it.
fn artwork(cfgdir: &Path, appid: u32, art: &Path) -> std::io::Result<()> {
    let grid = cfgdir.join("grid");
    fs::create_dir_all(&grid)?;
    let there = crate::sys::list(&grid);
    for (suffix, name) in ART {
        let stem = format!("{appid}{suffix}");
        let ours = art.join(format!("{name}.png"));
        if !ours.is_file() || there.iter().any(|f| f.rsplit_once('.').is_some_and(|(s, _)| s == stem)) {
            continue;
        }
        // Under another name first, so Steam never finds half a picture
        let tmp = grid.join(format!(".{stem}.steamling-tmp"));
        fs::copy(&ours, &tmp).and_then(|_| fs::rename(&tmp, grid.join(format!("{stem}.png")))).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })?;
    }
    Ok(())
}

/// What Steam's file has for one of our entries, with only what makes it ours brought up to date.
fn renewed(old: &Vdf, new: &Vdf) -> Vdf {
    const OURS: [&str; 5] = ["appid", "appname", "exe", "StartDir", "DevkitGameID"];
    let (Vdf::Map(old), Vdf::Map(new)) = (old, new) else { return new.clone() };
    let mut out = old.clone();
    for (key, value) in new {
        // Steam has spelled some of them "AppName" and "Exe"
        let Some((_, there)) = out.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) else {
            out.push((key.clone(), value.clone()));
            continue;
        };
        let keep = match (key.as_str(), &*there, value) {
            ("LaunchOptions", Vdf::Str(there), Vdf::Str(ours)) => there.ends_with(ours.as_str()),
            // An icon we have now, for an entry from before we had one
            ("icon", Vdf::Str(there), Vdf::Str(_)) => !there.is_empty(),
            _ => !OURS.contains(&key.as_str()),
        };
        if !keep {
            *there = value.clone();
        }
    }
    Vdf::Map(out)
}

fn sync(cfgdir: &Path, desired: &[Vdf]) -> std::io::Result<()> {
    let path = cfgdir.join("shortcuts.vdf");
    let mut shortcuts: Vec<(String, Vdf)> = Vec::new();
    // A file that is there but can't be read is an error, not an empty list to write over.
    let data = if path.exists() { fs::read(&path)? } else { Vec::new() };
    if data.len() > 2 {
        let parsed = (|| {
            if data[0] != TYPE_MAP {
                return Err("unexpected leading byte".to_string());
            }
            let start = data[1..].iter().position(|&b| b == 0).ok_or("subsection not found")? + 2;
            parse_map(&data, start).map(|(m, _)| m)
        })();
        match parsed {
            Ok(m) => shortcuts = m,
            Err(e) => {
                eprintln!("[steamling-steam-sync] {}: unparseable ({e}) — leaving untouched", path.display());
                return Ok(());
            }
        }
    }
    // legacy ES-DE entries carry no DevkitGameID, so they are matched by appname instead.
    let owned = |v: &Vdf| matches!(v.get("DevkitGameID"), Some(Vdf::Str(s)) if s == OWNER);
    let kept: Vec<Vdf> = shortcuts
        .iter()
        .map(|(_, v)| v.clone())
        .filter(|v| matches!(v, Vdf::Map(_)))
        .filter(|v| !owned(v))
        .filter(|v| {
            let name = match v.get("appname").or_else(|| v.get("AppName")) {
                Some(Vdf::Str(s)) => s.clone(),
                Some(Vdf::Int(i)) => i.to_string(),
                _ => String::new(),
            };
            name.to_lowercase() != "es-de"
        })
        .collect();
    let before = |new: &Vdf| shortcuts.iter().map(|(_, v)| v).find(|v| owned(v) && v.get("appid") == new.get("appid"));
    let ours = desired.iter().map(|new| before(new).map_or_else(|| new.clone(), |old| renewed(old, new)));
    let merged: Vec<(String, Vdf)> =
        kept.iter().cloned().chain(ours).enumerate().map(|(i, e)| (i.to_string(), e)).collect();
    let mut blob = vec![TYPE_MAP];
    blob.extend_from_slice(b"shortcuts\0");
    dump_map(&merged, &mut blob);
    blob.push(END);
    let account = cfgdir.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
    if !shortcuts.is_empty() && blob == data {
        println!("[steamling-steam-sync] {account}: up to date");
        return Ok(());
    }
    let tmp = cfgdir.join("shortcuts.vdf.steamling-tmp");
    fs::write(&tmp, &blob).and_then(|()| fs::rename(&tmp, &path)).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })?;
    println!("[steamling-steam-sync] {account}: {} steamling entries + {} untouched", desired.len(), kept.len());
    Ok(())
}

fn flatpak_installed(home: &str, app: &str) -> bool {
    ["/var/lib/flatpak".to_string(), format!("{home}/.local/share/flatpak")]
        .iter()
        .any(|root| Path::new(root).join("app").join(app).join("current").is_dir())
}

pub fn run(_args: &[&str]) -> i32 {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
    // What's installed decides the tiles: a removed layer's entries are pruned with it.
    let mut tiles = Vec::new();
    let mut games = Vec::new();
    if Path::new("/usr/bin/es-de").exists() && Path::new(PLAY).exists() {
        tiles.push(Tile::es_de(&home));
        games = favorites(&home);
    }
    // ES-DE's entry comes first, then its favorites, then the other apps
    let first = tiles.len();
    if Path::new(HEROIC).exists() {
        tiles.push(Tile::app(&home, "Heroic Games Launcher", HEROIC, "", "heroic"));
    }
    for (name, exe, folder) in STREAMERS {
        if Path::new(exe).exists() {
            tiles.push(Tile::app(&home, name, exe, "", folder));
        }
    }
    if Path::new(FLATPAK).exists() && flatpak_installed(&home, GREENLIGHT) {
        tiles.push(Tile::app(&home, "Greenlight", FLATPAK, &format!("run {GREENLIGHT}"), "greenlight"));
    }
    let entries = |t: &[Tile]| t.iter().map(|t| t.entry.clone()).collect::<Vec<_>>();
    let desired = [entries(&tiles[..first]), games, entries(&tiles[first..])].concat();
    let userdata = format!("{home}/.local/share/Steam/userdata");
    for account in crate::sys::list(&userdata) {
        let cfgdir = Path::new(&userdata).join(&account).join("config");
        if account == "0" || !cfgdir.is_dir() {
            continue; // 0 is the anonymous placeholder account
        }
        if let Err(e) = sync(&cfgdir, &desired) {
            eprintln!("[steamling-steam-sync] {}: {e}", cfgdir.display());
        }
        for tile in &tiles {
            if let Err(e) = artwork(&cfgdir, tile.appid, &tile.art) {
                eprintln!("[steamling-steam-sync] {}: {}: {e}", cfgdir.display(), tile.art.display());
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_like_shlex() {
        assert_eq!(
            shell_quote("/home/deck/Emulation/Library/snes/Mario.sfc"),
            "/home/deck/Emulation/Library/snes/Mario.sfc"
        );
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's $5"), "'it'\"'\"'s $5'");
        assert_eq!(shell_quote(""), "''");
    }

    #[test]
    fn names() {
        assert_eq!(stem("/r/snes/Super Mario World (USA).sfc"), "Super Mario World (USA)");
        assert_eq!(stem("/r/x/.hidden"), ".hidden");
        assert_eq!(stem("/r/x/a.b.c"), "a.b");
        assert_eq!(normpath("/a//b/./c/../d"), "/a/b/d");
    }

    #[test]
    fn switch_favorites_with_the_same_name_and_an_alternative_emulator() {
        let home = std::env::temp_dir().join(format!("steamling-favorites-{}", std::process::id()));
        let choice = "<alternativeEmulator><label>Lichii (Standalone)</label></alternativeEmulator>";
        let games = "<gameList><game><path>./One &amp; Two.nup</path><favorite>true</favorite>\
                     <name>One &amp; Two</name></game></gameList>";
        for (system, header) in [("switch", choice), ("switch2", "")] {
            let dir = home.join("ES-DE/gamelists").join(system);
            let roms = home.join("ROMs").join(system);
            fs::create_dir_all(&dir).unwrap();
            fs::create_dir_all(&roms).unwrap();
            fs::write(roms.join("One & Two.nup"), "").unwrap();
            fs::write(dir.join("gamelist.xml"), format!("<?xml version=\"1.0\"?>\n{header}\n{games}")).unwrap();
        }
        let entries = favorites(home.to_str().unwrap());
        assert_eq!(entries.len(), 2);
        for (entry, system) in entries.iter().zip(["switch", "switch2"]) {
            assert_eq!(entry.get("appname"), Some(&Vdf::Str(format!("One & Two ({system})"))));
            let path = format!("{}/ROMs/{system}/One & Two.nup", home.display());
            assert_eq!(
                entry.get("LaunchOptions"),
                Some(&Vdf::Str(format!("{LAUNCH} {system} {}", shell_quote(&path))))
            );
        }
        assert!(xml::parse(&format!("{choice}{games}")).is_err());
        assert!(xml::gamelist(choice).is_err());
        assert!(xml::gamelist(&format!("{games}{games}")).is_err());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn what_steam_and_the_user_put_in_our_shortcuts_stays() {
        let dir = std::env::temp_dir().join(format!("steamlingd-shortcuts-{}/42/config", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("shortcuts.vdf");
        let game = |rom: &str| make_entry("/home/deck", "Tetris", "\"play\"", &format!("{LAUNCH} gb {rom}"));
        let heroic = || make_entry("/home/deck", "Heroic", "\"/usr/bin/heroic\"", "");
        sync(&dir, &[game("/a.gb"), heroic()]).unwrap();
        let set = |n: usize, key: &str, value: Vdf| {
            let data = fs::read(&file).unwrap();
            let mut all = parse_map(&data, 11).unwrap().0;
            let Vdf::Map(entry) = &mut all[n].1 else { panic!() };
            insert(entry, key.into(), value);
            let mut blob = b"\0shortcuts\0".to_vec();
            dump_map(&all, &mut blob);
            blob.push(END);
            fs::write(&file, blob).unwrap();
        };
        let get = |n: usize, key: &str| {
            let all = parse_map(&fs::read(&file).unwrap(), 11).unwrap().0;
            all[n].1.get(key).cloned()
        };
        let text = |t: &str| Some(Vdf::Str(t.into()));
        // Steam notes when it was played, and the user gives it an icon and more in front
        set(0, "LastPlayTime", Vdf::Int(1_700_000_000));
        set(0, "icon", Vdf::Str("/icon.png".into()));
        set(0, "LaunchOptions", Vdf::Str(format!("MANGOHUD=1 {LAUNCH} gb /a.gb")));
        set(1, "LaunchOptions", Vdf::Str("LANG=de_DE.UTF-8 %command%".into()));
        set(1, "sortas", Vdf::Str("a".into()));
        let before = fs::read(&file).unwrap();
        sync(&dir, &[game("/a.gb"), heroic()]).unwrap();
        assert_eq!(fs::read(&file).unwrap(), before);
        // the game has moved, so its options are ours again
        sync(&dir, &[game("/b.gb"), heroic()]).unwrap();
        assert_eq!(get(0, "LaunchOptions"), text(&format!("{LAUNCH} gb /b.gb")));
        assert_eq!((get(0, "LastPlayTime"), get(0, "icon")), (Some(Vdf::Int(1_700_000_000)), text("/icon.png")));
        assert_eq!((get(1, "LaunchOptions"), get(1, "sortas")), (text("LANG=de_DE.UTF-8 %command%"), text("a")));
        // no longer a favorite
        sync(&dir, &[heroic()]).unwrap();
        assert_eq!((get(0, "appname"), get(0, "sortas")), (text("Heroic"), text("a")));
        fs::remove_dir_all(dir.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn a_tile_gets_its_artwork_and_the_users_own_stays() {
        let dir = std::env::temp_dir().join(format!("steamlingd-artwork-{}", std::process::id()));
        let (cfg, art) = (dir.join("config"), dir.join("art"));
        fs::create_dir_all(cfg.join("grid")).unwrap();
        fs::create_dir_all(&art).unwrap();
        for (_, name) in ART {
            fs::write(art.join(format!("{name}.png")), name).unwrap();
        }
        let id = app_id("ES-DE", ES_DE_EXE);
        let grid = |f: String| cfg.join("grid").join(f);
        // a background of the user's own, and another shortcut's tile
        fs::write(grid(format!("{id}_hero.jpg")), "mine").unwrap();
        fs::write(grid("42p.png".into()), "other").unwrap();
        artwork(&cfg, id, &art).unwrap();
        let mut files = crate::sys::list(cfg.join("grid"));
        files.sort();
        let mut want = vec![
            "42p.png".to_string(),
            format!("{id}.png"),
            format!("{id}_hero.jpg"),
            format!("{id}_logo.png"),
            format!("{id}p.png"),
        ];
        want.sort();
        assert_eq!(files, want);
        assert_eq!(fs::read_to_string(grid(format!("{id}p.png"))).unwrap(), "capsule");
        // an entry from before gets the icon, one the user picked stays
        let icon = |e: &Vdf| e.get("icon").cloned();
        let old = make_entry("/home/deck", "ES-DE", ES_DE_EXE, LAUNCH);
        let ours = art.join("logo.png");
        let tile = Tile::new("/home/deck", "ES-DE", ES_DE_EXE, LAUNCH, &ours, art.clone());
        assert_eq!(tile.appid, id);
        assert_eq!(icon(&renewed(&old, &tile.entry)), Some(Vdf::Str(ours.to_string_lossy().into_owned())));
        // no icon to give, so none is named
        let bare = Tile::new("/home/deck", "ES-DE", ES_DE_EXE, LAUNCH, &art.join("none.png"), art.clone());
        assert_eq!(icon(&bare.entry), Some(Vdf::Str(String::new())));
        let Vdf::Map(mut m) = old else { panic!() };
        insert(&mut m, "icon".into(), Vdf::Str("/mine.png".into()));
        assert_eq!(icon(&renewed(&Vdf::Map(m), &tile.entry)), Some(Vdf::Str("/mine.png".into())));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn vdf_round_trip_keeps_order_and_bytes() {
        let e = make_entry("/home/deck", "ES-DE", "\"/usr/bin/es-de\"", LAUNCH);
        let mut blob = vec![TYPE_MAP];
        blob.extend_from_slice(b"shortcuts\0");
        dump_map(&[("0".into(), e)], &mut blob);
        blob.push(END);
        let (m, end) = parse_map(&blob, 11).unwrap();
        assert_eq!(end, blob.len() - 1);
        let mut again = vec![TYPE_MAP];
        again.extend_from_slice(b"shortcuts\0");
        dump_map(&m, &mut again);
        again.push(END);
        assert_eq!(again, blob);
        assert!(parse_map(&[0x05, b'k', 0], 0).is_err());
    }

    #[test]
    fn a_name_that_is_not_utf8_comes_back_as_it_was() {
        let raw = b"\x01exe\0\"/games/\x83Q\x81[\x83\x80.exe\"\0\x08";
        let (map, _) = parse_map(raw, 0).unwrap();
        let mut out = Vec::new();
        dump_map(&map, &mut out);
        assert_eq!(out, raw);
    }
}
