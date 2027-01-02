// perfd - power profiles behind Steam's QAM, served to steamos-manager over remotes.d.
// Event-driven only (no timers), so it adds no wakeups. Profiles are clocks only: the fan curve
// and scx_lavd's mode are Governor's settings, so their mode files are never written here.
//
// The D-Bus API is the Python daemon's, name for name: org.steamling.Perf at /org/steamling/Perf,
// org.steamling.Perf1 (JSON-returning methods for Governor and steamling-perf, Profile
// properties) and steamos-manager's PerformanceProfile1, GpuPerformanceLevel1 and CpuScaling1.
// It also keeps Steam's battery charge limit (BatteryChargeLimit1, charge.rs).
use super::charge::{self, Charge};
use super::profiles::{self as pp, Eff, Factory};
use crate::sys::{self, read, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use zbus::zvariant::{OwnedValue, Value as ZValue};
use zbus::{fdo, interface, Connection};

const FACTORY: &str = "/usr/share/steamling/power-profiles.conf";
const DROPINS: &str = "/usr/share/steamling/power-profiles.d";
const OVERRIDE: &str = "/etc/steamling/power-profiles.conf";
const STATE: &str = "/var/lib/steamling/perfd.state";
const CPUFREQ: &str = "/sys/devices/system/cpu/cpufreq";
const POWER_SUPPLY: &str = "/sys/class/power_supply";
const DEVFREQ: &str = "/sys/class/devfreq";

const BUS: &str = "org.steamling.Perf";
const OBJ: &str = "/org/steamling/Perf";
const NATIVE: &str = "org.steamling.Perf1";
const IFACE_PROFILE: &str = "com.steampowered.SteamOSManager1.PerformanceProfile1";
const IFACE_GPU: &str = "com.steampowered.SteamOSManager1.GpuPerformanceLevel1";
const IFACE_CPU: &str = "com.steampowered.SteamOSManager1.CpuScaling1";
const IFACE_CHARGE: &str = "com.steampowered.SteamOSManager1.BatteryChargeLimit1";
const GOVERNOR: &str = "schedutil";

fn log(msg: &str) {
    eprintln!("{msg}");
}

fn write(path: impl AsRef<Path>, value: impl ToString) -> std::io::Result<()> {
    fs::write(path, value.to_string())
}

pub struct Hardware {
    pub policies: BTreeMap<String, Vec<i64>>,
    pub gpu: Option<String>,
    pub gpu_freqs: Vec<i64>,
    cpu_req: HashMap<String, i64>,       // policy -> kHz last written to scaling_max_freq
    gpu_req: (Option<i64>, Option<i64>), // (min, max) Hz last written to the GPU's devfreq
    pub soc: String,
}

impl Hardware {
    pub fn probe() -> Self {
        let mut policies = BTreeMap::new();
        for name in sys::list(CPUFREQ) {
            if !name.starts_with("policy") {
                continue;
            }
            let Ok(text) = read(format!("{CPUFREQ}/{name}/scaling_available_frequencies")) else { continue };
            let Ok(mut freqs) =
                text.split_whitespace().map(str::parse::<i64>).collect::<std::result::Result<Vec<_>, _>>()
            else {
                continue;
            };
            if !freqs.is_empty() {
                freqs.sort();
                policies.insert(name, freqs);
            }
        }
        let (mut gpu, mut gpu_freqs) = (None, Vec::new());
        if let Some(name) = sys::list(DEVFREQ).into_iter().find(|n| n.ends_with(".gpu")) {
            if let Ok(text) = read(format!("{DEVFREQ}/{name}/available_frequencies")) {
                // Only a GPU with clocks to choose from, as for the CPU policies above: the code below
                // takes its lowest and highest without asking whether there are any.
                if let Some(mut f) = text
                    .split_whitespace()
                    .map(str::parse::<i64>)
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .ok()
                    .filter(|f| !f.is_empty())
                {
                    f.sort();
                    gpu_freqs = f;
                    gpu = Some(format!("{DEVFREQ}/{name}"));
                }
            }
        }
        let soc = fs::read("/proc/device-tree/compatible")
            .map(|b| pp::soc_class(&String::from_utf8_lossy(&b)))
            .unwrap_or_default();
        Hardware { policies, gpu, gpu_freqs, cpu_req: HashMap::new(), gpu_req: (None, None), soc }
    }

    // min_freq/max_freq and scaling_max_freq read back the effective limit, thermal caps
    // included, not what was asked for. So skipping a write needs our own record of the last
    // request: a read-back that happens to match the new value while thermal holds the clock
    // down would leave the old, higher request in force once it lets go.
    fn set_cpu_max(&mut self, caps: &BTreeMap<String, i64>) -> std::io::Result<()> {
        self.set_cpu_max_in(Path::new(CPUFREQ), caps)
    }

    fn set_cpu_max_in(&mut self, root: &Path, caps: &BTreeMap<String, i64>) -> std::io::Result<()> {
        // Each write makes cpufreq re-evaluate the policy, so only write a cap that changed.
        let mut result = Ok(());
        for (policy, khz) in caps {
            if self.cpu_req.get(policy) != Some(khz) {
                // An offline cluster must not stop the others returning to stock.
                match write(root.join(policy).join("scaling_max_freq"), khz) {
                    Ok(()) => {
                        self.cpu_req.insert(policy.clone(), *khz);
                    }
                    Err(e) => result = result.and(Err(e)),
                }
            }
        }
        result
    }

    fn set_gpu_range(&mut self, lo: i64, hi: i64) -> std::io::Result<()> {
        // Write in whichever order keeps min at or below max at every step, and skip a value that
        // was already asked for. Dropping min to the bottom OPP first let devfreq clock the GPU
        // down for a moment on every profile or power change, mid-game included.
        let Some(gpu) = self.gpu.clone() else { return Ok(()) };
        let (last_min, last_max) = self.gpu_req;
        let req_min = last_min.unwrap_or_else(|| {
            read(format!("{gpu}/min_freq")).ok().and_then(|s| s.parse().ok()).unwrap_or(self.gpu_freqs[0])
        });
        let mut steps = [("max_freq", hi, last_max), ("min_freq", lo, last_min)];
        if hi < req_min {
            steps.reverse(); // lowering past the current min: min has to come down first
        }
        for (name, value, last) in steps {
            if Some(value) != last {
                write(format!("{gpu}/{name}"), value)?;
                // noted one by one: the next change has to know what went in if the other one didn't
                if name == "max_freq" {
                    self.gpu_req.1 = Some(value);
                } else {
                    self.gpu_req.0 = Some(value);
                }
            }
        }
        Ok(())
    }

    fn governor(&self) -> String {
        self.policies
            .keys()
            .next()
            .and_then(|p| read(format!("{CPUFREQ}/{p}/scaling_governor")).ok())
            .unwrap_or_default()
    }

    fn external_power(&self) -> bool {
        external_power_in(Path::new(POWER_SUPPLY))
    }

    fn reset_stock(&mut self) -> std::io::Result<()> {
        let caps: BTreeMap<String, i64> = self.policies.iter().map(|(p, f)| (p.clone(), *f.last().unwrap())).collect();
        let cpu = self.set_cpu_max(&caps);
        if self.gpu.is_some() {
            let (lo, hi) = (self.gpu_freqs[0], *self.gpu_freqs.last().unwrap());
            return cpu.and(self.set_gpu_range(lo, hi));
        }
        cpu
    }
}

/// Whether a charger or powered dock that can carry the handheld is connected: a supply other
/// than a battery that reports itself online, and for USB only once it has negotiated Power
/// Delivery. A plain 5 V brick (DCP, CDP, or Type-C current) is online too, but under load the
/// battery still drains on one, and charger_profile's faster clocks would only drain it sooner.
/// The PD contract changes usb_type, which raises the udev change event that calls PowerChanged.
fn external_power_in(root: &Path) -> bool {
    sys::list(root).iter().any(|n| {
        let attr = |a: &str| read(root.join(n).join(a));
        let Ok(kind) = attr("type") else { return false };
        if kind == "Battery" || attr("online").map_or(true, |o| o != "1") {
            return false;
        }
        match attr("usb_type") {
            // The value in force is the bracketed one: "Unknown SDP [DCP] CDP ... PD PD_PPS".
            Ok(types) => types.split_whitespace().any(|t| matches!(t, "[PD]" | "[PD_DRP]" | "[PD_PPS]")),
            // Older kernels put the charger kind in type itself: USB_DCP, USB_PD, USB_PD_DRP.
            Err(_) => !kind.starts_with("USB") || kind.starts_with("USB_PD"),
        }
    })
}

pub struct Perf {
    hw: Hardware,
    factory: Option<Factory>,
    eff: Option<Eff>,
    warnings: Vec<String>,
    profile: String,
    gpu_level: String,
    manual_mhz: u32,
    external_power: bool,
    charge: Charge,
}

type Io<T> = std::result::Result<T, String>;

impl Perf {
    fn new(hw: Hardware) -> Self {
        let mut p = Perf {
            hw,
            factory: None,
            eff: None,
            warnings: Vec::new(),
            profile: String::new(),
            gpu_level: "auto".into(),
            manual_mhz: 0,
            external_power: false,
            charge: Charge::probe(),
        };
        p.load_config();
        p.profile = p.eff.as_ref().map(|e| e.default.clone()).unwrap_or_default();
        p.manual_mhz = p.gpu_top_mhz();
        p.external_power = p.hw.external_power();
        p.restore_state();
        p.update_charge();
        p
    }

    /// The charge limit's part of a change of power, which no other part waits for.
    fn update_charge(&mut self) {
        if let Err(e) = self.charge.update() {
            log(&format!("charge limit: {e}"));
        }
    }

    fn load_config(&mut self) {
        let dropins: std::result::Result<Vec<(String, String)>, String> = sys::list(DROPINS)
            .into_iter()
            .filter(|n| n.ends_with(".conf"))
            .map(|n| fs::read_to_string(Path::new(DROPINS).join(&n)).map(|t| (n, t)).map_err(|e| e.to_string()))
            .collect();
        let factory = dropins.and_then(|d| {
            fs::read_to_string(FACTORY).map_err(|e| e.to_string()).and_then(|t| pp::load_factory(&t, &d))
        });
        let factory = match factory {
            Ok(f) => f,
            Err(e) => {
                log(&format!("factory profiles unusable, leaving stock clocks: {e}"));
                self.factory = None;
                self.eff = None;
                self.warnings.clear();
                return;
            }
        };
        let (text, mut warnings) = match fs::read_to_string(OVERRIDE) {
            Ok(t) => (Some(t), Vec::new()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (None, Vec::new()),
            Err(e) => (None, vec![format!("override unreadable: {e}")]),
        };
        let (eff, w) = pp::layer_override(&factory, text.as_deref());
        warnings.extend(w);
        for w in &warnings {
            log(&format!("override: {w}"));
        }
        self.factory = Some(factory);
        self.eff = Some(eff);
        self.warnings = warnings;
    }

    fn restore_state(&mut self) {
        // No state file means Steam never picked a profile here: leave clocks untouched.
        let Ok(text) = fs::read_to_string(STATE) else { return };
        let Ok(Value::Object(st)) = serde_json::from_str::<Value>(&text) else { return };
        if let (Some(eff), Some(Value::String(p))) = (&self.eff, st.get("profile")) {
            if eff.profiles.contains_key(p) {
                self.profile = p.clone();
            }
        }
        if let Some(Value::String(l)) = st.get("gpu_level") {
            if (l == "auto" || l == "manual") && self.hw.gpu.is_some() {
                self.gpu_level = l.clone();
            }
        }
        if let Some(m) = st.get("manual_mhz").and_then(Value::as_i64) {
            if self.hw.gpu.is_some() {
                self.manual_mhz = self.snap_mhz(m);
            }
        }
        // A transient sysfs error at boot must not crash-loop the unit; the next change retries.
        if let Err(e) = self.apply() {
            log(&format!("restoring profile failed: {e}"));
        }
    }

    /// For the next boot. The clocks are in force already, so a full disk is no reason to tell Steam
    /// they aren't.
    fn save_state(&self) {
        let text = json!({"profile": self.profile, "gpu_level": self.gpu_level, "manual_mhz": self.manual_mhz})
            .to_string()
            + "\n";
        if let Err(e) = sys::atomic_write(Path::new(STATE), &text) {
            log(&format!("the pick won't outlast a restart: {STATE}: {e}"));
        }
    }

    fn resolved(&self, eff: &Eff, pid: &str) -> pp::Resolved {
        pp::resolve(eff, pid, &self.hw.soc, &self.hw.policies, &self.hw.gpu_freqs)
    }

    /// The profile whose clocks are in force: Steam's pick, or charger_profile on a charger.
    fn running_profile(&self) -> String {
        match &self.eff {
            Some(eff) => pp::on_power(eff, &self.profile, self.external_power),
            None => self.profile.clone(),
        }
    }

    fn apply(&mut self) -> Io<()> {
        let Some(eff) = &self.eff else { return Ok(()) };
        if !eff.profiles.contains_key(&self.profile) {
            return Ok(());
        }
        let t = self.resolved(eff, &self.running_profile());
        self.hw.set_cpu_max(&t.cpu_max).map_err(|e| e.to_string())?;
        if self.hw.gpu.is_some() {
            if self.gpu_level == "manual" {
                // The slider is whole MHz but an OPP need not be (124.8 MHz on the A740).
                let want = self.manual_mhz as i64 * 1_000_000;
                let hz = *self.hw.gpu_freqs.iter().min_by_key(|f| (*f - want).abs()).unwrap();
                self.hw.set_gpu_range(hz, hz).map_err(|e| e.to_string())?;
            } else if let Some((lo, hi)) = t.gpu {
                self.hw.set_gpu_range(lo, hi).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn gpu_top_mhz(&self) -> u32 {
        if self.hw.gpu.is_some() {
            (self.hw.gpu_freqs.last().unwrap() / 1_000_000) as u32
        } else {
            0
        }
    }

    fn gpu_min_mhz(&self) -> u32 {
        if self.hw.gpu.is_none() {
            return 0;
        }
        let frac = self.eff.as_ref().map(|e| e.gpu_manual_min).unwrap_or(0.0);
        let top = *self.hw.gpu_freqs.last().unwrap();
        (pp::choose_at_least(&self.hw.gpu_freqs, (top as f64 * frac) as i64) / 1_000_000) as u32
    }

    fn snap_mhz(&self, mhz: i64) -> u32 {
        // Steam writes values outside Min/Max (1000 on a 680 MHz GPU): clamp, then take the
        // nearest real OPP so the slider shows what the GPU actually runs.
        let (lo, top) = (self.gpu_min_mhz() as i64, self.gpu_top_mhz() as i64);
        let mhz = mhz.min(top).max(lo);
        self.hw
            .gpu_freqs
            .iter()
            .map(|f| f / 1_000_000)
            .filter(|m| *m >= lo)
            .min_by_key(|m| (m - mhz).abs())
            .unwrap_or(0) as u32
    }

    fn ids(&self) -> (Vec<String>, String) {
        match &self.eff {
            Some(e) => (e.order.clone(), e.default.clone()),
            None => (Vec::new(), String::new()),
        }
    }

    /// The properties of one interface, for PropertiesChanged.
    fn props(&self, iface: &str) -> HashMap<String, OwnedValue> {
        let (ids, default) = self.ids();
        let v = |x: ZValue<'_>| OwnedValue::try_from(x).unwrap();
        let mut m = HashMap::new();
        match iface {
            IFACE_PROFILE => {
                m.insert("AvailablePerformanceProfiles".into(), v(ZValue::from(ids)));
                m.insert("PerformanceProfile".into(), v(ZValue::from(self.profile.clone())));
                m.insert("SuggestedDefaultPerformanceProfile".into(), v(ZValue::from(default)));
            }
            NATIVE => {
                m.insert("AvailableProfiles".into(), v(ZValue::from(ids)));
                m.insert("Profile".into(), v(ZValue::from(self.profile.clone())));
                m.insert("SuggestedDefaultProfile".into(), v(ZValue::from(default)));
            }
            IFACE_GPU => {
                m.insert("AvailableGpuPerformanceLevels".into(), v(ZValue::from(self.gpu_levels())));
                m.insert("GpuPerformanceLevel".into(), v(ZValue::from(self.gpu_level.clone())));
                m.insert("ManualGpuClock".into(), v(ZValue::from(self.manual_mhz)));
                m.insert("ManualGpuClockMin".into(), v(ZValue::from(self.gpu_min_mhz())));
                m.insert("ManualGpuClockMax".into(), v(ZValue::from(self.gpu_top_mhz())));
            }
            IFACE_CPU => {
                m.insert("AvailableCpuScalingGovernors".into(), v(ZValue::from(vec![GOVERNOR.to_string()])));
                m.insert("CpuScalingGovernor".into(), v(ZValue::from(self.hw.governor())));
            }
            IFACE_CHARGE => {
                m.insert("MaxChargeLevel".into(), v(ZValue::from(self.charge.limit().unwrap_or(-1))));
            }
            _ => {}
        }
        m
    }

    fn gpu_levels(&self) -> Vec<String> {
        if self.hw.gpu.is_some() {
            vec!["auto".into(), "manual".into()]
        } else {
            Vec::new()
        }
    }

    fn set_profile(&mut self, pid: &str) -> Io<bool> {
        if !self.eff.as_ref().is_some_and(|e| e.profiles.contains_key(pid)) {
            return Ok(false);
        }
        let old = std::mem::replace(&mut self.profile, pid.to_string());
        if let Err(e) = self.apply() {
            // Report what is still in force, not a profile whose clocks never went in, and take back
            // the ones that did.
            self.profile = old;
            let _ = self.apply();
            return Err(e);
        }
        self.save_state();
        Ok(true)
    }

    fn set_gpu(&mut self, level: Option<&str>, mhz: Option<u32>) -> Io<bool> {
        if self.hw.gpu.is_none() {
            return Ok(false);
        }
        let old = (self.gpu_level.clone(), self.manual_mhz);
        if let Some(l) = level {
            if l != "auto" && l != "manual" {
                return Ok(false);
            }
            self.gpu_level = l.to_string();
        }
        if let Some(m) = mhz {
            self.manual_mhz = self.snap_mhz(m as i64);
        }
        if let Err(e) = self.apply() {
            (self.gpu_level, self.manual_mhz) = old;
            let _ = self.apply();
            return Err(e);
        }
        self.save_state();
        Ok(true)
    }

    fn set_governor(&mut self, g: &str) -> Io<bool> {
        if g != GOVERNOR {
            log(&format!("refusing governor '{g}': only {GOVERNOR} keeps scx_lavd's frequency hints"));
            return Ok(false);
        }
        for p in self.hw.policies.keys() {
            write(format!("{CPUFREQ}/{p}/scaling_governor"), GOVERNOR).map_err(|e| e.to_string())?;
        }
        Ok(true)
    }

    fn profiles_json(&self, eff: Option<&Eff>, warnings: &[String]) -> Value {
        let Some(eff) = eff else {
            return json!({"profiles": {}, "order": [], "default": "", "warnings": warnings});
        };
        let resolved: serde_json::Map<String, Value> =
            eff.order.iter().map(|p| (p.clone(), self.resolved(eff, p).to_json())).collect();
        json!({"order": eff.order, "default": eff.default, "gpu_manual_min": eff.gpu_manual_min,
               "profiles": eff.profiles_json(), "overlays": eff.overlays_json(),
               "resolved": resolved, "warnings": warnings})
    }

    fn capabilities(&self) -> Value {
        let mut levels = vec!["none".to_string()];
        if let Some(t) = self.factory.as_ref().and_then(|f| f.tables.get(&self.hw.soc)) {
            levels.extend(t.keys().cloned()); // a BTreeMap: sorted, as sorted() gave
        }
        json!({"soc": self.hw.soc, "underclock_levels": levels, "cpu_policies": self.hw.policies,
               "governors": [GOVERNOR], "gpu_freqs": self.hw.gpu_freqs, "charge_limit": self.charge.available()})
    }

    /// Called by the power_supply udev rule. Clocks only move when the answer changes, and only
    /// once Steam has picked a profile (state file), as at boot.
    fn power_changed(&mut self) -> Io<Value> {
        self.update_charge();
        let now = self.hw.external_power();
        if now == self.external_power {
            return Ok(json!({"external_power": now, "changed": false}));
        }
        let before = self.running_profile();
        self.external_power = now;
        if self.running_profile() != before && Path::new(STATE).exists() {
            log(&format!(
                "{}: running {} clocks",
                if now { "on external power" } else { "on battery" },
                self.running_profile()
            ));
            if let Err(e) = self.apply() {
                // Undo any clusters and GPU limits that did change. Otherwise
                // unplugging before the retry can leave charger clocks on battery.
                self.external_power = !now;
                if let Err(why) = self.apply() {
                    log(&format!("restoring clocks after a power change: {why}"));
                }
                return Err(e);
            }
        }
        Ok(json!({"external_power": now, "changed": true}))
    }

    fn status(&self) -> Value {
        let mut st = json!({"profile": self.profile, "running_profile": self.running_profile(),
                            "external_power": self.external_power, "gpu_level": self.gpu_level,
                            "manual_mhz": self.manual_mhz, "soc": self.hw.soc, "warnings": self.warnings,
                            "charge": self.charge.status()});
        let cpu: Option<BTreeMap<String, i64>> = self
            .hw
            .policies
            .keys()
            .map(|p| read(format!("{CPUFREQ}/{p}/scaling_max_freq")).ok()?.parse().ok().map(|v| (p.clone(), v)))
            .collect();
        if let Some(cpu) = cpu {
            st["cpu_max"] = json!(cpu);
            if let Some(gpu) = &self.hw.gpu {
                let g: Option<serde_json::Map<String, Value>> = ["min_freq", "max_freq", "cur_freq"]
                    .iter()
                    .map(|k| read(format!("{gpu}/{k}")).ok()?.parse::<i64>().ok().map(|v| (k.to_string(), json!(v))))
                    .collect();
                if let Some(g) = g {
                    st["gpu"] = Value::Object(g);
                }
            }
        }
        st
    }

    fn reload(&mut self) -> Io<Value> {
        self.load_config();
        if let Some(eff) = &self.eff {
            if !eff.profiles.contains_key(&self.profile) {
                self.profile = eff.default.clone();
            }
        }
        if Path::new(STATE).exists() {
            self.apply()?;
        }
        Ok(json!({"warnings": self.warnings, "factory_ok": self.factory.is_some()}))
    }
}

// --- D-Bus ------------------------------------------------------------------------------------

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.steamling.Perf.Error")]
enum PerfError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
}

type Shared = Arc<Mutex<Perf>>;
static CONN: OnceLock<Connection> = OnceLock::new();

/// steamos-manager's relay proxies cache properties, so every change must be signalled.
async fn emit(perf: &Shared, ifaces: &[&str]) {
    let Some(conn) = CONN.get() else { return };
    for iface in ifaces {
        let props = perf.lock().unwrap().props(iface);
        let _ = conn
            .emit_signal(
                None::<()>,
                OBJ,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(*iface, props, Vec::<String>::new()),
            )
            .await;
    }
}

fn reply(r: Io<Value>) -> std::result::Result<String, PerfError> {
    r.map(|v| v.to_string()).map_err(PerfError::Failed)
}

fn set_result(r: Io<bool>, name: &str) -> fdo::Result<()> {
    match r {
        Ok(true) => Ok(()),
        Ok(false) => Err(fdo::Error::InvalidArgs(format!("{name}: value refused"))),
        Err(e) => {
            log(&format!("set {name} failed: {e}"));
            Err(fdo::Error::Failed(e))
        }
    }
}

struct Native(Shared);

#[interface(name = "org.steamling.Perf1")]
impl Native {
    async fn get_profiles(&self) -> std::result::Result<String, PerfError> {
        let p = self.0.lock().unwrap();
        reply(Ok(p.profiles_json(p.eff.as_ref(), &p.warnings)))
    }

    async fn get_factory_profiles(&self) -> std::result::Result<String, PerfError> {
        let p = self.0.lock().unwrap();
        let eff = p.factory.as_ref().map(|f| pp::layer_override(f, None).0);
        reply(Ok(p.profiles_json(eff.as_ref(), &[])))
    }

    async fn get_capabilities(&self) -> std::result::Result<String, PerfError> {
        reply(Ok(self.0.lock().unwrap().capabilities()))
    }

    async fn get_status(&self) -> std::result::Result<String, PerfError> {
        reply(Ok(self.0.lock().unwrap().status()))
    }

    async fn reload(&self) -> std::result::Result<String, PerfError> {
        let r = self.0.lock().unwrap().reload();
        if r.is_ok() {
            emit(&self.0, &[IFACE_PROFILE, NATIVE, IFACE_GPU]).await;
        }
        reply(r)
    }

    async fn power_changed(&self) -> std::result::Result<String, PerfError> {
        reply(self.0.lock().unwrap().power_changed())
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn available_profiles(&self) -> Vec<String> {
        self.0.lock().unwrap().ids().0
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn profile(&self) -> String {
        self.0.lock().unwrap().profile.clone()
    }

    #[zbus(property)]
    async fn set_profile(&mut self, v: String) -> fdo::Result<()> {
        let r = self.0.lock().unwrap().set_profile(&v);
        let ok = matches!(r, Ok(true));
        let out = set_result(r, "Profile");
        if ok {
            emit(&self.0, &[IFACE_PROFILE, NATIVE]).await;
        }
        out
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn suggested_default_profile(&self) -> String {
        self.0.lock().unwrap().ids().1
    }
}

struct ProfileIface(Shared);

#[interface(name = "com.steampowered.SteamOSManager1.PerformanceProfile1")]
impl ProfileIface {
    #[zbus(property(emits_changed_signal = "false"))]
    async fn available_performance_profiles(&self) -> Vec<String> {
        self.0.lock().unwrap().ids().0
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn performance_profile(&self) -> String {
        self.0.lock().unwrap().profile.clone()
    }

    #[zbus(property)]
    async fn set_performance_profile(&mut self, v: String) -> fdo::Result<()> {
        let r = self.0.lock().unwrap().set_profile(&v);
        let ok = matches!(r, Ok(true));
        let out = set_result(r, "PerformanceProfile");
        if ok {
            emit(&self.0, &[IFACE_PROFILE, NATIVE]).await;
        }
        out
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn suggested_default_performance_profile(&self) -> String {
        self.0.lock().unwrap().ids().1
    }
}

struct GpuIface(Shared);

#[interface(name = "com.steampowered.SteamOSManager1.GpuPerformanceLevel1")]
impl GpuIface {
    #[zbus(property(emits_changed_signal = "false"))]
    async fn available_gpu_performance_levels(&self) -> Vec<String> {
        self.0.lock().unwrap().gpu_levels()
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn gpu_performance_level(&self) -> String {
        self.0.lock().unwrap().gpu_level.clone()
    }

    #[zbus(property)]
    async fn set_gpu_performance_level(&mut self, v: String) -> fdo::Result<()> {
        let r = self.0.lock().unwrap().set_gpu(Some(&v), None);
        let ok = matches!(r, Ok(true));
        let out = set_result(r, "GpuPerformanceLevel");
        if ok {
            emit(&self.0, &[IFACE_GPU]).await;
        }
        out
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn manual_gpu_clock(&self) -> u32 {
        self.0.lock().unwrap().manual_mhz
    }

    #[zbus(property)]
    async fn set_manual_gpu_clock(&mut self, v: u32) -> fdo::Result<()> {
        let r = self.0.lock().unwrap().set_gpu(None, Some(v));
        let ok = matches!(r, Ok(true));
        let out = set_result(r, "ManualGpuClock");
        if ok {
            emit(&self.0, &[IFACE_GPU]).await;
        }
        out
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn manual_gpu_clock_min(&self) -> u32 {
        self.0.lock().unwrap().gpu_min_mhz()
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn manual_gpu_clock_max(&self) -> u32 {
        self.0.lock().unwrap().gpu_top_mhz()
    }
}

struct ChargeIface(Shared);

#[interface(name = "com.steampowered.SteamOSManager1.BatteryChargeLimit1")]
impl ChargeIface {
    /// -1 for none, as steamos-manager has it.
    #[zbus(property(emits_changed_signal = "false"))]
    async fn max_charge_level(&self) -> i32 {
        self.0.lock().unwrap().charge.limit().unwrap_or(-1)
    }

    #[zbus(property)]
    async fn set_max_charge_level(&mut self, v: i32) -> fdo::Result<()> {
        let r = self.0.lock().unwrap().charge.set_limit(charge::limit_of(v));
        if let Err(e) = r {
            log(&format!("set MaxChargeLevel failed: {e}"));
            return Err(fdo::Error::Failed(e.to_string()));
        }
        emit(&self.0, &[IFACE_CHARGE]).await;
        Ok(())
    }

    #[zbus(property(emits_changed_signal = "const"))]
    async fn suggested_minimum_limit(&self) -> i32 {
        charge::LOWEST
    }
}

struct CpuIface(Shared);

#[interface(name = "com.steampowered.SteamOSManager1.CpuScaling1")]
impl CpuIface {
    #[zbus(property(emits_changed_signal = "false"))]
    async fn available_cpu_scaling_governors(&self) -> Vec<String> {
        vec![GOVERNOR.to_string()]
    }

    #[zbus(property(emits_changed_signal = "false"))]
    async fn cpu_scaling_governor(&self) -> String {
        self.0.lock().unwrap().hw.governor()
    }

    #[zbus(property)]
    async fn set_cpu_scaling_governor(&mut self, v: String) -> fdo::Result<()> {
        let r = self.0.lock().unwrap().set_governor(&v);
        let ok = matches!(r, Ok(true));
        let out = set_result(r, "CpuScalingGovernor");
        if ok {
            emit(&self.0, &[IFACE_CPU]).await;
        }
        out
    }
}

pub fn reset_stock() -> Result<()> {
    // the battery first: a clock that can't be put back is no reason to leave it resting
    let charged = Charge::probe().release();
    Hardware::probe().reset_stock()?;
    Ok(charged?)
}

/// Started before the power supplies could be read, perfd took the handheld for one that's not on a
/// charger, and left the battery to charge past its limit. This looks again once they can be.
fn look_again(perf: &Shared) {
    for _ in 0..120 {
        let mut perf = perf.lock().unwrap();
        if perf.charge.answers() {
            if let Err(e) = perf.power_changed() {
                log(&format!("the power supplies came late: {e}"));
            }
            return;
        }
        drop(perf);
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub fn run() -> Result<()> {
    let early = !Charge::probe().answers();
    let perf: Shared = Arc::new(Mutex::new(Perf::new(Hardware::probe())));
    if early {
        let perf = perf.clone();
        std::thread::spawn(move || look_again(&perf));
    }
    zbus::block_on(async {
        let conn = zbus::connection::Builder::system()?
            .serve_at(OBJ, Native(perf.clone()))?
            .serve_at(OBJ, ProfileIface(perf.clone()))?
            .serve_at(OBJ, GpuIface(perf.clone()))?
            .serve_at(OBJ, CpuIface(perf.clone()))?
            .serve_at(OBJ, ChargeIface(perf.clone()))?
            .name(BUS)?
            .build()
            .await?;
        let _ = CONN.set(conn.clone());
        // zbus stops reading after a message it can't make sense of, and any program on the bus can
        // send one. The name would stay ours with nobody answering, so systemd starts this again.
        conn.closed().await;
        Err("the connection to D-Bus was cut".into())
    })
}

#[cfg(test)]
mod tests {
    use super::{external_power_in, Hardware};
    use std::collections::{BTreeMap, HashMap};
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn a_missing_cpu_policy_does_not_strand_the_other_clusters() {
        let root = std::env::temp_dir().join(format!("steamlingd-clusters-{}", std::process::id()));
        fs::create_dir_all(root.join("policy3")).unwrap();
        let mut hw = Hardware {
            policies: BTreeMap::new(),
            gpu: None,
            gpu_freqs: vec![],
            cpu_req: HashMap::new(),
            gpu_req: (None, None),
            soc: String::new(),
        };
        let caps = BTreeMap::from([("policy0".into(), 100), ("policy3".into(), 200)]);
        assert!(hw.set_cpu_max_in(&root, &caps).is_err());
        assert_eq!(hw.cpu_req.get("policy0"), None);
        let big = root.join("policy3/scaling_max_freq");
        assert_eq!(fs::read_to_string(&big).unwrap(), "200");
        // A thermal cap changes the readback. Retry just the missing write.
        fs::write(&big, "175").unwrap();
        fs::create_dir(root.join("policy0")).unwrap();
        hw.set_cpu_max_in(&root, &caps).unwrap();
        assert_eq!(fs::read_to_string(root.join("policy0/scaling_max_freq")).unwrap(), "100");
        assert_eq!(fs::read_to_string(&big).unwrap(), "175");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn half_a_clock_change_is_not_forgotten() {
        let gpu = std::env::temp_dir().join(format!("steamlingd-gpu-{}", std::process::id()));
        let _ = fs::remove_dir_all(&gpu);
        fs::create_dir_all(&gpu).unwrap();
        let mut hw = Hardware {
            policies: BTreeMap::new(),
            gpu: Some(gpu.display().to_string()),
            gpu_freqs: vec![100, 300, 680],
            cpu_req: HashMap::new(),
            gpu_req: (None, None),
            soc: String::new(),
        };
        let now = || ["min_freq", "max_freq"].map(|f| fs::read_to_string(gpu.join(f)).unwrap_or_default());
        hw.set_gpu_range(100, 680).unwrap();
        assert_eq!(now(), ["100", "680"]);
        // the minimum doesn't take
        fs::remove_file(gpu.join("min_freq")).unwrap();
        fs::create_dir(gpu.join("min_freq")).unwrap();
        assert!(hw.set_gpu_range(200, 300).is_err());
        assert_eq!(now()[1], "300");
        // the old range is asked for again, and the maximum has to go back up for that
        fs::remove_dir(gpu.join("min_freq")).unwrap();
        hw.set_gpu_range(100, 680).unwrap();
        assert_eq!(now()[1], "680");
        fs::remove_dir_all(gpu).unwrap();
    }

    fn tree(name: &str, supplies: &[(&str, &[(&str, &str)])]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("steamlingd-psy-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (s, attrs) in supplies {
            fs::create_dir_all(root.join(s)).unwrap();
            for (a, v) in *attrs {
                fs::write(root.join(s).join(a), format!("{v}\n")).unwrap();
            }
        }
        root
    }

    const BATTERY: (&str, &[(&str, &str)]) = ("battery", &[("type", "Battery"), ("status", "Not charging")]);

    #[test]
    fn a_plain_usb_charger_is_not_external_power() {
        // What an RP6 on a 5 V wall brick reports: both USB supplies online, neither on PD.
        let root = tree(
            "dcp",
            &[
                BATTERY,
                (
                    "qcom-battmgr-usb",
                    &[
                        ("type", "USB"),
                        ("online", "1"),
                        ("usb_type", "Unknown SDP [DCP] CDP ACA C PD PD_DRP PD_PPS BrickID"),
                    ],
                ),
                ("qcom-battmgr-wls", &[("type", "Wireless"), ("online", "0")]),
                (
                    "ucsi-source-psy-pmic_glink.ucsi.01",
                    &[("type", "USB"), ("online", "1"), ("usb_type", "[C] PD PD_PPS")],
                ),
            ],
        );
        assert!(!external_power_in(&root));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pd_and_non_usb_supplies_are() {
        for (name, kind, usb_type) in [
            ("pd", "USB", Some("C [PD] PD_PPS")),
            ("pps", "USB", Some("Unknown SDP DCP [PD_PPS]")),
            ("mains", "Mains", None),
            ("wls", "Wireless", None),
            ("oldpd", "USB_PD", None),
        ] {
            let mut attrs = vec![("type", kind), ("online", "1")];
            if let Some(t) = usb_type {
                attrs.push(("usb_type", t));
            }
            let root = tree(name, &[BATTERY, ("psy", &attrs)]);
            assert!(external_power_in(&root), "{name}");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn offline_or_unknown_usb_is_not() {
        for (name, attrs) in [
            ("off", vec![("type", "USB"), ("online", "0"), ("usb_type", "[PD]")]),
            ("bare", vec![("type", "USB"), ("online", "1")]),
            ("olddcp", vec![("type", "USB_DCP"), ("online", "1")]),
        ] {
            let root = tree(name, &[BATTERY, ("psy", &attrs)]);
            assert!(!external_power_in(&root), "{name}");
            fs::remove_dir_all(root).unwrap();
        }
        assert!(!external_power_in(std::path::Path::new("/nonexistent")));
    }
}
