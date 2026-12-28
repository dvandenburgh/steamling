// Small helpers over sysfs, /proc and libc shared by the parts.
use std::ffi::CStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// A file's contents, trimmed, or `default` if it can't be read.
pub fn read_or(path: impl AsRef<Path>, default: &str) -> String {
    fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_else(|_| default.to_string())
}

/// A file's contents as an integer, or `default` if it can't be read or parsed.
pub fn read_int(path: impl AsRef<Path>, default: i64) -> i64 {
    fs::read_to_string(path).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(default)
}

/// A file's contents, trimmed; errors pass through.
pub fn read(path: impl AsRef<Path>) -> io::Result<String> {
    fs::read_to_string(path).map(|s| s.trim().to_string())
}

/// The names in a folder, sorted; empty if it can't be read.
pub fn list(dir: impl AsRef<Path>) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

/// The paths in a folder whose names pass `keep`, sorted by name.
pub fn list_paths(dir: &str, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    list(dir).into_iter().filter(|n| keep(n)).map(|n| Path::new(dir).join(n)).collect()
}

/// The handheld's own battery in a power_supply folder. A connected controller brings one along too, and
/// so does the DualSense pad InputPlumber makes: those say "Device" for whose power it is.
pub fn battery(supplies: &Path) -> Option<PathBuf> {
    let is = |s: &Path, file: &str, what: &str| read_or(s.join(file), "") == what;
    let mut all = list(supplies).into_iter().map(|n| supplies.join(n));
    all.find(|s| is(s, "type", "Battery") && !is(s, "scope", "Device"))
}

pub fn monotonic() -> Duration {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes the timespec it is handed.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

/// Ends this process if it is still running after `limit`. A D-Bus call here waits for its answer
/// as long as it takes (zbus's own limit doesn't cover calls through a proxy), so one service that
/// hangs would hang whoever runs this too, game mode's start among them.
pub fn give_up_after(limit: Duration, name: &'static str) {
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        eprintln!("{name}: still no answer after {} s, giving up", limit.as_secs());
        std::process::exit(1);
    });
}

/// Runs `part` in a process of its own for at most `limit`. A crash, a hang or anything it changes
/// about its process (the environment, a library it loads) stays there. For a program that is still
/// on its one thread; what's wrong otherwise reads after the part's name.
pub fn apart(limit: Duration, part: impl FnOnce() -> bool) -> std::result::Result<(), String> {
    // SAFETY: the child only runs `part` and _exit; with one thread, no lock can be held by another.
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        return if part() { Ok(()) } else { Err("failed".into()) };
    }
    if pid == 0 {
        let ok = part();
        // SAFETY: ends the child without running the parent's exit handlers.
        unsafe { libc::_exit(if ok { 0 } else { 1 }) };
    }
    let deadline = monotonic() + limit;
    // SAFETY: pidfd_open takes a pid and flags; poll gets one pollfd; the fd is closed once.
    unsafe {
        let fd = libc::syscall(libc::SYS_pidfd_open, pid, 0) as libc::c_int;
        let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        while fd >= 0 && p.revents == 0 {
            let left = deadline.saturating_sub(monotonic());
            if left.is_zero() {
                break;
            }
            libc::poll(&mut p, 1, left.as_millis().clamp(1, i32::MAX as u128) as libc::c_int);
        }
        if fd >= 0 {
            libc::close(fd);
        }
        let mut status = 0;
        let ended = fd < 0 || p.revents != 0;
        if !ended {
            // Not waited for: a part stuck in the kernel can't end until the kernel lets it.
            libc::kill(pid, libc::SIGKILL);
            libc::waitpid(pid, &mut status, libc::WNOHANG);
            return Err(format!("was still not done after {} s", limit.as_secs()));
        }
        libc::waitpid(pid, &mut status, 0);
        match status {
            0 => Ok(()),
            s if libc::WIFSIGNALED(s) => Err(format!("crashed (signal {})", libc::WTERMSIG(s))),
            _ => Err("failed".into()),
        }
    }
}

/// Whether whoever started this ignores SIGPIPE. Rust ignores it before main(), so it's noted first.
static SIGPIPE_IGNORED: AtomicBool = AtomicBool::new(false);

extern "C" fn note_sigpipe() {
    // SAFETY: sigaction with no new action only fills the struct it is handed.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut sa);
        SIGPIPE_IGNORED.store(sa.sa_sigaction == libc::SIG_IGN, Ordering::Relaxed);
    }
}

// SAFETY: the C library calls what's in .init_array before main(), and note_sigpipe needs nothing set up.
#[used]
#[link_section = ".init_array"]
static NOTE_SIGPIPE: extern "C" fn() = note_sigpipe;

/// Becomes the command, with SIGPIPE as this process was handed it, as a shell's exec leaves it.
/// Returns only if that failed.
pub fn exec(command: &mut std::process::Command) -> io::Error {
    use std::os::unix::process::CommandExt;
    // SAFETY: signal() is async-signal-safe, and nothing else runs in between.
    unsafe {
        command.pre_exec(|| {
            if SIGPIPE_IGNORED.load(Ordering::Relaxed) {
                libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            }
            Ok(())
        });
    }
    command.exec()
}

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

/// SIGTERM and SIGINT set a flag instead of killing, and interrupt a sleep (no SA_RESTART).
pub fn catch_stop() {
    // SAFETY: installs an async-signal-safe handler that only stores to an atomic.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_stop as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGTERM, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
    }
}

pub fn stopping() -> bool {
    STOP.load(Ordering::SeqCst)
}

static WAKE: AtomicBool = AtomicBool::new(false);

extern "C" fn on_wake(_: libc::c_int) {
    WAKE.store(true, Ordering::SeqCst);
}

/// SIGUSR1 cuts a sleep short, so that a setting someone just changed is acted on at once.
pub fn catch_wake() {
    // SAFETY: installs an async-signal-safe handler that only stores to an atomic.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_wake as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGUSR1, &sa, std::ptr::null_mut());
    }
}

/// Sleeps for `d`, returning early if a stop signal arrives, or SIGUSR1 once `catch_wake` is on.
pub fn sleep_unless_stopped(d: Duration) {
    let mut ts = libc::timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ };
    while !stopping() && !WAKE.swap(false, Ordering::SeqCst) {
        let mut rem = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: nanosleep reads ts and writes rem.
        if unsafe { libc::nanosleep(&ts, &mut rem) } == 0 {
            return;
        }
        ts = rem;
    }
}

/// The kernel release, as uname -r prints it.
pub fn kernel_release() -> String {
    // SAFETY: uname fills the struct; release is NUL-terminated.
    unsafe {
        let mut u: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut u) != 0 {
            return String::new();
        }
        CStr::from_ptr(u.release.as_ptr()).to_string_lossy().into_owned()
    }
}

fn local(t: i64) -> libc::tm {
    // SAFETY: localtime_r fills tm from t; tzset reads the zone once.
    unsafe {
        libc::tzset();
        let tt = t as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&tt, &mut tm);
        tm
    }
}

/// Local date of a Unix time, YYYY-MM-DD, by the system's time zone.
pub fn local_date(t: i64) -> String {
    let tm = local(t);
    format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday)
}

/// Local date and time of a Unix time, YYYY-MM-DD HH:MM:SS.
pub fn local_time(t: i64) -> String {
    let tm = local(t);
    format!("{} {:02}:{:02}:{:02}", local_date(t), tm.tm_hour, tm.tm_min, tm.tm_sec)
}

pub fn unix_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// The uid of a user, by name.
pub fn uid_of(name: &str) -> Option<u32> {
    let cname = std::ffi::CString::new(name).ok()?;
    // SAFETY: getpwnam returns a pointer into static storage or NULL; read at once.
    unsafe {
        let pw = libc::getpwnam(cname.as_ptr());
        if pw.is_null() {
            None
        } else {
            Some((*pw).pw_uid)
        }
    }
}

/// Writes `text` to `path` through a temporary file in the same folder, mode 0644.
pub fn atomic_write(path: &Path, text: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("state"),
        std::process::id()
    ));
    let written = fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.set_permissions(fs::Permissions::from_mode(0o644))?;
        f.sync_all()
    });
    // a full disk stops it halfway, and what's there would only take up more of it
    written.and_then(|()| fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_controllers_battery_isnt_the_handhelds() {
        let dir = std::env::temp_dir().join(format!("steamling-battery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let put = |name: &str, file: &str, text: &str| {
            fs::create_dir_all(dir.join(name)).unwrap();
            fs::write(dir.join(name).join(file), text).unwrap();
        };
        put("ps-controller-battery-aa", "type", "Battery\n");
        put("ps-controller-battery-aa", "scope", "Device\n");
        assert_eq!(battery(&dir), None);
        put("qcom-battmgr-bat", "type", "Battery\n");
        assert_eq!(battery(&dir), Some(dir.join("qcom-battmgr-bat")));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_wake_cuts_a_sleep_short() {
        catch_wake();
        // SAFETY: the handler only sets a flag.
        unsafe { libc::raise(libc::SIGUSR1) };
        let since = monotonic();
        sleep_unless_stopped(Duration::from_secs(20));
        assert!(monotonic() - since < Duration::from_secs(5));
    }

    #[test]
    fn a_part_that_hangs_or_crashes_stays_apart() {
        let long = Duration::from_secs(20);
        assert_eq!(apart(long, || true), Ok(()));
        assert_eq!(apart(long, || false), Err("failed".into()));
        let crash = apart(long, || {
            // SAFETY: raises a signal in the child only.
            unsafe { libc::raise(libc::SIGKILL) };
            true
        });
        assert_eq!(crash, Err("crashed (signal 9)".into()));
        let start = monotonic();
        let hang = apart(Duration::from_millis(1100), || loop {
            std::thread::sleep(Duration::from_secs(60));
        });
        assert_eq!(hang, Err("was still not done after 1 s".into()));
        assert!(monotonic() - start < Duration::from_secs(10));
    }

    #[test]
    fn local_times() {
        let t = local_time(1_700_000_000);
        assert_eq!((t.len(), &t[..10], &t[10..11], &t[17..]), (19, &*local_date(1_700_000_000), " ", "20"));
    }
}
