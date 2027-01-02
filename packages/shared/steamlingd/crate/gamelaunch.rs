// steamling-game-launch - the launch-option prefix Governor writes into every Steam game. Steam
// runs it OUTERMOST, before steam-launch-wrapper and every compat tool, so env set here reaches
// pressure-vessel and Valve's FEX alike. Applies /etc/steamling/game-tweaks.json, then execs the
// command; no tweak may stop the game launching.
//
// It was a Python script; this does what it did, step for step, and starts the game in about a
// millisecond instead of the interpreter's ~60. The environment is kept as Python's os.environ
// kept it (changed in place, new names at the end) and handed to the game with execve.
//
// This file has the launch itself and the settings every game gets. The upscaler, FEX and the
// repairs to a game's Windows prefix each have a file of their own in gamelaunch/.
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
    fex_guest: String,
    game_mode: String,
    ns_data: String,
    ns_layer_arm: String,
    // fex-rootfs writes this only when the x86 layer made it into its image.
    ns_layer_x86: String,
    ns_x86_lib: String,
    ns_cdsprpc: String,
    ns_cdsp_node: String,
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
            fex_guest: "/usr/share/guestos/fex-mesa".into(),
            game_mode: "/run/steamling/game-mode".into(),
            ns_data: "/usr/share/neuralscale".into(),
            ns_layer_arm: "/usr/share/vulkan/explicit_layer.d/VkLayer_steamling_neuralscale.aarch64.json".into(),
            ns_layer_x86: "/usr/share/fex-emu/neuralscale-x86".into(),
            ns_x86_lib: "/usr/lib/neuralscale/x86_64".into(),
            ns_cdsprpc: "/usr/lib/libcdsprpc.so.1".into(),
            ns_cdsp_node: "/dev/fastrpc-cdsp".into(),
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

mod fex;
mod prefix;
#[cfg(test)]
mod testkit;
mod upscaler;

use upscaler::{find_upscalers, Upscalers};
pub use upscaler::{look, sync_upscaler};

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
        // The package list can be newer than the image Steam still has mounted.
        if flavor == "x86" {
            let embedded = fs::read_to_string(&self.sys.container_vk_list).unwrap_or_default();
            if !embedded.split(crate::pyre::is_space).any(|n| n == picked) {
                self.log(&format!("mesa {picked} is not embedded in the FEX rootfs image, using default driver"));
                return Ok(());
            }
            let dir = Path::new(&self.sys.fex_guest).join("usr/share/steamling/vk-x86").join(&picked);
            if !dir.join("icd.json").is_file() || !dir.join("libvulkan_freedreno.so").is_file() {
                self.log(&format!(
                    "mesa {picked} missing from the mounted FEX image, using default driver until reboot"
                ));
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

    /// Governor's Lower Graphics, or the launch option STEAMLING_GRAPHICS=low, lowest or off. Runs
    /// after apply_env_vars, so what the user set for DXVK and vkd3d-proton is known and wins.
    fn apply_low_graphics(
        &mut self,
        settings: &Map<String, Value>,
        tool: Option<&str>,
        game_id: Option<&str>,
    ) -> Result<(), String> {
        if tool.is_none() {
            return Ok(());
        }
        let level = self.graphics_level(settings);
        // Only the Engine.ini part of Low is automatic. Leave the user's resolution,
        // Vulkan layer, VRAM and Direct3D choices alone. An empty pick means Off.
        const HEAVY_UNREAL: &[&str] = &[
            "1462040", // Final Fantasy VII Remake
            "2909400", // Final Fantasy VII Rebirth
            "1903340", // Expedition 33
            "2358720", // Black Myth: Wukong
        ];
        let automatic = game_id.is_some_and(|id| HEAVY_UNREAL.contains(&id))
            && !self.env.has("STEAMLING_GRAPHICS")
            && settings.get("lowerGraphics").is_none_or(|v| v.as_str() == Some("auto"));
        let engine = level.or(automatic.then_some(Level::Low));
        let (compat, install) =
            (self.env.get_or("STEAM_COMPAT_DATA_PATH"), self.env.get_or("STEAM_COMPAT_INSTALL_PATH"));
        let (compat, install) = (Path::new(&compat), Path::new(&install));
        if compat.is_absolute() && install.is_absolute() {
            match lowgraphics::unreal(compat, install, engine) {
                Ok(Some(said)) => self.log(&format!("graphics: {said}")),
                Ok(None) => {}
                Err(e) => self.log(&format!("graphics: the game's Engine.ini can't be changed: {e}")),
            }
        }
        // FFVIIHook lets the game read Engine.ini. Only use a copy the player installed.
        if engine.is_some() && install.is_absolute() && install.join("End/Binaries/Win64/xinput1_3.dll").is_file() {
            self.override_dll("xinput1_3", "n,b")?;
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

    /// Whether this is Steam installing what a game needs, before the game itself. That draws nothing, so
    /// the upscaler has no part in it, and it would count as a start of the game's that came to nothing.
    fn is_install_step(args: &[OsString]) -> bool {
        Self::windows_program(args)
            .is_some_and(|at| name_of(&args[at].to_string_lossy()).eq_ignore_ascii_case("iscriptevaluator.exe"))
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
        match gamefixes::past_launcher(Path::new(&args[at]), &args[at + 1..]) {
            Some(Ok((game, rest))) => {
                self.log(&format!("starting {} without its launcher", game.display()));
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
        let installing = Self::is_install_step(args);
        type Step<'a> = &'a dyn Fn(&mut Launch) -> Result<(), String>;
        let steps: [Step; 13] = [
            &|l| l.apply_audio_latency(&settings),
            &|l| l.apply_mesa_version(&settings, tool),
            &|l| if installing { Ok(()) } else { l.apply_low_graphics(&settings, tool, game_id) },
            &|l| l.apply_proton_extras(&settings),
            &|l| l.apply_game_modes(&settings, game_id),
            &|l| if installing { Ok(()) } else { l.apply_upscaler(&settings, game_id, tool) },
            &|l| if installing { Ok(()) } else { l.apply_low_graphics_layer(&settings, tool) },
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamelaunch::testkit::*;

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
    fn steam_installing_things_is_no_start_of_the_game() {
        let t = Tmp::new("installstep");
        let proton = arm_proton(&t);
        t.write("etc/game-tweaks.json", r#"{"games": {"5": {"enabled": true, "upscaler": "steamling"}}}"#);
        let run = |program: &str| {
            let mut l = launch(&t, &[("STEAM_COMPAT_TOOL_PATHS", &proton), ("XDG_CACHE_HOME", &t.p("cache"))]);
            l.prepare(&mut command(&proton, program, &["evaluatorscript_5.vdf"]));
            l.logs.unwrap().iter().any(|m| m.starts_with("upscaler:"))
        };
        assert!(run("/games/common/Game/game.exe"));
        assert!(!run("/steam/legacycompat/iscriptevaluator.exe"));
    }

    #[test]
    fn automatic_graphics_only_changes_the_selected_games_ini() {
        let t = Tmp::new("auto-graphics");
        let proton = arm_proton(&t);
        let data = t.mkdir("data");
        let install = t.mkdir("common/Game");
        t.mkdir("common/Game/Engine");
        t.mkdir("common/Game/Sandfall/Content/Paks");
        t.mkdir("data/pfx/drive_c/users/steamuser");
        let ini = t.p("data/pfx/drive_c/users/steamuser/AppData/Local/Sandfall/Saved/Config/Windows/Engine.ini");
        let run = |id, pick, extra: &[(&str, &str)]| {
            let paths = [("STEAM_COMPAT_DATA_PATH", data.as_str()), ("STEAM_COMPAT_INSTALL_PATH", install.as_str())];
            let mut l = launch(&t, &[&paths, extra].concat());
            l.apply_low_graphics(&settings(pick), Some(&proton), Some(id)).unwrap();
            assert!(env_of(&l, "DXVK_CONFIG").is_none() && env_of(&l, "VKD3D_CONFIG").is_none());
            is_file(&ini)
        };
        assert!(!run("999", json!({}), &[]));
        for id in ["1462040", "2909400", "1903340", "2358720"] {
            assert!(run(id, json!({}), &[]));
            assert!(!run(id, json!({"lowerGraphics": ""}), &[]));
            assert!(run(id, json!({"lowerGraphics": "auto"}), &[]));
            assert!(!run(id, json!({}), &[("STEAMLING_GRAPHICS", "off")]));
        }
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
            l.apply_low_graphics(&settings(json!({"lowerGraphics": pick})), Some(&proton), Some("1462040")).unwrap();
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
        l.apply_low_graphics(&settings(json!({"lowerGraphics": "low"})), None, None).unwrap();
        assert!(env_of(&l, "DXVK_CONFIG").is_none());
    }

    #[test]
    fn an_x86_pin_needs_both_the_package_and_the_mounted_driver() {
        let t = Tmp::new("x86-mesa");
        let host = t.write("share/vk-x86/26.3.1/icd.json", "{}");
        let pick = || {
            let mut l = launch(&t, &[]);
            l.apply_mesa_version(&settings(json!({"mesaVersion": "26.3"})), Some("/x86")).unwrap();
            env_of(&l, "VK_DRIVER_FILES")
        };
        t.write("share/vk-x86-container.list", "26.3.1\n");
        assert_eq!(pick(), None);
        t.write("guest/usr/share/steamling/vk-x86/26.3.1/icd.json", "{}");
        assert_eq!(pick(), None);
        t.write("guest/usr/share/steamling/vk-x86/26.3.1/libvulkan_freedreno.so", "driver");
        assert_eq!(pick(), Some(host));
        t.write("share/vk-x86-container.list", "26.2.4\n");
        assert_eq!(pick(), None);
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
