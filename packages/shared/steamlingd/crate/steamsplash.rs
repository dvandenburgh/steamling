// steamling-steam-splash <WxH> -- <steam command...>: gamescope's child for game mode. Plays the
// boot animation until Steam's menus are there, runs Steam, and once Steam exits stops whatever it
// left running, so gamescope can close and the session bring Steam back.
//
// The splash lives in a process of its own, so nothing that goes wrong with a picture can take
// Steam down. steamling-steam keeps a shell version for the start after one that never got as far
// as a running Steam (STEAMLING_SPLASH_TRY).
use std::collections::HashSet;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeGCAux, ChangeWindowAttributesAux, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask,
    ImageFormat, ImageOrder, PropMode, Rectangle, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

const THEME: &str = "/usr/share/plymouth/themes/steamling";
const PLYMOUTHD_CONF: &str = "/etc/plymouth/plymouthd.conf";
/// Steam's own app id. Under gamescope -e only windows with one can take focus, and nothing is
/// focused until GAMESCOPECTRL_BASELAYER_APPID names one, so the splash carries it too. Big Picture
/// maps later and outranks that window by map order, long before it has anything to show.
const STEAM_APPID: u32 = 769;
/// The boot splash leaves the screen on the still pose, so the steam sets in over this many frames.
const RAMP: usize = 15;
/// Once Steam has a window, how long it may stay smaller than the screen (an updater does), and
/// how long a window that fills it may go without showing its menus.
const FILL_LIMIT: Duration = Duration::from_secs(8);
const SHOW_LIMIT: Duration = Duration::from_secs(12);
/// Steam's menus light up most of the screen. Its loading screen (a spinner, a line of text and a
/// bar) and its own start-up movie (a small logo) keep to the middle third. So a fifth of the way in
/// from either side it's black until the menus come. In thousandths of what `lit` looks at.
const MENUS_LIT: usize = 200;
/// With a start-up movie of the user's: whatever comes first, in the middle too.
const MOVIE_LIT: usize = 2;
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// The menus get a moment to fill in before the splash fades.
const DRAW_TIME: Duration = Duration::from_millis(300);
const FADE: Duration = Duration::from_millis(250);
/// A Steam that has run this long counts as started.
const STARTED: Duration = Duration::from_secs(10);

/// Milestones on the clock steamling-steam started, to its log and the journal.
#[derive(Clone, Copy)]
struct Clock(u64);

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Clock {
    fn mark(self, msg: &str) {
        let ms = unix_ms().saturating_sub(self.0);
        let line = format!("+{}.{:03}s: {msg}", ms / 1000, ms % 1000);
        eprintln!("[steamling-steam-splash] {line}");
        if let Ok(text) = std::ffi::CString::new(line) {
            // SAFETY: both strings are NUL-terminated and outlive the calls; the format takes one %s.
            unsafe {
                libc::openlog(c"steamling-steam-splash".as_ptr(), 0, libc::LOG_USER);
                libc::syslog(libc::LOG_NOTICE, c"%s".as_ptr(), text.as_ptr());
            }
        }
    }
}

// ------------------------------------------------------------------------------ the theme

/// The last value of a key; plymouth allows spaces around the "=".
fn ply_key(text: &str, key: &str) -> Option<String> {
    text.lines().rev().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key && !v.trim().is_empty()).then(|| v.trim().to_string())
    })
}

fn number(v: Option<String>, default: &str) -> String {
    v.filter(|v| {
        v.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            && v.ends_with(|c: char| c.is_ascii_digit())
            && v.parse::<f64>().is_ok()
    })
    .unwrap_or_else(|| default.to_string())
}

/// What plymouth's two-step draws and where: the watermark DeviceScale-times its size, placed by
/// truncated logical-pixel maths, on its BackgroundStartColor, and its throbber frames centred on
/// the animation alignment. Read back so the animation carries on in the same place once gamescope
/// has the panel.
struct Theme {
    dir: PathBuf,
    scale: u32,
    mark_at: (String, String),
    frames_at: (String, String),
    bg: String,
    frames: bool,
}

impl Theme {
    fn read(dir: &Path, plymouthd: &Path) -> Theme {
        let conf = fs::read_to_string(plymouthd).unwrap_or_default();
        let theme = fs::read_to_string(dir.join("steamling.plymouth")).unwrap_or_default();
        let scale = ply_key(&conf, "DeviceScale").and_then(|v| v.parse().ok()).filter(|s| (1..=9).contains(s));
        let at =
            |h: &str, v: &str, dh: &str, dv: &str| (number(ply_key(&theme, h), dh), number(ply_key(&theme, v), dv));
        let hex = |v: &String| v.len() == 8 && v.starts_with("0x") && v[2..].bytes().all(|b| b.is_ascii_hexdigit());
        Theme {
            dir: dir.to_path_buf(),
            // a missing DeviceScale falls back to 1, which is never off-screen
            scale: scale.unwrap_or(1),
            // two-step's own defaults for alignments the theme leaves out
            mark_at: at("WatermarkHorizontalAlignment", "WatermarkVerticalAlignment", "1.0", "0.5"),
            frames_at: at("HorizontalAlignment", "VerticalAlignment", "0.5", "0.5"),
            bg: ply_key(&theme, "BackgroundStartColor").filter(hex).unwrap_or_else(|| "0x202126".to_string()),
            frames: dir.join("throbber-0001.png").exists(),
        }
    }

    fn watermark(&self) -> PathBuf {
        self.dir.join("watermark.png")
    }

    fn frame(&self, i: usize) -> PathBuf {
        self.dir.join(format!("throbber-{:04}.png", i + 1))
    }

    fn colour(&self) -> [u8; 3] {
        let v = u32::from_str_radix(&self.bg[2..], 16).unwrap_or(0);
        [(v >> 16) as u8, (v >> 8) as u8, v as u8]
    }
}

// ------------------------------------------------------------------------------ pictures

struct Image {
    w: usize,
    h: usize,
    /// RGBA, not premultiplied
    px: Vec<u8>,
}

fn load_png(path: &Path) -> Option<Image> {
    let mut dec = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).ok()?));
    dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let px = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return None,
    };
    (w > 0 && h > 0 && px.len() >= w * h * 4).then_some(Image { w, h, px })
}

/// Bilinear, for a DeviceScale above 1; at 1 the picture is used as it is.
fn scale(img: Image, by: usize) -> Image {
    if by == 1 {
        return img;
    }
    let (w, h) = (img.w * by, img.h * by);
    let mut px = Vec::with_capacity(w * h * 4);
    let axis = |i: usize, n: usize| {
        let f = ((i as f32 + 0.5) / by as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        (f as usize, (f as usize + 1).min(n - 1), f.fract())
    };
    for y in 0..h {
        let (y0, y1, fy) = axis(y, img.h);
        for x in 0..w {
            let (x0, x1, fx) = axis(x, img.w);
            for c in 0..4 {
                let at = |x: usize, y: usize| img.px[(y * img.w + x) * 4 + c] as f32;
                let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
                let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
                px.push((top * (1.0 - fy) + bottom * fy + 0.5) as u8);
            }
        }
    }
    Image { w, h, px }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Rect {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

/// A piece of the screen as the X server takes it: 32 bits a pixel, blue first.
#[derive(Clone)]
struct Canvas {
    at: Rect,
    px: Vec<u8>,
}

impl Canvas {
    fn filled(at: Rect, [r, g, b]: [u8; 3]) -> Canvas {
        Canvas { at, px: [b, g, r, 0].repeat(at.w * at.h) }
    }

    /// Draws a picture whose corner is at (x, y) on the screen, clipped to the canvas.
    fn draw(&mut self, img: &Image, x: i64, y: i64) {
        // the columns of the picture that land on the canvas
        let left = (self.at.x as i64 - x).clamp(0, img.w as i64) as usize;
        let right = ((self.at.x + self.at.w) as i64 - x).clamp(left as i64, img.w as i64) as usize;
        for (iy, line) in img.px.chunks_exact(img.w * 4).take(img.h).enumerate() {
            let cy = y + iy as i64 - self.at.y as i64;
            if cy < 0 || cy >= self.at.h as i64 || left == right {
                continue;
            }
            let start = (cy as usize * self.at.w + (x + left as i64) as usize - self.at.x) * 4;
            let onto = &mut self.px[start..start + (right - left) * 4];
            for (d, s) in onto.chunks_exact_mut(4).zip(line[left * 4..right * 4].chunks_exact(4)) {
                let a = s[3] as u32;
                if a == 0 {
                    continue;
                }
                // ffmpeg's rounding, so the start-up movie carries on in the very same colours
                let mix = |d: u8, s: u8| (((d as u32 * (255 - a) + s as u32 * a + 128) * 257) >> 16) as u8;
                (d[0], d[1], d[2]) = (mix(d[0], s[2]), mix(d[1], s[1]), mix(d[2], s[0]));
            }
        }
    }

    /// Moves `num`/`den` of the way from `from`, a canvas of the same place, to this one.
    fn blended_from(mut self, from: &Canvas, num: usize, den: usize) -> Canvas {
        for (to, from) in self.px.iter_mut().zip(&from.px) {
            *to = ((*from as usize * (den - num) + *to as usize * num + den / 2) / den) as u8;
        }
        self
    }

    /// The smallest piece holding every pixel that differs from `other`, a canvas of the same place.
    fn changed_from(&self, other: &Canvas) -> Option<Canvas> {
        let row = self.at.w * 4;
        let (mut top, mut bottom, mut left, mut right) = (usize::MAX, 0, usize::MAX, 0);
        for (y, (a, b)) in self.px.chunks_exact(row).zip(other.px.chunks_exact(row)).enumerate() {
            if a == b {
                continue;
            }
            let differs = |x: &usize| a[x * 4..x * 4 + 4] != b[x * 4..x * 4 + 4];
            top = top.min(y);
            bottom = y + 1;
            left = left.min((0..self.at.w).find(differs)?);
            right = right.max((0..self.at.w).rev().find(differs)? + 1);
        }
        (bottom > 0)
            .then(|| self.cut(Rect { x: self.at.x + left, y: self.at.y + top, w: right - left, h: bottom - top }))
    }

    fn cut(&self, at: Rect) -> Canvas {
        let mut px = Vec::with_capacity(at.w * at.h * 4);
        for y in 0..at.h {
            let start = ((at.y - self.at.y + y) * self.at.w + at.x - self.at.x) * 4;
            px.extend_from_slice(&self.px[start..start + at.w * 4]);
        }
        Canvas { at, px }
    }

    fn paste(&mut self, piece: &Canvas) {
        for (y, line) in piece.px.chunks_exact(piece.at.w * 4).enumerate() {
            let start = ((piece.at.y - self.at.y + y) * self.at.w + piece.at.x - self.at.x) * 4;
            self.px[start..start + line.len()].copy_from_slice(line);
        }
    }
}

/// The animation: what's on screen now, and each frame's changed pixels, kept after the first loop
/// so the next ones cost a small copy each instead of a PNG to decode.
struct Animation<'a> {
    theme: &'a Theme,
    still: Canvas,
    now: Canvas,
    size: (usize, usize),
    pieces: Vec<Option<Option<Canvas>>>,
    next: usize,
    /// frames shown so far, up to RAMP
    shown: usize,
}

/// The part of a w-by-h picture at (x, y) that is on the screen.
fn on_screen(x: i64, y: i64, w: usize, h: usize, size: (usize, usize)) -> Rect {
    let clip = |v: i64, max: usize| v.clamp(0, max as i64) as usize;
    let (x0, y0) = (clip(x, size.0), clip(y, size.1));
    Rect { x: x0, y: y0, w: clip(x + w as i64, size.0) - x0, h: clip(y + h as i64, size.1) - y0 }
}

impl<'a> Animation<'a> {
    fn load(theme: &'a Theme, size: (usize, usize)) -> Option<Animation<'a>> {
        let s = theme.scale as f64;
        let num = |v: &str| v.parse::<f64>().unwrap_or(0.5);
        let mark = scale(load_png(&theme.watermark())?, theme.scale as usize);
        let place = |screen: usize, w: usize, a: &str| (s * ((screen as f64 - w as f64) / s * num(a)).trunc()) as i64;
        let (mx, my) = (place(size.0, mark.w, &theme.mark_at.0), place(size.1, mark.h, &theme.mark_at.1));
        let mut area = on_screen(mx, my, mark.w, mark.h, size);
        if theme.frames {
            let first = scale(load_png(&theme.frame(0))?, theme.scale as usize);
            let (x, y) = Self::frame_at(theme, size, &first);
            let f = on_screen(x, y, first.w, first.h, size);
            let (x0, y0) = (area.x.min(f.x), area.y.min(f.y));
            let (x1, y1) = ((area.x + area.w).max(f.x + f.w), (area.y + area.h).max(f.y + f.h));
            area = Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
        }
        if area.w == 0 || area.h == 0 {
            return None;
        }
        let mut still = Canvas::filled(area, theme.colour());
        still.draw(&mark, mx, my);
        let frames = if theme.frames { (0..).take_while(|&i| theme.frame(i).exists()).count() } else { 0 };
        let now = still.clone();
        Some(Animation { theme, still, now, size, pieces: vec![None; frames], next: 0, shown: 0 })
    }

    fn frame_at(theme: &Theme, size: (usize, usize), img: &Image) -> (i64, i64) {
        let s = theme.scale as f64;
        let at = |screen: usize, w: usize, a: &str| {
            (s * (screen as f64 / s * a.parse::<f64>().unwrap_or(0.5) - w as f64 / s / 2.0).trunc()) as i64
        };
        (at(size.0, img.w, &theme.frames_at.0), at(size.1, img.h, &theme.frames_at.1))
    }

    /// Moves on a frame; the piece of the screen it changed, if any.
    fn step(&mut self) -> Option<Canvas> {
        let i = self.next;
        self.next = (i + 1) % self.pieces.len().max(1);
        let known = self.pieces.get(i)?;
        let piece = match known {
            Some(p) => p.clone(),
            None => {
                let mut full = self.still.clone();
                if let Some(img) = load_png(&self.theme.frame(i)) {
                    let img = scale(img, self.theme.scale as usize);
                    let (x, y) = Self::frame_at(self.theme, self.size, &img);
                    full.draw(&img, x, y);
                }
                // these don't follow the loop's own frame before them, so they aren't kept
                if self.shown < RAMP {
                    self.shown += 1;
                    full.blended_from(&self.still, self.shown, RAMP).changed_from(&self.now)
                } else {
                    let piece = full.changed_from(&self.now);
                    self.pieces[i] = Some(piece.clone());
                    piece
                }
            }
        };
        if let Some(p) = &piece {
            self.now.paste(p);
        }
        piece
    }
}

// ------------------------------------------------------------------------------ the splash

type XResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Steam's windows among GAMESCOPE_FOCUSABLE_WINDOWS' [window, appid, pid] triplets.
fn steam_windows(list: &[u32], ours: Window) -> Vec<Window> {
    list.chunks_exact(3).filter(|t| t[1] == STEAM_APPID && t[0] != ours).map(|t| t[0]).collect()
}

/// How much of a window shows anything but black, in thousandths of the strips from its top to its
/// bottom that start at `columns`. None where it can't be read. X hands out what a client presented
/// straight to the compositor too.
fn lit(conn: &impl Connection, id: Window, columns: &[u16], height: u16) -> Option<usize> {
    let asked: Vec<_> = columns
        .iter()
        .map(|&x| conn.get_image(ImageFormat::Z_PIXMAP, id, x as i16, 0, 8, height, !0).ok())
        .collect::<Option<_>>()?;
    let (mut lit, mut all) = (0, 0);
    for cookie in asked {
        let strip = cookie.reply().ok()?.data;
        lit += strip.chunks_exact(4).filter(|p| p[..3].iter().any(|&c| c > 16)).count();
        all += strip.len() / 4;
    }
    (all > 0).then(|| lit * 1000 / all)
}

/// Shows the boot animation on `display` until Steam's menus are there, or the start-up movie the
/// user picked (`own_movie`). An error is the X connection going away or never being there.
///
/// Two windows, because gamescope puts Steam's own window in front of anything else of Steam's as
/// soon as it's mapped, and that one stays black for seconds: the first is what's focused until
/// then, the second an overlay like Steam's own, over whatever is focused.
fn splash(display: Option<&str>, theme: &Theme, own_movie: bool, clock: Clock) -> XResult<()> {
    let (conn, screen) = x11rb::connect(display)?;
    let screen = &conn.setup().roots[screen];
    let root = screen.root;
    let format = conn.setup().pixmap_formats.iter().find(|f| f.depth == screen.root_depth).ok_or("no pixmap format")?;
    if screen.root_depth != 24 || format.bits_per_pixel != 32 || conn.setup().image_byte_order != ImageOrder::LSB_FIRST
    {
        return Err("the screen isn't 24-bit colour".into());
    }
    let (w, h) = (screen.width_in_pixels, screen.height_in_pixels);
    let mut anim = Animation::load(theme, (w as usize, h as usize)).ok_or("couldn't read the boot theme")?;

    let atom = |name: &str| -> XResult<u32> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let (steam_game, base_layer) = (atom("STEAM_GAME")?, atom("GAMESCOPECTRL_BASELAYER_APPID")?);
    let (steam_overlay, opacity) = (atom("STEAM_OVERLAY")?, atom("_NET_WM_WINDOW_OPACITY")?);
    let focusable = atom("GAMESCOPE_FOCUSABLE_WINDOWS")?;

    let blank = conn.generate_id()?;
    let cursor = conn.generate_id()?;
    conn.create_pixmap(1, blank, root, 1, 1)?;
    let bit = conn.generate_id()?;
    conn.create_gc(bit, blank, &CreateGCAux::new().foreground(0))?;
    conn.put_image(ImageFormat::Z_PIXMAP, blank, bit, 1, 1, 0, 0, 0, 1, &[0, 0, 0, 0])?;
    conn.create_cursor(cursor, blank, blank, 0, 0, 0, 0, 0, 0, 0, 0)?;

    let gc = conn.generate_id()?;
    conn.create_gc(gc, root, &CreateGCAux::new().graphics_exposures(0))?;
    let limit = conn.maximum_request_bytes();
    let put = |to: u32, c: &Canvas| -> XResult<()> {
        // whole rows, as many as one request takes (the server's limit is 256 KB without BIG-REQUESTS)
        let rows = ((limit.saturating_sub(64)) / (c.at.w * 4)).max(1);
        for (i, part) in c.px.chunks(rows * c.at.w * 4).enumerate() {
            let n = part.len() / (c.at.w * 4);
            conn.put_image(
                ImageFormat::Z_PIXMAP,
                to,
                gc,
                c.at.w as u16,
                n as u16,
                c.at.x as i16,
                (c.at.y + i * rows) as i16,
                0,
                screen.root_depth,
                part,
            )?;
        }
        Ok(())
    };

    // The still pose, where the boot splash left it, is the windows' own background: it's there from
    // the first frame gamescope shows, instead of a black one.
    let [r, g, b] = theme.colour();
    let still = conn.generate_id()?;
    conn.create_pixmap(screen.root_depth, still, root, w, h)?;
    conn.change_gc(gc, &ChangeGCAux::new().foreground(u32::from_be_bytes([0, r, g, b])))?;
    conn.poly_fill_rectangle(still, gc, &[Rectangle { x: 0, y: 0, width: w, height: h }])?;
    put(still, &anim.still)?;

    let window = |name: &str, tag: u32, value: u32| -> XResult<Window> {
        let win = conn.generate_id()?;
        conn.create_window(
            screen.root_depth,
            win,
            root,
            0,
            0,
            w,
            h,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &CreateWindowAux::new().background_pixmap(still).cursor(cursor),
        )?;
        conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, name.as_bytes())?;
        // Before the map, so gamescope never sees the window without it.
        conn.change_property32(PropMode::REPLACE, win, tag, AtomEnum::CARDINAL, &[value])?;
        conn.map_window(win)?;
        Ok(win)
    };
    conn.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE))?;
    let base = window("steamling-steam-splash", steam_game, STEAM_APPID)?;
    let cover = window("steamling-steam-splash-cover", steam_overlay, 1)?;
    // A Steam that is already up owns the base layer.
    if conn.get_property(false, root, base_layer, AtomEnum::ANY, 0, 1)?.reply()?.value_len == 0 {
        conn.change_property32(PropMode::REPLACE, root, base_layer, AtomEnum::CARDINAL, &[STEAM_APPID])?;
    }
    conn.sync()?;
    clock.mark(&format!("splash up (pid {})", std::process::id()));

    let frame_time = Duration::from_micros(1_000_000 / 30);
    let mut next_frame = Instant::now();
    let (mut check, mut last_check) = (true, Instant::now());
    let mut watched: HashSet<Window> = HashSet::new();
    let mut seen: Option<Instant> = None;
    // Steam's window once it fills the screen, since when it does, and when it was last looked at
    let mut full: Option<(Window, Instant, Instant)> = None;
    let mut fade: Option<Instant> = None;
    let sides = [w / 5, w / 5 * 4, w / 2];
    let (columns, enough) = if own_movie { (&sides[..], MOVIE_LIT) } else { (&sides[..2], MENUS_LIT) };
    loop {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::PropertyNotify(e) if e.atom == focusable => check = true,
                Event::ConfigureNotify(_) => check = true,
                _ => {}
            }
        }
        // No timeout until Steam has a window: a stuck Steam update should keep the splash, not go
        // black. Steam maps its window before it has its final size.
        if full.is_none() && (check || last_check.elapsed() >= Duration::from_secs(1)) {
            (check, last_check) = (false, Instant::now());
            let list = conn.get_property(false, root, focusable, AtomEnum::ANY, 0, 3 * 256)?.reply()?;
            let windows = steam_windows(&list.value32().map(|v| v.collect::<Vec<_>>()).unwrap_or_default(), base);
            if !windows.is_empty() && seen.is_none() {
                seen = Some(Instant::now());
                clock.mark("Steam window mapped; waiting for it to fill the screen");
            }
            let size = conn.get_geometry(root)?.reply()?;
            for id in windows {
                if watched.insert(id) {
                    // a window that has gone by now only sends an error event, which is ignored
                    conn.change_window_attributes(
                        id,
                        &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
                    )?;
                }
                if conn.get_geometry(id)?.reply().is_ok_and(|g| (g.width, g.height) == (size.width, size.height)) {
                    full = Some((id, Instant::now(), Instant::now()));
                }
            }
            if full.is_some() {
                clock.mark("Steam window fills the screen; waiting for its menus");
            }
            continue; // the replies may have brought events along
        }
        if fade.is_none() {
            if let Some((id, since, looked)) = &mut full {
                if looked.elapsed() >= LOOK_EVERY {
                    *looked = Instant::now();
                    if lit(&conn, *id, columns, h).is_some_and(|l| l >= enough) {
                        clock.mark("Steam's menus are up; dropping the splash");
                        fade = Some(Instant::now() + if own_movie { Duration::ZERO } else { DRAW_TIME });
                    } else if since.elapsed() >= SHOW_LIMIT {
                        clock.mark("Steam's menus didn't show within 12 s; dropping the splash anyway");
                        fade = Some(Instant::now());
                    }
                }
            } else if seen.is_some_and(|t| t.elapsed() >= FILL_LIMIT) {
                clock.mark("Steam window didn't fill the screen within 8 s; dropping the splash anyway");
                fade = Some(Instant::now());
            }
        }
        let fading = fade.and_then(|t| Instant::now().checked_duration_since(t));
        if fading.is_some_and(|f| f >= FADE) {
            break;
        }
        let now = Instant::now();
        if now >= next_frame {
            if let Some(f) = fading {
                let left = 1.0 - f.as_secs_f64() / FADE.as_secs_f64();
                let value = [(left * u32::MAX as f64) as u32];
                conn.change_property32(PropMode::REPLACE, cover, opacity, AtomEnum::CARDINAL, &value)?;
                // gamescope shows the new opacity with the window's next picture
                put(cover, &anim.now)?;
            }
            if let Some(piece) = anim.step() {
                put(cover, &piece)?;
            }
            // a late frame moves the ones after it too, rather than making them up in a burst
            next_frame = (next_frame + frame_time).max(now);
        }
        conn.flush()?;
        let mut wake = next_frame.min(last_check + Duration::from_secs(1));
        if let Some((_, _, looked)) = full.filter(|_| fade.is_none()) {
            wake = next_frame.min(looked + LOOK_EVERY);
        }
        wait_readable(&conn, wake.saturating_duration_since(Instant::now()));
    }
    conn.destroy_window(cover)?;
    conn.destroy_window(base)?;
    conn.sync()?;
    Ok(())
}

fn wait_readable(conn: &x11rb::rust_connection::RustConnection, limit: Duration) {
    use std::os::fd::AsRawFd;
    let mut fd = libc::pollfd { fd: conn.stream().as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // rounded up, so a wait of under a millisecond isn't a busy loop
    let ms = limit.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
    // SAFETY: poll reads and writes the one pollfd it is given.
    unsafe { libc::poll(&mut fd, 1, ms) };
}

// ------------------------------------------------------------------------------ Steam's start-up movie

fn sha256(file: Stdio) -> Option<String> {
    let out = Command::new("sha256sum").stdin(file).stderr(Stdio::null()).output().ok()?;
    String::from_utf8(out.stdout).ok()?.get(..64).map(str::to_string)
}

/// 0.2 s of black, 64x64, from ffmpeg -f lavfi -i color=c=black:s=64x64:r=30 -t 0.2 -c:v libvpx-vp9.
const NO_MOVIE: &[u8] = include_bytes!("startup.webm");

/// Steam plays a movie before it shows its menus. The splash covers it, so all it does is hold the
/// menus up; Steam gets one that's over at once, under the name it looks for in its uioverrides
/// folder. A movie someone put there themselves is left alone.
///
/// Returns whether the user has a movie of their own, from there or from the Points Shop.
fn startup_movie(home: &str) -> bool {
    let config = PathBuf::from(home).join(".local/share/Steam/config");
    let dir = config.join("uioverrides/movies");
    // One that an earlier version made, under a name Steam no longer looks for by itself.
    let (old, marker) = (dir.join("deck_startup.webm"), dir.join(".steamling-startup-movie"));
    if let Ok(text) = fs::read_to_string(&marker) {
        let sum = fs::File::open(&old).ok().and_then(|f| sha256(f.into()));
        if sum.is_some() && sum.as_deref() == text.lines().nth(1) {
            let _ = fs::remove_file(&old);
        }
        let _ = fs::remove_file(&marker);
    }
    let ours = dir.join("steam_os_startup.webm");
    if !ours.exists() {
        let tmp = dir.join(".startup.new");
        let made = fs::create_dir_all(&dir).and_then(|()| fs::write(&tmp, NO_MOVIE));
        if let Err(e) = made.and_then(|()| fs::rename(&tmp, &ours)) {
            eprintln!("[steamling-steam-splash] couldn't write {}: {e}", ours.display());
        }
    }
    let movies = |d: &Path| {
        let names = fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path());
        names.filter(|p| p.extension().is_some_and(|x| x == "webm")).collect::<Vec<_>>()
    };
    movies(&dir)
        .iter()
        .chain(&movies(&config.join("startupmovies")))
        .any(|p| *p != ours || fs::read(p).is_ok_and(|m| m != NO_MOVIE))
}

// ------------------------------------------------------------------------------ Steam

/// Runs `f` in a process gamescopereaper adopts: Steam's parent only waits for Steam, so a direct
/// child would stay a zombie. Only for use before this process has threads.
fn orphan(f: impl FnOnce()) {
    // SAFETY: the process is single-threaded here, so the children may run any code; both leave
    // through _exit and never return to the caller.
    unsafe {
        match libc::fork() {
            0 => {
                if libc::fork() == 0 {
                    f();
                }
                libc::_exit(0);
            }
            pid if pid > 0 => {
                libc::waitpid(pid, std::ptr::null_mut(), 0);
            }
            _ => {}
        }
    }
}

/// The live processes under `parent`, this one left out. Zombies are already dead; the reaper
/// collects them.
fn children_of(parent: i32) -> Vec<i32> {
    let me = std::process::id() as i32;
    crate::sys::list("/proc")
        .iter()
        .filter_map(|n| n.parse::<i32>().ok())
        .filter(|&pid| pid != me)
        .filter(|pid| {
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            // "pid (name) state ppid ...": the name may hold spaces and brackets
            let mut rest = stat.rsplit_once(')').map_or("", |(_, r)| r).split_whitespace();
            !matches!(rest.next(), None | Some("Z" | "X")) && rest.next().and_then(|p| p.parse().ok()) == Some(parent)
        })
        .collect()
}

/// gamescopereaper (our parent) is a subreaper and only exits once every process under it has, so
/// anything Steam leaves behind when it quits (Wine's winedevice.exe and wineserver from a Proton
/// game, say) is reparented to it and holds gamescope open: a Steam restart for a client update or a
/// channel switch then sat on "Shutting down" for good. TERM first, then KILL after 3 s.
fn stop_leftovers(reaper: i32, rc: i32, clock: Clock) {
    let left = children_of(reaper);
    if left.is_empty() {
        return;
    }
    let pids: Vec<String> = left.iter().map(i32::to_string).collect();
    clock.mark(&format!("Steam exited ({rc}); stopping what it left running: {}", pids.join(" ")));
    // Orphans of what dies here land on the reaper too, so each pass catches the next level.
    for pass in 1..=30 {
        let left = children_of(reaper);
        if left.is_empty() {
            break;
        }
        for pid in left {
            // SAFETY: a signal to a process found under the reaper a moment ago.
            unsafe { libc::kill(pid, if pass < 30 { libc::SIGTERM } else { libc::SIGKILL }) };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Runs Steam as a child and waits for it, passing on what asks this process to stop. `started` is
/// removed once Steam has run for a while.
fn run_steam(cmd: &[std::ffi::OsString], started: Option<&Path>) -> i32 {
    // SAFETY: a zeroed sigset is what sigemptyset expects; the calls only touch this thread's mask.
    let signals = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in [libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut set, s);
        }
        libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    };
    // std gives the child an empty signal mask, so Steam doesn't inherit the blocked ones.
    let mut child = match Command::new(&cmd[0]).args(&cmd[1..]).env_remove("STEAMLING_SPLASH_TRY").spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("steamling-steam-splash: {}: {e}", cmd[0].to_string_lossy());
            return 127;
        }
    };
    let since = Instant::now();
    let mut pending = started;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0));
        }
        let limit = pending.map(|_| STARTED.saturating_sub(since.elapsed()));
        let ts = limit.map(|d| libc::timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ });
        // SAFETY: waits for one of the signals blocked above; the timeout is a valid timespec or NULL.
        let sig =
            unsafe { libc::sigtimedwait(&signals, std::ptr::null_mut(), ts.as_ref().map_or(std::ptr::null(), |t| t)) };
        if matches!(sig, libc::SIGTERM | libc::SIGINT | libc::SIGHUP) {
            // SAFETY: our own child, not yet waited for, so the pid is still its.
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        }
        if let Some(p) = pending.filter(|_| since.elapsed() >= STARTED) {
            let _ = fs::remove_file(p);
            pending = None;
        }
    }
}

fn systemctl_user(args: &[&str]) -> bool {
    Command::new("systemctl").arg("--user").args(args).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

pub fn run(args: &[std::ffi::OsString]) -> i32 {
    // Taken now: if the reaper dies, whatever adopts this process is not one to clean up under.
    // SAFETY: getppid has no failure and touches no memory.
    let reaper = unsafe { libc::getppid() };
    let size = args.first().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let cmd = match args.get(1) {
        Some(a) if a == "--" => &args[2..],
        _ => args.get(1..).unwrap_or(&[]),
    };
    if size.is_empty() || cmd.is_empty() {
        eprintln!("usage: steamling-steam-splash <WxH> -- <command...>");
        return 2;
    }
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let clock = Clock(env("STEAMLING_STEAM_T0").parse().unwrap_or_else(|_| unix_ms()));

    let own_movie = startup_movie(&env("HOME"));
    orphan(|| {
        let theme = Theme::read(Path::new(THEME), Path::new(PLYMOUTHD_CONF));
        if let Err(e) = splash(None, &theme, own_movie, clock) {
            clock.mark(&format!("splash ended early: {e}"));
        }
    });

    // User services started from here on (KDE's file picker portal, which game mode's portals use)
    // need Steam's X display; without it the portal backend aborted at its first start. Set before
    // Steam can start the portal. xcb: the user manager can still hold the desktop's
    // WAYLAND_DISPLAY from an earlier desktop session. steamling-steam takes both back on its way out.
    if !systemctl_user(&["set-environment", &format!("DISPLAY={}", env("DISPLAY")), "QT_QPA_PLATFORM=xcb"]) {
        clock.mark("couldn't give user services the display");
    }
    systemctl_user(&["reset-failed", "plasma-xdg-desktop-portal-kde.service"]);

    // Steam's screen reader is orca, started by SteamOS Manager as orca.service, which reads the
    // display to watch from this file, as Valve's session writes it. Steam's X display is ours.
    // SAFETY: getuid has no failure and touches no memory.
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| format!("/run/user/{}", unsafe { libc::getuid() }));
    let text = format!(
        "DISPLAY={}\nGAMESCOPE_WAYLAND_DISPLAY={}\nXDG_CURRENT_DESKTOP=gamescope\n",
        env("DISPLAY"),
        env("GAMESCOPE_WAYLAND_DISPLAY")
    );
    let file = format!("{rt}/gamescope-environment");
    let _ = fs::write(format!("{file}.new"), text).and_then(|()| fs::rename(format!("{file}.new"), &file));

    let tried = std::env::var_os("STEAMLING_SPLASH_TRY").map(PathBuf::from);
    let rc = run_steam(cmd, tried.as_deref());
    stop_leftovers(reaper, rc, clock);
    rc
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("steamlingd-splash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn write_png(path: &Path, w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) {
        let mut enc = png::Encoder::new(fs::File::create(path).unwrap(), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let data: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| px(x, y)).collect();
        enc.write_header().unwrap().write_image_data(&data).unwrap();
    }

    /// A white 40x20 watermark and three 20x20 frames, each with one red column further along.
    fn theme(name: &str) -> PathBuf {
        let d = dir(name);
        fs::write(
            d.join("steamling.plymouth"),
            "[two-step]\nHorizontalAlignment = .5\nVerticalAlignment=.5\n\
            WatermarkHorizontalAlignment=.5\nWatermarkVerticalAlignment=.25\nBackgroundStartColor=0x102030\n",
        )
        .unwrap();
        write_png(&d.join("watermark.png"), 40, 20, |_, _| [255, 255, 255, 255]);
        for i in 1..=3u32 {
            write_png(&d.join(format!("throbber-{i:04}.png")), 20, 20, |x, _| {
                if x == i {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 0, 0]
                }
            });
        }
        d
    }

    #[test]
    fn reads_the_theme_as_plymouth_does() {
        let d = theme("theme");
        let conf = d.join("plymouthd.conf");
        fs::write(&conf, "[Daemon]\nDeviceScale = 2\n").unwrap();
        let t = Theme::read(&d, &conf);
        assert_eq!((t.scale, t.frames, t.colour()), (2, true, [0x10, 0x20, 0x30]));
        assert_eq!((t.mark_at.1.as_str(), t.frames_at.0.as_str()), (".25", ".5"));
        // nothing to read: two-step's own defaults, on the desktop's field
        let t = Theme::read(Path::new("/nonexistent"), Path::new("/nonexistent"));
        assert_eq!((t.scale, t.frames, t.bg.as_str(), t.mark_at.0.as_str()), (1, false, "0x202126", "1.0"));
        assert_eq!(number(Some("1e3".into()), "x"), "x");
        assert_eq!(number(Some(".4375".into()), "x"), ".4375");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn steam_gets_a_movie_that_is_over_at_once() {
        let home = dir("movie");
        let config = home.join(".local/share/Steam/config");
        let movies = config.join("uioverrides/movies");
        let (h, ours) = (home.to_str().unwrap(), movies.join("steam_os_startup.webm"));
        assert!(!startup_movie(h));
        assert_eq!(fs::read(&ours).unwrap(), NO_MOVIE);
        // what an earlier version made goes, what the user put there stays and counts
        let (old, marker) = (movies.join("deck_startup.webm"), movies.join(".steamling-startup-movie"));
        for (theirs, sum) in [
            (false, "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"),
            (true, "0000000000000000000000000000000000000000000000000000000000000000"),
        ] {
            fs::write(&old, "hello").unwrap();
            fs::write(&marker, format!("1 abc\n{sum}\n")).unwrap();
            assert_eq!(startup_movie(h), theirs);
            assert_eq!((old.exists(), marker.exists()), (theirs, false));
        }
        fs::remove_file(&old).unwrap();
        fs::write(&ours, "their own").unwrap();
        assert!(startup_movie(h));
        assert_eq!(fs::read(&ours).unwrap(), b"their own");
        fs::remove_file(&ours).unwrap();
        fs::create_dir_all(config.join("startupmovies")).unwrap();
        fs::write(config.join("startupmovies/1.webm"), "").unwrap();
        assert!(startup_movie(h));
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn frames_loop_and_only_send_what_changed() {
        let d = theme("anim");
        let t = Theme::read(&d, Path::new("/nonexistent"));
        // the screen is 100x100: the watermark at (30, 20), the frames at (40, 40)
        let mut a = Animation::load(&t, (100, 100)).unwrap();
        assert_eq!(a.now.at, Rect { x: 30, y: 20, w: 40, h: 40 });
        // it sets in from the still: the first frame's red column is a fifteenth there
        let first = a.step().unwrap();
        assert_eq!(first.at, Rect { x: 41, y: 40, w: 1, h: 20 });
        assert_eq!(first.px[..3], [45, 30, 32]);
        for _ in 1..RAMP {
            a.step();
        }
        assert!(a.pieces.iter().all(Option::is_none));
        // from here on each frame follows the loop's one before it, and its piece is kept
        assert_eq!(a.step().unwrap().at, Rect { x: 41, y: 40, w: 3, h: 20 });
        assert_eq!(a.step().unwrap().at, Rect { x: 41, y: 40, w: 2, h: 20 });
        assert_eq!(a.step().unwrap().at, Rect { x: 42, y: 40, w: 2, h: 20 });
        let screen = a.now.px.clone();
        for _ in 0..3 {
            a.step();
        }
        assert_eq!(a.now.px, screen);
        assert!(a.pieces.iter().all(Option::is_some));
        // a screen smaller than the picture clips it
        let mut small = Animation::load(&t, (30, 24)).unwrap();
        assert_eq!((small.now.at.w, small.now.at.h), (30, 21));
        small.step();
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn scaling_keeps_flat_colour_flat() {
        let img = scale(Image { w: 2, h: 1, px: vec![10, 20, 30, 255, 10, 20, 30, 255] }, 3);
        assert_eq!((img.w, img.h), (6, 3));
        assert!(img.px.chunks_exact(4).all(|p| p == [10, 20, 30, 255]));
    }

    #[test]
    fn finds_steams_windows() {
        assert_eq!(steam_windows(&[7, 769, 1, 8, 570, 2, 9, 769, 3], 7), vec![9]);
        assert!(steam_windows(&[7, 769], 1).is_empty());
    }

    /// Under Xvfb, with this test as gamescope and Steam: the splash is tagged and claims the base
    /// layer, stays while Steam's window is small and while it only has a spinner, and fades once
    /// there are menus.
    #[test]
    fn hands_over_to_steam() {
        let Some((mut xvfb, display)) = crate::xwin::tests::xvfb() else { return };
        let d = theme("handover");
        let (name, dir) = (display.clone(), d.clone());
        let shown = std::thread::spawn(move || {
            let t = Theme::read(&dir, Path::new("/nonexistent"));
            splash(Some(&name), &t, false, Clock(unix_ms())).map_err(|e| e.to_string())
        });
        let (conn, _) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[0].root;
        let atom = |n: &str| conn.intern_atom(false, n.as_bytes()).unwrap().reply().unwrap().atom;
        let value = |w: Window, n: &str| {
            conn.get_property(false, w, atom(n), AtomEnum::ANY, 0, 1)
                .unwrap()
                .reply()
                .unwrap()
                .value32()
                .and_then(|mut v| v.next())
        };
        let until = |what: &str, f: &dyn Fn() -> bool| {
            let t = Instant::now();
            while !f() {
                assert!(t.elapsed() < Duration::from_secs(10), "timed out: {what}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        until("base layer", &|| value(root, "GAMESCOPECTRL_BASELAYER_APPID") == Some(STEAM_APPID));
        let children = || conn.query_tree(root).unwrap().reply().unwrap().children;
        let [base, cover] = children()[..] else { panic!("not two windows") };
        assert_eq!((value(cover, "STEAM_OVERLAY"), value(cover, "STEAM_GAME")), (Some(1), None));
        assert_eq!((value(base, "STEAM_GAME"), value(base, "STEAM_OVERLAY")), (Some(STEAM_APPID), None));
        // the still is there without waiting for a frame: the watermark's white, on the theme's colour
        let pixel = |w: Window, x, y| {
            conn.get_image(ImageFormat::Z_PIXMAP, w, x, y, 1, 1, !0).unwrap().reply().unwrap().data[..3].to_vec()
        };
        assert_eq!((pixel(cover, 5, 5), pixel(cover, 960, 266)), (vec![0x30, 0x20, 0x10], vec![255; 3]));

        let steam = conn.generate_id().unwrap();
        let black = CreateWindowAux::new().background_pixel(0);
        conn.create_window(24, steam, root, 0, 0, 640, 400, 0, WindowClass::INPUT_OUTPUT, 0, &black).unwrap();
        conn.map_window(steam).unwrap();
        let list = [base, STEAM_APPID, 1, steam, STEAM_APPID, 2];
        conn.change_property32(PropMode::REPLACE, root, atom("GAMESCOPE_FOCUSABLE_WINDOWS"), AtomEnum::CARDINAL, &list)
            .unwrap();
        conn.sync().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(children().contains(&cover), "the splash went while Steam's window was small");
        conn.configure_window(steam, &x11rb::protocol::xproto::ConfigureWindowAux::new().width(1920).height(1080))
            .unwrap();
        let gc = conn.generate_id().unwrap();
        conn.create_gc(gc, steam, &CreateGCAux::new().foreground(0x00ff_ffff)).unwrap();
        let paint = |x, y, width, height| {
            conn.poly_fill_rectangle(steam, gc, &[Rectangle { x, y, width, height }]).unwrap();
            conn.sync().unwrap();
        };
        paint(860, 440, 200, 200);
        std::thread::sleep(Duration::from_millis(900));
        assert_eq!(lit(&conn, steam, &[384, 1536], 1080), Some(0));
        assert_eq!(lit(&conn, steam, &[960], 1080), Some(200 * 1000 / 1080));
        assert!(children().contains(&cover), "the splash went while Steam was loading");
        assert_eq!(value(cover, "_NET_WM_WINDOW_OPACITY"), None);
        paint(0, 0, 1920, 1080);
        let drawn = Instant::now();
        until("fade", &|| value(cover, "_NET_WM_WINDOW_OPACITY").is_some_and(|o| o < u32::MAX));
        until("splash gone", &|| children() == [steam]);
        let took = drawn.elapsed();
        assert!(took >= DRAW_TIME + FADE && took < Duration::from_millis(1000), "took {took:?}");
        assert_eq!(shown.join().unwrap(), Ok(()));
        let _ = (xvfb.kill(), xvfb.wait(), fs::remove_dir_all(d));
    }

    #[test]
    fn a_missing_display_is_an_error_not_a_crash() {
        let t = Theme::read(Path::new("/nonexistent"), Path::new("/nonexistent"));
        assert!(splash(Some(":4243"), &t, false, Clock(unix_ms())).is_err());
    }

    /// The whole launcher, under a stand-in for gamescopereaper: Steam's exit code comes back, a
    /// TERM reaches Steam, and what Steam left behind is stopped.
    #[test]
    fn supervises_steam() {
        let d = dir("supervise");
        let steam = d.join("steam");
        // leaves a child that ignores nothing, and answers TERM with its own code
        fs::write(
            &steam,
            format!(
                "#!/bin/sh\ntrap 'exit 7' TERM\nsetsid sleep 300 &\necho $! > {0}/left\necho up > {0}/up\n\
            while :; do sleep 0.05; done\n",
                d.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&steam, fs::Permissions::from_mode(0o755)).unwrap();
        // SAFETY: the child makes itself a subreaper, runs the supervisor's own code and leaves with _exit.
        unsafe {
            let reaper = libc::fork();
            if reaper == 0 {
                libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1);
                let me = libc::getpid();
                let sup = libc::fork();
                if sup == 0 {
                    let rc = run_steam(&[steam.clone().into()], None);
                    stop_leftovers(me, rc, Clock(unix_ms()));
                    libc::_exit(rc);
                }
                while !d.join("up").exists() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                libc::kill(sup, libc::SIGTERM);
                let mut status = 0;
                libc::waitpid(sup, &mut status, 0);
                libc::_exit(libc::WEXITSTATUS(status));
            }
            let mut status = 0;
            libc::waitpid(reaper, &mut status, 0);
            assert_eq!(libc::WEXITSTATUS(status), 7);
        }
        let left = fs::read_to_string(d.join("left")).unwrap();
        let stat = fs::read_to_string(format!("/proc/{}/stat", left.trim())).unwrap_or_default();
        assert!(stat.is_empty() || stat.contains(") Z"), "left running: {stat}");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_steam_that_cannot_start_is_reported() {
        assert_eq!(run_steam(&["/nonexistent/steam".into()], None), 127);
    }
}
