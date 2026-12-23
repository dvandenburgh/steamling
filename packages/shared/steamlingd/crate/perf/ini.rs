// The part of Python's configparser the profile files use, as steamling_perf.py set it up:
// strict (a section or a key given twice is an error), case-sensitive keys, no interpolation,
// '=' or ':' between key and value, whole-line '#' and ';' comments, indented continuation
// lines, and a [DEFAULT] section whose keys every other section inherits.

#[derive(Debug, Clone, Default)]
pub struct Ini {
    pub defaults: Vec<(String, String)>,
    pub sections: Vec<(String, Vec<(String, String)>)>,
}

impl Ini {
    pub fn section(&self, name: &str) -> Option<Vec<(String, String)>> {
        let (_, own) = self.sections.iter().find(|(n, _)| n == name)?;
        let mut out = self.defaults.clone();
        for (k, v) in own {
            match out.iter_mut().find(|(dk, _)| dk == k) {
                Some(slot) => slot.1 = v.clone(),
                None => out.push((k.clone(), v.clone())),
            }
        }
        Some(out)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.sections.iter().map(|(n, _)| n.as_str())
    }
}

pub fn parse(text: &str) -> Result<Ini, String> {
    let mut ini = Ini::default();
    // (section index or None for DEFAULT, key index) of the value a continuation line extends
    let mut cur: Option<Option<usize>> = None;
    let mut last: Option<(Option<usize>, usize, usize)> = None; // (section, key, its indent)
    for (lineno, raw) in text.lines().enumerate() {
        let lineno = lineno + 1;
        let stripped = raw.trim();
        if stripped.starts_with('#') || stripped.starts_with(';') {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        if stripped.is_empty() {
            last = None;
            continue;
        }
        if let Some((sec, key, key_indent)) = last {
            if indent > key_indent {
                let v = match sec {
                    None => &mut ini.defaults[key].1,
                    Some(s) => &mut ini.sections[s].1[key].1,
                };
                v.push('\n');
                v.push_str(stripped);
                continue;
            }
        }
        if stripped.starts_with('[') && stripped.ends_with(']') && stripped.len() > 2 {
            let name = &stripped[1..stripped.len() - 1];
            if name == "DEFAULT" {
                cur = Some(None);
            } else {
                if ini.sections.iter().any(|(n, _)| n == name) {
                    return Err(format!(
                        "While reading from '<string>' [line {lineno:2}]: section '{name}' already exists"
                    ));
                }
                ini.sections.push((name.to_string(), Vec::new()));
                cur = Some(Some(ini.sections.len() - 1));
            }
            last = None;
            continue;
        }
        let Some(sec) = cur else {
            return Err(format!("File contains no section headers.\nfile: '<string>', line: {lineno}\n'{raw}'"));
        };
        let Some(pos) = stripped.find(['=', ':']) else {
            return Err(format!("Source contains parsing errors: '<string>'\n\t[line {lineno:2}]: '{raw}'"));
        };
        let key = stripped[..pos].trim().to_string();
        let value = stripped[pos + 1..].trim().to_string();
        if key.is_empty() {
            return Err(format!("Source contains parsing errors: '<string>'\n\t[line {lineno:2}]: '{raw}'"));
        }
        let entries = match sec {
            None => &mut ini.defaults,
            Some(s) => &mut ini.sections[s].1,
        };
        if entries.iter().any(|(k, _)| *k == key) {
            let sname = sec.map(|s| ini.sections[s].0.clone()).unwrap_or_else(|| "DEFAULT".into());
            return Err(format!(
                "While reading from '<string>' [line {lineno:2}]: option '{key}' in section '{sname}' already exists"
            ));
        }
        let entries = match sec {
            None => &mut ini.defaults,
            Some(s) => &mut ini.sections[s].1,
        };
        entries.push((key, value));
        last = Some((sec, entries.len() - 1, indent));
    }
    Ok(ini)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let i = parse("# c\n[a]\nk = v\nK: w\n  more\n\n[b]\nx=1\n").unwrap();
        assert_eq!(i.section("a").unwrap(), vec![("k".into(), "v".into()), ("K".into(), "w\nmore".into())]);
        assert_eq!(i.names().collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn strict() {
        assert!(parse("[a]\n[a]\n").is_err());
        assert!(parse("[a]\nk=1\nk=2\n").is_err());
        assert!(parse("k=1\n").is_err());
        assert!(parse("[a]\nnovalue\n").is_err());
        assert!(parse("[profile\nunderclock small\n").is_err());
    }

    #[test]
    fn defaults_inherit() {
        let i = parse("[DEFAULT]\nd=1\n[a]\nk=2\n").unwrap();
        assert_eq!(i.section("a").unwrap(), vec![("d".into(), "1".into()), ("k".into(), "2".into())]);
        assert_eq!(i.names().count(), 1);
    }
}
