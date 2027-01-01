// Emulated games, from ES-DE and from Steam:
//   steamling-play <system> <rom>   what every Steam favorite shortcut runs, so an emulator or core
//                                   swap happens here once and existing shortcuts keep working
//   es-<emulator> [args...]         ES-DE's way to each standalone emulator (es_systems.xml). ES-DE
//                                   doesn't come through steamling-play: keep the two aligned
//   es-retroarch [args...]          every RetroArch start, from either
//   steamlingd emulators            each emulator and where it is, as steamling-roms-init finds them
//
// Each cleans Steam's settings out of the environment, writes the emulator's log, moves onto the
// game cores and becomes the emulator, with a watcher beside it for the buttons that close it
// (quitcombo.rs).
use crate::board::{self, Board};
use crate::quitcombo::{self, Ask};
use crate::{cemuprofile, emupads, romsinit, romsync, squash, sys};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const CORES: &str = "/usr/lib/libretro";
const CORE_INFO: &str = "/usr/share/libretro/info";

/// An emulator: its name in ~/Emulation/emulators and in the logs, what ES-DE's wrapper for it is
/// called, our packaged AppImage, and the names a build installed any other way has on PATH. Ours
/// that aren't AppImages are on PATH under the first of those.
struct Emulator {
    name: &'static str,
    wrapper: &'static str,
    packaged: Option<&'static str>,
    on_path: &'static [&'static str],
}

const fn emulator(
    name: &'static str,
    wrapper: &'static str,
    packaged: Option<&'static str>,
    on_path: &'static [&'static str],
) -> Emulator {
    Emulator { name, wrapper, packaged, on_path }
}

#[rustfmt::skip]
const EMULATORS: [Emulator; 11] = [
    emulator("armsx2", "es-armsx2", Some("/opt/steamling/emulators/armsx2/ARMSX2.AppImage"), &["armsx2", "ARMSX2"]),
    // The packaged Eden is only on handhelds from before it was dropped.
    emulator("eden", "es-eden", Some("/opt/steamling/emulators/eden/Eden.AppImage"), &["eden", "Eden"]),
    emulator("lichii", "es-lichii", None, &["lichii"]),
    emulator("ryujinx", "es-ryujinx", None, &["Ryujinx", "Ryujinx.Ava", "ryujinx"]),
    emulator("rpcs3", "es-rpcs3", Some("/opt/steamling/emulators/rpcs3/rpcs3.AppImage"), &["rpcs3"]),
    emulator("vita3k", "es-vita3k", Some("/opt/steamling/emulators/vita3k/Vita3K.AppImage"), &["Vita3K", "vita3k"]),
    emulator("xemu", "es-xemu", Some("/opt/steamling/emulators/xemu/xemu.AppImage"), &["xemu"]),
    emulator("dolphin", "es-dolphin", None, &["dolphin-emu"]),
    emulator("cemu", "es-cemu", None, &["Cemu"]),
    emulator("azahar", "es-azahar", None, &["azahar"]),
    emulator("ppsspp", "es-psp", None, &["PPSSPPSDL", "ppsspp"]),
];

/// What a system's games run in: a libretro core, or a standalone emulator with these arguments
/// before the game.
#[derive(Debug, PartialEq)]
enum Player {
    Core(&'static str),
    Alone(&'static str, &'static [&'static str]),
}

/// `label` is the emulator picked for the system in ES-DE ("Alternative emulator"), which the Steam
/// shortcut has to follow; it's only asked for where there's a choice.
fn player(system: &str, label: impl Fn() -> String) -> Option<Player> {
    use Player::{Alone, Core};
    Some(match system {
        "nes" | "famicom" | "fds" => Core("fceumm"),
        "snes" | "sfc" => Core("snes9x"),
        "n64" => Core("mupen64plus_next"),
        "gb" | "gbc" => Core("gambatte"),
        "gba" => Core("mgba"),
        "nds" => Core("melonds"),
        "genesis" | "megadrive" | "mastersystem" | "gamegear" | "segacd" | "megacd" => Core("genesis_plus_gx"),
        "sega32x" => Core("picodrive"),
        "saturn" => Core("yabasanshiro"),
        "dreamcast" => Core("flycast"),
        "psx" => Core("swanstation"),
        "tg16" | "pcengine" | "tg-cd" | "pcenginecd" => Core("mednafen_pce_fast"),
        "supergrafx" | "sgfx" => Core("mednafen_supergrafx"),
        "neogeo" | "fbneo" => Core("fbneo"),
        "cps1" | "cps2" | "cps3" | "arcade" | "mame" if label().contains("MAME") => Core("mame2003_plus"),
        "cps1" | "cps2" | "cps3" | "arcade" | "mame" => Core("fbneo"),
        "atari2600" => Core("stella"),
        "atari7800" => Core("prosystem"),
        "atarilynx" => Core("handy"),
        "atarijaguar" => Core("virtualjaguar"),
        "wonderswan" | "wonderswancolor" => Core("mednafen_wswan"),
        "ngp" | "ngpc" => Core("mednafen_ngp"),
        "virtualboy" => Core("mednafen_vb"),
        "psp" => Alone("ppsspp", &["--fullscreen"]),
        "gc" | "wii" => Alone("dolphin", &["-b", "-e"]),
        "ps2" => Alone("armsx2", &["-batch", "-fullscreen", "--"]),
        "ps3" => Alone("rpcs3", &["--no-gui"]),
        "xbox" => Alone("xemu", &["-full-screen", "-dvd_path"]),
        "n3ds" | "3ds" => Alone("azahar", &["-f"]),
        "switch" if label().contains("Ryujinx") => Alone("ryujinx", &[]),
        "switch" if label().contains("Lichii") => Alone("lichii", &["-f", "-g"]),
        "switch" => Alone("eden", &["-f", "-g"]),
        "switch2" => Alone("lichii", &["--steamling-switch2", "-f", "-g"]),
        "psvita" => Alone("vita3k", &["-r"]),
        "wiiu" => Alone("cemu", &["-f", "-g"]),
        _ => return None,
    })
}

/// How RPCS3 is asked for a game. ES-DE's .ps3 files hold no game but the serial of one that's
/// installed in RPCS3 (NPUB30133), which it wants spelled out, and the shortcuts RPCS3 makes name the
/// game at the end of their command. A folder can be named .ps3 too, and that one is the game itself.
fn ps3_game(arg: &OsString) -> OsString {
    let path = Path::new(arg);
    let kind = path.extension().unwrap_or_default().to_ascii_lowercase();
    if !(kind == "ps3" || kind == "desktop") || !fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() < 65536) {
        return arg.clone();
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    let game = if kind == "ps3" {
        let serial = text.trim();
        let whole = !serial.is_empty() && serial.bytes().all(|b| b.is_ascii_alphanumeric());
        whole.then(|| format!("%RPCS3_GAMEID%:{serial}"))
    } else {
        // Exec="<RPCS3>" --no-gui "%%RPCS3_GAMEID%%:NPUB30133", a percent sign written twice as
        // shortcuts have it.
        text.lines()
            .filter_map(|l| l.strip_prefix("Exec=")?.split_once(" --no-gui "))
            .map(|(_, game)| game.trim().trim_matches('"').replace("%%", "%"))
            .find(|game| !game.is_empty())
    };
    game.map_or_else(|| arg.clone(), Into::into)
}

/// The first <label> in a gamelist, which is where ES-DE keeps a system's alternative emulator. It's
/// written at the top, and a scraped gamelist can run to megabytes, so the rest stays unread.
fn gamelist_label(path: &Path) -> String {
    let Ok(file) = File::open(path) else { return String::new() };
    for line in BufReader::new(file).split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line);
        let Some((before, _)) = line.rsplit_once("</label>") else { continue };
        if let Some((_, label)) = before.rsplit_once("<label>") {
            return label.to_string();
        }
    }
    String::new()
}

fn executable(path: &Path) -> bool {
    use std::ffi::CString;
    // SAFETY: access reads the NUL-terminated path.
    path.is_file()
        && CString::new(path.as_os_str().as_bytes()).is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::X_OK) == 0 })
}

/// What a launch reads from its surroundings; tests point it elsewhere.
struct Launch {
    home: PathBuf,
    state: PathBuf,
    runtime: PathBuf,
    path: OsString,
    core_info: PathBuf,
    opt: PathBuf, // in front of the packaged AppImages' paths
}

impl Launch {
    fn new() -> Launch {
        let dir = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = dir("HOME").unwrap_or_else(|| crate::py::passwd_home().into());
        Launch {
            state: dir("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state")),
            runtime: dir("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()),
            path: std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into()),
            core_info: CORE_INFO.into(),
            opt: "/".into(),
            home,
        }
    }

    fn on_path(&self, name: &str) -> Option<PathBuf> {
        std::env::split_paths(&self.path).map(|d| d.join(name)).find(|p| executable(p))
    }

    fn drop_dir(&self, emulator: &Emulator) -> PathBuf {
        self.home.join("Emulation/emulators").join(emulator.name)
    }

    /// Where an emulator is. A build in ~/Emulation/emulators/<name>/ wins over the packaged one, and
    /// one the user installed normally (Ryujinx from the AUR, say) comes last: our rule for it in
    /// es_find_rules.xml keeps ES-DE from looking on PATH itself.
    fn find(&self, emulator: &Emulator) -> Option<PathBuf> {
        self.look_for(emulator, true)
    }

    fn look_for(&self, emulator: &Emulator, warn: bool) -> Option<PathBuf> {
        let dir = self.drop_dir(emulator);
        let mut dropped: Vec<PathBuf> = sys::list(&dir)
            .into_iter()
            .filter(|n| !n.starts_with('.'))
            .filter(|n| emulator.name != "lichii" || n != "nx2_switches.txt")
            .map(|n| dir.join(n))
            .filter(|p| p.is_file())
            .collect();
        if dropped.len() > 1 {
            let (dir, n) = (dir.display(), dropped.len());
            if warn {
                eprintln!("steamling: {dir} holds {n} files, expected exactly one; using the packaged build");
            }
        } else if let Some(own) = dropped.pop() {
            // Browser downloads arrive without the x bit; the file is the user's own.
            if let (false, Ok(m)) = (executable(&own), fs::metadata(&own)) {
                let _ = fs::set_permissions(&own, fs::Permissions::from_mode(m.permissions().mode() | 0o100));
            }
            return Some(own);
        }
        let packaged = emulator.packaged.map(|p| self.opt.join(&p[1..])).filter(|p| executable(p));
        packaged.or_else(|| emulator.on_path.iter().find_map(|n| self.on_path(n)))
    }

    /// Whatever an emulator prints is where it says why a game didn't start, and ES-DE and Steam
    /// both throw it away. Each launch goes to ~/.local/state/steamling/emulators/<name>.log, and
    /// the launch before it is kept as <name>.log.old. It starts with the locale, display and driver
    /// settings, since those differ between ES-DE, a Steam shortcut and the desktop.
    fn open_log(
        &self,
        name: &str,
        exe: &Path,
        args: &[OsString],
        environment: &[(OsString, OsString)],
    ) -> std::io::Result<File> {
        const WORTH_KNOWING: [&str; 14] = [
            "EDEN_NX2_FLUSH_DRAWS=",
            "EDEN_NX2_IDLE_SPIN_US=",
            "LANG",
            "LC_",
            "DISPLAY=",
            "WAYLAND_DISPLAY=",
            "GAMESCOPE_WAYLAND_DISPLAY=",
            "ENABLE_GAMESCOPE_WSI=",
            "VK_",
            "MESA_",
            "TU_",
            "QT_",
            "SDL_",
            "MALLOC_ARENA_MAX=",
        ];
        let dir = self.state.join("steamling/emulators");
        fs::create_dir_all(&dir)?;
        let log = dir.join(format!("{name}.log"));
        if log.is_file() {
            let _ = fs::rename(&log, dir.join(format!("{name}.log.old")));
        }
        let mut text = format!("{}: {}", sys::local_time(sys::unix_now() as i64), exe.display());
        for a in args {
            text += &format!(" {}", a.to_string_lossy());
        }
        text += "\n";
        let mut env: Vec<String> = environment
            .iter()
            .map(|(k, v)| format!("{}={}\n", k.to_string_lossy(), v.to_string_lossy()))
            .filter(|l| WORTH_KNOWING.iter().any(|k| l.starts_with(k)))
            .collect();
        env.sort();
        text += &env.concat();
        text += "---\n";
        fs::write(&log, text)?;
        OpenOptions::new().append(true).open(&log)
    }

    /// The settings RetroArch gets on every start, over its own: it saves its config on exit, and one
    /// fallback to OpenGL would stick. They have to match retroarch.cfg's pacing block and
    /// steamling-roms-init's per-panel formula.
    ///
    /// RetroArch runs with vsync off and three swapchain images, paced by its own clock (Sync to Exact
    /// Content Framerate). Gamescope syncs every frame it shows to the display already, so RetroArch's
    /// own vsync only stacked a second queue on top: on the RP6 that stuttered from NES to GBA, and a
    /// 60 Hz TV on the dock got 30 fps. Without the clock the sound holds the average, but a frame
    /// then only comes when PipeWire takes its next 21 ms block.
    /// Black frame insertion and shader subframes (the user's call) need every vblank, so either one
    /// brings vsync back, with two images and no clock.
    ///
    /// OpenGL cores never take vsync: under gamescope that paces at an uneven 47 fps or so, and
    /// without it the clock holds 60. For those the other two go off too, since they flicker or
    /// halve the speed with no vblank to hang on. glcore, not gl, which loads only GLSL presets, and
    /// ours are slang.
    fn pacing(&self, core: Option<&OsStr>, refresh: u32) -> String {
        let cfg = fs::read(self.home.join(".config/retroarch/retroarch.cfg")).unwrap_or_default();
        let cfg = String::from_utf8_lossy(&cfg);
        let number = |key: &str| -> Option<u32> {
            let line =
                cfg.lines().filter_map(|l| l.strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"')).next_back();
            line?.parse().ok()
        };
        let every_vblank =
            number("video_black_frame_insertion").unwrap_or(0) > 0 || number("video_shader_subframes").unwrap_or(1) > 1;
        let gl = core.is_some_and(|c| self.needs_gl(c));
        let vsync = every_vblank && !gl;
        let interval = if every_vblank { 1 } else { (refresh / 60).max(1) };
        let mut text = format!(
            "video_driver = \"{}\"\nvideo_vsync = \"{vsync}\"\nvrr_runloop_enable = \"{}\"\n\
             video_refresh_rate = \"{refresh}.000000\"\nvideo_swap_interval = \"{interval}\"\n\
             video_max_swapchain_images = \"{}\"\n",
            if gl { "glcore" } else { "vulkan" },
            !vsync,
            if vsync { 2 } else { 3 },
        );
        if gl {
            text += "video_black_frame_insertion = \"0\"\nvideo_shader_subframes = \"1\"\n";
        }
        text
    }

    /// Whether a core only draws with OpenGL, by its info file and, for the N64's, its own options.
    fn needs_gl(&self, core: &OsStr) -> bool {
        let name = Path::new(core).file_name().unwrap_or_default().to_string_lossy();
        let name = name.strip_suffix(".so").unwrap_or(&name);
        // The N64 core's info lists OpenGL alone, but that's only GLideN64. ParaLLEl-RDP, which we set
        // it to, draws with Vulkan, so its own options decide.
        if name == "mupen64plus_next_libretro" {
            let opt = self.home.join(".config/retroarch/config/Mupen64Plus-Next/Mupen64Plus-Next.opt");
            let opt = fs::read(opt).unwrap_or_default();
            let opt = String::from_utf8_lossy(&opt);
            if let Some(plugin) = opt.lines().find_map(|l| l.strip_prefix("mupen64plus-rdp-plugin = ")) {
                return plugin == "\"gliden64\"";
            }
        }
        let info = fs::read(self.core_info.join(format!("{name}.info"))).unwrap_or_default();
        let info = String::from_utf8_lossy(&info);
        let mut wants = info.lines().filter(|l| l.starts_with("required_hw_api")).peekable();
        wants.peek().is_some() && !wants.any(|l| l.contains("Vulkan"))
    }

    /// SwanStation with its renderer on "OpenGL" switches the whole session to OpenGL, so that one
    /// value goes back to Vulkan. "Auto" follows Vulkan and "Software" is somebody's choice.
    fn heal_swanstation(&self) {
        let opt = self.home.join(".config/retroarch/config/SwanStation/SwanStation.opt");
        let Ok(text) = fs::read_to_string(&opt) else { return };
        let healed: String = text
            .split_inclusive('\n')
            .map(|l| match l.trim_end_matches('\n') {
                "swanstation_GPU_Renderer = \"OpenGL\"" => l.replace("OpenGL", "Vulkan"),
                _ => l.to_string(),
            })
            .collect();
        if healed != text {
            let tmp = opt.with_extension(format!("opt.{}", std::process::id()));
            let done =
                fs::copy(&opt, &tmp).and_then(|_| fs::write(&tmp, &healed)).and_then(|()| fs::rename(&tmp, &opt));
            if done.is_err() {
                let _ = fs::remove_file(&tmp);
            }
        }
    }

    fn retroarch(&self, args: &[OsString]) -> i32 {
        let core = args.windows(2).filter(|w| w[0] == "-L").map(|w| w[1].as_os_str()).next_back();
        if core.is_some_and(|c| Path::new(c).file_name() == Some(OsStr::new("swanstation_libretro.so"))) {
            self.heal_swanstation();
        }
        let board = Board::read();
        let refresh = board.get("STEAMLING_PANEL_REFRESH").and_then(|r| r.parse().ok()).unwrap_or(120);
        let pacing = self.runtime.join("steamling-retroarch-pacing.cfg");
        if let Err(e) = fs::write(&pacing, self.pacing(core, refresh)) {
            eprintln!("steamling: {}: {e}", pacing.display());
        }
        let mut command = Command::new("retroarch");
        command.args(["-f", "--appendconfig"]).arg(&pacing).args(args);
        command.env_clear().envs(child_env("retroarch"));
        become_it(command, &board, Ask::Signal(libc::SIGTERM))
    }

    fn emulator(&self, emulator: &Emulator, args: &[OsString]) -> i32 {
        let Some(exe) = self.find(emulator) else {
            let (name, dir) = (emulator.name, self.drop_dir(emulator));
            eprintln!(
                "steamling: {name} is not installed. Drop its AppImage into {}/ (see ~/Emulation/README.txt).",
                dir.display()
            );
            return 1;
        };
        let board = Board::read();
        let mut env = child_env(emulator.name);
        let args = if emulator.name == "lichii" && args.first().is_some_and(|s| s == "--steamling-switch2") {
            if board.get("STEAMLING_DEVICE") == Some("rp6") {
                let config = std::env::var_os("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .unwrap_or_else(|| self.home.join(".config"));
                switch2_env(&mut env, &exe, &config);
            }
            &args[1..]
        } else {
            args
        };
        let mut args: Vec<OsString> = match emulator.name {
            "rpcs3" => args.iter().map(ps3_game).collect(),
            _ => args.to_vec(),
        };
        if let Ok(log) = self.open_log(emulator.name, &exe, &args, &env) {
            // SAFETY: dup2 onto stdout and stderr of a file that stays open past both.
            unsafe {
                libc::dup2(log.as_raw_fd(), 1);
                libc::dup2(log.as_raw_fd(), 2);
            }
        }
        if matches!(emulator.name, "eden" | "lichii" | "ryujinx") {
            romsinit::before_start(emulator.name);
        }
        // The pad differs between sessions. These load SDL to ask, so they get a process of their own.
        let limit = Duration::from_secs(5);
        let pad = match emulator.name {
            "cemu" => sys::apart(limit, || cemuprofile::run() == 0),
            "dolphin" | "eden" | "lichii" | "ryujinx" => sys::apart(limit, emupads::before_start),
            _ => Ok(()),
        };
        if let Err(why) = pad {
            eprintln!("steamling: {}'s controller settings {why}", emulator.name);
        }
        if emulator.name == "rpcs3" {
            for arg in args.iter_mut().filter(|a| squash::is_squash(Path::new(a))) {
                match squash::mount(Path::new(arg), &self.runtime, child_env("rpcs3")) {
                    Ok(dir) => *arg = squash::ps3_game(&dir).into(),
                    Err(why) => {
                        eprintln!("steamling: {}: {why}", Path::new(arg).display());
                        return 1;
                    }
                }
            }
        }
        let mut command = Command::new(exe);
        command.args(args).env_clear().envs(env);
        // Eden (and Lichii, made from it) takes SIGTERM as a click on its window's X, which stops the
        // game and writes its settings; its SIGINT handler calls _exit() on the spot. It asks before
        // it closes unless the seed's confirmStop says not to.
        let ask = match emulator.name {
            "armsx2" | "dolphin" | "eden" | "lichii" | "ppsspp" | "xemu" => Ask::Signal(libc::SIGTERM),
            _ => Ask::Window,
        };
        become_it(command, &board, ask)
    }
}

/// The environment an emulator starts with. Steam gives every shortcut its own library path (its
/// bundled libraries, an SDL3 among them, ahead of the system's) and its overlay in LD_PRELOAD, and
/// ES-DE hands both on; the emulators are built against the system's libraries and gain nothing from
/// the overlay's hooks. The arm64 client also asks for the Steam Frame's Vulkan layers in everything
/// it starts, and points Turnip at a file of debug flags: features for the Frame's displays that
/// every Vulkan call would pass through. Any other layer asked for stays.
fn child_env(name: &str) -> Vec<(OsString, OsString)> {
    let mut env = clean_env(std::env::vars_os().collect(), |name| {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path).any(|d| executable(&d.join(name)))
    });
    switch_env(name, &mut env);
    env
}

fn switch_env(name: &str, env: &mut Vec<(OsString, OsString)>) {
    // The SDL pad bound in both Qt configs is Steam's virtual controller in game mode.
    let pad = "SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD";
    if matches!(name, "eden" | "lichii") && !env.iter().any(|(k, _)| k == pad) {
        env.push((pad.into(), "1".into()));
    }
    // Keep glibc from holding on to a separate heap for every short-lived shader worker.
    if name == "lichii"
        && !env.iter().any(|(k, v)| {
            k == "MALLOC_ARENA_MAX"
                || (k == "GLIBC_TUNABLES"
                    && v.to_string_lossy().split(':').any(|s| s.starts_with("glibc.malloc.arena_max=")))
        })
    {
        env.push(("MALLOC_ARENA_MAX".into(), "4".into()));
    }
}

// Lichii takes the environment over both switches files. Leave a setting it will find
// in either file alone, including the one beside an AppImage reached through a link.
fn switch2_env(env: &mut Vec<(OsString, OsString)>, exe: &Path, config: &Path) {
    let app = exe.canonicalize().unwrap_or_else(|_| exe.to_owned());
    let files = [config.join("lichii/nx2_switches.txt"), app.with_file_name("nx2_switches.txt")]
        .map(|p| fs::read_to_string(p).unwrap_or_default());
    // Give Turnip larger batches on the tiled Adreno. Let idle guest cores sleep while
    // the GPU threads and shader workers share the RP6's five fast cores.
    for (key, value) in [("EDEN_NX2_FLUSH_DRAWS", "512"), ("EDEN_NX2_IDLE_SPIN_US", "0")] {
        let in_file = |s: &String| s.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key));
        if !env.iter().any(|(k, _)| k == key) && !files.iter().any(in_file) {
            env.push((key.into(), value.into()));
        }
    }
}

fn clean_env(env: Vec<(OsString, OsString)>, on_path: impl Fn(&str) -> bool) -> Vec<(OsString, OsString)> {
    const STEAMS: [&str; 3] = ["LD_PRELOAD", "LD_LIBRARY_PATH", "TU_DEBUG_FILE"];
    const FRAME_LAYERS: [&[u8]; 3] = [b"VK_LAYER_VALVE_rpo", b"VK_LAYER_VALVE_fdm_injection", b""];
    let mut out: Vec<(OsString, OsString)> = Vec::with_capacity(env.len() + 1);
    for (key, value) in env {
        if STEAMS.iter().any(|s| key == *s) {
            continue;
        }
        if key == "VK_INSTANCE_LAYERS" && !value.is_empty() {
            let keep: Vec<&[u8]> =
                value.as_bytes().split(|&b| b == b':').filter(|l| !FRAME_LAYERS.contains(l)).collect();
            if !keep.is_empty() {
                out.push((key, OsStr::from_bytes(&keep.join(&b':')).to_os_string()));
            }
            continue;
        }
        out.push((key, value));
    }
    // An AppImage mounts itself with fusermount, and looks for it on PATH. Where the PATH Steam hands
    // out has neither one, point it at the system's.
    let system = "/usr/bin/fusermount";
    if !on_path("fusermount3") && !on_path("fusermount") && executable(Path::new(system)) {
        out.retain(|(k, _)| k != "FUSERMOUNT_PROG");
        out.push(("FUSERMOUNT_PROG".into(), system.into()));
    }
    out
}

/// Moves onto the game cores and becomes the command; returns only if that failed. Heavy emulators
/// need the cores: scx_lavd parks the critical thread on a little one otherwise, and the sound
/// crackles. Unlike the pin for Steam's games, a board without the key gets the guess.
fn become_it(mut command: Command, board: &Board, ask: Ask) -> i32 {
    quitcombo::watch(ask);
    board::pin(&board.big_cores());
    let e = sys::exec(&mut command);
    eprintln!("steamling: can't start {}: {e}", command.get_program().to_string_lossy());
    if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

/// steamling-play <system> <rom>
pub fn play(args: &[OsString]) -> i32 {
    let (system, rom) = match args {
        [s, r, ..] if !s.is_empty() && !r.is_empty() => (s.to_string_lossy(), r),
        _ => {
            eprintln!("usage: steamling-play <system> <rom-path>");
            return 2;
        }
    };
    let path = Path::new(rom);
    if !path.exists() {
        eprintln!("steamling-play: ROM not found: {}", path.display());
        return 1;
    }
    let launch = Launch::new();
    let label = || gamelist_label(&launch.home.join(format!("ES-DE/gamelists/{system}/gamelist.xml")));
    match player(&system, label) {
        None => {
            eprintln!("steamling-play: unknown system '{system}'");
            2
        }
        Some(Player::Core(name)) => {
            let core = format!("{CORES}/{name}_libretro.so");
            if !Path::new(&core).is_file() {
                eprintln!("steamling-play: core missing: {core} (steamling-emulation-full not installed?)");
                return 1;
            }
            launch.retroarch(&["-L".into(), core.into(), rom.clone()])
        }
        Some(Player::Alone(name, before)) => {
            // Vita3K starts a title by its id, which is the game file's name (ES-DE's %BASENAME%).
            let game = if name == "vita3k" { path.file_stem().unwrap_or(rom).to_os_string() } else { rom.clone() };
            let args: Vec<OsString> = before.iter().map(OsString::from).chain([game]).collect();
            match EMULATORS.iter().find(|e| e.name == name) {
                Some(e) => launch.emulator(e, &args),
                None => 2,
            }
        }
    }
}

fn frontend(args: &[OsString], gamescope: bool) -> Command {
    let mut command = Command::new("/opt/steamling/es-de/app/usr/bin/es-de");
    // In desktop mode ES-DE can wake without keyboard focus. SDL2 drops the pad then.
    if !gamescope {
        command.env("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    }
    command.args(args);
    command
}

/// ES-DE and es-<emulator>, or None when the command isn't one of ours.
pub fn wrapper(name: &str, args: &[OsString]) -> Option<i32> {
    if name == "es-de" {
        // Pick up cards inserted since login if the emulation layer is installed.
        if executable(Path::new("/usr/bin/steamling-roms-sync")) {
            romsync::run(&[]);
        }
        let gamescope = std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some_and(|s| !s.is_empty());
        let error = sys::exec(&mut frontend(args, gamescope));
        eprintln!("steamling: can't start ES-DE: {error}");
        return Some(if error.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 });
    }
    if name == "es-retroarch" {
        return Some(Launch::new().retroarch(args));
    }
    EMULATORS.iter().find(|e| e.wrapper == name).map(|e| Launch::new().emulator(e, args))
}

/// Every emulator there is, and where this handheld has it.
pub fn found() -> Vec<(&'static str, Option<PathBuf>)> {
    let launch = Launch::new();
    EMULATORS.iter().map(|e| (e.name, launch.look_for(e, false))).collect()
}

/// Whether there's a program by this name.
pub fn command(name: &str) -> bool {
    Launch::new().on_path(name).is_some()
}

/// Every emulator we know, one a line, with where it is after a tab, or nothing there.
pub fn list() -> i32 {
    let mut out = Vec::new();
    for (name, path) in found() {
        out.extend_from_slice(name.as_bytes());
        out.push(b'\t');
        out.extend_from_slice(path.unwrap_or_default().as_os_str().as_bytes());
        out.push(b'\n');
    }
    i32::from(std::io::stdout().write_all(&out).is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("steamling-emu-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn write(&self, rel: &str, text: &str, mode: u32) -> PathBuf {
            let p = self.0.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(mode)).unwrap();
            p
        }
        fn launch(&self) -> Launch {
            Launch {
                home: self.0.join("home"),
                state: self.0.join("state"),
                runtime: self.0.join("run"),
                path: self.0.join("bin").into(),
                core_info: self.0.join("info"),
                opt: self.0.join("root"),
            }
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn named(name: &str) -> &'static Emulator {
        EMULATORS.iter().find(|e| e.name == name).unwrap()
    }

    #[test]
    fn every_standalone_player_is_an_emulator_we_know() {
        let systems = "psp gc wii ps2 ps3 xbox n3ds 3ds switch switch2 psvita wiiu";
        for system in systems.split(' ') {
            match player(system, String::new) {
                Some(Player::Alone(name, _)) => assert!(EMULATORS.iter().any(|e| e.name == name), "{name}"),
                other => panic!("{system}: {other:?}"),
            }
        }
        assert_eq!(player("nosuch", String::new), None);
    }

    #[test]
    fn a_ps3_file_names_an_installed_game() {
        let d = Dir::new("ps3");
        let of = |p: &Path| ps3_game(&p.as_os_str().to_os_string()).to_string_lossy().into_owned();
        assert_eq!(of(&d.write("Braid.ps3", "NPUB30133\r\n", 0o644)), "%RPCS3_GAMEID%:NPUB30133");
        let other = d.write("odd.PS3", "not a serial", 0o644);
        assert_eq!(of(&other), other.to_string_lossy());
        let (iso, folder) = (d.write("Game.iso", "BLUS30001", 0o644), d.write("Game.ps3/PS3_GAME/x", "", 0o644));
        let folder = folder.ancestors().nth(2).unwrap();
        assert_eq!((of(&iso), of(folder)), (iso.to_string_lossy().into_owned(), folder.to_string_lossy().into_owned()));
        let made =
            "[Desktop Entry]\nName=Braid\nExec=\"/opt/RPCS3.AppImage\" --no-gui \"%%RPCS3_GAMEID%%:NPUB30133\"\n";
        assert_eq!(of(&d.write("Braid.desktop", made, 0o644)), "%RPCS3_GAMEID%:NPUB30133");
        let strange = d.write("Other.desktop", "[Desktop Entry]\nExec=foot\n", 0o644);
        assert_eq!(of(&strange), strange.to_string_lossy());
        assert_eq!(ps3_game(&"--no-gui".into()), "--no-gui");
    }

    #[test]
    fn es_de_keeps_its_arguments_and_only_desktop_needs_the_pad_hint() {
        let args = [OsString::from("--home"), OsString::from("/games/My ES-DE")];
        let desktop = frontend(&args, false);
        assert_eq!(desktop.get_args().collect::<Vec<_>>(), args);
        assert_eq!(
            desktop.get_envs().next(),
            Some((OsStr::new("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS"), Some(OsStr::new("1"))))
        );
        assert_eq!(frontend(&args, true).get_envs().count(), 0);
    }

    #[test]
    fn the_alternative_emulator_picked_in_es_de_counts() {
        let d = Dir::new("label");
        let list = "<?xml version=\"1.0\"?>\n<alternativeEmulator>\n  <label>MAME 2003-Plus</label>\n\
                    </alternativeEmulator>\n<game><label>other</label></game>\n";
        let p = d.write("gamelist.xml", list, 0o644);
        assert_eq!(gamelist_label(&p), "MAME 2003-Plus");
        assert_eq!(gamelist_label(Path::new("/nonexistent")), "");
        assert_eq!(player("arcade", || gamelist_label(&p)), Some(Player::Core("mame2003_plus")));
        assert_eq!(player("arcade", String::new), Some(Player::Core("fbneo")));
        assert_eq!(player("switch", || "Ryujinx (Standalone)".into()), Some(Player::Alone("ryujinx", &[])));
        let lichii = player("switch", || "Lichii (Standalone)".into());
        assert_eq!(lichii, Some(Player::Alone("lichii", &["-f", "-g"])));
        assert_eq!(player("switch2", String::new), Some(Player::Alone("lichii", &["--steamling-switch2", "-f", "-g"])));
        assert_eq!(player("nes", || panic!("read for nothing")), Some(Player::Core("fceumm")));
    }

    #[test]
    fn which_build_of_an_emulator_runs() {
        let d = Dir::new("find");
        let l = d.launch();
        assert_eq!(l.find(named("xemu")), None);
        let on_path = d.write("bin/xemu", "", 0o755);
        assert_eq!(l.find(named("xemu")), Some(on_path));
        let packaged = d.write("root/opt/steamling/emulators/xemu/xemu.AppImage", "", 0o755);
        assert_eq!(l.find(named("xemu")), Some(packaged.clone()));
        // A download has no x bit yet, and gets it.
        let own = d.write("home/Emulation/emulators/xemu/My build.AppImage", "", 0o644);
        d.write("home/Emulation/emulators/xemu/.directory", "", 0o644);
        assert_eq!(l.find(named("xemu")), Some(own.clone()));
        assert_eq!(fs::metadata(&own).unwrap().permissions().mode() & 0o777, 0o744);
        // Two, and there's no telling which: back to the packaged one.
        d.write("home/Emulation/emulators/xemu/another", "", 0o755);
        assert_eq!(l.find(named("xemu")), Some(packaged));
    }

    #[test]
    fn steams_settings_stay_out_of_emulators() {
        let env = |pairs: &[(&str, &str)]| -> Vec<(OsString, OsString)> {
            pairs.iter().map(|(k, v)| (k.into(), v.into())).collect()
        };
        let got = clean_env(
            env(&[
                ("HOME", "/h"),
                ("LD_PRELOAD", "overlay.so"),
                ("LD_LIBRARY_PATH", "/steam"),
                ("TU_DEBUG_FILE", "/x"),
                ("VK_INSTANCE_LAYERS", "VK_LAYER_VALVE_rpo:VK_LAYER_mine:VK_LAYER_VALVE_fdm_injection"),
            ]),
            |_| true,
        );
        assert_eq!(got, env(&[("HOME", "/h"), ("VK_INSTANCE_LAYERS", "VK_LAYER_mine")]));
        assert_eq!(clean_env(env(&[("VK_INSTANCE_LAYERS", "VK_LAYER_VALVE_rpo")]), |_| true), env(&[]));
    }

    #[test]
    fn switch2_uses_the_handheld_defaults_only_for_unset_switches() {
        let d = Dir::new("nx2");
        let l = d.launch();
        let config = l.home.join(".config");
        let app = d.write("home/Emulation/emulators/lichii/Lichii.AppImage", "", 0o755);
        let draws = "EDEN_NX2_FLUSH_DRAWS";
        let idle = "EDEN_NX2_IDLE_SPIN_US";
        let mut env = vec![];
        switch2_env(&mut env, &app, &config);
        assert_eq!(env, [(draws.into(), "512".into()), (idle.into(), "0".into())]);

        d.write("home/Emulation/emulators/lichii/nx2_switches.txt", "  EDEN_NX2_FLUSH_DRAWS = 256\n", 0o644);
        assert_eq!(l.find(named("lichii")).as_ref(), Some(&app));
        d.write("home/.config/lichii/nx2_switches.txt", "#EDEN_NX2_IDLE_SPIN_US=50\n", 0o644);
        env.clear();
        switch2_env(&mut env, &app, &config);
        assert_eq!(env, [(idle.into(), "0".into())]);
        env[0].1 = "75".into();
        switch2_env(&mut env, &app, &config);
        assert_eq!(env, [(idle.into(), "75".into())]);
        d.write("home/.config/lichii/nx2_switches.txt", "EDEN_NX2_IDLE_SPIN_US=100\r\n", 0o644);
        env.clear();
        switch2_env(&mut env, &app, &config);
        assert!(env.is_empty());
    }

    #[test]
    fn switch_builds_get_the_pad_and_lichii_shares_heaps_unless_asked_otherwise() {
        let pad = "SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD";
        let mut env = Vec::new();
        switch_env("dolphin", &mut env);
        assert!(env.is_empty());
        switch_env("eden", &mut env);
        assert_eq!(env, [(pad.into(), "1".into())]);
        switch_env("lichii", &mut env);
        assert_eq!(env[1], ("MALLOC_ARENA_MAX".into(), "4".into()));
        for (key, value) in [("MALLOC_ARENA_MAX", "2"), ("GLIBC_TUNABLES", "a=b:glibc.malloc.arena_max=6")] {
            let mut env = vec![(pad.into(), "0".into()), (key.into(), value.into())];
            let original = env.clone();
            switch_env("lichii", &mut env);
            assert_eq!(env, original);
        }
    }

    #[test]
    fn retroarchs_pacing() {
        let d = Dir::new("pacing");
        let l = d.launch();
        d.write("info/melonds_libretro.info", "required_hw_api = \"OpenGL Core >= 3.1\"\n", 0o644);
        d.write("info/flycast_libretro.info", "required_hw_api = \"OpenGL >= 3.0 | Vulkan >= 1.1\"\n", 0o644);
        let core = |name: &str| OsString::from(format!("/usr/lib/libretro/{name}_libretro.so"));
        let of = |name: &str, refresh| l.pacing(Some(&core(name)), refresh);
        let plain = "video_driver = \"vulkan\"\nvideo_vsync = \"false\"\nvrr_runloop_enable = \"true\"\n\
                     video_refresh_rate = \"120.000000\"\nvideo_swap_interval = \"2\"\n\
                     video_max_swapchain_images = \"3\"\n";
        assert_eq!(of("flycast", 120), plain);
        assert_eq!(l.pacing(None, 120), plain);
        assert!(of("flycast", 30).contains("video_swap_interval = \"1\""));
        assert!(of("melonds", 120).starts_with("video_driver = \"glcore\"\nvideo_vsync = \"false\""));
        // The N64 goes by its options, and by the core's info only without them.
        d.write("info/mupen64plus_next_libretro.info", "required_hw_api = \"OpenGL Core >= 3.3\"\n", 0o644);
        assert!(of("mupen64plus_next", 120).contains("\"glcore\""));
        for (plugin, driver) in [("parallel", "\"vulkan\""), ("gliden64", "\"glcore\""), ("angrylion", "\"vulkan\"")] {
            let opt = "home/.config/retroarch/config/Mupen64Plus-Next/Mupen64Plus-Next.opt";
            d.write(opt, &format!("mupen64plus-rdp-plugin = \"{plugin}\"\n"), 0o644);
            assert!(of("mupen64plus_next", 120).contains(driver), "{plugin}");
        }
        // Black frame insertion brings vsync back for the clock, except for a core that needs OpenGL.
        d.write("home/.config/retroarch/retroarch.cfg", "video_black_frame_insertion = \"1\"\n", 0o644);
        let bfi = of("flycast", 120);
        assert!(bfi.contains("video_vsync = \"true\"\nvrr_runloop_enable = \"false\""), "{bfi}");
        assert!(bfi.contains("images = \"2\""), "{bfi}");
        let gl = of("melonds", 120);
        assert!(gl.contains("vsync = \"false\"\nvrr_runloop_enable = \"true\""), "{gl}");
        assert!(gl.contains("frame_insertion = \"0\""), "{gl}");
    }

    #[test]
    fn swanstation_comes_off_opengl_and_nothing_else() {
        let d = Dir::new("swan");
        let l = d.launch();
        let rel = "home/.config/retroarch/config/SwanStation/SwanStation.opt";
        let opt = d.write(rel, "a = \"OpenGL\"\nswanstation_GPU_Renderer = \"OpenGL\"\n", 0o600);
        l.heal_swanstation();
        assert_eq!(fs::read_to_string(&opt).unwrap(), "a = \"OpenGL\"\nswanstation_GPU_Renderer = \"Vulkan\"\n");
        assert_eq!(fs::metadata(&opt).unwrap().permissions().mode() & 0o777, 0o600);
        d.write(rel, "swanstation_GPU_Renderer = \"Software\"\n", 0o600);
        l.heal_swanstation();
        assert_eq!(fs::read_to_string(&opt).unwrap(), "swanstation_GPU_Renderer = \"Software\"\n");
        assert_eq!(sys::list(opt.parent().unwrap()), ["SwanStation.opt"]);
    }

    #[test]
    fn a_log_for_each_launch_and_the_one_before() {
        let d = Dir::new("log");
        let l = d.launch();
        for rom in ["one.iso", "two.iso"] {
            let mut f = l.open_log("xemu", Path::new("/opt/xemu"), &["-dvd_path".into(), rom.into()], &[]).unwrap();
            writeln!(f, "it said {rom}").unwrap();
        }
        let read = |n: &str| fs::read_to_string(d.0.join("state/steamling/emulators").join(n)).unwrap();
        let (new, old) = (read("xemu.log"), read("xemu.log.old"));
        assert!(new.lines().next().unwrap().ends_with(": /opt/xemu -dvd_path two.iso"), "{new}");
        assert!(new.ends_with("---\nit said two.iso\n") && old.ends_with("it said one.iso\n"));
    }
}
