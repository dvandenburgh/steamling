// steamling-x-window-size <window>... : the X screen's size, then each window's, on $DISPLAY.
//
// Prints "screen W H", then "<window> W H" per window that exists (ids as xprop prints them, 0x...
// or decimal); a window that's gone is left out. libX11 is loaded when this runs, since xwininfo
// isn't in the base and steamlingd's daemons have no use for X. Exits 1 when the display can't be
// opened. game mode's splash asks it whether Steam's window fills the screen yet.
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CStr};

type Display = c_void;
type OpenDisplay = unsafe extern "C" fn(*const c_char) -> *mut Display;
type DefaultScreen = unsafe extern "C" fn(*mut Display) -> c_int;
type DisplaySize = unsafe extern "C" fn(*mut Display, c_int) -> c_int;
type GetGeometry = unsafe extern "C" fn(
    *mut Display,
    c_ulong,
    *mut c_ulong,
    *mut c_int,
    *mut c_int,
    *mut c_uint,
    *mut c_uint,
    *mut c_uint,
    *mut c_uint,
) -> c_int;
type Sync = unsafe extern "C" fn(*mut Display, c_int) -> c_int;
type CloseDisplay = unsafe extern "C" fn(*mut Display) -> c_int;
type ErrorHandler = unsafe extern "C" fn(*mut Display, *mut c_void) -> c_int;
type SetErrorHandler = unsafe extern "C" fn(Option<ErrorHandler>) -> Option<ErrorHandler>;

/// libX11's entry points, looked up once.
pub struct X11 {
    open: OpenDisplay,
    default_screen: DefaultScreen,
    width: DisplaySize,
    height: DisplaySize,
    geometry: GetGeometry,
    sync: Sync,
    close: CloseDisplay,
    set_error_handler: SetErrorHandler,
    /// The library handle, for symbols beyond these (the tests make windows with it).
    #[cfg_attr(not(test), allow(dead_code))]
    pub lib: *mut c_void,
}

impl X11 {
    pub fn load() -> Option<X11> {
        // SAFETY: dlopen and dlsym with NUL-terminated names; each symbol is cast to libX11's own
        // signature for it.
        unsafe {
            let lib = libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if lib.is_null() {
                return None;
            }
            let sym = |name: &CStr| {
                let p = libc::dlsym(lib, name.as_ptr());
                (!p.is_null()).then_some(p)
            };
            Some(X11 {
                open: std::mem::transmute::<*mut c_void, OpenDisplay>(sym(c"XOpenDisplay")?),
                default_screen: std::mem::transmute::<*mut c_void, DefaultScreen>(sym(c"XDefaultScreen")?),
                width: std::mem::transmute::<*mut c_void, DisplaySize>(sym(c"XDisplayWidth")?),
                height: std::mem::transmute::<*mut c_void, DisplaySize>(sym(c"XDisplayHeight")?),
                geometry: std::mem::transmute::<*mut c_void, GetGeometry>(sym(c"XGetGeometry")?),
                sync: std::mem::transmute::<*mut c_void, Sync>(sym(c"XSync")?),
                close: std::mem::transmute::<*mut c_void, CloseDisplay>(sym(c"XCloseDisplay")?),
                set_error_handler: std::mem::transmute::<*mut c_void, SetErrorHandler>(sym(c"XSetErrorHandler")?),
                lib,
            })
        }
    }
}

/// A window that is gone raises BadDrawable; libX11's default handler would exit the process.
unsafe extern "C" fn ignore_errors(_: *mut Display, _: *mut c_void) -> c_int {
    0
}

/// A window id as xprop prints it: 0x... hex or decimal.
fn window_id(arg: &str) -> Option<c_ulong> {
    match arg.strip_prefix("0x").or_else(|| arg.strip_prefix("0X")) {
        Some(hex) => c_ulong::from_str_radix(hex, 16).ok(),
        None => arg.parse().ok(),
    }
}

/// The lines to print, or None when the display can't be opened.
pub fn sizes(x: &X11, args: &[&str]) -> Option<Vec<String>> {
    // SAFETY: calls into libX11 with a display it opened, closed before returning.
    unsafe {
        (x.set_error_handler)(Some(ignore_errors));
        let d = (x.open)(std::ptr::null());
        if d.is_null() {
            return None;
        }
        let screen = (x.default_screen)(d);
        let mut out = vec![format!("screen {} {}", (x.width)(d, screen), (x.height)(d, screen))];
        for arg in args {
            let Some(window) = window_id(arg) else { continue };
            let (mut root, mut wx, mut wy) = (0, 0, 0);
            let (mut w, mut h, mut border, mut depth) = (0, 0, 0, 0);
            let ok = (x.geometry)(d, window, &mut root, &mut wx, &mut wy, &mut w, &mut h, &mut border, &mut depth);
            (x.sync)(d, 0);
            if ok != 0 {
                out.push(format!("{arg} {w} {h}"));
            }
        }
        (x.close)(d);
        Some(out)
    }
}

pub fn run(args: &[&str]) -> i32 {
    let Some(x) = X11::load() else { return 1 };
    match sizes(&x, args) {
        Some(lines) => {
            for l in lines {
                println!("{l}");
            }
            0
        }
        None => 1,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    /// An X server of our own and its display name, when Xvfb is installed.
    pub fn xvfb() -> Option<(Child, String)> {
        let mut fds = [0; 2];
        // SAFETY: pipe fills the two descriptors.
        unsafe { libc::pipe(fds.as_mut_ptr()) };
        let child = Command::new("Xvfb")
            .args(["-displayfd", &fds[1].to_string(), "-screen", "0", "1920x1080x24", "-nolisten", "tcp"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        // SAFETY: our ends of the pipe, each closed once.
        let number = unsafe {
            libc::close(fds[1]);
            let mut buf = [0u8; 16];
            let n = libc::read(fds[0], buf.as_mut_ptr().cast(), buf.len());
            libc::close(fds[0]);
            String::from_utf8_lossy(&buf[..n.max(0) as usize]).trim().to_string()
        };
        Some((child.ok()?, format!(":{number}")))
    }

    #[test]
    fn ids() {
        assert_eq!(window_id("0x1a00003"), Some(0x1a00003));
        assert_eq!(window_id("27262979"), Some(27262979));
        assert_eq!(window_id("not-a-window"), None);
    }

    /// Under Xvfb, when there is one: the screen's size and each window's, a window that's gone
    /// left out, and no display at all failing.
    #[test]
    fn under_xvfb() {
        let Some(x) = X11::load() else { return };
        let Some((mut xvfb, display)) = xvfb() else { return };
        std::env::set_var("DISPLAY", display);
        // Two windows of our own, made through the same libX11.
        type Create = unsafe extern "C" fn(
            *mut Display,
            c_ulong,
            c_int,
            c_int,
            c_uint,
            c_uint,
            c_uint,
            c_ulong,
            c_ulong,
        ) -> c_ulong;
        type Root = unsafe extern "C" fn(*mut Display) -> c_ulong;
        type Flush = unsafe extern "C" fn(*mut Display) -> c_int;
        // SAFETY: as in X11::load.
        let (small, full) = unsafe {
            let create: Create = std::mem::transmute(libc::dlsym(x.lib, c"XCreateSimpleWindow".as_ptr()));
            let root: Root = std::mem::transmute(libc::dlsym(x.lib, c"XDefaultRootWindow".as_ptr()));
            let flush: Flush = std::mem::transmute(libc::dlsym(x.lib, c"XFlush".as_ptr()));
            let d = (x.open)(std::ptr::null());
            assert!(!d.is_null(), "Xvfb did not start");
            let small = create(d, root(d), 0, 0, 1280, 800, 0, 0, 0);
            let full = create(d, root(d), 0, 0, 1920, 1080, 0, 0, 0);
            flush(d);
            (format!("{small:#x}"), full.to_string())
        };
        let got = sizes(&x, &[&small, &full, "0x7777777", "not-a-window"]).unwrap();
        assert_eq!(got, vec!["screen 1920 1080".to_string(), format!("{small} 1280 800"), format!("{full} 1920 1080")]);
        std::env::set_var("DISPLAY", ":4242");
        assert!(sizes(&x, &[]).is_none());
        let _ = xvfb.kill();
        let _ = xvfb.wait();
    }
}
