// What the launcher's tests share: a scratch folder that cleans up after itself, a Launch whose
// system files all point into it, and a Proton to launch games with.
use super::*;

pub(super) struct Tmp(pub(super) String);

impl Tmp {
    pub(super) fn new(name: &str) -> Tmp {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = format!("{}/steamling-launch-{name}-{}-{n}", std::env::temp_dir().display(), std::process::id());
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    pub(super) fn p(&self, rel: &str) -> String {
        format!("{}/{rel}", self.0)
    }
    pub(super) fn mkdir(&self, rel: &str) -> String {
        let p = self.p(rel);
        fs::create_dir_all(&p).unwrap();
        p
    }
    pub(super) fn write(&self, rel: &str, text: &str) -> String {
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

pub(super) fn sys(t: &Tmp) -> Sys {
    Sys {
        tweaks: t.p("etc/game-tweaks.json"),
        fex_profiles: t.p("share/fex-profiles.json"),
        fex_config: t.p("fex-emu/Config.json"),
        turnip_arm: t.p("share/vk-arm"),
        turnip_x86: t.p("share/vk-x86"),
        container_vk_list: t.p("share/vk-x86-container.list"),
        fex_guest: t.p("guest"),
        game_mode: t.p("run/game-mode"),
        ns_data: t.p("neuralscale"),
        ns_layer_arm: t.p("layer.json"),
        ns_layer_x86: t.p("neuralscale-x86"),
        ns_x86_lib: t.p("x86-layer"),
        ns_cdsprpc: t.p("lib/libcdsprpc.so.1"),
        ns_cdsp_node: t.p("dev/fastrpc-cdsp"),
        ns_dsp_base: t.p("hexagon-dsp"),
        ns_status: t.p("shm/neuralscale"),
        model: t.p("model"),
        cards: t.p("cards/"),
        systemctl: t.p("systemctl"),
        steam_env: t.p("steam-env"),
    }
}

pub(super) fn launch(t: &Tmp, env: &[(&str, &str)]) -> Launch {
    let mut e = Env(vec![("HOME".into(), t.p("home").into())]);
    for (k, v) in env {
        e.set(k, v).unwrap();
    }
    Launch { logs: Some(Vec::new()), ..Launch::new(e, sys(t)) }
}

pub(super) fn env_of(l: &Launch, key: &str) -> Option<String> {
    l.env.get(key)
}

pub(super) fn settings(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

pub(super) const PROTON_SCRIPT: &str = "#!/usr/bin/env python3\nimport os\nfex_application_profiles = {\n    \"292030\" : { # The Witcher 3: Wild Hunt\n        \
    \"setup*\": {\n            \"X87ReducedPrecision\": \"0\"\n        }\n    }\n}\ndef main():\n    pass\n";

/// An ARM Proton: is_arm() looks for aarch64-windows builtins.
pub(super) fn arm_proton(t: &Tmp) -> String {
    let tool = t.mkdir("Proton 11.0 (ARM64)");
    t.mkdir("Proton 11.0 (ARM64)/files/lib/wine/aarch64-windows");
    t.write("Proton 11.0 (ARM64)/proton", PROTON_SCRIPT);
    tool
}

/// What Steam starts, with one of its containers around Proton.
pub(super) fn command(tool: &str, program: &str, more: &[&str]) -> Vec<OsString> {
    let proton = format!("{tool}/proton");
    let head = ["AppId=5", "--", "/slr/_v2-entry-point", "--verb=waitforexitandrun", "--", &proton];
    head.iter().chain(&["waitforexitandrun", program]).chain(more).map(OsString::from).collect()
}
