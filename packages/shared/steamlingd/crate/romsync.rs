// steamling-roms-sync: one games list from two places. Games live in ~/Emulation/ROMs on the
// handheld and in Emulation/ROMs on any microSD card; ES-DE reads ~/Emulation/Library, which this
// fills with links to both, one folder per system. Run at login (steamling-roms-init), when a card is
// mounted or removed (sdcard-mount.sh), and each time ES-DE starts (es-de-wrapper).
//
// It creates the per-system folders on the handheld and on every mounted card, so a card is ready to
// fill as soon as it is in. In Library it only ever adds and removes links, never real files: anything
// copied straight into Library stays put. A game on both the handheld and a card shows once, from
// the handheld.
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// ES-DE's own folder names. A folder only gives you a labelled place to put games: ES-DE still
/// shows a system once it has one.
pub const SYSTEMS: [&str; 45] = [
    "nes",
    "snes",
    "n64",
    "gb",
    "gbc",
    "gba",
    "nds",
    "n3ds",
    "genesis",
    "megadrive",
    "mastersystem",
    "gamegear",
    "segacd",
    "sega32x",
    "saturn",
    "dreamcast",
    "tg16",
    "tg-cd",
    "pcengine",
    "neogeo",
    "ngp",
    "ngpc",
    "cps1",
    "cps2",
    "cps3",
    "arcade",
    "mame",
    "atari2600",
    "atari7800",
    "atarilynx",
    "atarijaguar",
    "wonderswan",
    "wonderswancolor",
    "virtualboy",
    "psx",
    "ps2",
    "ps3",
    "psp",
    "psvita",
    "gc",
    "wii",
    "wiiu",
    "switch",
    "switch2",
    "xbox",
];

/// The mount points in a mountinfo file, with its octal escapes (\040 for a space) resolved.
fn mount_points(mountinfo: &[u8]) -> HashSet<PathBuf> {
    mountinfo
        .split(|&b| b == b'\n')
        .filter_map(|l| l.split(|&b| b == b' ').nth(4))
        .map(|raw| {
            let (mut out, mut i) = (Vec::with_capacity(raw.len()), 0);
            while i < raw.len() {
                let octal = (raw[i] == b'\\')
                    .then(|| raw.get(i + 1..i + 4))
                    .flatten()
                    .and_then(|d| std::str::from_utf8(d).ok())
                    .and_then(|d| u8::from_str_radix(d, 8).ok());
                out.push(octal.unwrap_or(raw[i]));
                i += if octal.is_some() { 4 } else { 1 };
            }
            PathBuf::from(OsString::from_vec(out))
        })
        .collect()
}

fn hidden(name: &OsStr) -> bool {
    name.as_bytes().first() == Some(&b'.')
}

/// Whether an error means there are no games to be had there, and not that the drive failed.
fn nothing(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR | libc::EACCES | libc::ELOOP))
}

/// The names in a folder that aren't hidden, sorted. All of them or an error: games on a drive that
/// fails aren't gone.
fn names(dir: &Path) -> io::Result<Vec<OsString>> {
    let entries = match fs::read_dir(dir) {
        Err(e) if nothing(&e) => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut v = entries.map(|e| e.map(|e| e.file_name())).collect::<io::Result<Vec<_>>>()?;
    v.retain(|n| !hidden(n));
    v.sort();
    Ok(v)
}

fn is_dir(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Err(e) if nothing(&e) => Ok(false),
        m => Ok(m?.is_dir()),
    }
}

type Game = (OsString, OsString);

/// The games on cards that are out right now: their links go (ES-DE would list games it cannot
/// start), but steam-sync keeps a favorite's Steam shortcut while its game is named here. One line
/// per game, "<system>/<name><TAB><where it was on the card>"; a game leaves the list once its card is
/// back in or the handheld has a copy.
fn read_away(path: &Path) -> BTreeMap<Game, PathBuf> {
    fs::read(path)
        .unwrap_or_default()
        .split(|&b| b == b'\n')
        .filter_map(|l| {
            let tab = l.iter().position(|&b| b == b'\t')?;
            let slash = l[..tab].iter().position(|&b| b == b'/')?;
            let os = |b: &[u8]| OsString::from_vec(b.to_vec());
            Some(((os(&l[..slash]), os(&l[slash + 1..tab])), PathBuf::from(os(&l[tab + 1..]))))
        })
        .collect()
}

/// `mounts` says what's mounted now. It's asked again once the games are known.
pub fn sync(emu: &Path, cards: &Path, mounts: &dyn Fn() -> HashSet<PathBuf>) -> io::Result<()> {
    let (local, lib) = (emu.join("ROMs"), emu.join("Library"));
    // Sources, highest priority first: the handheld, then each mounted card. A read-only card still
    // gets what is on it listed.
    let mut sources = vec![local.clone()];
    let now = mounts();
    let mounted: Vec<PathBuf> =
        names(cards).unwrap_or_default().into_iter().map(|n| cards.join(n)).filter(|d| now.contains(d)).collect();
    for card in &mounted {
        let roms = card.join("Emulation/ROMs");
        if fs::create_dir_all(&roms).is_ok() || is_dir(&roms)? {
            sources.push(roms);
        }
    }
    // Every system folder any source has, ours and any the user made.
    let mut systems: BTreeSet<OsString> = SYSTEMS.iter().map(OsString::from).collect();
    for src in &sources {
        for s in SYSTEMS {
            let _ = fs::create_dir_all(src.join(s));
        }
        for name in names(src)? {
            if is_dir(&src.join(&name))? {
                systems.insert(name);
            }
        }
    }
    fs::create_dir_all(&lib)?;

    // Every game there should be a link to, or None for a folder that can't be read.
    let mut games: BTreeMap<&OsString, Option<BTreeMap<OsString, PathBuf>>> = BTreeMap::new();
    for system in &systems {
        let mut wanted = Some(BTreeMap::new());
        for src in &sources {
            let dir = src.join(system);
            match (names(&dir), &mut wanted) {
                (Ok(names), Some(wanted)) => {
                    for name in names {
                        let game = dir.join(&name);
                        wanted.entry(name).or_insert(game); // the handheld's copy wins
                    }
                }
                (Err(e), _) => {
                    eprintln!("steamling-roms-sync: {}: {e}; its games stay as they were", dir.display());
                    wanted = None;
                }
                (_, None) => {}
            }
        }
        games.insert(system, wanted);
    }
    // A card that's pulled out while it's read looks like one whose games were deleted, and Steam's
    // shortcuts to the favorites among them would go. Its going out has another sync look again.
    let now = mounts();
    if let Some(gone) = mounted.iter().find(|m| !now.contains(*m)) {
        return Err(io::Error::other(format!("{} went out meanwhile", gone.display())));
    }

    let card_out = |target: &Path| target.starts_with(cards) && !mounted.iter().any(|m| target.starts_with(m));
    let away_file = lib.join(".away");
    let mut away = read_away(&away_file);
    away.retain(|_, target| card_out(target));

    // A folder of the user's that no source has any more can still hold links of ours.
    let stale = names(&lib)?.into_iter().filter(|n| !systems.contains(n)).collect::<Vec<_>>();
    for system in systems.iter().chain(&stale) {
        let dir = lib.join(system);
        let known = systems.contains(system);
        if known {
            let _ = fs::create_dir_all(&dir);
        }
        let Some(wanted) = games.remove(system).unwrap_or(Some(BTreeMap::new())) else { continue };
        // What's in Library's folder now: links with their targets, and real files, left alone.
        let mut there: HashSet<OsString> = HashSet::new();
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        // a system folder that is itself a link is the user's, and so is everything in it
        let ours = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir());
        for entry in entries.flatten() {
            let name = entry.file_name();
            let target = if ours && entry.file_type().is_ok_and(|t| t.is_symlink()) {
                fs::read_link(entry.path()).ok()
            } else {
                None
            };
            let Some(target) = target else {
                there.insert(name);
                continue;
            };
            let keep = wanted.get(&name) == Some(&target)
                || (!known && !target.starts_with(&local) && !target.starts_with(cards));
            if keep {
                there.insert(name);
                continue;
            }
            // Points at another copy now (the card's, before the handheld had one), or at a game no
            // source has any more (a removed card, a deleted game).
            let _ = fs::remove_file(entry.path());
            if card_out(&target) {
                away.insert((system.clone(), name), target);
            }
        }
        for (name, game) in &wanted {
            if !there.contains(name) {
                // Another sync (a card event while ES-DE starts) may have just made it.
                let _ = symlink(game, dir.join(name));
            }
        }
    }

    let mut text = Vec::new();
    for ((system, name), target) in &away {
        let breaks = |s: &OsStr| s.as_bytes().iter().any(|b| matches!(b, b'\n' | b'\t'));
        // back, or on the handheld now; a name the list's own format can't hold is left out
        if lib.join(system).join(name).exists() || breaks(system) || breaks(name) || breaks(target.as_os_str()) {
            continue;
        }
        text.extend([system.as_bytes(), b"/", name.as_bytes(), b"\t", target.as_os_str().as_bytes(), b"\n"].concat());
    }
    if fs::read(&away_file).ok().as_deref() != Some(&text[..]) {
        let tmp = lib.join(".away.tmp");
        fs::write(&tmp, &text)?;
        fs::rename(&tmp, &away_file)?;
    }
    Ok(())
}

/// Where microSD cards are mounted.
pub fn cards() -> PathBuf {
    let user = std::env::var_os("USER").filter(|v| !v.is_empty());
    Path::new("/run/media").join(user.unwrap_or_else(|| "deck".into()))
}

/// Everything that's mounted now.
pub fn mounted() -> HashSet<PathBuf> {
    mount_points(&fs::read("/proc/self/mountinfo").unwrap_or_default())
}

pub fn run(args: &[&str]) -> i32 {
    if args.first() == Some(&"--systems") {
        println!("{}", SYSTEMS.join("\n"));
        return 0;
    }
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty());
    let home = home.unwrap_or_else(|| crate::py::passwd_home().into());
    match sync(&Path::new(&home).join("Emulation"), &cards(), &mounted) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("steamling-roms-sync: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        root: PathBuf,
        emu: PathBuf,
        cards: PathBuf,
        mounts: HashSet<PathBuf>,
    }

    impl World {
        fn new(name: &str) -> World {
            let root = std::env::temp_dir().join(format!("steamlingd-roms-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let (emu, cards) = (root.join("Emulation"), root.join("media"));
            fs::create_dir_all(&emu).unwrap();
            fs::create_dir_all(cards.join("card")).unwrap();
            World { mounts: HashSet::from([cards.join("card")]), root, emu, cards }
        }
        fn put(&self, rel: &str) {
            let p = self.root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "x").unwrap();
        }
        fn sync(&self) {
            sync(&self.emu, &self.cards, &|| self.mounts.clone()).unwrap();
        }
        fn link(&self, rel: &str) -> Option<String> {
            let t = fs::read_link(self.emu.join("Library").join(rel)).ok()?;
            Some(t.strip_prefix(&self.root).unwrap_or(&t).to_string_lossy().into_owned())
        }
        fn away(&self) -> String {
            fs::read_to_string(self.emu.join("Library/.away")).unwrap()
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn one_list_from_both_places() {
        let w = World::new("both");
        w.put("Emulation/ROMs/snes/A b [!].sfc");
        w.put("Emulation/ROMs/snes/.hidden");
        w.put("Emulation/ROMs/snes/Both.sfc");
        w.put("media/card/Emulation/ROMs/snes/Both.sfc");
        w.put("media/card/Emulation/ROMs/snes/Tab\there.sfc");
        w.put("media/card/Emulation/ROMs/homebrew/Own.bin");
        w.put("Emulation/Library/snes/Real.sfc");
        w.sync();
        assert_eq!(w.link("snes/A b [!].sfc").as_deref(), Some("Emulation/ROMs/snes/A b [!].sfc"));
        assert_eq!(
            w.link("snes/Both.sfc").as_deref(),
            Some("Emulation/ROMs/snes/Both.sfc"),
            "the handheld's copy wins"
        );
        assert_eq!(w.link("snes/Tab\there.sfc").as_deref(), Some("media/card/Emulation/ROMs/snes/Tab\there.sfc"));
        assert_eq!(w.link("homebrew/Own.bin").as_deref(), Some("media/card/Emulation/ROMs/homebrew/Own.bin"));
        assert!(w.link("snes/.hidden").is_none());
        assert!(w.emu.join("Library/snes/Real.sfc").is_file());
        assert!(w.cards.join("card/Emulation/ROMs/ps2").is_dir() && w.emu.join("ROMs/ps2").is_dir());
        assert_eq!(w.away(), "");
    }

    #[test]
    fn a_card_going_out_and_coming_back() {
        let mut w = World::new("card");
        w.put("media/card/Emulation/ROMs/gba/Card.gba");
        w.put("media/card/Emulation/ROMs/homebrew/Own.bin");
        w.put("Emulation/ROMs/gba/Local.gba");
        w.sync();
        let mounts = std::mem::take(&mut w.mounts);
        w.sync();
        assert!(w.link("gba/Card.gba").is_none() && w.link("homebrew/Own.bin").is_none());
        assert!(w.link("gba/Local.gba").is_some());
        let card = w.cards.join("card/Emulation/ROMs");
        assert_eq!(
            w.away(),
            format!("gba/Card.gba\t{0}/gba/Card.gba\nhomebrew/Own.bin\t{0}/homebrew/Own.bin\n", card.display())
        );
        // still out: the list stays, and the file isn't written again
        let before = fs::metadata(w.emu.join("Library/.away")).unwrap().modified().unwrap();
        w.sync();
        assert_eq!(fs::metadata(w.emu.join("Library/.away")).unwrap().modified().unwrap(), before);
        w.mounts = mounts;
        w.sync();
        assert!(w.link("gba/Card.gba").is_some());
        assert_eq!(w.away(), "");
    }

    #[test]
    fn a_card_pulled_out_while_its_read_keeps_its_games() {
        let w = World::new("pulled");
        w.put("media/card/Emulation/ROMs/gba/Card.gba");
        w.sync();
        // it's there when the sync starts, and its games aren't when it looks
        let card = w.cards.join("card");
        let asked = std::cell::Cell::new(0);
        let mounts = || {
            asked.set(asked.get() + 1);
            if asked.get() == 1 {
                fs::rename(&card, w.root.join("pulled")).unwrap();
                fs::create_dir(&card).unwrap();
                return w.mounts.clone();
            }
            HashSet::new()
        };
        assert!(sync(&w.emu, &w.cards, &mounts).is_err());
        assert_eq!(w.link("gba/Card.gba").as_deref(), Some("media/card/Emulation/ROMs/gba/Card.gba"));
        // the sync that follows its going out
        sync(&w.emu, &w.cards, &HashSet::new).unwrap();
        assert!(w.link("gba/Card.gba").is_none() && w.away().starts_with("gba/Card.gba\t"));
    }

    #[test]
    fn links_follow_the_games() {
        let w = World::new("follow");
        w.put("media/card/Emulation/ROMs/nes/Game.nes");
        w.sync();
        w.put("Emulation/ROMs/nes/Game.nes");
        w.sync();
        assert_eq!(w.link("nes/Game.nes").as_deref(), Some("Emulation/ROMs/nes/Game.nes"));
        fs::remove_file(w.emu.join("ROMs/nes/Game.nes")).unwrap();
        w.sync();
        assert_eq!(w.link("nes/Game.nes").as_deref(), Some("media/card/Emulation/ROMs/nes/Game.nes"));
        fs::remove_file(w.cards.join("card/Emulation/ROMs/nes/Game.nes")).unwrap();
        w.sync();
        assert!(w.link("nes/Game.nes").is_none());
        assert_eq!(w.away(), "", "deleted, not away");
    }

    #[test]
    fn a_link_of_the_users_own_stays_in_a_folder_of_their_own() {
        let w = World::new("own");
        fs::create_dir_all(w.emu.join("Library/mine")).unwrap();
        symlink("/somewhere/else.rom", w.emu.join("Library/mine/else.rom")).unwrap();
        w.sync();
        assert!(w.link("mine/else.rom").is_some());
    }

    #[test]
    fn mount_points_with_spaces() {
        let m = mount_points(
            b"36 35 179:1 / /run/media/deck/My\\040Card rw - exfat /dev/x rw\n22 1 0:5 / /dev rw - devtmpfs d rw\n",
        );
        assert!(m.contains(Path::new("/run/media/deck/My Card")) && m.contains(Path::new("/dev")));
    }
}
