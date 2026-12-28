// steamling-sleep - what happens around the handheld's sleep. systemd runs it with pre or post, and
// the kind of sleep, before the kernel goes down and once it's back. In this order, both ways:
//   inputplumber   stopped while its pad hangs on the virtual USB bus, which refuses to sleep
//   usb-role       USB let go of, so that waking doesn't sit through its renegotiation
//   sdam           a byte in the power chip that says how far a sleep got, for after a crash
//   drain-log      how long it slept, what that cost and what woke it, in the kernel log
// and then any program in /usr/lib/steamling/sleep.d/pre or post, by name, for hooks of your own.
//
// Each runs apart from the others with a time limit, so one that hangs or fails can't keep the
// handheld from going to sleep or coming back.
use crate::board::Board;
use crate::sys::{self, read_or};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{FileExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const HOOKS: &str = "/usr/lib/steamling/sleep.d";
/// systemd gives up on all of it after 90 s.
const HOOK_LIMIT: Duration = Duration::from_secs(30);

type Step = (&'static str, u64, fn(&Host) -> Result<(), String>);
const PRE: [Step; 4] = [
    ("inputplumber", 15, stop_inputplumber),
    ("usb-role", 5, let_usb_go),
    ("sdam", 2, going_down),
    ("drain-log", 2, note_charge),
];
const POST: [Step; 4] = [
    ("inputplumber", 15, start_inputplumber),
    ("usb-role", 5, take_usb_back),
    ("sdam", 2, came_back),
    ("drain-log", 2, log_drain),
];

/// Where things are; tests point it at a folder.
struct Host {
    root: PathBuf,
    systemctl: PathBuf,
}

impl Host {
    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches('/'))
    }

    /// The kernel log, which is where the rest of a sleep is told.
    fn say(&self, msg: &str) {
        let _ =
            OpenOptions::new().append(true).open(self.at("/dev/kmsg")).and_then(|mut f| f.write_all(msg.as_bytes()));
    }

    fn systemctl(&self, args: &[&str]) -> bool {
        Command::new(&self.systemctl).args(args).status().is_ok_and(|s| s.success())
    }
}

/// `write`, with the path in what it says went wrong.
fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

// --- inputplumber ---

const RESUME_FLAG: &str = "/run/steamling-inputplumber-resume";

/// Whether something is plugged into the virtual USB bus: a port whose socket (sixth column) isn't 0.
fn vhci_attached(host: &Host) -> bool {
    read_or(host.at("/sys/devices/platform/vhci_hcd.0/status"), "").lines().any(|l| {
        let socket = l.split_whitespace().nth(5).unwrap_or("");
        !socket.is_empty() && socket != "000000" && socket.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The kernel won't sleep (EBUSY) while a virtual USB device is attached, and InputPlumber's `deck`
/// pad is one. Only then: its other pads are fine, and stopping it takes the pad away from ES-DE and
/// friends, which only look for one again when they get the focus back.
fn stop_inputplumber(host: &Host) -> Result<(), String> {
    if vhci_attached(host) && host.systemctl(&["is-active", "--quiet", "inputplumber"]) {
        write(&host.at(RESUME_FLAG), "")?;
        host.systemctl(&["stop", "inputplumber"]);
    }
    // systemctl is back before the kernel has let the port go, and going to sleep now would still fail.
    for _ in 0..30 {
        if !vhci_attached(host) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn start_inputplumber(host: &Host) -> Result<(), String> {
    let flag = host.at(RESUME_FLAG);
    if flag.exists() {
        let _ = fs::remove_file(&flag);
        if !host.systemctl(&["start", "inputplumber"]) {
            return Err("InputPlumber didn't start again".into());
        }
    }
    Ok(())
}

// --- usb-role ---

/// The USB ports' role switches: each one's `role` file, and where its role is kept meanwhile.
fn role_switches(host: &Host) -> Vec<(PathBuf, PathBuf)> {
    let class = host.at("/sys/class/usb_role");
    sys::list(&class)
        .into_iter()
        .filter(|n| n.ends_with("-role-switch"))
        .map(|n| (class.join(&n).join("role"), host.at(&format!("/run/steamling/usb-role.{n}"))))
        .filter(|(role, _)| role.is_file())
        .collect()
}

/// Left alone, the USB controller and the Type-C port work out who is who again on waking, and hold
/// the controller's and the storage's resume up for about 10 s each. The Type-C side puts the value
/// back within 300 ms or so, but making it look again is what helps: so write, check, write once more.
fn let_usb_go(host: &Host) -> Result<(), String> {
    for (role, kept) in role_switches(host) {
        let _ = fs::create_dir_all(host.at("/run/steamling"));
        write(&kept, &(read_or(&role, "") + "\n"))?;
        let _ = fs::write(&role, "none\n");
        std::thread::sleep(Duration::from_millis(300));
        if read_or(&role, "") != "none" {
            host.say("steamling-sleep: usb role reverted by typec stack; re-asserting\n");
            let _ = fs::write(&role, "none\n");
            std::thread::sleep(Duration::from_millis(200));
            let now = read_or(&role, "");
            if now != "none" {
                host.say(&format!("steamling-sleep: usb role re-assert lost; suspending with role={now}\n"));
            }
        }
    }
    Ok(())
}

fn take_usb_back(host: &Host) -> Result<(), String> {
    let mut failed = Ok(());
    for (role, kept) in role_switches(host) {
        if let Ok(was) = sys::read(&kept) {
            failed = write(&role, &(was + "\n")).and(failed);
            let _ = fs::remove_file(&kept);
        }
    }
    failed
}

// --- sdam ---

/// One byte in the power chip's memory, which outlives a restart: 0x01 going down and 0xFF back up,
/// so finding 0x01 after a crash means the kernel never came back. Byte 0x50 is inside spmi_sdam0's
/// scratch space (0x50-0x7f); byte 0 never takes a write. Only on a family that names the memory:
/// elsewhere the same name can be a region something else keeps its own bytes in.
fn breadcrumb(host: &Host, byte: u8) -> Result<(), String> {
    match Board::read().get("STEAMLING_SUSPEND_SDAM") {
        Some(sdam) => leave(&host.at(&format!("/sys/bus/nvmem/devices/{sdam}/nvmem")), byte),
        None => Ok(()),
    }
}

fn leave(nvmem: &Path, byte: u8) -> Result<(), String> {
    let write = OpenOptions::new().write(true).open(nvmem).and_then(|f| f.write_all_at(&[byte], 0x50));
    write.map_err(|e| format!("{}: {e}", nvmem.display()))
}

fn going_down(host: &Host) -> Result<(), String> {
    breadcrumb(host, 0x01)
}

fn came_back(host: &Host) -> Result<(), String> {
    breadcrumb(host, 0xff)
}

// --- drain-log ---

const DRAIN: &str = "/run/steamling/drain-log";

/// When it went to sleep and with how much charge. The time of day, since the monotonic clock stops
/// in sleep. The charge is in uAh.
fn note_charge(host: &Host) -> Result<(), String> {
    let class = host.at("/sys/class/power_supply");
    let battery = sys::battery(&class).and_then(|b| Some(b.file_name()?.to_str()?.to_string()));
    let charge = battery.as_ref().map(|b| read_or(class.join(b).join("charge_counter"), "")).filter(|c| !c.is_empty());
    let _ = fs::create_dir_all(host.at("/run/steamling"));
    let (charge, battery) = (charge.unwrap_or("-".into()), battery.unwrap_or("-".into()));
    write(&host.at(DRAIN), &format!("{} {charge} {battery}\n", sys::unix_now() as i64))
}

fn drain_line(slept: i64, before: Option<i64>, after: Option<i64>, irq: &str, interrupts: &str) -> String {
    let used = match (before, after) {
        (Some(before), Some(after)) => {
            let uah = before - after;
            let ma = if slept > 0 { uah * 3600 / slept / 1000 } else { 0 };
            format!("{} mAh ({ma} mA avg)", uah / 1000)
        }
        _ => "battery charge unavailable".into(),
    };
    let number = format!("{irq}:");
    let mut lines = interrupts.lines().map(|l| l.split_whitespace());
    let name = lines.find_map(|mut l| if l.next() == Some(&number) { l.next_back() } else { None });
    let irq = if irq.is_empty() { "none" } else { irq };
    format!("004-drain-log: slept {slept}s, {used}, woke by irq {irq} {}\n", name.unwrap_or(""))
}

fn log_drain(host: &Host) -> Result<(), String> {
    let Ok(noted) = sys::read(host.at(DRAIN)) else { return Ok(()) };
    let _ = fs::remove_file(host.at(DRAIN));
    let mut fields = noted.splitn(3, ' ');
    let since: i64 = fields.next().and_then(|t| t.parse().ok()).ok_or("can't read when it went to sleep")?;
    let before = fields.next().and_then(|c| c.parse().ok());
    let battery = host.at("/sys/class/power_supply").join(fields.next().unwrap_or("-"));
    let after = sys::read(battery.join("charge_counter")).ok().and_then(|c| c.parse().ok());
    let irq = read_or(host.at("/sys/power/pm_wakeup_irq"), "");
    let interrupts = fs::read_to_string(host.at("/proc/interrupts")).unwrap_or_default();
    host.say(&drain_line(sys::unix_now() as i64 - since, before, after, &irq, &interrupts));
    Ok(())
}

// --- all of it ---

fn run_all(host: &Host, args: &[OsString]) -> i32 {
    let (steps, hooks) = match args.first().and_then(|a| a.to_str()) {
        Some("pre") => (PRE, "pre"),
        Some("post") => (POST, "post"),
        _ => return 0,
    };
    for (name, limit, step) in steps {
        let outcome = sys::apart(Duration::from_secs(limit), || {
            if let Err(why) = step(host) {
                host.say(&format!("steamling-sleep: {name}: {why}\n"));
            }
            true
        });
        if let Err(why) = outcome {
            host.say(&format!("steamling-sleep: {name} {why}\n"));
        }
    }
    let own = host.at(HOOKS).join(hooks);
    for name in sys::list(&own) {
        let hook = own.join(&name);
        if !fs::metadata(&hook).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) {
            continue;
        }
        let outcome = sys::apart(HOOK_LIMIT, || {
            let mut command = Command::new(&hook);
            command.args(args);
            if let Ok(log) = OpenOptions::new().append(true).open(host.at("/dev/kmsg")) {
                command.stderr(log);
            }
            let _ = command.exec();
            false
        });
        if let Err(why) = outcome {
            host.say(&format!("steamling-sleep: {name} {why}\n"));
        }
    }
    0
}

pub fn run(args: &[OsString]) -> i32 {
    run_all(&Host { root: "/".into(), systemctl: "/usr/bin/systemctl".into() }, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Host);

    impl Fake {
        fn new(name: &str) -> Fake {
            let root = std::env::temp_dir().join(format!("steamling-sleep-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("run")).unwrap();
            let f = Fake(Host { systemctl: root.join("systemctl"), root });
            f.write("/dev/kmsg", "");
            f.write("/systemctl", &format!("#!/bin/sh\necho \"$*\" >> {}\n", f.0.root.join("calls").display()));
            fs::set_permissions(&f.0.systemctl, fs::Permissions::from_mode(0o755)).unwrap();
            f
        }
        fn write(&self, path: &str, text: &str) {
            let p = self.0.at(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.0.at(path)).unwrap_or_default()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.root);
        }
    }

    const PORTS: &str = "hub port sta spd dev      sockfd local_busid\n";

    #[test]
    fn inputplumber_stops_only_for_a_pad_on_the_virtual_usb_bus() {
        let f = Fake::new("vhci");
        let status = "/sys/devices/platform/vhci_hcd.0/status";
        assert!(!vhci_attached(&f.0));
        f.write(status, &format!("{PORTS}hs  0000 004 000 00000000 000000 0-0\n"));
        stop_inputplumber(&f.0).unwrap();
        start_inputplumber(&f.0).unwrap();
        assert_eq!(f.read("/calls"), "");
        f.write(status, &format!("{PORTS}hs  0000 006 003 00010002 00001a 1-1\n"));
        assert!(vhci_attached(&f.0));
        stop_inputplumber(&f.0).unwrap();
        start_inputplumber(&f.0).unwrap();
        start_inputplumber(&f.0).unwrap();
        assert_eq!(f.read("/calls"), "is-active --quiet inputplumber\nstop inputplumber\nstart inputplumber\n");
    }

    #[test]
    fn usb_is_let_go_of_and_taken_back() {
        let f = Fake::new("usb");
        f.write("/sys/class/usb_role/a600000.usb-role-switch/role", "device\n");
        f.write("/sys/class/usb_role/something-else/role", "host\n");
        let_usb_go(&f.0).unwrap();
        assert_eq!(f.read("/sys/class/usb_role/a600000.usb-role-switch/role"), "none\n");
        assert_eq!(f.read("/sys/class/usb_role/something-else/role"), "host\n");
        take_usb_back(&f.0).unwrap();
        assert_eq!(f.read("/sys/class/usb_role/a600000.usb-role-switch/role"), "device\n");
        assert!(sys::list(f.0.at("/run/steamling")).is_empty());
        assert_eq!(f.read("/dev/kmsg"), "");
    }

    #[test]
    fn the_breadcrumb_is_one_byte() {
        let f = Fake::new("sdam");
        f.write("/nvmem", &"x".repeat(128));
        leave(&f.0.at("/nvmem"), 0x01).unwrap();
        let bytes = fs::read(f.0.at("/nvmem")).unwrap();
        assert_eq!((bytes.len(), bytes[0x50]), (128, 1));
        assert_eq!(bytes.iter().filter(|&&b| b == b'x').count(), 127);
        assert!(leave(&f.0.at("/none"), 1).is_err());
    }

    #[test]
    fn what_a_sleep_cost() {
        let interrupts = "           CPU0\n 41:  5  PDC  7 Edge  pwrkey\nIPI0:  3  Rescheduling interrupts\n";
        let line = |slept, before, after, irq| drain_line(slept, before, after, irq, interrupts);
        assert_eq!(
            line(7200, Some(3_100_000), Some(3_000_000), "41"),
            "004-drain-log: slept 7200s, 100 mAh (50 mA avg), woke by irq 41 pwrkey\n"
        );
        assert_eq!(
            line(0, Some(1), None, ""),
            "004-drain-log: slept 0s, battery charge unavailable, woke by irq none \n"
        );
        // a short one that used less than 1 mAh still used something
        assert!(line(120, Some(3_000_000), Some(2_999_200), "9").contains(" 0 mAh (24 mA avg)"));
        assert!(line(0, Some(2_000_000), Some(3_000_000), "9").contains("-1000 mAh (0 mA avg), woke by irq 9 \n"));
    }

    #[test]
    fn down_and_up_again() {
        let f = Fake::new("all");
        f.write("/sys/class/power_supply/bat/type", "Battery\n");
        f.write("/sys/class/power_supply/bat/charge_counter", "3000000\n");
        f.write("/usr/lib/steamling/sleep.d/pre/mine", "#!/bin/sh\necho \"mine $*\" >&2\nexit 3\n");
        let hook = f.0.at("/usr/lib/steamling/sleep.d/pre/mine");
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        f.write("/usr/lib/steamling/sleep.d/pre/off", "#!/bin/sh\necho no >&2\n");
        let args = |s: &str| [OsString::from(s), OsString::from("suspend")];
        assert_eq!(run_all(&f.0, &args("pre")), 0);
        assert_eq!(f.read("/dev/kmsg"), "mine pre suspend\nsteamling-sleep: mine failed\n");
        assert!(f.read(DRAIN).ends_with(" 3000000 bat\n"));
        f.write("/dev/kmsg", "");
        assert_eq!(run_all(&f.0, &args("post")), 0);
        let said = f.read("/dev/kmsg");
        assert!(said.starts_with("004-drain-log: slept ") && said.contains(" 0 mAh"), "{said}");
    }
}
