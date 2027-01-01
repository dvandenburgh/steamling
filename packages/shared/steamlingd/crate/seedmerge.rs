// steamling-seed-merge - applies one rendered config seed to a user file without losing the
// user's edits. Emulators rewrite their own files on exit (geometry, volumes, recents), so
// "unchanged" is decided per key against the seed we last applied (the baseline), never by
// hashing the file.
//
//   --class a SRC DST    a whole file (or a folder of them): seeded, updated while untouched,
//                        or offered as DST.steamlingnew once the user changed it
//   --class b --format ini|racfg|esxml|yml|xml|json [--mode add-only|merge] [--policy P] SRC DST
//                        key by key: missing keys added; in merge mode, keys still at the
//                        baseline's value updated; the user's own values kept
//   --baseline B         the rendered previous seed, used only when no per-user baseline exists
//   --dry-run            say what would change, change nothing
use crate::py::{json_dumps, oserr, relpath};
use crate::pyre::{fnmatch, is_space, Regex};
use crate::xml::{self, Element};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

struct Ctx {
    home: String,
    base_dir: String,
    dry: bool,
    escapes: bool, // keys come from a line document, so may hold escaped bytes
}

impl Ctx {
    fn short(&self, path: &str) -> String {
        if path.starts_with(&format!("{}/", self.home)) {
            relpath(path, &self.home)
        } else {
            path.to_string()
        }
    }

    fn log(&self, path: &str, msg: &str) {
        let line = format!("seed-merge: {}: {msg}\n", self.short(path));
        // the original bytes of a key that wasn't valid UTF-8, as Python prints them
        let line = if self.escapes { encode(&line) } else { line.into_bytes() };
        let _ = io::stdout().lock().write_all(&line);
    }

    fn baseline_for(&self, dst: &str) -> String {
        let rel = if dst.starts_with(&format!("{}/", self.home)) {
            relpath(dst, &self.home)
        } else {
            dst.trim_start_matches('/').to_string()
        };
        format!("{}/{rel}", self.base_dir)
    }

    fn write(&self, path: &str, data: &[u8], like: Option<&str>) -> io::Result<()> {
        if self.dry {
            return Ok(());
        }
        if let Some(dir) = Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| oserr(e, &dir.to_string_lossy(), None))?;
        }
        let tmp = format!("{path}.steamling-tmp");
        let mode = like.and_then(|l| fs::metadata(l).ok()).map(|m| m.permissions().mode() & 0o7777);
        let written = fs::write(&tmp, data)
            .and_then(|()| mode.map_or(Ok(()), |m| fs::set_permissions(&tmp, fs::Permissions::from_mode(m))))
            .map_err(|e| oserr(e, &tmp, None));
        written.and_then(|()| fs::rename(&tmp, path).map_err(|e| oserr(e, &tmp, Some(path)))).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
    }

    fn remove(&self, path: &str) -> io::Result<()> {
        if self.dry {
            return Ok(());
        }
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(oserr(e, path, None)),
            _ => Ok(()),
        }
    }
}

fn read(path: &str) -> Option<Vec<u8>> {
    fs::read(path).ok()
}

/// The user's file, or None if there is none. One that's there and can't be read (made by root, or on
/// a failing drive) is an error: the shipped settings would otherwise take its place.
fn read_user(path: &str) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(oserr(e, path, None)),
    }
}

// ---------------------------------------------------------------------------- class a

fn class_a_file(c: &Ctx, src: &str, dst: &str, fallback: Option<&str>) -> io::Result<bool> {
    let Some(new) = read(src) else { return Ok(false) };
    let (cur, base) = (read_user(dst)?, c.baseline_for(dst));
    let pn = format!("{dst}.steamlingnew");
    let mut old = read(&base);
    if old.is_none() {
        old = fallback.and_then(read);
    }
    match cur {
        None => {
            c.write(dst, &new, None)?;
            c.log(dst, "seeded");
        }
        Some(cur) if cur == new => {
            // still record it: a user who copied .steamlingnew over the file would otherwise
            // keep the older baseline and have every later default treated as their own edit
            c.remove(&pn)?;
            if read(&base).as_deref() != Some(&new[..]) {
                c.write(&base, &new, None)?;
            }
            return Ok(true);
        }
        Some(cur) if old.as_deref() == Some(&cur[..]) => {
            c.write(dst, &new, Some(dst))?;
            c.remove(&pn)?;
            c.log(dst, "updated to the new default");
        }
        Some(_) => {
            if read(&pn).as_deref() != Some(&new[..]) {
                c.write(&pn, &new, None)?;
            }
            c.log(dst, "user-modified, kept; new default offered as .steamlingnew");
        }
    }
    c.write(&base, &new, None)?;
    Ok(false)
}

fn class_a(c: &Ctx, src: &str, dst: &str, fallback: Option<&str>) -> io::Result<()> {
    if !Path::new(src).is_dir() {
        class_a_file(c, src, dst, fallback)?;
        return Ok(());
    }
    // a directory of pad profiles is hundreds of files: log the changes, count the rest
    let (mut current, mut failed) = (0, None);
    let mut dirs = vec![String::new()];
    while let Some(rel_dir) = dirs.pop() {
        let dir = if rel_dir.is_empty() { src.to_string() } else { format!("{src}/{rel_dir}") };
        let mut names = crate::sys::list(&dir);
        names.sort();
        let mut subdirs = Vec::new();
        for name in names {
            let rel = if rel_dir.is_empty() { name.clone() } else { format!("{rel_dir}/{name}") };
            let s = format!("{src}/{rel}");
            let meta = fs::symlink_metadata(&s);
            if meta.as_ref().is_ok_and(|m| m.is_dir()) {
                subdirs.push(rel);
                continue;
            }
            if !Path::new(&s).is_file() {
                continue;
            }
            let fb = fallback.map(|f| format!("{f}/{rel}"));
            // one file that fails doesn't keep the rest from getting there
            match class_a_file(c, &s, &format!("{dst}/{rel}"), fb.as_deref()) {
                Ok(same) => current += usize::from(same),
                Err(e) => failed = failed.or(Some(e)),
            }
        }
        subdirs.reverse();
        dirs.extend(subdirs);
    }
    if current > 0 {
        c.log(dst, &format!("{current} file(s) current"));
    }
    failed.map_or(Ok(()), Err)
}

// ---------------------------------------------------------------------------- values

/// A key's value: one string, or one per line or element for a key that has several.
#[derive(Debug, Clone, PartialEq)]
enum Val {
    One(String),
    Many(Vec<String>),
}

fn same(a: &Val, b: &Val) -> bool {
    let list = |v: &Val| match v {
        Val::One(s) => vec![s.clone()],
        Val::Many(l) => l.clone(),
    };
    match (a, b) {
        (Val::One(x), Val::One(y)) => trim(x) == trim(y),
        _ => {
            list(a).iter().map(|s| trim(s).to_string()).collect::<Vec<_>>()
                == list(b).iter().map(|s| trim(s).to_string()).collect::<Vec<_>>()
        }
    }
}

/// str.strip(): Python's whitespace.
fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

// ---------------------------------------------------------------------------- line documents

/// Undecodable bytes (always 0x80-0xff) stand in for themselves as U+10FF80-U+10FFFF.
const ESC: std::ops::RangeInclusive<u32> = 0x10_FF80..=0x10_FFFF;

fn escape(b: u8, out: &mut String) {
    out.push(char::from_u32(0x10_FF00 + b as u32).unwrap());
}

/// Bytes as text the way Python's surrogateescape reads them: undecodable bytes become private
/// characters that turn back into the same bytes on the way out, and are neither space nor word.
/// A real character from that private range is escaped byte by byte too, so it can't be
/// mistaken for one.
fn decode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len());
    let mut rest = data;
    while !rest.is_empty() {
        let (good, bad) = match std::str::from_utf8(rest) {
            Ok(s) => (s, 0),
            Err(e) => (
                std::str::from_utf8(&rest[..e.valid_up_to()]).unwrap(),
                e.error_len().unwrap_or(rest.len() - e.valid_up_to()),
            ),
        };
        for ch in good.chars() {
            if ESC.contains(&(ch as u32)) {
                ch.encode_utf8(&mut [0; 4]).bytes().for_each(|b| escape(b, &mut out));
            } else {
                out.push(ch);
            }
        }
        rest[good.len()..good.len() + bad].iter().for_each(|&b| escape(b, &mut out));
        rest = &rest[good.len() + bad..];
    }
    out
}

fn encode(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        if ESC.contains(&(ch as u32)) {
            out.push((ch as u32 - 0x10_FF00) as u8);
        } else {
            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    out
}

/// The five groups of KEY_RE, ^(\s*)([^=;#\[\s][^=]*?)(\s*=\s*)(.*?)(\s*)$, or of ES_RE,
/// ^(\s*<\w+\s+name=")([^"]*)("\s+value=")([^"]*)("\s*/>\s*)$, as byte ranges of the line.
type Groups = [(usize, usize); 5];

fn ws_end(s: &str, from: usize) -> usize {
    from + s[from..].len() - s[from..].trim_start_matches(is_space).len()
}

fn ws_start(s: &str, to: usize) -> usize {
    s[..to].trim_end_matches(is_space).len()
}

fn key_re(line: &str) -> Option<Groups> {
    let k0 = ws_end(line, 0);
    let first = line[k0..].chars().next()?;
    if "=;#[".contains(first) || is_space(first) {
        return None;
    }
    let eq = k0 + first.len_utf8() + line[k0 + first.len_utf8()..].find('=')?;
    let k1 = ws_start(line, eq).max(k0 + first.len_utf8());
    let v0 = ws_end(line, eq + 1);
    let v1 = ws_start(line, line.len()).max(v0);
    Some([(0, k0), (k0, k1), (k1, v0), (v0, v1), (v1, line.len())])
}

fn es_re(line: &str) -> Option<Groups> {
    let lt = ws_end(line, 0);
    let rest = line[lt..].strip_prefix('<')?;
    let word: usize = rest.chars().take_while(|&c| c.is_alphanumeric() || c == '_').map(char::len_utf8).sum();
    if word == 0 {
        return None;
    }
    let after_word = lt + 1 + word;
    let n0 = ws_end(line, after_word);
    if n0 == after_word || !line[n0..].starts_with("name=\"") {
        return None;
    }
    let name0 = n0 + 6;
    let name1 = name0 + line[name0..].find('"')?;
    let after_q = name1 + 1;
    let v = ws_end(line, after_q);
    if v == after_q || !line[v..].starts_with("value=\"") {
        return None;
    }
    let val0 = v + 7;
    let val1 = val0 + line[val0..].find('"')?;
    let tail = ws_end(line, val1 + 1);
    if !line[tail..].starts_with("/>") || ws_end(line, tail + 2) != line.len() {
        return None;
    }
    Some([(0, name0), (name0, name1), (name1, val0), (val0, val1), (val1, line.len())])
}

/// The same groups of a `key: value` line at the top level of a YAML file. What's nested under a key,
/// lists included, is indented or starts with a dash, and stays as it is.
fn yaml_re(line: &str) -> Option<Groups> {
    let first = line.chars().next()?;
    if is_space(first) || "-#%.[{".contains(first) {
        return None;
    }
    let colon = line.find(": ").or_else(|| line.trim_end_matches(is_space).strip_suffix(':').map(str::len))?;
    let v0 = ws_end(line, colon + 1);
    let v1 = ws_start(line, line.len()).max(v0);
    Some([(0, 0), (0, colon), (colon, v0), (v0, v1), (v1, line.len())])
}

#[derive(Clone, Copy, PartialEq)]
enum Syntax {
    Ini,
    EsXml,
    Yaml,
}

/// INI, TOML, retroarch.cfg, flat YAML and ES-DE's rootless es_settings.xml: one key per line, so
/// edits keep the user's comments, order and unknown lines byte for byte.
struct LineDoc {
    syntax: Syntax,
    lines: Vec<String>,
    keys: Vec<(String, Vec<usize>)>,
    section_of: Vec<(String, Option<String>)>,
    section_end: Vec<(Option<String>, usize)>,
}

impl LineDoc {
    fn new(data: &[u8], syntax: Syntax) -> LineDoc {
        let lines = decode(data).split('\n').map(str::to_string).collect();
        let mut d = LineDoc { syntax, lines, keys: Vec::new(), section_of: Vec::new(), section_end: Vec::new() };
        d.index();
        d
    }

    fn matched(&self, line: &str) -> Option<Groups> {
        match self.syntax {
            Syntax::Ini => key_re(line),
            Syntax::EsXml => es_re(line),
            Syntax::Yaml => yaml_re(line),
        }
    }

    fn index(&mut self) {
        let mut keys: Vec<(String, Vec<usize>)> = Vec::new();
        let mut section_of: Vec<(String, Option<String>)> = Vec::new();
        let mut section_end: Vec<(Option<String>, usize)> = Vec::new();
        let set_end = |ends: &mut Vec<(Option<String>, usize)>, sec: &Option<String>, i: usize| match ends
            .iter_mut()
            .find(|(s, _)| s == sec)
        {
            Some(e) => e.1 = i,
            None => ends.push((sec.clone(), i)),
        };
        // where each key is in the two lists: retroarch.cfg has more than 3000
        let mut place: HashMap<String, usize> = HashMap::new();
        let mut section: Option<String> = None;
        for (i, line) in self.lines.iter().enumerate() {
            let s = trim(line);
            if s.is_empty() || s.starts_with('#') || s.starts_with(';') {
                continue;
            }
            // the ends of a YAML document, which nothing goes after
            if self.syntax == Syntax::Yaml && (s == "---" || s == "...") {
                continue;
            }
            if self.syntax == Syntax::Ini && s.starts_with('[') && s.ends_with(']') {
                section = Some(s[1..s.len() - 1].to_string());
                set_end(&mut section_end, &section, i);
                continue;
            }
            set_end(&mut section_end, &section, i);
            if let Some(g) = self.matched(line) {
                let name = &line[g[1].0..g[1].1];
                let key = match &section {
                    Some(sec) if !sec.is_empty() => format!("{sec}/{name}"),
                    _ => name.to_string(),
                };
                if let Some(&at) = place.get(&key) {
                    keys[at].1.push(i);
                    section_of[at].1 = section.clone();
                } else {
                    place.insert(key.clone(), keys.len());
                    keys.push((key.clone(), vec![i]));
                    section_of.push((key, section.clone()));
                }
            }
        }
        (self.keys, self.section_of, self.section_end) = (keys, section_of, section_end);
    }

    fn idx(&self, key: &str) -> Option<&Vec<usize>> {
        self.keys.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn order(&self) -> Vec<String> {
        self.keys.iter().map(|(k, _)| k.clone()).collect()
    }

    fn value_of(&self, i: usize) -> String {
        let g = self.matched(&self.lines[i]).unwrap();
        self.lines[i][g[3].0..g[3].1].to_string()
    }

    fn get(&self, key: &str) -> Option<Val> {
        let idx = self.idx(key).filter(|v| !v.is_empty())?;
        let vals: Vec<String> = idx.iter().map(|&i| self.value_of(i)).collect();
        Some(if vals.len() > 1 { Val::Many(vals) } else { Val::One(vals.into_iter().next().unwrap()) })
    }

    fn with_value(&self, line: &str, value: &str) -> String {
        let g = self.matched(line).unwrap();
        format!(
            "{}{}{}{}{}",
            &line[g[0].0..g[0].1],
            &line[g[1].0..g[1].1],
            &line[g[2].0..g[2].1],
            value,
            &line[g[4].0..g[4].1]
        )
    }

    fn set(&mut self, key: &str, value: &Val) {
        let idx = self.idx(key).unwrap().clone();
        let vals = match value {
            Val::One(v) => vec![v.clone()],
            Val::Many(l) => l.clone(),
        };
        for (&i, v) in idx.iter().zip(&vals) {
            self.lines[i] = self.with_value(&self.lines[i], v);
        }
        if vals.len() > idx.len() {
            let last = *idx.last().unwrap();
            let extra: Vec<String> = vals[idx.len()..].iter().map(|v| self.with_value(&self.lines[last], v)).collect();
            self.lines.splice(last + 1..last + 1, extra);
        } else if idx.len() > vals.len() {
            for &i in idx[vals.len()..].iter().rev() {
                self.lines.remove(i);
            }
        }
        self.index();
    }

    fn add(&mut self, key: &str, seed: &LineDoc) {
        let new: Vec<String> = seed.idx(key).unwrap().iter().map(|&i| seed.lines[i].clone()).collect();
        let section = seed.section_of.iter().find(|(k, _)| k == key).and_then(|(_, s)| s.clone());
        let end = |sec: &Option<String>| self.section_end.iter().find(|(s, _)| s == sec).map(|(_, e)| *e);
        let at = if section.is_some() && end(&section).is_none() {
            while self.lines.last().is_some_and(|l| trim(l).is_empty()) {
                self.lines.pop();
            }
            self.lines.push(String::new());
            self.lines.push(format!("[{}]", section.as_deref().unwrap()));
            self.lines.len()
        } else {
            end(&section).map_or(0, |e| e + 1)
        };
        self.lines.splice(at..at, new);
        self.index();
    }

    fn serialize(&self) -> Vec<u8> {
        let mut text = self.lines.join("\n");
        if !text.ends_with('\n') {
            text.push('\n');
        }
        encode(&text)
    }
}

// ---------------------------------------------------------------------------- XML

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Leaf,
    Attr,
    List,
}

/// Cemu's settings.xml: keys are element paths (Graphic/VSync), attributes Input/DSUC@host, and a
/// parent whose children all share one leaf tag (GamePaths/Entry) is one list-valued key.
struct XmlDoc {
    root: Element,
    items: Vec<(String, Kind, Vec<usize>, String)>, // key, kind, element (child indices), attr or list tag
    broken: Option<String>,
}

fn at<'a>(root: &'a Element, path: &[usize]) -> &'a Element {
    path.iter().fold(root, |e, &i| &e.children[i])
}

fn at_mut<'a>(root: &'a mut Element, path: &[usize]) -> &'a mut Element {
    path.iter().fold(root, |e, &i| &mut e.children[i])
}

impl XmlDoc {
    fn new(data: &[u8]) -> Result<XmlDoc, String> {
        let text = std::str::from_utf8(data).map_err(|_| "not well-formed (invalid token)".to_string())?;
        let mut d = XmlDoc { root: xml::parse(text)?, items: Vec::new(), broken: None };
        d.index();
        Ok(d)
    }

    fn index(&mut self) {
        let mut items: Vec<(String, Kind, Vec<usize>, String)> = Vec::new();
        fn put(
            items: &mut Vec<(String, Kind, Vec<usize>, String)>,
            key: String,
            kind: Kind,
            el: &[usize],
            extra: &str,
        ) {
            if !items.iter().any(|(k, ..)| *k == key) {
                items.push((key, kind, el.to_vec(), extra.to_string()));
            }
        }
        fn walk(e: &Element, path: &str, at: &mut Vec<usize>, items: &mut Vec<(String, Kind, Vec<usize>, String)>) {
            for (a, _) in &e.attrs {
                put(items, format!("{path}@{a}"), Kind::Attr, at, a);
            }
            if e.children.is_empty() {
                if !path.is_empty() {
                    put(items, path.to_string(), Kind::Leaf, at, "");
                }
                return;
            }
            let tag = &e.children[0].tag;
            if e.children.iter().all(|k| k.tag == *tag && k.children.is_empty() && k.attrs.is_empty()) {
                put(items, path.to_string(), Kind::List, at, tag);
                return;
            }
            for (i, k) in e.children.iter().enumerate() {
                at.push(i);
                let p = if path.is_empty() { k.tag.clone() } else { format!("{path}/{}", k.tag) };
                walk(k, &p, at, items);
                at.pop();
            }
        }
        walk(&self.root, "", &mut Vec::new(), &mut items);
        self.items = items;
    }

    fn item(&self, key: &str) -> Option<&(String, Kind, Vec<usize>, String)> {
        self.items.iter().find(|(k, ..)| k == key)
    }

    fn order(&self) -> Vec<String> {
        self.items.iter().map(|(k, ..)| k.clone()).collect()
    }

    fn get(&self, key: &str) -> Option<Val> {
        let (_, kind, path, extra) = self.item(key)?;
        let e = at(&self.root, path);
        Some(match kind {
            Kind::Leaf => Val::One(trim(e.text.as_deref().unwrap_or("")).to_string()),
            Kind::Attr => Val::One(e.get(extra).unwrap_or("").to_string()),
            Kind::List => {
                Val::Many(e.children.iter().map(|k| trim(k.text.as_deref().unwrap_or("")).to_string()).collect())
            }
        })
    }

    fn set(&mut self, key: &str, value: &Val) {
        let (_, kind, path, extra) = self.item(key).unwrap().clone();
        let e = at_mut(&mut self.root, &path);
        match (kind, value) {
            (Kind::Leaf, Val::One(v)) => e.text = Some(v.clone()),
            (Kind::Attr, Val::One(v)) => e.set(&extra, v),
            (Kind::List, Val::Many(l)) => {
                e.children = l.iter().map(|v| Element { text: Some(v.clone()), ..Element::new(&extra) }).collect()
            }
            // the seed holds one value where the user's file has a list: the list goes and the
            // value becomes the element's text (the Python version made an entry per character)
            (Kind::List, Val::One(v)) => {
                e.children.clear();
                if !v.is_empty() {
                    e.text = Some(v.clone());
                }
            }
            // the seed made a list of what the user's file holds as one value: ElementTree
            // can't write that, so neither do we
            _ => self.broken = Some(format!("cannot serialize a list into {key}")),
        }
        self.index();
    }

    fn ensure(&mut self, path: &str) -> Vec<usize> {
        let mut at_path = Vec::new();
        if path.is_empty() {
            return at_path;
        }
        for tag in path.split('/') {
            let e = at_mut(&mut self.root, &at_path);
            let i = match e.children.iter().position(|c| c.tag == tag) {
                Some(i) => i,
                None => {
                    e.children.push(Element::new(tag));
                    e.children.len() - 1
                }
            };
            at_path.push(i);
        }
        at_path
    }

    fn add(&mut self, key: &str, seed: &XmlDoc) {
        let (_, kind, _, extra) = seed.item(key).unwrap().clone();
        let value = seed.get(key).unwrap();
        match (kind, value) {
            (Kind::Attr, Val::One(v)) => {
                let p = self.ensure(key.split('@').next().unwrap_or(""));
                at_mut(&mut self.root, &p).set(&extra, &v);
            }
            (Kind::Leaf, Val::One(v)) => {
                let p = self.ensure(key);
                at_mut(&mut self.root, &p).text = Some(v);
            }
            (_, v) => {
                let p = self.ensure(key);
                let parent = at_mut(&mut self.root, &p);
                let vals = match v {
                    Val::One(s) => vec![s],
                    Val::Many(l) => l,
                };
                for v in vals {
                    parent.children.push(Element { text: Some(v), ..Element::new(&extra) });
                }
            }
        }
        self.index();
    }

    fn serialize(&mut self) -> Result<Vec<u8>, String> {
        if let Some(e) = &self.broken {
            return Err(e.clone());
        }
        xml::indent(&mut self.root, "    ");
        Ok(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n", xml::tostring(&self.root)).into_bytes())
    }
}

// ---------------------------------------------------------------------------- JSON

/// Ryujinx's Config.json: keys are object paths (ui/start_fullscreen), arrays are one
/// list-valued key. Values compare as their JSON text so 1, true and "x" stay typed.
struct JsonDoc {
    root: Value,
    items: Vec<(String, Vec<String>)>, // key, the object path to it
}

impl JsonDoc {
    fn new(data: &[u8]) -> Result<JsonDoc, String> {
        let text = std::str::from_utf8(data).map_err(|e| e.to_string())?;
        let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if !root.is_object() {
            return Err("top level is not an object".into());
        }
        let mut d = JsonDoc { root, items: Vec::new() };
        d.index();
        Ok(d)
    }

    fn index(&mut self) {
        fn walk(o: &Map<String, Value>, path: &str, at: &mut Vec<String>, items: &mut Vec<(String, Vec<String>)>) {
            for (k, v) in o {
                let p = if path.is_empty() { k.clone() } else { format!("{path}/{k}") };
                at.push(k.clone());
                match v {
                    Value::Object(inner) if !inner.is_empty() => walk(inner, &p, at, items),
                    _ => items.push((p, at.clone())),
                }
                at.pop();
            }
        }
        let mut items = Vec::new();
        walk(self.root.as_object().unwrap(), "", &mut Vec::new(), &mut items);
        self.items = items;
    }

    fn order(&self) -> Vec<String> {
        self.items.iter().map(|(k, _)| k.clone()).collect()
    }

    fn value(&self, key: &str) -> Option<&Value> {
        let (_, path) = self.items.iter().find(|(k, _)| k == key)?;
        path.iter().try_fold(&self.root, |v, k| v.get(k))
    }

    fn get(&self, key: &str) -> Option<Val> {
        Some(match self.value(key)? {
            Value::Array(a) => Val::Many(a.iter().map(|x| json_dumps(x, None, true)).collect()),
            v => Val::One(json_dumps(v, None, true)),
        })
    }

    fn decode(value: &Val) -> Value {
        let parse = |s: &str| serde_json::from_str(s).unwrap_or(Value::Null);
        match value {
            Val::Many(l) => Value::Array(l.iter().map(|s| parse(s)).collect()),
            Val::One(s) => parse(s),
        }
    }

    fn set(&mut self, key: &str, value: &Val) {
        let path = self.items.iter().find(|(k, _)| k == key).unwrap().1.clone();
        let (last, parents) = path.split_last().unwrap();
        let obj = parents.iter().fold(&mut self.root, |v, k| &mut v[k]);
        obj[last] = Self::decode(value);
    }

    fn add(&mut self, key: &str, seed: &JsonDoc) {
        let parts: Vec<&str> = key.split('/').collect();
        let (last, parents) = parts.split_last().unwrap();
        let mut obj = &mut self.root;
        for p in parents {
            if !obj.get(*p).is_some_and(Value::is_object) {
                obj[*p] = Value::Object(Map::new());
            }
            obj = &mut obj[*p];
        }
        obj[*last] = Self::decode(&seed.get(key).unwrap());
        self.index();
    }

    fn serialize(&self) -> Vec<u8> {
        (json_dumps(&self.root, Some(2), false) + "\n").into_bytes()
    }
}

// ---------------------------------------------------------------------------- class b

enum Doc {
    Line(LineDoc),
    Xml(XmlDoc),
    Json(JsonDoc),
}

impl Doc {
    fn parse(fmt: &str, data: &[u8]) -> Result<Doc, String> {
        Ok(match fmt {
            "xml" => Doc::Xml(XmlDoc::new(data)?),
            "json" => Doc::Json(JsonDoc::new(data)?),
            "esxml" => Doc::Line(LineDoc::new(data, Syntax::EsXml)),
            "yml" => Doc::Line(LineDoc::new(data, Syntax::Yaml)),
            _ => Doc::Line(LineDoc::new(data, Syntax::Ini)),
        })
    }

    fn order(&self) -> Vec<String> {
        match self {
            Doc::Line(d) => d.order(),
            Doc::Xml(d) => d.order(),
            Doc::Json(d) => d.order(),
        }
    }

    fn get(&self, key: &str) -> Option<Val> {
        match self {
            Doc::Line(d) => d.get(key),
            Doc::Xml(d) => d.get(key),
            Doc::Json(d) => d.get(key),
        }
    }

    fn set(&mut self, key: &str, v: &Val) {
        match self {
            Doc::Line(d) => d.set(key, v),
            Doc::Xml(d) => d.set(key, v),
            Doc::Json(d) => d.set(key, v),
        }
    }

    fn add(&mut self, key: &str, seed: &Doc) {
        match (self, seed) {
            (Doc::Line(d), Doc::Line(s)) => d.add(key, s),
            (Doc::Xml(d), Doc::Xml(s)) => d.add(key, s),
            (Doc::Json(d), Doc::Json(s)) => d.add(key, s),
            _ => {}
        }
    }

    fn serialize(&mut self) -> Result<Vec<u8>, String> {
        match self {
            Doc::Line(d) => Ok(d.serialize()),
            Doc::Xml(d) => d.serialize(),
            Doc::Json(d) => Ok(d.serialize()),
        }
    }
}

/// never = keys we add if absent but never modify; was = the value(s) a key held before we
/// seeded it (the app's own default), so a device that still has it counts as untouched even
/// though no baseline recorded it. unset = keys the app leaves out of its file at its own default, so
/// one that's gone again after we put it there was set back to that.
#[derive(Default)]
struct Policy {
    never_glob: Vec<String>,
    never_re: Vec<Regex>,
    was: Vec<(String, Vec<String>)>,
    qt_defaults: Vec<String>,
    unset: Vec<String>,
}

impl Policy {
    fn load(path: Option<&str>) -> Result<Policy, String> {
        let mut p = Policy::default();
        let Some(path) = path else { return Ok(p) };
        let text = fs::read_to_string(path).map_err(|e| oserr(e, path, None).to_string())?;
        for raw in text.lines() {
            let line = trim(raw.split('#').next().unwrap_or(""));
            if line.is_empty() {
                continue;
            }
            let (verb, arg) = line.split_once(' ').unwrap_or((line, ""));
            let arg = trim(arg);
            match verb {
                "never" => match arg.strip_prefix('~') {
                    Some(re) => p.never_re.push(Regex::new(re)?),
                    None => p.never_glob.push(arg.to_string()),
                },
                "unset" => p.unset.push(arg.to_string()),
                "qt-default" => p.qt_defaults.push(arg.to_string()),
                "was" => {
                    let (key, val) = arg.split_once(' ').unwrap_or((arg, ""));
                    let val = trim(val).to_string();
                    match p.was.iter_mut().find(|(k, _)| k == key) {
                        Some(e) => e.1.push(val),
                        None => p.was.push((key.to_string(), vec![val])),
                    }
                }
                _ => {}
            }
        }
        Ok(p)
    }

    fn never(&self, key: &str) -> bool {
        self.never_glob.iter().any(|g| fnmatch(key, g)) || self.never_re.iter().any(|r| r.search(key))
    }
}

fn class_b(
    c: &Ctx,
    fmt: &str,
    seed_path: &str,
    dst: &str,
    policy_path: Option<&str>,
    mode: &str,
    fallback: Option<&str>,
) -> Result<(), String> {
    fn io<T>(r: io::Result<T>) -> Result<T, String> {
        r.map_err(|e| e.to_string())
    }
    let Some(seed_data) = read(seed_path) else { return Ok(()) };
    let base_path = c.baseline_for(dst);
    let Some(cur) = io(read_user(dst))? else {
        io(c.write(dst, &seed_data, None))?;
        io(c.write(&base_path, &seed_data, None))?;
        c.log(dst, "seeded");
        return Ok(());
    };
    let (seed, mut target) = match (Doc::parse(fmt, &seed_data), Doc::parse(fmt, &cur)) {
        (Ok(s), Ok(t)) => (s, t),
        (Err(e), _) | (_, Err(e)) => {
            c.log(dst, &format!("unparseable ({e}); left alone"));
            return Ok(());
        }
    };
    let base_data = read(&base_path);
    let save_baseline = base_data.as_ref() != Some(&seed_data);
    let first = base_data.is_none();
    let base_data = base_data.or_else(|| fallback.and_then(read));
    let base = base_data.and_then(|d| Doc::parse(fmt, &d).ok());
    let policy = Policy::load(policy_path)?;
    // With Qt's \default=true the value beside it is ignored, and can even be another
    // emulator's default after an import. Read the pair before changing either line.
    let mut defaults = Vec::new();
    for key in &policy.qt_defaults {
        let flag = format!("{key}\\default");
        // Once seeded, picking the emulator's own default by hand writes true too.
        // Only move the pair again when we're changing our old, untouched value.
        let old = base.as_ref().and_then(|b| b.get(key));
        let moving = old.is_some() && target.get(key) == old && seed.get(key) != old;
        if (first || old.is_none() || moving) && matches!(target.get(&flag), Some(Val::One(v)) if v == "true") {
            defaults.extend([key.clone(), flag]);
        }
    }
    let (mut added, mut updated, mut kept) = (0, 0, 0);
    for key in seed.order() {
        let sv = seed.get(&key).unwrap();
        let Some(tv) = target.get(&key) else {
            let ours = || base.as_ref().is_some_and(|b| b.get(&key).is_some_and(|b| same(&b, &sv)));
            if policy.unset.iter().any(|g| fnmatch(&key, g)) && ours() {
                kept += 1;
                continue;
            }
            target.add(&key, &seed);
            added += 1;
            c.log(dst, &format!("add {key}"));
            continue;
        };
        if same(&tv, &sv) {
            continue;
        }
        if mode != "merge" || policy.never(&key) {
            kept += 1;
            if c.dry {
                c.log(dst, &format!("keep {key} ({})", if policy.never(&key) { "never-touch" } else { "add-only" }));
            }
            continue;
        }
        let bv = base.as_ref().and_then(|b| b.get(&key));
        let olds: Vec<Val> = match bv {
            Some(b) => vec![b],
            None => policy
                .was
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.iter().map(|s| Val::One(s.clone())).collect())
                .unwrap_or_default(),
        };
        if olds.iter().any(|o| same(&tv, o)) || defaults.contains(&key) {
            target.set(&key, &sv);
            updated += 1;
            c.log(dst, &format!("set {key}"));
        } else {
            kept += 1;
            if c.dry {
                c.log(dst, &format!("keep {key} ({})", if olds.is_empty() { "no baseline" } else { "user-changed" }));
            }
        }
    }
    if added > 0 || updated > 0 {
        io(c.write(dst, &target.serialize()?, Some(dst)))?;
    }
    if save_baseline {
        io(c.write(&base_path, &seed_data, None))?;
    }
    c.log(dst, &format!("{added} added, {updated} updated, {kept} kept"));
    Ok(())
}

const USAGE: &str =
    "usage: steamling-seed-merge [-h] --class {a,b} [--format {ini,racfg,esxml,yml,xml,json}] [--policy POLICY] \
[--mode {add-only,merge}] [--dry-run] [--baseline BASELINE] src dst";

fn usage_error(msg: &str) -> i32 {
    eprintln!("{USAGE}\nsteamling-seed-merge: error: {msg}");
    2
}

pub fn run(args: &[&str]) -> i32 {
    let (mut cls, mut format, mut policy, mut mode, mut dry, mut baseline) =
        (None, None, None, "add-only".to_string(), false, None);
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i];
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_string())),
            _ => (a, None),
        };
        let value = |i: &mut usize| -> Option<String> {
            inline.clone().or_else(|| {
                *i += 1;
                args.get(*i).map(|s| s.to_string())
            })
        };
        match name {
            "--dry-run" => dry = true,
            "--class" | "--format" | "--policy" | "--mode" | "--baseline" => {
                let Some(v) = value(&mut i) else {
                    return usage_error(&format!("argument {name}: expected one argument"));
                };
                match name {
                    "--class" if ["a", "b"].contains(&v.as_str()) => cls = Some(v),
                    "--format" if ["ini", "racfg", "esxml", "yml", "xml", "json"].contains(&v.as_str()) => {
                        format = Some(v)
                    }
                    "--mode" if ["add-only", "merge"].contains(&v.as_str()) => mode = v,
                    "--policy" => policy = Some(v),
                    "--baseline" => baseline = Some(v),
                    _ => return usage_error(&format!("argument {name}: invalid choice: '{v}'")),
                }
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            s if s.starts_with('-') && s.len() > 1 => return usage_error(&format!("unrecognized arguments: {s}")),
            s => positional.push(s.to_string()),
        }
        i += 1;
    }
    let Some(cls) = cls else { return usage_error("the following arguments are required: --class") };
    if positional.len() < 2 {
        return usage_error("the following arguments are required: src, dst");
    }
    if positional.len() > 2 {
        return usage_error(&format!("unrecognized arguments: {}", positional[2..].join(" ")));
    }
    let home = match std::env::var("HOME") {
        Ok(h) => h,
        Err(_) => crate::py::passwd_home(),
    };
    let home = match home.trim_end_matches('/') {
        "" => "/".to_string(),
        h => h.to_string(),
    };
    let state = std::env::var("XDG_STATE_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| crate::py::join(&home, ".local/state"));
    let escapes = matches!(format.as_deref(), Some("ini" | "racfg" | "esxml" | "yml")) && cls == "b";
    let c = Ctx { base_dir: crate::py::join(&state, "steamling/seed-baseline"), home, dry, escapes };
    let fb = baseline.filter(|b| Path::new(b).exists());
    let (src, dst) = (&positional[0], &positional[1]);
    let result = if cls == "a" {
        class_a(&c, src, dst, fb.as_deref()).map_err(|e| e.to_string())
    } else {
        let Some(fmt) = format else { return usage_error("--class b needs --format") };
        class_b(&c, &fmt, src, dst, policy.as_deref(), &mode, fb.as_deref())
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("seed-merge: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_docked_lichii_seed_moves_to_handheld_once() {
        let d = Home::new("handheld");
        let c = d.ctx(false, true);
        let pol = d.put("pol", "qt-default System/use_docked_mode\n");
        let config =
            |mode: u8, default: bool| format!("[System]\nuse_docked_mode={mode}\nuse_docked_mode\\default={default}\n");
        let seed = d.put("seed", &config(1, false));
        let dst = d.put("dst", &config(1, false));
        let run = || class_b(&c, "ini", &seed, &dst, Some(&pol), "merge", None).unwrap();
        run();
        d.put("dst", &config(1, true));
        d.put("seed", &config(0, false));
        run();
        assert_eq!(d.get("dst").unwrap(), config(0, false));
        d.put("dst", &config(1, true));
        run();
        assert_eq!(d.get("dst").unwrap(), config(1, true));
    }

    #[test]
    fn key_lines_like_the_regex() {
        let g = key_re("  video_driver = \"vulkan\"  \r").unwrap();
        let l = "  video_driver = \"vulkan\"  \r";
        assert_eq!((&l[g[1].0..g[1].1], &l[g[2].0..g[2].1], &l[g[3].0..g[3].1]), ("video_driver", " = ", "\"vulkan\""));
        let l = "a b=c=d";
        let g = key_re(l).unwrap();
        assert_eq!((&l[g[1].0..g[1].1], &l[g[3].0..g[3].1]), ("a b", "c=d"));
        let l = "key=   ";
        let g = key_re(l).unwrap();
        assert_eq!((&l[g[2].0..g[2].1], &l[g[3].0..g[3].1], &l[g[4].0..g[4].1]), ("=   ", "", ""));
        assert!(
            key_re("=x").is_none()
                && key_re("# a=b").is_none()
                && key_re("[x]=1").is_none()
                && key_re("nokey").is_none()
        );
        let l = "\t<string name=\"ROMDirectory\" value=\"~/ROMs\" />";
        let g = es_re(l).unwrap();
        assert_eq!((&l[g[1].0..g[1].1], &l[g[3].0..g[3].1], &l[g[4].0..g[4].1]), ("ROMDirectory", "~/ROMs", "\" />"));
        assert!(
            es_re("<string name=\"x\" value=\"y\">").is_none() && es_re("<string  name=\"x\"value=\"y\"/>").is_none()
        );
    }

    #[test]
    fn undecodable_bytes_survive() {
        let data = b"a=\xff\xfe b\nc=caf\xc3\xa9\n";
        assert_eq!(encode(&decode(data)), data);
        let d = LineDoc::new(data, Syntax::Ini);
        assert_eq!(d.get("c"), Some(Val::One("café".into())));
        // a real character from the escape range comes back as itself, not as one byte
        let data = "k=\u{10FFA0}\n".as_bytes();
        assert_eq!(encode(&decode(data)), data);
        assert_eq!(encode(&decode(b"\xe2\x82A\xf4\x90\x80\x80")), b"\xe2\x82A\xf4\x90\x80\x80");
    }

    /// A scratch home for one test; the merge's baseline store lives inside it.
    struct Home(String);

    impl Home {
        fn new(name: &str) -> Home {
            let dir = format!("{}/steamling-seed-merge-{name}-{}", std::env::temp_dir().display(), std::process::id());
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Home(dir)
        }
        fn ctx(&self, dry: bool, escapes: bool) -> Ctx {
            Ctx { home: self.0.clone(), base_dir: format!("{}/state/seed-baseline", self.0), dry, escapes }
        }
        fn put(&self, rel: &str, data: &str) -> String {
            let p = format!("{}/{rel}", self.0);
            fs::create_dir_all(Path::new(&p).parent().unwrap()).unwrap();
            fs::write(&p, data).unwrap();
            p
        }
        fn get(&self, rel: &str) -> Option<String> {
            fs::read_to_string(format!("{}/{rel}", self.0)).ok()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn merges_a_line_file_key_by_key() {
        let h = Home::new("lines");
        let c = h.ctx(false, true);
        let seed = h.put("seed", "[Core]\nvsync = true\nscale = 2\nlang = en\n[Pad]\nbtn_a = 1\n");
        let dst = h.put("cfg/app.ini", "# mine\n[Core]\nvsync = false\nscale = 3\nextra=1\n");
        h.put("state/seed-baseline/cfg/app.ini", "[Core]\nvsync = false\nscale = 2\n");
        let pol = h.put("pol", "never lang\n");
        class_b(&c, "ini", &seed, &dst, Some(&pol), "merge", None).unwrap();
        // vsync was still the old default, so it moves; scale is the user's own and stays;
        // lang and the whole [Pad] section are new
        assert_eq!(
            h.get("cfg/app.ini").unwrap(),
            "# mine\n[Core]\nvsync = true\nscale = 3\nextra=1\nlang = en\n\n[Pad]\nbtn_a = 1\n"
        );
        assert_eq!(h.get("state/seed-baseline/cfg/app.ini").unwrap(), fs::read_to_string(&seed).unwrap());
        // the next run has nothing to do and leaves the file alone
        let before = fs::metadata(&dst).unwrap().modified().unwrap();
        class_b(&c, "ini", &seed, &dst, Some(&pol), "merge", None).unwrap();
        assert_eq!(fs::metadata(&dst).unwrap().modified().unwrap(), before);
    }

    #[test]
    fn settings_that_cant_be_read_are_not_replaced() {
        let h = Home::new("unreadable");
        let c = h.ctx(false, true);
        let seed = h.put("seed", "a = 1\n");
        h.put("share/dir/a.cfg", "new");
        h.put("share/dir/b.cfg", "new");
        // a link to itself: it's there, and reading it fails
        let there = |rel: &str| {
            let path = format!("{}/{rel}", h.0);
            fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(&path, &path).unwrap();
            path
        };
        let (merged, whole) = (there("app.cfg"), there("cfg/dir/a.cfg"));
        assert!(class_b(&c, "ini", &seed, &merged, None, "merge", None).is_err());
        assert!(class_a(&c, &format!("{}/share/dir", h.0), &format!("{}/cfg/dir", h.0), None).is_err());
        assert!([merged, whole].iter().all(|f| fs::read_link(f).is_ok()));
        assert_eq!(h.get("cfg/dir/b.cfg").unwrap(), "new");
    }

    #[test]
    fn policy_and_mode_hold_values_back() {
        let h = Home::new("policy");
        let c = h.ctx(false, true);
        let seed = h.put("seed", "a = new\nb = new\nc = new\ninput_player1_btn_a = 9\n");
        let dst = h.put("app.cfg", "a = old\nb = app-default\nc = mine\ninput_player1_btn_a = 1\n");
        h.put("state/seed-baseline/app.cfg", "a = old\nc = old\ninput_player1_btn_a = 1\n");
        let pol = h.put("pol", "# comment\nwas b app-default\nnever ~^input_player\\d+_(btn|axis)_\n");
        class_b(&c, "racfg", &seed, &dst, Some(&pol), "add-only", None).unwrap();
        assert_eq!(h.get("app.cfg").unwrap(), "a = old\nb = app-default\nc = mine\ninput_player1_btn_a = 1\n");
        h.put("state/seed-baseline/app.cfg", "a = old\nc = old\ninput_player1_btn_a = 1\n");
        class_b(&c, "racfg", &seed, &dst, Some(&pol), "merge", None).unwrap();
        // b had no baseline but still held the app's own default; the pad binding is never touched
        assert_eq!(h.get("app.cfg").unwrap(), "a = new\nb = new\nc = mine\ninput_player1_btn_a = 1\n");
    }

    #[test]
    fn merges_flat_yaml() {
        let h = Home::new("yaml");
        let c = h.ctx(false, true);
        let seed = h.put("seed.yml", "# ours\nscale: 2\nfull: true\nupdates: 0\n");
        let theirs = "---\nfull: false\nscale: 1\npath: \"/a: b\"\nbinds:\n  - 0\n  - 1\nlist:\n  []\n...\n";
        let dst = h.put("config.yml", theirs);
        let pol = h.put("pol", "was full false\n");
        class_b(&c, "yml", &seed, &dst, Some(&pol), "merge", None).unwrap();
        // the scale may be the user's own; the new one goes above the end of the document
        let merged = theirs.replace("full: false", "full: true").replace("  []\n", "  []\nupdates: 0\n");
        assert_eq!(h.get("config.yml").unwrap(), merged);
    }

    #[test]
    fn a_key_set_back_to_the_apps_own_isnt_put_back() {
        let h = Home::new("unset");
        let c = h.ctx(false, true);
        let seed = h.put("seed.toml", "[display.quality]\nsurface_scale = 2\n");
        let dst = h.put("xemu.toml", "[general]\nx = 1\n");
        let pol = h.put("pol", "unset *\n");
        let run = || class_b(&c, "ini", &seed, &dst, Some(&pol), "merge", None).unwrap();
        run();
        assert_eq!(h.get("xemu.toml").unwrap(), "[general]\nx = 1\n\n[display.quality]\nsurface_scale = 2\n");
        h.put("xemu.toml", "[general]\nx = 1\n");
        run();
        assert_eq!(h.get("xemu.toml").unwrap(), "[general]\nx = 1\n");
        // a new value of ours is another matter
        h.put("seed.toml", "[display.quality]\nsurface_scale = 3\n");
        run();
        assert!(h.get("xemu.toml").unwrap().ends_with("\nsurface_scale = 3\n"));
    }

    #[test]
    fn dry_run_changes_nothing() {
        let h = Home::new("dry");
        let c = h.ctx(true, true);
        let seed = h.put("seed", "a = 1\n");
        let dst = format!("{}/new.cfg", h.0);
        class_b(&c, "ini", &seed, &dst, None, "merge", None).unwrap();
        class_a(&c, &seed, &format!("{}/whole", h.0), None).unwrap();
        assert!(
            h.get("new.cfg").is_none() && h.get("whole").is_none() && h.get("state/seed-baseline/new.cfg").is_none()
        );
    }

    #[test]
    fn merges_xml_and_json() {
        let h = Home::new("structured");
        let c = h.ctx(false, false);
        let seed = h.put("seed.xml", "<content><Graphic><VSync>1</VSync><api>1</api></Graphic>\
            <GamePaths><Entry>/roms/wiiu</Entry></GamePaths><Input><DSUC host=\"127.0.0.1\" port=\"26760\"/></Input></content>");
        let dst = h.put("settings.xml", "<?xml version=\"1.0\"?>\n<content>\n  <Graphic>\n    <VSync>0</VSync>\n  </Graphic>\n  <mine>x</mine>\n</content>\n");
        h.put("state/seed-baseline/settings.xml", "<content><Graphic><VSync>0</VSync></Graphic></content>");
        class_b(&c, "xml", &seed, &dst, None, "merge", None).unwrap();
        assert_eq!(h.get("settings.xml").unwrap(), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<content>\n    <Graphic>\n        \
            <VSync>1</VSync>\n        <api>1</api>\n    </Graphic>\n    <mine>x</mine>\n    <GamePaths>\n        <Entry>/roms/wiiu</Entry>\n    \
            </GamePaths>\n    <Input>\n        <DSUC host=\"127.0.0.1\" port=\"26760\" />\n    </Input>\n</content>\n");

        let seed = h.put("seed.json", r#"{"ui": {"full": true, "scale": 1.5}, "paths": ["/roms"], "name": "é"}"#);
        let dst = h.put("Config.json", r#"{"name": "mine", "ui": {"full": false}, "keep": 1e-07}"#);
        h.put("state/seed-baseline/Config.json", r#"{"ui": {"full": false}}"#);
        class_b(&c, "json", &seed, &dst, None, "merge", None).unwrap();
        assert_eq!(
            h.get("Config.json").unwrap(),
            "{\n  \"name\": \"mine\",\n  \"ui\": {\n    \"full\": true,\n    \"scale\": 1.5\n  },\n  \
            \"keep\": 1e-07,\n  \"paths\": [\n    \"/roms\"\n  ]\n}\n"
        );
    }

    #[test]
    fn whole_files_follow_their_baseline() {
        let h = Home::new("classa");
        let c = h.ctx(false, false);
        let src = h.put("share/rules.xml", "v2");
        let dst = h.put("cfg/rules.xml", "v1");
        h.put("state/seed-baseline/cfg/rules.xml", "v1");
        class_a(&c, &src, &dst, None).unwrap();
        assert_eq!(h.get("cfg/rules.xml").unwrap(), "v2");
        h.put("cfg/rules.xml", "mine");
        h.put("share/rules.xml", "v3");
        class_a(&c, &src, &dst, None).unwrap();
        assert_eq!(
            (h.get("cfg/rules.xml").unwrap(), h.get("cfg/rules.xml.steamlingnew").unwrap()),
            ("mine".into(), "v3".into())
        );
        // copying the offer over clears it and records it as the baseline
        h.put("cfg/rules.xml", "v3");
        class_a(&c, &src, &dst, None).unwrap();
        assert!(h.get("cfg/rules.xml.steamlingnew").is_none());
        assert_eq!(h.get("state/seed-baseline/cfg/rules.xml").unwrap(), "v3");
        // a folder, with the previous package's copy standing in for a missing baseline
        h.put("share/dir/a.cfg", "new");
        h.put("share/dir/sub/b.cfg", "new");
        h.put("prev/dir/a.cfg", "old");
        h.put("cfg/dir/a.cfg", "old");
        let (s, d, p) = (format!("{}/share/dir", h.0), format!("{}/cfg/dir", h.0), format!("{}/prev/dir", h.0));
        class_a(&c, &s, &d, Some(&p)).unwrap();
        assert_eq!(
            (h.get("cfg/dir/a.cfg").unwrap(), h.get("cfg/dir/sub/b.cfg").unwrap()),
            ("new".into(), "new".into())
        );
    }
}
