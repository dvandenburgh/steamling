// Power-profile data for perfd: parse, layer, validate, resolve. A port of steamling_perf.py,
// which scripts/check-power-profiles.py still runs at build time; the parity test below holds the
// two to the same answers on the shipped files and on the cases that script checks.
use super::ini::{self, Ini};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

pub const UNDERCLOCK_LEVELS: [&str; 4] = ["none", "small", "medium", "large"];
const PROFILE_KEYS: [&str; 5] = ["label", "underclock", "cpu_max", "gpu_min", "gpu_max"];
const SOC_OVERLAY_KEYS: [&str; 2] = ["gpu_min", "gpu_max"];
const GENERAL_KEYS: [&str; 3] = ["default_profile", "gpu_manual_min", "charger_profile"];

/// Python's repr of a sorted list of strings: ['a', 'b']
fn pylist(mut v: Vec<String>) -> String {
    v.sort();
    format!("[{}]", v.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", "))
}

fn pyfloat(raw: &str) -> Result<f64, String> {
    raw.trim().replace('_', "").parse::<f64>().map_err(|_| format!("could not convert string to float: '{raw}'"))
}

fn ratio(raw: &str, lo: f64, hi: f64) -> Result<f64, String> {
    let v = pyfloat(raw)?;
    if lo <= v && v <= hi {
        Ok(v)
    } else {
        Err(format!("{raw} outside {lo:?}..{hi:?}"))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub id: String,
    pub label: String,
    pub underclock: String,
    pub cpu_max: f64,
    pub gpu_min: f64,
    pub gpu_max: f64,
}

impl Profile {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "label": self.label, "underclock": self.underclock,
               "cpu_max": self.cpu_max, "gpu_min": self.gpu_min, "gpu_max": self.gpu_max})
    }
}

type Keys = Vec<(String, String)>;
type Overlay = Vec<(String, f64)>;

fn get<'a>(keys: &'a Keys, k: &str) -> Option<&'a str> {
    keys.iter().rev().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str())
}

fn merge(base: &Keys, over: &Keys) -> Keys {
    let mut out = base.clone();
    for (k, v) in over {
        match out.iter_mut().find(|(kk, _)| kk == k) {
            Some(slot) => slot.1 = v.clone(),
            None => out.push((k.clone(), v.clone())),
        }
    }
    out
}

/// keys: merged str->str for one profile. Returns the typed profile or an error.
pub fn validate_profile(pid: &str, keys: &Keys) -> Result<Profile, String> {
    let unknown: Vec<String> =
        keys.iter().map(|(k, _)| k.clone()).filter(|k| !PROFILE_KEYS.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        return Err(format!("unknown key(s) {}", pylist(unknown)));
    }
    let missing: Vec<String> =
        PROFILE_KEYS[1..].iter().filter(|k| get(keys, k).is_none()).map(|k| k.to_string()).collect();
    if !missing.is_empty() {
        return Err(format!("missing key(s) {}", pylist(missing)));
    }
    let title = {
        // str.title() on an id: capitalise each run of letters
        let mut out = String::new();
        let mut prev_alpha = false;
        for c in pid.chars() {
            if c.is_alphabetic() {
                if prev_alpha {
                    out.extend(c.to_lowercase())
                } else {
                    out.extend(c.to_uppercase())
                }
                prev_alpha = true;
            } else {
                out.push(c);
                prev_alpha = false;
            }
        }
        out
    };
    let prof = Profile {
        id: pid.to_string(),
        label: get(keys, "label").map(str::to_string).unwrap_or(title),
        underclock: get(keys, "underclock").unwrap().to_string(),
        cpu_max: ratio(get(keys, "cpu_max").unwrap(), 0.3, 1.0)?,
        gpu_min: ratio(get(keys, "gpu_min").unwrap(), 0.0, 1.0)?,
        gpu_max: ratio(get(keys, "gpu_max").unwrap(), 0.3, 1.0)?,
    };
    if !UNDERCLOCK_LEVELS.contains(&prof.underclock.as_str()) {
        return Err(format!("underclock '{}' not in ('none', 'small', 'medium', 'large')", prof.underclock));
    }
    if prof.gpu_min > prof.gpu_max {
        return Err("gpu_min > gpu_max".into());
    }
    Ok(prof)
}

fn validate_overlay(keys: &Keys) -> Result<Overlay, String> {
    let unknown: Vec<String> =
        keys.iter().map(|(k, _)| k.clone()).filter(|k| !SOC_OVERLAY_KEYS.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        return Err(format!("unknown key(s) {}", pylist(unknown)));
    }
    keys.iter().map(|(k, v)| Ok((k.clone(), ratio(v, if k == "gpu_min" { 0.0 } else { 0.3 }, 1.0)?))).collect()
}

fn overlay_get(o: &Overlay, k: &str) -> Option<f64> {
    o.iter().find(|(kk, _)| kk == k).map(|(_, v)| *v)
}

fn overlay_update(base: &Overlay, over: &Overlay) -> Overlay {
    let mut out = base.clone();
    for (k, v) in over {
        match out.iter_mut().find(|(kk, _)| kk == k) {
            Some(slot) => slot.1 = *v,
            None => out.push((k.clone(), *v)),
        }
    }
    out
}

pub type Tables = BTreeMap<String, BTreeMap<String, BTreeMap<String, i64>>>;

#[derive(Debug, Clone)]
pub struct Factory {
    pub order: Vec<String>,
    raw: HashMap<String, Keys>,
    pub profiles: HashMap<String, Profile>,
    pub overlays: Vec<((String, String), Overlay)>,
    pub tables: Tables,
    pub default: String,
    pub gpu_manual_min: f64,
    pub charger_profile: String,
}

/// The effective set: the factory with the /etc override layered on.
#[derive(Debug, Clone)]
pub struct Eff {
    pub order: Vec<String>,
    pub profiles: HashMap<String, Profile>,
    pub overlays: Vec<((String, String), Overlay)>,
    pub tables: Tables,
    pub default: String,
    pub gpu_manual_min: f64,
    pub charger_profile: String,
}

fn parse_err(e: String) -> String {
    e
}

/// Parse the factory file plus the family BSP's drop-ins ((name, text) pairs). Any defect is an
/// error: it is a build-time bug.
pub fn load_factory(text: &str, dropins: &[(String, String)]) -> Result<Factory, String> {
    // Drop-ins carry only the SoC's hardware data, so a family BSP can never redefine a profile.
    for (name, dtext) in dropins {
        let d = ini::parse(dtext).map_err(|e| format!("{name} does not parse: {}", parse_err(e)))?;
        for sec in d.names() {
            let parts: Vec<&str> = sec.split('.').collect();
            if parts.len() != 3 || !["profile", "underclock"].contains(&parts[0]) {
                return Err(format!(
                    "{name}: [{sec}] is not an [underclock.<SOC>.<level>] table or a [profile.<id>.<SOC>] overlay"
                ));
            }
        }
    }
    // One strict parse of the whole set: a section two files both define fails as a duplicate.
    let mut all = vec![text.to_string()];
    all.extend(dropins.iter().map(|(_, t)| t.clone()));
    let p: Ini = ini::parse(&all.join("\n")).map_err(|e| format!("factory file does not parse: {e}"))?;
    let general = p.section("general").ok_or("no [general] section")?;
    let unknown: Vec<String> =
        general.iter().map(|(k, _)| k.clone()).filter(|k| !GENERAL_KEYS.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        return Err(format!("[general] unknown key(s) {}", pylist(unknown)));
    }
    let mut f = Factory {
        order: Vec::new(),
        raw: HashMap::new(),
        profiles: HashMap::new(),
        overlays: Vec::new(),
        tables: BTreeMap::new(),
        default: String::new(),
        gpu_manual_min: 0.0,
        charger_profile: String::new(),
    };
    for sec in p.names() {
        let keys = p.section(sec).unwrap();
        let parts: Vec<&str> = sec.split('.').collect();
        let r: Result<(), String> = (|| {
            if parts[0] == "profile" && parts.len() == 2 {
                f.order.push(parts[1].to_string());
                f.raw.insert(parts[1].to_string(), keys.clone());
                f.profiles.insert(parts[1].to_string(), validate_profile(parts[1], &keys)?);
            } else if parts[0] == "profile" && parts.len() == 3 {
                let key = (parts[1].to_string(), parts[2].to_string());
                let o = validate_overlay(&keys)?;
                match f.overlays.iter_mut().find(|(k, _)| *k == key) {
                    Some(slot) => slot.1 = o,
                    None => f.overlays.push((key, o)),
                }
            } else if parts[0] == "underclock" && parts.len() == 3 {
                let (soc, level) = (parts[1], parts[2]);
                if !UNDERCLOCK_LEVELS[1..].contains(&level) {
                    return Err(format!("level '{level}' not in ('small', 'medium', 'large')"));
                }
                let mut caps = BTreeMap::new();
                for (k, v) in &keys {
                    let ok = k
                        .strip_prefix("policy")
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
                    if !ok {
                        return Err(format!("key '{k}' is not policyN"));
                    }
                    let n = v
                        .trim()
                        .replace('_', "")
                        .parse::<i64>()
                        .map_err(|_| format!("invalid literal for int() with base 10: '{v}'"))?;
                    caps.insert(k.clone(), n);
                }
                f.tables.entry(soc.to_string()).or_default().insert(level.to_string(), caps);
            } else if sec != "general" {
                return Err("unknown section".into());
            }
            Ok(())
        })();
        r.map_err(|e| format!("[{sec}]: {e}"))?;
    }
    if f.order.is_empty() {
        return Err("no profiles".into());
    }
    for ((pid, soc), _) in &f.overlays {
        if !f.profiles.contains_key(pid) {
            return Err(format!("[profile.{pid}.{soc}] overlays an unknown profile"));
        }
    }
    f.default = get(&general, "default_profile").unwrap_or("").to_string();
    if !f.profiles.contains_key(&f.default) {
        return Err(format!("default_profile '{}' is not a profile", f.default));
    }
    f.gpu_manual_min = ratio(get(&general, "gpu_manual_min").unwrap_or("0"), 0.0, 1.0)
        .map_err(|e| format!("[general] gpu_manual_min: {e}"))?;
    f.charger_profile = get(&general, "charger_profile").unwrap_or("").to_string();
    if !f.charger_profile.is_empty() && !f.profiles.contains_key(&f.charger_profile) {
        return Err(format!("charger_profile '{}' is not a profile", f.charger_profile));
    }
    Ok(f)
}

/// Apply the /etc override over a parsed factory. Never fails: a bad profile keeps its factory
/// definition and a bad file is ignored whole; both come back as warnings.
pub fn layer_override(factory: &Factory, text: Option<&str>) -> (Eff, Vec<String>) {
    let mut eff = Eff {
        order: factory.order.clone(),
        profiles: factory.profiles.clone(),
        overlays: factory.overlays.clone(),
        tables: factory.tables.clone(),
        default: factory.default.clone(),
        gpu_manual_min: factory.gpu_manual_min,
        charger_profile: factory.charger_profile.clone(),
    };
    let mut warnings = Vec::new();
    let Some(text) = text else { return (eff, warnings) };
    let p = match ini::parse(text) {
        Ok(p) => p,
        Err(e) => return (eff, vec![format!("override ignored, does not parse: {e}")]),
    };
    for sec in p.names() {
        let keys = p.section(sec).unwrap();
        let parts: Vec<&str> = sec.split('.').collect();
        if parts[0] == "profile" && parts.len() == 2 {
            let pid = parts[1];
            if !factory.profiles.contains_key(pid) {
                warnings.push(format!("[{sec}] ignored: no such profile"));
                continue;
            }
            let merged = merge(&factory.raw[pid], &keys);
            match validate_profile(pid, &merged) {
                Ok(prof) => {
                    eff.profiles.insert(pid.to_string(), prof);
                }
                Err(e) => warnings.push(format!("[{sec}] ignored, factory values kept: {e}")),
            }
        } else if parts[0] == "profile" && parts.len() == 3 {
            let key = (parts[1].to_string(), parts[2].to_string());
            if !factory.profiles.contains_key(parts[1]) {
                warnings.push(format!("[{sec}] ignored: no such profile"));
                continue;
            }
            let base = factory.overlays.iter().find(|(k, _)| *k == key).map(|(_, o)| o.clone()).unwrap_or_default();
            match validate_overlay(&keys) {
                Ok(o) => {
                    let merged = overlay_update(&base, &o);
                    match eff.overlays.iter_mut().find(|(k, _)| *k == key) {
                        Some(slot) => slot.1 = merged,
                        None => eff.overlays.push((key, merged)),
                    }
                }
                Err(e) => warnings.push(format!("[{sec}] ignored, factory values kept: {e}")),
            }
        } else if sec == "general" {
            for (k, v) in &keys {
                if k == "default_profile" && factory.profiles.contains_key(v) {
                    eff.default = v.clone();
                } else if k == "charger_profile" && (v.is_empty() || factory.profiles.contains_key(v)) {
                    eff.charger_profile = v.clone();
                } else if k == "gpu_manual_min" {
                    match ratio(v, 0.0, 1.0) {
                        Ok(r) => eff.gpu_manual_min = r,
                        Err(e) => warnings.push(format!("[general] gpu_manual_min ignored: {e}")),
                    }
                } else {
                    warnings.push(format!("[general] {k}={v} ignored"));
                }
            }
        } else {
            // Underclock tables are hardware data, not a user preference.
            warnings.push(format!("[{sec}] ignored: only profile and general sections are overridable"));
        }
    }
    (eff, warnings)
}

/// The profile whose clocks go in: the picked one, stepped up to charger_profile while the
/// handheld runs on external power. Profiles rank by their order in the file, fastest first, so a
/// pick already at or above charger_profile is never lowered.
pub fn on_power(eff: &Eff, pid: &str, external_power: bool) -> String {
    let charger = eff.charger_profile.as_str();
    let pos = |p: &str| eff.order.iter().position(|x| x == p);
    if !external_power || charger.is_empty() || !eff.profiles.contains_key(charger) || pos(pid).is_none() {
        return pid.to_string();
    }
    if pos(charger) < pos(pid) {
        charger.to_string()
    } else {
        pid.to_string()
    }
}

pub fn choose_at_most(freqs: &[i64], target: i64) -> i64 {
    freqs.iter().copied().filter(|&f| f <= target).max().unwrap_or_else(|| *freqs.iter().min().unwrap())
}

pub fn choose_at_least(freqs: &[i64], target: i64) -> i64 {
    freqs.iter().copied().filter(|&f| f >= target).min().unwrap_or_else(|| *freqs.iter().max().unwrap())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub cpu_max: BTreeMap<String, i64>,
    pub gpu: Option<(i64, i64)>, // (min, max) Hz
}

impl Resolved {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("cpu_max".into(), json!(self.cpu_max));
        if let Some((lo, hi)) = self.gpu {
            m.insert("gpu_min".into(), json!(lo));
            m.insert("gpu_max".into(), json!(hi));
        }
        Value::Object(m)
    }
}

/// Concrete targets for one profile on this SoC.
pub fn resolve(eff: &Eff, pid: &str, soc: &str, cpu_freqs: &BTreeMap<String, Vec<i64>>, gpu_freqs: &[i64]) -> Resolved {
    let prof = &eff.profiles[pid];
    let overlay =
        eff.overlays.iter().find(|((p, s), _)| p == pid && s == soc).map(|(_, o)| o.clone()).unwrap_or_default();
    let gpu_min = overlay_get(&overlay, "gpu_min").unwrap_or(prof.gpu_min);
    let gpu_max = overlay_get(&overlay, "gpu_max").unwrap_or(prof.gpu_max);
    let table = eff.tables.get(soc).and_then(|t| t.get(&prof.underclock));
    let mut caps = BTreeMap::new();
    for (policy, freqs) in cpu_freqs {
        let top = *freqs.iter().max().unwrap();
        let target = if prof.underclock == "none" {
            top
        } else if let Some(table) = table {
            *table.get(policy).unwrap_or(&top)
        } else {
            (top as f64 * prof.cpu_max) as i64
        };
        caps.insert(policy.clone(), choose_at_most(freqs, target));
    }
    let gpu = (!gpu_freqs.is_empty()).then(|| {
        let top = *gpu_freqs.iter().max().unwrap();
        let hi = choose_at_most(gpu_freqs, (top as f64 * gpu_max) as i64);
        let lo = if gpu_min > 0.0 {
            choose_at_least(gpu_freqs, (top as f64 * gpu_min) as i64)
        } else {
            *gpu_freqs.iter().min().unwrap()
        };
        (lo.min(hi), hi)
    });
    Resolved { cpu_max: caps, gpu }
}

/// compatible: the NUL-separated /proc/device-tree/compatible string.
pub fn soc_class(compatible: &str) -> String {
    for c in compatible.split('\0') {
        if let Some(n) = c.strip_prefix("qcom,sm") {
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                return format!("SM{n}");
            }
        }
    }
    String::new()
}

impl Eff {
    pub fn overlays_json(&self) -> Value {
        let mut m = Map::new();
        for ((p, s), o) in &self.overlays {
            m.insert(format!("{p}.{s}"), Value::Object(o.iter().map(|(k, v)| (k.clone(), json!(v))).collect()));
        }
        Value::Object(m)
    }

    pub fn profiles_json(&self) -> Value {
        Value::Object(self.order.iter().map(|k| (k.clone(), self.profiles[k].to_json())).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACTORY: &str = "[general]\ndefault_profile = Performance\ngpu_manual_min = 0.45\ncharger_profile = Performance\n\n[profile.Performance]\nlabel = Performance\nunderclock = none\ncpu_max = 1.0\ngpu_min = 0.0\ngpu_max = 1.0\n\n[profile.Powersave]\nunderclock = large\ncpu_max = 0.70\ngpu_min = 0.0\ngpu_max = 0.75\n";

    #[test]
    fn loads_and_resolves() {
        let f = load_factory(FACTORY, &[]).unwrap();
        assert_eq!(f.order, ["Performance", "Powersave"]);
        assert_eq!(f.profiles["Powersave"].label, "Powersave");
        let (eff, w) = layer_override(&f, None);
        assert!(w.is_empty());
        let cpu: BTreeMap<String, Vec<i64>> = [("policy0".into(), vec![300000, 1000000, 2000000])].into();
        let r = resolve(&eff, "Powersave", "SMX", &cpu, &[100, 200, 400]);
        assert_eq!(r.cpu_max["policy0"], 1000000); // 0.7 * 2000000 rounds down to an OPP
        assert_eq!(r.gpu, Some((100, 200)));
        assert_eq!(on_power(&eff, "Powersave", true), "Performance");
        assert_eq!(on_power(&eff, "Powersave", false), "Powersave");
    }

    #[test]
    fn override_warnings() {
        let f = load_factory(FACTORY, &[]).unwrap();
        for (text, warn) in [
            ("[profile.Performance]\ngpu_max = 7\n", true),
            ("[profile.Performance]\nturbo = yes\n", true),
            ("[profile.nope]\nunderclock = small\n", true),
            ("[profile\nunderclock small\n", true),
            ("[underclock.X.small]\npolicy0 = 1\n", true),
            ("[profile.Performance]\nunderclock = small\n", false),
        ] {
            let (eff, w) = layer_override(&f, Some(text));
            assert_eq!(!w.is_empty(), warn, "{text}: {w:?}");
            if !warn {
                assert_eq!(eff.profiles["Performance"].underclock, "small");
            } else {
                assert_eq!(eff.profiles, f.profiles);
            }
        }
    }

    #[test]
    fn soc() {
        assert_eq!(soc_class("retroid,rp6\0qcom,qcs8550\0qcom,sm8550\0"), "SM8550");
        assert_eq!(soc_class("x"), "");
    }
}

/// Parity with steamling_perf.py, which check-power-profiles.py still runs at build time. Only
/// runs inside a repo checkout (the crate lives at packages/shared/steamlingd); skipped when the
/// crate is built from a copied source tree.
#[cfg(test)]
mod parity {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const OVERRIDES: [&str; 9] = [
        "",
        "[profile.Balanced]\nunderclock = small\ngpu_max = 0.9\n",
        "[profile.Balanced]\ngpu_max = 7\n",
        "[profile.Balanced]\nturbo = yes\n",
        "[profile.nope]\nunderclock = small\n",
        "[general]\ncharger_profile =\ngpu_manual_min = 2\nfoo = bar\n",
        "[underclock.SM8550.small]\npolicy0 = 1\n",
        "[profile.Balanced.SM8550]\ngpu_min = 0.5\n",
        "[profile\nbroken",
    ];

    const PY: &str = r##"
import json, os, sys
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import steamling_perf as pp
factory, d, freqs, override = sys.argv[2:6]
dropins = [(n, open(os.path.join(d, n)).read()) for n in sorted(os.listdir(d)) if n.endswith(".conf")]
cpu, gpu = {}, []
for line in open(freqs):
    if not line.strip() or line.startswith("#"):
        continue
    name, *vals = line.split()
    if name == "gpu":
        gpu = [int(v) for v in vals]
    else:
        cpu[name] = [int(v) for v in vals]
f = pp.load_factory(open(factory).read(), dropins)
eff, w = pp.layer_override(f, None if override == "-" else override)
soc = sys.argv[6]
print(json.dumps({"order": eff["order"], "default": eff["default"], "gpu_manual_min": eff["gpu_manual_min"],
    "charger_profile": eff["charger_profile"], "profiles": eff["profiles"],
    "overlays": {f"{p}.{s}": v for (p, s), v in eff["overlays"].items()},
    "tables": eff["tables"],
    "resolved": {p: pp.resolve(eff, p, soc, cpu, gpu) for p in eff["order"]},
    "on_power": {p: pp.on_power(eff, p, True) for p in eff["order"]},
    "warnings": w}))
"##;

    fn freqs(path: &Path) -> (BTreeMap<String, Vec<i64>>, Vec<i64>) {
        let (mut cpu, mut gpu) = (BTreeMap::new(), Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut it = line.split_whitespace();
            let name = it.next().unwrap();
            let vals: Vec<i64> = it.map(|v| v.parse().unwrap()).collect();
            if name == "gpu" {
                gpu = vals
            } else {
                cpu.insert(name.to_string(), vals);
            }
        }
        (cpu, gpu)
    }

    fn rust(factory: &str, dropins: &[(String, String)], ovr: Option<&str>, soc: &str, f: &Path) -> Value {
        let fac = load_factory(factory, dropins).unwrap();
        let (eff, w) = layer_override(&fac, ovr);
        let (cpu, gpu) = freqs(f);
        json!({"order": eff.order, "default": eff.default, "gpu_manual_min": eff.gpu_manual_min,
               "charger_profile": eff.charger_profile, "profiles": eff.profiles_json(),
               "overlays": eff.overlays_json(), "tables": eff.tables,
               "resolved": eff.order.iter().map(|p| (p.clone(), resolve(&eff, p, soc, &cpu, &gpu).to_json())).collect::<Map<_, _>>(),
               "on_power": eff.order.iter().map(|p| (p.clone(), json!(on_power(&eff, p, true)))).collect::<Map<_, _>>(),
               "warnings": w})
    }

    #[test]
    fn matches_python() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let common = root.join("packages/shared/steamling-bsp-common");
        if !common.join("steamling_perf.py").exists() || Command::new("python3").arg("-V").output().is_err() {
            eprintln!("parity: not in a repo checkout or no python3, skipped");
            return;
        }
        let factory_path = common.join("power-profiles.conf");
        let factory = std::fs::read_to_string(&factory_path).unwrap();
        let mut checked = 0;
        for soc in crate::sys::list(root.join("devices")) {
            let d = root
                .join(format!("devices/{soc}/packages/steamling-bsp-{soc}/root/usr/share/steamling/power-profiles.d"));
            let f = root.join(format!("devices/{soc}/freqs.txt"));
            if !d.is_dir() || !f.exists() {
                continue;
            }
            let dropins: Vec<(String, String)> = crate::sys::list(&d)
                .into_iter()
                .filter(|n| n.ends_with(".conf"))
                .map(|n| {
                    let t = std::fs::read_to_string(d.join(&n)).unwrap();
                    (n, t)
                })
                .collect();
            let up = soc.to_uppercase();
            for ovr in OVERRIDES {
                let arg = if ovr.is_empty() { "-" } else { ovr };
                let out = Command::new("python3")
                    .args(["-c", PY])
                    .arg(&common)
                    .arg(&factory_path)
                    .arg(&d)
                    .arg(&f)
                    .arg(arg)
                    .arg(&up)
                    .output()
                    .unwrap();
                assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
                let mut py: Value = serde_json::from_slice(&out.stdout).unwrap();
                let mut rs = rust(&factory, &dropins, (!ovr.is_empty()).then_some(ovr), &up, &f);
                // configparser's parse-error wording is its own; only the prefix has to match.
                for v in [&mut py, &mut rs] {
                    for w in v["warnings"].as_array_mut().unwrap() {
                        if let Some(s) = w.as_str().filter(|s| s.starts_with("override ignored, does not parse:")) {
                            *w = json!(s.split(':').next().unwrap());
                        }
                    }
                }
                assert_eq!(rs, py, "{soc} with override {ovr:?}");
                checked += 1;
            }
        }
        assert!(checked > 0);
    }
}
