// Select and Start, held for a second, close the emulator and go back to ES-DE or Steam. Most of the
// standalone emulators have no way out that works from a pad, and Steam's own Exit closes ES-DE with
// the game.
//
// emulaunch.rs starts this right before it becomes the emulator: a small process beside it that ends
// when the emulator does. It sleeps meanwhile. The kernel only wakes it for Select and Start
// themselves, not for the sticks.
use crate::evdev::{self, Dev};
use crate::sys;
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState, Window, CLIENT_MESSAGE_EVENT,
};
use x11rb::rust_connection::RustConnection;

const SELECT: u16 = 0x13a;
const START: u16 = 0x13b;
/// Every button of a pad, from A to the sticks' clicks.
const BUTTONS: std::ops::RangeInclusive<u16> = 0x130..=0x13e;
const HOLD: Duration = Duration::from_secs(1);
/// How long an emulator gets to put its things away.
const PATIENCE: Duration = Duration::from_secs(10);

/// How an emulator is told to close.
#[derive(Clone, Copy)]
pub enum Ask {
    /// It handles this signal, and closes as from its menu.
    Signal(libc::c_int),
    /// The same as clicking its window's X, for the ones that would drop dead on a signal, or that
    /// have SDL catch it for them and never look.
    Window,
}

/// Watches over this process, whatever it becomes.
pub fn watch(ask: Ask) {
    let emulator = std::process::id() as libc::pid_t;
    // SAFETY: with one thread, a fork can go on as it was. The middle process ends at once and is
    // waited for here, so the emulator has no child it doesn't know of.
    unsafe {
        let gone = libc::syscall(libc::SYS_pidfd_open, emulator, 0) as RawFd;
        if gone < 0 {
            return;
        }
        match libc::fork() {
            0 => {
                if libc::fork() == 0 {
                    let_go(gone);
                    run(emulator, gone, ask);
                }
                libc::_exit(0);
            }
            -1 => {}
            middle => {
                libc::waitpid(middle, std::ptr::null_mut(), 0);
            }
        }
        libc::close(gone);
    }
}

/// Closes every file that came along but one. ES-DE reads an emulator's output until nobody has it
/// open any more.
fn let_go(keep: RawFd) {
    // SAFETY: nothing in this process uses the files it was forked with.
    unsafe {
        libc::prctl(libc::PR_SET_NAME, c"quit-combo".as_ptr());
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
        for fd in 0..=2 {
            libc::dup2(null, fd);
        }
        let close = |from: RawFd, to: libc::c_uint| {
            if from as libc::c_uint <= to {
                libc::syscall(libc::SYS_close_range, from, to, 0);
            }
        };
        close(3, keep as libc::c_uint - 1);
        close(keep + 1, libc::c_uint::MAX);
    }
}

/// The two buttons on one pad.
#[derive(Default)]
struct Held {
    down: [bool; 2],
    since: Option<Duration>,
}

impl Held {
    fn event(&mut self, code: u16, value: i32, now: Duration) {
        match code {
            SELECT => self.down[0] = value != 0,
            START => self.down[1] = value != 0,
            _ => return,
        }
        self.since = if self.down == [true; 2] { self.since.or(Some(now)) } else { None };
    }

    fn left(&self, now: Duration) -> Option<Duration> {
        self.since.map(|s| (s + HOLD).saturating_sub(now))
    }
}

struct Pad {
    name: String,
    dev: Dev,
    held: Held,
}

impl Pad {
    fn open(name: String) -> Option<Pad> {
        if !evdev::may_have_any_key(&name, &[START]) {
            return None;
        }
        let dev = Dev::open(&format!("/dev/input/{name}"))?;
        if !dev.has_any_key(&[SELECT]) || !dev.has_any_key(&[START]) {
            return None;
        }
        dev.only_keys(&[SELECT, START]);
        let mut held = Held::default();
        for code in [SELECT, START] {
            held.event(code, dev.key_down(code).unwrap_or(false).into(), sys::monotonic());
        }
        Some(Pad { name, dev, held })
    }

    /// Takes in what happened. False if the pad has gone.
    fn read(&mut self) -> bool {
        let mut buf = [0u8; evdev::EVENT_SIZE * 32];
        loop {
            // SAFETY: reads into a buffer of the length given.
            let n = unsafe { libc::read(self.dev.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                return n < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EAGAIN);
            }
            for (code, value) in evdev::key_events(&buf[..n as usize]) {
                self.held.event(code, value, sys::monotonic());
            }
        }
    }

    /// Whether they are down and nothing else is. Games have their own uses for the two together
    /// with others, to go back to the title screen for one.
    fn just_these(&self) -> bool {
        BUTTONS.into_iter().all(|b| self.dev.key_down(b) == Some(b == SELECT || b == START))
    }
}

fn find_pads(pads: &mut Vec<Pad>) {
    for name in sys::list("/dev/input").into_iter().filter(|n| n.starts_with("event")) {
        if !pads.iter().any(|p| p.name == name) {
            pads.extend(Pad::open(name));
        }
    }
}

/// Told of every device that comes. It can't be opened until udev has set who may, which is a change
/// of its attributes.
fn new_devices() -> Option<OwnedFd> {
    // SAFETY: a new descriptor, or -1.
    unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 {
            return None;
        }
        let fd = OwnedFd::from_raw_fd(fd);
        libc::inotify_add_watch(fd.as_raw_fd(), c"/dev/input".as_ptr(), libc::IN_CREATE | libc::IN_ATTRIB);
        Some(fd)
    }
}

fn run(emulator: libc::pid_t, gone: RawFd, ask: Ask) {
    let devices = new_devices();
    let mut pads = Vec::new();
    find_pads(&mut pads);
    loop {
        let wait = |fd: RawFd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        let mut fds = vec![wait(gone), wait(devices.as_ref().map_or(-1, |d| d.as_raw_fd()))];
        fds.extend(pads.iter().map(|p| wait(p.dev.fd.as_raw_fd())));
        let now = sys::monotonic();
        let left = pads.iter().filter_map(|p| p.held.left(now)).min();
        let timeout = left.map_or(-1, |l| l.as_micros().div_ceil(1000) as libc::c_int);
        // SAFETY: as many pollfds as it's told.
        unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
        if fds[0].revents != 0 {
            return;
        }
        let mut happened = fds[2..].iter().map(|f| f.revents != 0);
        pads.retain_mut(|p| !happened.next().unwrap_or(false) || p.read());
        if fds[1].revents != 0 {
            let mut buf = [0u8; 4096];
            // SAFETY: reads into a buffer of the length given. What it says doesn't matter.
            while unsafe { libc::read(fds[1].fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
            find_pads(&mut pads);
        }
        for pad in &mut pads {
            if pad.held.left(sys::monotonic()).is_some_and(|l| l.is_zero()) {
                if pad.just_these() {
                    return close(emulator, gone, ask, PATIENCE);
                }
                // not until they're pressed again
                pad.held.since = None;
                pad.held.down = [false; 2];
            }
        }
    }
}

fn ended(gone: RawFd, within: Duration) -> bool {
    let mut p = libc::pollfd { fd: gone, events: libc::POLLIN, revents: 0 };
    // SAFETY: one pollfd.
    unsafe { libc::poll(&mut p, 1, within.as_millis() as libc::c_int) };
    p.revents != 0
}

/// Asks the emulator to close, and ends it if it won't.
fn close(emulator: libc::pid_t, gone: RawFd, ask: Ask, patience: Duration) {
    let started = sys::monotonic();
    let mut signalled = false;
    let mut asked = Vec::new();
    while !ended(gone, Duration::ZERO) {
        let family = family(emulator);
        let main = biggest(&family).unwrap_or(emulator);
        // SAFETY: a signal to the emulator, which the pidfd says is still there.
        let signal = |s| unsafe { libc::kill(main, s) };
        if sys::monotonic() - started >= patience {
            signal(libc::SIGKILL);
        } else if !signalled {
            match ask {
                Ask::Signal(s) => {
                    signal(s);
                    signalled = true;
                }
                // One at a time, from the top: behind a game's own window can be a main window that
                // has questions while the game runs.
                Ask::Window => match close_top_window(None, &family, &asked) {
                    Some(window) => asked.push(window),
                    None if asked.is_empty() => {
                        signal(libc::SIGTERM);
                        signalled = true;
                    }
                    None => {}
                },
            }
        }
        ended(gone, Duration::from_secs(1).min(patience));
    }
}

/// A process and everything that descends from it: an AppImage starts the emulator from a script or
/// two, and has a helper that keeps its files mounted.
fn family(of: libc::pid_t) -> Vec<libc::pid_t> {
    let parents: Vec<(libc::pid_t, libc::pid_t)> = sys::list("/proc")
        .iter()
        .filter_map(|p| p.parse().ok())
        .filter_map(|pid: libc::pid_t| {
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            let parent = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()?;
            Some((pid, parent))
        })
        .collect();
    let mut all = vec![of];
    let mut i = 0;
    while let Some(&one) = all.get(i) {
        all.extend(parents.iter().filter(|(_, parent)| *parent == one).map(|(pid, _)| *pid));
        i += 1;
    }
    all
}

/// The one with the most memory, which among these is always the emulator itself.
fn biggest(family: &[libc::pid_t]) -> Option<libc::pid_t> {
    let pages = |pid: &libc::pid_t| -> Option<u64> {
        fs::read_to_string(format!("/proc/{pid}/statm")).ok()?.split_whitespace().nth(1)?.parse().ok()
    };
    family.iter().filter_map(|pid| Some((pages(pid)?, *pid))).max().map(|(_, pid)| pid)
}

/// Asks the topmost of the family's windows that hasn't been asked yet to close, and returns it.
fn close_top_window(display: Option<&str>, family: &[libc::pid_t], asked: &[Window]) -> Option<Window> {
    let (conn, screen) = x11rb::connect(display).ok()?;
    let atom = |name: &str| Some(conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom);
    let (protocols, delete, pid) = (atom("WM_PROTOCOLS")?, atom("WM_DELETE_WINDOW")?, atom("_NET_WM_PID")?);
    let ours = |w: Window| {
        !asked.contains(&w)
            && cardinals(&conn, w, pid, AtomEnum::CARDINAL).iter().any(|p| family.contains(&(*p as libc::pid_t)))
            && cardinals(&conn, w, protocols, AtomEnum::ATOM).contains(&delete)
    };
    let window = top_window(&conn, conn.setup().roots[screen].root, 0, &ours)?;
    let message = ClientMessageEvent {
        response_type: CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window,
        type_: protocols,
        data: [delete, x11rb::CURRENT_TIME, 0, 0, 0].into(),
    };
    conn.send_event(false, window, EventMask::NO_EVENT, message).ok()?.check().ok()?;
    Some(window)
}

fn cardinals(conn: &RustConnection, window: Window, property: Atom, kind: AtomEnum) -> Vec<u32> {
    let reply = conn.get_property(false, window, property, kind, 0, 32).ok().and_then(|c| c.reply().ok());
    reply.and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default()
}

/// From the top down. A desktop's window manager may have put each in a frame of its own.
fn top_window(conn: &RustConnection, of: Window, depth: u32, wanted: &impl Fn(Window) -> bool) -> Option<Window> {
    let children = conn.query_tree(of).ok()?.reply().ok()?.children;
    children.into_iter().rev().find_map(|w| {
        let shown = conn.get_window_attributes(w).ok()?.reply().ok()?;
        if shown.map_state != MapState::VIEWABLE || shown.override_redirect {
            return None;
        }
        if wanted(w) {
            return Some(w);
        }
        if depth < 2 {
            top_window(conn, w, depth + 1, wanted)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};
    use x11rb::protocol::xproto::{CreateWindowAux, PropMode, WindowClass};
    use x11rb::protocol::Event;
    use x11rb::wrapper::ConnectionExt as _;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_second_of_both() {
        let mut h = Held::default();
        h.event(START, 1, ms(0));
        assert_eq!(h.left(ms(5000)), None);
        h.event(SELECT, 1, ms(6000));
        h.event(SELECT, 2, ms(6400));
        assert_eq!(h.left(ms(6500)), Some(ms(500)));
        assert_eq!(h.left(ms(9000)), Some(ms(0)));
        // let go too soon, then again
        h.event(START, 0, ms(6900));
        assert_eq!(h.left(ms(7000)), None);
        h.event(START, 1, ms(7100));
        assert_eq!(h.left(ms(7100)), Some(HOLD));
    }

    /// A script that runs a script that runs something, as AppImages do, and a pidfd for the first.
    fn nested(script: &str) -> (Child, OwnedFd) {
        let child = Command::new("sh").args(["-c", &format!("sh -c '{script}; true'; true")]).spawn().unwrap();
        // SAFETY: a new descriptor for a child of ours.
        let gone = unsafe { OwnedFd::from_raw_fd(libc::syscall(libc::SYS_pidfd_open, child.id(), 0) as RawFd) };
        while family(child.id() as libc::pid_t).len() < 3 {
            std::thread::sleep(ms(5));
        }
        (child, gone)
    }

    #[test]
    fn asks_and_then_insists() {
        // the innermost is the emulator: it has the most memory by far
        let python = |handler: &str| {
            format!("python3 -c \"import signal,time; b=bytes(60<<20); signal.signal(15, {handler}); time.sleep(60)\"")
        };
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        for (handler, patience, forced) in
            [("lambda *a: exit(0)", Duration::from_secs(20), false), ("signal.SIG_IGN", ms(300), true)]
        {
            let (mut child, gone) = nested(&python(handler));
            let id = child.id() as libc::pid_t;
            let ready = |pid| fs::read_to_string(format!("/proc/{pid}/statm")).is_ok_and(|s| s.len() > 20);
            while !biggest(&family(id)).is_some_and(|b| b != id && ready(b)) {
                std::thread::sleep(ms(5));
            }
            std::thread::sleep(ms(300));
            let from = sys::monotonic();
            close(id, gone.as_raw_fd(), Ask::Signal(libc::SIGTERM), patience);
            let took = sys::monotonic() - from;
            assert!(child.wait().unwrap().success());
            assert_eq!(took >= ms(300), forced, "{handler}: {took:?}");
        }
    }

    #[test]
    fn closes_windows_from_the_top() {
        let Some((mut xvfb, display)) = crate::xwin::tests::xvfb() else { return };
        let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[screen].root;
        let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).unwrap().reply().unwrap().atom;
        let (protocols, delete, pid) = (atom("WM_PROTOCOLS"), atom("WM_DELETE_WINDOW"), atom("_NET_WM_PID"));
        let window = |parent: Window, of: u32, closes: bool| {
            let w = conn.generate_id().unwrap();
            let aux = CreateWindowAux::new();
            conn.create_window(0, w, parent, 0, 0, 640, 480, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
            conn.change_property32(PropMode::REPLACE, w, pid, AtomEnum::CARDINAL, &[of]).unwrap();
            if closes {
                conn.change_property32(PropMode::REPLACE, w, protocols, AtomEnum::ATOM, &[delete]).unwrap();
            }
            conn.map_window(w).unwrap();
            w
        };
        // from the bottom: a main window in a frame, a game's, one that can't be closed, a stranger's
        let main = window(window(root, 1, false), 40, true);
        let game = window(root, 41, true);
        window(root, 41, false);
        window(root, 99, true);
        conn.sync().unwrap();
        let ask = |asked: &[Window]| close_top_window(Some(&display), &[40, 41], asked);
        assert_eq!(ask(&[]), Some(game));
        assert_eq!(ask(&[game]), Some(main));
        assert_eq!(ask(&[game, main]), None);
        conn.sync().unwrap();
        for w in [game, main] {
            let Event::ClientMessage(m) = conn.wait_for_event().unwrap() else { panic!() };
            assert_eq!((m.window, m.type_, m.data.as_data32()[0]), (w, protocols, delete));
        }
        let _ = xvfb.kill();
        let _ = xvfb.wait();
    }
}
