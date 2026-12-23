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

/// Sleeps for `d`, returning early if a stop signal arrives.
pub fn sleep_unless_stopped(d: Duration) {
    let mut ts = libc::timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ };
    while !stopping() {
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

/// Local date of a Unix time, YYYY-MM-DD, by the system's time zone.
pub fn local_date(t: i64) -> String {
    // SAFETY: localtime_r fills tm from t; tzset reads the zone once.
    unsafe {
        libc::tzset();
        let tt = t as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&tt, &mut tm);
        format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday)
    }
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
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644))?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}
