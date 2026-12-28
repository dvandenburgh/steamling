// steamlingd wait: sleeps until a file is there or a process has ended. For scripts that would
// otherwise sleep a little and look again: the kernel says when it happens, so nothing wakes up
// meanwhile, no program is started for each look, and nothing is noticed late.
//   steamlingd wait [--any] [--gone <pid>] <seconds> [<path>...]
//     until every path is there (with --any, one of them), or that process has ended;
//     for that long at most, or for as long as it takes with 0
// It ends with 0 when it happened, 1 when the time is up, and 2 when it can't tell, which leaves the
// script to look for itself.
use crate::sys::{self, monotonic};
use std::ffi::CString;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

/// A process, which stays the same one even when its number is handed out again.
pub struct Process(OwnedFd);

impl Process {
    /// None when there's no such process, or no more.
    pub fn open(pid: libc::pid_t) -> io::Result<Option<Process>> {
        // SAFETY: takes a number and flags; what it returns is a new descriptor or -1.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as RawFd;
        if fd >= 0 {
            // SAFETY: just opened, and nobody else's.
            return Ok(Some(Process(unsafe { OwnedFd::from_raw_fd(fd) })));
        }
        match io::Error::last_os_error() {
            e if e.raw_os_error() == Some(libc::ESRCH) => Ok(None),
            e => Err(e),
        }
    }

    /// The first one that runs under this name, as pgrep -x finds it.
    pub fn named(name: &str) -> Option<Process> {
        let pids = sys::list("/proc").into_iter().filter_map(|n| n.parse().ok());
        let mut found = pids.filter(|pid: &libc::pid_t| sys::read_or(format!("/proc/{pid}/comm"), "") == name);
        found.find_map(|pid| Process::open(pid).ok()?)
    }

    /// Whether it ends within `limit`. A stop signal cuts this short.
    pub fn ends_within(&self, limit: Duration) -> bool {
        until(&[], false, Some(self), Some(limit)).unwrap_or(false)
    }
}

/// What the kernel tells of the folders that paths will turn up in.
struct Folders(OwnedFd);

impl Folders {
    fn new() -> io::Result<Folders> {
        // SAFETY: takes flags only; what it returns is a new descriptor or -1.
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: just opened, and nobody else's.
        Ok(Folders(unsafe { OwnedFd::from_raw_fd(fd) }))
    }

    /// Hears of `path`, or of the next folder on the way to it.
    fn watch(&self, path: &Path) -> io::Result<()> {
        while !path.exists() {
            let nearest = || {
                let dir = path.ancestors().skip(1).find(|d| d.as_os_str().is_empty() || d.is_dir());
                dir.filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."))
            };
            let dir = nearest();
            let name = CString::new(dir.as_os_str().as_bytes())?;
            let of = libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
            // SAFETY: a NUL-terminated name that outlives the call. A folder that's watched already stays so.
            if unsafe { libc::inotify_add_watch(self.0.as_raw_fd(), name.as_ptr(), of | libc::IN_ONLYDIR) } < 0 {
                let e = io::Error::last_os_error();
                if e.raw_os_error() != Some(libc::ENOENT) {
                    return Err(e);
                }
            } else if nearest() == dir {
                // nothing came on the way there before this was listening
                return Ok(());
            }
        }
        Ok(())
    }

    fn drain(&self) {
        let mut buf = [0u8; 4096];
        // SAFETY: reads into a buffer of the length given. What it says doesn't matter.
        while unsafe { libc::read(self.0.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
    }
}

/// Waits until every path is there (`any`: one of them) or the process has ended, for as long as it
/// takes without a `limit`. False when the time is up, or when this was told to stop.
pub fn until(paths: &[&Path], any: bool, process: Option<&Process>, limit: Option<Duration>) -> io::Result<bool> {
    let deadline = limit.map(|l| monotonic() + l);
    let folders = if paths.is_empty() { None } else { Some(Folders::new()?) };
    loop {
        // Watched first and looked at after, so whatever comes in between is seen by one of the two.
        for path in paths {
            folders.as_ref().map_or(Ok(()), |f| f.watch(path))?;
        }
        let mut there = paths.iter().map(|p| p.exists());
        if !paths.is_empty() && (if any { there.any(|t| t) } else { there.all(|t| t) }) {
            return Ok(true);
        }
        let left = deadline.map(|d| d.saturating_sub(monotonic()));
        let wait = |fd: Option<RawFd>| libc::pollfd { fd: fd.unwrap_or(-1), events: libc::POLLIN, revents: 0 };
        let mut fds = [wait(process.map(|p| p.0.as_raw_fd())), wait(folders.as_ref().map(|f| f.0.as_raw_fd()))];
        // rounded up, or the last bit of a millisecond would be spent going round
        let ms = left.map_or(-1, |l| l.as_micros().div_ceil(1000).min(i32::MAX as u128) as libc::c_int);
        // SAFETY: two pollfds, as it's told; -1 is one to leave out.
        unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) };
        if fds[0].revents != 0 {
            return Ok(true);
        }
        if left.is_some_and(|l| l.is_zero()) || sys::stopping() {
            return Ok(false);
        }
        if let Some(folders) = &folders {
            folders.drain();
        }
    }
}

pub fn run(args: &[&str]) -> i32 {
    let (mut any, mut process, mut rest) = (false, None, args);
    loop {
        rest = match rest {
            ["--any", more @ ..] => {
                any = true;
                more
            }
            ["--gone", pid, more @ ..] => {
                process = match pid.parse().map(Process::open) {
                    Ok(Ok(Some(p))) => Some(p),
                    Ok(Ok(None)) => return 0,
                    Ok(Err(e)) => {
                        eprintln!("steamlingd wait: process {pid}: {e}");
                        return 2;
                    }
                    Err(_) => return usage(),
                };
                more
            }
            _ => break,
        };
    }
    let [seconds, paths @ ..] = rest else { return usage() };
    let Some(limit) = seconds.parse().ok().and_then(|s| Duration::try_from_secs_f64(s).ok()) else { return usage() };
    if paths.is_empty() && process.is_none() {
        return usage();
    }
    let paths: Vec<&Path> = paths.iter().map(Path::new).collect();
    match until(&paths, any, process.as_ref(), (!limit.is_zero()).then_some(limit)) {
        Ok(happened) => i32::from(!happened),
        Err(e) => {
            eprintln!("steamlingd wait: {e}");
            2
        }
    }
}

fn usage() -> i32 {
    eprintln!("usage: steamlingd wait [--any] [--gone <pid>] <seconds, 0 for no limit> [<path>...]");
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::thread;

    const LONG: Option<Duration> = Some(Duration::from_secs(20));
    const SHORT: Duration = Duration::from_millis(150);

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("steamling-wait-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Does `then` a moment after the wait began, and says how long the wait took.
    fn timed(then: impl FnOnce() + Send, wait: impl FnOnce() -> bool) -> (bool, Duration) {
        let since = monotonic();
        thread::scope(|s| {
            s.spawn(move || {
                thread::sleep(SHORT);
                then();
            });
            (wait(), monotonic() - since)
        })
    }

    #[test]
    fn a_file_is_noticed_as_it_comes_with_the_folders_it_is_in() {
        let dir = folder("file");
        let path = dir.join("run/steamling/free");
        let make = || {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
        };
        let (there, took) = timed(make, || until(&[&path], false, None, LONG).unwrap());
        assert!(there && took >= SHORT && took < Duration::from_secs(5), "{took:?}");
        // and at once when it's there already
        assert!(until(&[&path], false, None, Some(Duration::ZERO)).unwrap());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn all_of_them_or_any() {
        let dir = folder("all");
        let (a, b) = (dir.join("a"), dir.join("b"));
        fs::write(&a, "").unwrap();
        assert!(!until(&[&a, &b], false, None, Some(SHORT)).unwrap());
        assert!(until(&[&a, &b], true, None, LONG).unwrap());
        // renamed into place counts too
        fs::write(dir.join("b.part"), "").unwrap();
        let (there, _) =
            timed(|| fs::rename(dir.join("b.part"), &b).unwrap(), || until(&[&a, &b], false, None, LONG).unwrap());
        assert!(there);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_process_that_ends() {
        let mut child = Command::new("cat").stdin(Stdio::piped()).spawn().unwrap();
        let pid = child.id() as libc::pid_t;
        let process = Process::open(pid).unwrap().unwrap();
        assert!(!process.ends_within(SHORT));
        let input = child.stdin.take();
        let (ended, _) = timed(move || drop(input), || process.ends_within(LONG.unwrap()));
        assert!(ended);
        child.wait().unwrap();
        assert!(Process::open(pid).unwrap().is_none());
        // whichever is first: here there's nobody left to wait for
        assert_eq!(run(&["--gone", &pid.to_string(), "0", "/nowhere/at/all"]), 0);
    }

    #[test]
    fn what_scripts_are_told() {
        let dir = folder("told");
        let (here, not) = (dir.to_str().unwrap(), dir.join("not"));
        assert_eq!(run(&["5", here]), 0);
        assert_eq!(run(&["0.05", not.to_str().unwrap()]), 1);
        assert_eq!(run(&["--gone", &std::process::id().to_string(), "0.05"]), 1);
        for bad in [&["5"][..], &[], &["x", "/tmp"], &["--gone", "me", "5"], &["-1", "/tmp"]] {
            assert_eq!(run(bad), 2, "{bad:?}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
