// steamling-game-launch - the launch-option prefix Governor writes into every Steam game. Steam
// runs it OUTERMOST, before steam-launch-wrapper and every compat tool, so env set here reaches
// pressure-vessel and Valve's FEX alike. Applies /etc/steamling/game-tweaks.json, then execs the
// command; no tweak may stop the game launching.
//
// It was a Python script; this does what it did, step for step, and starts the game in about a
// millisecond instead of the interpreter's ~60. The environment is kept as Python's os.environ
// kept it (changed in place, new names at the end) and handed to the game with execve.
use crate::gamefixes;
use crate::lowgraphics::{self, Level};
use crate::py::{self, At};
use crate::pylit::{self, Lit};
use serde_json::{json, Map, Value};
use std::ffi::{CString, OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// CRT DLLs wine's NATIVE arm64 service processes import; an amd64 redist copy of these in the
// prefix kills wineboot/services.exe with c000007b before any game code runs.
const CRT_HEAL_DLLS: [&str; 1] = ["ucrtbase.dll"];
const PE_AMD64: u32 = 0x8664;
// Per-game performance override read by steamlingd's fancontrol and lavd.
const FAN_MODES: [&str; 3] = ["quiet", "moderate", "performance"];
const LAVD_MODES: [&str; 4] = ["autopilot", "performance", "balanced", "powersave"];
// Exported by steamling-steam-env from STEAMLING_BIG_CORES; a per-game envVars entry may replace
// them, a launch option that already changed them wins.
const PIN_KEYS: [&str; 3] = ["STEAM_LAUNCH_WRAPPER_AFFINITY_LIST", "WINE_CPU_TOPOLOGY", "PROTON_CPU_TOPOLOGY"];
// Steam's per-game cache folders, for games installed on another drive (an SD card).
const STEAM_CACHE_DIR: &str = "steamling-steam-cache";
// Where an earlier build kept only FEX's cache; moved into the folder above on the game's next run.
const OLD_FEX_CACHE_DIR: &str = "steamling-fex-cache";
const STEAM_CACHE_KEEP_DAYS: f64 = 60.0;
// NeuralScale (the neuralscale package): per-game "upscaler" backend for the Vulkan layer. The
// ids are the layer's own backend names; the "_npu" one needs a QNN runtime the user supplies.
// Governor's upscaler.py reads NS_BACKENDS, NS_AUTO_BACKENDS and NS_FROM_LAUNCH_OPTIONS from
// this file in its tests, so keep each on one line.
const NS_LAYER: &str = "VK_LAYER_STEAMLING_neuralscale";
const NS_BACKENDS: [&str; 6] = ["auto", "fsr4_1_lite_gpu", "fsr3", "sgsr2", "steamling", "fsr4_1_lite_npu"];
// Names that settings and launch options may still have, and what they get, here and in Governor's
// tweaks.py: the full FSR 4 was too slow for any game, and ssr is the Steamling Upscaler's old name.
const NS_RETIRED: [(&str, &str); 2] = [("fsr4_1_full_gpu", "fsr4_1_lite_gpu"), ("ssr", "steamling")];
// Games find DLSS through the NGX core in system32; Proton's registry points NGX there.
const NS_PREFIX_DLLS: [&str; 2] = ["nvngx.dll", "_nvngx.dll"];
const NS_PREFIX_MARKER: &str = ".steamling-neuralscale";
const NS_GLIBC_LIBS: [&str; 6] = ["libc.so", "libm.so", "libdl.so", "libpthread.so", "librt.so", "ld-linux"];
// The NPU's power profiles, besides the layer's own way of finding one, and the color fixes.
const NS_POWER: [&str; 2] = ["turbo", "burst"];
const NS_COLOR: [&str; 2] = ["srgb", "pq"];
// Steam launch options can carry NeuralScale picks of their own (Governor's NeuralScale tab
// writes them for you), and like any launch option they win over Governor's per-game settings.
// The layer reads the same names, so what comes out of the two is written back to them.
const NS_LAUNCH_OPTIONS: [(&str, &str); 8] = [
    ("NEURALSCALE", "upscaler"),
    ("NEURALSCALE_SHARPNESS", "upscalerSharpness"),
    ("NEURALSCALE_POWER", "upscalerPower"),
    ("NEURALSCALE_COLOR", "upscalerColor"),
    ("NEURALSCALE_AUTO_EXPOSURE", "upscalerAutoExposure"),
    ("NEURALSCALE_NO_DISPLAY_MV", "upscalerNoDisplayMv"),
    ("NEURALSCALE_VRAM_MB", "upscalerVramMb"),
    ("NEURALSCALE_RDR2", "upscalerRdr2"),
];
// The last line of a control file the launch options wrote, so Governor leaves it alone; the
// layer skips lines it doesn't know.
const NS_FROM_LAUNCH_OPTIONS: &str = "source=launch-options\n";
// What lives in the cache folder besides one folder per package version.
const NS_CACHE_KEEP: [&str; 4] = ["status", "ctrl", "logs", "trial"];
// A game that Automatic turned the upscaler on for is on trial until it has run for a while, which
// the layer sees to. After this many starts in a row that came to nothing, it runs without, until
// the game, its drive, its Proton or NeuralScale changes. Governor's upscaler.py has the same number.
const NS_TRIALS: u32 = 2;
// Automatic: Governor's pick for every game (upscalerAuto) turns the upscaler on by itself in a
// game that ships DLSS, FSR or XeSS and has no Upscaler pick of its own. Only the GPU upscalers:
// the NPU one needs a runtime the owner supplies and stays a pick per game.
const NS_AUTO_BACKENDS: [&str; 4] = ["fsr4_1_lite_gpu", "fsr3", "sgsr2", "steamling"];
const NS_DLSS_FILE: &str = "nvngx_dlss.dll";
// AMD's and Intel's libraries, which a game keeps in its own folder. NeuralScale has a DLL of the
// same name for each, and Wine takes that one when WINEDLLPATH leads to it. A game with FSR built
// into its program has none of them, and there's nothing to be done about that.
const NS_WINE_DLLS: [&str; 8] = [
    "libxess",
    "ffx_fsr2_api_x64",
    "ffx_fsr3upscaler_x64",
    "amd_fidelityfx_dx12",
    "amd_fidelityfx_vk",
    "amd_fidelityfx_loader_dx12",
    "amd_fidelityfx_upscaler_dx12",
    "amd_fidelityfx_upscaler_vk",
];
const NS_WINE_DIR: &str = "wine/x86_64-windows";
// Of those, the ones that may also have frame generation in them, which stays the game's own.
const NS_MORE_THAN_UPSCALING: &str = "amd_fidelityfx_";
// What anti-cheat leaves in a game's folder. It may take a library that isn't the game's own for a
// cheat, so Automatic keeps away from FSR and XeSS there.
const NS_ANTI_CHEAT: [&str; 4] = ["easyanticheat", "battleye", "beclient_x64.dll", "start_protected_game.exe"];
// How long a first look through a game's folder may take before the launch goes on without it. A
// microSD card that's busy with a download can take minutes. So a look cut short is finished while
// the game runs (NS_LOOK_UNIT), for the next launch. If that doesn't work out either, launches try
// it again a few times, then not until an update.
const NS_DLSS_SECONDS: f64 = 1.5;
const NS_LOOK_UNIT: &str = "steamling-upscaler-look";
const NS_LOOK_SECONDS: f64 = 1800.0;
const NS_DLSS_TRIES: i64 = 3;
// A folder that's looked through faster than this is looked through at every launch, so an
// upscaler that came with a mod is noticed right away.
const NS_DLSS_QUICK: Duration = Duration::from_millis(100);

/// The system files the launcher reads and writes; tests point them elsewhere.
pub struct Sys {
    tweaks: String,
    fex_profiles: String,
    fex_config: String,
    turnip_arm: String,
    turnip_x86: String,
    // The x86 drivers live only in the FEX rootfs image, which pressure-vessel and FEX alike
    // resolve x86 graphics against, so pinning a version the image lacks leaves the game with no
    // Vulkan.
    container_vk_list: String,
    game_mode: String,
    ns_data: String,
    ns_layer_arm: String,
    // fex-rootfs writes this only when the x86 layer made it into its image.
    ns_layer_x86: String,
    ns_cdsprpc: String,
    ns_dsp_base: String,
    ns_status: String,
    model: String,
    /// Where microSD cards are mounted.
    cards: String,
    systemctl: String,
    /// What sets PIN_KEYS for everything Steam starts.
    steam_env: String,
}

impl Sys {
    fn real() -> Sys {
        Sys {
            tweaks: "/etc/steamling/game-tweaks.json".into(),
            fex_profiles: "/usr/share/steamling/fex-profiles.json".into(),
            fex_config: "/usr/share/fex-emu/Config.json".into(),
            turnip_arm: "/usr/share/steamling/vk-arm".into(),
            turnip_x86: "/usr/share/steamling/vk-x86".into(),
            container_vk_list: "/usr/share/fex-emu/vk-x86-container.list".into(),
            game_mode: "/run/steamling/game-mode".into(),
            ns_data: "/usr/share/neuralscale".into(),
            ns_layer_arm: "/usr/share/vulkan/explicit_layer.d/VkLayer_steamling_neuralscale.aarch64.json".into(),
            ns_layer_x86: "/usr/share/fex-emu/neuralscale-x86".into(),
            ns_cdsprpc: "/usr/lib/libcdsprpc.so.1".into(),
            ns_dsp_base: "/usr/share/hexagon-dsp".into(),
            // shared with the container games run in, as Steam itself needs it
            ns_status: "/dev/shm/steamling-neuralscale".into(),
            model: "/proc/device-tree/model".into(),
            cards: "/run/media/".into(),
            systemctl: "/usr/bin/systemctl".into(),
            steam_env: "/usr/lib/steamling/steamling-steam-env".into(),
        }
    }
}

/// The environment as os.environ keeps it: a changed name keeps its place, a new one goes last.
#[derive(Clone, Default)]
pub struct Env(Vec<(OsString, OsString)>);

impl Env {
    fn from_process() -> Env {
        Env(std::env::vars_os().collect())
    }

    fn raw(&self, key: &str) -> Option<&OsStr> {
        self.0.iter().find(|(k, _)| k.as_bytes() == key.as_bytes()).map(|(_, v)| v.as_os_str())
    }

    fn get(&self, key: &str) -> Option<String> {
        self.raw(key).map(|v| v.to_string_lossy().into_owned())
    }

    fn get_or(&self, key: &str) -> String {
        self.get(key).unwrap_or_default()
    }

    fn has(&self, key: &str) -> bool {
        self.raw(key).is_some()
    }

    fn set(&mut self, key: &str, value: impl AsRef<OsStr>) -> Result<(), String> {
        let value = value.as_ref().to_os_string();
        if value.as_bytes().contains(&0) || key.as_bytes().contains(&0) {
            return Err("embedded null byte".into());
        }
        match self.0.iter_mut().find(|(k, _)| k.as_bytes() == key.as_bytes()) {
            Some(e) => e.1 = value,
            None => self.0.push((key.into(), value)),
        }
        Ok(())
    }

    fn setdefault(&mut self, key: &str, value: impl AsRef<OsStr>) -> Result<(), String> {
        if self.has(key) {
            Ok(())
        } else {
            self.set(key, value)
        }
    }
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// st_mtime as Python's float.
fn mtime(path: &str) -> io::Result<f64> {
    let m = fs::metadata(path).at(path)?;
    Ok(m.mtime() as f64 + m.mtime_nsec() as f64 * 1e-9)
}

fn is_file(p: &str) -> bool {
    Path::new(p).is_file()
}

fn is_dir(p: &str) -> bool {
    Path::new(p).is_dir()
}

fn is_symlink(p: &str) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn lexists(p: &str) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// A pathlib path's parent, as text.
fn parent(p: &str) -> String {
    match p.rfind('/') {
        None => ".".into(),
        Some(0) => "/".into(),
        Some(i) => p[..i].into(),
    }
}

fn name_of(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// The names in a folder ending in `suffix` (Path.glob("*<suffix>")), sorted; none when it's missing.
fn glob(dir: &str, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(suffix))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names.into_iter().map(|n| py::join(dir, &n)).collect()
}

/// The ASCII digits of str.isdigit() and an int() that fits.
fn small_int(s: &str) -> Option<u64> {
    if py::isdigit(s) {
        Some(s.parse().unwrap_or(u64::MAX))
    } else {
        None
    }
}

fn pe_machine(path: &str) -> Option<u32> {
    let mut head = Vec::new();
    fs::File::open(path).ok()?.take(4096).read_to_end(&mut head).ok()?;
    let le = |a: usize, b: usize| -> u64 {
        head.get(a.min(head.len())..b.min(head.len())).unwrap_or(&[]).iter().rev().fold(0, |n, &x| (n << 8) | x as u64)
    };
    let off = le(0x3c, 0x40) as usize;
    Some(le(off.saturating_add(4), off.saturating_add(6)) as u32)
}

/// Runs a helper the way subprocess.run(capture_output=True, timeout=...) does: its output,
/// or Err with what Python would have raised.
fn run_capture(argv: &[&str], env: &[(OsString, OsString)], timeout: Duration) -> Result<Vec<u8>, String> {
    let deadline = Instant::now() + timeout;
    let mut child = Command::new(argv[0])
        .args(&argv[1..])
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: '{}'", py::errno_text(&e), argv[0]))?;
    use std::os::fd::AsRawFd;
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (mut stdout, mut open) = (Vec::new(), [true, true]);
    let timed_out = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
        format!("Command '{argv:?}' timed out after {} seconds", timeout.as_secs())
    };
    while open[0] || open[1] {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(timed_out(&mut child));
        }
        let mut fds = [
            libc::pollfd { fd: if open[0] { out.as_raw_fd() } else { -1 }, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: if open[1] { err.as_raw_fd() } else { -1 }, events: libc::POLLIN, revents: 0 },
        ];
        // SAFETY: two pollfds; a negative fd is skipped.
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, left.as_millis().min(i32::MAX as u128) as i32) } < 0 {
            continue;
        }
        let mut buf = [0u8; 8192];
        for (i, fd) in fds.iter().enumerate() {
            if fd.revents == 0 {
                continue;
            }
            let n = if i == 0 { out.read(&mut buf) } else { err.read(&mut buf) };
            match n {
                Ok(0) | Err(_) => open[i] = false,
                Ok(n) if i == 0 => stdout.extend_from_slice(&buf[..n]),
                Ok(_) => {}
            }
        }
    }
    loop {
        if child.try_wait().map_err(|e| py::errno_text(&e))?.is_some() {
            return Ok(stdout);
        }
        if Instant::now() >= deadline {
            return Err(timed_out(&mut child));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The decoded text of a helper's output, as text=True decodes it (\r\n read as \n).
fn text(out: Vec<u8>) -> Result<String, String> {
    String::from_utf8(out)
        .map(|s| s.replace("\r\n", "\n").replace('\r', "\n"))
        .map_err(|_| "'utf-8' codec can't decode the output".into())
}

pub struct Launch {
    env: Env,
    sys: Sys,
    pid: u32,
    same_drive: fn(&str, &str) -> io::Result<bool>,
    find_upscalers: fn(&str, Instant) -> Option<Upscalers>,
    logs: Option<Vec<String>>, // collected instead of printed, in tests
}

/// Whether a folder (or the nearest one of its parents that exists) is on the same drive as another.
fn same_drive(path: &str, other: &str) -> io::Result<bool> {
    let mut p = py::pathlib(path);
    while !Path::new(&p).exists() && p != parent(&p) {
        p = parent(&p);
    }
    Ok(fs::metadata(&p).at(&p)?.dev() == fs::metadata(other).at(other)?.dev())
}

/// Which filesystem a folder is on. Two microSD cards called the same are mounted in the same place,
/// and what was found out about a game on one doesn't hold on the other.
fn drive_of(path: &str) -> String {
    let Ok(path) = CString::new(path) else { return String::new() };
    let mut about = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path ends in a NUL, and `about` is only read when it was filled in.
    unsafe {
        if libc::statvfs(path.as_ptr(), about.as_mut_ptr()) != 0 {
            return String::new();
        }
        format!("{:x}", about.assume_init().f_fsid)
    }
}

/// The upscalers a game brings along.
#[derive(Clone, Default, Debug, PartialEq)]
struct Upscalers {
    dlss: bool,
    /// Where AMD's and Intel's libraries are, if there's no DLSS.
    others: Vec<String>,
    anti_cheat: bool,
}

impl Upscalers {
    /// Whether Automatic turns NeuralScale on.
    fn for_automatic(&self) -> bool {
        self.dlss || (!self.others.is_empty() && !self.anti_cheat)
    }
}

/// Looks for upscalers anywhere in the game's folder, or gives up when the time is over or the drive
/// fails. DLSS alone is enough. Linked folders aren't followed.
fn find_upscalers(root: &str, deadline: Instant) -> Option<Upscalers> {
    // a card that was pulled out says nothing about the game
    let failed = |e: &io::Error| !matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied);
    let (mut stack, mut seen, mut found) = (vec![root.to_string()], 0u64, Upscalers::default());
    while let Some(dir) = stack.pop() {
        // opening a folder is what a slow drive takes its time for
        if Instant::now() > deadline {
            return None;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if failed(&e) || dir == root => return None,
            Err(_) => continue,
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) if failed(&e) => return None,
                Err(_) => continue,
            };
            seen += 1;
            if seen % 256 == 0 && Instant::now() > deadline {
                return None;
            }
            let path = || entry.path().to_string_lossy().into_owned();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            found.anti_cheat |= NS_ANTI_CHEAT.iter().any(|a| name.starts_with(a));
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path()),
                Ok(_) if name == NS_DLSS_FILE => return Some(Upscalers { dlss: true, ..Default::default() }),
                Ok(_) if name.strip_suffix(".dll").is_some_and(|n| NS_WINE_DLLS.contains(&n)) => {
                    found.others.push(path())
                }
                _ => {}
            }
        }
    }
    found.others.sort();
    Some(found)
}

fn appid(args: &[OsString], env: &Env) -> Option<String> {
    // reaper's AppId= carries the same id for games and shortcuts; a shortcut's env has
    // SteamAppId=0 and a 64-bit SteamGameId, neither of which is the key Governor saves.
    for a in args {
        if let Some(id) = a.to_str().and_then(|a| a.strip_prefix("AppId=")).filter(|id| py::isdigit(id)) {
            return Some(id.into());
        }
    }
    for key in ["STEAM_COMPAT_APP_ID", "SteamAppId"] {
        let value = env.get_or(key);
        let value = py::strip(&value);
        if py::isdigit(value) && value != "0" {
            return Some(value.into());
        }
    }
    None
}

/// Has the drive look files up whatever their case, as Proton does for a new prefix. It has to be
/// done while the folder is empty, and not every drive can.
fn ignore_case(folder: &str) {
    const GET_FLAGS: u32 = 0x8008_6601;
    const SET_FLAGS: u32 = 0x4008_6602;
    const CASEFOLD: libc::c_int = 0x4000_0000;
    let Ok(dir) = fs::File::open(folder) else { return };
    let mut flags: libc::c_int = 0;
    // SAFETY: both take a pointer to an int, which outlives the calls.
    unsafe {
        if libc::ioctl(dir.as_raw_fd(), GET_FLAGS as _, &raw mut flags) == 0 {
            flags |= CASEFOLD;
            libc::ioctl(dir.as_raw_fd(), SET_FLAGS as _, &raw const flags);
        }
    }
}

fn is_arm(tool: Option<&str>) -> bool {
    // ARM Proton dists (arm64ec wine) ship native arm64 builtins; x86 dists don't.
    tool.is_some_and(|t| is_dir(&py::pjoin(t, "files/lib/wine/aarch64-windows")))
}

/// The settings object's own type name, for Python's error text.
fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

fn read_json(path: &str) -> Result<Value, String> {
    let bytes = fs::read(path).at(path).map_err(|e| e.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "'utf-8' codec can't decode the file".to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Python's json.dump(..., indent=indent, sort_keys=True), with its line end.
fn dump(v: &Value, indent: usize) -> String {
    py::json_dumps(v, Some(indent), true) + "\n"
}

fn ns_on(value: Option<&Value>) -> bool {
    // A Governor switch saves true; a launch option says 1.
    match value {
        Some(Value::Bool(true)) => true,
        Some(v) => matches!(py::strip(&py::str_of(v)).to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        None => false,
    }
}

fn ns_ctrl_text(backend: &str, sharpness: &str) -> String {
    // The layer re-reads this ten times a second, so Governor rewrites it when the game's
    // Upscaler or sharpness changes mid-game; an empty backend turns the upscaler off.
    let value = small_int(sharpness).filter(|&n| n <= 100).map_or(0.55, |n| n as f64 / 100.0);
    if backend.is_empty() {
        format!("enabled=0\nsharpness={value:.2}\n")
    } else {
        format!("enabled=1\nbackend={backend}\nsharpness={value:.2}\n")
    }
}

/// `^\s*(\S+) => (/\S+)` on one line of ldd's output.
fn ldd_line(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start_matches(crate::pyre::is_space);
    let end = t.find(crate::pyre::is_space).unwrap_or(t.len());
    let (name, rest) = t.split_at(end);
    let path = rest.strip_prefix(" => ")?;
    let path = &path[..path.find(crate::pyre::is_space).unwrap_or(path.len())];
    (!name.is_empty() && path.len() > 1 && path.starts_with('/')).then_some((name, path))
}

/// The `  <model>:` header lines and `DSP_LIBRARY_PATH: <dir>` lines of fastrpc's conf.d.
fn yaml_header(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("  ")?;
    if rest.chars().next().is_none_or(crate::pyre::is_space) {
        return None;
    }
    let g = rest.trim_end_matches(crate::pyre::is_space).strip_suffix(':')?;
    (!g.is_empty()).then_some(g)
}

fn yaml_dsp_path(line: &str) -> Option<&str> {
    let t = line.trim_start_matches(crate::pyre::is_space);
    if t.len() == line.len() {
        return None;
    }
    let r = t.strip_prefix("DSP_LIBRARY_PATH:")?.trim_start_matches(crate::pyre::is_space);
    let tok = &r[..r.find(crate::pyre::is_space).unwrap_or(r.len())];
    (!tok.is_empty()).then_some(tok)
}

/// Proton links a prefix's Wine builtins to absolute paths in its own lib/wine (or lib64/wine):
/// `^/.*/lib(64)?/wine/`.
fn builtin_link(target: &str) -> bool {
    target.starts_with('/')
        && ["/lib/wine/", "/lib64/wine/"]
            .iter()
            .any(|pat| target.match_indices(pat).any(|(i, _)| i >= 1 && !target[1..i].contains('\n')))
}

/// A setting's text: str(settings.get(key, "") or "").strip().
fn text_of(settings: &Map<String, Value>, key: &str) -> String {
    py::strip(&py::setting(settings.get(key))).to_string()
}

/// mesaVersion's form: an optional "arm:" or "x86:", then 25.2, 25.2.1 or 26.0.0rc1.
fn mesa_pick(value: &str) -> Option<(Option<&str>, &str)> {
    let (arch, version) = match value.split_once(':') {
        Some((a @ ("arm" | "x86"), v)) => (Some(a), v),
        Some(_) => return None,
        None => (None, value),
    };
    let b = version.as_bytes();
    if !b.first()?.is_ascii_digit() {
        return None;
    }
    let num = b.iter().take_while(|c| c.is_ascii_digit() || **c == b'.').count();
    let rest = &version[num..];
    let ok = rest.is_empty() || rest.strip_prefix("rc").is_some_and(py::isdigit);
    ok.then_some((arch, version))
}

/// A version's numbers, compared as Python compares tuples of ints.
fn version_key(v: &str) -> Vec<(usize, String)> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|d| !d.is_empty())
        .map(|d| {
            let d = d.trim_start_matches('0');
            (d.len(), d.to_string())
        })
        .collect()
}

fn key_text(k: &[(usize, String)]) -> String {
    k.iter().map(|(_, d)| if d.is_empty() { "0" } else { d }).collect::<Vec<_>>().join(".")
}

impl Launch {
    fn new(env: Env, sys: Sys) -> Launch {
        Launch { env, sys, pid: std::process::id(), same_drive, find_upscalers, logs: None }
    }

    fn log(&mut self, msg: &str) {
        match &mut self.logs {
            Some(v) => v.push(msg.to_string()),
            None => eprintln!("steamling-game-launch: {msg}"),
        }
    }

    /// Path.home().
    fn home(&self) -> String {
        let h = self.env.get("HOME").unwrap_or_else(py::passwd_home);
        let h = h.trim_end_matches('/');
        py::pathlib(if h.is_empty() { "/" } else { h })
    }

    fn cache_home(&self) -> String {
        let cache = self.env.get_or("XDG_CACHE_HOME");
        if cache.starts_with('/') {
            py::pathlib(&cache)
        } else {
            py::pjoin(&self.home(), ".cache")
        }
    }

    fn proton_dir(&self, args: &[OsString]) -> Option<String> {
        // STEAM_COMPAT_TOOL_PATHS lists every tool in the chain (runtime and Proton); the Proton
        // is the one with `files/`. argv carries the same path when the variable is missing.
        let mut candidates: Vec<String> =
            self.env.get_or("STEAM_COMPAT_TOOL_PATHS").split(':').map(String::from).collect();
        for a in args {
            let p = py::pathlib(&a.to_string_lossy());
            if matches!(name_of(&p), "proton" | "steamling-proton") {
                candidates.push(parent(&p));
            }
        }
        candidates
            .into_iter()
            .filter(|c| !c.is_empty())
            .map(|c| py::pathlib(&c))
            .find(|c| is_file(&py::pjoin(c, "proton")) && is_dir(&py::pjoin(c, "files")))
    }

    fn load_fex_contract(&self) -> Result<Value, String> {
        let contract = read_json(&self.sys.fex_profiles)?;
        let Value::Object(c) = &contract else {
            return Err(format!("'{}' object has no attribute 'get'", type_name(&contract)));
        };
        let invalid = || "invalid FEX profile contract".to_string();
        let profiles = c.get("profiles").and_then(Value::as_object).ok_or_else(invalid)?;
        if !c.get("defaults").is_some_and(Value::is_object) || !profiles.contains_key("default") {
            return Err(invalid());
        }
        if profiles.values().any(|p| !p.get("config").is_some_and(Value::is_object)) {
            return Err(invalid());
        }
        Ok(contract)
    }

    fn load_tweaks(&self, defaults: &Value) -> Result<Value, String> {
        let mut data = defaults.clone();
        let Ok(loaded) = read_json(&self.sys.tweaks) else { return Ok(data) };
        let Value::Object(loaded) = loaded else { return Ok(data) };
        if let Some(Value::Object(global)) = loaded.get("global") {
            match data.get_mut("global") {
                Some(Value::Object(g)) => g.extend(global.clone()),
                Some(other) => return Err(format!("'{}' object has no attribute 'update'", type_name(other))),
                None => return Err("'global'".into()),
            }
        }
        if let Some(games @ Value::Object(_)) = loaded.get("games") {
            data["games"] = games.clone();
        }
        Ok(data)
    }

    fn merged_settings(tweaks: &Value, game_id: Option<&str>) -> Result<Map<String, Value>, String> {
        let mut settings = match tweaks.get("global") {
            None => Map::new(),
            Some(Value::Object(g)) => g.clone(),
            Some(other) => return Err(format!("cannot convert '{}' to a dictionary", type_name(other))),
        };
        if let Some(id) = game_id {
            let games = match tweaks.get("games") {
                None => None,
                Some(Value::Object(g)) => Some(g),
                Some(other) => return Err(format!("'{}' object has no attribute 'get'", type_name(other))),
            };
            if let Some(Value::Object(game)) = games.and_then(|g| g.get(id)) {
                if game.get("enabled") == Some(&Value::Bool(true)) {
                    settings.extend(game.clone());
                }
            }
        }
        Ok(settings)
    }

    fn fex_config_dir(&self) -> String {
        // pressure-vessel shares $HOME into the container but not XDG_RUNTIME_DIR, and FEX
        // silently skips an FEX_APP_CONFIG it cannot see.
        py::pjoin(&self.cache_home(), "steamling-fex")
    }

    fn steam_fex_values(&self) -> Map<String, Value> {
        // Our FEX_APP_CONFIG stops Proton writing its own, which carried Steam's per-game TSO and
        // Multiblock (appinfo, STEAM_FEX_*) and a FEX pick made in Steam (STEAM_COMPAT_FEX_CONFIG).
        // Under the Default profile they count, read the way Proton reads them; a Governor
        // profile pick still wins over both.
        let mut values = Map::new();
        for (key, env) in [("TSOEnabled", "STEAM_FEX_TSOENABLED"), ("Multiblock", "STEAM_FEX_MULTIBLOCK")] {
            let v = self.env.get_or(env);
            if v == "0" || v == "1" {
                values.insert(key.into(), v.into());
            }
        }
        let picked = self.env.get_or("STEAM_COMPAT_FEX_CONFIG");
        if !picked.is_empty() {
            values.insert("TSOEnabled".into(), if picked.contains("TSOEnabled:1") { "1" } else { "0" }.into());
            values.insert("Multiblock".into(), if picked.contains("Multiblock:1") { "1" } else { "0" }.into());
        }
        values
    }

    fn proton_script(tool: &str) -> Option<String> {
        fs::read(py::pjoin(tool, "proton")).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// What one of the tables in Proton's script has for a game.
    fn proton_table(tool: Option<&str>, table: &str, steam_game_id: Option<&str>) -> Option<Lit> {
        let id = steam_game_id.filter(|s| !s.is_empty())?;
        let text = Self::proton_script(tool?)?;
        // Nearly every game has no entry, and the tables' keys are quoted ids, so the script is
        // only parsed when the game's id appears in it at all.
        if !text.contains(&format!("\"{id}\"")) && !text.contains(&format!("'{id}'")) {
            return None;
        }
        pylit::assigned(&text, table)?.ok()?.get(id).cloned()
    }

    fn proton_fex_overrides(tool: Option<&str>, steam_game_id: Option<&str>) -> Map<String, Value> {
        // Proton's own per-game FEX fixes (fex_application_profiles in its proton script, e.g.
        // exact x87 for The Witcher 3's setup), which went with Proton's config. Read from the
        // Proton that runs the game, so they follow its updates; only a plain dict literal is taken.
        let mut out = Map::new();
        if let Some(Lit::Dict(entry)) = Self::proton_table(tool, "fex_application_profiles", steam_game_id) {
            for (k, v) in entry {
                if let Lit::Dict(inner) = v {
                    let values: Map<String, Value> =
                        inner.iter().map(|(a, b)| (a.str(), Value::String(b.str()))).collect();
                    out.insert(k.str(), Value::Object(values));
                }
            }
        }
        out
    }

    fn relocate_steam_caches(&mut self, game_id: Option<&str>) -> Result<(), String> {
        // Steam points every per-game cache at steamapps/shadercache/<appid> on the game's own
        // drive: Mesa's shader cache, DXVK and vkd3d's, Fossilize's, and FEX's code cache, which
        // Proton turns on and which FEX derives from STEAM_COMPAT_SHADER_PATH. For a game on the
        // SD card they all write to the card while the game loads, and SD cards serve reads badly
        // with writes between them: Chrono Trigger sat waiting on the card at under 2 MB/s, with
        // FEX's cache writer stuck behind the card's journal. A game whose cache folder is on
        // another drive than home gets it on internal storage instead: STEAM_COMPAT_SHADER_PATH,
        // and every variable Steam set to a path inside it, move to
        // ~/.cache/steamling-steam-cache/<appid>. The Wine prefix (compatdata) stays put, since
        // game saves and Steam Cloud live there.
        let raw = self.env.get_or("STEAM_COMPAT_SHADER_PATH");
        let old = py::strip(&raw).trim_end_matches('/').to_string();
        if !old.starts_with('/') {
            return Ok(());
        }
        let home = self.home();
        if (self.same_drive)(&old, &home).map_err(|e| e.to_string())? {
            return Ok(());
        }
        let cache_home = self.cache_home();
        let base = py::pjoin(&cache_home, STEAM_CACHE_DIR);
        let id = game_id.unwrap_or("global");
        let target = py::pjoin(&base, id);
        py::mkdir(&target, 0o700, true, true).map_err(|e| e.to_string())?;
        // The FEX cache an earlier build kept apart moves in, where FEX now looks for it.
        let old_fex = py::pjoin(&cache_home, OLD_FEX_CACHE_DIR);
        let legacy = py::pjoin(&py::pjoin(&old_fex, id), "DiskCache");
        let moved = py::pjoin(&target, "fex-emu/DiskCache");
        if is_dir(&legacy) && !Path::new(&moved).exists() {
            py::mkdir(&py::pjoin(&target, "fex-emu"), 0o777, false, true).map_err(|e| e.to_string())?;
            fs::rename(&legacy, &moved).map_err(|e| py::oserr(e, &legacy, Some(&moved)).to_string())?;
        }
        // The folder's time is when the game last ran; FEX alone lets its cache reach 1 GB, so
        // the caches of games not run for a while go.
        py::touch_times(&target).map_err(|e| e.to_string())?;
        let cutoff = now() - STEAM_CACHE_KEEP_DAYS * 86400.0;
        for folder in [&base, &old_fex] {
            let Ok(entries) = fs::read_dir(folder) else { continue };
            for e in entries.flatten() {
                let entry = py::pjoin(folder, &e.file_name().to_string_lossy());
                if entry != target && is_dir(&entry) && mtime(&entry).is_ok_and(|m| m < cutoff) {
                    let _ = py::rmtree(&entry);
                }
            }
        }
        let (old, new) = (old.as_bytes(), target.as_bytes());
        for (_, value) in self.env.0.iter_mut() {
            let v = value.as_bytes();
            if v == old || (v.starts_with(old) && v.get(old.len()) == Some(&b'/')) {
                let mut rewritten = new.to_vec();
                rewritten.extend_from_slice(&v[old.len()..]);
                *value = OsString::from_vec(rewritten);
            }
        }
        Ok(())
    }

    /// A game on a microSD card whose Windows folder is on the handheld (cardprefix.rs): when it
    /// closes, its saves go to the card. That can't happen in here. Steam takes the game for running
    /// as long as anything it started does.
    fn copy_saves_after(&mut self, game_id: Option<&str>) -> Result<(), String> {
        let compat = self.env.get_or("STEAM_COMPAT_DATA_PATH");
        let compat = py::strip(&compat);
        let Some(id) = game_id.filter(|_| compat.starts_with(&self.sys.cards)) else { return Ok(()) };
        if is_symlink(compat) || !(self.same_drive)(compat, &self.home()).map_err(|e| e.to_string())? {
            return Ok(());
        }
        self.start_unit(&format!("steamling-card-saves@{id}.service"))
    }

    fn start_unit(&self, unit: &str) -> Result<(), String> {
        let runtime = self.env.get_or("XDG_RUNTIME_DIR");
        // nothing else of Steam's: systemctl would load its libraries
        let env = [("PATH", "/usr/bin:/bin"), ("XDG_RUNTIME_DIR", runtime.as_str())].map(|(k, v)| (k.into(), v.into()));
        let start = [self.sys.systemctl.as_str(), "--user", "start", "--no-block", unit];
        run_capture(&start, &env, Duration::from_secs(3)).map(drop)
    }

    fn apply_fex(
        &mut self,
        settings: &Map<String, Value>,
        game_id: Option<&str>,
        profiles: &Map<String, Value>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        let (profile, is_default) = match settings.get("fexProfile") {
            Some(Value::String(id)) if profiles.contains_key(id) => (&profiles[id], id == "default"),
            _ => (&profiles["default"], true),
        };
        // Valve's FEX compat tool (x86 tools, native x86 games) reads this string; Steam exports it
        // empty, so empty counts as unset. "default" equals Valve's own defaults: nothing to say.
        let steam = py::setting(profile.get("steam"));
        if !steam.is_empty() && !is_default && self.env.get_or("STEAM_COMPAT_FEX_CONFIG").is_empty() {
            self.env.set("STEAM_COMPAT_FEX_CONFIG", &steam)?;
        }
        // What goes to FEX from here outranks its own files for single games (exact x87 for Assassin's
        // Creed, say), so a value that the FEX it goes to has anyway stays out.
        let arm = is_arm(tool);
        let theirs = match tool {
            Some(t) if arm => py::pjoin(t, "files/share/fex-emu/Config.json"),
            _ => self.sys.fex_config.clone(),
        };
        let theirs = read_json(&theirs).unwrap_or_default();
        let mut cfg = profile["config"].as_object().cloned().unwrap_or_default();
        cfg.retain(|k, v| theirs["Config"].get(k) != Some(v));
        if !arm {
            // Valve's FEX reads Steam's values by itself.
            if is_default && tool.is_some() {
                cfg.extend(self.steam_fex_values());
            }
            // The system's FEX and Valve's each have files of their own, and both read this. Valve's
            // knows nothing of split locks.
            cfg.insert("StrictInProcessSplitLocks".into(), "1".into());
            for (key, value) in &cfg {
                self.env.setdefault(&format!("FEX_{}", key.to_uppercase()), py::setting(Some(value)))?;
            }
            return Ok(());
        }
        // Proton points its FEX at its own share/fex-emu (FEX_APP_CONFIG_LOCATION), whose
        // Config.json holds Valve's tuning for ARM Proton, a 500-instruction block limit among
        // it, and this file is layered over that. So it carries only what we decide: the
        // profile, Steam's per-game values and Proton's per-game overrides. Copying the system
        // FEX config in as well, as this used to, overrode that tuning with FEX's generic
        // defaults in every game.
        if is_default {
            cfg.extend(self.steam_fex_values());
        }
        // Proton's own file lets FEX log into the Proton log when one is being written.
        if !matches!(self.env.get_or("PROTON_LOG").as_str(), "" | "0") {
            cfg.insert("SilentLog".into(), "0".into());
        }
        if self.env.has("FEX_APP_CONFIG") {
            return Ok(()); // the user has a file of their own
        }
        let sid = self.env.get("SteamGameId").filter(|s| !s.is_empty()).or(game_id.map(String::from));
        let overrides = Self::proton_fex_overrides(tool, sid.as_deref());
        let mut config = Map::new();
        config.insert("Config".into(), Value::Object(cfg));
        if !overrides.is_empty() {
            config.insert("AppOverrides".into(), Value::Object(overrides));
        }
        let dir = self.fex_config_dir();
        py::mkdir(&dir, 0o700, true, true).map_err(|e| e.to_string())?;
        // Each launch writes <game>.<pid>.json and FEX re-reads it in every process the game
        // starts, so a file goes only once the launch that wrote it is gone; a session running
        // past a day used to lose its config for anything it started after that.
        for old in glob(&dir, ".json") {
            let name = name_of(&old);
            let stem = match name.rfind('.') {
                Some(i) if i > 0 => &name[..i],
                _ => name,
            };
            let pid = stem.rsplit('.').next().unwrap_or(stem);
            let alive = py::isdigit(pid) && Path::new(&format!("/proc/{pid}")).exists();
            if !alive && mtime(&old).is_ok_and(|m| m < now() - 3600.0) {
                let _ = fs::remove_file(&old);
            }
        }
        let name = format!("{}.{}.json", game_id.unwrap_or("global"), self.pid);
        let target = py::join(&dir, &name);
        let tmp = py::join(&dir, &format!(".{name}.tmp"));
        let written = fs::write(&tmp, dump(&Value::Object(config), 2))
            .at(&tmp)
            .and_then(|()| fs::rename(&tmp, &target).map_err(|e| py::oserr(e, &tmp, Some(&target))));
        let _ = py::unlink_missing_ok(&tmp);
        written.map_err(|e| e.to_string())?;
        self.env.set("FEX_APP_CONFIG", &target)
    }

    fn apply_x86_code_cache(&mut self, tool: Option<&str>) -> Result<(), String> {
        // An x86 Proton runs under the system's FEX, whose code cache is off, so each launch
        // translated the whole game and Wine again and hitched wherever new code came up. Valve's
        // FEX, for ARM Proton and native x86 games, keeps its translations; this does the same,
        // with one cache per game among Steam's others: FEX reads a cache's index whenever a
        // process starts, so one for everything would slow every small x86 program down. FEX
        // deletes folders it doesn't know beside its own, so the cache has a folder to itself,
        // and the path has to end in a slash. FEX_DISKCACHE=0 in a game's launch options wins.
        let shaders = self.env.get_or("STEAM_COMPAT_SHADER_PATH");
        let shaders = py::strip(&shaders).trim_end_matches('/').to_string();
        if tool.is_none() || is_arm(tool) || !shaders.starts_with('/') {
            return Ok(());
        }
        self.env.setdefault("FEX_DISKCACHE", "1")?;
        self.env.setdefault("FEX_DISKCACHEPATH", format!("{shaders}/fex-x86/"))
    }

    fn apply_installer(&mut self, args: &[OsString], game_id: Option<&str>, tool: Option<&str>) -> Result<(), String> {
        // Installers made with Inno Setup, as all of GOG's are, copy memory through the x87
        // registers. With reduced precision the copies lose bits, and the installer stops at a path
        // it can't find. GE-Proton looks for them too, but only when it's an ARM one, and Valve's
        // Proton doesn't. Only a game that was added to Steam by hand can be one, and Steam gives
        // those the upper half of its ids. The installer hands the setting on to its second half.
        if tool.is_none() || !game_id.and_then(small_int).is_some_and(|id| id > i32::MAX as u64) {
            return Ok(());
        }
        let exe = args.iter().map(|a| a.to_string_lossy()).find(|a| a.to_lowercase().ends_with(".exe"));
        let mut head = Vec::new();
        let Some(Ok(file)) = exe.map(|e| fs::File::open(&*e)) else { return Ok(()) };
        file.take(4 << 20).read_to_end(&mut head).map_err(|e| e.to_string())?;
        // The first is in anything since 5.1.5, and older ones have their mark at the start.
        if head.windows(6).any(|w| w == b"rDlPtS") || head.get(0x30..0x34) == Some(b"Inno") {
            self.env.setdefault("FEX_X87REDUCEDPRECISION", "0")?;
        }
        Ok(())
    }

    fn apply_audio_latency(&mut self, settings: &Map<String, Value>) -> Result<(), String> {
        // winepulse honors PULSE_LATENCY_MSEC: a bigger buffer absorbs FEX-translated mixer
        // overruns at the cost of latency, hence per-game rather than global.
        let value = text_of(settings, "audioLatency");
        if small_int(&value).is_some_and(|n| (10..=500).contains(&n)) && !self.env.has("PULSE_LATENCY_MSEC") {
            self.env.set("PULSE_LATENCY_MSEC", &value)?;
        }
        Ok(())
    }

    fn apply_mesa_version(&mut self, settings: &Map<String, Value>, tool: Option<&str>) -> Result<(), String> {
        // Per-game Turnip pick: a SERIES value ("25.2") resolves to the installed point release
        // for the Proton's arch (ARM Proton = native ARM Vulkan stack -> vk-arm; x86 Proton loads
        // an x86 driver under FEX -> vk-x86). VK_DRIVER_FILES replaces ICD enumeration, so a
        // wrong-arch icd would strand the game driverless: any miss skips with a note.
        let value = text_of(settings, "mesaVersion");
        let Some((arch, version)) = mesa_pick(&value) else { return Ok(()) };
        if tool.is_none() {
            return Ok(());
        }
        let flavor = if is_arm(tool) { "arm" } else { "x86" };
        if arch.is_some_and(|a| a != flavor) {
            self.log(&format!(
                "mesa pick {value} is {} but this Proton is {flavor}, using default driver",
                arch.unwrap()
            ));
            return Ok(());
        }
        let base = if flavor == "arm" { self.sys.turnip_arm.clone() } else { self.sys.turnip_x86.clone() };
        let base_name = name_of(&base).to_string();
        let mut installed: Vec<String> = fs::read_dir(&base)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| is_file(&py::join(&base, &format!("{n}/icd.json"))))
                    .collect()
            })
            .unwrap_or_default();
        installed.sort();
        let mut candidates: Vec<&String> =
            installed.iter().filter(|n| *n == version || n.starts_with(&format!("{version}."))).collect();
        if candidates.is_empty() {
            // A pin to a series that is no longer shipped takes the oldest release series newer
            // than it, the nearest to what was picked, rather than jumping all the way to the
            // system driver. Never a main snapshot or a release candidate: nobody picked those.
            let series_of = |v: &str| version_key(v).into_iter().take(2).collect::<Vec<_>>();
            let want = series_of(version);
            let newer: Vec<&String> = installed
                .iter()
                .filter(|n| series_of(n) > want && n.bytes().all(|b| b.is_ascii_digit() || b == b'.') && !n.is_empty())
                .collect();
            let Some(series) = newer.iter().map(|n| series_of(n)).min() else {
                self.log(&format!("no {base_name} turnip payload for mesa {version}, using default driver"));
                return Ok(());
            };
            candidates = newer.into_iter().filter(|n| series_of(n) == series).collect();
            self.log(&format!(
                "no {base_name} turnip payload for mesa {version} any more, using the nearest newer series {}",
                key_text(&series)
            ));
        }
        // max() keeps the first of equal keys
        let picked = candidates.iter().fold(None::<&String>, |best, n| match best {
            Some(b) if version_key(n) <= version_key(b) => Some(b),
            _ => Some(n),
        });
        let picked = picked.unwrap().clone();
        // The x86 drivers live only in the FEX image (the host catalog holds just their
        // icd.json), in and out of the container alike, so its list is what can load.
        if flavor == "x86" {
            let embedded = fs::read_to_string(&self.sys.container_vk_list).unwrap_or_default();
            if !embedded.split(crate::pyre::is_space).any(|n| n == picked) {
                self.log(&format!("mesa {picked} is not embedded in the FEX rootfs image, using default driver"));
                return Ok(());
            }
        }
        let icd = py::pjoin(&base, &format!("{picked}/icd.json"));
        if !self.env.has("VK_DRIVER_FILES") && !self.env.has("VK_ICD_FILENAMES") {
            self.env.set("VK_DRIVER_FILES", &icd)?;
            self.env.set("VK_ICD_FILENAMES", &icd)?;
        }
        Ok(())
    }

    fn apply_game_modes(&mut self, settings: &Map<String, Value>, game_id: Option<&str>) -> Result<(), String> {
        // Per-game fan curve / CPU scheduler, tagged with our pid: the launch chain execs in
        // place, so the pid lives for the whole session and a dead pid reverts the pick with no
        // cleanup. "-" = field not overridden. Governor changes the picks while the game runs, and
        // goes by the appid at the end, so the line is written without any picks too.
        let fan = text_of(settings, "fanMode");
        let lavd = text_of(settings, "lavdMode");
        let fan = if FAN_MODES.contains(&fan.as_str()) { fan.as_str() } else { "-" };
        let lavd = if LAVD_MODES.contains(&lavd.as_str()) { lavd.as_str() } else { "-" };
        if fan == "-" && lavd == "-" {
            // but not over those of another game that's still running
            let other = fs::read_to_string(&self.sys.game_mode).unwrap_or_default();
            let pid = other.split_whitespace().next().unwrap_or("");
            if py::isdigit(pid) && Path::new("/proc").join(pid).exists() {
                return Ok(());
            }
        }
        let line = format!("{} {fan} {lavd} {}\n", self.pid, game_id.unwrap_or("-"));
        if let Err(e) = fs::write(&self.sys.game_mode, line).at(&self.sys.game_mode.clone()) {
            self.log(&format!("failed to write game mode override: {e}"));
        }
        Ok(())
    }

    fn pin_defaults(&self) -> Result<Map<String, Value>, String> {
        let env = [(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
        let Ok(out) =
            run_capture(&["/bin/sh", "-c", ". \"$0\"; env", &self.sys.steam_env], &env, Duration::from_secs(5))
        else {
            return Ok(Map::new());
        };
        let mut found = Map::new();
        for line in py::splitlines(&text(out)?) {
            let (k, v) = line.split_once('=').unwrap_or((line, ""));
            if PIN_KEYS.contains(&k) {
                found.insert(k.into(), v.into());
            }
        }
        Ok(found)
    }

    fn apply_env_vars(&mut self, settings: &Map<String, Value>) -> Result<(), String> {
        // Free-form per-game env ("Environment Variables" tweak). shlex so quoted values with
        // spaces survive. Launch options win; we only fill in unset, except over our own pin
        // defaults. The other tweaks come after it and give way to it in turn.
        let Some(Value::String(raw)) = settings.get("envVars") else { return Ok(()) };
        if py::strip(raw).is_empty() {
            return Ok(());
        }
        let Ok(tokens) = py::shlex_split(raw) else { return Ok(()) };
        let defaults = if tokens.iter().any(|t| PIN_KEYS.contains(&t.split('=').next().unwrap_or(""))) {
            self.pin_defaults()?
        } else {
            Map::new()
        };
        for token in &tokens {
            let Some((key, value)) = token.split_once('=') else { continue };
            if !py::is_identifier(key) {
                continue;
            }
            if defaults.get(key).and_then(Value::as_str).is_some_and(|d| self.env.get(key).as_deref() == Some(d)) {
                self.env.set(key, value)?;
            } else {
                self.env.setdefault(key, value)?;
            }
        }
        Ok(())
    }

    /// Which cores Wine tells a game about. Proton goes by PROTON_CPU_TOPOLOGY before anything else,
    /// and that's always set, to the cores a game is pinned to. So what comes after it in Proton is
    /// done here: a WINE_CPU_TOPOLOGY of the user's own, and the list of old games that don't start,
    /// or crash, with more than so many cores. Those get the fastest ones, which come last.
    fn apply_cpu_topology(&mut self, tool: Option<&str>) -> Result<(), String> {
        let (wine, proton) = (self.env.get("WINE_CPU_TOPOLOGY"), self.env.get_or("PROTON_CPU_TOPOLOGY"));
        let game = self.env.get("SteamGameId");
        let limit = Self::proton_table(tool, "default_cpu_limit", game.as_deref())
            .and_then(|n| n.str().parse::<usize>().ok())
            .filter(|n| *n > 0);
        let own = wine.filter(|w| *w != proton);
        if tool.is_none() || (own.is_none() && limit.is_none()) {
            return Ok(());
        }
        if self.pin_defaults()?.get("PROTON_CPU_TOPOLOGY").and_then(Value::as_str) != Some(&proton) {
            return Ok(()); // the user's own
        }
        let cores: Vec<&str> = proton.split_once(':').map_or(Vec::new(), |(_, c)| c.split(',').collect());
        let topology = match (own, limit) {
            (Some(own), _) => own,
            (None, Some(n)) if n < cores.len() => format!("{n}:{}", cores[cores.len() - n..].join(",")),
            _ => return Ok(()),
        };
        self.env.set("WINE_CPU_TOPOLOGY", &topology)?;
        self.env.set("PROTON_CPU_TOPOLOGY", &topology)
    }

    fn graphics_level(&self, settings: &Map<String, Value>) -> Option<Level> {
        let pick = self.env.get("STEAMLING_GRAPHICS").unwrap_or_else(|| text_of(settings, "lowerGraphics"));
        Level::of(&py::strip(&pick).to_lowercase())
    }

    /// The part of Lower Graphics that NeuralScale does, for a game with an upscaler or without. It
    /// runs after apply_upscaler, which would take the "off" here for the user's.
    fn apply_low_graphics_layer(&mut self, settings: &Map<String, Value>, tool: Option<&str>) -> Result<(), String> {
        let layer = if is_arm(tool) { &self.sys.ns_layer_arm } else { &self.sys.ns_layer_x86 };
        let Some(level) = self.graphics_level(settings).filter(|_| tool.is_some() && is_file(layer)) else {
            return Ok(());
        };
        let (textures, render) = lowgraphics::neuralscale(level);
        self.env.setdefault("NEURALSCALE_TEXTURES", textures)?;
        self.env.setdefault("NEURALSCALE_RENDER", render)?;
        self.env.setdefault("NEURALSCALE_VRAM_MB", lowgraphics::VRAM_MB)?;
        if !self.ns_load_layer()? {
            self.env.set("NEURALSCALE", "off")?;
        }
        Ok(())
    }

    /// Has the game load NeuralScale's Vulkan layer. True if it did already.
    fn ns_load_layer(&mut self) -> Result<bool, String> {
        let mut layers: Vec<String> =
            self.env.get_or("VK_INSTANCE_LAYERS").split(':').filter(|x| !x.is_empty()).map(String::from).collect();
        if layers.iter().any(|l| l == NS_LAYER) {
            return Ok(true);
        }
        layers.push(NS_LAYER.into());
        self.env.set("VK_INSTANCE_LAYERS", layers.join(":"))?;
        Ok(false)
    }

    /// Governor's Lower Graphics, or the launch option STEAMLING_GRAPHICS=low, lowest or off. Runs
    /// after apply_env_vars, so what the user set for DXVK and vkd3d-proton is known and wins.
    fn apply_low_graphics(&mut self, settings: &Map<String, Value>, tool: Option<&str>) -> Result<(), String> {
        if tool.is_none() {
            return Ok(());
        }
        let level = self.graphics_level(settings);
        let (compat, install) =
            (self.env.get_or("STEAM_COMPAT_DATA_PATH"), self.env.get_or("STEAM_COMPAT_INSTALL_PATH"));
        let (compat, install) = (Path::new(&compat), Path::new(&install));
        if compat.is_absolute() && (level.is_none() || install.is_absolute()) {
            match lowgraphics::unreal(compat, install, level) {
                Ok(Some(said)) => self.log(&format!("graphics: {said}")),
                Ok(None) => {}
                Err(e) => self.log(&format!("graphics: the game's Engine.ini can't be changed: {e}")),
            }
        }
        let Some(level) = level else { return Ok(()) };
        // The last one of a kind counts, so the user's own go after these.
        let own = self.env.get_or("DXVK_CONFIG");
        let ours = lowgraphics::dxvk(level);
        self.env.set("DXVK_CONFIG", if own.is_empty() { ours.into() } else { format!("{ours};{own}") })?;
        // No ray tracing in Direct3D 12 games: the Adreno has it, far too slow to be of use.
        let own = self.env.get_or("VKD3D_CONFIG");
        if !own.contains("dxr") {
            self.env.set("VKD3D_CONFIG", if own.is_empty() { "nodxr".into() } else { format!("{own},nodxr") })?;
        }
        // Final Fantasy VII Remake only reads Engine.ini with FFVIIHook, a mod that comes in as this
        // DLL. Wine would take its own instead.
        if install.join("End/Binaries/Win64/xinput1_3.dll").is_file() {
            self.override_dll("xinput1_3", "n,b")?;
        }
        Ok(())
    }

    /// Unless the user says something about it.
    fn override_dll(&mut self, name: &str, how: &str) -> Result<(), String> {
        let overrides = self.env.get_or("WINEDLLOVERRIDES");
        if overrides.contains(name) {
            return Ok(());
        }
        let sep = if overrides.is_empty() { "" } else { ";" };
        self.env.set("WINEDLLOVERRIDES", format!("{overrides}{sep}{name}={how}"))
    }

    /// Where the Windows program is in Steam's command line: after Proton and what it's to do.
    fn windows_program(args: &[OsString]) -> Option<usize> {
        let proton = args.iter().position(|a| {
            let a = a.to_string_lossy();
            a.contains('/') && matches!(name_of(&a), "proton" | "steamling-proton")
        })?;
        (args.len() > proton + 2).then_some(proton + 2)
    }

    /// What some games need that no Proton does for them.
    fn apply_game_fixes(
        &mut self,
        args: &mut Vec<OsString>,
        game_id: Option<&str>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        let off = self.env.get("STEAMLING_GAME_FIXES").is_some_and(|v| matches!(py::strip(&v), "0" | "off"));
        if off {
            self.env.setdefault("PROTON_GAME_FIXES", "0")?; // Armada Proton has a few of its own
        }
        let Some(at) = Self::windows_program(args).filter(|_| tool.is_some() && !off) else { return Ok(()) };
        let eac = self.env.get_or("PROTON_EAC_RUNTIME");
        match gamefixes::past_launcher(Path::new(&args[at]), &args[at + 1..], is_arm(tool), Path::new(&eac)) {
            Some(Ok((game, rest))) => {
                self.log(&format!("starting {} without its launcher, which doesn't work here", game.display()));
                args.truncate(at);
                args.push(game.into());
                args.extend(rest);
            }
            Some(Err(why)) => self.log(&format!("the game's launcher doesn't work here, but {why}")),
            None => {}
        }
        let program = name_of(&args[at].to_string_lossy()).to_lowercase();
        let install = self.env.get_or("STEAM_COMPAT_INSTALL_PATH");
        let fixes = gamefixes::of(game_id.unwrap_or(""), &program, Path::new(&install));
        for (key, value) in fixes.env {
            self.env.setdefault(key, value)?;
        }
        for (name, how) in fixes.dlls {
            self.override_dll(name, how)?;
        }
        if let Some((more, unless)) = fixes.args {
            if !args[at..].iter().any(|a| unless.iter().any(|u| a == u)) {
                args.extend(more.iter().map(OsString::from));
            }
        }
        Ok(())
    }

    /// What Proton does for every game without being asked, and nobody needs here.
    fn apply_proton_extras(&mut self, settings: &Map<String, Value>) -> Result<(), String> {
        // Proton starts xalia (gamepad UI helper) for every game, costing CPU inside the pinned
        // tree. Runs after apply_env_vars so launch options and envVars win.
        if !self.env.has("PROTON_USE_XALIA") && settings.get("disableXalia") != Some(&Value::Bool(false)) {
            self.env.set("PROTON_USE_XALIA", "0")?;
        }
        // Proton-CachyOS downloads AMD's FSR 4 driver library into the prefix of every game, and
        // reads all of it at every start. It's of no use without a Radeon.
        self.env.setdefault("PROTON_FSR4_UPGRADE", "0")?;
        // Armada Proton asks Vulkan about the GPU at every start, to put an older DXVK on the ones
        // that can't run the current one. The Adreno 740 can.
        self.env.setdefault("PROTON_DXVK_SAREK", "0")
    }

    fn ns_cache_dir(&self) -> String {
        py::pjoin(&self.cache_home(), "steamling-neuralscale")
    }

    /// The QNN runtime runs to ~100 MB, so a file already copied is left alone.
    fn ns_copy(src: &str, dst: &str) -> io::Result<()> {
        if let (Ok(a), Ok(b)) = (fs::metadata(src), fs::metadata(dst)) {
            let secs = |m: &fs::Metadata| (m.mtime() as f64 + m.mtime_nsec() as f64 * 1e-9).trunc();
            if a.len() == b.len() && secs(&a) == secs(&b) {
                return Ok(());
            }
        }
        // Moved into place whole: a game that's still running may have the old one loaded, and writing
        // into that would crash it.
        let tmp = format!("{dst}.{}.tmp", std::process::id());
        let copied =
            py::copy2(src, &tmp).and_then(|()| fs::rename(&tmp, dst).map_err(|e| py::oserr(e, &tmp, Some(dst))));
        if copied.is_err() {
            let _ = py::unlink_missing_ok(&tmp);
        }
        copied
    }

    fn ns_stage_assets(&mut self, base: &str) -> Result<String, String> {
        // The layer saves its network for the NPU next to the assets, and the game's container
        // can't see /usr/share, so it gets a copy under the cache dir (shared into the container
        // like $HOME), one per package version.
        let vfile = py::pjoin(&self.sys.ns_data, "VERSION");
        let version = py::strip(&fs::read_to_string(&vfile).at(&vfile).map_err(|e| e.to_string())?).to_string();
        let target = py::pjoin(base, &version);
        if !is_file(&py::pjoin(&target, ".complete")) {
            let tmp = py::pjoin(base, &format!(".{version}.{}", self.pid));
            let _ = py::rmtree(&tmp);
            py::copytree(&self.sys.ns_data, &tmp, &["dll", "wine"], py::copy2, false).map_err(|e| e.to_string())?;
            py::touch(&py::pjoin(&tmp, ".complete")).map_err(|e| e.to_string())?;
            // A copy cut short (no .complete) goes. If another game's launch finished the same
            // copy meanwhile, its folder stays, since that game may be using it already, and ours
            // goes.
            if is_dir(&target) && !is_file(&py::pjoin(&target, ".complete")) {
                let _ = py::rmtree(&target);
            }
            if fs::rename(&tmp, &target).is_err() {
                let _ = py::rmtree(&tmp);
            }
        }
        py::touch_times(&target).map_err(|e| e.to_string())?;
        // An older version goes once no game has started on it for a day, so a game still
        // running on it keeps its files. The folders beside the versions stay, the Detailed
        // Log's among them.
        for e in fs::read_dir(base).at(base).map_err(|e| e.to_string())?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let old = py::pjoin(base, &name);
            if is_dir(&old)
                && name != version
                && !NS_CACHE_KEEP.contains(&name.as_str())
                && mtime(&old).map_err(|e| e.to_string())? < now() - 86400.0
            {
                let _ = py::rmtree(&old);
            }
        }
        Ok(target)
    }

    /// The layer rewrites its status four times a second, so that's kept in memory, where it can't
    /// keep the storage awake. A link stays where Governor and the overlay look for it.
    fn ns_status_dir(&self, base: &str) -> io::Result<String> {
        let link = py::join(base, "status");
        let memory = &self.sys.ns_status;
        let linked = py::mkdir(memory, 0o755, false, true).and_then(|()| {
            if fs::read_link(&link).is_ok_and(|to| to.as_os_str() == memory.as_str()) {
                return Ok(());
            }
            // it used to be a folder
            let _ = if is_symlink(&link) { fs::remove_file(&link) } else { py::rmtree(&link) };
            std::os::unix::fs::symlink(memory, &link)
        });
        if linked.is_ok() {
            return Ok(memory.clone());
        }
        py::mkdir(&link, 0o777, false, true)?;
        Ok(link)
    }

    fn ns_place_dlls(&mut self, on: bool) -> Result<(), String> {
        // The NGX core bridge goes into the prefix's system32, where games look for DLSS. A
        // marker lists what we put there, so turning the upscaler off takes away only our files.
        let compat = self.env.get_or("STEAM_COMPAT_DATA_PATH");
        let compat = py::strip(&compat);
        if compat.is_empty() {
            return Ok(());
        }
        let system32 = py::pjoin(compat, "pfx/drive_c/windows/system32");
        let marker = py::join(&system32, NS_PREFIX_MARKER);
        let err = |e: io::Error| e.to_string();
        if !on {
            if is_file(&marker) {
                let listed = fs::read_to_string(&marker).at(&marker).map_err(err)?;
                for name in listed.split(crate::pyre::is_space).filter(|n| NS_PREFIX_DLLS.contains(n)) {
                    py::unlink_missing_ok(&py::join(&system32, name)).map_err(err)?;
                }
                fs::remove_file(&marker).at(&marker).map_err(err)?;
            }
            return Ok(());
        }
        // On a game's first launch Proton has yet to make the prefix. It only fills in what isn't
        // there, so the folder can be made ahead of it. Steam may have put saves from its cloud in
        // already. A Windows folder that's half made is left to Proton.
        if !is_dir(&system32) {
            let drive = py::pjoin(compat, "pfx/drive_c");
            if !is_dir(compat) || lexists(&py::join(&drive, "windows")) {
                return Ok(());
            }
            if !lexists(&drive) {
                py::mkdir(&drive, 0o777, true, true).map_err(err)?;
                ignore_case(&drive);
            }
            py::mkdir(&system32, 0o777, true, true).map_err(err)?;
        }
        let mut placed = Vec::new();
        for name in NS_PREFIX_DLLS {
            let src = py::pjoin(&self.sys.ns_data, &format!("dll/{name}"));
            let dst = py::join(&system32, name);
            if !is_file(&src) {
                continue;
            }
            if is_symlink(&dst)
                || !is_file(&dst)
                || fs::read(&dst).at(&dst).map_err(err)? != fs::read(&src).at(&src).map_err(err)?
            {
                py::unlink_missing_ok(&dst).map_err(err)?;
                py::copyfile(&src, &dst).map_err(err)?;
            }
            placed.push(name);
        }
        // The folder may be on a microSD card, where every write holds up what the game reads.
        let list = placed.join("\n") + "\n";
        if fs::read_to_string(&marker).is_ok_and(|now| now == list) {
            return Ok(());
        }
        fs::write(&marker, list).at(&marker).map_err(err)
    }

    fn ns_trust_cert(&self) -> Result<(), String> {
        // NVIDIA's NGX loader is linked into every DLSS game, and before it loads the core
        // (our nvngx.dll) it checks the file carries an NVIDIA signature. One without is turned away,
        // and DLSS never starts. Our bridge is signed at build time with a certificate of our own
        // that names NVIDIA Corporation. A loader may also ask whether that certificate is trusted, so
        // the game's prefix gets to trust it. Both the signing and this trust stay inside the user's
        // own prefix and cover only our own code; the loader never sees a real NVIDIA binary. The
        // thumbprint and a ready-to-merge registry fragment ship beside the bridge.
        let sha1 = fs::read_to_string(py::pjoin(&self.sys.ns_data, "ngx-ca.sha1"));
        let frag = fs::read_to_string(py::pjoin(&self.sys.ns_data, "ngx-ca.reg"));
        let (Ok(sha1), Ok(frag)) = (sha1, frag) else { return Ok(()) };
        let sha1 = py::strip(&sha1);
        if sha1.is_empty() || frag.is_empty() {
            return Ok(());
        }
        let compat = self.env.get_or("STEAM_COMPAT_DATA_PATH");
        let compat = py::strip(&compat);
        if compat.is_empty() {
            return Ok(());
        }
        // On a game's first launch Proton has yet to make system.reg, so the cert goes in on the next
        // one. The loaders seen so far only want the signature to be there, and take the bridge on
        // the first launch as well. Wine reads system.reg once at launch, before the game runs, so
        // appending here reaches the game on this same launch.
        let sysreg = py::pjoin(compat, "pfx/system.reg");
        if !is_file(&sysreg) {
            return Ok(());
        }
        let err = |e: io::Error| e.to_string();
        let current = fs::read_to_string(&sysreg).at(&sysreg).map_err(err)?;
        if current.contains(sha1) {
            return Ok(());
        }
        let mut text = current;
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push('\n');
        text.push_str(&frag);
        if !text.ends_with('\n') {
            text.push('\n');
        }
        // Rewrite in one atomic step so a stop midway can't leave system.reg half-written.
        let tmp = format!("{sysreg}.steamling.{}", self.pid);
        fs::write(&tmp, text).at(&tmp).map_err(err)?;
        fs::rename(&tmp, &sysreg).map_err(|e| py::oserr(e, &tmp, Some(&sysreg)).to_string())
    }

    fn ns_device_dsp_dir(&self) -> Result<Option<String>, String> {
        // fastrpc's conf.d names this model's DSP runtime folder (DSP_LIBRARY_PATH).
        let Ok(raw) = fs::read(&self.sys.model) else { return Ok(None) };
        let model = String::from_utf8_lossy(&raw);
        let model = py::strip(model.trim_matches('\0')).to_string();
        for conf in glob(&py::pjoin(&self.sys.ns_dsp_base, "conf.d"), ".yaml") {
            let text = String::from_utf8_lossy(&fs::read(&conf).at(&conf).map_err(|e| e.to_string())?).into_owned();
            let mut current: Option<String> = None;
            for line in py::splitlines(&text) {
                if let Some(h) = yaml_header(line) {
                    current = Some(py::strip(h).trim_matches('"').to_string());
                    continue;
                }
                if let Some(dir) = yaml_dsp_path(line) {
                    if current.as_deref() == Some(model.as_str()) {
                        return Ok(Some(py::pjoin(&py::pjoin(&self.sys.ns_dsp_base, dir), "cdsp")));
                    }
                }
            }
        }
        Ok(None)
    }

    fn ns_stage_npu(&mut self, target: &str) -> Result<(), String> {
        // Everything the NPU path needs inside the game's container, which has none of it: the
        // QNN runtime you supply (libraries in ~/.local/share/neuralscale/qnn, skels in its
        // adsp/), the host's libcdsprpc with the libraries it links, and this model's cDSP
        // runtime. The layer looks for the first in npu/ and for the second in npu/host/. The
        // v73 skel is the part that runs on the compute DSP, and nothing works without it
        // (Governor checks the same files before it offers the NPU).
        let qnn = py::pjoin(&self.home(), ".local/share/neuralscale/qnn");
        let cdsprpc = self.sys.ns_cdsprpc.clone();
        if !is_file(&cdsprpc)
            || !is_file(&py::join(&qnn, "libQnnHtp.so"))
            || !is_file(&py::join(&qnn, "adsp/libQnnHtpV73Skel.so"))
        {
            self.log("upscaler: the NPU needs fastrpc, and a QNN runtime with its adsp/libQnnHtpV73Skel.so in ~/.local/share/neuralscale/qnn");
            return Ok(());
        }
        let err = |e: io::Error| e.to_string();
        // Refreshed in place rather than wiped every launch: a game already running loads from
        // here, and the copies only change when the runtime, fastrpc or what it links is updated.
        let npu = py::join(target, "npu");
        let (skels, host) = (py::join(&npu, "adsp"), py::join(&npu, "host"));
        for dir in [&skels, &host] {
            py::mkdir(dir, 0o777, true, true).map_err(err)?;
        }
        for src in glob(&qnn, ".so") {
            Self::ns_copy(&src, &py::join(&npu, name_of(&src))).map_err(err)?;
        }
        for src in glob(&py::join(&qnn, "adsp"), ".so") {
            Self::ns_copy(&src, &py::join(&skels, name_of(&src))).map_err(err)?;
        }
        Self::ns_copy(&cdsprpc, &py::join(&host, name_of(&cdsprpc))).map_err(err)?;
        // the runtime's stub looks for it beside itself, under this name
        let link = py::join(&npu, "libcdsprpc.so");
        if !is_symlink(&link) {
            py::unlink_missing_ok(&link).map_err(err)?;
            std::os::unix::fs::symlink(format!("host/{}", name_of(&cdsprpc)), &link).at(&link).map_err(err)?;
        }
        let out = text(run_capture(
            &["ldd", &cdsprpc, &py::join(&qnn, "libQnnSystem.so")],
            &self.env.0,
            Duration::from_secs(5),
        )?)?;
        for line in out.split('\n') {
            if let Some((name, path)) = ldd_line(line) {
                if !NS_GLIBC_LIBS.iter().any(|g| name.starts_with(g)) {
                    Self::ns_copy(path, &py::join(&host, name)).map_err(err)?;
                }
            }
        }
        let mut paths = vec![skels];
        if let Some(dsp) = self.ns_device_dsp_dir()?.filter(|d| is_dir(d)) {
            let copy = py::join(&npu, "dsp");
            py::copytree(&dsp, &copy, &[], Self::ns_copy, true).map_err(err)?;
            paths.push(copy);
        }
        self.env.setdefault("ADSP_LIBRARY_PATH", paths.join(";"))
    }

    fn ns_game_build(root: &str, game_id: &str) -> Option<String> {
        // Steam's manifest beside steamapps/common names the installed build, so an answer holds
        // until the game updates. None for a game Steam didn't install (a non-Steam shortcut),
        // whose folder could be anything: those get no automatic upscaler.
        let manifest = py::pjoin(&parent(&parent(root)), &format!("appmanifest_{game_id}.acf"));
        let text = String::from_utf8_lossy(&fs::read(manifest).ok()?).into_owned();
        // "buildid"\s+"(\d+)"
        let mut from = 0;
        while let Some(i) = text[from..].find("\"buildid\"") {
            let at = from + i + 9;
            let rest = &text[at..];
            let gap = rest.len() - rest.trim_start_matches(crate::pyre::is_space).len();
            if gap > 0 {
                if let Some(num) = rest[gap..].strip_prefix('"') {
                    let digits = num.bytes().take_while(u8::is_ascii_digit).count();
                    if digits > 0 && num[digits..].starts_with('"') {
                        return Some(num[..digits].to_string());
                    }
                }
            }
            from = from + i + 1;
        }
        None
    }

    fn ns_upscalers(&mut self, game_id: Option<&str>, base: &str) -> Result<Option<Upscalers>, String> {
        // Which upscalers the game ships, from base/dlss.json (Governor reads it too) or a look
        // through its folder, which Steam names in STEAM_COMPAT_INSTALL_PATH. None when it can't
        // be told.
        let raw = self.env.get_or("STEAM_COMPAT_INSTALL_PATH");
        let install = raw.trim_end_matches('/');
        let Some(id) = game_id.filter(|_| install.starts_with('/')) else { return Ok(None) };
        let root = py::pathlib(install);
        let Some(build) = Self::ns_game_build(&root, id) else { return Ok(None) };
        let cache = Self::ns_known(base);
        let about = json!({"path": install, "build": build, "drive": drive_of(&root)});
        let entry = cache.get(id).and_then(Value::as_object);
        let same = entry.is_some_and(|e| ["path", "build", "drive"].iter().all(|k| e.get(*k) == about.get(*k)));
        if let Some(e) = entry.filter(|_| same) {
            let yes = |key: &str| e.get(key) == Some(&Value::Bool(true));
            if yes("dlss") {
                return Ok(Some(Upscalers { dlss: true, ..Default::default() }));
            }
            if let (true, Some(Value::Array(others))) = (yes("slow"), e.get("others")) {
                let others = others.iter().filter_map(Value::as_str).map(String::from).collect();
                return Ok(Some(Upscalers { dlss: false, others, anti_cheat: yes("antiCheat") }));
            }
        }
        // isinstance(x, int) holds for true and false too
        let tries = match entry.and_then(|e| e.get("tries")).filter(|_| same) {
            Some(Value::Number(n)) if !n.is_f64() => n.as_i64().unwrap_or(i64::MAX),
            Some(Value::Bool(b)) => *b as i64,
            _ => 0,
        };
        if tries >= NS_DLSS_TRIES {
            return Ok(None);
        }
        let started = Instant::now();
        let found = (self.find_upscalers)(&root, started + Duration::from_secs_f64(NS_DLSS_SECONDS));
        let mut record = about;
        match &found {
            None => {
                self.log(
                    "upscaler: the game's folder took too long to look through for DLSS, so that goes on while the game runs",
                );
                record["dlss"] = Value::Null;
                record["tries"] = json!(tries + 1);
            }
            Some(f) => Self::ns_found(&mut record, f, started.elapsed() > NS_DLSS_QUICK),
        }
        if cache.get(id) != Some(&record) {
            self.ns_remember(base, id, record).map_err(|e| e.to_string())?;
        }
        if found.is_none() {
            let _ = self.start_unit(&format!("{NS_LOOK_UNIT}@{id}.service"));
        }
        Ok(found)
    }

    /// What's known about the games' upscalers.
    fn ns_known(base: &str) -> Map<String, Value> {
        match read_json(&py::pjoin(base, "dlss.json")) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }

    fn ns_found(record: &mut Value, found: &Upscalers, slow: bool) {
        record["dlss"] = json!(found.dlss);
        if !found.dlss {
            record["others"] = json!(found.others);
            record["antiCheat"] = json!(found.anti_cheat);
            record["slow"] = json!(slow);
        }
    }

    fn ns_remember(&self, base: &str, id: &str, record: Value) -> io::Result<()> {
        py::mkdir(base, 0o777, true, true)?;
        let mut cache = Self::ns_known(base);
        cache.insert(id.into(), record);
        let tmp = py::pjoin(base, &format!(".dlss.json.{}", self.pid));
        let saved = fs::write(&tmp, dump(&Value::Object(cache), 1))
            .and_then(|()| fs::rename(&tmp, py::pjoin(base, "dlss.json")));
        if saved.is_err() {
            let _ = py::unlink_missing_ok(&tmp);
        }
        Ok(())
    }

    /// Finishes a look through a game's folder that its launch had no time for.
    fn ns_look(&mut self, id: &str) -> Result<(), String> {
        let base = self.ns_cache_dir();
        let entry = Self::ns_known(&base).get(id).cloned().unwrap_or_default();
        let Some(install) = entry["path"].as_str().filter(|_| entry["dlss"].is_null()) else { return Ok(()) };
        let root = py::pathlib(install);
        let found = (self.find_upscalers)(&root, Instant::now() + Duration::from_secs_f64(NS_LOOK_SECONDS));
        let found = found.ok_or("the game's folder can't be looked through")?;
        // An update or another card may have come in between, and then this is about something else.
        let (build, drive) = (Self::ns_game_build(&root, id), drive_of(&root));
        if build.as_deref() != entry["build"].as_str() || Some(drive.as_str()) != entry["drive"].as_str() {
            return Ok(());
        }
        let mut record = json!({"path": install, "build": build, "drive": drive});
        Self::ns_found(&mut record, &found, true);
        self.ns_remember(&base, id, record).map_err(|e| e.to_string())
    }

    /// Whether Automatic may turn the upscaler on once more. If so, leaves a note that the layer
    /// takes away when the game runs.
    fn ns_trial(&mut self, base: &str, id: &str, tool: Option<&str>) -> Result<bool, String> {
        let err = |e: io::Error| e.to_string();
        let version = fs::read_to_string(py::pjoin(&self.sys.ns_data, "VERSION")).unwrap_or_default();
        let install = self.env.get_or("STEAM_COMPAT_INSTALL_PATH");
        let root = py::pathlib(install.trim_end_matches('/'));
        let build = Self::ns_game_build(&root, id).unwrap_or_default();
        let of = format!("{} {build} {} {}", py::strip(&version), drive_of(&root), tool.unwrap_or(""));
        let dir = py::join(base, "trial");
        let note = py::join(&dir, id);
        let before = fs::read_to_string(&note).unwrap_or_default();
        let (tries, what) = before.split_once('\n').unwrap_or_default();
        let tries = if py::strip(what) == of { tries.parse().unwrap_or(0) } else { 0u32 };
        py::mkdir(&dir, 0o777, true, true).map_err(err)?;
        // one more than there are tries tells Governor that it's over
        fs::write(&note, format!("{}\n{of}\n", NS_TRIALS.min(tries) + 1)).at(&note).map_err(err)?;
        if tries >= NS_TRIALS {
            return Ok(false);
        }
        self.env.set("NEURALSCALE_TRIAL_FILE", &note)?;
        Ok(true)
    }

    /// Whether Wine gets to hear of a folder of ours. Older Protons put their own in its place.
    fn proton_takes_our_dlls(tool: Option<&str>) -> bool {
        tool.and_then(Self::proton_script).is_some_and(|script| script.contains("os.environ[\"WINEDLLPATH\"]"))
    }

    /// Has Wine give the game our DLLs in place of its own FSR and XeSS libraries, whose files stay
    /// as they are. False if there's none to give.
    fn ns_swap(&mut self, target: &str, id: &str, others: &[String]) -> Result<bool, String> {
        let err = |e: io::Error| e.to_string();
        let wine = py::pjoin(target, "wine");
        let ours = py::pjoin(target, NS_WINE_DIR);
        let originals = py::pjoin(&py::pjoin(target, "originals"), id);
        let mut overrides = self.env.get_or("WINEDLLOVERRIDES");
        let taken: Vec<String> = overrides
            .split(';')
            .flat_map(|o| o.split('=').next().unwrap_or("").split(','))
            .map(|n| py::strip(n).trim_start_matches('*').trim_end_matches(".dll").to_lowercase())
            .collect();
        let mut names: Vec<String> = Vec::new();
        for path in others {
            let file = path.rsplit('/').next().unwrap_or(path).to_lowercase();
            let name = file.trim_end_matches(".dll").to_string();
            let src = py::pjoin(&self.sys.ns_data, &format!("{NS_WINE_DIR}/{file}"));
            // a launch option that already says which one to take has the last word
            if names.contains(&name) || taken.contains(&name) || !is_file(&src) {
                continue;
            }
            py::mkdir(&ours, 0o777, true, true).map_err(err)?;
            Self::ns_copy(&src, &py::join(&ours, &file)).map_err(err)?;
            if name.starts_with(NS_MORE_THAN_UPSCALING) {
                // A copy of its own under a name Wine doesn't know, for everything but the upscaling.
                // Through a link Wine would find the same file, and give the game ours again.
                py::mkdir(&originals, 0o777, true, true).map_err(err)?;
                Self::ns_copy(path, &py::join(&originals, &format!("{name}_original.dll"))).map_err(err)?;
                self.env.setdefault("NEURALSCALE_ORIGINALS", &originals)?;
            }
            names.push(name);
        }
        if names.is_empty() {
            return Ok(false);
        }
        for name in &names {
            if !overrides.is_empty() {
                overrides.push(';');
            }
            overrides.push_str(&format!("{name}=b,n"));
        }
        self.env.set("WINEDLLOVERRIDES", &overrides)?;
        let mut paths = self.env.get_or("WINEDLLPATH");
        if !paths.split(':').any(|p| p == wine) {
            if !paths.is_empty() {
                paths.push(':');
            }
            paths.push_str(&wine);
            self.env.set("WINEDLLPATH", &paths)?;
        }
        // Only DLSS needs the game to think it has an RTX card.
        self.env.setdefault("NEURALSCALE_OWN_CARD", "1")?;
        self.log(&format!("upscaler: takes the place of {}", names.join(", ")));
        Ok(true)
    }

    fn ns_game_fixes(&mut self, settings: &Map<String, Value>) -> Result<(), String> {
        // Read once when the game starts: the NPU's power profile, and the fixes for a game that
        // looks wrong upscaled. Governor's NeuralScale tab sets them.
        let power = text_of(settings, "upscalerPower");
        if NS_POWER.contains(&power.as_str()) {
            self.env.set("NEURALSCALE_POWER", &power)?;
        }
        let color = text_of(settings, "upscalerColor");
        if NS_COLOR.contains(&color.as_str()) {
            self.env.set("NEURALSCALE_COLOR", &color)?;
        }
        if ns_on(settings.get("upscalerAutoExposure")) {
            self.env.set("NEURALSCALE_AUTO_EXPOSURE", "1")?;
        }
        if ns_on(settings.get("upscalerNoDisplayMv")) {
            self.env.set("NEURALSCALE_NO_DISPLAY_MV", "1")?;
        }
        let vram = text_of(settings, "upscalerVramMb");
        if small_int(&vram).is_some_and(|n| (512..=65536).contains(&n)) {
            self.env.set("NEURALSCALE_VRAM_MB", &vram)?;
        }
        if ns_on(settings.get("upscalerRdr2")) {
            self.env.set("NEURALSCALE_RDR2", "1")?;
        }
        // Governor's Detailed Log switch, or the launch option it writes for it (NEURALSCALE_LOG=2).
        let level = |env: &Env| small_int(&env.get_or("NEURALSCALE_LOG")).is_some_and(|n| n >= 2);
        if ns_on(settings.get("upscalerLog")) || level(&self.env) {
            self.env.setdefault("NEURALSCALE_LOG", "2")?;
            // The layer writes to the game's stderr, which nothing on the handheld keeps.
            // Proton's log does: it lands as steam-<appid>.log beside the upscaler's other
            // files, with wine trimmed to its errors and the DLLs it loads, so it shows whether
            // nvngx.dll came in.
            let logs = py::pjoin(&self.ns_cache_dir(), "logs");
            py::mkdir(&logs, 0o777, true, true).map_err(|e| e.to_string())?;
            self.env.setdefault("PROTON_LOG", "1")?;
            self.env.setdefault("PROTON_LOG_DIR", &logs)?;
            self.env.setdefault("WINEDEBUG", "+loaddll")?;
        }
        Ok(())
    }

    fn ns_launch_options(&mut self, settings: &Map<String, Value>) -> (Map<String, Value>, bool) {
        // NEURALSCALE=off turns the upscaler off for a game Governor has it on for.
        let mut picked: Map<String, Value> = Map::new();
        for (name, key) in NS_LAUNCH_OPTIONS {
            if let Some(v) = self.env.get(name) {
                picked.insert(key.into(), py::strip(&v).into());
            }
        }
        if let Some(Value::String(u)) = picked.get("upscaler").cloned() {
            if u.to_lowercase() == "off" {
                picked.insert("upscaler".into(), "".into());
            } else if !u.is_empty()
                && !NS_BACKENDS.contains(&u.as_str())
                && !NS_RETIRED.iter().any(|(old, _)| *old == u)
            {
                self.log(&format!("upscaler: NEURALSCALE={u} isn't one of {}", NS_BACKENDS.join(", ")));
            }
        }
        let from = !picked.is_empty();
        let mut merged = settings.clone();
        merged.extend(picked);
        for key in ["upscaler", "upscalerAuto"] {
            let Some(pick) = merged.get_mut(key) else { continue };
            if let Some((_, new)) = NS_RETIRED.iter().find(|(old, _)| *pick == *old) {
                *pick = (*new).into();
            }
        }
        (merged, from)
    }

    fn apply_upscaler(
        &mut self,
        settings: &Map<String, Value>,
        game_id: Option<&str>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        // NeuralScale: a DLL of its own answers the game's DLSS, FSR or XeSS, and hands each frame
        // to the layer, which runs the upscaler that was picked. For DLSS the layer also reports an
        // RTX card, since games only offer it on one.
        let (settings, from_launch_options) = self.ns_launch_options(settings);
        let mut backend = text_of(&settings, "upscaler");
        let layer = if is_arm(tool) { &self.sys.ns_layer_arm } else { &self.sys.ns_layer_x86 };
        let installed = tool.is_some() && is_file(layer) && is_file(&py::pjoin(&self.sys.ns_data, "VERSION"));
        // A pick of the game's own, Off included, or one in its launch options, wins over Automatic.
        let auto = text_of(&settings, "upscalerAuto");
        let automatic = !settings.contains_key("upscaler") && NS_AUTO_BACKENDS.contains(&auto.as_str());
        let mut found = Upscalers::default();
        if installed && (automatic || NS_BACKENDS.contains(&backend.as_str())) {
            let base = self.ns_cache_dir();
            found = self.ns_upscalers(game_id, &base)?.unwrap_or_default();
            if !found.others.is_empty() && !Self::proton_takes_our_dlls(tool) {
                self.log(
                    "upscaler: the game has FSR or XeSS, which NeuralScale can only take over with Proton 11 or newer",
                );
                found.others.clear();
            }
        }
        if automatic && found.for_automatic() {
            let base = self.ns_cache_dir();
            if self.ns_trial(&base, game_id.unwrap_or("global"), tool)? {
                backend = auto.clone();
                let has = if found.dlss { "DLSS" } else { "FSR or XeSS" };
                self.log(&format!("upscaler: {auto} on by itself, since the game ships {has}"));
            } else {
                self.log(
                    "upscaler: the game didn't get going with it, so Automatic leaves it alone until something changes",
                );
            }
        } else if automatic && !found.others.is_empty() {
            self.log("upscaler: the game has FSR or XeSS, but also anti-cheat, so Automatic leaves it alone");
        }
        let known = NS_BACKENDS.contains(&backend.as_str());
        let on = known && installed;
        if known && !on {
            if tool.is_none() {
                self.log("upscaler: only games that run through Proton can use it");
            } else {
                self.log("upscaler: NeuralScale isn't installed for this Proton, so the game runs without it");
            }
        }
        self.ns_place_dlls(on)?;
        if !on {
            return Ok(());
        }
        self.ns_trust_cert()?;
        let base = self.ns_cache_dir();
        let err = |e: io::Error| e.to_string();
        py::mkdir(&base, 0o777, true, true).map_err(err)?;
        let target = self.ns_stage_assets(&base)?;
        if backend.ends_with("_npu") {
            if is_arm(tool) {
                // A failed copy (a full disk, ldd missing) must cost only the NPU: the layer runs
                // the same upscaler on the GPU when it finds no NPU runtime, so the rest of the
                // setup still goes on.
                if let Err(e) = self.ns_stage_npu(&target) {
                    self.log(&format!("upscaler: couldn't set up the NPU, so FSR 4 Lite runs on the GPU instead: {e}"));
                }
            } else {
                // An x86 Proton runs the layer under FEX, which can't reach the DSP.
                self.log("upscaler: the NPU needs an ARM Proton, so FSR 4 Lite runs on the GPU instead");
            }
        }
        let status = self.ns_status_dir(&base).map_err(err)?;
        let ctrl = py::join(&base, "ctrl");
        py::mkdir(&ctrl, 0o777, false, true).map_err(err)?;
        let sharpness = text_of(&settings, "upscalerSharpness");
        let id = game_id.unwrap_or("global");
        let ctrl_file = py::join(&ctrl, &format!("{id}.txt"));
        let tmp = py::join(&ctrl, &format!(".{id}.txt.{}", self.pid));
        let body = ns_ctrl_text(&backend, &sharpness) + if from_launch_options { NS_FROM_LAUNCH_OPTIONS } else { "" };
        fs::write(&tmp, body).at(&tmp).map_err(err)?;
        fs::rename(&tmp, &ctrl_file).map_err(|e| py::oserr(e, &tmp, Some(&ctrl_file)).to_string())?;
        self.ns_load_layer()?;
        self.env.set("NEURALSCALE", &backend)?;
        self.env.setdefault("NEURALSCALE_DIR", &target)?;
        self.env.setdefault("NEURALSCALE_STATUS_FILE", py::join(&status, &format!("{id}.txt")))?;
        self.env.setdefault("NEURALSCALE_CTRL_FILE", &ctrl_file)?;
        if small_int(&sharpness).is_some_and(|n| n <= 100) {
            self.env.set("NEURALSCALE_SHARPNESS", &sharpness)?;
        }
        if !found.others.is_empty() && self.ns_swap(&target, id, &found.others)? {
            return self.ns_game_fixes(&settings);
        }
        // Proton's wine.inf points the NGX loader's registry path (NGXCore\FullPath) at system32,
        // where we put the core, on every host including this one. We also leave the core in an ngx
        // folder named by NVIDIA_WINE_DLL_DIR, the loader's other search path, as a fallback.
        let ngx = py::join(&target, "ngx");
        py::mkdir(&ngx, 0o777, false, true).map_err(err)?;
        for name in NS_PREFIX_DLLS {
            let src = py::pjoin(&self.sys.ns_data, &format!("dll/{name}"));
            if is_file(&src) {
                Self::ns_copy(&src, &py::join(&ngx, name)).map_err(err)?;
            }
        }
        self.env.setdefault("NVIDIA_WINE_DLL_DIR", &ngx)?;
        self.ns_game_fixes(&settings)?;
        // Force NVAPI on. Proton turns it off by itself when it finds no NVIDIA kernel driver, which
        // is always the case here, and with NVAPI off DXVK never offers the game DLSS. Proton reads
        // PROTON_FORCE_NVAPI to override that; the older PROTON_ENABLE_NVAPI it does not read, so the
        // force never took effect before. DXVK_ENABLE_NVAPI and showing the NVIDIA GPU keep the DLSS
        // surface visible.
        for (key, value) in [("PROTON_FORCE_NVAPI", "1"), ("DXVK_ENABLE_NVAPI", "1"), ("WINE_HIDE_NVIDIA_GPU", "0")] {
            self.env.setdefault(key, value)?;
        }
        Ok(())
    }

    fn mend_foreign_builtin_links(&mut self, tool: Option<&str>) -> Result<(), String> {
        // Proton relinks only the builtins its prefix template has, so a DLL that only the Proton
        // a game ran on before shipped stays linked into that Proton's Wine, and the current Wine
        // loads it: after one run on Proton CachyOS, a 32-bit DOSBox game crashed on every launch
        // on Proton 11 loading CachyOS's wpcap.dll. Links under drive_c/windows into another Wine
        // tree are pointed at the running Proton's own library of that name, and go if it has none,
        // unless its template has the same path and relinks it. From armada. Such links only appear
        // when the prefix last ran on another Proton, so the walk (thousands of entries: ~15 ms on
        // internal storage, but seconds on a slow SD card holding the prefix, before its metadata is
        // cached) only runs when the Proton changed since the last walk.
        let compat = self.env.get_or("STEAM_COMPAT_DATA_PATH");
        let compat = py::strip(&compat).to_string();
        let Some(tool) = tool.filter(|_| compat.starts_with('/')) else { return Ok(()) };
        let marker = py::pjoin(&compat, ".steamling-last-proton");
        let this_proton = py::realpath(tool);
        if fs::read_to_string(&marker).is_ok_and(|t| py::strip(&t) == this_proton) {
            return Ok(());
        }
        let prefix = py::pjoin(&compat, "pfx");
        let templates: Vec<String> =
            ["default_pfx", "default_pfx_arm64"].iter().map(|n| py::pjoin(tool, &format!("files/share/{n}"))).collect();
        if !templates.iter().any(|t| is_dir(t)) {
            return Ok(()); // Proton builds its template on first run; until then its builtins are unknown
        }
        if is_dir(&py::pjoin(&prefix, "drive_c/windows")) {
            let (moved, dropped) = Self::mend_links_into(&prefix, tool, &templates).map_err(|e| e.to_string())?;
            if moved + dropped > 0 {
                self.log(&format!(
                    "prefix links into another Proton's Wine: {moved} moved to this one, {dropped} removed"
                ));
            }
        }
        // else no prefix yet: this Proton builds it from its own template, with nothing foreign in it.
        let _ = fs::write(&marker, format!("{this_proton}\n"));
        Ok(())
    }

    /// How many links now lead to the running Proton's library, and how many went.
    fn mend_links_into(prefix: &str, tool: &str, templates: &[String]) -> io::Result<(usize, usize)> {
        let own = (format!("{}/", py::normpath(tool)), format!("{}/", py::realpath(tool)));
        // Proton-GE puts a copy in the place of such a link, which .NET's installers can write to and a
        // link they can't. It's left to do that where it finds the library.
        let makes_copies = Self::proton_script(tool).is_some_and(|s| s.contains("def replace_foreign_builtin_links("));
        let host = if is_arm(Some(tool)) { "aarch64-windows" } else { "x86_64-windows" };
        let (mut moved, mut dropped) = (0, 0);
        let mut stack = vec![py::pjoin(prefix, "drive_c/windows")];
        while let Some(top) = stack.pop() {
            let Ok(entries) = fs::read_dir(&top) else { continue };
            for e in entries.flatten() {
                let path = py::join(&top, &e.file_name().to_string_lossy());
                let Ok(target) = fs::read_link(&path) else {
                    if e.file_type().is_ok_and(|t| t.is_dir()) {
                        stack.push(path);
                    }
                    continue;
                };
                let target = target.to_string_lossy();
                if !builtin_link(&target) || target.starts_with(&own.0) || py::realpath(&target).starts_with(&own.1) {
                    continue;
                }
                let rel = py::relpath(&path, prefix);
                if templates.iter().any(|t| lexists(&py::pjoin(t, &rel))) {
                    continue;
                }
                let folder = parent(&target);
                let was = name_of(&folder);
                // the 64-bit ones are the host's: ARM's in an ARM Proton and x86's in the others
                let arch = if was == "i386-windows" { was } else { host };
                let ours = ["lib", "lib64"]
                    .iter()
                    .map(|lib| py::pjoin(tool, &format!("files/{lib}/wine/{arch}/{}", name_of(&target))))
                    .find(|f| was.ends_with("-windows") && is_file(f));
                if ours.is_some() && makes_copies && arch == was {
                    continue;
                }
                fs::remove_file(&path).at(&path)?;
                if let Some(ours) = ours {
                    std::os::unix::fs::symlink(ours, &path).at(&path)?;
                    moved += 1;
                } else {
                    dropped += 1;
                }
            }
        }
        Ok((moved, dropped))
    }

    fn heal_arm_prefix(&mut self, tool: Option<&str>) -> Result<(), String> {
        // Steam's first-time setup runs VC-redist installers that plant amd64 CRT DLLs (real
        // files) into the prefix; wine's NATIVE arm64 services then die c000007b at boot, and
        // WINEDLLOVERRIDES=b does not recover. Re-point to the tool's arm64X builtin every launch
        // (verify/updates restore the file; a first launch converges on the second).
        let Some(tool) = tool.filter(|t| is_arm(Some(t))) else { return Ok(()) };
        let compat = self.env.get_or("STEAM_COMPAT_DATA_PATH");
        let compat = py::strip(&compat);
        if compat.is_empty() {
            return Ok(());
        }
        let builtin_dir = py::pjoin(tool, "files/lib/wine/aarch64-windows");
        let system32 = py::pjoin(compat, "pfx/drive_c/windows/system32");
        let err = |e: io::Error| e.to_string();
        for name in CRT_HEAL_DLLS {
            let target = py::join(&system32, name);
            let builtin = py::join(&builtin_dir, name);
            if !(is_file(&builtin) && is_file(&target) && !is_symlink(&target)) || pe_machine(&target) != Some(PE_AMD64)
            {
                continue;
            }
            let bak = format!("{target}.amd64.bak");
            py::unlink_missing_ok(&bak).map_err(err)?;
            fs::rename(&target, &bak).map_err(|e| py::oserr(e, &target, Some(&bak)).to_string())?;
            std::os::unix::fs::symlink(&builtin, &target).at(&target).map_err(err)?;
            self.log(&format!("healed {name} (amd64 redist copy -> arm64 builtin)"));
        }
        Ok(())
    }

    /// Proton copies some of Wine's libraries into the prefix, and an update leaves a file alone that
    /// isn't Wine's: it's one the user put there. So is an empty one to it, which is what's left of a
    /// copy when the handheld goes off before it's on the drive. Then Wine never starts again in that
    /// prefix. Without the empty ones, and the note that says it's done, Proton copies them anew.
    fn drop_empty_libraries(&mut self, tool: Option<&str>) -> Result<(), String> {
        let compat = self.env.get_or("STEAM_COMPAT_DATA_PATH");
        let compat = py::strip(&compat);
        if tool.is_none() || compat.is_empty() {
            return Ok(());
        }
        let mut dropped = 0;
        for folder in ["system32", "syswow64"] {
            let folder = py::pjoin(compat, &format!("pfx/drive_c/windows/{folder}"));
            for e in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                let library = [".dll", ".exe", ".drv", ".sys", ".ocx", ".cpl"].iter().any(|end| name.ends_with(end));
                // most are links, and the folder says so without a look at each
                if library && e.file_type().is_ok_and(|t| t.is_file()) && e.metadata().is_ok_and(|m| m.len() == 0) {
                    fs::remove_file(e.path()).map_err(|e| e.to_string())?;
                    dropped += 1;
                }
            }
        }
        if dropped > 0 {
            py::unlink_missing_ok(&py::pjoin(compat, "config_info")).map_err(|e| e.to_string())?;
            self.log(&format!("{dropped} empty libraries in the prefix: Proton copies them again"));
        }
        Ok(())
    }

    /// Everything before the exec; no step may stop the game.
    fn prepare(&mut self, args: &mut Vec<OsString>) {
        let game_id = appid(args, &self.env);
        let game_id = game_id.as_deref();
        let tool = self.proton_dir(args);
        let tool = tool.as_deref();
        // The FEX profile file also carries the tweak defaults, but a problem with it must only
        // cost the FEX profile: the game's other settings (upscaler, Mesa pick, env vars) still
        // apply.
        let contract = match self.load_fex_contract() {
            Ok(c) => Some(c),
            Err(e) => {
                self.log(&format!("FEX profiles unreadable, launching without a FEX profile: {e}"));
                None
            }
        };
        let defaults = contract.as_ref().map_or_else(|| json!({"global": {}, "games": {}}), |c| c["defaults"].clone());
        let settings = match self.load_tweaks(&defaults).and_then(|t| Self::merged_settings(&t, game_id)) {
            Ok(s) => s,
            Err(e) => {
                self.log(&format!("failed to read the game's settings: {e}"));
                Map::new()
            }
        };
        // First, so that everything after it leaves alone what the user set for the game by hand.
        for done in [
            self.apply_env_vars(&settings),
            self.apply_cpu_topology(tool),
            self.apply_installer(args, game_id, tool),
            self.apply_game_fixes(args, game_id, tool),
        ] {
            if let Err(e) = done {
                self.log(&format!("tweak skipped: {e}"));
            }
        }
        if let Some(c) = &contract {
            let profiles = c["profiles"].as_object().unwrap();
            if let Err(e) = self.apply_fex(&settings, game_id, profiles, tool) {
                self.log(&format!("failed to apply FEX config: {e}"));
            }
        }
        type Step<'a> = &'a dyn Fn(&mut Launch) -> Result<(), String>;
        let steps: [Step; 13] = [
            &|l| l.apply_audio_latency(&settings),
            &|l| l.apply_mesa_version(&settings, tool),
            &|l| l.apply_low_graphics(&settings, tool),
            &|l| l.apply_proton_extras(&settings),
            &|l| l.apply_game_modes(&settings, game_id),
            &|l| l.apply_upscaler(&settings, game_id, tool),
            &|l| l.apply_low_graphics_layer(&settings, tool),
            &|l| l.relocate_steam_caches(game_id),
            &|l| l.apply_x86_code_cache(tool),
            &|l| l.mend_foreign_builtin_links(tool),
            &|l| l.heal_arm_prefix(tool),
            &|l| l.drop_empty_libraries(tool),
            &|l| l.copy_saves_after(game_id),
        ];
        for step in steps {
            if let Err(e) = step(self) {
                self.log(&format!("tweak skipped: {e}"));
            }
        }
    }

    /// os.execvp(args[0], args) with this environment: PATH searched the way Python searches it.
    fn exec(&self, args: &[OsString]) -> i32 {
        let fail = |what: String| {
            eprintln!("steamling-game-launch: failed to exec {}: {what}", args[0].to_string_lossy());
            1
        };
        let cstr = |b: &[u8]| CString::new(b).map_err(|_| "embedded null byte".to_string());
        let Ok(argv) = args.iter().map(|a| cstr(a.as_bytes())).collect::<Result<Vec<_>, _>>() else {
            return fail("embedded null byte".into());
        };
        let envp: Vec<CString> =
            self.env.0.iter().filter_map(|(k, v)| cstr(&[k.as_bytes(), b"=", v.as_bytes()].concat()).ok()).collect();
        let mut argp: Vec<*const libc::c_char> = argv.iter().map(|a| a.as_ptr()).collect();
        argp.push(std::ptr::null());
        let mut envpp: Vec<*const libc::c_char> = envp.iter().map(|e| e.as_ptr()).collect();
        envpp.push(std::ptr::null());
        // Python started every game with SIGPIPE and SIGXFSZ ignored (its runtime ignores both,
        // and an exec keeps ignored signals); games keep getting them that way.
        // SAFETY: setting dispositions to SIG_IGN, then exec with NUL-terminated arrays.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        }
        let file = args[0].as_bytes();
        let try_exec = |path: &[u8]| -> io::Error {
            match CString::new(path) {
                Ok(p) => {
                    unsafe { libc::execve(p.as_ptr(), argp.as_ptr(), envpp.as_ptr()) };
                    io::Error::last_os_error()
                }
                Err(_) => io::Error::from_raw_os_error(libc::ENOENT),
            }
        };
        if file.is_empty() {
            return fail("execv() arg 2 first element cannot be empty".into());
        }
        if file.contains(&b'/') {
            return fail(py::errno_text(&try_exec(file)));
        }
        let path = self.env.raw("PATH").map_or(b"/bin:/usr/bin".to_vec(), |p| p.as_bytes().to_vec());
        let (mut saved, mut last) = (None, None);
        for dir in path.split(|&b| b == b':') {
            let full = if dir.is_empty() {
                file.to_vec()
            } else if dir.ends_with(b"/") {
                [dir, file].concat()
            } else {
                [dir, b"/", file].concat()
            };
            let e = try_exec(&full);
            if !matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) && saved.is_none() {
                saved = Some(io::Error::from_raw_os_error(e.raw_os_error().unwrap_or(0)));
            }
            last = Some(e);
        }
        fail(py::errno_text(&saved.or(last).unwrap()))
    }
}

pub fn run(args: &[OsString]) -> i32 {
    if args.is_empty() {
        eprintln!("usage: steamling-game-launch COMMAND [ARGS...]");
        return 1;
    }
    let mut launch = Launch::new(Env::from_process(), Sys::real());
    // An error costs one setting (prepare); a crash in one would cost the game, since this binary
    // aborts on a panic. The hook runs before that and starts the game as Steam asked for it.
    let (spare, game) = (Launch::new(launch.env.clone(), Sys::real()), args.to_vec());
    std::panic::set_hook(Box::new(move |why| {
        eprintln!("steamling-game-launch: {why}; starting the game without its settings");
        spare.exec(&game);
    }));
    let mut args = args.to_vec();
    launch.prepare(&mut args);
    launch.exec(&args)
}

/// `steamling-upscaler-look@ID.service`: what a launch had no time for.
pub fn look(args: &[&str]) -> i32 {
    let [id] = args else {
        eprintln!("usage: steamlingd upscaler-look APPID");
        return 2;
    };
    match Launch::new(Env::from_process(), Sys::real()).ns_look(id) {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("{NS_LOOK_UNIT}: {why}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Tmp(String);

    impl Tmp {
        fn new(name: &str) -> Tmp {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let d = format!("{}/steamling-launch-{name}-{}-{n}", std::env::temp_dir().display(), std::process::id());
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn p(&self, rel: &str) -> String {
            format!("{}/{rel}", self.0)
        }
        fn mkdir(&self, rel: &str) -> String {
            let p = self.p(rel);
            fs::create_dir_all(&p).unwrap();
            p
        }
        fn write(&self, rel: &str, text: &str) -> String {
            let p = self.p(rel);
            fs::create_dir_all(parent(&p)).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_library_leaves_the_one_a_game_has_open() {
        use std::io::Read;
        let t = Tmp::new("ns-copy");
        let (src, dst) = (t.write("share/lib.so", "newer"), t.write("cache/lib.so", "old"));
        let mut open = fs::File::open(&dst).unwrap();
        Launch::ns_copy(&src, &dst).unwrap();
        let mut had = String::new();
        open.read_to_string(&mut had).unwrap();
        assert_eq!((had.as_str(), fs::read_to_string(&dst).unwrap().as_str()), ("old", "newer"));
        // one that can't be put there leaves nothing beside it
        fs::remove_file(&dst).unwrap();
        t.mkdir("cache/lib.so/sub");
        assert!(Launch::ns_copy(&src, &dst).is_err());
        assert_eq!(fs::read_dir(t.p("cache")).unwrap().count(), 1);
    }

    fn sys(t: &Tmp) -> Sys {
        Sys {
            tweaks: t.p("etc/game-tweaks.json"),
            fex_profiles: t.p("share/fex-profiles.json"),
            fex_config: t.p("fex-emu/Config.json"),
            turnip_arm: t.p("share/vk-arm"),
            turnip_x86: t.p("share/vk-x86"),
            container_vk_list: t.p("share/vk-x86-container.list"),
            game_mode: t.p("run/game-mode"),
            ns_data: t.p("neuralscale"),
            ns_layer_arm: t.p("layer.json"),
            ns_layer_x86: t.p("neuralscale-x86"),
            ns_cdsprpc: t.p("lib/libcdsprpc.so.1"),
            ns_dsp_base: t.p("hexagon-dsp"),
            ns_status: t.p("shm/neuralscale"),
            model: t.p("model"),
            cards: t.p("cards/"),
            systemctl: t.p("systemctl"),
            steam_env: t.p("steam-env"),
        }
    }

    fn launch(t: &Tmp, env: &[(&str, &str)]) -> Launch {
        let mut e = Env(vec![("HOME".into(), t.p("home").into())]);
        for (k, v) in env {
            e.set(k, v).unwrap();
        }
        Launch { logs: Some(Vec::new()), ..Launch::new(e, sys(t)) }
    }

    fn env_of(l: &Launch, key: &str) -> Option<String> {
        l.env.get(key)
    }

    fn settings(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    const PROTON_SCRIPT: &str = "#!/usr/bin/env python3\nimport os\nfex_application_profiles = {\n    \"292030\" : { # The Witcher 3: Wild Hunt\n        \
        \"setup*\": {\n            \"X87ReducedPrecision\": \"0\"\n        }\n    }\n}\ndef main():\n    pass\n";

    /// An ARM Proton: is_arm() looks for aarch64-windows builtins.
    fn arm_proton(t: &Tmp) -> String {
        let tool = t.mkdir("Proton 11.0 (ARM64)");
        t.mkdir("Proton 11.0 (ARM64)/files/lib/wine/aarch64-windows");
        t.write("Proton 11.0 (ARM64)/proton", PROTON_SCRIPT);
        tool
    }

    // ------------------------------------------------------------------ FEX

    #[test]
    fn steam_values_count_and_a_pick_in_steam_wins() {
        let t = Tmp::new("fexvalues");
        let l = launch(&t, &[("STEAM_FEX_TSOENABLED", "0"), ("STEAM_FEX_MULTIBLOCK", "1")]);
        assert_eq!(Value::Object(l.steam_fex_values()), json!({"TSOEnabled": "0", "Multiblock": "1"}));
        let l = launch(&t, &[("STEAM_FEX_TSOENABLED", "1"), ("STEAM_COMPAT_FEX_CONFIG", "TSOEnabled:0,Multiblock:1")]);
        assert_eq!(Value::Object(l.steam_fex_values()), json!({"TSOEnabled": "0", "Multiblock": "1"}));
        assert!(launch(&t, &[("STEAM_COMPAT_FEX_CONFIG", "")]).steam_fex_values().is_empty());
    }

    #[test]
    fn protons_own_fex_fixes_are_read_from_the_running_proton() {
        let t = Tmp::new("fexoverrides");
        let tool = arm_proton(&t);
        assert_eq!(
            Value::Object(Launch::proton_fex_overrides(Some(&tool), Some("292030"))),
            json!({"setup*": {"X87ReducedPrecision": "0"}})
        );
        assert!(Launch::proton_fex_overrides(Some(&tool), Some("613830")).is_empty());
        fs::write(py::pjoin(&tool, "proton"), "this is not python (").unwrap();
        assert!(Launch::proton_fex_overrides(Some(&tool), Some("292030")).is_empty());
        assert!(Launch::proton_fex_overrides(None, Some("292030")).is_empty());
    }

    fn written_config(t: &Tmp, profile: &str, env: &[(&str, &str)]) -> Value {
        let tool = arm_proton(t);
        let profiles = settings(json!({
            "default": {"config": {"TSOEnabled": "1", "Multiblock": "1"}, "steam": "TSOEnabled:1,Multiblock:1"},
            "fast": {"config": {"TSOEnabled": "0", "Multiblock": "1"}, "steam": "TSOEnabled:0,Multiblock:1"},
        }));
        let cache = t.p("cache");
        let mut all = vec![("XDG_CACHE_HOME", cache.as_str())];
        all.extend_from_slice(env);
        let mut l = launch(t, &all);
        l.apply_fex(&settings(json!({"fexProfile": profile})), Some("292030"), &profiles, Some(&tool)).unwrap();
        let file = env_of(&l, "FEX_APP_CONFIG").unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.ends_with("}\n") && text.contains("\n  \""), "indent=2, sort_keys, a line end");
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn the_written_fex_config() {
        let t = Tmp::new("fexconfig");
        // the Default profile takes Steam's values and Proton's overrides
        let c = written_config(&t, "default", &[("STEAM_FEX_TSOENABLED", "0"), ("SteamGameId", "292030")]);
        assert_eq!(c["Config"]["TSOEnabled"], "0");
        assert_eq!(c["AppOverrides"], json!({"setup*": {"X87ReducedPrecision": "0"}}));
        // a Governor pick wins over Steam
        let c = written_config(&t, "fast", &[("STEAM_FEX_TSOENABLED", "1"), ("SteamGameId", "292030")]);
        assert_eq!(c["Config"]["TSOEnabled"], "0");
        assert!(c.get("AppOverrides").is_some());
        // only the profile's keys go in: Proton's MaxInst and the system FEX's RootFS stay out
        assert_eq!(written_config(&t, "default", &[])["Config"], json!({"TSOEnabled": "1", "Multiblock": "1"}));
        // FEX logs into a Proton log
        assert_eq!(written_config(&t, "default", &[("PROTON_LOG", "1")])["Config"]["SilentLog"], "0");
        assert!(written_config(&t, "default", &[("PROTON_LOG", "0")])["Config"].get("SilentLog").is_none());
        // what Proton's own file says already stays out, so that FEX's files for single games count
        t.write(
            "Proton 11.0 (ARM64)/files/share/fex-emu/Config.json",
            r#"{"Config": {"TSOEnabled": "1", "Multiblock": "0"}}"#,
        );
        assert_eq!(written_config(&t, "default", &[])["Config"], json!({"Multiblock": "1"}));
        assert_eq!(written_config(&t, "fast", &[])["Config"], json!({"TSOEnabled": "0", "Multiblock": "1"}));
        let steam = written_config(&t, "default", &[("STEAM_FEX_TSOENABLED", "1")]);
        assert_eq!(steam["Config"]["TSOEnabled"], "1");
    }

    #[test]
    fn x86_protons_and_games_get_the_preset_too() {
        let t = Tmp::new("fexx86");
        t.write(
            "fex-emu/Config.json",
            r#"{"Config": {"RootFS": "/r", "X87ReducedPrecision": "1", "StrictInProcessSplitLocks": "1"}}"#,
        );
        let tool = t.mkdir("Proton 11.0");
        let profiles = settings(json!({
            "default": {"config": {"X87ReducedPrecision": "1", "StrictInProcessSplitLocks": "1"}},
            "compatible": {"config": {"X87ReducedPrecision": "0", "Multiblock": "0"}, "steam": "TSOEnabled:1,Multiblock:0"},
        }));
        let run = |profile: &str, tool: Option<&str>, env: &[(&str, &str)]| {
            let mut l = launch(&t, env);
            l.apply_fex(&settings(json!({"fexProfile": profile})), Some("1"), &profiles, tool).unwrap();
            assert_eq!(env_of(&l, "FEX_APP_CONFIG"), None);
            ["X87REDUCEDPRECISION", "MULTIBLOCK", "STRICTINPROCESSSPLITLOCKS"]
                .map(|k| env_of(&l, &format!("FEX_{k}")).unwrap_or("-".into()))
                .join(" ")
        };
        assert_eq!(run("default", Some(&tool), &[]), "- - 1");
        assert_eq!(run("compatible", Some(&tool), &[]), "0 0 1");
        assert_eq!(run("compatible", None, &[]), "0 0 1");
        // one in the game's launch options stays
        assert_eq!(run("compatible", None, &[("FEX_MULTIBLOCK", "1")]), "0 1 1");
        // what Steam has for the game counts with a Proton, if nothing was picked in Governor
        let steam = [("STEAM_FEX_MULTIBLOCK", "0")];
        assert_eq!(run("default", Some(&tool), &steam), "- 0 1");
        assert_eq!(run("default", None, &steam), "- - 1");
        assert_eq!(run("compatible", Some(&tool), &[("STEAM_FEX_MULTIBLOCK", "1")]), "0 0 1");
    }

    #[test]
    fn installers_get_exact_x87() {
        let t = Tmp::new("inno");
        let tool = arm_proton(&t);
        let run = |name: &str, content: &[u8], id: &str| {
            let exe = t.p(name);
            fs::write(&exe, content).unwrap();
            let args = ["AppId=1", "/x/proton", "waitforexitandrun", &exe].map(OsString::from);
            let mut l = launch(&t, &[]);
            l.apply_installer(&args, Some(id), Some(&tool)).unwrap();
            env_of(&l, "FEX_X87REDUCEDPRECISION")
        };
        let now = [&[0u8; 5000][..], b"rDlPtS\xcd\xe6\xd7\x7b\x0b\x2a"].concat();
        let old = [&[0u8; 0x30][..], b"Inno"].concat();
        assert_eq!(run("setup_a_game.exe", &now, "3000000000").as_deref(), Some("0"));
        assert_eq!(run("SETUP.EXE", &old, "3000000000").as_deref(), Some("0"));
        assert_eq!(run("game.exe", b"MZ", "3000000000"), None);
        // a game from Steam isn't looked at
        assert_eq!(run("setup_a_game.exe", &now, "613830"), None);
    }

    // ------------------------------------------------------------------ Steam's caches

    fn relocate(t: &Tmp, other_drive: bool, extra: &[(&str, &str)]) -> Launch {
        let shader = t.p("sdcard/steamapps/shadercache/613830");
        let (dxvk, compat) = (format!("{shader}/DXVK_state_cache"), t.p("sdcard/steamapps/compatdata/613830"));
        t.mkdir("home");
        let mut env = vec![
            ("STEAM_COMPAT_SHADER_PATH", shader.as_str()),
            ("MESA_SHADER_CACHE_DIR", shader.as_str()),
            ("DXVK_STATE_CACHE_PATH", dxvk.as_str()),
            ("STEAM_COMPAT_DATA_PATH", compat.as_str()),
        ];
        env.extend_from_slice(extra);
        let mut l = launch(t, &env);
        l.same_drive = if other_drive { |_, _| Ok(false) } else { |_, _| Ok(true) };
        l.relocate_steam_caches(Some("613830")).unwrap();
        l
    }

    #[test]
    fn a_game_on_another_drive_caches_on_internal_storage() {
        let t = Tmp::new("caches");
        let l = relocate(&t, true, &[]);
        let cache = t.p("home/.cache/steamling-steam-cache/613830");
        assert_eq!(env_of(&l, "STEAM_COMPAT_SHADER_PATH").unwrap(), cache);
        assert_eq!(env_of(&l, "MESA_SHADER_CACHE_DIR").unwrap(), cache);
        assert_eq!(env_of(&l, "DXVK_STATE_CACHE_PATH").unwrap(), format!("{cache}/DXVK_state_cache"));
        assert!(is_dir(&cache));
        // the prefix, with the game's saves, stays on the card
        assert_eq!(env_of(&l, "STEAM_COMPAT_DATA_PATH").unwrap(), t.p("sdcard/steamapps/compatdata/613830"));
        // a game on internal storage keeps Steam's folder, and a similar path isn't rewritten
        let l = relocate(&t, false, &[]);
        assert_eq!(env_of(&l, "STEAM_COMPAT_SHADER_PATH").unwrap(), t.p("sdcard/steamapps/shadercache/613830"));
        let other = t.p("sdcard/steamapps/shadercache/6138300");
        let l = relocate(&t, true, &[("OTHER_CACHE", &other)]);
        assert_eq!(env_of(&l, "OTHER_CACHE").unwrap(), other);
    }

    #[test]
    fn x86_protons_keep_their_translated_code() {
        let t = Tmp::new("x86cache");
        let (x86, arm) = (t.mkdir("Proton 11.0"), arm_proton(&t));
        let shader = t.p("shadercache/613830");
        let run = |tool: Option<&str>, env: &[(&str, &str)]| {
            let mut l = launch(&t, env);
            l.apply_x86_code_cache(tool).unwrap();
            (env_of(&l, "FEX_DISKCACHE"), env_of(&l, "FEX_DISKCACHEPATH"))
        };
        let steam = [("STEAM_COMPAT_SHADER_PATH", shader.as_str())];
        assert_eq!(run(Some(&x86), &steam), (Some("1".into()), Some(format!("{shader}/fex-x86/"))));
        // ARM Proton and Valve's FEX tool look after their own, and without Steam there's no place for one
        assert_eq!(run(Some(&arm), &steam), (None, None));
        assert_eq!(run(None, &steam), (None, None));
        assert_eq!(run(Some(&x86), &[]), (None, None));
        assert_eq!(run(Some(&x86), &[steam[0], ("FEX_DISKCACHE", "0")]).0.unwrap(), "0");
        // on another drive than home, it follows the rest of Steam's caches to internal storage
        let mut l = relocate(&t, true, &[]);
        l.apply_x86_code_cache(Some(&x86)).unwrap();
        assert_eq!(env_of(&l, "FEX_DISKCACHEPATH").unwrap(), t.p("home/.cache/steamling-steam-cache/613830/fex-x86/"));
    }

    #[test]
    fn a_card_games_saves_are_copied_when_its_prefix_is_here() {
        let t = Tmp::new("cardsaves");
        let compat = t.p("cards/SD/steamapps/compatdata/613830");
        fs::create_dir_all(&compat).unwrap();
        t.write(
            "systemctl",
            &format!("#!/bin/sh\necho \"$* $XDG_RUNTIME_DIR ${{LD_LIBRARY_PATH-none}}\" >> {}\n", t.p("calls")),
        );
        fs::set_permissions(t.p("systemctl"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let run = |compat: &str, here: bool| {
            let all = [
                ("STEAM_COMPAT_DATA_PATH", compat),
                ("XDG_RUNTIME_DIR", "/run/user/1001"),
                ("LD_LIBRARY_PATH", "/steam"),
            ];
            let mut l = launch(&t, &all);
            l.same_drive = if here { |_, _| Ok(true) } else { |_, _| Ok(false) };
            l.copy_saves_after(Some("613830")).unwrap();
            let calls = fs::read_to_string(t.p("calls")).unwrap_or_default();
            let _ = fs::remove_file(t.p("calls"));
            calls
        };
        assert_eq!(
            run(&compat, true),
            "--user start --no-block steamling-card-saves@613830.service /run/user/1001 none\n"
        );
        // on the card itself, or not a card's at all
        assert_eq!(run(&compat, false), "");
        assert_eq!(run(&t.p("home/compatdata/613830"), true), "");
        // one that hasn't been moved is a link
        let link = t.p("cards/SD/steamapps/compatdata/7");
        std::os::unix::fs::symlink(&compat, &link).unwrap();
        assert_eq!(run(&link, true), "");
    }

    #[test]
    fn old_caches_move_in_or_go() {
        let t = Tmp::new("oldcaches");
        t.write("home/.cache/steamling-fex-cache/613830/DiskCache/abc/RWCacheDB.foz", "x");
        let base = t.p("home/.cache/steamling-steam-cache");
        let (old, recent, stale_fex) =
            (format!("{base}/100"), format!("{base}/200"), t.p("home/.cache/steamling-fex-cache/300"));
        for d in [&old, &recent, &stale_fex] {
            fs::create_dir_all(format!("{d}/x")).unwrap();
        }
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(90 * 86400);
        for d in [&old, &stale_fex] {
            fs::File::open(d)
                .unwrap()
                .set_times(fs::FileTimes::new().set_modified(long_ago).set_accessed(long_ago))
                .unwrap();
        }
        relocate(&t, true, &[]);
        assert_eq!(
            fs::read_to_string(t.p("home/.cache/steamling-steam-cache/613830/fex-emu/DiskCache/abc/RWCacheDB.foz"))
                .unwrap(),
            "x"
        );
        assert!(!Path::new(&old).exists() && !Path::new(&stale_fex).exists() && Path::new(&recent).exists());
    }

    #[test]
    fn the_drive_check_follows_the_nearest_existing_folder() {
        let t = Tmp::new("drive");
        let here = t.mkdir("a");
        assert!(same_drive(&format!("{here}/not/yet/made"), &t.0).unwrap());
    }

    // ------------------------------------------------------------------ prefix links

    struct Links {
        t: Tmp,
        current: String,
        other: String,
        compat: String,
        sys32: String,
        foreign: Vec<&'static str>,
        kept: Vec<&'static str>,
    }

    fn links() -> Links {
        let t = Tmp::new("links");
        let (current, other) = (t.p("current"), t.p("other"));
        for tool in [&current, &other] {
            fs::create_dir_all(format!("{tool}/files/lib/wine/aarch64-windows")).unwrap();
            fs::create_dir_all(format!("{tool}/files/share/default_pfx_arm64/drive_c/windows/system32")).unwrap();
            fs::write(format!("{tool}/proton"), "").unwrap();
        }
        fs::write(format!("{current}/files/share/default_pfx_arm64/drive_c/windows/system32/kernel32.dll"), "")
            .unwrap();
        let compat = t.p("compatdata");
        let sys32 = format!("{compat}/pfx/drive_c/windows/system32");
        fs::create_dir_all(format!("{sys32}/drivers")).unwrap();
        std::os::unix::fs::symlink(&current, t.p("current-link")).unwrap();
        let root = t.0.clone();
        let all = [
            // only another Proton ships these: they go, even when that Proton is gone
            ("wpcap.dll", format!("{other}/files/lib/wine/aarch64-windows/wpcap.dll"), true),
            ("drivers/wdfldr.sys", format!("{root}/removed/files/lib/wine/aarch64-windows/wdfldr.sys"), true),
            ("umu.exe", format!("{root}/old/files/lib64/wine/umu.exe"), true),
            // the running Proton's own link, also through a symlinked path
            ("winepulse.drv", format!("{root}/current-link/files/lib/wine/aarch64-windows/winepulse.drv"), false),
            ("icuuc68.dll", format!("{current}/files/lib/wine/icu/aarch64-windows/icuuc68.dll"), false),
            // in the running Proton's template, so Proton relinks it itself
            ("kernel32.dll", format!("{other}/files/lib/wine/aarch64-windows/kernel32.dll"), false),
            // not a Wine builtin
            ("game.dll", "/opt/somewhere/game.dll".to_string(), false),
        ];
        for (rel, target, _) in &all {
            std::os::unix::fs::symlink(target, format!("{sys32}/{rel}")).unwrap();
        }
        fs::write(format!("{sys32}/native.dll"), "").unwrap();
        let foreign = all.iter().filter(|a| a.2).map(|a| a.0).collect();
        let kept = all.iter().filter(|a| !a.2).map(|a| a.0).collect();
        Links { t, current, other, compat, sys32, foreign, kept }
    }

    impl Links {
        fn run(&self, tool: Option<&str>) {
            launch(&self.t, &[("STEAM_COMPAT_DATA_PATH", &self.compat)]).mend_foreign_builtin_links(tool).unwrap();
        }
        fn present(&self, rel: &str) -> bool {
            lexists(&format!("{}/{rel}", self.sys32))
        }
    }

    #[test]
    fn links_into_another_wine_go() {
        let x = links();
        x.run(Some(&x.current));
        assert!(!x.foreign.iter().any(|r| x.present(r)));
        assert!(x.kept.iter().chain(&["native.dll"]).all(|r| x.present(r)));
    }

    #[test]
    fn links_to_a_library_this_wine_has_too_lead_to_it() {
        let x = links();
        let wine = |tool: &str, rel: &str| format!("{tool}/files/lib/wine/{rel}");
        for rel in ["aarch64-windows/mscorlib.dll", "aarch64-windows/ported.dll", "i386-windows/mscorlib.dll"] {
            fs::create_dir_all(parent(&wine(&x.current, rel))).unwrap();
            fs::write(wine(&x.current, rel), "").unwrap();
        }
        let net = format!("{}/pfx/drive_c/windows/Microsoft.NET", x.compat);
        let put = || {
            for (rel, target) in [
                ("Framework/mscorlib.dll", wine(&x.other, "i386-windows/mscorlib.dll")),
                ("Framework64/mscorlib.dll", wine(&x.other, "aarch64-windows/mscorlib.dll")),
                // an x86 Proton's 64-bit library is ARM's here
                ("Framework64/ported.dll", wine(&x.other, "x86_64-windows/ported.dll")),
            ] {
                let link = format!("{net}/{rel}");
                fs::create_dir_all(parent(&link)).unwrap();
                let _ = fs::remove_file(&link);
                std::os::unix::fs::symlink(target, link).unwrap();
            }
            let _ = fs::remove_file(format!("{}/.steamling-last-proton", x.compat));
        };
        let leads = |rel: &str| fs::read_link(format!("{net}/{rel}")).unwrap().to_string_lossy().into_owned();
        put();
        x.run(Some(&x.current));
        assert_eq!(leads("Framework/mscorlib.dll"), wine(&x.current, "i386-windows/mscorlib.dll"));
        assert_eq!(leads("Framework64/mscorlib.dll"), wine(&x.current, "aarch64-windows/mscorlib.dll"));
        assert_eq!(leads("Framework64/ported.dll"), wine(&x.current, "aarch64-windows/ported.dll"));
        // Proton-GE makes copies, but only from a folder of the same name
        fs::write(format!("{}/proton", x.current), "    def replace_foreign_builtin_links(self):\n").unwrap();
        put();
        x.run(Some(&x.current));
        assert_eq!(leads("Framework/mscorlib.dll"), wine(&x.other, "i386-windows/mscorlib.dll"));
        assert_eq!(leads("Framework64/ported.dll"), wine(&x.current, "aarch64-windows/ported.dll"));
        assert!(!x.foreign.iter().any(|r| x.present(r)));
    }

    #[test]
    fn the_prefix_is_walked_only_when_the_proton_changed() {
        let x = links();
        x.run(Some(&x.current));
        std::os::unix::fs::symlink(
            x.t.p("third/files/lib/wine/aarch64-windows/x.dll"),
            format!("{}/late.dll", x.sys32),
        )
        .unwrap();
        x.run(Some(&x.current));
        assert!(x.present("late.dll"));
        x.run(Some(&x.other));
        assert!(!x.present("late.dll"));
    }

    #[test]
    fn prefixes_and_protons_not_ready_are_left_alone() {
        let x = links();
        x.run(None);
        assert!(x.present("wpcap.dll"));
        fs::remove_dir_all(x.t.p("current/files/share/default_pfx_arm64")).unwrap();
        x.run(Some(&x.current));
        assert!(x.present("wpcap.dll"));
        // a prefix not made yet only records the Proton
        let x = links();
        fs::remove_dir_all(format!("{}/pfx", x.compat)).unwrap();
        x.run(Some(&x.current));
        assert_eq!(
            py::strip(&fs::read_to_string(format!("{}/.steamling-last-proton", x.compat)).unwrap()),
            py::realpath(&x.current)
        );
    }

    #[test]
    fn empty_libraries_are_copied_again() {
        let t = Tmp::new("empty");
        let compat = t.mkdir("compat");
        t.write("compat/config_info", "11.0-100");
        let empty = t.write("compat/pfx/drive_c/windows/system32/ucrtbase.dll", "");
        let data = t.write("compat/pfx/drive_c/windows/system32/.keep", "");
        let whole = t.write("compat/pfx/drive_c/windows/syswow64/ucrtbase.dll", "MZ");
        let link = t.p("compat/pfx/drive_c/windows/syswow64/d3d9.dll");
        std::os::unix::fs::symlink(&empty, &link).unwrap();
        let run = || launch(&t, &[("STEAM_COMPAT_DATA_PATH", &compat)]).drop_empty_libraries(Some("/proton")).unwrap();
        run();
        assert!(!lexists(&empty) && lexists(&data) && lexists(&whole) && lexists(&link));
        assert!(!lexists(&t.p("compat/config_info")));
        // nothing to do: Proton isn't made to go through it all again
        t.write("compat/config_info", "11.0-100");
        run();
        assert!(lexists(&t.p("compat/config_info")));
    }

    // ------------------------------------------------------------------ NeuralScale

    struct Ns {
        t: Tmp,
        game: String,
        manifest: String,
        cache: String,
        tool: String,
    }

    fn ns() -> Ns {
        let t = Tmp::new("ns");
        let game = t.mkdir("library/steamapps/common/Some Game");
        t.mkdir("library/steamapps/common/Some Game/Engine/Binaries/ThirdParty/NVIDIA/NGX/Win64");
        t.write("library/steamapps/common/Some Game/Game.exe", "");
        let manifest = t.write(
            "library/steamapps/appmanifest_1091500.acf",
            "\"AppState\"\n{\n\t\"appid\"\t\t\"1091500\"\n\t\"buildid\"\t\t\"100\"\n}\n",
        );
        // an ARM Proton with NeuralScale installed
        let tool = t.mkdir("Proton 11.0 (ARM64)");
        t.mkdir("Proton 11.0 (ARM64)/files/lib/wine/aarch64-windows");
        t.write("Proton 11.0 (ARM64)/proton", "dllpaths.append(os.environ[\"WINEDLLPATH\"])\n");
        t.mkdir("neuralscale/dll");
        t.write("neuralscale/VERSION", "20261207-1\n");
        t.write("layer.json", "{}");
        let cache = t.p("xdg/steamling-neuralscale");
        Ns { t, game, manifest, cache, tool }
    }

    impl Ns {
        fn ship_dlss(&self, name: &str) {
            fs::write(format!("{}/Engine/Binaries/ThirdParty/NVIDIA/NGX/Win64/{name}", self.game), "").unwrap();
        }
        fn launch(&self, env: &[(&str, &str)]) -> Launch {
            let xdg = self.t.p("xdg");
            let mut all = vec![("STEAM_COMPAT_INSTALL_PATH", self.game.as_str()), ("XDG_CACHE_HOME", xdg.as_str())];
            all.extend_from_slice(env);
            launch(&self.t, &all)
        }
        fn run(&self, s: Value, env: &[(&str, &str)]) -> Launch {
            let mut l = self.launch(env);
            l.apply_upscaler(&settings(s), Some("1091500"), Some(&self.tool)).unwrap();
            l
        }
    }

    #[test]
    fn dlss_is_found_deep_in_the_folder_whatever_its_case() {
        let x = ns();
        x.ship_dlss("NVNGX_DLSS.DLL");
        let look = |x: &Ns| find_upscalers(&x.game, Instant::now() + Duration::from_secs(5));
        assert_eq!(look(&x), Some(Upscalers { dlss: true, ..Default::default() }));
        let x = ns();
        x.ship_dlss("nvngx_dlssg.dll"); // frame generation alone is not DLSS
        assert_eq!(look(&x), Some(Upscalers::default()));
        for i in 0..600 {
            fs::write(format!("{}/file{i}.pak", x.game), "").unwrap();
        }
        assert_eq!(find_upscalers(&x.game, Instant::now() - Duration::from_secs(1)), None);
    }

    const DLSS: Upscalers = Upscalers { dlss: true, others: Vec::new(), anti_cheat: false };

    fn nothing_after_a_while(_: &str, _: Instant) -> Option<Upscalers> {
        std::thread::sleep(NS_DLSS_QUICK * 2);
        Some(Upscalers::default())
    }

    #[test]
    fn the_answer_is_kept_for_the_build() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        let mut l = x.launch(&[]);
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(DLSS));
        l.find_upscalers = |_, _| panic!("looked again");
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(DLSS));
        let saved = read_json(&format!("{}/dlss.json", x.cache)).unwrap();
        assert_eq!(saved["1091500"], json!({"path": x.game, "build": "100", "drive": drive_of(&x.game), "dlss": true}));
        assert!(fs::read_to_string(format!("{}/dlss.json", x.cache))
            .unwrap()
            .starts_with("{\n \"1091500\": {\n  \"build\""));
    }

    #[test]
    fn an_update_looks_again() {
        let x = ns();
        let mut l = x.launch(&[]);
        l.find_upscalers = nothing_after_a_while;
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(Upscalers::default()));
        x.ship_dlss("nvngx_dlss.dll");
        l.find_upscalers = find_upscalers;
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(Upscalers::default()));
        fs::write(&x.manifest, fs::read_to_string(&x.manifest).unwrap().replace("\"100\"", "\"101\"")).unwrap();
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(DLSS));
    }

    #[test]
    fn a_mod_is_noticed_without_an_update() {
        let x = ns();
        let mut l = x.launch(&[]);
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(Upscalers::default()));
        x.ship_dlss("nvngx_dlss.dll");
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), Some(DLSS));
    }

    #[test]
    fn an_answer_from_before_fsr_counted_is_not_kept() {
        let x = ns();
        fs::create_dir_all(&x.cache).unwrap();
        let old = json!({"1091500": {"path": x.game, "build": "100", "dlss": false}});
        fs::write(format!("{}/dlss.json", x.cache), old.to_string()).unwrap();
        x.ship_dlss("libxess.dll");
        let found = x.launch(&[]).ns_upscalers(Some("1091500"), &x.cache).unwrap().unwrap();
        assert_eq!(found.others.len(), 1);
    }

    #[test]
    fn a_game_steam_did_not_install_is_not_looked_through() {
        let x = ns();
        fs::remove_file(&x.manifest).unwrap();
        x.ship_dlss("nvngx_dlss.dll");
        assert_eq!(x.launch(&[]).ns_upscalers(Some("1091500"), &x.cache).unwrap(), None);
        assert_eq!(
            x.launch(&[("STEAM_COMPAT_INSTALL_PATH", "")]).ns_upscalers(Some("1091500"), &x.cache).unwrap(),
            None
        );
    }

    thread_local! {
        static LOOKS: Cell<i64> = const { Cell::new(0) };
    }

    #[test]
    fn a_slow_folder_is_tried_a_few_times_then_left() {
        let x = ns();
        let mut l = x.launch(&[]);
        l.find_upscalers = |_, _| {
            LOOKS.with(|n| n.set(n.get() + 1));
            None
        };
        for _ in 0..5 {
            assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), None);
        }
        assert_eq!(LOOKS.with(Cell::get), NS_DLSS_TRIES);
    }

    /// systemctl that writes down what it's asked for.
    fn systemctl(t: &Tmp) {
        t.write("systemctl", &format!("#!/bin/sh\necho \"$*\" >> {}\n", t.p("calls")));
        fs::set_permissions(t.p("systemctl"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_look_cut_short_is_finished_while_the_game_runs() {
        let x = ns();
        systemctl(&x.t);
        x.ship_dlss("libxess.dll");
        let mut l = x.launch(&[]);
        l.find_upscalers = |_, _| None;
        assert_eq!(l.ns_upscalers(Some("1091500"), &x.cache).unwrap(), None);
        let calls = fs::read_to_string(x.t.p("calls")).unwrap();
        assert_eq!(calls, "--user start --no-block steamling-upscaler-look@1091500.service\n");
        // what that runs
        l.find_upscalers = find_upscalers;
        l.ns_look("1091500").unwrap();
        // and the next launch goes by it, without a look of its own
        l.find_upscalers = |_, _| panic!("looked again");
        let found = l.ns_upscalers(Some("1091500"), &x.cache).unwrap().unwrap();
        assert!(!found.dlss && found.others.len() == 1);
        // nothing to do for a game that's known, or that isn't
        l.ns_look("1091500").unwrap();
        l.ns_look("5").unwrap();
    }

    #[test]
    fn a_look_that_was_overtaken_says_nothing() {
        let x = ns();
        let mut l = x.launch(&[]);
        l.find_upscalers = |_, _| None;
        l.ns_upscalers(Some("1091500"), &x.cache).unwrap();
        // the card was pulled out meanwhile
        assert!(l.ns_look("1091500").is_err());
        l.find_upscalers = |_, _| Some(Upscalers::default());
        fs::write(&x.manifest, fs::read_to_string(&x.manifest).unwrap().replace("\"100\"", "\"101\"")).unwrap();
        l.ns_look("1091500").unwrap();
        let saved = read_json(&format!("{}/dlss.json", x.cache)).unwrap();
        assert_eq!((&saved["1091500"]["build"], &saved["1091500"]["dlss"]), (&json!("100"), &Value::Null));
    }

    #[test]
    fn another_card_with_the_same_name_is_looked_through() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        let old = |found: Value| {
            let mut e = settings(json!({"path": x.game, "build": "100", "drive": "abc"}));
            e.extend(settings(found));
            fs::create_dir_all(&x.cache).unwrap();
            fs::write(format!("{}/dlss.json", x.cache), json!({"1091500": e}).to_string()).unwrap();
            x.launch(&[]).ns_upscalers(Some("1091500"), &x.cache).unwrap()
        };
        assert_eq!(old(json!({"dlss": null, "tries": NS_DLSS_TRIES})), Some(DLSS));
        assert_eq!(old(json!({"dlss": false, "others": [], "antiCheat": false, "slow": true})), Some(DLSS));
        assert!(
            !drive_of(&x.game).is_empty() && drive_of(&x.game) == drive_of("/tmp") && drive_of("/nowhere").is_empty()
        );
        assert_eq!(find_upscalers("/nowhere", Instant::now() + Duration::from_secs(5)), None);
    }

    #[test]
    fn automatic_turns_the_upscaler_on_in_a_game_with_dlss() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        let l = x.run(json!({"upscalerAuto": "fsr4_1_lite_gpu"}), &[]);
        assert_eq!(env_of(&l, "NEURALSCALE").as_deref(), Some("fsr4_1_lite_gpu"));
        assert!(env_of(&l, "VK_INSTANCE_LAYERS").unwrap().contains(NS_LAYER));
        assert!(fs::read_to_string(format!("{}/ctrl/1091500.txt", x.cache))
            .unwrap()
            .contains("backend=fsr4_1_lite_gpu"));
        assert_eq!(env_of(&l, "NEURALSCALE_DIR").unwrap(), format!("{}/20261207-1", x.cache));
        assert!(
            is_file(&format!("{}/20261207-1/.complete", x.cache))
                && is_file(&format!("{}/20261207-1/VERSION", x.cache))
        );
        // not in a game without DLSS
        let y = ns();
        let l = y.run(json!({"upscalerAuto": "fsr4_1_lite_gpu"}), &[]);
        assert!(env_of(&l, "NEURALSCALE").is_none() && env_of(&l, "VK_INSTANCE_LAYERS").is_none());
    }

    #[test]
    fn lower_graphics_reach_every_game() {
        let x = ns();
        let run = |s: Value, env: &[(&str, &str)]| {
            let mut l = x.run(s.clone(), env);
            l.apply_low_graphics_layer(&settings(s), Some(&x.tool)).unwrap();
            assert_eq!(env_of(&l, "NEURALSCALE_VRAM_MB").is_some(), env_of(&l, "NEURALSCALE_TEXTURES").is_some());
            ["NEURALSCALE", "NEURALSCALE_TEXTURES", "NEURALSCALE_RENDER", "VK_INSTANCE_LAYERS"].map(|k| env_of(&l, k))
        };
        let some = |all: [&str; 4]| all.map(|v| Some(v.to_string()));
        // without an upscaler, the layer is only there for the textures
        assert_eq!(run(json!({"lowerGraphics": "low"}), &[]), some(["off", "low", "58", NS_LAYER]));
        assert_eq!(
            run(json!({"lowerGraphics": "lowest", "upscaler": "steamling"}), &[("NEURALSCALE_RENDER", "33")]),
            some(["steamling", "lowest", "33", NS_LAYER])
        );
        assert_eq!(run(json!({}), &[]), [None, None, None, None]);
        assert!(run(json!({"lowerGraphics": "low"}), &[("STEAMLING_GRAPHICS", "off")])[1].is_none());
    }

    #[test]
    fn a_game_that_never_gets_going_is_left_alone() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        let auto = json!({"upscalerAuto": "steamling"});
        let start = || {
            let l = x.run(auto.clone(), &[]);
            assert_eq!(env_of(&l, "NEURALSCALE").is_some(), env_of(&l, "NEURALSCALE_TRIAL_FILE").is_some());
            env_of(&l, "NEURALSCALE_TRIAL_FILE")
        };
        let note = start().unwrap();
        assert_eq!(note, format!("{}/trial/1091500", x.cache));
        // the layer saw it run
        fs::remove_file(&note).unwrap();
        assert!(start().is_some() && start().is_some());
        assert!(start().is_none() && start().is_none());
        assert!(fs::read_to_string(&note).unwrap().starts_with("3\n"));
        // a pick for the game itself is no trial
        let l = x.run(json!({"upscalerAuto": "steamling", "upscaler": "steamling"}), &[]);
        assert!(env_of(&l, "NEURALSCALE").is_some() && env_of(&l, "NEURALSCALE_TRIAL_FILE").is_none());
        // it gets another try after an update
        fs::write(&x.manifest, fs::read_to_string(&x.manifest).unwrap().replace("\"100\"", "\"101\"")).unwrap();
        assert!(start().is_some());
    }

    #[test]
    fn a_first_launch_gets_the_dlls_too() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        for name in NS_PREFIX_DLLS {
            x.t.write(&format!("neuralscale/dll/{name}"), "ours");
        }
        let compat = x.t.mkdir("compatdata/1091500");
        let env = [("STEAM_COMPAT_DATA_PATH", compat.as_str())];
        let there = |name: &str| fs::read_to_string(format!("{compat}/pfx/drive_c/windows/system32/{name}")).ok();
        // a game without an upscaler gets no prefix ahead of time
        x.run(json!({}), &env);
        assert!(!lexists(&format!("{compat}/pfx")));
        x.run(json!({"upscaler": "steamling"}), &env);
        assert!(
            NS_PREFIX_DLLS.iter().all(|n| there(n).as_deref() == Some("ours")) && there(NS_PREFIX_MARKER).is_some()
        );
        // one with saves from Steam's cloud in it does, too
        x.t.write("compatdata/1091500/pfx/drive_c/users/steamuser/save", "1");
        fs::remove_dir_all(format!("{compat}/pfx/drive_c/windows")).unwrap();
        x.run(json!({"upscaler": "steamling"}), &env);
        assert!(there("nvngx.dll").is_some());
        // but one that Proton hasn't finished isn't touched
        fs::remove_dir_all(format!("{compat}/pfx/drive_c/windows/system32")).unwrap();
        x.run(json!({"upscaler": "steamling"}), &env);
        assert!(there("nvngx.dll").is_none());
    }

    #[test]
    fn the_prefix_learns_to_trust_our_signing_cert() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        for name in NS_PREFIX_DLLS {
            x.t.write(&format!("neuralscale/dll/{name}"), "ours");
        }
        x.t.write("neuralscale/ngx-ca.sha1", "AB12CD34EF56\n");
        x.t.write(
            "neuralscale/ngx-ca.reg",
            "[Software\\\\Microsoft\\\\SystemCertificates\\\\Root\\\\Certificates\\\\AB12CD34EF56]\n\"Blob\"=hex:20,00\n",
        );
        let compat = x.t.mkdir("compatdata/1091500");
        let env = [("STEAM_COMPAT_DATA_PATH", compat.as_str())];
        let sysreg = format!("{compat}/pfx/system.reg");
        // before Proton has built the prefix there's no system.reg, and we don't create one
        x.run(json!({"upscaler": "steamling"}), &env);
        assert!(!lexists(&sysreg));
        // once it exists, a launch appends our cert so the game's NGX loader will accept the bridge
        x.t.write("compatdata/1091500/pfx/system.reg", "WINE REGISTRY Version 2\n\n");
        x.run(json!({"upscaler": "steamling"}), &env);
        let after = fs::read_to_string(&sysreg).unwrap();
        assert!(after.contains("AB12CD34EF56") && after.contains("SystemCertificates"));
        // and a second launch doesn't add it again
        x.run(json!({"upscaler": "steamling"}), &env);
        assert_eq!(fs::read_to_string(&sysreg).unwrap(), after);
    }

    #[test]
    fn the_status_is_kept_in_memory() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        let link = format!("{}/status", x.cache);
        let told = || env_of(&x.run(json!({"upscaler": "fsr3"}), &[]), "NEURALSCALE_STATUS_FILE").unwrap();
        // with nowhere to do that, it's kept where it's looked for
        assert_eq!(told(), format!("{link}/1091500.txt"));
        fs::write(format!("{link}/1091500.txt"), "from before").unwrap();
        x.t.mkdir("shm");
        for _ in 0..2 {
            assert_eq!(told(), x.t.p("shm/neuralscale/1091500.txt"));
            assert_eq!(fs::read_link(&link).unwrap(), Path::new(&x.t.p("shm/neuralscale")));
        }
    }

    #[test]
    fn fsr_and_xess_get_their_dll_from_wine_and_the_game_keeps_its_files() {
        let x = ns();
        x.ship_dlss("libxess.dll");
        x.ship_dlss("amd_fidelityfx_dx12.dll");
        x.t.mkdir("neuralscale/wine/x86_64-windows");
        for name in ["libxess.dll", "amd_fidelityfx_dx12.dll"] {
            x.t.write(&format!("neuralscale/wine/x86_64-windows/{name}"), "ours");
        }
        let l = x.run(json!({"upscalerAuto": "fsr3"}), &[("WINEDLLOVERRIDES", "dxgi=n,b"), ("WINEDLLPATH", "/mine")]);
        let target = format!("{}/20261207-1", x.cache);
        assert_eq!(env_of(&l, "NEURALSCALE").as_deref(), Some("fsr3"));
        assert_eq!(env_of(&l, "WINEDLLOVERRIDES").unwrap(), "dxgi=n,b;amd_fidelityfx_dx12=b,n;libxess=b,n");
        assert_eq!(env_of(&l, "WINEDLLPATH").unwrap(), format!("/mine:{target}/wine"));
        assert_eq!(fs::read_to_string(format!("{target}/wine/x86_64-windows/libxess.dll")).unwrap(), "ours");
        // AMD's file has more in it than upscaling, so the game's own can still be reached
        let originals = env_of(&l, "NEURALSCALE_ORIGINALS").unwrap();
        assert_eq!(originals, format!("{target}/originals/1091500"));
        let copy = fs::symlink_metadata(format!("{originals}/amd_fidelityfx_dx12_original.dll")).unwrap();
        assert!(copy.is_file()); // not a link, which Wine would see through
        assert!(!Path::new(&format!("{originals}/libxess_original.dll")).exists());
        // only DLSS needs an RTX card
        assert_eq!(env_of(&l, "NEURALSCALE_OWN_CARD").as_deref(), Some("1"));
        assert!(env_of(&l, "PROTON_FORCE_NVAPI").is_none() && env_of(&l, "NVIDIA_WINE_DLL_DIR").is_none());
        // a second launch finds everything there already
        x.run(json!({"upscaler": "sgsr2"}), &[]);
    }

    #[test]
    fn an_older_proton_keeps_the_games_own_fsr() {
        let x = ns();
        x.ship_dlss("libxess.dll");
        x.t.mkdir("neuralscale/wine/x86_64-windows");
        x.t.write("neuralscale/wine/x86_64-windows/libxess.dll", "ours");
        x.t.write("Proton 11.0 (ARM64)/proton", "self.env[\"WINEDLLPATH\"] = g_proton.lib_dir\n");
        assert!(env_of(&x.run(json!({"upscalerAuto": "fsr3"}), &[]), "NEURALSCALE").is_none());
        let l = x.run(json!({"upscaler": "fsr3"}), &[]);
        assert!(env_of(&l, "WINEDLLPATH").is_none() && env_of(&l, "NEURALSCALE").is_some());
    }

    #[test]
    fn dlss_comes_before_fsr() {
        let x = ns();
        x.ship_dlss("libxess.dll");
        x.ship_dlss("nvngx_dlss.dll");
        let l = x.run(json!({"upscaler": "fsr3"}), &[]);
        assert!(env_of(&l, "WINEDLLPATH").is_none() && env_of(&l, "NEURALSCALE_OWN_CARD").is_none());
        assert_eq!(env_of(&l, "PROTON_FORCE_NVAPI").as_deref(), Some("1"));
    }

    #[test]
    fn automatic_leaves_fsr_alone_next_to_anti_cheat() {
        let x = ns();
        x.ship_dlss("ffx_fsr2_api_x64.dll");
        fs::create_dir(format!("{}/EasyAntiCheat", x.game)).unwrap();
        x.t.mkdir("neuralscale/wine/x86_64-windows");
        x.t.write("neuralscale/wine/x86_64-windows/ffx_fsr2_api_x64.dll", "ours");
        assert!(env_of(&x.run(json!({"upscalerAuto": "fsr3"}), &[]), "NEURALSCALE").is_none());
        // whoever picks an upscaler for the game itself gets it
        let l = x.run(json!({"upscaler": "fsr3"}), &[]);
        assert_eq!(env_of(&l, "WINEDLLOVERRIDES").as_deref(), Some("ffx_fsr2_api_x64=b,n"));
    }

    #[test]
    fn a_launch_option_says_which_library_to_take() {
        let x = ns();
        x.ship_dlss("libxess.dll");
        x.t.mkdir("neuralscale/wine/x86_64-windows");
        x.t.write("neuralscale/wine/x86_64-windows/libxess.dll", "ours");
        let l = x.run(json!({"upscaler": "fsr3"}), &[("WINEDLLOVERRIDES", "libxess=n")]);
        assert_eq!(env_of(&l, "WINEDLLOVERRIDES").as_deref(), Some("libxess=n"));
    }

    #[test]
    fn the_games_own_pick_and_launch_options_win_over_automatic() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        assert!(env_of(&x.run(json!({"upscalerAuto": "fsr3", "upscaler": ""}), &[]), "NEURALSCALE").is_none());
        assert_eq!(
            env_of(&x.run(json!({"upscalerAuto": "fsr3", "upscaler": "sgsr2"}), &[]), "NEURALSCALE").as_deref(),
            Some("sgsr2")
        );
        assert!(
            env_of(&x.run(json!({"upscalerAuto": "fsr3"}), &[("NEURALSCALE", "off")]), "VK_INSTANCE_LAYERS").is_none()
        );
    }

    #[test]
    fn automatic_is_only_the_gpu_upscalers_and_only_with_proton() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        assert!(env_of(&x.run(json!({"upscalerAuto": "fsr4_1_lite_npu"}), &[]), "NEURALSCALE").is_none());
        let mut l = x.launch(&[]);
        l.apply_upscaler(&settings(json!({"upscalerAuto": "fsr3"})), Some("1091500"), None).unwrap();
        assert!(env_of(&l, "NEURALSCALE").is_none());
        assert!(!Path::new(&format!("{}/dlss.json", x.cache)).exists());
    }

    #[test]
    fn the_npu_gets_everything_it_needs_in_one_folder() {
        let x = ns();
        let mut l = x.launch(&[]);
        let target = x.t.p("staged");
        // nothing without the part that runs on the NPU
        x.t.write("home/.local/share/neuralscale/qnn/libQnnHtp.so", "htp");
        fs::create_dir_all(x.t.p("lib")).unwrap();
        fs::copy("/proc/self/exe", x.t.p("lib/libcdsprpc.so.1")).unwrap();
        l.ns_stage_npu(&target).unwrap();
        assert!(!Path::new(&target).exists() && env_of(&l, "ADSP_LIBRARY_PATH").is_none());
        x.t.write("home/.local/share/neuralscale/qnn/adsp/libQnnHtpV73Skel.so", "skel");
        l.ns_stage_npu(&target).unwrap();
        for file in ["libQnnHtp.so", "libcdsprpc.so", "adsp/libQnnHtpV73Skel.so", "host/libcdsprpc.so.1"] {
            assert!(is_file(&format!("{target}/npu/{file}")), "{file}");
        }
        // what the library links comes along, but the C library has to be the container's own
        let host: Vec<String> = fs::read_dir(format!("{target}/npu/host"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(!host.iter().any(|n| NS_GLIBC_LIBS.iter().any(|g| n.starts_with(g))), "{host:?}");
        assert_eq!(env_of(&l, "ADSP_LIBRARY_PATH").unwrap(), format!("{target}/npu/adsp"));
    }

    // What Governor's upscaler.py writes into the control file mid-game has to match.
    #[test]
    fn ctrl_text_matches_governor() {
        for backend in ["", "fsr3", "sgsr2"] {
            for (sharpness, value) in
                [("", "0.55"), ("0", "0.00"), ("40", "0.40"), ("100", "1.00"), ("250", "0.55"), ("x", "0.55")]
            {
                let want = if backend.is_empty() {
                    format!("enabled=0\nsharpness={value}\n")
                } else {
                    format!("enabled=1\nbackend={backend}\nsharpness={value}\n")
                };
                assert_eq!(ns_ctrl_text(backend, sharpness), want);
            }
        }
    }

    #[test]
    fn launch_options_win_over_the_saved_settings() {
        let t = Tmp::new("nsopts");
        let saved = settings(json!({"upscaler": "fsr3", "upscalerSharpness": "40"}));
        let (s, from) = launch(&t, &[("NEURALSCALE", "sgsr2"), ("NEURALSCALE_COLOR", "pq")]).ns_launch_options(&saved);
        assert_eq!(
            (Value::Object(s), from),
            (json!({"upscaler": "sgsr2", "upscalerSharpness": "40", "upscalerColor": "pq"}), true)
        );
        assert_eq!(launch(&t, &[("NEURALSCALE", "off")]).ns_launch_options(&saved).0["upscaler"], "");
        assert_eq!(launch(&t, &[]).ns_launch_options(&saved), (saved, false));
    }

    #[test]
    fn old_upscaler_names_still_work() {
        let x = ns();
        x.ship_dlss("nvngx_dlss.dll");
        for (old, new) in NS_RETIRED {
            for (saved, env) in [
                (json!({"upscaler": old}), vec![]),
                (json!({"upscalerAuto": old}), vec![]),
                (json!({}), vec![("NEURALSCALE", old)]),
            ] {
                let l = x.run(saved, &env);
                assert_eq!(env_of(&l, "NEURALSCALE").as_deref(), Some(new));
            }
        }
    }

    #[test]
    fn the_detailed_log_goes_to_a_file() {
        let t = Tmp::new("nslog");
        let xdg = t.p("xdg");
        for (s, env) in [(json!({"upscalerLog": true}), vec![]), (json!({}), vec![("NEURALSCALE_LOG", "2")])] {
            let mut all = vec![("XDG_CACHE_HOME", xdg.as_str())];
            all.extend(env);
            let mut l = launch(&t, &all);
            l.ns_game_fixes(&settings(s)).unwrap();
            assert_eq!(env_of(&l, "PROTON_LOG").as_deref(), Some("1"));
            assert_eq!(env_of(&l, "PROTON_LOG_DIR").unwrap(), format!("{xdg}/steamling-neuralscale/logs"));
            assert_eq!(env_of(&l, "NEURALSCALE_LOG").as_deref(), Some("2"));
            assert!(is_dir(&format!("{xdg}/steamling-neuralscale/logs")));
        }
    }

    // ------------------------------------------------------------------ the rest

    #[test]
    fn settings_merge_and_env_vars() {
        let t = Tmp::new("settings");
        t.write("etc/game-tweaks.json", r#"{"global": {"disableXalia": false}, "games": {"5": {"enabled": true, "envVars": "A=1 B='two words' 1X=no PROTON_USE_XALIA=1", "audioLatency": "60"}, "6": {"enabled": false, "envVars": "C=3"}}}"#);
        let mut l = launch(&t, &[("A", "launch-option")]);
        let defaults = json!({"global": {"fanMode": "quiet"}, "games": {}});
        let tweaks = l.load_tweaks(&defaults).unwrap();
        let s = Launch::merged_settings(&tweaks, Some("5")).unwrap();
        assert_eq!(s["fanMode"], "quiet");
        l.apply_audio_latency(&s).unwrap();
        l.apply_env_vars(&s).unwrap();
        l.apply_proton_extras(&s).unwrap();
        assert_eq!(
            (env_of(&l, "A"), env_of(&l, "B"), env_of(&l, "1X")),
            (Some("launch-option".into()), Some("two words".into()), None)
        );
        assert_eq!(
            (env_of(&l, "PULSE_LATENCY_MSEC").as_deref(), env_of(&l, "PROTON_USE_XALIA").as_deref()),
            (Some("60"), Some("1"))
        );
        assert_eq!(
            (env_of(&l, "PROTON_FSR4_UPGRADE").as_deref(), env_of(&l, "PROTON_DXVK_SAREK").as_deref()),
            (Some("0"), Some("0"))
        );
        assert!(!Launch::merged_settings(&tweaks, Some("6")).unwrap().contains_key("envVars"));
    }

    /// What Steam starts, with one of its containers around Proton.
    fn command(tool: &str, program: &str, more: &[&str]) -> Vec<OsString> {
        let proton = format!("{tool}/proton");
        let head = ["AppId=5", "--", "/slr/_v2-entry-point", "--verb=waitforexitandrun", "--", &proton];
        head.iter().chain(&["waitforexitandrun", program]).chain(more).map(OsString::from).collect()
    }

    #[test]
    fn games_get_their_fixes() {
        let t = Tmp::new("fixes");
        let tool = arm_proton(&t);
        let run = |game: &str, program: &str, more: &[&str], env: &[(&str, &str)]| {
            let mut l = launch(&t, env);
            let mut args = command(&tool, program, more);
            let before = args.len();
            l.apply_game_fixes(&mut args, Some(game), Some(&tool)).unwrap();
            let added: Vec<String> = args[before..].iter().map(|a| a.to_string_lossy().into_owned()).collect();
            (l, added)
        };
        let (l, added) = run("292030", "/g/bin/x64_dx12/witcher3.exe", &["-x"], &[]);
        assert_eq!(env_of(&l, "VKD3D_FEATURE_LEVEL").as_deref(), Some("12_0"));
        assert_eq!(env_of(&l, "DOTNET_EnableWriteXorExecute").as_deref(), Some("0"));
        assert!(added.is_empty() && !l.env.has("WINEDLLOVERRIDES"));
        // the user's own wins, and all of it can be turned off
        let (l, _) = run("292030", "/g/witcher3.exe", &[], &[("VKD3D_FEATURE_LEVEL", "12_1")]);
        assert_eq!(env_of(&l, "VKD3D_FEATURE_LEVEL").as_deref(), Some("12_1"));
        let (l, _) = run("292030", "/g/witcher3.exe", &[], &[("STEAMLING_GAME_FIXES", "0")]);
        assert!(!l.env.has("VKD3D_FEATURE_LEVEL") && !l.env.has("DOTNET_EnableWriteXorExecute"));
        assert_eq!(env_of(&l, "PROTON_GAME_FIXES").as_deref(), Some("0"));
        let (l, added) = run("2868840", "/g/SlayTheSpire2.exe", &[], &[("WINEDLLOVERRIDES", "dxgi=n")]);
        assert_eq!(added, ["--rendering-driver", "vulkan"]);
        assert_eq!(env_of(&l, "WINEDLLOVERRIDES").as_deref(), Some("dxgi=n;tabtip.exe=d"));
        let (_, added) = run("2868840", "/g/SlayTheSpire2.exe", &["--rendering-driver", "d3d12"], &[]);
        assert!(added.is_empty());
        // a launcher that gives way to its game
        let launcher = t.write("er/start_protected_game.exe", "MZ");
        let game = t.write("er/eldenring.exe", "MZ");
        t.write("er/EasyAntiCheat/settings.json", r#"{"executable": "eldenring.exe"}"#);
        let mut args = command(&tool, &launcher, &["-a"]);
        launch(&t, &[]).apply_game_fixes(&mut args, Some("1245620"), Some(&tool)).unwrap();
        assert_eq!(args, command(&tool, &game, &["-a"]));
        // a Linux game
        let mut l = launch(&t, &[]);
        l.apply_game_fixes(&mut vec!["AppId=5".into(), "/g/game".into()], Some("292030"), None).unwrap();
        assert!(!l.env.has("VKD3D_FEATURE_LEVEL"));
    }

    #[test]
    fn the_cores_wine_tells_a_game_about() {
        const OURS: &str = "5:3,4,5,6,7";
        let t = Tmp::new("cores");
        t.write("steam-env", &format!("export WINE_CPU_TOPOLOGY={OURS} PROTON_CPU_TOPOLOGY={OURS}\n"));
        let tool = arm_proton(&t);
        let table = "default_cpu_limit = {\n    \"19900\"     :  \"16\",  # Far Cry 2\n    \"2229830\"   :  \"1\",   \
                     # Command & Conquer\n    \"11440\"     :  \"4\",   # DiRT\n    \"1038250\"   :  \"P\",\n}\n";
        t.write("Proton 11.0 (ARM64)/proton", table);
        let run = |tool: Option<&str>, game: &str, wine: &str, proton: &str, vars: &str| {
            let env = [("SteamGameId", game), ("WINE_CPU_TOPOLOGY", wine), ("PROTON_CPU_TOPOLOGY", proton)];
            let mut l = launch(&t, &env);
            l.apply_env_vars(&settings(json!({"envVars": vars}))).unwrap();
            l.apply_cpu_topology(tool).unwrap();
            env_of(&l, "PROTON_CPU_TOPOLOGY").unwrap()
        };
        let tool = Some(tool.as_str());
        assert_eq!(run(tool, "5", OURS, OURS, ""), OURS);
        // Proton's own list, as far as it's below what the game gets anyway
        assert_eq!(run(tool, "11440", OURS, OURS, ""), "4:4,5,6,7");
        assert_eq!(run(tool, "2229830", OURS, OURS, ""), "1:7");
        assert_eq!(run(tool, "19900", OURS, OURS, ""), OURS);
        assert_eq!(run(tool, "1038250", OURS, OURS, ""), OURS);
        // what the user says goes, under either name and from either place
        assert_eq!(run(tool, "11440", "2:6,7", OURS, ""), "2:6,7");
        assert_eq!(run(tool, "11440", OURS, "3:5,6,7", ""), "3:5,6,7");
        assert_eq!(run(tool, "5", OURS, OURS, "WINE_CPU_TOPOLOGY=1:7"), "1:7");
        assert_eq!(run(tool, "11440", OURS, OURS, "PROTON_CPU_TOPOLOGY=8:0,1,2,3,4,5,6,7"), "8:0,1,2,3,4,5,6,7");
        // not a Proton
        assert_eq!(run(None, "11440", "2:6,7", OURS, ""), OURS);
        // a board that doesn't say which cores are big leaves it all to Proton
        let mut l = launch(&t, &[("SteamGameId", "11440")]);
        l.apply_cpu_topology(tool).unwrap();
        assert!(env_of(&l, "PROTON_CPU_TOPOLOGY").is_none() && env_of(&l, "WINE_CPU_TOPOLOGY").is_none());
    }

    #[test]
    fn env_vars_win_over_the_other_tweaks() {
        let t = Tmp::new("envfirst");
        let profiles = json!({
            "defaults": {"global": {}, "games": {}},
            "profiles": {"default": {"config": {}}, "fast": {"config": {"TSOEnabled": "0"}, "steam": "TSOEnabled:0"}},
        });
        t.write("share/fex-profiles.json", &profiles.to_string());
        let run = |tool: &str, vars: &str| {
            let game = json!({"enabled": true, "fexProfile": "fast", "audioLatency": "60", "envVars": vars});
            t.write("etc/game-tweaks.json", &json!({"games": {"5": game}}).to_string());
            let cache = t.p("cache");
            let mut l = launch(&t, &[("STEAM_COMPAT_TOOL_PATHS", tool), ("XDG_CACHE_HOME", &cache)]);
            l.prepare(&mut vec!["AppId=5".into()]);
            l
        };
        // an x86 Proton
        let (x86, arm) = (t.mkdir("Proton 11.0"), arm_proton(&t));
        t.write("Proton 11.0/proton", "");
        t.mkdir("Proton 11.0/files");
        let l = run(&x86, "");
        assert_eq!(env_of(&l, "FEX_TSOENABLED").as_deref(), Some("0"));
        let l = run(&x86, "FEX_TSOENABLED=1 PULSE_LATENCY_MSEC=20");
        assert_eq!(env_of(&l, "FEX_TSOENABLED").as_deref(), Some("1"));
        assert_eq!(env_of(&l, "PULSE_LATENCY_MSEC").as_deref(), Some("20"));
        // an ARM one, whose FEX gets a file
        assert!(env_of(&run(&arm, ""), "FEX_APP_CONFIG").unwrap().ends_with(".json"));
        let own = t.p("mine.json");
        assert_eq!(env_of(&run(&arm, &format!("FEX_APP_CONFIG={own}")), "FEX_APP_CONFIG"), Some(own));
    }

    #[test]
    fn lower_graphics() {
        let t = Tmp::new("graphics");
        let proton = arm_proton(&t);
        let (data, install) = (t.mkdir("data"), t.mkdir("common/FINAL FANTASY VII REMAKE"));
        t.mkdir("common/FINAL FANTASY VII REMAKE/Engine");
        t.mkdir("common/FINAL FANTASY VII REMAKE/End/Content/Paks");
        t.mkdir("data/pfx/drive_c/users/steamuser");
        let ini =
            t.p("data/pfx/drive_c/users/steamuser/Documents/My Games/FINAL FANTASY VII REMAKE/Saved/Config/WindowsNoEditor/Engine.ini");
        let run = |pick: &str, env: &[(&str, &str)]| {
            let paths = [("STEAM_COMPAT_DATA_PATH", data.as_str()), ("STEAM_COMPAT_INSTALL_PATH", install.as_str())];
            let mut l = launch(&t, &[&paths, env].concat());
            l.apply_low_graphics(&settings(json!({"lowerGraphics": pick})), Some(&proton)).unwrap();
            l
        };
        let l = run("low", &[]);
        assert_eq!(env_of(&l, "DXVK_CONFIG").as_deref(), Some("d3d11.maxTessFactor=8"));
        assert_eq!(env_of(&l, "VKD3D_CONFIG").as_deref(), Some("nodxr"));
        assert!(env_of(&l, "WINEDLLOVERRIDES").is_none() && is_file(&ini));
        // the user's own settings stay, and the mod that makes the game read the file is let in
        t.write("common/FINAL FANTASY VII REMAKE/End/Binaries/Win64/xinput1_3.dll", "");
        let l = run(
            "low",
            &[
                ("DXVK_CONFIG", "dxgi.maxFrameRate=30"),
                ("VKD3D_CONFIG", "force_host_cached"),
                ("WINEDLLOVERRIDES", "dxgi=n,b"),
            ],
        );
        assert_eq!(env_of(&l, "DXVK_CONFIG").as_deref(), Some("d3d11.maxTessFactor=8;dxgi.maxFrameRate=30"));
        assert_eq!(env_of(&l, "VKD3D_CONFIG").as_deref(), Some("force_host_cached,nodxr"));
        assert_eq!(env_of(&l, "WINEDLLOVERRIDES").as_deref(), Some("dxgi=n,b;xinput1_3=n,b"));
        assert_eq!(env_of(&run("low", &[("VKD3D_CONFIG", "dxr")]), "VKD3D_CONFIG").as_deref(), Some("dxr"));
        // a launch option wins, and off takes everything back
        let l = run("lowest", &[("STEAMLING_GRAPHICS", "off")]);
        assert!(env_of(&l, "DXVK_CONFIG").is_none() && env_of(&l, "VKD3D_CONFIG").is_none() && !is_file(&ini));
        assert!(env_of(&run("", &[("STEAMLING_GRAPHICS", "Lowest")]), "DXVK_CONFIG").unwrap().contains("Anisotropy"));
        // not a Windows game
        let mut l = launch(&t, &[]);
        l.apply_low_graphics(&settings(json!({"lowerGraphics": "low"})), None).unwrap();
        assert!(env_of(&l, "DXVK_CONFIG").is_none());
    }

    #[test]
    fn mesa_picks_resolve_to_an_installed_driver() {
        let t = Tmp::new("mesa");
        let tool = arm_proton(&t);
        for v in ["25.1.4", "25.2.1", "25.2.10", "25.3.0", "26.0.0rc1"] {
            t.write(&format!("share/vk-arm/{v}/icd.json"), "{}");
        }
        let pick = |value: &str| {
            let mut l = launch(&t, &[]);
            l.apply_mesa_version(&settings(json!({"mesaVersion": value})), Some(&tool)).unwrap();
            (env_of(&l, "VK_DRIVER_FILES").map(|p| name_of(&parent(&p)).to_string()), l.logs.unwrap())
        };
        assert_eq!(pick("25.2").0.as_deref(), Some("25.2.10"));
        assert_eq!(pick("arm:25.1").0.as_deref(), Some("25.1.4"));
        let (got, logs) = pick("24.3");
        assert_eq!(
            (got.as_deref(), logs[0].as_str()),
            (Some("25.1.4"), "no vk-arm turnip payload for mesa 24.3 any more, using the nearest newer series 25.1")
        );
        assert_eq!(pick("x86:25.2").0, None);
        assert_eq!(pick("27.0").0, None);
        assert_eq!(pick("25.2rc").0, None);
    }

    #[test]
    fn game_modes_and_the_amd64_crt() {
        let t = Tmp::new("modes");
        t.mkdir("run");
        let mut l = launch(&t, &[]);
        let line = || fs::read_to_string(t.p("run/game-mode")).unwrap();
        l.apply_game_modes(&settings(json!({})), Some("42")).unwrap();
        assert_eq!(line(), format!("{} - - 42\n", l.pid));
        l.apply_game_modes(&settings(json!({"fanMode": "performance", "lavdMode": "bogus"})), Some("42")).unwrap();
        assert_eq!(line(), format!("{} performance - 42\n", l.pid));
        // a game without picks leaves a running one's alone, and replaces those of one that's gone
        l.apply_game_modes(&settings(json!({})), Some("7")).unwrap();
        assert_eq!(line(), format!("{} performance - 42\n", l.pid));
        t.write("run/game-mode", "999999999 quiet - 42\n");
        l.apply_game_modes(&settings(json!({})), None).unwrap();
        assert_eq!(line(), format!("{} - - -\n", l.pid));
        let tool = arm_proton(&t);
        t.write("Proton 11.0 (ARM64)/files/lib/wine/aarch64-windows/ucrtbase.dll", "arm64x");
        let mut pe = vec![0u8; 0x200];
        pe[0x3c] = 0x80;
        pe[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        let compat = t.mkdir("compat");
        t.mkdir("compat/pfx/drive_c/windows/system32");
        fs::write(t.p("compat/pfx/drive_c/windows/system32/ucrtbase.dll"), &pe).unwrap();
        let mut l = launch(&t, &[("STEAM_COMPAT_DATA_PATH", &compat)]);
        l.heal_arm_prefix(Some(&tool)).unwrap();
        assert!(is_symlink(&t.p("compat/pfx/drive_c/windows/system32/ucrtbase.dll")));
        assert!(is_file(&t.p("compat/pfx/drive_c/windows/system32/ucrtbase.dll.amd64.bak")));
    }

    #[test]
    fn the_appid_and_the_proton() {
        let t = Tmp::new("ids");
        let env = Env(vec![("SteamAppId".into(), "0".into()), ("STEAM_COMPAT_APP_ID".into(), " 42 ".into())]);
        let args: Vec<OsString> = ["/x/proton", "waitforexitandrun", "AppId=7"].iter().map(OsString::from).collect();
        assert_eq!(appid(&args, &env).as_deref(), Some("7"));
        assert_eq!(appid(&args[..2], &env).as_deref(), Some("42"));
        let tool = arm_proton(&t);
        let l = launch(&t, &[("STEAM_COMPAT_TOOL_PATHS", &format!("/nope:{tool}/"))]);
        assert_eq!(l.proton_dir(&[]), Some(tool.clone()));
        let l = launch(&t, &[]);
        assert_eq!(l.proton_dir(&[OsString::from(format!("{tool}//proton"))]), Some(tool));
    }
}
