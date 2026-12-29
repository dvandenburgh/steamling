// card-prefixes - Steam keeps a game's Windows folder (its Proton prefix, steamapps/compatdata/<id>)
// on the drive the game is on. On a microSD card that made every start and every Proton update wait
// for thousands of small files, and each save or log a game wrote held up what it was reading. So a
// card's prefixes live on the handheld, and what's worth keeping is copied back to the card when a
// game closes: the card still works in another handheld, saves included.
//
// sdcard-mount.sh puts two mounts on the card, and Steam and Proton see nothing unusual:
//   steamapps/compatdata        the store's folder on the handheld (<store>/prefixes)
//   steamapps/compatdata.card   what the card itself has there
// A prefix that hasn't been moved yet is a link in the first to the second, and runs from the card.
//
//   prepare <raw> <store>   before Steam sees the card: links for what isn't here yet, and anything
//                           another handheld saved on the card since
//   settle <store>          moves prefixes here while no game runs, or back if that's turned off
//   watch <id>              waits for a game to close, then copies its saves to the card
//
// Saves are what's at stake, so: nothing is removed that wasn't copied and checked first, a file is
// always replaced whole, and where both sides changed the newer wins and the other goes to
// <store>/conflicts.
use crate::wait::Process;
use crate::{romsync, sys};
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::ffi::{CString, OsStr, OsString};
use std::fs;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const STORES: &str = "/home/deck/.local/share/steamling/cards";
const CONF: &str = "/etc/steamling/card.conf";
/// What the card's own folder is called next to the one Steam uses (sdcard-mount.sh has it too).
const RAW: &str = "compatdata.card";
const RESERVE: u64 = 5 << 30;
/// What was the same on both sides last time, a file per prefix.
const KNOWN: &str = "on-card";
/// Its name before. What's in there says the card has saves it never got: RAW showed the handheld's own
/// folder then, so they were compared with themselves.
const KNOWN_WRONG: &str = "known";
/// A file on its way, moved into place once it's whole.
const COPYING: &str = ".steamling-copy";

#[derive(Debug)]
enum Stop {
    /// A game started: the card is its now.
    Game,
    NoRoom,
    Failed(io::Error, PathBuf),
}

type Done<T> = Result<T, Stop>;

/// Whether to stop and let go of the card. `true` for an answer as of now, `false` for a recent one.
type Interrupted<'a> = &'a dyn Fn(bool) -> bool;

trait At<T> {
    fn at(self, path: &Path) -> Done<T>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, path: &Path) -> Done<T> {
        self.map_err(|e| Stop::Failed(e, path.into()))
    }
}

/// What a file is, as far as telling whether it changed goes.
#[derive(Clone, Debug, PartialEq)]
enum Stamp {
    File { size: u64, time: i128 },
    Link(OsString),
}

impl Stamp {
    fn of(path: &Path) -> Option<Stamp> {
        Stamp::read(path).ok().flatten()
    }

    /// None for what's not there and what's neither a file nor a link. One that can't be read is an
    /// error, so that it doesn't pass for one that was deleted.
    fn read(path: &Path) -> io::Result<Option<Stamp>> {
        let m = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            m => m?,
        };
        Ok(if m.is_file() {
            Some(Stamp::File {
                size: m.size(),
                time: i128::from(m.mtime()) * 1_000_000_000 + i128::from(m.mtime_nsec()),
            })
        } else if m.file_type().is_symlink() {
            Some(Stamp::Link(fs::read_link(path)?.into()))
        } else {
            None
        })
    }

    fn newer_than(&self, other: &Stamp) -> bool {
        matches!((self, other), (Stamp::File { time: a, .. }, Stamp::File { time: b, .. }) if a > b)
    }
}

/// Files by their path in lower case, because the card doesn't tell "Save.dat" from "save.dat" and
/// neither does Windows.
type Files = BTreeMap<String, (PathBuf, Stamp)>;

fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn remove(path: &Path) -> io::Result<()> {
    if is_dir(path) {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn cstr(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| io::ErrorKind::InvalidInput.into())
}

/// Wine keeps a file's DOS attributes in one of these. A drive that can't take them does without.
fn copy_xattrs(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (cstr(from)?, cstr(to)?);
    let mut names = vec![0u8; 4096];
    // SAFETY: NUL-terminated paths and names, and buffers with their own lengths.
    unsafe {
        let n = libc::llistxattr(from.as_ptr(), names.as_mut_ptr().cast(), names.len());
        for name in names[..n.max(0) as usize].split(|&b| b == 0).filter(|n| n.starts_with(b"user.")) {
            let Ok(name) = CString::new(name) else { continue };
            let mut value = vec![0u8; 65536];
            let n = libc::lgetxattr(from.as_ptr(), name.as_ptr(), value.as_mut_ptr().cast(), value.len());
            if n >= 0 {
                libc::lsetxattr(to.as_ptr(), name.as_ptr(), value.as_ptr().cast(), n as usize, 0);
            }
        }
    }
    Ok(())
}

fn set_time(path: &Path, m: &fs::Metadata) -> io::Result<()> {
    let t = |s, n| libc::timespec { tv_sec: s, tv_nsec: n };
    let times = [t(m.atime(), m.atime_nsec()), t(m.mtime(), m.mtime_nsec())];
    let path = cstr(path)?;
    // SAFETY: a NUL-terminated path and two timespecs.
    if unsafe { libc::utimensat(libc::AT_FDCWD, path.as_ptr(), times.as_ptr(), 0) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Copies one file or link over whatever is at `to`, which has the old one or the new one whole
/// at any time. Returns what was copied. `lasting`: it's on the drive before it's in place.
fn copy(from: &Path, to: &Path, lasting: bool) -> io::Result<Stamp> {
    let gone = || io::Error::from(io::ErrorKind::NotFound);
    let tmp = to.with_file_name(COPYING);
    let clear = || match remove(&tmp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    // A game may write to it meanwhile. Then it's copied again.
    for _ in 0..5 {
        clear()?;
        let stamp = Stamp::of(from).ok_or_else(gone)?;
        if let Stamp::Link(target) = &stamp {
            symlink(target, &tmp)?;
        } else {
            let about = fs::metadata(from)?;
            fs::copy(from, &tmp)?;
            copy_xattrs(from, &tmp)?;
            set_time(&tmp, &about)?;
            if lasting {
                fs::File::open(&tmp)?.sync_all()?;
            }
            if Stamp::of(from).as_ref() != Some(&stamp) || Stamp::of(&tmp).as_ref() != Some(&stamp) {
                continue;
            }
        }
        if is_dir(to) {
            fs::remove_dir_all(to)?;
        }
        fs::rename(&tmp, to)?;
        return Ok(stamp);
    }
    clear()?;
    Err(io::Error::other("it kept changing"))
}

/// Swaps two paths on one drive in a single step.
fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    let (a, b) = (cstr(a)?, cstr(b)?);
    // SAFETY: two NUL-terminated paths.
    let r = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn sync_drive(path: &Path) -> io::Result<()> {
    let f = fs::File::open(path)?;
    // SAFETY: syncfs takes any open file on the drive.
    if unsafe { libc::syncfs(f.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn free_on(path: &Path) -> u64 {
    let Ok(path) = cstr(path) else { return 0 };
    // SAFETY: statvfs fills the struct it's handed.
    unsafe {
        let mut fs: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut fs) == 0 {
            fs.f_bavail as u64 * fs.f_frsize as u64
        } else {
            0
        }
    }
}

fn tree_size(dir: &Path) -> u64 {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|e| if is_dir(&e.path()) { tree_size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()
}

/// Makes `to` the same as `from`, copying only what differs, and returns how much did.
fn mirror(from: &Path, to: &Path, lasting: bool, interrupted: Interrupted) -> Done<usize> {
    let mut changed = 0;
    if !is_dir(to) {
        if fs::symlink_metadata(to).is_ok() {
            fs::remove_file(to).at(to)?;
        }
        fs::create_dir_all(to).at(to)?;
        changed += 1;
    }
    let mut names = HashSet::new();
    for e in fs::read_dir(from).at(from)? {
        let e = e.at(from)?;
        if e.file_name() == COPYING {
            continue;
        }
        let (a, b) = (e.path(), to.join(e.file_name()));
        names.insert(key(Path::new(&e.file_name())));
        if is_dir(&a) {
            changed += mirror(&a, &b, lasting, interrupted)?;
        } else if let Some(stamp) = Stamp::read(&a).at(&a)? {
            if Stamp::of(&b).as_ref() != Some(&stamp) {
                if interrupted(false) {
                    return Err(Stop::Game);
                }
                copy(&a, &b, lasting).at(&a)?;
                changed += 1;
            }
        }
        // sockets and the like stay behind
    }
    for e in fs::read_dir(to).at(to)?.flatten() {
        if !names.contains(&key(Path::new(&e.file_name()))) {
            remove(&e.path()).at(&e.path())?;
            changed += 1;
        }
    }
    let mode = fs::metadata(from).at(from)?.permissions().mode();
    let _ = fs::set_permissions(to, fs::Permissions::from_mode(mode | 0o700));
    Ok(changed)
}

/// A path the way it's spelled in `dir`, as far as it exists there. A second "local" next to "Local"
/// would hide one of them from Windows programs.
fn spelled(dir: &Path, rel: &Path) -> PathBuf {
    let mut at = dir.to_path_buf();
    for name in rel {
        let exact = at.join(name);
        if fs::symlink_metadata(&exact).is_err() {
            let like = |n: &String| key(Path::new(n)) == key(Path::new(name));
            if let Some(other) = sys::list(&at).into_iter().find(like) {
                at.push(other);
                continue;
            }
        }
        at = exact;
    }
    at
}

/// Whether a path inside drive_c holds nothing a player would miss: Windows itself, which Proton
/// makes anew, programs, which their installers do, and what's temporary.
fn unimportant(rel: &Path) -> bool {
    let names: Vec<String> = rel.iter().map(|n| n.to_string_lossy().to_lowercase()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    match names[..] {
        ["windows" | "program files" | "program files (x86)" | "vrclient" | "openxr"] => true,
        ["users", _, "temp"] => true,
        ["users", _, "appdata", "local", "temp" | "d3dscache" | "crashdumps"] => true,
        ["users", _, "appdata", "local", "microsoft", "windows", "inetcache"] => true,
        _ => names.last() == Some(&COPYING),
    }
}

/// What a player would miss of a prefix: saves and settings. All of them or an error: a folder that
/// couldn't be read would otherwise look like one whose saves the player had deleted.
fn saves(prefix: &Path) -> Done<Files> {
    fn walk(prefix: &Path, dir: &Path, found: &mut Files) -> Done<()> {
        let at = prefix.join(dir);
        let entries = match fs::read_dir(&at) {
            // gone since its own folder was read, or never there
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            entries => entries.at(&at)?,
        };
        for e in entries {
            let e = e.at(&at)?;
            let rel = dir.join(e.file_name());
            if rel.strip_prefix("pfx/drive_c").is_ok_and(unimportant) {
                continue;
            }
            if is_dir(&e.path()) {
                walk(prefix, &rel, found)?;
            } else if let Some(stamp) = Stamp::read(&e.path()).at(&e.path())? {
                found.insert(key(&rel), (rel, stamp));
            }
        }
        Ok(())
    }
    let mut found = Files::new();
    walk(prefix, Path::new("pfx/drive_c"), &mut found)?;
    // Some games keep their settings in the registry. This is the user's part of it. The other one
    // says which settings files Lower Graphics has changed.
    for rel in ["pfx/user.reg", crate::lowgraphics::RECORD].map(PathBuf::from) {
        if let Some(stamp) = Stamp::read(&prefix.join(&rel)).at(prefix)? {
            found.insert(key(&rel), (rel, stamp));
        }
    }
    Ok(found)
}

/// The ids Steam has a game running for, with the process that lasts as long as the game does.
fn games() -> Vec<(i32, String)> {
    let ids = sys::list("/proc").into_iter().filter_map(|n| n.parse::<i32>().ok());
    ids.filter_map(|pid| {
        let line = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let mut args = line.split(|&b| b == 0).skip_while(|a| *a != b"SteamLaunch");
        let id = args.nth(1)?.strip_prefix(b"AppId=")?;
        Some((pid, String::from_utf8_lossy(id).into_owned()))
    })
    .collect()
}

/// Sleeps until a process that isn't ours has ended.
fn wait_for(pid: i32) {
    if let Ok(Some(process)) = Process::open(pid) {
        while !process.ends_within(Duration::from_secs(60)) && !sys::stopping() {}
    }
}

/// Where a prefix that's still on the card is, seen from the folder Steam uses.
fn on_card(id: &str) -> PathBuf {
    Path::new("..").join(RAW).join(id)
}

struct Card {
    /// The card's own folder.
    raw: PathBuf,
    store: PathBuf,
    /// Always left free on the handheld.
    reserve: u64,
}

/// What was the same on both sides last time: which folder it was here, and its files.
struct Known {
    folder: String,
    files: Files,
}

/// What tells a folder from another one in its place: its inode number, which some drives use again,
/// and when it was made. The drive's own number would be a new one at every boot (btrfs).
fn identity(dir: &Path) -> io::Result<String> {
    let m = fs::metadata(dir)?;
    let made = m.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default();
    Ok(format!("{} {}", m.ino(), made.as_nanos()))
}

impl Card {
    fn here(&self, id: &str) -> PathBuf {
        self.store.join("prefixes").join(id)
    }

    /// The prefixes on a side, and whether each really is there and not just a link.
    fn ids(dir: &Path) -> Vec<(String, bool)> {
        sys::list(dir).into_iter().filter(|n| !n.starts_with('.')).map(|n| (n.clone(), is_dir(&dir.join(&n)))).collect()
    }

    /// The ones that are here, or the ones that are on the card and could be. That leaves out links
    /// of the user's own, on either side.
    fn moved(&self, here: bool) -> Vec<String> {
        let ours =
            |id: &String| fs::read_link(self.here(id)).is_ok_and(|to| to == on_card(id)) && is_dir(&self.raw.join(id));
        let all = Card::ids(&self.store.join("prefixes")).into_iter();
        all.filter(|(id, real)| if here { *real } else { !real && ours(id) }).map(|(id, _)| id).collect()
    }

    /// Held for as long as the file is open, by one of settle and watch at a time.
    fn lock(&self) -> io::Result<fs::File> {
        let f = fs::File::create(self.store.join("lock"))?;
        // SAFETY: an open file.
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } == 0 {
            Ok(f)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    // ---- what was the same on both sides last time

    fn known_file(&self, id: &str) -> PathBuf {
        self.store.join(KNOWN).join(id)
    }

    /// Nothing for a folder that isn't the one that was written down: the game was removed and
    /// installed again since, and what's on the card is all there is of the old one.
    fn known(&self, id: &str) -> Files {
        let read = || -> Option<Known> {
            let text = fs::read(self.known_file(id)).ok()?;
            // each field ends in a NUL, which no path has
            let mut fields = text.split(|&b| b == 0);
            let folder = String::from_utf8(fields.next()?.to_vec()).ok()?;
            let count: usize = std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
            let mut files = Files::new();
            for _ in 0..count {
                let rel = PathBuf::from(OsString::from_vec(fields.next()?.to_vec()));
                let (what, value) = (fields.next()?, fields.next()?);
                let stamp = if what == b"link" {
                    Stamp::Link(OsString::from_vec(value.to_vec()))
                } else {
                    let number = |b: &[u8]| std::str::from_utf8(b).ok()?.parse::<i128>().ok();
                    Stamp::File { size: number(what)? as u64, time: number(value)? }
                };
                files.insert(key(&rel), (rel, stamp));
            }
            Some(Known { folder, files })
        };
        let folder = identity(&self.here(id)).ok();
        read().filter(|k| Some(&k.folder) == folder.as_ref()).map(|k| k.files).unwrap_or_default()
    }

    fn remember(&self, id: &str, files: &Files) -> io::Result<()> {
        let mut text = format!("{}\0{}\0", identity(&self.here(id))?, files.len()).into_bytes();
        for (rel, stamp) in files.values() {
            text.extend_from_slice(rel.as_os_str().as_bytes());
            text.push(0);
            match stamp {
                Stamp::File { size, time } => text.extend_from_slice(format!("{size}\0{time}\0").as_bytes()),
                Stamp::Link(target) => {
                    text.extend_from_slice(b"link\0");
                    text.extend_from_slice(target.as_bytes());
                    text.push(0);
                }
            }
        }
        let (file, tmp) = (self.known_file(id), self.store.join(KNOWN).join(format!(".{id}")));
        fs::write(&tmp, text)?;
        fs::rename(tmp, file)
    }

    // ---- saves, both ways

    /// Puts a copy of the side that loses with the others that did.
    fn keep_aside(&self, id: &str, file: &Path, rel: &Path, side: &str) -> Done<()> {
        let when = sys::local_time(sys::unix_now() as i64).replace(':', "-");
        let all = self.store.join("conflicts").join(id);
        let places =
            (1..).map(
                |n| if n == 1 { format!("{when} from the {side}") } else { format!("{when} from the {side} ({n})") },
            );
        let to = places.map(|p| all.join(p).join(rel)).find(|to| fs::symlink_metadata(to).is_err()).unwrap_or_default();
        fs::create_dir_all(to.parent().unwrap_or(&to)).at(&to)?;
        copy(file, &to, true).at(file)?;
        eprintln!("{id}: both sides changed {}; the {side}'s is in {}", rel.display(), to.display());
        Ok(())
    }

    /// Takes over what changed on the card since it was last in this handheld.
    fn take_from_card(&self, id: &str) -> Done<()> {
        let (raw, here) = (self.raw.join(id), self.here(id));
        let (known, ours, theirs) = match (saves(&here), saves(&raw)) {
            (Ok(ours), Ok(theirs)) => (self.known(id), ours, theirs),
            // The other games' still can be. `save` puts what's new on the card aside, not over it.
            (Err(why), _) | (_, Err(why)) => {
                eprintln!("{id}: saves not taken from the card: {why:?}");
                return Ok(());
            }
        };
        for (k, (rel, theirs)) in theirs {
            if known.get(&k).is_some_and(|(_, s)| *s == theirs) {
                continue;
            }
            let to = spelled(&here, &rel);
            if let Some((our_rel, our)) = ours.get(&k) {
                if *our == theirs {
                    continue;
                }
                if known.get(&k).is_none_or(|(_, s)| s != our) {
                    // changed here too
                    if !theirs.newer_than(our) {
                        self.keep_aside(id, &raw.join(&rel), &rel, "card")?;
                        continue;
                    }
                    self.keep_aside(id, &to, our_rel, "handheld")?;
                }
            }
            fs::create_dir_all(to.parent().unwrap_or(&to)).at(&to)?;
            copy(&raw.join(&rel), &to, true).at(&to)?;
        }
        Ok(())
    }

    /// Copies what changed here to the card. The card isn't even looked at if nothing did.
    fn save(&self, id: &str) -> Done<usize> {
        let (raw, here) = (self.raw.join(id), self.here(id));
        if !is_dir(&here) {
            return Ok(0);
        }
        let mut ours = saves(&here)?;
        let known = self.known(id);
        if ours == known {
            return Ok(0);
        }
        let known = if is_dir(&raw) { known } else { Files::new() };
        // Without the rest of it, a registry would make Proton take the card's for a whole prefix.
        if !is_dir(&raw.join("pfx/drive_c/windows")) {
            ours.remove("pfx/user.reg");
        }
        let (mut same, mut changed) = (Files::new(), 0);
        for (k, (rel, our)) in ours {
            let to = raw.join(&rel);
            if known.get(&k).is_none_or(|(_, s)| *s != our) {
                let there = Stamp::read(&to).at(&to)?;
                if there.as_ref() != Some(&our) {
                    if there.is_some() && there.as_ref() != known.get(&k).map(|(_, s)| s) {
                        self.keep_aside(id, &to, &rel, "card")?;
                    }
                    fs::create_dir_all(to.parent().unwrap_or(&to)).at(&to)?;
                    let copied = copy(&here.join(&rel), &to, true).at(&to)?;
                    changed += 1;
                    same.insert(k, (rel, copied));
                    continue;
                }
            }
            same.insert(k, (rel, our));
        }
        for (k, (rel, was)) in known {
            let there = raw.join(rel);
            if !same.contains_key(&k) && k != "pfx/user.reg" && Stamp::of(&there).as_ref() == Some(&was) {
                fs::remove_file(&there).at(&there)?;
                changed += 1;
            }
        }
        self.remember(id, &same).at(&here)?;
        Ok(changed)
    }

    // ---- whole prefixes

    /// Before Steam sees the card.
    fn prepare(&self) -> Done<()> {
        for d in ["prefixes", "moving", KNOWN] {
            let d = self.store.join(d);
            fs::create_dir_all(&d).at(&d)?;
        }
        let _ = fs::remove_dir_all(self.store.join(KNOWN_WRONG));
        let path = self.store.join("card");
        fs::write(&path, self.raw.as_os_str().as_bytes()).at(&path)?;
        let there = Card::ids(&self.raw);
        for (id, _) in &there {
            let here = self.here(id);
            if is_dir(&here) {
                self.take_from_card(id)?;
                continue;
            }
            if fs::symlink_metadata(&here).is_err() {
                symlink(on_card(id), &here).at(&here)?;
            }
            let _ = fs::remove_file(self.known_file(id));
        }
        for (id, _) in Card::ids(&self.store.join("prefixes")) {
            let here = self.here(&id);
            if !there.iter().any(|(n, _)| *n == id) && fs::read_link(&here).is_ok_and(|to| to == on_card(&id)) {
                fs::remove_file(&here).at(&here)?;
            }
        }
        Ok(())
    }

    /// From the card to here. The card keeps its copy.
    fn bring(&self, id: &str, interrupted: Interrupted) -> Done<()> {
        let (raw, here, moving) = (self.raw.join(id), self.here(id), self.store.join("moving").join(id));
        // some of it may be here from before a game started
        if free_on(&self.store) + tree_size(&moving) < tree_size(&raw) + self.reserve {
            return Err(Stop::NoRoom);
        }
        self.settle_down(&raw, &moving, false, interrupted)?;
        sync_drive(&moving).at(&moving)?;
        if interrupted(true) {
            return Err(Stop::Game);
        }
        exchange(&moving, &here).at(&here)?;
        fs::remove_file(&moving).at(&moving)?;
        self.remember(id, &saves(&here)?).at(&here)
    }

    /// From here to the card, all of it.
    fn give_back(&self, id: &str, interrupted: Interrupted) -> Done<()> {
        let (raw, here, moving) = (self.raw.join(id), self.here(id), self.store.join("moving").join(id));
        self.settle_down(&here, &raw, true, interrupted)?;
        sync_drive(&raw).at(&raw)?;
        if interrupted(true) {
            return Err(Stop::Game);
        }
        if fs::symlink_metadata(&moving).is_ok() {
            remove(&moving).at(&moving)?;
        }
        symlink(on_card(id), &moving).at(&moving)?;
        exchange(&moving, &here).at(&here)?;
        let _ = fs::remove_file(self.known_file(id));
        fs::remove_dir_all(&moving).at(&moving)
    }

    /// Mirrors until there's nothing left to do, so the last look found both sides the same.
    fn settle_down(&self, from: &Path, to: &Path, lasting: bool, interrupted: Interrupted) -> Done<()> {
        for _ in 0..5 {
            if mirror(from, to, lasting, interrupted)? == 0 {
                return Ok(());
            }
        }
        Err(Stop::Failed(io::Error::other("it kept changing"), from.into()))
    }

    /// For Governor.
    fn report(&self, on: bool, busy: Option<&str>, note: &str) {
        let (here, card) = (self.moved(true).len(), self.moved(false).len());
        let text = serde_json::json!({ "on": on, "here": here, "card": card, "busy": busy, "note": note });
        let _ = sys::atomic_write(&self.store.join("status"), &text.to_string());
    }

    /// Moves prefixes to where they belong, whenever no game runs.
    fn settle(&self, on: bool, game: &dyn Fn() -> Option<i32>) -> i32 {
        let quiet = || {
            while let Some(pid) = game().filter(|_| !sys::stopping()) {
                wait_for(pid);
            }
        };
        // Looking for a game means going through every process, so not for every file.
        let looked = Cell::new(Instant::now());
        let interrupted = |now: bool| {
            if now || looked.get().elapsed() > Duration::from_millis(250) {
                looked.set(Instant::now());
                return sys::stopping() || game().is_some();
            }
            false
        };
        let mut note = "";
        if on {
            // what a crash or an empty battery kept from getting there
            for id in self.moved(true) {
                quiet();
                if let Err(Stop::Failed(e, path)) = self.lock().at(&self.store).and_then(|_l| self.save(&id)) {
                    eprintln!("{id}: saves not copied to the card: {}: {e}", path.display());
                    note = "saves";
                }
            }
        }
        let mut left: Vec<String> = self.moved(!on);
        // half a copy of something that has gone since
        for half in sys::list(self.store.join("moving")).into_iter().filter(|n| !left.contains(n)) {
            let _ = remove(&self.store.join("moving").join(half));
        }
        while let Some(id) = left.first().cloned() {
            self.report(on, None, note);
            quiet();
            if sys::stopping() {
                break;
            }
            self.report(on, Some(&id), note);
            let Ok(_lock) = self.lock() else { return 1 };
            // the game may have been removed since
            let there = self.moved(!on).contains(&id);
            let result = match (there, on) {
                (false, _) => Ok(()),
                (_, true) => self.bring(&id, &interrupted),
                (_, false) => self.give_back(&id, &interrupted),
            };
            match result {
                // the next round goes on where this one was
                Err(Stop::Game) => continue,
                Err(Stop::NoRoom) => {
                    let _ = remove(&self.store.join("moving").join(&id));
                    note = "room";
                }
                Err(Stop::Failed(e, path)) => {
                    eprintln!("{id}: stays where it is: {}: {e}", path.display());
                    note = "failed";
                }
                Ok(()) if there => eprintln!("{id}: now on the {}", if on { "handheld" } else { "card" }),
                Ok(()) => {}
            }
            left.remove(0);
        }
        self.report(on, None, note);
        0
    }
}

/// On unless it's turned off.
fn is_on(conf: &str) -> bool {
    let conf = fs::read_to_string(conf).unwrap_or_default();
    conf.lines()
        .filter_map(|l| l.trim().strip_prefix("WINDOWS_FOLDERS="))
        .next_back()
        .is_none_or(|v| v.trim_matches('"') != "card")
}

impl Card {
    /// Whether this store is the one that's on the card now, with the card's own folder next to it. Two
    /// cards with the same name are mounted in the same place, and the saves of one aren't the other's.
    fn is_in(&self) -> bool {
        let folder = |p: &Path| fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
        let ours = folder(&self.store.join("prefixes"));
        ours.is_some() && folder(&self.raw.with_file_name("compatdata")) == ours && folder(&self.raw) != ours
    }
}

/// The cards that are in, by what `prepare` wrote down.
fn cards(stores: &Path) -> Vec<Card> {
    let stores = sys::list(stores).into_iter().map(|n| stores.join(n));
    // without the mount, its folder is an empty one
    let mounts = romsync::mounted();
    let open = |store: PathBuf| {
        let raw = PathBuf::from(OsString::from_vec(fs::read(store.join("card")).ok()?));
        let card = Card { raw, store, reserve: RESERVE };
        (mounts.contains(&card.raw) && card.is_in()).then_some(card)
    };
    stores.filter_map(open).collect()
}

fn watch(id: &str) -> i32 {
    for (pid, _) in games().into_iter().filter(|(_, game)| game == id) {
        wait_for(pid);
    }
    let mut code = 0;
    for card in cards(Path::new(STORES)).into_iter().filter(|c| is_dir(&c.here(id))) {
        match card.lock().at(&card.store).and_then(|_l| card.save(id)) {
            Ok(n) => eprintln!("{id}: {n} files copied to the card"),
            Err(why) => {
                eprintln!("{id}: saves not copied to the card: {why:?}");
                code = 1;
            }
        }
    }
    code
}

pub fn run(args: &[OsString]) -> i32 {
    let args: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
    let text = |a: &OsStr| a.to_string_lossy().into_owned();
    match args[..] {
        [what, raw, store] if what == "prepare" => {
            match (Card { raw: raw.into(), store: store.into(), reserve: RESERVE }).prepare() {
                Ok(()) => 0,
                Err(why) => {
                    eprintln!("steamling-card-prefixes: {why:?}");
                    1
                }
            }
        }
        [what, store] if what == "settle" => {
            sys::catch_stop();
            let Some(card) = cards(Path::new(STORES)).into_iter().find(|c| c.store.as_os_str() == store) else {
                return 0;
            };
            card.settle(is_on(CONF), &|| games().first().map(|(pid, _)| *pid))
        }
        [what, id] if what == "watch" => {
            sys::catch_stop();
            watch(&text(id))
        }
        _ => {
            eprintln!("usage: steamling-card-prefixes prepare <raw> <store> | settle <store> | watch <id>");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Test {
        dir: PathBuf,
        card: Card,
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl Test {
        fn new(name: &str) -> Test {
            let dir = std::env::temp_dir().join(format!("steamling-card-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            // as the mounts have it: `prefixes` seen as the card's compatdata, next to its own
            let store = dir.join("store");
            let raw = store.join(RAW);
            fs::create_dir_all(&raw).unwrap();
            Test { dir, card: Card { raw, store, reserve: 0 } }
        }
        fn write(&self, side: &Path, rel: &str, text: &str, age: i64) {
            let p = side.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            let t = libc::timespec { tv_sec: 1_700_000_000 - age, tv_nsec: 123_456_789 };
            let c = cstr(&p).unwrap();
            assert_eq!(unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), [t, t].as_ptr(), 0) }, 0);
        }
        /// A prefix on the card, as Proton makes one.
        fn prefix(&self, id: &str) {
            for (rel, text) in [
                ("version", "11"),
                ("pfx/user.reg", "reg"),
                ("pfx/system.reg", "sys"),
                ("pfx/drive_c/windows/system32/d3d11.dll", "dll"),
                ("pfx/drive_c/users/steamuser/Saved Games/one.sav", "one"),
                ("pfx/drive_c/users/steamuser/AppData/Local/Temp/junk", "junk"),
            ] {
                self.write(&self.card.raw.join(id), rel, text, 1000);
            }
            symlink("/", self.card.raw.join(id).join("pfx/z")).unwrap();
        }
        fn here(&self, id: &str, rel: &str) -> String {
            fs::read_to_string(self.card.here(id).join(rel)).unwrap_or_else(|_| "-".into())
        }
        fn there(&self, id: &str, rel: &str) -> String {
            fs::read_to_string(self.card.raw.join(id).join(rel)).unwrap_or_else(|_| "-".into())
        }
        fn aside(&self) -> Vec<String> {
            fn walk(dir: &Path, out: &mut Vec<String>) {
                for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                    if is_dir(&e.path()) {
                        walk(&e.path(), out);
                    } else {
                        out.push(fs::read_to_string(e.path()).unwrap());
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.card.store.join("conflicts"), &mut out);
            out.sort();
            out
        }
    }

    const SAVE: &str = "pfx/drive_c/users/steamuser/Saved Games/one.sav";
    const DLL: &str = "pfx/drive_c/windows/system32/d3d11.dll";

    #[test]
    fn a_prefix_moves_and_its_saves_go_back() {
        let t = Test::new("moves");
        t.prefix("7");
        t.card.prepare().unwrap();
        // before it's moved it runs from the card
        assert!(!is_dir(&t.card.here("7")));
        assert_eq!(t.here("7", SAVE), "one");
        assert_eq!(t.card.settle(true, &|| None), 0);
        assert!(is_dir(&t.card.here("7")));
        assert_eq!(Stamp::of(&t.card.here("7").join(DLL)), Stamp::of(&t.card.raw.join("7").join(DLL)));
        assert_eq!(fs::read_link(t.card.here("7").join("pfx/z")).unwrap(), Path::new("/"));
        assert!(sys::list(t.card.store.join("moving")).is_empty());

        // nothing changed: nothing to do
        assert_eq!(t.card.save("7").unwrap(), 0);
        let here = t.card.here("7");
        t.write(&here, SAVE, "two", 10);
        t.write(&here, "pfx/user.reg", "reg2", 10);
        t.write(&here, "pfx/drive_c/users/steamuser/AppData/Local/New/a.sav", "new", 10);
        t.write(&here, "pfx/drive_c/users/steamuser/AppData/Local/Temp/junk", "junk2", 10);
        t.write(&here, DLL, "newer dll", 10);
        assert_eq!(t.card.save("7").unwrap(), 3);
        assert_eq!((t.there("7", SAVE), t.there("7", "pfx/user.reg")), ("two".into(), "reg2".into()));
        assert_eq!(t.there("7", "pfx/drive_c/users/steamuser/AppData/Local/New/a.sav"), "new");
        assert_eq!((t.there("7", DLL), t.there("7", "pfx/system.reg")), ("dll".into(), "sys".into()));
        assert_eq!(t.card.save("7").unwrap(), 0);

        // a save the game deletes goes from the card too
        fs::remove_file(here.join(SAVE)).unwrap();
        assert_eq!(t.card.save("7").unwrap(), 1);
        assert_eq!(t.there("7", SAVE), "-");
        assert!(t.aside().is_empty());
    }

    #[test]
    fn two_cards_with_one_name() {
        let t = Test::new("names");
        let apps = t.dir.join("SDCARD/steamapps");
        let card = |store: &str| Card { raw: apps.join(RAW), store: t.dir.join(store), reserve: 0 };
        let (old, new) = (card("old"), card("new"));
        for d in [old.store.join("prefixes"), new.store.join("prefixes"), apps.join(RAW)] {
            fs::create_dir_all(d).unwrap();
        }
        assert!(!old.is_in() && !new.is_in());
        // a link stands in for the mount
        symlink(new.store.join("prefixes"), apps.join("compatdata")).unwrap();
        assert!(!old.is_in() && new.is_in());
        // and here the card's own folder is out of reach behind the handheld's
        fs::remove_dir(apps.join(RAW)).unwrap();
        symlink(new.store.join("prefixes"), apps.join(RAW)).unwrap();
        assert!(!new.is_in());
    }

    #[test]
    fn saves_that_were_only_said_to_be_on_the_card_get_there() {
        let t = Test::new("said");
        t.card.prepare().unwrap();
        t.write(&t.card.here("7"), SAVE, "one", 10);
        // what an earlier version left: the handheld's files, noted as the card's
        t.card.remember("7", &saves(&t.card.here("7")).unwrap()).unwrap();
        fs::rename(t.card.store.join(KNOWN), t.card.store.join(KNOWN_WRONG)).unwrap();
        t.card.prepare().unwrap();
        assert!(!t.card.store.join(KNOWN_WRONG).exists());
        t.card.settle(true, &|| None);
        assert_eq!(t.there("7", SAVE), "one");
    }

    #[test]
    fn what_another_handheld_saved_is_taken_over() {
        let t = Test::new("elsewhere");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        let raw = t.card.raw.join("7");
        t.write(&raw, SAVE, "from the deck", 5);
        t.write(&raw, "pfx/drive_c/users/steamuser/saved games/two.sav", "another", 5);
        t.write(&raw, DLL, "the deck's dll", 5);
        t.card.prepare().unwrap();
        assert_eq!(t.here("7", SAVE), "from the deck");
        // in the folder there is, not in a second one
        assert_eq!(t.here("7", "pfx/drive_c/users/steamuser/Saved Games/two.sav"), "another");
        assert_eq!(t.here("7", DLL), "dll");
        assert!(t.aside().is_empty());
    }

    #[test]
    fn both_sides_changed_and_nothing_is_lost() {
        let t = Test::new("both");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        let (raw, here) = (t.card.raw.join("7"), t.card.here("7"));
        t.write(&raw, SAVE, "card, newer", 5);
        t.write(&here, SAVE, "here, older", 9);
        t.card.prepare().unwrap();
        assert_eq!(t.here("7", SAVE), "card, newer");
        assert_eq!(t.aside(), ["here, older"]);
        t.card.save("7").unwrap();
        t.write(&raw, SAVE, "card, older", 4);
        t.write(&here, SAVE, "here, newer", 3);
        t.card.prepare().unwrap();
        t.card.save("7").unwrap();
        assert_eq!((t.here("7", SAVE), t.there("7", SAVE)), ("here, newer".into(), "here, newer".into()));
        assert_eq!(t.aside(), ["card, older", "card, older", "here, older"]);
    }

    #[test]
    fn what_a_dead_battery_kept_from_the_card_gets_there_later() {
        let t = Test::new("late");
        t.prefix("7");
        t.write(&t.card.raw.join("7"), "pfx/drive_c/users/steamuser/Saved Games/old.sav", "old", 1000);
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        let here = t.card.here("7");
        t.write(&here, SAVE, "played", 1);
        fs::remove_file(here.join("pfx/drive_c/users/steamuser/Saved Games/old.sav")).unwrap();
        // the card has nothing new, so what's here stands
        t.card.prepare().unwrap();
        assert_eq!((t.here("7", SAVE), t.there("7", SAVE)), ("played".into(), "one".into()));
        t.card.settle(true, &|| None);
        assert_eq!(t.there("7", SAVE), "played");
        assert_eq!(t.there("7", "pfx/drive_c/users/steamuser/Saved Games/old.sav"), "-");
        assert!(t.aside().is_empty());
    }

    #[test]
    fn a_folder_that_cant_be_read_isnt_one_without_saves() {
        // Root reads everything, so this thread is somebody else. The calls themselves are, unlike
        // libc's, only for the thread.
        let root = unsafe { libc::geteuid() } == 0;
        if root {
            assert_eq!(unsafe { libc::syscall(libc::SYS_setresuid, -1, 65534, -1) }, 0);
        }
        let t = Test::new("unread");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        let games = t.card.here("7").join(SAVE).parent().unwrap().to_path_buf();
        t.write(&t.card.here("7"), "pfx/drive_c/users/steamuser/Documents/two.sav", "two", 1);
        fs::set_permissions(&games, fs::Permissions::from_mode(0o300)).unwrap();
        assert!(t.card.save("7").is_err());
        assert_eq!(t.there("7", SAVE), "one");
        // and what another handheld saved isn't put over a file that can't be seen
        t.write(&t.card.raw.join("7"), SAVE, "elsewhere", 5);
        t.card.prepare().unwrap();
        assert_eq!(t.here("7", SAVE), "one");
        fs::set_permissions(&games, fs::Permissions::from_mode(0o700)).unwrap();
        t.card.prepare().unwrap();
        assert_eq!(t.here("7", SAVE), "elsewhere");
        drop(t);
        if root {
            assert_eq!(unsafe { libc::syscall(libc::SYS_setresuid, -1, 0, -1) }, 0);
        }
    }

    #[test]
    fn a_new_game_leaves_its_saves_on_the_card_without_passing_for_a_whole_prefix() {
        let t = Test::new("new");
        t.card.prepare().unwrap();
        let here = t.card.here("8");
        for rel in ["version", "pfx/user.reg", DLL, SAVE] {
            t.write(&here, rel, rel, 1);
        }
        assert_eq!(t.card.save("8").unwrap(), 1);
        assert_eq!(t.there("8", SAVE), SAVE);
        // Proton makes the rest itself as long as there's no registry
        assert_eq!((t.there("8", "pfx/user.reg"), t.there("8", "version")), ("-".into(), "-".into()));
        t.card.prepare().unwrap();
        assert!(is_dir(&here) && t.aside().is_empty());
    }

    #[test]
    fn what_lower_graphics_changed_stays_known_on_the_card() {
        let t = Test::new("lowered");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        let note = crate::lowgraphics::RECORD;
        t.write(&t.card.here("7"), note, "pfx/drive_c/Engine.ini", 5);
        t.card.save("7").unwrap();
        assert_eq!(t.there("7", note), "pfx/drive_c/Engine.ini");
        // turned off again
        fs::remove_file(t.card.here("7").join(note)).unwrap();
        t.card.save("7").unwrap();
        assert_eq!(t.there("7", note), "-");
    }

    #[test]
    fn removed_and_installed_again() {
        let t = Test::new("again");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        // Steam takes the folder away with the game, and Proton makes a new one
        fs::remove_dir_all(t.card.here("7")).unwrap();
        assert_eq!(t.card.save("7").unwrap(), 0);
        let here = t.card.here("7");
        t.write(&here, "pfx/drive_c/users/steamuser/Saved Games/other.sav", "fresh", 1);
        t.card.save("7").unwrap();
        assert_eq!(t.there("7", SAVE), "one");
        t.write(&here, SAVE, "fresh start", 1);
        t.card.save("7").unwrap();
        assert_eq!(t.there("7", SAVE), "fresh start");
        assert_eq!(t.aside(), ["one"]);
    }

    #[test]
    fn a_game_interrupts_and_it_goes_on_after() {
        let t = Test::new("interrupted");
        t.prefix("7");
        t.card.prepare().unwrap();
        let asked = Cell::new(0);
        let stop = |_| {
            asked.set(asked.get() + 1);
            asked.get() > 3
        };
        assert!(matches!(t.card.bring("7", &stop), Err(Stop::Game)));
        assert!(!is_dir(&t.card.here("7")) && is_dir(&t.card.store.join("moving/7")));
        // the game ran from the card and saved
        t.write(&t.card.raw.join("7"), SAVE, "played", 1);
        t.card.bring("7", &|_| false).unwrap();
        assert_eq!(t.here("7", SAVE), "played");
        // it also waits if the game starts at the very last moment
        t.prefix("9");
        t.card.prepare().unwrap();
        assert!(matches!(t.card.bring("9", &|now| now), Err(Stop::Game)));
        assert!(!is_dir(&t.card.here("9")));
    }

    #[test]
    fn no_room_leaves_it_on_the_card() {
        let mut t = Test::new("room");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.reserve = u64::MAX / 4;
        t.card.settle(true, &|| None);
        assert!(!is_dir(&t.card.here("7")) && t.here("7", SAVE) == "one");
        assert!(fs::read_to_string(t.card.store.join("status")).unwrap().contains("\"note\":\"room\""));
    }

    #[test]
    fn turned_off_everything_goes_back() {
        let t = Test::new("off");
        t.prefix("7");
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        t.write(&t.card.here("7"), DLL, "updated", 1);
        t.write(&t.card.here("7"), SAVE, "last", 1);
        fs::remove_file(t.card.here("7").join("version")).unwrap();
        for rel in ["pfx/user.reg", DLL, SAVE] {
            t.write(&t.card.here("8"), rel, "8", 1);
        }
        t.card.settle(false, &|| None);
        for id in ["7", "8"] {
            assert_eq!(fs::read_link(t.card.here(id)).unwrap(), on_card(id));
        }
        assert_eq!(
            (t.there("7", DLL), t.there("7", SAVE), t.there("7", "version")),
            ("updated".into(), "last".into(), "-".into())
        );
        assert_eq!((t.here("7", DLL), t.there("8", "pfx/user.reg")), ("updated".into(), "8".into()));
        assert!(sys::list(t.card.store.join("moving")).is_empty());
    }

    #[test]
    fn links_of_the_users_own_stay() {
        let t = Test::new("links");
        t.prefix("7");
        t.card.prepare().unwrap();
        symlink("/elsewhere", t.card.here("5")).unwrap();
        fs::remove_file(t.card.here("7")).unwrap();
        symlink("/elsewhere", t.card.here("7")).unwrap();
        symlink("/elsewhere", t.card.raw.join("6")).unwrap();
        t.card.prepare().unwrap();
        t.card.settle(true, &|| None);
        for id in ["5", "7"] {
            assert_eq!(fs::read_link(t.card.here(id)).unwrap(), Path::new("/elsewhere"));
        }
        assert_eq!(fs::read_link(t.card.here("6")).unwrap(), on_card("6"));
        // a game that's gone from the card takes its link along
        fs::remove_file(t.card.raw.join("6")).unwrap();
        t.card.prepare().unwrap();
        assert!(fs::symlink_metadata(t.card.here("6")).is_err());
    }

    /// Saves come and go on both sides in any order, with the card in and out in between. Whatever
    /// a side wrote and didn't itself replace or delete must still be somewhere.
    #[test]
    fn no_order_of_things_loses_a_save() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut below = |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) % n
        };
        for round in 0..60 {
            let t = Test::new(&format!("any{round}"));
            t.prefix("7");
            t.card.prepare().unwrap();
            t.card.settle(true, &|| None);
            let (raw, here) = (t.card.raw.join("7"), t.card.here("7"));
            let name = |n: u64| format!("pfx/drive_c/users/steamuser/Saves/{n}.sav");
            // what each file last said, by the side it was written on
            let mut last: [BTreeMap<u64, String>; 2] = Default::default();
            let (mut clock, mut elsewhere) = (900, false);
            for step in 0..40 {
                clock -= 1 + below(3) as i64;
                let (n, text) = (below(4), format!("{round}-{step}"));
                match below(6) {
                    // in this handheld
                    0 | 1 if !elsewhere => {
                        t.write(&here, &name(n), &text, clock);
                        last[0].insert(n, text);
                        // it's what this side has now, whoever wrote what was there
                        last[1].remove(&n);
                    }
                    2 if !elsewhere => {
                        let _ = fs::remove_file(here.join(name(n)));
                        last = last.map(|mut l| {
                            l.remove(&n);
                            l
                        });
                    }
                    3 if !elsewhere => drop(t.card.save("7").unwrap()),
                    // the card goes into another one, maybe before everything was copied
                    4 => elsewhere = true,
                    0..=2 => {
                        // one that had already got there is replaced by whoever plays on
                        if last[0].get(&n).is_some_and(|l| *l == t.there("7", &name(n))) {
                            last[0].remove(&n);
                        }
                        t.write(&raw, &name(n), &text, clock);
                        last[1].insert(n, text);
                    }
                    _ if elsewhere => {
                        t.card.prepare().unwrap();
                        elsewhere = false;
                    }
                    _ => {}
                }
            }
            t.card.prepare().unwrap();
            t.card.save("7").unwrap();
            let (ours, theirs) = (saves(&here).unwrap(), saves(&raw).unwrap());
            assert_eq!(ours, theirs, "round {round}");
            let aside = t.aside();
            for (n, text) in last.iter().flatten() {
                assert!(t.here("7", &name(*n)) == *text || aside.contains(text), "round {round}: lost {text}");
            }
        }
    }
}
