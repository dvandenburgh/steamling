// The board's facts, as the shell scripts get them by sourcing device.conf and cores.sh. Those two
// stay the scripts' way in, and the tests here hold this to the same answers.
//
// device.conf is shell, but the one the build renders (scripts/render-bsp.sh) only picks a board
// file by devicetree model, and board files only set plain values. This reads that much itself,
// since it runs before every emulated game; a file with anything else in it goes to a real shell.
use crate::sys;
use std::collections::HashMap;
use std::fs;
use std::process::Command;

const FILES: [&str; 2] = ["/usr/lib/steamling/device.conf", "/etc/steamling/device.conf"];
const MODEL: &str = "/proc/device-tree/model";
const CPUS: &str = "/sys/devices/system/cpu";

pub struct Board {
    files: Vec<String>,
    model: String,
    cpus: String,
    values: HashMap<String, String>,
}

/// A plain assignment's value: bare, or in quotes with nothing in it for the shell to work out,
/// and at most a comment after it. None for anything else.
pub fn plain_value(text: &str) -> Option<String> {
    let (value, rest) = match text.chars().next() {
        Some(q @ ('"' | '\'')) => {
            let (value, rest) = text[1..].split_once(q)?;
            (value, rest)
        }
        _ => text.split_at(text.find(char::is_whitespace).unwrap_or(text.len())),
    };
    let special = |c| "$`\\\"'~*?[]{}()<>|&;#!".contains(c);
    // Right after the value, a # is still a part of it.
    let comment = rest.starts_with(char::is_whitespace) && rest.trim_start().starts_with('#');
    (!value.contains(special) && (comment || rest.trim().is_empty())).then(|| value.to_string())
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && !s.as_bytes()[0].is_ascii_digit() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Board {
    /// This handheld's.
    pub fn read() -> Board {
        Board::from(FILES.map(String::from).to_vec(), MODEL, CPUS)
    }

    fn from(files: Vec<String>, model: &str, cpus: &str) -> Board {
        let mut board = Board { files, model: model.into(), cpus: cpus.into(), values: HashMap::new() };
        let mut values = HashMap::new();
        let plain = board.files.iter().all(|f| match fs::read_to_string(f) {
            Ok(text) => board.source(&text, &mut values, 0).is_some(),
            Err(_) => true, // the scripts skip a file they can't read
        });
        board.values = if plain { values } else { board.ask_shell() };
        board
    }

    /// Does what sourcing `text` does, or returns None at the first line it can't be sure of.
    fn source(&self, text: &str, values: &mut HashMap<String, String>, depth: u8) -> Option<()> {
        // Inside the dispatcher's case: whether the arm being read is the board's, and whether one was.
        let (mut case, mut taken, mut done) = (false, true, false);
        let mut lines = text.lines().map(str::trim);
        while let Some(line) = lines.next() {
            let nothing = line.is_empty()
                || line.starts_with('#')
                || line.starts_with("_steamling_model=\"$(cat ")
                || line == "unset _steamling_model";
            if nothing {
                continue;
            } else if line == "case \"${_steamling_model}\" in" && !case {
                (case, taken) = (true, false);
            } else if case && line == "esac" {
                (case, taken) = (false, true);
            } else if case && line == ";;" {
                (taken, done) = (false, done || taken);
            } else if case && line == "*)" {
                taken = !done;
            } else if let Some(arm) = line.strip_suffix(')').filter(|_| case) {
                let arm = plain_value(arm)?;
                let model = fs::read_to_string(&self.model).unwrap_or_default().replace('\0', "");
                taken = !done && arm == model.trim_end_matches('\n');
            } else if case && line == "[ -n \"${_steamling_model}\" ] && \\" {
                lines.next()?; // only a line for the journal
            } else if let Some(file) = line.strip_prefix(". ") {
                let file = plain_value(file.trim())?;
                if taken {
                    (depth < 8).then_some(())?;
                    self.source(&fs::read_to_string(file).ok()?, values, depth + 1)?;
                }
            } else {
                let (name, value) = line.split_once('=').filter(|(n, _)| is_name(n))?;
                let value = plain_value(value)?;
                if taken {
                    values.insert(name.into(), value);
                }
            }
        }
        (!case).then_some(())
    }

    fn ask_shell(&self) -> HashMap<String, String> {
        const SOURCE: &str =
            r#"for f; do [ -r "$f" ] && . "$f"; done >/dev/null; set | sed -n '/^STEAMLING_[A-Z0-9_]*=/s/=.*//p'"#;
        let sh = |script: &str| -> Option<String> {
            let mut sh = Command::new("/bin/sh");
            // Nothing from our own environment, or a STEAMLING_ variable in it would pass for a setting.
            sh.args(["-c", script, "sh"]).args(&self.files).env_clear().env("PATH", "/usr/bin:/bin");
            let out = sh.output().ok()?;
            String::from_utf8(out.stdout).ok()
        };
        let names = sh(SOURCE).unwrap_or_default();
        let print = names.lines().map(|n| format!("printf '%s\\n' \"{n}=${n}\"; ")).collect::<String>();
        sh(&format!(r#"for f; do [ -r "$f" ] && . "$f"; done >/dev/null; {print}"#))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    /// A key's value; an empty one counts as missing, as `${KEY:-...}` has it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str).filter(|v| !v.is_empty())
    }

    /// STEAMLING_BIG_CORES, where "3-7" is 3 to 7. A list that doesn't parse counts as missing: the
    /// wrong cores are worse than none.
    pub fn listed_cores(&self) -> Option<Vec<usize>> {
        let spec: String = self.get("STEAMLING_BIG_CORES")?.replace([' ', '\t'], "");
        let number = |s: &str| s.parse::<usize>().ok().filter(|_| s.bytes().all(|b| b.is_ascii_digit()));
        let ranges: Option<Vec<_>> = spec
            .split(',')
            .map(|part| {
                let (from, to) = part.split_once('-').unwrap_or((part, part));
                Some(number(from)?..=number(to)?.min(1023))
            })
            .collect();
        Some(ranges?.into_iter().flatten().collect()).filter(|cores: &Vec<usize>| !cores.is_empty())
    }

    /// The cores games are pinned to: the listed ones, or without a list every core above the lowest
    /// capacity, or all of them when they're equal.
    pub fn big_cores(&self) -> Vec<usize> {
        match self.listed_cores() {
            Some(cores) => cores,
            None => {
                let all: Vec<(usize, i64)> = self
                    .cores()
                    .into_iter()
                    .map(|n| (n, sys::read_int(format!("{}/cpu{n}/cpu_capacity", self.cpus), 0)))
                    .collect();
                let least = all.iter().map(|(_, c)| *c).min().unwrap_or(0);
                let big: Vec<usize> = all.iter().filter(|(_, c)| *c > least).map(|(n, _)| *n).collect();
                if big.is_empty() {
                    all.into_iter().map(|(n, _)| n).collect()
                } else {
                    big
                }
            }
        }
    }

    /// The cores games are not pinned to, which take irq and helper work.
    pub fn small_cores(&self) -> Vec<usize> {
        let big = self.big_cores();
        self.cores().into_iter().filter(|n| !big.contains(n)).collect()
    }

    fn cores(&self) -> Vec<usize> {
        let mut cores: Vec<usize> =
            sys::list(&self.cpus).iter().filter_map(|n| n.strip_prefix("cpu")?.parse().ok()).collect();
        cores.sort_unstable();
        cores
    }
}

/// Keeps this process, and whatever it becomes, on these cores. Nothing changes for an empty list
/// or one the kernel refuses.
pub fn pin(cores: &[usize]) {
    if cores.is_empty() {
        return;
    }
    // SAFETY: a zeroed cpu_set_t is an empty one, and CPU_SET stays inside it.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for &n in cores.iter().filter(|&&n| n < libc::CPU_SETSIZE as usize) {
            libc::CPU_SET(n, &mut set);
        }
        libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    const TREE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("steamling-board-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn at(&self, rel: &str) -> String {
            self.0.join(rel).display().to_string()
        }
        fn write(&self, rel: &str, text: &str) -> String {
            fs::create_dir_all(self.0.join(rel).parent().unwrap()).unwrap();
            fs::write(self.0.join(rel), text).unwrap();
            self.at(rel)
        }
        fn board(&self, files: &[&str]) -> Board {
            Board::from(files.iter().map(|f| self.at(f)).collect(), &self.at("model"), &self.at("cpu"))
        }
        /// What cores.sh answers for these files and cores.
        fn cores_sh(&self, files: &[&str], call: &str) -> Vec<usize> {
            let sh = fs::read_to_string(format!("{TREE}/packages/shared/steamling-bsp-common/cores.sh")).unwrap();
            let conf = "/usr/lib/steamling/device.conf /etc/steamling/device.conf";
            assert!(sh.contains(conf) && sh.contains(CPUS));
            let sh = sh.replace(conf, &files.iter().map(|f| self.at(f)).collect::<Vec<_>>().join(" "));
            let lib = self.write("cores.sh", &sh.replace(CPUS, &self.at("cpu")));
            let out = Command::new("sh").args(["-c", &format!(". {lib}; {call}")]).output().unwrap();
            let mut cores: Vec<usize> =
                String::from_utf8(out.stdout).unwrap().trim().split(',').filter_map(|n| n.parse().ok()).collect();
            cores.sort_unstable();
            cores
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn plain_values_and_nothing_else() {
        for (text, want) in [
            ("3-7", Some("3-7")),
            ("\"3-7\"", Some("3-7")),
            ("'a b'  # why", Some("a b")),
            ("left        # gamescope --force-orientation", Some("left")),
            ("", Some("")),
            ("$(nproc)", None),
            ("\"${X}\"", None),
            ("`id`", None),
            ("~/x", None),
            ("a b", None), // runs b with a in its environment
            ("a;b", None),
            ("\"a\"b", None),
            ("\"a\"#b", None), // no comment, but a#b
        ] {
            assert_eq!(plain_value(text).as_deref(), want, "{text}");
        }
    }

    /// Every board file in the tree, through the dispatcher the build renders, against a shell.
    #[test]
    fn boards_read_as_a_shell_reads_them() {
        let devices = Path::new(TREE).join("devices");
        let mut seen = 0;
        for soc in sys::list(&devices) {
            let boards = devices.join(format!("{soc}/packages/steamling-bsp-{soc}/boards"));
            let Ok(models) = fs::read_to_string(boards.join("models")) else { continue };
            let d = Dir::new(&soc);
            let ok = Command::new(format!("{TREE}/scripts/render-bsp.sh"))
                .args([boards.to_str().unwrap(), &d.at("raw")])
                .envs([("BOOTLOADER", "qcom-abl"), ("SD_FAT_LABEL", "FAT"), ("ROOT_LABEL", "ROOT")])
                .status()
                .unwrap();
            assert!(ok.success());
            for dir in [boards.clone(), d.0.join("raw")] {
                for f in sys::list_paths(dir.to_str().unwrap(), |n| n.ends_with(".conf")) {
                    let text = fs::read_to_string(&f).unwrap();
                    let text = text.replace("/usr/lib/steamling/boards/", &d.at("")).replace(MODEL, &d.at("model"));
                    d.write(f.file_name().unwrap().to_str().unwrap(), &text);
                }
            }
            let mut names: Vec<String> = models
                .lines()
                .filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                .map(|l| l.split_once(char::is_whitespace).unwrap().1.trim().to_string())
                .collect();
            names.push("Some Unknown Board".into());
            for model in names {
                d.write("model", &format!("{model}\0"));
                let board = d.board(&["device.conf", "none.conf"]);
                let mut direct = HashMap::new();
                let text = fs::read_to_string(d.at("device.conf")).unwrap();
                assert!(board.source(&text, &mut direct, 0).is_some(), "{model}: went to the shell");
                assert_eq!(board.values, direct);
                assert_eq!(board.values, board.ask_shell(), "{model}");
                assert!(board.get("STEAMLING_BIG_CORES").is_some() && board.get("STEAMLING_NOPE").is_none());
                seen += 1;
            }
        }
        assert!(seen >= 3);
    }

    #[test]
    fn a_file_with_real_shell_in_it_goes_to_the_shell() {
        let d = Dir::new("shell");
        d.write("a", "STEAMLING_X=1\nSTEAMLING_Y=2\n");
        d.write("b", "if true; then STEAMLING_X=\"$((20 + 1)) \"; fi\n");
        let board = d.board(&["a", "b"]);
        assert_eq!((board.get("STEAMLING_X"), board.get("STEAMLING_Y")), (Some("21 "), Some("2")));
    }

    /// What the dispatcher never has in it today: two names for one arm, or half of one.
    #[test]
    fn an_arm_it_cannot_read_goes_to_the_shell() {
        let d = Dir::new("arms");
        d.write("model", "Pocket B\0");
        let case = |arm: &str| format!("case \"${{_steamling_model}}\" in\n{arm}\nX=1\n;;\n*)\nX=2\n;;\nesac\n");
        for (arm, plain) in [("\"Pocket B\")", true), ("\"Pocket A\"|\"Pocket B\")", false), ("\")", false)] {
            let mut values = HashMap::new();
            assert_eq!(d.board(&[]).source(&case(arm), &mut values, 0).is_some(), plain, "{arm}");
            assert!(!plain || values["X"] == "1");
        }
    }

    #[test]
    fn the_cores_games_get() {
        let d = Dir::new("games");
        for (spec, want) in [("3-7", Some("5:3,4,5,6,7 0xf8")), ("7,0", Some("2:7,0 0x81")), ("3-x", None), ("", None)]
        {
            d.write("device.conf", &format!("STEAMLING_BIG_CORES=\"{spec}\"\n"));
            assert_eq!(crate::steamprep::game_cores(&d.board(&["device.conf"])).as_deref(), want);
        }
    }

    #[test]
    fn cores_as_cores_sh_has_them() {
        let caps: [&[i64]; 4] = [
            &[325, 325, 325, 773, 773, 799, 799, 1024],
            &[1024, 1024, 1024, 1024],
            &[1024, 400, 900, 400],
            &[300, 300, 300, 300, 300, 300, 300, 300, 1024, 1024, 1024, 1024],
        ];
        let specs = ["3-7", "7,3-5", " 3 - 7 ", "0", "5-3", "3-x", "3,", "-3", "3-4-5", "", "03,4"];
        for (i, caps) in caps.iter().enumerate() {
            let d = Dir::new(&format!("cores{i}"));
            for (n, c) in caps.iter().enumerate() {
                d.write(&format!("cpu/cpu{n}/cpu_capacity"), &format!("{c}\n"));
            }
            d.write("cpu/cpufreq/x", "");
            for spec in specs {
                d.write("device.conf", &format!("STEAMLING_BIG_CORES=\"{spec}\"\n"));
                let board = d.board(&["device.conf"]);
                let mut big = board.big_cores();
                big.sort_unstable();
                assert_eq!(big, d.cores_sh(&["device.conf"], "steamling_big_cores guess"), "{spec:?} on {caps:?}");
                let mut listed = board.listed_cores().unwrap_or_default();
                listed.sort_unstable();
                assert_eq!(listed, d.cores_sh(&["device.conf"], "steamling_big_cores"), "{spec:?}");
                assert_eq!(
                    board.small_cores(),
                    d.cores_sh(&["device.conf"], "steamling_small_cores"),
                    "{spec:?} on {caps:?}"
                );
            }
        }
    }
}
