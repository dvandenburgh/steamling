// steamling-plymouth-handoff: hands the screen from the boot splash to the session, as root, from
//   steamling-plymouth-handoff.service.
// steamling-plymouth-handoff --screen: returns once the boot splash has let go of the screen. For the
//   session's launchers, right before their compositor, which can't have the screen until then.
//
// The splash plays on while the session gets ready: asked to let go, it finishes its loop (2 s at
// most) and comes to rest on the still picture, which stays up until the compositor draws. Letting go
// takes a unit of its own: what ExecStartPre= leaves running is killed, and waiting there would hold
// the session up.
use crate::sys::{list_paths, monotonic};
use crate::wait::{until, Process};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const TAG: &str = "steamling-plymouth-handoff";
/// A splash that never answers can't keep the session from starting.
const PATIENCE: Duration = Duration::from_secs(5);
/// Where the DRM state can't be read, this is all there is to go by, and the compositor has long had
/// the screen by then.
const DRAWN_BY: Duration = Duration::from_secs(90);
const LOOK_EVERY: Duration = Duration::from_millis(200);

struct Splash<'a> {
    /// The program that draws it, and the one that tells it what to do.
    daemon: &'a str,
    client: &'a str,
    /// Made when it has let go of the screen.
    free: &'a Path,
    /// The kernel's own account of who draws what (debugfs).
    dri: &'a str,
}

impl Splash<'_> {
    /// Whether the client did as told within the time it gets.
    fn tell(&self, args: &[&str]) -> bool {
        let Ok(mut client) = Command::new(self.client).args(args).spawn() else { return false };
        if !matches!(Process::open(client.id() as libc::pid_t), Ok(Some(p)) if p.ends_within(PATIENCE)) {
            let _ = client.kill();
        }
        client.wait().is_ok_and(|s| s.success())
    }

    /// Whether what's on the screen is somebody else's.
    fn replaced(&self) -> bool {
        let states =
            list_paths(self.dri, |_| true).into_iter().filter_map(|d| fs::read_to_string(d.join("state")).ok());
        let mut anything = false;
        for state in states {
            for by in state.lines().filter(|l| l.contains("allocated by")) {
                if by.contains(self.daemon) {
                    return false;
                }
                anything = true;
            }
        }
        anything
    }

    fn wait_for_the_screen(&self, patience: Duration) -> bool {
        let Some(daemon) = Process::named(self.daemon) else { return true };
        until(&[self.free], false, Some(&daemon), Some(patience)).unwrap_or(false)
    }

    fn hand_over(&self, drawn_by: Duration) {
        let started = monotonic();
        let since = |what: &str| println!("{TAG}: {what} after {}ms", (monotonic() - started).as_millis());
        let daemon = Process::named(self.daemon);
        if daemon.is_some() && self.tell(&["deactivate"]) {
            since("the boot splash let go of the screen");
        }
        let _ = self.free.parent().map(fs::create_dir_all);
        if let Err(e) = fs::write(self.free, "") {
            eprintln!("{TAG}: {}: {e}", self.free.display());
        }
        // --retain-splash cannot hold the picture: the kernel restores the console framebuffer when
        // plymouthd exits. So plymouth only quits here, once the scanout has changed hands.
        let Some(daemon) = daemon else { return };
        while !self.replaced() && monotonic() - started < drawn_by {
            if daemon.ends_within(LOOK_EVERY) {
                return;
            }
        }
        self.tell(&["quit", "--retain-splash"]);
        since("plymouth quit");
    }
}

pub fn run(args: &[&str]) -> i32 {
    let free = Path::new("/run/steamling/screen-free");
    let splash = Splash { daemon: "plymouthd", client: "plymouth", free, dri: "/sys/kernel/debug/dri" };
    match args {
        ["--screen"] => {
            if !splash.wait_for_the_screen(PATIENCE) {
                eprintln!("{TAG}: the boot splash still has the screen, going on without it");
            }
        }
        [] => splash.hand_over(DRAWN_BY),
        _ => {
            eprintln!("usage: {TAG} [--screen]");
            return 2;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::{Child, Stdio};
    use std::thread;

    /// A splash of a name of its own, and a client that writes down what it's told.
    struct Boot {
        dir: PathBuf,
        daemon: String,
        running: Option<Child>,
    }

    impl Boot {
        fn new(name: &str) -> Boot {
            let dir = std::env::temp_dir().join(format!("steamling-handoff-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("dri/0")).unwrap();
            // a process goes by 15 letters of its script's name
            let daemon = format!("ply{name}{}", std::process::id());
            let script = |name: &str, text: &str| {
                fs::write(dir.join(name), text).unwrap();
                fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
            };
            script(&daemon, "#!/bin/sh\necho up\nread -r _\n");
            script("client", &format!("#!/bin/sh\necho \"$*\" >> {}/told\n", dir.display()));
            let mut boot = Boot { dir, daemon, running: None };
            boot.draws(&boot.daemon.clone());
            boot.start();
            boot
        }

        fn start(&mut self) {
            let mut run = Command::new(self.dir.join(&self.daemon));
            let mut child = run.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
            // it has its name once it speaks
            std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut [0; 3]).unwrap();
            self.running = Some(child);
        }

        fn stop(&mut self) {
            if let Some(mut child) = self.running.take() {
                drop(child.stdin.take());
                child.wait().unwrap();
            }
        }

        fn draws(&self, who: &str) {
            fs::write(self.dir.join("dri/0/state"), format!("plane[31]\n\tallocated by = {who}\n")).unwrap();
        }

        fn told(&self) -> Vec<String> {
            fs::read_to_string(self.dir.join("told")).unwrap_or_default().lines().map(String::from).collect()
        }

        fn with<T>(&self, f: impl FnOnce(Splash) -> T) -> T {
            let (client, dri) = (self.dir.join("client"), self.dir.join("dri"));
            f(Splash {
                daemon: &self.daemon,
                client: client.to_str().unwrap(),
                free: &self.dir.join("run/free"),
                dri: dri.to_str().unwrap(),
            })
        }
    }

    impl Drop for Boot {
        fn drop(&mut self) {
            self.stop();
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn it_quits_once_the_compositor_draws() {
        let boot = Boot::new("a");
        thread::scope(|s| {
            let over = s.spawn(|| boot.with(|splash| splash.hand_over(Duration::from_secs(20))));
            // the launcher gets the screen while the picture is still the splash's
            assert!(boot.with(|splash| splash.wait_for_the_screen(Duration::from_secs(20))));
            thread::sleep(Duration::from_millis(300));
            assert_eq!(boot.told(), ["deactivate"]);
            assert!(!over.is_finished());
            boot.draws("gamescope-wl");
        });
        assert_eq!(boot.told(), ["deactivate", "quit --retain-splash"]);
    }

    #[test]
    fn it_quits_in_the_end_when_nobody_can_say_who_draws() {
        let boot = Boot::new("b");
        fs::remove_file(boot.dir.join("dri/0/state")).unwrap();
        boot.with(|splash| splash.hand_over(Duration::from_millis(300)));
        assert_eq!(boot.told(), ["deactivate", "quit --retain-splash"]);
    }

    #[test]
    fn without_a_splash_the_screen_is_free() {
        let mut boot = Boot::new("c");
        // one that hasn't let go holds things up no longer than it may
        assert!(!boot.with(|splash| splash.wait_for_the_screen(Duration::from_millis(100))));
        // one that ends on its own needs no quitting
        thread::scope(|s| {
            let over = s.spawn(|| boot.with(|splash| splash.hand_over(Duration::from_secs(20))));
            thread::sleep(Duration::from_millis(300));
            // SAFETY: a signal to the test's own child.
            unsafe { libc::kill(boot.running.as_ref().unwrap().id() as i32, libc::SIGTERM) };
            over.join().unwrap();
        });
        assert_eq!(boot.told(), ["deactivate"]);
        boot.stop();
        fs::remove_dir_all(boot.dir.join("run")).unwrap();
        boot.with(|splash| {
            assert!(splash.wait_for_the_screen(Duration::ZERO));
            splash.hand_over(Duration::ZERO);
            assert!(splash.free.exists());
        });
        assert_eq!(boot.told(), ["deactivate"]);
    }
}
