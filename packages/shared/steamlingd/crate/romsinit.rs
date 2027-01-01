// steamling-roms-init - gets the emulators ready at each login, as the deck user: the folders in
// ~/Emulation, and each emulator's settings from the files the package ships. steamling-seed-merge
// does the merging, so what the user changed stays. No step may fail a login.
//   steamling-roms-init                      at login (its user unit)
//   steamling-roms-init --list               the emulators there are: name, tab, label
//   steamling-roms-init --reset <name>|all   back to the shipped settings, with the old ones kept
//
// A login is also when Steam starts, so this stays out of its way: everything runs in this one
// program. Each merge still gets a process of its own, so a file that trips it up costs only that file.
use crate::board::Board;
use crate::{emulaunch, romsync, seedmerge, steamsync, sys, xml};
use std::fs;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// In the order they're set up in, with what --list calls them.
const LABELS: [(&str, &str); 13] = [
    ("esde", "ES-DE frontend"),
    ("retroarch", "RetroArch"),
    ("armsx2", "ARMSX2 (PS2)"),
    ("eden", "Eden (Switch)"),
    ("lichii", "Lichii (Switch 1/2)"),
    ("ryujinx", "Ryujinx (Switch)"),
    ("dolphin", "Dolphin (GameCube/Wii)"),
    ("cemu", "Cemu (Wii U)"),
    ("ppsspp", "PPSSPP (PSP)"),
    ("azahar", "Azahar (3DS)"),
    ("rpcs3", "RPCS3 (PS3)"),
    ("vita3k", "Vita3K (PS Vita)"),
    ("xemu", "xemu (Xbox)"),
];
/// Dolphin's files: ours, and how the policy that goes with it is called.
const DOLPHIN: [(&str, Option<&str>); 5] = [
    ("Dolphin.ini", None),
    ("GFX.ini", Some("dolphin-GFX")),
    ("GCPadNew.ini", Some("dolphin-GCPadNew")),
    ("WiimoteNew.ini", Some("dolphin-buttons")),
    ("Hotkeys.ini", Some("dolphin-buttons")),
];
/// Far longer than any part takes.
const PART_LIMIT: Duration = Duration::from_secs(60);

fn say(what: std::fmt::Arguments) {
    eprintln!("steamling-roms-init: {what}");
}

/// Reports a step that failed, which doesn't stop the rest.
fn attempt<T>(what: &str, done: io::Result<T>) -> Option<T> {
    done.map_err(|e| say(format_args!("{what}: {e}"))).ok()
}

/// The text with every line that starts with `start` replaced.
fn set_line(text: &str, start: &str, line: &str) -> String {
    let set = |l: &str| if l.starts_with(start) { line.to_string() } else { l.to_string() };
    text.split('\n').map(set).collect::<Vec<_>>().join("\n")
}

/// The device a section of a Dolphin pad file is bound to: "evdev/0/..." for a controller.
fn pad_device<'a>(ini: &'a str, section: &str) -> Option<&'a str> {
    let inside = ini.lines().skip_while(|l| l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) != Some(section));
    let device = |l: &'a str| l.strip_prefix("Device")?.trim_start_matches(' ').strip_prefix('=');
    inside.skip(1).take_while(|l| !l.starts_with('[')).find_map(device).map(|d| d.trim_start_matches(' '))
}

fn running(name: &str) -> bool {
    sys::list("/proc").iter().filter(|p| p.bytes().all(|b| b.is_ascii_digit())).any(|p| {
        fs::read_to_string(Path::new("/proc").join(p).join("comm")).is_ok_and(|c| c.trim_end_matches('\n') == name)
    })
}

struct Init {
    home: PathBuf,
    switch_config: PathBuf,
    state: PathBuf,
    /// The files the package ships, and the ones the package before it did.
    share: PathBuf,
    prev: PathBuf,
    cards: PathBuf,
    /// In front of the paths of other packages, for the tests.
    root: PathBuf,
    refresh: u32,
    /// The screen's height as it's held.
    lines: u32,
    hdr_nits: Option<String>,
    nintendo: bool,
    /// Where each emulator is, if it's there.
    emulators: Vec<(&'static str, Option<PathBuf>)>,
    /// Where ES-DE keeps the games.
    roms: PathBuf,
    /// The shipped files with this handheld's values filled in.
    work: PathBuf,
    now: String,
}

impl Drop for Init {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.work);
    }
}

impl Init {
    fn new() -> io::Result<Init> {
        let dir = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = dir("HOME").unwrap_or_else(|| crate::py::passwd_home().into());
        let work = dir("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
        let work = work.join(format!("steamling-seed.{}", std::process::id()));
        // a folder left by a crash, with the same number by chance
        let _ = fs::remove_dir_all(&work);
        fs::DirBuilder::new().mode(0o700).create(&work)?;
        let board = Board::read();
        let mut init = Init {
            switch_config: crate::emupads::switch_config(&home),
            state: dir("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state")),
            share: "/usr/share/steamling-emulation".into(),
            prev: "/var/lib/steamling/seed-prev".into(),
            cards: romsync::cards(),
            root: "/".into(),
            refresh: 0,
            lines: 0,
            hdr_nits: None,
            nintendo: false,
            emulators: Vec::new(),
            roms: PathBuf::new(),
            work,
            now: sys::local_time(sys::unix_now() as i64).replace(['-', ':'], "").replace(' ', "-"),
            home,
        };
        init.read_board(&board);
        Ok(init)
    }

    /// The settings are written for a 120 Hz screen of 1080 lines, and changed to fit from there.
    fn read_board(&mut self, board: &Board) {
        let number = |key: &str, usual: u32| board.get(key).and_then(|v| v.parse().ok()).unwrap_or(usual);
        self.refresh = number("STEAMLING_PANEL_REFRESH", 120);
        // device.conf has the panel as it's built in, which may be on its side.
        self.lines = match board.get("STEAMLING_PANEL_ORIENT").unwrap_or("left") {
            "left" | "right" => number("STEAMLING_PANEL_W", 1080),
            _ => number("STEAMLING_PANEL_H", 1920),
        };
        let nits = board.get("STEAMLING_PANEL_HDR_NITS").unwrap_or("0");
        self.hdr_nits = (nits != "0" && nits.bytes().all(|b| b.is_ascii_digit())).then(|| nits.to_string());
        self.nintendo = board.get("STEAMLING_PAD_LETTERS") == Some("nintendo");
    }

    fn emulation(&self) -> PathBuf {
        self.home.join("Emulation")
    }

    /// The games of the handheld and any card together, as links (steamling-roms-sync).
    fn library(&self) -> PathBuf {
        self.emulation().join("Library")
    }

    fn esde_settings(&self) -> PathBuf {
        self.home.join("ES-DE/settings/es_settings.xml")
    }

    /// ES-DE's ROMDirectory setting is the one place that says where the games are. Without the
    /// setting it's ES-DE's own ~/ROMs, and without the file it's ours, which the seed below sets.
    fn find_roms(&mut self, esde_runs: bool) {
        let file = self.esde_settings();
        // only for reading: a name that isn't UTF-8 can't be the one that's moved below
        let text = fs::read(&file).ok().map(|t| String::from_utf8_lossy(&t).into_owned());
        let mut set = steamsync::rom_setting(text.as_deref().unwrap_or(""), &self.home.to_string_lossy());
        // ~/Emulation/ROMs was the default before the handheld and the card were combined. Those games
        // still show in Library. A folder the user picked is left alone. ES-DE writes its settings when
        // it closes, so this waits for a login where it isn't running.
        if Path::new(&set) == self.emulation().join("ROMs") && !esde_runs {
            let library = self.library().display().to_string();
            if attempt("can't move ES-DE to the shared games list", self.set_rom_directory(&file, &library)).is_some() {
                set = library;
            }
        }
        self.roms = match (set.is_empty(), text) {
            (false, _) => set.into(),
            (true, Some(_)) => self.home.join("ROMs"),
            (true, None) => self.library(),
        };
    }

    fn set_rom_directory(&self, file: &Path, to: &str) -> io::Result<()> {
        const START: &str = "<string name=\"ROMDirectory\" value=\"";
        let line = |l: &str| -> Option<String> {
            let (before, rest) = l.split_once(START)?;
            let (_, after) = rest.split_once('"')?;
            let after = after.trim_start_matches(' ').strip_prefix("/>")?;
            Some(format!("{before}{START}{}\" />{after}", xml::escaped(to)))
        };
        let text = fs::read_to_string(file)?;
        let new: Vec<String> = text.split('\n').map(|l| line(l).unwrap_or_else(|| l.into())).collect();
        self.replace(file, new.join("\n").as_bytes())
    }

    /// Puts a whole new file in the place of one, with its permissions.
    fn replace(&self, file: &Path, content: &[u8]) -> io::Result<()> {
        let new = file.with_extension("steamling-new");
        fs::write(&new, content)?;
        if let Ok(old) = fs::metadata(file) {
            fs::set_permissions(&new, fs::Permissions::from_mode(old.permissions().mode() & 0o7777))?;
        }
        fs::rename(&new, file)
    }

    fn there(&self, name: &str) -> bool {
        match name {
            "esde" => emulaunch::command("es-de"),
            "retroarch" => emulaunch::command("retroarch"),
            _ => self.emulators.iter().any(|(n, path)| *n == name && path.is_some()),
        }
    }

    fn present(&self) -> Vec<&'static str> {
        LABELS.iter().map(|(n, _)| *n).filter(|n| self.there(n)).collect()
    }

    fn label(&self, name: &str) -> String {
        let label = LABELS.iter().find(|(n, _)| *n == name).map_or("", |(_, l)| l);
        let own = self.emulation().join("emulators");
        let path = self.emulators.iter().find(|(n, _)| *n == name).and_then(|(_, p)| p.as_ref());
        let own = path.is_some_and(|p| p.starts_with(own));
        format!("{label}{}", if own { " - your own build" } else { "" })
    }

    // ---- the shipped files, filled in

    fn es_settings(&self, ram_mb: u64) -> String {
        let roms = xml::escaped(&self.roms.to_string_lossy());
        let mut out = format!("<?xml version=\"1.0\"?>\n<string name=\"ROMDirectory\" value=\"{roms}\" />\n");
        // Face buttons lettered the Nintendo way (A right, B bottom): ES-DE takes the button labelled A
        // as accept and shows Switch button prompts, so the screen says what's printed on the pad.
        if self.nintendo {
            out += "<string name=\"InputControllerType\" value=\"switchpro\" />\n";
            out += "<bool name=\"InputSwapButtons\" value=\"true\" />\n";
        }
        // ES-DE comes from Steamling's packages, so its own updater could only point people at an
        // AppImage download that would sit beside the installed one, unused.
        out += "<string name=\"ApplicationUpdaterFrequency\" value=\"never\" />\n";
        // The screensaver dims instead of playing game videos (ES-DE's default): after five idle
        // minutes on a handheld, a dimmed OLED saves battery and spares the panel, and nothing starts
        // making sound in a bag.
        out += "<string name=\"ScreensaverType\" value=\"dim\" />\n";
        // ES-DE keeps theme images and game art in video memory up to this cap (512 MiB by default),
        // and drops and reloads them as you scroll past it. The GPU shares the handheld's RAM, so the
        // cap grows with it: 768 MiB from 12 GB, 1 GiB from 16 GB.
        match ram_mb {
            15000.. => out += "<int name=\"MaxVRAM\" value=\"1024\" />\n",
            11000.. => out += "<int name=\"MaxVRAM\" value=\"768\" />\n",
            _ => {}
        }
        out
    }

    /// Fills in the files from `from`, as far as they're there, and puts them in `to`.
    fn render(&self, from: &Path, to: &Path, switch_only: bool) -> io::Result<()> {
        fs::create_dir_all(to)?;
        let copy = |name: &str, as_: &str, change: &dyn Fn(String) -> String| -> io::Result<()> {
            match fs::read_to_string(from.join(name)) {
                Ok(text) => fs::write(to.join(as_), change(text)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
            }
        };
        let filled = |key: &'static str, value: String| move |t: String| t.replace(key, &value);
        let set = |start: &'static str, line: String| move |t: String| set_line(&t, start, &line);
        let same = |t: String| t;

        let (home, roms) = (self.home.display().to_string(), self.roms.display().to_string());
        // FIFO on both panels. Mailbox can replace a frame before the screen shows it.
        copy("eden-qt-config.ini.in", "qt-config.ini", &same)?;
        // Lichii was made from Eden and has its settings, with a few defaults of its own.
        let eden = fs::read_to_string(to.join("qt-config.ini")).unwrap_or_default();
        copy("lichii-qt-config.ini.in", "lichii.ini", &|own| {
            // a section that Eden's has too goes on where that one starts, so that none is there twice
            own.split("\n\n").fold(eden.clone(), |all, section| {
                let (name, lines) = section.trim_end().split_once('\n').unwrap_or((section, ""));
                match all.contains(&format!("{name}\n")) {
                    true => all.replacen(&format!("{name}\n"), &format!("{name}\n{lines}\n"), 1),
                    false => format!("{all}\n{name}\n{lines}\n"),
                }
            })
        })?;
        let json = roms.replace('\\', "\\\\").replace('"', "\\\"");
        copy("ryujinx-Config.json.in", "Config.json", &filled("__ROMS__", json))?;
        if switch_only {
            return Ok(());
        }

        let ram = fs::read_to_string("/proc/meminfo").ok();
        let ram = ram.as_deref().and_then(|m| m.lines().find_map(|l| l.strip_prefix("MemTotal:")));
        let ram: u64 = ram.and_then(|l| l.split_whitespace().next()?.parse().ok()).unwrap_or(0);
        fs::write(to.join("es_settings.xml"), self.es_settings(ram / 1024))?;

        let nits = self.hdr_nits.as_deref();
        copy("retroarch.cfg", "retroarch.cfg", &|t| {
            let t = set_line(&t, "video_refresh_rate = ", &format!("video_refresh_rate = \"{}.000000\"", self.refresh));
            let interval = (self.refresh / 60).max(1);
            let t = set_line(&t, "video_swap_interval = ", &format!("video_swap_interval = \"{interval}\""));
            let t = set_line(&t, "video_hdr_enable = ", &format!("video_hdr_enable = \"{}\"", nits.is_some()));
            let nits = nits.unwrap_or("1000");
            set_line(&t, "video_hdr_max_nits = ", &format!("video_hdr_max_nits = \"{nits}.000000\""))
        })?;
        copy("armsx2-PCSX2.ini.in", "PCSX2.ini", &filled("__HOME__", home.clone()))?;
        copy("xemu.toml.in", "xemu.toml", &filled("__HOME__", home))?;
        // The largest multiple of the top screen's 240 lines that fits the panel (4 on 1080 lines).
        let azahar = format!("resolution_factor={}", (self.lines / 240).max(1));
        copy("azahar-qt-config.ini.in", "azahar-qt-config.ini", &set("resolution_factor=", azahar))?;
        for (name, _) in DOLPHIN {
            copy(&format!("dolphin-{name}.in"), name, &same)?;
        }
        copy("cemu-settings.xml.in", "settings.xml", &filled("__ROMS__", xml::escaped(&roms)))?;
        // The largest multiple of 272 lines, give or take the 8 that 4x is over on 1080.
        let ppsspp = format!("InternalResolution = {}", ((self.lines + 8) / 272).max(1));
        copy("ppsspp.ini.in", "ppsspp.ini", &set("InternalResolution = ", ppsspp))?;
        copy("ppsspp-controls.ini.in", "controls.ini", &same)?;
        copy("rpcs3-gui.ini.in", "rpcs3-gui.ini", &same)?;
        // The most times the Vita's 544 lines fit the panel, give or take the 8 that 2x is over on 1080.
        let vita = format!("resolution-multiplier: {}", ((self.lines + 8) / 544).max(1));
        copy("vita3k-config.yml.in", "vita3k-config.yml", &set("resolution-multiplier: ", vita))?;
        // RetroArch's core options are merged key by key. Earlier packages kept them under
        // retroarch-config/<Core>/, so the previous package's copy is looked for there too.
        let config = from.join("retroarch-config");
        let folders = sys::list(&config).into_iter().map(|core| config.join(core));
        for folder in std::iter::once(from.join("retroarch-opt")).chain(folders) {
            for name in sys::list(&folder).into_iter().filter(|n| n.ends_with(".opt") && !n.starts_with('.')) {
                fs::copy(folder.join(&name), to.join(&name))?;
            }
        }
        Ok(())
    }

    /// Both versions of the shipped files: the ones from before stand in as the baseline where the
    /// user has none of their own.
    fn render_all(&self) -> io::Result<()> {
        self.render_settings(false)
    }

    fn render_settings(&self, switch_only: bool) -> io::Result<()> {
        self.render(&self.share, &self.work.join("new"), switch_only)?;
        if self.prev.is_dir() {
            self.render(&self.prev, &self.work.join("prev"), switch_only)?;
        }
        Ok(())
    }

    fn start_switch(&mut self, name: &str) -> io::Result<()> {
        self.find_roms(true);
        self.render_settings(true)?;
        self.seed(name);
        Ok(())
    }

    // ---- merging

    fn merge(&self, options: &[&str], baseline: &Path, from: &Path, to: &Path) {
        let Some(parent) = to.parent() else { return };
        if fs::create_dir_all(parent).is_err() {
            return;
        }
        let (baseline, exists) = (baseline.to_string_lossy(), baseline.exists());
        let (from, to) = (from.to_string_lossy(), to.to_string_lossy());
        let mut args = options.to_vec();
        if exists {
            args.extend(["--baseline", &*baseline]);
        }
        args.extend([&*from, &*to]);
        self.part(&format!("merging {to}"), || {
            // A launch can overlap login. Lock the directory as the merge replaces the file.
            let Ok(dir) = fs::File::open(parent) else { return false };
            // SAFETY: dir stays open through the merge. The child has the usual time limit.
            if unsafe { libc::flock(dir.as_raw_fd(), libc::LOCK_EX) } != 0 {
                return false;
            }
            seedmerge::run(&args) == 0
        });
    }

    /// Runs one of the parts that work on files the user or an emulator wrote, in a process of its own.
    fn part(&self, name: &str, part: impl FnOnce() -> bool) {
        // not in the tests, which have more than one thread
        if cfg!(test) {
            part();
        } else if let Err(why) = sys::apart(PART_LIMIT, part) {
            say(format_args!("{name} {why}"));
        }
    }

    /// Merges a file setting by setting.
    fn settings(&self, format: &str, name: &str, to: PathBuf, policy: Option<&str>) {
        let policy = policy.map(|p| self.share.join(format!("{p}.policy"))).filter(|p| p.is_file());
        let policy = policy.map(|p| p.to_string_lossy().into_owned());
        let mut options = vec!["--class", "b", "--format", format, "--mode", "merge"];
        if let Some(policy) = &policy {
            options.extend(["--policy", policy]);
        }
        let baseline = self.work.join("prev").join(name);
        self.merge(&options, &baseline, &self.work.join("new").join(name), &to);
    }

    /// Copies a file, or a folder of them, as long as the user hasn't changed it.
    fn whole(&self, from: &Path, to: PathBuf) {
        // one that's in another package has no earlier version here
        let baseline = if from.is_absolute() { PathBuf::from("/nonexistent") } else { self.prev.join(from) };
        self.merge(&["--class", "a"], &baseline, &self.share.join(from), &to);
    }

    fn config(&self, path: &str) -> PathBuf {
        self.home.join(".config").join(path)
    }

    fn baseline_of(&self, file: &Path) -> PathBuf {
        let file = file.strip_prefix(&self.home).unwrap_or(file.strip_prefix("/").unwrap_or(file));
        self.state.join("steamling/seed-baseline").join(file)
    }

    /// Adds the settings for Eden's own handling of controllers, if the Eden that wrote the user's file
    /// has it: that one also wrote down whether it names a controller that joins.
    fn eden_console(&self, theirs: &Path) -> io::Result<()> {
        let theirs = match fs::read(theirs) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            theirs => theirs?,
        };
        if theirs.split(|&b| b == b'\n').any(|l| l.starts_with(b"console_hints=")) {
            let ours = self.work.join("new/qt-config.ini");
            let text = fs::read_to_string(&ours)? + &fs::read_to_string(self.share.join("eden-console.ini.in"))?;
            fs::write(ours, text)?;
        }
        Ok(())
    }

    fn seed(&self, name: &str) {
        match name {
            "esde" => {
                self.settings("esxml", "es_settings.xml", self.esde_settings(), Some("es_settings"));
                for file in ["es_find_rules.xml", "es_systems.xml"] {
                    self.whole(Path::new(file), self.home.join("ES-DE/custom_systems").join(file));
                }
            }
            "retroarch" => self.seed_retroarch(),
            "armsx2" => {
                // The old folder has to move first, or an upgraded handheld gets fresh settings, the
                // setup wizard and no memory cards. Only where there's no new one: its memory cards are
                // the ones that are played on, and a reset takes nothing but its settings file away.
                let (old, new) = (self.config("PCSX2"), self.config("ARMSX2"));
                if old.join("inis/PCSX2.ini").is_file()
                    && !new.exists()
                    && attempt("can't copy PCSX2's folder for ARMSX2", self.copy_folder(&old, &new)).is_none()
                {
                    return; // for the next login to try again
                }
                self.settings("ini", "PCSX2.ini", new.join("inis/PCSX2.ini"), Some("armsx2-PCSX2"));
            }
            "eden" => {
                let to = self.switch_config.join("eden/qt-config.ini");
                attempt("can't read Eden's settings", self.eden_console(&to));
                self.settings("ini", "qt-config.ini", to, Some("eden-qt-config"));
            }
            "lichii" => self.settings(
                "ini",
                "lichii.ini",
                self.switch_config.join("lichii/qt-config.ini"),
                Some("eden-qt-config"),
            ),
            "ryujinx" => {
                self.settings("json", "Config.json", self.config("Ryujinx/Config.json"), Some("ryujinx-Config"))
            }
            "dolphin" => self.seed_dolphin(),
            // That the file is there is what skips Cemu's wizard. The controller profile depends on the
            // session, so it's written when Cemu starts (cemuprofile.rs).
            "cemu" => self.settings("xml", "settings.xml", self.config("Cemu/settings.xml"), Some("cemu-settings")),
            "ppsspp" => {
                let system = self.config("ppsspp/PSP/SYSTEM");
                self.settings("ini", "ppsspp.ini", system.join("ppsspp.ini"), Some("ppsspp"));
                self.settings("ini", "controls.ini", system.join("controls.ini"), Some("ppsspp-controls"));
            }
            // Azahar's own defaults are keyboard keys, which the policy turns into the pad's.
            "azahar" => {
                let to = self.config("azahar-emu/qt-config.ini");
                self.settings("ini", "azahar-qt-config.ini", to, Some("azahar-qt-config"))
            }
            // RPCS3 puts player 1 on the keyboard until a pad is set up, so a game started from game
            // mode has no controls. This is the profile RPCS3 itself saved on an RP6: SDL, the built-in
            // pad as "pad 1", PlayStation buttons by position (Cross is the bottom one whatever it says).
            "rpcs3" => {
                self.whole(Path::new("rpcs3-Default.yml.in"), self.config("rpcs3/input_configs/global/Default.yml"));
                self.settings("ini", "rpcs3-gui.ini", self.config("rpcs3/GuiConfigs/CurrentSettings.ini"), None)
            }
            "vita3k" => {
                self.settings("yml", "vita3k-config.yml", self.config("Vita3K/config.yml"), Some("vita3k-config"))
            }
            "xemu" => {
                // A blank disk that comes with xemu, once: the games' saves go on it.
                let disk = self.emulation().join("Saves/xbox/xbox_hdd.qcow2");
                let blank = self.root.join("opt/steamling/emulators/xemu/xbox_hdd.qcow2");
                if blank.is_file() && !disk.exists() {
                    attempt("can't make the Xbox's hard disk", self.copy_disk(&blank, &disk));
                }
                let to = self.home.join(".local/share/xemu/xemu/xemu.toml");
                self.settings("ini", "xemu.toml", to, Some("xemu"));
            }
            _ => {}
        }
    }

    /// Whole or not at all.
    fn copy_folder(&self, from: &Path, to: &Path) -> io::Result<()> {
        let part = with_end(to, ".part");
        let _ = fs::remove_dir_all(&part);
        fs::create_dir_all(&part)?;
        let done = Command::new("cp").arg("-a").arg(from.join(".")).arg(&part).status()?;
        if !done.success() {
            let _ = fs::remove_dir_all(&part);
            return Err(io::Error::other(format!("cp: {done}")));
        }
        fs::rename(&part, to)
    }

    /// Whole or not at all, since half a disk would never be replaced.
    fn copy_disk(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to.parent().unwrap_or(&self.home))?;
        let part = with_end(to, ".part");
        fs::copy(from, &part)?;
        fs::File::open(&part)?.sync_all()?;
        fs::rename(&part, to)
    }

    fn seed_retroarch(&self) {
        let config = self.config("retroarch");
        self.settings("racfg", "retroarch.cfg", config.join("retroarch.cfg"), Some("retroarch"));
        // RetroArch's own folder for them, so profiles the user saved go beside these. Without any, the
        // Steam Input pad has no buttons at all.
        let pads = self.root.join("usr/share/libretro/autoconfig/udev");
        if pads.is_dir() {
            self.whole(&pads, config.join("autoconfig/udev"));
        }
        // Linked, not copied. The folder around it can be written to, so presets can be saved, and
        // shaders from RetroArch's own updater win.
        let (ours, theirs) = (self.root.join("usr/share/libretro/shaders/shaders_slang"), config.join("shaders"));
        if ours.is_dir() && !theirs.join("shaders_slang").exists() {
            let linked = fs::create_dir_all(&theirs).and_then(|()| symlink(&ours, theirs.join("shaders_slang")));
            attempt("can't link RetroArch's shaders", linked);
        }
        if self.share.join("retroarch-config").is_dir() {
            self.whole(Path::new("retroarch-config"), config.join("config"));
        }
        attempt("can't move the Dreamcast's memory cards to the saves", self.dreamcast_cards());
        // RetroArch rewrites a core's whole .opt the first time the core runs. Copied whole, a core
        // that was played once would count as changed and never be updated, so these merge key by key,
        // which also replaces the .steamlingnew that such a copy left.
        for (core, name, to) in self.core_options() {
            let _ = fs::remove_file(with_end(&to, ".steamlingnew"));
            self.settings("racfg", &name, to, Some(&format!("retroarch-{core}")));
        }
    }

    /// Flycast keeps the memory cards that all games share in the BIOS folder, which isn't synced and
    /// which people replace. They go to its other saves, with a link where it looks for them.
    fn dreamcast_cards(&self) -> io::Result<()> {
        let emulation = self.home.join("Emulation");
        let (bios, saves) = (emulation.join("BIOS/dc"), emulation.join("Saves/Flycast"));
        for name in sys::list(&bios).into_iter().filter(|n| n.starts_with("vmu_save_") && n.ends_with(".bin")) {
            let (card, to) = (bios.join(&name), saves.join(&name));
            // a link is one that's done, and one that's in the saves already is another device's
            if !fs::symlink_metadata(&card)?.is_file() || to.exists() {
                continue;
            }
            fs::create_dir_all(&saves)?;
            // The link comes first: a folder on a card that can't hold one keeps everything as it was.
            let link = with_end(&card, ".link");
            let _ = fs::remove_file(&link);
            symlink(&to, &link)?;
            if let Err(e) = fs::rename(&card, &to).and_then(|()| fs::rename(&link, &card)) {
                let _ = fs::remove_file(&link);
                if !card.exists() {
                    fs::rename(&to, &card)?;
                }
                return Err(e);
            }
        }
        Ok(())
    }

    /// RetroArch's core options we ship: the core, the file's name and where RetroArch has it.
    fn core_options(&self) -> Vec<(String, String, PathBuf)> {
        let config = self.config("retroarch/config");
        let names = sys::list(self.work.join("new")).into_iter();
        names
            .filter_map(|n| Some((n.strip_suffix(".opt")?.to_string(), n)))
            .map(|(core, name)| {
                let to = config.join(&core).join(&name);
                (core, name, to)
            })
            .collect()
    }

    fn seed_dolphin(&self) {
        let config = self.config("dolphin-emu");
        // A pad file Dolphin wrote before ours went in binds player 1 to the keyboard and mouse (an
        // XInput2 device), which game mode doesn't have. That one is set aside so ours goes in whole.
        // One with player 1 on any controller is left to the merge.
        for (name, player) in [("GCPadNew.ini", "GCPad1"), ("WiimoteNew.ini", "Wiimote1")] {
            let file = config.join(name);
            let text = fs::read(&file).map(|t| String::from_utf8_lossy(&t).into_owned()).unwrap_or_default();
            if pad_device(&text, player).is_some_and(|d| d.starts_with("XInput2/")) {
                self.reset_file(&file);
            }
        }
        // Both pad files used to be copied whole, and only while they still matched the last copy.
        // Once Dolphin had saved one, it kept whatever buttons it had then, and the baseline moved on
        // without it. The first time they merge, that baseline goes, so that each button is judged by
        // what earlier versions put there (dolphin-GCPadNew.policy).
        for (name, policy) in DOLPHIN {
            let merged = match name {
                "GCPadNew.ini" => Some("steamling/dolphin-gcpad-merged"),
                "WiimoteNew.ini" => Some("steamling/dolphin-wiimote-merged"),
                _ => None,
            }
            .map(|m| self.state.join(m));
            if merged.as_ref().is_some_and(|m| !m.exists()) {
                let _ = fs::remove_file(self.baseline_of(&config.join(name)));
                let _ = fs::remove_file(self.work.join("prev").join(name));
            }
            self.settings("ini", name, config.join(name), policy);
            if let Some(merged) = merged {
                let _ = merged.parent().map(fs::create_dir_all);
                attempt("can't note that Dolphin's pads were merged", fs::write(merged, ""));
            }
        }
    }

    // ---- starting over

    fn reset_file(&self, file: &Path) {
        if file.exists() {
            let _ = fs::rename(file, with_end(file, &format!(".bak-{}", self.now)));
        }
        let _ = fs::remove_file(self.baseline_of(file));
        let _ = fs::remove_file(with_end(file, ".steamlingnew"));
    }

    /// Only the files that are shipped in `from`, never the user's own beside them.
    fn reset_folder(&self, from: &Path, to: &Path) {
        for entry in fs::read_dir(from).into_iter().flatten().flatten() {
            let (path, to) = (entry.path(), to.join(entry.file_name()));
            match entry.file_type() {
                Ok(t) if t.is_dir() => self.reset_folder(&path, &to),
                Ok(t) if t.is_file() => self.reset_file(&to),
                _ => {}
            }
        }
    }

    fn reset(&self, name: &str) {
        let files: &[&str] = match name {
            "esde" => &[
                "ES-DE/settings/es_settings.xml",
                "ES-DE/custom_systems/es_find_rules.xml",
                "ES-DE/custom_systems/es_systems.xml",
            ],
            "retroarch" => &[".config/retroarch/retroarch.cfg"],
            "armsx2" => &[".config/ARMSX2/inis/PCSX2.ini"],
            "eden" | "lichii" => return self.reset_file(&self.switch_config.join(name).join("qt-config.ini")),
            "ryujinx" => &[".config/Ryujinx/Config.json"],
            "dolphin" => &[
                ".config/dolphin-emu/Dolphin.ini",
                ".config/dolphin-emu/GFX.ini",
                ".config/dolphin-emu/GCPadNew.ini",
                ".config/dolphin-emu/WiimoteNew.ini",
                ".config/dolphin-emu/Hotkeys.ini",
            ],
            "cemu" => &[".config/Cemu/settings.xml"],
            "ppsspp" => &[".config/ppsspp/PSP/SYSTEM/ppsspp.ini", ".config/ppsspp/PSP/SYSTEM/controls.ini"],
            "azahar" => &[".config/azahar-emu/qt-config.ini"],
            "rpcs3" => {
                &[".config/rpcs3/input_configs/global/Default.yml", ".config/rpcs3/GuiConfigs/CurrentSettings.ini"]
            }
            "vita3k" => &[".config/Vita3K/config.yml"],
            "xemu" => &[".local/share/xemu/xemu/xemu.toml"],
            _ => &[],
        };
        files.iter().for_each(|f| self.reset_file(&self.home.join(f)));
        if name == "retroarch" {
            let config = self.config("retroarch");
            self.reset_folder(&self.root.join("usr/share/libretro/autoconfig/udev"), &config.join("autoconfig/udev"));
            self.reset_folder(&self.share.join("retroarch-config"), &config.join("config"));
            self.core_options().iter().for_each(|(_, _, file)| self.reset_file(file));
        }
    }

    // ---- the folders

    fn folders(&self) {
        let emulation = self.emulation();
        for name in ["BIOS", "Saves", "States"] {
            attempt("can't make a folder", fs::create_dir_all(emulation.join(name)));
        }
        // The folders for each system, on the handheld and on any mounted card, and the links in Library.
        let mounted = romsync::mounted();
        self.part("the shared games list", || {
            attempt("can't update the shared games list", romsync::sync(&emulation, &self.cards, &romsync::mounted))
                .is_some()
        });
        // A folder the user pointed ES-DE at gets them too, except on a card that isn't mounted: an
        // empty mount point is not the card.
        let card = self.roms.strip_prefix("/run/media").ok().map(|rest| {
            let label: PathBuf = rest.components().take(2).collect();
            Path::new("/run/media").join(label)
        });
        if self.roms != self.library() && card.is_none_or(|c| mounted.contains(&c)) {
            for system in romsync::SYSTEMS {
                attempt("can't make a folder", fs::create_dir_all(self.roms.join(system)));
            }
        }
        let own = emulation.join("emulators");
        for (name, _) in &self.emulators {
            attempt("can't make a folder", fs::create_dir_all(own.join(name)));
        }
        // Eden is not shipped any more. A handheld that still has the old packaged copy gets it in its
        // own emulators folder, so removing the package doesn't take the emulator away.
        let eden = self.root.join("opt/steamling/emulators/eden/Eden.AppImage");
        if eden.is_file() && sys::list(own.join("eden")).is_empty() {
            attempt("can't keep Eden", fs::copy(&eden, own.join("eden/Eden.AppImage")));
        }
        if let Ok(readme) = fs::read(self.share.join("ROMS-README.txt")) {
            let to = emulation.join("README.txt");
            if fs::read(&to).ok().as_ref() != Some(&readme) {
                attempt("can't write the README", fs::write(to, readme));
            }
        }
    }
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// An AppImage can arrive after login. Have its settings in place before binding today's pad.
pub fn before_start(name: &str) {
    attempt("can't set up the emulator", Init::new().and_then(|mut init| init.start_switch(name)));
}

pub fn run(args: &[&str]) -> i32 {
    let mut init = match Init::new() {
        Ok(init) => init,
        Err(e) => {
            say(format_args!("no room for the settings on their way: {e}"));
            return 0;
        }
    };
    init.emulators = emulaunch::found();
    init.find_roms(running("es-de"));
    let present = init.present();
    match args {
        ["--list", ..] => {
            present.iter().for_each(|name| println!("{name}\t{}", init.label(name)));
            return 0;
        }
        ["--reset", names @ ..] => {
            if names.is_empty() {
                let all = LABELS.map(|(n, _)| n).join("|");
                eprintln!("usage: steamling-roms-init --reset <{all}|all>");
                return 2;
            }
            // Where the games are was read before this, so ES-DE keeps the folder the user picked.
            if attempt("can't read the shipped settings", init.render_all()).is_none() {
                return 1;
            }
            let names = if names[0] == "all" { &present[..] } else { names };
            for name in names {
                if present.contains(name) {
                    init.reset(name);
                    init.seed(name);
                } else {
                    say(format_args!("{name} is not installed"));
                }
            }
            return 0;
        }
        _ => {}
    }
    // a handheld without the emulators gets no folders for them
    if present.is_empty() {
        return 0;
    }
    init.folders();
    if attempt("can't read the shipped settings", init.render_all()).is_some() {
        present.iter().for_each(|name| init.seed(name));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("steamling-init-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("work")).unwrap();
            Dir(d)
        }
        fn write(&self, rel: &str, text: &str) -> PathBuf {
            let p = self.0.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
        fn read(&self, rel: &str) -> String {
            fs::read_to_string(self.0.join(rel)).unwrap_or_default()
        }
        /// With the files the package really ships, as an RP6 sees them.
        fn init(&self) -> Init {
            Init {
                home: self.0.join("home"),
                switch_config: self.0.join("home/.config"),
                state: self.0.join("home/.local/state"),
                share: concat!(env!("CARGO_MANIFEST_DIR"), "/../steamling-emulation").into(),
                prev: self.0.join("prev"),
                cards: self.0.join("cards"),
                root: self.0.join("root"),
                refresh: 120,
                lines: 1080,
                hdr_nits: None,
                nintendo: false,
                emulators: Vec::new(),
                roms: self.0.join("home/Emulation/Library"),
                work: self.0.join("work"),
                now: "20260102-030405".into(),
            }
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const SETTINGS: &str = "home/ES-DE/settings/es_settings.xml";

    #[test]
    fn finds_the_games_where_es_de_looks() {
        let d = Dir::new("roms");
        let at = |settings: Option<&str>, runs: bool| {
            let mut init = d.init();
            let _ = fs::remove_file(d.0.join(SETTINGS));
            if let Some(dir) = settings {
                d.write(
                    SETTINGS,
                    &format!("<?xml version=\"1.0\"?>\n<string name=\"ROMDirectory\" value=\"{dir}\" />\n"),
                );
            }
            init.find_roms(runs);
            init.roms.strip_prefix(&d.0).map(Path::to_path_buf).unwrap_or(init.roms.clone())
        };
        assert_eq!(at(None, false), Path::new("home/Emulation/Library"));
        assert_eq!(at(Some(""), false), Path::new("home/ROMs"));
        assert_eq!(at(Some("~/Me &amp; You"), false), Path::new("home/Me & You"));
        assert_eq!(at(Some("/run/media/deck/CARD/roms"), false), Path::new("/run/media/deck/CARD/roms"));
        // the old default moves on, but not under a running ES-DE
        assert_eq!(at(Some("~/Emulation/ROMs"), true), Path::new("home/Emulation/ROMs"));
        assert!(d.read(SETTINGS).contains("value=\"~/Emulation/ROMs\""));
        assert_eq!(at(Some("~/Emulation/ROMs"), false), Path::new("home/Emulation/Library"));
        assert!(d.read(SETTINGS).contains("/home/Emulation/Library\" />"));
    }

    #[test]
    fn only_an_eden_that_has_them_gets_its_controller_modes() {
        const INI: &str = "home/.config/eden/qt-config.ini";
        const WROTE: &str = "[LibraryApplet]\ncontroller_applet_mode\\default=true\ncontroller_applet_mode=0\n";
        const KNOWS: &str = "console_debug_overlay\\default=true\nconsole_debug_overlay=true\n\
            console_hints\\default=true\nconsole_hints=true\n";
        let d = Dir::new("eden");
        let init = d.init();
        let login = || {
            init.render_all().unwrap();
            init.seed("eden");
        };
        let has = |line: &str| d.read(INI).lines().any(|l| l == line);
        login();
        assert!(has("use_vsync=2") && !d.read(INI).contains("controller_applet_mode"));
        // an older Eden ran
        let ours = d.read(INI);
        d.write(INI, &format!("{ours}\n{WROTE}"));
        login();
        assert!(has("controller_applet_mode=0"));
        // a newer one
        d.write(INI, &format!("{ours}\n{WROTE}{KNOWS}"));
        login();
        assert!(has("controller_applet_mode=4") && has("controller_applet_mode\\default=false"));
        assert!(has("console_debug_overlay=false") && has("console_hints=true"));
        // picked by hand since
        let picked = d.read(INI).replace("controller_applet_mode=4", "controller_applet_mode=0");
        d.write(INI, &picked);
        login();
        assert!(has("controller_applet_mode=0") && has("console_debug_overlay=false"));
    }

    #[test]
    fn switch_launch_and_reset_use_the_same_config_folder() {
        let d = Dir::new("switch-xdg");
        let mut init = d.init();
        init.switch_config = d.0.join("other");
        for name in ["eden", "lichii"] {
            let original = format!("home/.config/{name}/qt-config.ini");
            d.write(&original, "leave alone");
            init.start_switch(name).unwrap();
            let file = init.switch_config.join(name).join("qt-config.ini");
            assert!(fs::read_to_string(&file).unwrap().contains("use_vsync=2"));
            init.reset(name);
            assert!(!file.exists() && with_end(&file, &format!(".bak-{}", init.now)).is_file());
            assert_eq!(d.read(&original), "leave alone");
        }
    }

    #[test]
    fn lichii_gets_edens_settings_and_its_own_defaults_corrected() {
        const INI: &str = "home/.config/lichii/qt-config.ini";
        let wrote = |docked: u8, cpu: u8| {
            format!(
                "[System]\nuse_docked_mode\\default=true\nuse_docked_mode={docked}\n\n\
                 [Cpu]\ncpu_backend\\default=true\ncpu_backend={cpu}\n\n\
                 [UI]\nshow_low_ram_warning\\default=true\nshow_low_ram_warning=true\n"
            )
        };
        // nothing there, Lichii's own from before we knew it, and what it imports from Eden: the last
        // two say that these are the defaults
        for (name, theirs) in [("new", None), ("ran", Some(wrote(0, 0))), ("imported", Some(wrote(1, 1)))] {
            let d = Dir::new(&format!("lichii-{name}"));
            let init = d.init();
            let login = || {
                init.render_all().unwrap();
                init.seed("lichii");
            };
            let has = |line: &str| d.read(INI).lines().any(|l| l == line);
            if let Some(theirs) = theirs {
                d.write(INI, &theirs);
            }
            login();
            assert!(has("use_vsync=2") && d.read(INI).contains("player_0_button_a=\"button:1,engine:sdl"), "{name}");
            assert!(has("use_docked_mode=0") && has("use_docked_mode\\default=false"), "{name}");
            assert!(has("cpu_backend=1") && has("cpu_backend\\default=false"), "{name}");
            assert!(has("show_low_ram_warning=false") && has("confirmStop=2"), "{name}");
            assert!(has("show_low_ram_warning\\default=false"), "{name}");
            assert_eq!(d.read(INI).matches("[UI]").count(), 1, "{name}");
            // picked by hand since
            let picked =
                d.read(INI).replace("cpu_backend=1", "cpu_backend=0").replace("use_docked_mode=0", "use_docked_mode=1");
            d.write(INI, &picked);
            login();
            assert!(has("cpu_backend=0") && has("use_docked_mode=1"), "{name}");
        }
    }

    #[test]
    fn switch_builds_move_from_mailbox_to_fifo_once() {
        for name in ["eden", "lichii"] {
            let d = Dir::new(&format!("fifo-{name}"));
            let mut init = d.init();
            let path = format!("home/.config/{name}/qt-config.ini");
            let old = "[Renderer]\nuse_vsync\\default=false\nuse_vsync=1\n";
            d.write("prev/eden-qt-config.ini.in", old);
            d.write("prev/lichii-qt-config.ini.in", "[System]\nuse_docked_mode=1\n");
            d.write(&path, &old.replace("default=false", "default=true"));
            init.start_switch(name).unwrap();
            assert!(d.read(&path).contains("\nuse_vsync=2\n"));
            assert!(d.read(&path).contains("use_vsync\\default=false"));
            d.write(&path, &d.read(&path).replace("use_vsync=2", "use_vsync=1"));
            init.start_switch(name).unwrap();
            assert!(d.read(&path).contains("\nuse_vsync=1\n"));
        }
    }

    #[test]
    fn dropping_in_a_switch_build_after_login_sets_up_just_that_one() {
        for (name, path) in
            [("eden", "eden/qt-config.ini"), ("lichii", "lichii/qt-config.ini"), ("ryujinx", "Ryujinx/Config.json")]
        {
            let d = Dir::new(&format!("first-{name}"));
            let mut init = d.init();
            init.refresh = 60;
            init.start_switch(name).unwrap();
            let file = format!("home/.config/{path}");
            let first = d.read(&file);
            assert!(!first.is_empty(), "{name}");
            assert_eq!(fs::read_dir(d.0.join("home/.config")).unwrap().count(), 1);
            assert!(!init.esde_settings().exists());
            assert!(!init.work.join("new/retroarch.cfg").exists());
            if name != "ryujinx" {
                assert!(first.contains("use_vsync=2"));
            }
            init.start_switch(name).unwrap();
            assert_eq!(first, d.read(&file));
        }
    }

    #[test]
    fn lichii_keeps_an_explicit_mode_and_cpu_on_import() {
        let d = Dir::new("lichii-import");
        let mut init = d.init();
        const INI: &str = "home/.config/lichii/qt-config.ini";
        d.write(INI, "[System]\nuse_docked_mode=1\nuse_docked_mode\\default=false\n[Cpu]\ncpu_backend=0\ncpu_backend\\default=false\n");
        init.start_switch("lichii").unwrap();
        let settings = d.read(INI);
        assert!(settings.contains("use_docked_mode=1") && settings.contains("cpu_backend=0"));
    }

    #[test]
    fn fills_in_what_the_screen_and_the_folders_need() {
        let d = Dir::new("render");
        let mut init = d.init();
        init.roms = "/games/Me & \"You\"".into();
        init.render_all().unwrap();
        let retroarch = d.read("work/new/retroarch.cfg");
        for line in
            ["video_refresh_rate = \"120.000000\"", "video_swap_interval = \"2\"", "video_hdr_enable = \"false\""]
        {
            assert!(retroarch.lines().any(|l| l == line), "{line}");
        }
        assert!(d.read("work/new/settings.xml").contains("<Entry>/games/Me &amp; &quot;You&quot;/wiiu</Entry>"));
        assert!(d.read("work/new/Config.json").contains("\"/games/Me & \\\"You\\\"/switch\""));
        assert!(d.read("work/new/qt-config.ini").contains("\nuse_vsync=2\n"));
        assert!(d.read("work/new/azahar-qt-config.ini").contains("\nresolution_factor=4\n"));
        assert!(d.read("work/new/ppsspp.ini").contains("\nInternalResolution = 4\n"));
        assert!(d.read("work/new/vita3k-config.yml").contains("\nresolution-multiplier: 2\n"));
        for name in fs::read_dir(d.0.join("work/new")).unwrap().flatten() {
            let text = fs::read_to_string(name.path()).unwrap();
            assert!(!text.contains("__"), "{:?} has a gap that wasn't filled in", name.file_name());
        }
        // a 60 Hz HDR screen with 960 lines and Nintendo's letters
        (init.refresh, init.lines, init.hdr_nits, init.nintendo) = (60, 960, Some("650".into()), true);
        init.render_all().unwrap();
        let retroarch = d.read("work/new/retroarch.cfg");
        assert!(retroarch.contains("video_swap_interval = \"1\"") && retroarch.contains("video_hdr_enable = \"true\""));
        assert!(retroarch.contains("video_hdr_max_nits = \"650.000000\""));
        assert!(d.read("work/new/qt-config.ini").contains("\nuse_vsync=2\n"));
        assert!(d.read("work/new/ppsspp.ini").contains("\nInternalResolution = 3\n"));
        assert!(d.read("work/new/vita3k-config.yml").contains("\nresolution-multiplier: 1\n"));
        assert!(init.es_settings(16000).contains("switchpro") && init.es_settings(16000).contains("\"1024\""));
        assert!(!init.es_settings(8000).contains("MaxVRAM"));
    }

    #[test]
    fn sets_aside_only_a_pad_file_bound_to_the_mouse() {
        let ini =
            |device: &str| format!("[GCPad2]\nDevice = XInput2/0/a\n[GCPad1]\nX = 1\nDevice = {device}\n[Other]\n");
        assert_eq!(pad_device(&ini("evdev/0/Pad"), "GCPad1"), Some("evdev/0/Pad"));
        assert_eq!(pad_device("[GCPad1]\n[GCPad2]\nDevice = x\n", "GCPad1"), None);

        let d = Dir::new("pads");
        let init = d.init();
        init.render_all().unwrap();
        let (file, kept) = ("home/.config/dolphin-emu/GCPadNew.ini", ".bak-20260102-030405");
        d.write(file, &ini("evdev/0/Mine"));
        init.seed("dolphin");
        assert!(d.read(file).contains("X = 1") && d.read(&format!("{file}{kept}")).is_empty());
        d.write(file, &ini("XInput2/0/Virtual core pointer"));
        init.seed("dolphin");
        assert!(!d.read(file).contains("X = 1") && d.read(&format!("{file}{kept}")).contains("X = 1"));
    }

    #[test]
    fn ps2_memory_cards_move_once_and_outlast_a_reset() {
        let d = Dir::new("armsx2");
        let init = d.init();
        init.render_all().unwrap();
        let (old, new) = ("home/.config/PCSX2", "home/.config/ARMSX2");
        d.write(&format!("{old}/inis/PCSX2.ini"), "[UI]\nTheme = theirs\n");
        d.write(&format!("{old}/memcards/Mcd001.ps2"), "old saves");
        init.seed("armsx2");
        assert!(d.read(&format!("{new}/inis/PCSX2.ini")).contains("Theme = theirs"));
        assert_eq!(d.read(&format!("{new}/memcards/Mcd001.ps2")), "old saves");
        assert!(!d.0.join(format!("{new}.part")).exists());
        // played on since
        d.write(&format!("{new}/memcards/Mcd001.ps2"), "new saves");
        init.reset("armsx2");
        init.seed("armsx2");
        assert_eq!(d.read(&format!("{new}/memcards/Mcd001.ps2")), "new saves");
        assert_eq!(d.read(&format!("{new}/inis/PCSX2.ini")), d.read("work/new/PCSX2.ini"));
    }

    #[test]
    fn keeps_what_the_user_changed_until_a_reset() {
        let d = Dir::new("reset");
        let init = d.init();
        init.render_all().unwrap();
        init.seed("ppsspp");
        let file = "home/.config/ppsspp/PSP/SYSTEM/ppsspp.ini";
        let ours = d.read(file);
        let theirs = ours.replace("InternalResolution = 4", "InternalResolution = 7");
        assert_ne!(ours, theirs);
        d.write(file, &theirs);
        init.seed("ppsspp");
        assert_eq!(d.read(file), theirs);
        init.reset("ppsspp");
        init.seed("ppsspp");
        assert_eq!(d.read(file), ours);
        assert_eq!(d.read(&format!("{file}.bak-20260102-030405")), theirs);
    }

    #[test]
    fn dreamcast_saves_are_kept_with_the_others() {
        let d = Dir::new("dreamcast");
        let init = d.init();
        init.dreamcast_cards().unwrap(); // nothing there
        d.write("home/Emulation/BIOS/dc/dc_boot.bin", "bios");
        d.write("home/Emulation/BIOS/dc/vmu_save_A1.bin", "played");
        d.write("home/Emulation/BIOS/dc/vmu_save_B1.bin", "here");
        d.write("home/Emulation/Saves/Flycast/vmu_save_B1.bin", "from another device");
        for _ in 0..2 {
            init.dreamcast_cards().unwrap();
            assert_eq!(d.read("home/Emulation/Saves/Flycast/vmu_save_A1.bin"), "played");
            assert_eq!(d.read("home/Emulation/BIOS/dc/vmu_save_A1.bin"), "played");
            assert_eq!(d.read("home/Emulation/BIOS/dc/vmu_save_B1.bin"), "here");
            assert_eq!(d.read("home/Emulation/BIOS/dc/dc_boot.bin"), "bios");
        }
        // written through the link, as Flycast does
        d.write("home/Emulation/BIOS/dc/vmu_save_A1.bin", "played on");
        assert_eq!(d.read("home/Emulation/Saves/Flycast/vmu_save_A1.bin"), "played on");
        assert_eq!(fs::read_dir(d.0.join("home/Emulation/BIOS/dc")).unwrap().count(), 3);
        // the BIOS folder may itself be a link to one somewhere else
        let d = Dir::new("dreamcast-link");
        d.write("card/BIOS/dc/vmu_save_A1.bin", "played");
        fs::create_dir_all(d.0.join("home/Emulation")).unwrap();
        symlink(d.0.join("card/BIOS"), d.0.join("home/Emulation/BIOS")).unwrap();
        d.init().dreamcast_cards().unwrap();
        assert_eq!(d.read("home/Emulation/BIOS/dc/vmu_save_A1.bin"), "played");
        assert_eq!(d.read("home/Emulation/Saves/Flycast/vmu_save_A1.bin"), "played");
    }

    #[test]
    fn a_reset_of_retroarch_takes_the_core_options_along() {
        let d = Dir::new("cores");
        d.write("share/retroarch-opt/mGBA.opt", "mgba_gb_colors = \"Grayscale\"\n");
        let mut init = d.init();
        init.share = d.0.join("share");
        init.render_all().unwrap();
        init.seed("retroarch");
        let opt = "home/.config/retroarch/config/mGBA/mGBA.opt";
        d.write(opt, "mgba_gb_colors = \"DMG Green\"\n");
        init.seed("retroarch");
        assert!(d.read(opt).contains("DMG Green"));
        init.reset("retroarch");
        init.seed("retroarch");
        assert!(d.read(opt).contains("Grayscale"), "{}", d.read(opt));
    }

    #[test]
    fn gives_the_xbox_a_hard_disk_once() {
        let d = Dir::new("xbox");
        let init = d.init();
        init.render_all().unwrap();
        let (disk, file) = ("home/Emulation/Saves/xbox/xbox_hdd.qcow2", "home/.local/share/xemu/xemu/xemu.toml");
        d.write("root/opt/steamling/emulators/xemu/xbox_hdd.qcow2", "blank");
        // as xemu saves it, with the resolution set by hand
        d.write(file, "[display]\n    [display.quality]\n    surface_scale = 3\n\n[sys]\nmem_limit = '128'\n");
        init.seed("xemu");
        assert_eq!(d.read(disk), "blank");
        let text = d.read(file);
        assert!(text.contains(&format!("hdd_path = '{}'", d.0.join(disk).display())), "{text}");
        assert!(text.contains("surface_scale = 3\n") && !text.contains("surface_scale = 2"), "{text}");
        assert!(text.contains("[display]\nrenderer = 'VULKAN'\n"), "{text}");
        d.write(disk, "saves");
        init.reset("xemu");
        init.seed("xemu");
        assert_eq!(d.read(disk), "saves");
    }

    #[test]
    fn makes_the_folders_only_where_the_games_are() {
        let d = Dir::new("folders");
        let mut init = d.init();
        init.emulators = vec![("eden", None), ("cemu", None)];
        d.write("root/opt/steamling/emulators/eden/Eden.AppImage", "eden");
        init.roms = d.0.join("home/mine");
        init.folders();
        assert!(d.0.join("home/mine/snes").is_dir() && d.0.join("home/Emulation/emulators/cemu").is_dir());
        assert_eq!(d.read("home/Emulation/emulators/eden/Eden.AppImage"), "eden");
        assert!(!d.read("home/Emulation/README.txt").is_empty());
        // a card that's out leaves an empty folder at most, which isn't the card
        init.roms = "/run/media/steamling-no-such-user/CARD/roms".into();
        init.folders();
        assert!(!Path::new("/run/media/steamling-no-such-user").exists());
    }
}
