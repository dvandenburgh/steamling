// steamling-game-launch, the NeuralScale part: which upscaler a game gets and everything that
// makes it work: the layer, the DLLs in the prefix, the signing cert, the NPU runtime, Automatic,
// and steamling-upscaler-look, which finishes a look through a game's folder while it runs.
use super::*;

// NeuralScale (the neuralscale package): per-game "upscaler" backend for the Vulkan layer. The
// ids are the layer's own backend names; the "_npu" one needs a QNN runtime the user supplies.
const NS_LAYER: &str = "VK_LAYER_STEAMLING_neuralscale";

const NS_BACKENDS: [&str; 6] = ["auto", "fsr4_1_lite_gpu", "fsr3", "sgsr2", "steamling", "fsr4_1_lite_npu"];

// Names that settings and launch options may still have, and what they get, here and in Governor's
// tweaks.py: the full FSR 4 was too slow for any game, and ssr is the Steamling Upscaler's old name.
const NS_RETIRED: [(&str, &str); 2] = [("fsr4_1_full_gpu", "fsr4_1_lite_gpu"), ("ssr", "steamling")];

// Games find DLSS through the NGX core in system32; Proton's registry points NGX there.
const NS_PREFIX_DLLS: [&str; 2] = ["nvngx.dll", "_nvngx.dll"];

const NS_PREFIX_MARKER: &str = ".steamling-neuralscale";

const NS_GLIBC_LIBS: [&str; 6] = ["libc.so", "libm.so", "libdl.so", "libpthread.so", "librt.so", "ld-linux"];
// The five files in docs/npu.md. Leave the rest of a Qualcomm SDK out of the game's cache.
const NS_QNN: [&str; 5] =
    ["libQnnHtp.so", "libQnnSystem.so", "libQnnHtpPrepare.so", "libQnnHtpV73Stub.so", "adsp/libQnnHtpV73Skel.so"];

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
pub(super) struct Upscalers {
    dlss: bool,
    /// Where AMD's and Intel's libraries are, if there's no DLSS.
    others: Vec<String>,
}

impl Upscalers {
    /// Whether Automatic turns NeuralScale on.
    fn for_automatic(&self) -> bool {
        self.dlss || !self.others.is_empty()
    }
}

/// Looks for upscalers anywhere in the game's folder, or gives up when the time is over or the drive
/// fails. DLSS alone is enough. Linked folders aren't followed.
pub(super) fn find_upscalers(root: &str, deadline: Instant) -> Option<Upscalers> {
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

impl Launch {
    fn ns_layer_available(&self, tool: Option<&str>) -> bool {
        if tool.is_none() {
            return false;
        }
        if is_arm(tool) {
            return is_file(&self.sys.ns_layer_arm);
        }
        const LIB: &str = "libVkLayer_steamling_neuralscale_x86_64.so";
        let guest = Path::new(&self.sys.fex_guest);
        let lib = guest.join("usr/lib").join(LIB);
        let manifest = guest.join("usr/share/vulkan/explicit_layer.d/VkLayer_steamling_neuralscale.x86_64.json");
        let Ok(version) = fs::read(Path::new(&self.sys.ns_data).join("VERSION")) else { return false };
        if version.is_empty()
            || !manifest.is_file()
            || !lib.is_file()
            || !fs::read(&self.sys.ns_layer_x86).is_ok_and(|v| v == version)
        {
            return false;
        }
        match fs::read(guest.join("usr/share/steamling/neuralscale-x86")) {
            Ok(mounted) => mounted == version,
            // Images through 20260108-33 have no marker. Compare the actual libraries
            // until the first reboot into a marked image.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let Ok(host) = fs::read(Path::new(&self.sys.ns_x86_lib).join(LIB)) else { return false };
                !host.is_empty() && fs::read(lib).is_ok_and(|mounted| mounted == host)
            }
            Err(_) => false,
        }
    }

    /// The part of Lower Graphics that NeuralScale does, for a game with an upscaler or without. It
    /// runs after apply_upscaler, which would take the "off" here for the user's.
    pub(super) fn apply_low_graphics_layer(
        &mut self,
        settings: &Map<String, Value>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        let Some(level) = self.graphics_level(settings).filter(|_| self.ns_layer_available(tool)) else {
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

    fn ns_cache_dir(&self) -> String {
        py::pjoin(&self.cache_home(), "steamling-neuralscale")
    }

    /// The QNN runtime runs to ~100 MB, so a file already copied is left alone.
    fn ns_copy(src: &str, dst: &str) -> io::Result<()> {
        if let (Ok(a), Ok(b)) = (fs::metadata(src), fs::metadata(dst)) {
            if a.len() == b.len() && a.mtime() == b.mtime() && a.mtime_nsec() == b.mtime_nsec() {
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
                // another game's launch may be taking it away right now
                && mtime(&old).is_ok_and(|m| m < now() - 86400.0)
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
        let done = fs::write(&tmp, text)
            .at(&tmp)
            .and_then(|()| fs::rename(&tmp, &sysreg).map_err(|e| py::oserr(e, &tmp, Some(&sysreg))));
        if done.is_err() {
            // some megabytes at every start, on a drive that's full already
            let _ = py::unlink_missing_ok(&tmp);
        }
        done.map_err(err)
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

    fn ns_stage_npu(&mut self, target: &str, requested: bool) -> Result<(), String> {
        // Everything the NPU path needs inside the game's container, which has none of it: the
        // QNN runtime you supply (libraries in ~/.local/share/neuralscale/qnn, skels in its
        // adsp/), the host's libcdsprpc with the libraries it links, and this model's cDSP
        // runtime. The layer looks for the first in npu/ and for the second in npu/host/. The
        // v73 skel is the part that runs on the compute DSP, and nothing works without it
        // (Governor checks the same files before it offers the NPU).
        let qnn = py::pjoin(&self.home(), ".local/share/neuralscale/qnn");
        let cdsprpc = self.sys.ns_cdsprpc.clone();
        if !requested && !Path::new(&self.sys.ns_cdsp_node).exists() {
            return Ok(());
        }
        for path in NS_QNN.map(|name| py::join(&qnn, name)).iter().chain([&cdsprpc]) {
            if !fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 0) {
                return if requested { Err(format!("{path} is missing or empty")) } else { Ok(()) };
            }
        }
        let err = |e: io::Error| e.to_string();
        // Refreshed in place rather than wiped every launch: a game already running loads from
        // here, and the copies only change when the runtime, fastrpc or what it links is updated.
        let npu = py::join(target, "npu");
        let (skels, host) = (py::join(&npu, "adsp"), py::join(&npu, "host"));
        for dir in [&skels, &host] {
            py::mkdir(dir, 0o777, true, true).map_err(err)?;
        }
        for file in NS_QNN {
            Self::ns_copy(&py::join(&qnn, file), &py::join(&npu, file)).map_err(err)?;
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
                return Ok(Some(Upscalers { dlss: false, others }));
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

    fn ns_pick(settings: &Map<String, Value>) -> (String, bool) {
        // An explicit Off also wins over Automatic.
        let automatic = !settings.contains_key("upscaler");
        let key = if automatic { "upscalerAuto" } else { "upscaler" };
        let mut pick = text_of(settings, key);
        if let Some((_, new)) = NS_RETIRED.iter().find(|(old, _)| pick == *old) {
            pick = (*new).into();
        }
        let allowed: &[&str] = if automatic { &NS_AUTO_BACKENDS } else { &NS_BACKENDS };
        if allowed.contains(&pick.as_str()) {
            (pick, automatic)
        } else {
            (String::new(), false)
        }
    }

    fn ns_sync(&self, id: &str) -> Result<(), String> {
        let base = self.ns_cache_dir();
        let file = Path::new(&base).join("ctrl").join(format!("{id}.txt"));
        let old = match fs::read_to_string(&file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other.map_err(|e| e.to_string())?,
        };
        if old.lines().any(|line| line == NS_FROM_LAUNCH_OPTIONS.trim_end()) {
            return Ok(());
        }
        let defaults = self
            .load_fex_contract()
            .map(|c| c["defaults"].clone())
            .unwrap_or_else(|_| json!({"global": {}, "games": {}}));
        let settings = Self::merged_settings(&self.load_tweaks(&defaults)?, Some(id))?;
        let (mut backend, automatic) = Self::ns_pick(&settings);
        if automatic {
            // A live change must never search the game folder or count as another trial.
            let known = Self::ns_known(&base);
            let suits = known.get(id).is_some_and(|e| match e["dlss"].as_bool() {
                Some(true) => true,
                Some(false) => e["others"].as_array().is_some_and(|a| !a.is_empty()),
                None => false,
            });
            let failed = fs::read_to_string(Path::new(&base).join("trial").join(id))
                .ok()
                .and_then(|s| s.lines().next()?.parse::<u32>().ok())
                .is_some_and(|tries| tries > NS_TRIALS);
            if !suits || failed {
                backend.clear();
            }
        }
        let text = ns_ctrl_text(&backend, &text_of(&settings, "upscalerSharpness"));
        if old != text {
            crate::sys::atomic_write(&file, &text).map_err(|e| e.to_string())?;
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
        (merged, from)
    }

    pub(super) fn apply_upscaler(
        &mut self,
        settings: &Map<String, Value>,
        game_id: Option<&str>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        // NeuralScale: a DLL of its own answers the game's DLSS, FSR or XeSS, and hands each frame
        // to the layer, which runs the upscaler that was picked. For DLSS the layer also reports an
        // RTX card, since games only offer it on one.
        let (settings, from_launch_options) = self.ns_launch_options(settings);
        let (mut backend, automatic) = Self::ns_pick(&settings);
        let installed =
            !backend.is_empty() && self.ns_layer_available(tool) && is_file(&py::pjoin(&self.sys.ns_data, "VERSION"));
        let mut found = Upscalers::default();
        if installed {
            let base = self.ns_cache_dir();
            found = self.ns_upscalers(game_id, &base)?.unwrap_or_default();
            if !found.others.is_empty() && !Self::proton_takes_our_dlls(tool) {
                self.log(
                    "upscaler: the game has FSR or XeSS, which NeuralScale can only take over with Proton 11 or newer",
                );
                found.others.clear();
            }
        }
        if automatic {
            if !found.for_automatic() {
                backend.clear();
            } else if self.ns_trial(&self.ns_cache_dir(), game_id.unwrap_or("global"), tool)? {
                let has = if found.dlss { "DLSS" } else { "FSR or XeSS" };
                self.log(&format!("upscaler: {backend} on by itself, since the game ships {has}"));
            } else {
                backend.clear();
                self.log(
                    "upscaler: the game didn't get going with it, so Automatic leaves it alone until something changes",
                );
            }
        }
        let known = !backend.is_empty();
        let on = known && installed;
        if known && !on {
            if tool.is_none() {
                self.log("upscaler: only games that run through Proton can use it");
            } else if !is_arm(tool) && is_file(&self.sys.ns_layer_x86) {
                self.log("upscaler: the mounted FEX layer is missing or out of date, restart after updating");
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
        // Governor can switch a running game to the NPU, but it can't change the game's
        // ADSP_LIBRARY_PATH after launch. The layer only starts the NPU when selected.
        let npu = backend.ends_with("_npu");
        if is_arm(tool) && (npu || !from_launch_options) && !self.env.has("NEURALSCALE_DIR") {
            if let Err(e) = self.ns_stage_npu(&target, npu) {
                self.log(&format!("upscaler: couldn't prepare the NPU: {e}"));
            }
        } else if npu && !is_arm(tool) {
            self.log("upscaler: the NPU needs an ARM Proton, so FSR 4 Lite runs on the GPU instead");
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
}

pub fn sync_upscaler(args: &[&str]) -> i32 {
    let [id] = args else { return 2 };
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
        return 2;
    }
    match Launch::new(Env::from_process(), Sys::real()).ns_sync(id) {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("upscaler-sync: {why}");
            1
        }
    }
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
    use crate::gamelaunch::testkit::*;
    use std::cell::Cell;

    #[test]
    fn live_control_respects_the_launcher_and_does_not_start_a_layer() {
        let t = Tmp::new("ns-live");
        let l = launch(&t, &[("XDG_CACHE_HOME", &t.0)]);
        let ctrl = "steamling-neuralscale/ctrl/5.txt";
        let sync = |game: Value| {
            t.write("etc/game-tweaks.json", &json!({"global":{"upscalerAuto":"fsr3"}, "games":{"5":game}}).to_string());
            l.ns_sync("5").unwrap();
            fs::read_to_string(t.p(ctrl)).ok()
        };
        let manual = json!({"enabled":true,"upscaler":"ssr","upscalerSharpness":"40"});
        assert!(sync(manual.clone()).is_none());
        let locked = "enabled=1\nbackend=sgsr2\nsharpness=0.55\nsource=launch-options\n";
        t.write(ctrl, locked);
        assert_eq!(sync(manual.clone()).unwrap(), locked);
        t.write(ctrl, "");
        assert_eq!(sync(manual.clone()).unwrap(), "enabled=1\nbackend=steamling\nsharpness=0.40\n");
        let inode = fs::metadata(t.p(ctrl)).unwrap().ino();
        sync(manual);
        assert_eq!(fs::metadata(t.p(ctrl)).unwrap().ino(), inode);
        let off = "enabled=0\nsharpness=0.55\n";
        assert_eq!(sync(json!({})).unwrap(), off);
        for entry in [json!({"dlss":true}), json!({"dlss":false,"others":["libxess.dll"]})] {
            t.write("steamling-neuralscale/dlss.json", &json!({"5":entry}).to_string());
            assert_eq!(
                sync(json!({"enabled":false,"upscaler":""})).unwrap(),
                "enabled=1\nbackend=fsr3\nsharpness=0.55\n"
            );
            assert_eq!(sync(json!({"enabled":true,"upscaler":""})).unwrap(), off);
            assert_eq!(sync(json!({"enabled":true,"upscaler":"dlss"})).unwrap(), off);
            assert_eq!(sync(json!({"enabled":true,"upscalerAuto":"fsr4_1_lite_npu"})).unwrap(), off);
        }
        let trial = t.write("steamling-neuralscale/trial/5", "3\nold\n");
        assert_eq!(sync(json!({})).unwrap(), off);
        assert_eq!(fs::read_to_string(trial).unwrap(), "3\nold\n");
        assert_eq!(sync_upscaler(&["../5"]), 2);
    }

    #[test]
    fn a_same_size_runtime_update_in_the_same_second_is_copied_once() {
        use std::time::{Duration, UNIX_EPOCH};
        let t = Tmp::new("ns-update");
        let src = t.write("lib.so", "new");
        let dst = t.write("copy.so", "old");
        for (path, ms) in [(&src, 800), (&dst, 100)] {
            fs::File::open(path).unwrap().set_modified(UNIX_EPOCH + Duration::from_millis(ms)).unwrap();
        }
        Launch::ns_copy(&src, &dst).unwrap();
        assert_eq!(fs::read_to_string(&dst).unwrap(), "new");
        let first = fs::File::open(&dst).unwrap();
        Launch::ns_copy(&src, &dst).unwrap();
        assert_eq!(first.metadata().unwrap().ino(), fs::metadata(&dst).unwrap().ino());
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

    const DLSS: Upscalers = Upscalers { dlss: true, others: Vec::new() };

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
        assert_eq!(old(json!({"dlss": false, "others": [], "slow": true})), Some(DLSS));
        assert!(
            !drive_of(&x.game).is_empty() && drive_of(&x.game) == drive_of("/tmp") && drive_of("/nowhere").is_empty()
        );
        assert_eq!(find_upscalers("/nowhere", Instant::now() + Duration::from_secs(5)), None);
    }

    #[test]
    fn x86_neuralscale_follows_the_mounted_image_across_an_upgrade() {
        let x = ns();
        let active = || {
            let mut l = x.launch(&[]);
            let s = settings(json!({"upscaler": "fsr3", "lowerGraphics": "low"}));
            l.apply_upscaler(&s, Some("1091500"), Some("/x86")).unwrap();
            l.apply_low_graphics_layer(&s, Some("/x86")).unwrap();
            (env_of(&l, "NEURALSCALE"), env_of(&l, "NEURALSCALE_TEXTURES"))
        };
        let on = (Some("fsr3".to_string()), Some("low".to_string()));
        x.t.write("neuralscale-x86", "20261207-1\n");
        assert_eq!(active(), (None, None));
        x.t.write("guest/usr/share/vulkan/explicit_layer.d/VkLayer_steamling_neuralscale.x86_64.json", "{}");
        x.t.write("guest/usr/lib/libVkLayer_steamling_neuralscale_x86_64.so", "old");
        x.t.write("x86-layer/libVkLayer_steamling_neuralscale_x86_64.so", "new");
        assert_eq!(active(), (None, None));
        x.t.write("guest/usr/lib/libVkLayer_steamling_neuralscale_x86_64.so", "new");
        assert_eq!(active(), on);
        x.t.write("guest/usr/share/steamling/neuralscale-x86", "20261207-0\n");
        assert_eq!(active(), (None, None));
        x.t.write("guest/usr/share/steamling/neuralscale-x86", "20261207-1\n");
        assert_eq!(active(), on);
        x.t.write("neuralscale/VERSION", "20261207-2\n");
        assert_eq!(active(), (None, None));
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
    fn anti_cheat_makes_no_difference_to_automatic() {
        let x = ns();
        x.ship_dlss("ffx_fsr2_api_x64.dll");
        fs::create_dir(format!("{}/EasyAntiCheat", x.game)).unwrap();
        x.t.mkdir("neuralscale/wine/x86_64-windows");
        x.t.write("neuralscale/wine/x86_64-windows/ffx_fsr2_api_x64.dll", "ours");
        let l = x.run(json!({"upscalerAuto": "fsr3"}), &[]);
        assert_eq!(env_of(&l, "NEURALSCALE").as_deref(), Some("fsr3"));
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
        // A partial install doesn't get copied.
        x.t.write("home/.local/share/neuralscale/qnn/libQnnHtp.so", "htp");
        fs::create_dir_all(x.t.p("lib")).unwrap();
        fs::copy("/proc/self/exe", x.t.p("lib/libcdsprpc.so.1")).unwrap();
        assert!(l.ns_stage_npu(&target, true).unwrap_err().contains("libQnnSystem.so"));
        assert!(!Path::new(&target).exists() && env_of(&l, "ADSP_LIBRARY_PATH").is_none());
        for name in NS_QNN {
            x.t.write(&format!("home/.local/share/neuralscale/qnn/{name}"), "runtime");
        }
        x.t.write("home/.local/share/neuralscale/qnn/libUnrelated.so", "unused");
        l.ns_stage_npu(&target, true).unwrap();
        assert!(!is_file(&format!("{target}/npu/libUnrelated.so")));
        for file in NS_QNN.into_iter().chain(["libcdsprpc.so", "host/libcdsprpc.so.1"]) {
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

    #[test]
    fn governor_can_switch_from_the_gpu_to_the_npu_without_a_restart() {
        let x = ns();
        x.t.mkdir("lib");
        fs::copy("/proc/self/exe", x.t.p("lib/libcdsprpc.so.1")).unwrap();
        for name in NS_QNN {
            x.t.write(&format!("home/.local/share/neuralscale/qnn/{name}"), "runtime");
        }
        let gpu = json!({"upscaler": "fsr3"});
        let run = |env: &[(&str, &str)]| x.run(gpu.clone(), env);
        assert!(env_of(&run(&[]), "ADSP_LIBRARY_PATH").is_none());
        x.t.write("dev/fastrpc-cdsp", "");
        x.t.write("model", "Retroid Pocket 6\0");
        x.t.write(
            "hexagon-dsp/conf.d/rp6.yaml",
            "machines:\n  Retroid Pocket 6:\n    DSP_LIBRARY_PATH: sm8550/ayn/dsp\n",
        );
        x.t.write("hexagon-dsp/sm8550/ayn/dsp/cdsp/libc++.so.1", "dsp");
        assert!(env_of(&run(&[("NEURALSCALE", "fsr3")]), "ADSP_LIBRARY_PATH").is_none());
        let l = run(&[]);
        assert_eq!(env_of(&l, "NEURALSCALE").as_deref(), Some("fsr3"));
        let paths = env_of(&l, "ADSP_LIBRARY_PATH").unwrap();
        let (skels, dsp) = paths.split_once(';').unwrap();
        assert!(is_file(&format!("{skels}/libQnnHtpV73Skel.so")));
        assert!(is_file(&format!("{dsp}/libc++.so.1")));
        assert_eq!(env_of(&run(&[("ADSP_LIBRARY_PATH", "mine")]), "ADSP_LIBRARY_PATH").as_deref(), Some("mine"));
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
}
