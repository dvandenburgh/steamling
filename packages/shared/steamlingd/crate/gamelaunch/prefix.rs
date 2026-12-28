// steamling-game-launch, the Windows-prefix repairs: links left pointing into another Proton's
// Wine, amd64 CRT DLLs that kill arm64 Wine, and empty library files a power cut left behind.
use super::*;

// CRT DLLs wine's NATIVE arm64 service processes import; an amd64 redist copy of these in the
// prefix kills wineboot/services.exe with c000007b before any game code runs.
const CRT_HEAL_DLLS: [&str; 1] = ["ucrtbase.dll"];

const PE_AMD64: u32 = 0x8664;

fn pe_machine(path: &str) -> Option<u32> {
    let mut head = Vec::new();
    fs::File::open(path).ok()?.take(4096).read_to_end(&mut head).ok()?;
    let le = |a: usize, b: usize| -> u64 {
        head.get(a.min(head.len())..b.min(head.len())).unwrap_or(&[]).iter().rev().fold(0, |n, &x| (n << 8) | x as u64)
    };
    let off = le(0x3c, 0x40) as usize;
    Some(le(off.saturating_add(4), off.saturating_add(6)) as u32)
}

/// Proton links a prefix's Wine builtins to absolute paths in its own lib/wine (or lib64/wine):
/// `^/.*/lib(64)?/wine/`.
fn builtin_link(target: &str) -> bool {
    target.starts_with('/')
        && ["/lib/wine/", "/lib64/wine/"]
            .iter()
            .any(|pat| target.match_indices(pat).any(|(i, _)| i >= 1 && !target[1..i].contains('\n')))
}

impl Launch {
    pub(super) fn mend_foreign_builtin_links(&mut self, tool: Option<&str>) -> Result<(), String> {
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

    pub(super) fn heal_arm_prefix(&mut self, tool: Option<&str>) -> Result<(), String> {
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
    pub(super) fn drop_empty_libraries(&mut self, tool: Option<&str>) -> Result<(), String> {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamelaunch::testkit::*;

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
}
