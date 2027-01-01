// steamling-gamepad-target - which virtual pad InputPlumber publishes for this session. The Deck
// targets are hidraw-only like real Deck hardware and publish no evdev joystick, so outside Steam
// nothing sees a pad; desktop mode asks for `xb360`. Every InputPlumber start re-reads its YAML
// (always `deck-uhid`), so the choice must be replayed after one, not just at session launch.
//
//   steamling-gamepad-target <kind>   switch to that pad, and remember it
//   steamling-gamepad-target --apply  replay the remembered pad and Governor's layout
//   steamling-gamepad-target --dock   hand player 1 to an external controller while docked, or back
use crate::sys;
use std::fs;
use std::path::Path;
use std::time::Duration;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, Proxy};

const SERVICE: &str = "org.shadowblip.InputPlumber";
const ROOT: &str = "/org/shadowblip/InputPlumber";
const IFACE: &str = "org.shadowblip.Input.CompositeDevice";
const TARGET_IFACE: &str = "org.shadowblip.Input.Target";
const STATE: &str = "/run/steamling/gamepad-target";
// Docked with a controller plugged in, the built-in pad is out of reach, yet it stays player 1
// and games and emulators listen to it instead of the controller in your hands. So while the
// handheld drives an external display and another gamepad is connected, the built-in pad's
// virtual controller is taken away (keyboard and volume keys stay). DOCKED lists the composites
// it was taken from, so undocking or unplugging puts back exactly those. --dock (run on every
// controller or display hotplug) decides; every other call here keeps to what it says.
// /etc/steamling/keep-builtin-pad-docked turns the hand-off off.
const DOCKED: &str = "/run/steamling/builtin-pad-docked";
const KEEP_BUILTIN: &str = "/etc/steamling/keep-builtin-pad-docked";
const PROFILE: &str = "/etc/steamling/gamepad-profile.json";
const STOCK_PROFILE: &str = "/usr/share/inputplumber/profiles/default.yaml";
// Governor's "follow the letters" option: the same mapping with the face buttons swapped, for
// Steam's menus only. MENU_ACTIVE marks it as the one loaded, so a replay keeps it.
const MENU_PROFILE: &str = "/etc/steamling/gamepad-menu-profile.json";
const MENU_ACTIVE: &str = "/run/steamling/gamepad-menu";
// Paddles set to Confirm or Back on a Nintendo-lettered pad press the printed A and B while a
// non-Steam shortcut (ES-DE, an emulator) runs; Governor loads this profile then and marks it.
const SHORTCUT_PROFILE: &str = "/etc/steamling/gamepad-shortcut-profile.json";
const SHORTCUT_ACTIVE: &str = "/run/steamling/gamepad-shortcut";

/// Longer than an InputPlumber that is still starting takes (its waits below come to 13 s).
const LIMIT: Duration = Duration::from_secs(20);

const PAD_KINDS: [&str; 10] = [
    "deck",
    "deck-uhid",
    "xb360",
    "xbox-elite",
    "xbox-series",
    "ds5",
    "ds5-edge",
    "horipad-steam",
    "gamepad",
    "steam-deck",
];

fn is_pad_kind(kind: &str) -> bool {
    PAD_KINDS.contains(&kind)
}

fn say(msg: &str) {
    eprintln!("steamling-gamepad-target: {msg}");
}

fn exists(p: &str) -> bool {
    Path::new(p).exists()
}

fn readable(p: &str) -> bool {
    fs::File::open(p).is_ok()
}

/// The strings in a D-Bus value: an array of strings or object paths, or one of either.
fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::Str(s) => vec![s.to_string()],
        Value::ObjectPath(p) => vec![p.to_string()],
        Value::Array(a) => a.iter().flat_map(strings).collect(),
        Value::Value(inner) => strings(inner),
        _ => Vec::new(),
    }
}

struct Bus {
    conn: Connection,
}

/// The virtual devices of a composite.
struct Published {
    pad: bool,
    /// one of them doesn't say yet what it is
    unknown: bool,
    /// the kinds of all but the pad
    others: Vec<String>,
}

impl Bus {
    async fn proxy(&self, path: &str, iface: &str) -> Option<Proxy<'static>> {
        Proxy::new(&self.conn, SERVICE, path.to_string(), iface.to_string()).await.ok()
    }

    async fn property(&self, path: &str, iface: &str, name: &str) -> Vec<String> {
        let Some(p) = self.proxy(path, iface).await else { return Vec::new() };
        match p.get_property::<OwnedValue>(name).await {
            Ok(v) => strings(&v),
            Err(_) => Vec::new(),
        }
    }

    /// The composite devices, from InputPlumber's object tree.
    async fn composites(&self) -> Vec<String> {
        let Ok(p) = zbus::fdo::IntrospectableProxy::builder(&self.conn).destination(SERVICE).and_then(|b| b.path(ROOT))
        else {
            return Vec::new();
        };
        let Ok(p) = p.build().await else { return Vec::new() };
        let xml = p.introspect().await.unwrap_or_default();
        let mut out: Vec<String> = xml
            .split("<node name=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .filter(|n| {
                n.strip_prefix("CompositeDevice")
                    .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            })
            .map(|n| format!("{ROOT}/{n}"))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    async fn kind_of(&self, target: &str) -> String {
        self.property(target, TARGET_IFACE, "DeviceType").await.into_iter().next().unwrap_or_default()
    }

    async fn targets_of(&self, path: &str) -> Vec<String> {
        self.property(path, IFACE, "TargetDevices").await
    }

    /// What a composite publishes now.
    async fn published(&self, path: &str) -> Published {
        // Always with the keyboard, which every Steamling controller config has: a call that lands
        // before it's there would drop it, and the volume rocker with it.
        let mut now = Published { pad: false, unknown: false, others: vec!["keyboard".to_string()] };
        for t in self.targets_of(path).await {
            let k = self.kind_of(&t).await;
            if k.is_empty() {
                now.unknown = true;
            } else if is_pad_kind(&k) {
                now.pad = true;
            } else if !now.others.contains(&k) {
                now.others.push(k);
            }
        }
        now
    }

    /// The same, once its pad is there. InputPlumber makes a composite's devices side by side, after
    /// the composite itself, and lists each a moment before it can say what it is. So right after a
    /// start or a switch the pad can be missing while the keyboard is there already.
    async fn published_with_pad(&self, path: &str) -> Published {
        let mut now = self.published(path).await;
        for _ in 0..30 {
            if now.pad && !now.unknown {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            now = self.published(path).await;
        }
        now
    }

    async fn set_targets(&self, path: &str, kinds: &[String]) -> bool {
        let Some(p) = self.proxy(path, IFACE).await else { return false };
        p.call_method("SetTargetDevices", &(kinds,)).await.is_ok()
    }

    /// Governor's mappings are InputPlumber profiles, and InputPlumber starts every composite on
    /// its stock one, so they are loaded again here.
    async fn load_profile(&self, profile: &str) {
        for path in self.composites().await {
            let ok = match self.proxy(&path, IFACE).await {
                Some(p) => p.call_method("LoadProfilePath", &(profile,)).await.is_ok(),
                None => false,
            };
            if !ok {
                say(&format!("failed to load {profile} on {path}"));
            }
        }
    }

    /// Real gamepads that aren't InputPlumber's own sources: not virtual (Steam's and
    /// InputPlumber's uinput pads), not Valve's (the uhid Deck pad), not one of the built-in
    /// pad's source nodes.
    async fn external_pad(&self) -> bool {
        let mut sources: Vec<String> = Vec::new();
        for p in self.composites().await {
            for s in self.property(&p, IFACE, "SourceDevicePaths").await {
                sources.push(s.rsplit('/').next().unwrap_or("").to_string());
            }
        }
        sys::list("/sys/class/input").into_iter().filter(|n| n.starts_with("event")).any(|ev| {
            let node = Path::new("/sys/class/input").join(&ev);
            is_joystick(&node)
                && !fs::canonicalize(&node).is_ok_and(|p| p.starts_with("/sys/devices/virtual/input"))
                && sys::read_or(node.join("device/id/vendor"), "") != "28de"
                && !sources.contains(&ev)
        })
    }
}

/// What udev's input_id said about an event node: its database entry, keyed by the node's
/// device number, carries the properties `udevadm info` prints.
fn is_joystick(node: &Path) -> bool {
    let dev = sys::read_or(node.join("dev"), "");
    !dev.is_empty()
        && fs::read_to_string(format!("/run/udev/data/c{dev}"))
            .is_ok_and(|t| t.lines().any(|l| l == "E:ID_INPUT_JOYSTICK=1"))
}

/// Any display other than the built-in panel (DSI, or eDP on a few boards) lit up.
fn external_display(drm: &Path) -> bool {
    sys::list(drm)
        .into_iter()
        .filter(|n| n.starts_with("card") && n.contains('-'))
        .filter(|n| !n.contains("-DSI-") && !n.contains("-eDP-") && !n.contains("-Writeback-"))
        .any(|n| sys::read_or(drm.join(n).join("status"), "") == "connected")
}

// A TV can be connected with no controller, or with the built-in pad kept.
// A directory watch sees both edges without waking the emulator on a timer.
fn display_state(dir: &Path, connected: bool) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let flag = dir.join("external");
    if connected {
        if !flag.exists() {
            fs::write(flag, "connected\n")?;
        }
    } else if let Err(e) = fs::remove_file(flag) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e);
        }
    }
    Ok(())
}

/// Which profile this call should leave loaded, None for none to change. A replay keeps
/// whatever was loaded before. The session's own deck-uhid pad means Steam's menus (Steam
/// starting, or a game with its own pad pick ending), so the menu layout goes on if one is set,
/// and a shortcut's layout comes off; any other pad means a game or the desktop, which get the
/// buttons where they are. Governor puts a shortcut's layout on once the game has started.
fn want_profile(apply: bool, kind: &str) -> Option<&'static str> {
    if apply {
        if exists(MENU_ACTIVE) && readable(MENU_PROFILE) {
            Some(MENU_PROFILE)
        } else if exists(SHORTCUT_ACTIVE) && readable(SHORTCUT_PROFILE) {
            Some(SHORTCUT_PROFILE)
        } else {
            readable(PROFILE).then_some(PROFILE)
        }
    } else if kind == "deck-uhid" && readable(MENU_PROFILE) {
        let _ = fs::remove_file(SHORTCUT_ACTIVE);
        let _ = fs::write(MENU_ACTIVE, "");
        Some(MENU_PROFILE)
    } else if exists(MENU_ACTIVE) || (kind == "deck-uhid" && exists(SHORTCUT_ACTIVE)) {
        let _ = fs::remove_file(MENU_ACTIVE);
        let _ = fs::remove_file(SHORTCUT_ACTIVE);
        Some(if readable(PROFILE) { PROFILE } else { STOCK_PROFILE })
    } else {
        None
    }
}

fn remembered() -> String {
    fs::read_to_string(STATE).map(|s| s.trim_end_matches('\n').to_string()).unwrap_or_default()
}

async fn dock(bus: &Bus, external: bool) -> i32 {
    let want = !exists(KEEP_BUILTIN) && external && bus.external_pad().await;
    // An empty list: the last try found no pad to take away.
    let taken = fs::read_to_string(DOCKED).unwrap_or_default();
    if want && taken.trim().is_empty() {
        let _ = fs::create_dir_all("/run/steamling");
        let _ = fs::write(DOCKED, "");
        say("docked with a controller, handing player 1 to it");
        return apply(bus, true, remembered()).await;
    }
    if !want && exists(DOCKED) {
        say("built-in pad back");
        let kind = remembered();
        let kind = if kind.is_empty() { "deck-uhid".to_string() } else { kind };
        for path in taken.split_whitespace() {
            let mut kinds = vec![kind.clone()];
            kinds.extend(bus.published(path).await.others);
            if !bus.set_targets(path, &kinds).await {
                say(&format!("failed to give {path} its pad back"));
            }
        }
        let _ = fs::remove_file(DOCKED);
    }
    0
}

async fn apply(bus: &Bus, replay: bool, kind: String) -> i32 {
    let load = want_profile(replay, &kind);
    if kind.is_empty() && load.is_none() && !exists(DOCKED) {
        return 0;
    }
    // Composites appear a moment after the bus name does (udev enumeration), so ordering behind
    // inputplumber.service is not enough to find one.
    let mut composites = bus.composites().await;
    for _ in 0..100 {
        if !composites.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        composites = bus.composites().await;
    }
    if composites.is_empty() {
        return 0;
    }
    if let Some(profile) = load {
        bus.load_profile(profile).await;
    }
    if kind.is_empty() && !exists(DOCKED) {
        return 0;
    }
    for path in bus.composites().await {
        // Its pad is away for a controller on the dock, unless InputPlumber has started anew.
        let listed = fs::read_to_string(DOCKED).unwrap_or_default();
        let away = !replay && listed.lines().any(|l| l == path);
        let now = if away { bus.published(&path).await } else { bus.published_with_pad(&path).await };
        if !now.pad {
            continue;
        }
        // Docked with a controller: leave the pad out, and remember where it came from.
        if exists(DOCKED) {
            if !listed.lines().any(|l| l == path) {
                let _ = fs::write(DOCKED, format!("{listed}{path}\n"));
            }
            if !bus.set_targets(&path, &now.others).await {
                say(&format!("failed to take the pad off {path}"));
            }
            continue;
        }
        let mut kinds = vec![kind.clone()];
        kinds.extend(now.others);
        if !bus.set_targets(&path, &kinds).await {
            say(&format!("failed to set {kind} on {path}"));
        }
    }
    0
}

pub fn run(args: &[&str]) -> i32 {
    let usage = || {
        eprintln!("usage: steamling-gamepad-target <kind>|--apply|--dock");
        2
    };
    let first = args.first().copied().unwrap_or("");
    if first.is_empty() || (first.starts_with('-') && first != "--apply" && first != "--dock") {
        return usage();
    }
    sys::give_up_after(LIMIT, "steamling-gamepad-target");
    let external = external_display(Path::new("/sys/class/drm"));
    if let Err(e) = display_state(Path::new("/run/steamling/display"), external) {
        say(&format!("can't record the display: {e}"));
    }
    zbus::block_on(async {
        // Without InputPlumber on the bus there is nothing to switch, as when busctl failed.
        let Ok(conn) = Connection::system().await else {
            if first != "--dock" && first != "--apply" {
                remember(first);
            }
            return 0;
        };
        let bus = Bus { conn };
        match first {
            "--dock" => dock(&bus, external).await,
            "--apply" => apply(&bus, true, remembered()).await,
            kind => {
                remember(kind);
                apply(&bus, false, kind.to_string()).await
            }
        }
    })
}

fn remember(kind: &str) {
    let _ = fs::create_dir_all("/run/steamling");
    let _ = fs::write(STATE, format!("{kind}\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tv_does_not_need_a_second_controller() {
        let root = std::env::temp_dir().join(format!("steamling-display-{}", std::process::id()));
        let state = root.join("display");
        let update = || display_state(&state, external_display(&root)).unwrap();
        let flag = state.join("external");
        for port in ["card0-DSI-1", "card0-eDP-1", "card0-Writeback-1", "card0-DP-1"] {
            let dir = root.join(port);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("status"), if port == "card0-DP-1" { "disconnected\n" } else { "connected\n" }).unwrap();
        }
        update();
        assert!(!flag.exists());
        let dp = root.join("card0-DP-1/status");
        fs::write(&dp, "connected\n").unwrap();
        update();
        update();
        assert!(flag.exists());
        fs::write(dp, "disconnected\n").unwrap();
        update();
        assert!(!flag.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pad_kinds() {
        assert!(is_pad_kind("deck-uhid") && is_pad_kind("xb360") && is_pad_kind("ds5-edge"));
        assert!(!is_pad_kind("keyboard") && !is_pad_kind("mouse") && !is_pad_kind("touchpad"));
    }

    #[test]
    fn values_to_strings() {
        let v = Value::from(vec!["/org/a", "/org/b"]);
        assert_eq!(strings(&v), vec!["/org/a", "/org/b"]);
        let p = Value::from(zbus::zvariant::ObjectPath::try_from("/org/c").unwrap());
        assert_eq!(strings(&p), vec!["/org/c"]);
        assert!(strings(&Value::from(3u32)).is_empty());
    }

    const COMPOSITE: &str = "/org/shadowblip/InputPlumber/CompositeDevice0";
    const KEYBOARD: &str = "/org/shadowblip/InputPlumber/devices/target/keyboard0";
    const PAD: &str = "/org/shadowblip/InputPlumber/devices/target/gamepad0";

    /// An InputPlumber that lists the keyboard at once, the pad a while later, and has the pad say
    /// what it is a while after that.
    struct Composite(std::time::Instant);

    #[zbus::interface(name = "org.shadowblip.Input.CompositeDevice")]
    impl Composite {
        #[zbus(property)]
        fn target_devices(&self) -> Vec<String> {
            let pad = self.0.elapsed() > Duration::from_millis(150);
            [KEYBOARD, PAD].into_iter().take(1 + usize::from(pad)).map(String::from).collect()
        }
    }

    struct Target(&'static str);

    #[zbus::interface(name = "org.shadowblip.Input.Target")]
    impl Target {
        #[zbus(property)]
        fn device_type(&self) -> String {
            self.0.into()
        }
    }

    #[test]
    fn a_pad_that_comes_after_the_keyboard_is_waited_for() {
        use zbus::connection::Builder;
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let start = std::time::Instant::now();
        let plumber = std::thread::spawn(move || {
            zbus::block_on(async {
                let conn = Builder::async_io_unix_stream(theirs)
                    .server(zbus::Guid::generate())
                    .unwrap()
                    .p2p()
                    .serve_at(COMPOSITE, Composite(start))
                    .unwrap()
                    .serve_at(KEYBOARD, Target("keyboard"))
                    .unwrap()
                    .build()
                    .await
                    .unwrap();
                std::thread::sleep(Duration::from_millis(400));
                conn.object_server().at(PAD, Target("deck-uhid")).await.unwrap();
                conn
            })
        });
        zbus::block_on(async {
            let bus = Bus { conn: Builder::async_io_unix_stream(ours).p2p().build().await.unwrap() };
            let early = bus.published(COMPOSITE).await;
            assert!(!early.pad);
            let now = bus.published_with_pad(COMPOSITE).await;
            assert!(now.pad && !now.unknown);
            assert_eq!(now.others, ["keyboard"]);
            assert!(start.elapsed() < Duration::from_secs(2));
        });
        drop(plumber.join());
    }
}
