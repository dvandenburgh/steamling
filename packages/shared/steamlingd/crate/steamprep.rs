// What has to be in place before Steam starts:
//   steamling-steam-channel <Steam's folder>   the update channel; prints the one to start Steam with
//   steamling-proton-prep                      our Proton builds in Steam's list of compatibility tools
//   steamlingd game-cores                      the cores games run on (steamling-steam-env)
use crate::board::Board;
use crate::{py, sys};
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

// ---- the channel

/// Settles package/beta and answers with the channel to run with -clientbeta.
///
/// The ARM64 Big Picture client needs a steamdeck_ channel in package/beta. One picked in Steam's own
/// settings is always a steamdeck_ one and stays, installed or not: Steam downloads that client
/// itself, and putting the old one back undid a move from the beta to stable on every start. Anything
/// else in the file (nothing, a desktop channel, a stray value) leaves Steam on "installed version 0",
/// stuck on "Installing update", so it's replaced: by the beta if that's the only one installed (from
/// before the move to stable), and by stable otherwise, as steamling-steam-install has it.
///
/// Valve ships current ARM64 clients as linux_arm64_stable and linux_arm64_publicbeta, and no longer
/// as steamdeck_ ones. -clientbeta runs the matching one for this session and leaves package/beta
/// alone. Steam's updater reads the installed version from the manifest named after package/beta, so
/// once the linux_arm64 client is the newest install, its manifest is copied to that name; without it
/// Steam reinstalls the client on every start. From armada. The -clientbeta half can go once the
/// steamdeck_ channels get current clients again.
fn channel(steam: &Path) -> io::Result<&'static str> {
    let package = steam.join("package");
    let file = |channel: &str, end: &str| package.join(format!("steam_client_{channel}_linuxarm64.{end}"));
    let installed = |channel: &str| file(channel, "installed").exists();

    let beta = fs::read(package.join("beta")).unwrap_or_default();
    let mut beta = String::from_utf8_lossy(&beta).trim_end_matches('\n').to_string();
    if beta.strip_prefix("steamdeck_").is_none_or(str::is_empty) {
        let stable = installed("steamdeck_stable") || installed("linux_arm64_stable");
        let old_beta = !stable && (installed("steamdeck_publicbeta") || installed("linux_arm64_publicbeta"));
        beta = if old_beta { "steamdeck_publicbeta" } else { "steamdeck_stable" }.into();
        fs::create_dir_all(&package)?;
        fs::write(package.join("beta"), format!("{beta}\n"))?;
    }
    let channel = match beta.as_str() {
        "steamdeck_publicbeta" | "steamdeck_beta" => "linux_arm64_publicbeta",
        _ => "linux_arm64_stable",
    };

    // Only the newest install's manifest may have package/beta's name: after a move between stable and
    // the beta, the other one's copy would tell Steam a client is there that isn't.
    let mut newest: Option<(SystemTime, String)> = None;
    let mut names = sys::list(&package);
    names.sort_unstable();
    for name in names {
        let ours = name.strip_prefix("steam_client_").and_then(|n| n.strip_suffix("_linuxarm64.installed"));
        let when = fs::metadata(package.join(&name)).and_then(|m| m.modified());
        if let (Some(of), Ok(when)) = (ours, when) {
            if newest.as_ref().is_none_or(|(t, _)| when > *t) {
                newest = Some((when, of.into()));
            }
        }
    }
    let theirs = file(&beta, "manifest");
    match newest {
        Some((_, of)) if of == channel => {
            let ours = file(channel, "manifest");
            if fs::read(&ours).ok() != fs::read(&theirs).ok() {
                let _ = py::copy2(&ours.to_string_lossy(), &theirs.to_string_lossy());
            }
        }
        Some((_, of)) if of == beta => {}
        _ => drop(fs::remove_file(&theirs)),
    }
    Ok(channel)
}

pub fn print_channel(args: &[&str]) -> i32 {
    let [steam] = args else {
        eprintln!("usage: steamling-steam-channel <Steam's folder>");
        return 2;
    };
    match channel(Path::new(steam)) {
        Ok(channel) => {
            println!("{channel}");
            0
        }
        Err(e) => {
            eprintln!("steamling-steam-channel: {e}");
            1
        }
    }
}

// ---- the compatibility tools

/// Folders an older release registered its Protons with, twice what Steam lists by now.
const OLD_TOOLS: [&str; 2] = ["proton-11-arm64", "proton-experimental-arm64"];

struct Tools {
    steam: PathBuf,
    /// Where pacman puts the tools.
    shipped: PathBuf,
}

fn mentions(file: &Path, what: &str) -> bool {
    fs::read(file).is_ok_and(|t| t.windows(what.len()).any(|w| w == what.as_bytes()))
}

/// `done`, where it's fine if it already was: at login, game mode's start and the user unit can both be
/// here.
fn or_already(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::AlreadyExists) => Ok(()),
        other => other,
    }
}

impl Tools {
    fn list(&self) -> PathBuf {
        self.steam.join("compatibilitytools.d")
    }

    fn tidy(&self) -> io::Result<()> {
        // Only what we wrote: "steamling-steam" is in the files of every release that wrote any.
        for name in OLD_TOOLS {
            let dir = self.list().join(name);
            if dir.is_dir() && mentions(&dir.join("compatibilitytool.vdf"), "steamling-steam") {
                let link = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_symlink());
                or_already(if link { fs::remove_file(&dir) } else { fs::remove_dir_all(&dir) })?;
            }
        }
        // A link to a tool that was uninstalled is a broken entry in Steam's list.
        for name in sys::list(self.list()) {
            let link = self.list().join(name);
            if !link.exists() && fs::symlink_metadata(&link).is_ok_and(|m| m.is_symlink()) {
                or_already(fs::remove_file(&link))?;
            }
        }
        Ok(())
    }

    /// Every library a tool can be installed to: Steam's own folder and the ones it has listed.
    fn libraries(&self) -> Vec<PathBuf> {
        let listed = fs::read_to_string(self.steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        let path = |l: &str| {
            let value = l.trim().strip_prefix("\"path\"")?.trim_start().strip_prefix('"')?.strip_suffix('"')?;
            Some(PathBuf::from(value))
        };
        let mut all: Vec<PathBuf> = listed.lines().filter_map(path).collect();
        all.push(self.steam.clone());
        all.iter_mut().for_each(|p| p.push("steamapps/common"));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// An older release started its own program in place of the Steam runtime's entry point. This puts
    /// it back as Valve ships it. That program itself stays: Steam reads the manifest once a session,
    /// and may still start it until then.
    fn restore_runtime(&self, runtime: &Path) -> io::Result<()> {
        let (entry, real) = (runtime.join("_v2-entry-point"), runtime.join("_v2-entry-point.real"));
        let ours = |file: &Path| mentions(file, "steamling-proton-wrapper");
        if real.is_file() && !ours(&real) && ours(&entry) {
            or_already(fs::rename(&real, &entry))?;
        }
        let manifest = runtime.join("toolmanifest.vdf");
        if mentions(&manifest, "\"/steamling-proton ") {
            let text = fs::read_to_string(&manifest)?;
            fs::write(&manifest, text.replace("\"/steamling-proton ", "\"/_v2-entry-point "))?;
        }
        Ok(())
    }

    /// One link per tool, to a folder whose name stays the same, so an update needs nothing here.
    fn link(&self) -> io::Result<()> {
        fs::create_dir_all(self.list())?;
        for name in sys::list(&self.shipped) {
            let (tool, link) = (self.shipped.join(&name), self.list().join(&name));
            if tool.is_dir() && !link.exists() {
                or_already(symlink(&tool, &link))?;
            }
        }
        Ok(())
    }

    /// Does all of it, and says what didn't work.
    fn prepare(&self) -> bool {
        let runtimes = self.libraries().into_iter().flat_map(|common| {
            let names = sys::list(&common).into_iter().filter(|n| n.starts_with("SteamLinuxRuntime"));
            names.map(move |n| common.join(n)).collect::<Vec<_>>()
        });
        let mut done = vec![self.tidy()];
        done.extend(runtimes.filter(|r| r.is_dir()).map(|r| self.restore_runtime(&r)));
        done.push(self.link());
        done.iter().filter_map(|d| d.as_ref().err()).for_each(|e| eprintln!("steamling-proton-prep: {e}"));
        done.iter().all(Result::is_ok)
    }
}

pub fn proton_prep() -> i32 {
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty()).unwrap_or_else(|| py::passwd_home().into());
    let steam = Path::new(&home).join(".local/share/Steam");
    let ok = Tools { steam, shipped: "/usr/share/steam/compatibilitytools.d".into() }.prepare();
    i32::from(!ok)
}

// ---- the cores

/// "5:3,4,5,6,7 0xf8": how many and which, as Wine and Proton want them, and the mask Steam does.
/// Nothing for a board that doesn't say: pinning to the wrong cores is worse than not pinning.
pub fn game_cores(board: &Board) -> Option<String> {
    let cores = board.listed_cores()?;
    let mask = cores.iter().filter(|c| **c < 128).fold(0u128, |mask, core| mask | 1 << core);
    let names: Vec<String> = cores.iter().map(usize::to_string).collect();
    Some(format!("{}:{} {mask:#x}", names.len(), names.join(",")))
}

pub fn print_game_cores() -> i32 {
    if let Some(cores) = game_cores(&Board::read()) {
        println!("{cores}");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("steamling-prep-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn write(&self, rel: &str, text: &str) -> PathBuf {
            let p = self.0.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
        fn read(&self, rel: &str) -> Option<String> {
            fs::read_to_string(self.0.join(rel)).ok()
        }
        fn channel(&self) -> &'static str {
            channel(&self.0).unwrap()
        }
        fn beta(&self) -> String {
            self.read("package/beta").unwrap()
        }
        /// Installs a client, `at` seconds after the first.
        fn install(&self, channel: &str, version: &str, at: u64) {
            self.write(&format!("package/steam_client_{channel}_linuxarm64.manifest"), version);
            let installed = self.write(&format!("package/steam_client_{channel}_linuxarm64.installed"), "");
            let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + at);
            fs::File::open(installed).unwrap().set_modified(when).unwrap();
        }
        fn manifest(&self, channel: &str) -> Option<String> {
            self.read(&format!("package/steam_client_{channel}_linuxarm64.manifest"))
        }
        fn tools(&self) -> Tools {
            fs::create_dir_all(self.0.join("shipped")).unwrap();
            Tools { steam: self.0.join("Steam"), shipped: self.0.join("shipped") }
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_or_stray_channel_becomes_stable() {
        let d = Dir::new("fresh");
        assert_eq!((d.channel(), d.beta().as_str()), ("linux_arm64_stable", "steamdeck_stable\n"));
        assert_eq!(d.manifest("steamdeck_stable"), None);
        for stray in ["publicbeta\n", "", "steamdeck_\n"] {
            d.write("package/beta", stray);
            assert_eq!((d.channel(), d.beta().as_str()), ("linux_arm64_stable", "steamdeck_stable\n"), "{stray:?}");
        }
        // an install from before the move to stable
        d.write("package/beta", "");
        d.install("linux_arm64_publicbeta", "43", 0);
        assert_eq!((d.channel(), d.beta().as_str()), ("linux_arm64_publicbeta", "steamdeck_publicbeta\n"));
    }

    #[test]
    fn a_channel_picked_in_steam_stays() {
        let d = Dir::new("picked");
        d.write("package/beta", "steamdeck_publicbeta");
        d.install("linux_arm64_stable", "42", 0);
        assert_eq!((d.channel(), d.beta().as_str()), ("linux_arm64_publicbeta", "steamdeck_publicbeta"));
        // the newest install is the stable client, so nothing goes under the beta's name yet
        assert_eq!(d.manifest("steamdeck_publicbeta"), None);
        d.install("linux_arm64_publicbeta", "43", 1);
        d.channel();
        assert_eq!(d.manifest("steamdeck_publicbeta").as_deref(), Some("43"));
        d.write("package/beta", "steamdeck_main\n");
        assert_eq!((d.channel(), d.beta().as_str()), ("linux_arm64_stable", "steamdeck_main\n"));
    }

    #[test]
    fn only_the_newest_client_has_the_name_steam_reads() {
        let d = Dir::new("newest");
        d.write("package/beta", "steamdeck_stable\n");
        d.install("steamdeck_stable", "old", 0);
        assert_eq!((d.channel(), d.manifest("steamdeck_stable").as_deref()), ("linux_arm64_stable", Some("old")));
        d.install("linux_arm64_stable", "42", 1);
        d.channel();
        assert_eq!(d.manifest("steamdeck_stable").as_deref(), Some("42"));
        // now stable's copy would stand for a client that isn't the current one
        d.install("linux_arm64_publicbeta", "43", 2);
        d.channel();
        assert_eq!(d.manifest("steamdeck_stable"), None);
        d.install("linux_arm64_stable", "44", 3);
        d.channel();
        assert_eq!(d.manifest("steamdeck_stable").as_deref(), Some("44"));
    }

    #[test]
    fn a_full_disk_is_said_and_names_no_channel() {
        let d = Dir::new("full");
        d.write("package", "not a folder");
        assert!(channel(&d.0).is_err());
    }

    #[test]
    fn lists_the_shipped_tools_and_drops_old_ones() {
        let d = Dir::new("tools");
        let tools = d.tools();
        let list = tools.list();
        for name in ["proton-a", "proton-b", "proton-c"] {
            d.write(&format!("shipped/{name}/compatibilitytool.vdf"), "x");
        }
        d.write("shipped/a file", "x");
        assert!(tools.prepare() && tools.prepare());
        assert_eq!(fs::read_link(list.join("proton-a")).unwrap(), d.0.join("shipped/proton-a"));
        assert!(fs::symlink_metadata(list.join("a file")).is_err());

        // the user's own of the same name, one that was uninstalled, and two an old release wrote
        fs::remove_file(list.join("proton-b")).unwrap();
        d.write("Steam/compatibilitytools.d/proton-b/mine", "x");
        fs::rename(d.0.join("shipped/proton-c"), d.0.join("gone")).unwrap();
        d.write("Steam/compatibilitytools.d/proton-11-arm64/compatibilitytool.vdf", "by steamling-steam");
        d.write("Steam/compatibilitytools.d/proton-experimental-arm64/compatibilitytool.vdf", "somebody's");
        assert!(tools.prepare());
        assert!(list.join("proton-b/mine").is_file() && list.join("proton-experimental-arm64").is_dir());
        assert!(fs::symlink_metadata(list.join("proton-c")).is_err() && !list.join("proton-11-arm64").exists());
    }

    #[test]
    fn puts_valves_entry_point_back_in_every_library() {
        let d = Dir::new("runtime");
        let tools = d.tools();
        let card = d.0.join("card");
        let listed =
            format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", card.display());
        d.write("Steam/steamapps/libraryfolders.vdf", &listed);
        let ours = "#!/bin/sh\nexec steamling-proton-wrapper\n";
        for dir in ["Steam/steamapps/common/SteamLinuxRuntime_4", "card/steamapps/common/SteamLinuxRuntime_sniper"] {
            let entry = d.write(&format!("{dir}/_v2-entry-point"), ours);
            fs::set_permissions(entry, fs::Permissions::from_mode(0o644)).unwrap();
            d.write(&format!("{dir}/_v2-entry-point.real"), "valve's");
            d.write(&format!("{dir}/toolmanifest.vdf"), "\"commandline\" \"/steamling-proton --verb=%verb% --\"\n");
        }
        // Valve updated this one since, over our program
        let updated = "Steam/steamapps/common/SteamLinuxRuntime_soldier";
        d.write(&format!("{updated}/_v2-entry-point"), "newer");
        d.write(&format!("{updated}/_v2-entry-point.real"), "older");
        assert!(tools.prepare());
        for dir in ["Steam/steamapps/common/SteamLinuxRuntime_4", "card/steamapps/common/SteamLinuxRuntime_sniper"] {
            assert_eq!(d.read(&format!("{dir}/_v2-entry-point")).unwrap(), "valve's");
            assert!(d.read(&format!("{dir}/toolmanifest.vdf")).unwrap().contains("\"/_v2-entry-point --verb"));
        }
        assert_eq!(d.read(&format!("{updated}/_v2-entry-point")).unwrap(), "newer");
    }
}
