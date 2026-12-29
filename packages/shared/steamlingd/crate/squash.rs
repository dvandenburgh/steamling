// A game kept as one compressed .squashfs file. It's mounted read-only for as long as its emulator
// runs, which then reads the game's files as if they were unpacked.
//
// The mount is held by `steamlingd squash-hold`, in a service of the user's own systemd. As a child of
// the emulator it would be stopped along with it by Steam's Exit Game, and the game's files would go
// while the emulator is still saving. The service sees the emulator end, and unmounts then.
use crate::sys;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Long enough for a slow microSD card to be read for the first time.
const MOUNTING: Duration = Duration::from_secs(20);
/// How long the same game's last mount gets to go away, after a quick restart.
const LEAVING: Duration = Duration::from_secs(5);

pub fn is_squash(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("squashfs")) && path.is_file()
}

fn is_mounted(dir: &Path) -> bool {
    let dev = |p: &Path| fs::metadata(p).map(|m| m.dev());
    match (dev(dir), dir.parent().map(dev)) {
        (Ok(here), Some(Ok(above))) => here != above,
        _ => false,
    }
}

/// Asks every 50 ms until `done` or the time is up.
fn wait_until(limit: Duration, done: impl Fn() -> bool) -> bool {
    let end = sys::monotonic() + limit;
    while !done() {
        if sys::monotonic() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Mounts `image` until this process ends, whatever program it has turned into by then. `env` is what
/// to start systemd-run with. Returns where the mount is.
pub fn mount(image: &Path, runtime: &Path, env: Vec<(OsString, OsString)>) -> Result<PathBuf, String> {
    let image = image.canonicalize().map_err(|e| e.to_string())?;
    let all = runtime.join("steamling-squashfs");
    fs::create_dir_all(&all).map_err(|e| format!("{}: {e}", all.display()))?;
    let pid = std::process::id();
    // The same folder every time: RPCS3 remembers where it last saw a game.
    let name = image.file_stem().unwrap_or_default();
    let mut dir = all.join(name);
    // An empty folder is what a power cut or a crash leaves, and goes. One still in use can't.
    if !wait_until(LEAVING, || fs::remove_dir(&dir).is_ok() || fs::symlink_metadata(&dir).is_err()) {
        let mut other = name.to_os_string();
        other.push(format!("-{pid}"));
        dir = all.join(other);
    }
    fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;

    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let started = Command::new("systemd-run")
        .args(["--user", "--quiet", "--collect", &format!("--unit=steamling-squashfs-{pid}")])
        .arg("--")
        .arg(me)
        .arg("squash-hold")
        .arg(pid.to_string())
        .args([image.as_os_str(), dir.as_os_str()])
        .env_clear()
        .envs(env)
        .status();
    if !started.as_ref().is_ok_and(|s| s.success()) {
        let _ = fs::remove_dir(&dir);
        return Err(match started {
            Ok(_) => "systemd wouldn't start its mount".into(),
            Err(e) => format!("systemd-run: {e}"),
        });
    }
    // The holder takes the folder away when it can't mount, so there's no waiting out a broken file.
    wait_until(MOUNTING, || is_mounted(&dir) || fs::symlink_metadata(&dir).is_err());
    if is_mounted(&dir) {
        Ok(dir)
    } else {
        Err(format!("it can't be mounted; journalctl --user -u steamling-squashfs-{pid} says why"))
    }
}

fn pidfd(pid: u32) -> Option<OwnedFd> {
    // SAFETY: pidfd_open takes a pid and flags, and a descriptor it returns is ours alone.
    unsafe {
        let fd = libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) as RawFd;
        (fd >= 0).then(|| OwnedFd::from_raw_fd(fd))
    }
}

/// `squash-hold <pid> <image> <folder>`: keeps the image mounted there until that process has ended.
pub fn hold(args: &[OsString]) -> i32 {
    let [pid, image, dir] = args else {
        eprintln!("usage: steamlingd squash-hold <pid> <image> <folder>");
        return 2;
    };
    let dir = Path::new(dir);
    let kept = keep(pid, image, dir);
    let _ = fs::remove_dir(dir);
    match kept {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("steamlingd: {}: {e}", image.to_string_lossy());
            1
        }
    }
}

fn keep(pid: &OsStr, image: &OsStr, dir: &Path) -> Result<(), String> {
    let pid = pid.to_str().and_then(|p| p.parse().ok()).ok_or("not a process number")?;
    let Some(player) = pidfd(pid) else { return Ok(()) }; // gone already
    sys::catch_stop();
    // squashfuse_ll is the same program on FUSE's faster interface.
    let start = |name: &str| Command::new(name).args(["-f", "-o", "ro"]).arg(image).arg(dir).spawn();
    let mut fuse = start("squashfuse_ll").or_else(|_| start("squashfuse")).map_err(|e| format!("squashfuse: {e}"))?;
    let mount = pidfd(fuse.id()).ok_or("squashfuse: gone at once")?;

    let ends = |fd: &OwnedFd| libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let mut p = [ends(&player), ends(&mount)];
    // Stopping this service (a logout) stops squashfuse too, which ends the wait.
    while !sys::stopping() && p.iter().all(|p| p.revents == 0) {
        // SAFETY: two pollfds of descriptors that stay open past it.
        unsafe { libc::poll(p.as_mut_ptr(), 2, -1) };
    }
    if p[1].revents != 0 {
        let end = fuse.wait().map_err(|e| e.to_string())?;
        return if end.success() { Ok(()) } else { Err(format!("squashfuse: {end}")) };
    }
    // squashfuse unmounts by itself when it's told to stop.
    // SAFETY: a signal to our own child, not waited for yet, so the number is still its.
    unsafe { libc::kill(fuse.id() as libc::pid_t, libc::SIGTERM) };
    fuse.wait().map(drop).map_err(|e| e.to_string())
}

/// What RPCS3 is to be handed from a mounted image: the folder that holds the game (the image's own
/// top, or one folder down), or a disc image in it.
pub fn ps3_game(dir: &Path) -> PathBuf {
    let holds = |d: &Path| ["PS3_GAME", "USRDIR", "PARAM.SFO"].iter().any(|n| d.join(n).exists());
    if holds(dir) {
        return dir.into();
    }
    let inside: Vec<PathBuf> = sys::list(dir).into_iter().map(|n| dir.join(n)).collect();
    let iso = |p: &&PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso"));
    inside.iter().find(|p| holds(p)).or_else(|| inside.iter().find(iso)).map_or_else(|| dir.into(), Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_is_found_at_the_top_one_folder_down_or_as_an_iso() {
        let d = std::env::temp_dir().join(format!("steamlingd-squash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let put = |rel: &str| {
            let p = d.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "x").unwrap();
        };
        put("top/PS3_GAME/PARAM.SFO");
        put("top/PS3_UPDATE/PS3UPDAT.PUP");
        put("down/readme.txt");
        put("down/Game.ps3/PS3_GAME/PARAM.SFO");
        put("installed/NPUB30133/PARAM.SFO");
        put("iso/Game.ISO");
        put("other/what.bin");
        put("Game.SquashFS");
        put("folder.squashfs/x");
        assert_eq!(ps3_game(&d.join("top")), d.join("top"));
        assert_eq!(ps3_game(&d.join("down")), d.join("down/Game.ps3"));
        assert_eq!(ps3_game(&d.join("installed")), d.join("installed/NPUB30133"));
        assert_eq!(ps3_game(&d.join("iso")), d.join("iso/Game.ISO"));
        assert_eq!(ps3_game(&d.join("other")), d.join("other"));
        assert!(is_squash(&d.join("Game.SquashFS")));
        assert!(!is_squash(&d.join("folder.squashfs")) && !is_squash(&d.join("gone.squashfs")));
        assert!(!is_mounted(&d) && is_mounted(Path::new("/proc")));
        fs::remove_dir_all(&d).unwrap();
    }
}
