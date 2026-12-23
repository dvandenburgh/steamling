// Python's own behaviour, for the tools ported from Python scripts: json.dumps, str(), str.strip,
// shlex.split, os.path, pathlib and shutil, so the files, paths and environment they write stay
// byte for byte what the scripts wrote.
use crate::pyre::is_space;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::Path;

// ---------------------------------------------------------------------------- strings

/// str.strip().
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// str.isdigit(), for the ASCII digits every value here is written with.
pub fn isdigit(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// str.isidentifier().
pub fn is_identifier(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_alphabetic() || f == '_') && c.all(|x| x.is_alphanumeric() || x == '_')
}

/// str.splitlines(): every line break Python knows, \r\n as one.
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        ) {
            out.push(&s[start..i]);
            start = i + c.len_utf8();
            if c == '\r' && it.peek().is_some_and(|&(_, n)| n == '\n') {
                it.next();
                start += 1;
            }
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// repr() of a str.
pub fn repr_str(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..0xa0).contains(&(c as u32)) => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// shlex.split(s): POSIX rules, no comments. Err as shlex raises ValueError.
pub fn shlex_split(s: &str) -> Result<Vec<String>, String> {
    #[derive(Clone, Copy, PartialEq)]
    enum St {
        Space,
        Word,
        Quote(char),
        Escape(Option<char>), // the quote the escape sits in, None outside quotes
    }
    let ws = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let (mut out, mut tok, mut quoted, mut st) = (Vec::new(), String::new(), false, St::Space);
    let mut chars = s.chars();
    loop {
        let c = chars.next();
        match (st, c) {
            (St::Space | St::Word, None) => {
                if st == St::Word || quoted {
                    out.push(std::mem::take(&mut tok));
                }
                return Ok(out);
            }
            (St::Quote(_), None) => return Err("No closing quotation".into()),
            (St::Escape(_), None) => return Err("No escaped character".into()),
            (St::Space, Some(c)) if ws(c) => {}
            (St::Word, Some(c)) if ws(c) => {
                out.push(std::mem::take(&mut tok));
                quoted = false;
                st = St::Space;
            }
            (St::Space | St::Word, Some('\\')) => st = St::Escape(None),
            (St::Space | St::Word, Some(c @ ('\'' | '"'))) => st = St::Quote(c),
            (St::Space | St::Word, Some(c)) => {
                tok.push(c);
                st = St::Word;
            }
            (St::Quote(q), Some(c)) => {
                quoted = true;
                if c == q {
                    st = St::Word;
                } else if c == '\\' && q == '"' {
                    st = St::Escape(Some(q));
                } else {
                    tok.push(c);
                }
            }
            (St::Escape(inq), Some(c)) => {
                // inside double quotes a backslash only escapes the quote and itself
                if let Some(q) = inq {
                    if c != '\\' && c != q {
                        tok.push('\\');
                    }
                }
                tok.push(c);
                st = inq.map_or(St::Word, St::Quote);
            }
        }
    }
}

// ---------------------------------------------------------------------------- JSON

/// float.__repr__: the shortest digits that read back, positional between 1e-4 and 1e16.
pub fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let sci = format!("{:e}", x.abs());
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let sign = if x.is_sign_negative() { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let n = digits.len() as i32;
        let body = if exp >= n - 1 {
            format!("{digits}{}.0", "0".repeat((exp - (n - 1)) as usize))
        } else if exp >= 0 {
            format!("{}.{}", &digits[..=exp as usize], &digits[exp as usize + 1..])
        } else {
            format!("0.{}{digits}", "0".repeat((-exp - 1) as usize))
        };
        format!("{sign}{body}")
    } else {
        let m = if digits.len() > 1 { format!("{}.{}", &digits[..1], &digits[1..]) } else { digits };
        format!("{sign}{m}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// A JSON string as json.dumps writes it, with ensure_ascii.
pub fn json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

fn num(n: &serde_json::Number) -> String {
    if n.is_f64() {
        float_repr(n.as_f64().unwrap())
    } else {
        n.to_string()
    }
}

/// json.dumps(v, indent=indent, sort_keys=sort_keys).
pub fn json_dumps(v: &Value, indent: Option<usize>, sort_keys: bool) -> String {
    fn go(v: &Value, indent: Option<usize>, sort: bool, level: usize, out: &mut String) {
        let pad = |out: &mut String, l: usize| {
            if let Some(n) = indent {
                out.push('\n');
                out.push_str(&" ".repeat(n * l));
            }
        };
        let sep = if indent.is_some() { "," } else { ", " };
        match v {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => out.push_str(&num(n)),
            Value::String(s) => json_str(s, out),
            Value::Array(a) if a.is_empty() => out.push_str("[]"),
            Value::Object(o) if o.is_empty() => out.push_str("{}"),
            Value::Array(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push_str(sep);
                    }
                    pad(out, level + 1);
                    go(x, indent, sort, level + 1, out);
                }
                pad(out, level);
                out.push(']');
            }
            Value::Object(o) => {
                let mut keys: Vec<&String> = o.keys().collect();
                if sort {
                    keys.sort(); // code point order, as Python sorts str
                }
                out.push('{');
                for (i, k) in keys.iter().enumerate() {
                    if i > 0 {
                        out.push_str(sep);
                    }
                    pad(out, level + 1);
                    json_str(k, out);
                    out.push_str(": ");
                    go(&o[*k], indent, sort, level + 1, out);
                }
                pad(out, level);
                out.push('}');
            }
        }
    }
    let mut s = String::new();
    go(v, indent, sort_keys, 0, &mut s);
    s
}

/// Python's truth value of a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn repr(v: &Value) -> String {
    match v {
        Value::String(s) => repr_str(s),
        other => str_of(other),
    }
}

/// str() of a value json.load read.
pub fn str_of(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Number(n) => num(n),
        Value::String(s) => s.clone(),
        Value::Array(a) => format!("[{}]", a.iter().map(repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter().map(|(k, v)| format!("{}: {}", repr_str(k), repr(v))).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// str(v or ""): the scripts' way of reading a setting as text.
pub fn setting(v: Option<&Value>) -> String {
    v.filter(|v| truthy(v)).map(str_of).unwrap_or_default()
}

// ---------------------------------------------------------------------------- paths

/// str(pathlib.Path(s)): repeated slashes and "." parts go, ".." stays.
pub fn pathlib(s: &str) -> String {
    let root = if s.starts_with("//") && !s.starts_with("///") {
        "//"
    } else if s.starts_with('/') {
        "/"
    } else {
        ""
    };
    let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let joined = format!("{root}{}", parts.join("/"));
    if joined.is_empty() {
        ".".into()
    } else {
        joined
    }
}

/// Path(a) / b, as text.
pub fn pjoin(a: &str, b: &str) -> String {
    if b.starts_with('/') {
        pathlib(b)
    } else {
        pathlib(&format!("{a}/{b}"))
    }
}

/// os.path.join(a, b).
pub fn join(a: &str, b: &str) -> String {
    if b.starts_with('/') || a.is_empty() {
        b.to_string()
    } else if a.ends_with('/') {
        format!("{a}{b}")
    } else {
        format!("{a}/{b}")
    }
}

/// os.path.normpath.
pub fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".into();
    }
    let slashes = if path.starts_with("//") && !path.starts_with("///") {
        2
    } else if path.starts_with('/') {
        1
    } else {
        0
    };
    let mut comps: Vec<&str> = Vec::new();
    for c in path.split('/') {
        if c.is_empty() || c == "." {
            continue;
        }
        if c != ".." || (slashes == 0 && comps.is_empty()) || comps.last() == Some(&"..") {
            comps.push(c);
        } else if !comps.is_empty() {
            comps.pop();
        }
    }
    let out = format!("{}{}", "/".repeat(slashes), comps.join("/"));
    if out.is_empty() {
        ".".into()
    } else {
        out
    }
}

fn cwd() -> String {
    std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
}

/// os.path.abspath.
pub fn abspath(path: &str) -> String {
    if path.starts_with('/') {
        normpath(path)
    } else {
        normpath(&join(&cwd(), path))
    }
}

/// os.path.relpath.
pub fn relpath(path: &str, start: &str) -> String {
    let parts =
        |p: &str| -> Vec<String> { abspath(p).split('/').filter(|x| !x.is_empty()).map(str::to_string).collect() };
    let (p, s) = (parts(path), parts(start));
    let common = p.iter().zip(&s).take_while(|(a, b)| a == b).count();
    let rel: Vec<&str> =
        std::iter::repeat_n("..", s.len() - common).chain(p[common..].iter().map(String::as_str)).collect();
    if rel.is_empty() {
        ".".into()
    } else {
        rel.join("/")
    }
}

/// os.path.split.
fn split(path: &str) -> (String, String) {
    let i = path.rfind('/').map_or(0, |i| i + 1);
    let (head, tail) = path.split_at(i);
    let trimmed = head.trim_end_matches('/');
    (if trimmed.is_empty() { head.to_string() } else { trimmed.to_string() }, tail.to_string())
}

/// os.path.realpath(strict=False): links resolved where they exist, the rest kept as written.
pub fn realpath(path: &str) -> String {
    fn walk(mut path: String, rest: &str, seen: &mut HashMap<String, Option<String>>) -> (String, bool) {
        let mut rest = rest.to_string();
        if rest.starts_with('/') {
            rest.remove(0);
            path = "/".into();
        }
        while !rest.is_empty() {
            let (name, tail) = match rest.split_once('/') {
                Some((n, t)) => (n.to_string(), t.to_string()),
                None => (rest.clone(), String::new()),
            };
            rest = tail;
            if name.is_empty() || name == "." {
                continue;
            }
            if name == ".." {
                if path.is_empty() {
                    path = "..".into();
                } else {
                    let (head, last) = split(&path);
                    path = if last == ".." { join(&join(&head, ".."), "..") } else { head };
                }
                continue;
            }
            let newpath = join(&path, &name);
            let is_link = fs::symlink_metadata(&newpath).is_ok_and(|m| m.file_type().is_symlink());
            if !is_link {
                path = newpath;
                continue;
            }
            if let Some(done) = seen.get(&newpath) {
                match done {
                    Some(p) => {
                        path = p.clone();
                        continue;
                    }
                    None => return (join(&newpath, &rest), false),
                }
            }
            seen.insert(newpath.clone(), None);
            let target = fs::read_link(&newpath).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
            let (p, ok) = walk(path, &target, seen);
            if !ok {
                return (join(&p, &rest), false);
            }
            seen.insert(newpath, Some(p.clone()));
            path = p;
        }
        (path, true)
    }
    abspath(&walk(String::new(), path, &mut HashMap::new()).0)
}

/// The home folder from the password database, as os.path.expanduser falls back to it.
pub fn passwd_home() -> String {
    // SAFETY: getpwuid's record is only read here, before anything else could call it.
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() || (*pw).pw_dir.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr((*pw).pw_dir).to_string_lossy().into_owned()
    }
}

// ---------------------------------------------------------------------------- errors

/// An OSError as Python prints it, without a file name: [Errno 2] No such file or directory.
pub fn errno_text(e: &io::Error) -> String {
    let text = e.to_string();
    match e.raw_os_error() {
        Some(code) => format!("[Errno {code}] {}", text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text)),
        None => text,
    }
}

/// An OSError as Python prints it: [Errno 13] Permission denied: 'path'.
pub fn oserr(e: io::Error, path: &str, to: Option<&str>) -> io::Error {
    if e.raw_os_error().is_none() {
        return e;
    }
    let quote = |p: &str| if p.contains('\'') && !p.contains('"') { format!("\"{p}\"") } else { format!("'{p}'") };
    let mut s = format!("{}: {}", errno_text(&e), quote(path));
    if let Some(to) = to {
        s += &format!(" -> {}", quote(to));
    }
    io::Error::other(s)
}

/// Adds Python's file name to an io::Result's error.
pub trait At<T> {
    fn at(self, path: &str) -> io::Result<T>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, path: &str) -> io::Result<T> {
        self.map_err(|e| oserr(e, path, None))
    }
}

// ---------------------------------------------------------------------------- files

/// pathlib's mkdir: missing parents (when asked) get the default mode, the folder itself `mode`.
pub fn mkdir(path: &str, mode: u32, parents: bool, exist_ok: bool) -> io::Result<()> {
    match fs::DirBuilder::new().mode(mode).create(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound && parents => {
            let parent = Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            if parent.is_empty() || parent == path {
                return Err(oserr(e, path, None));
            }
            mkdir(&parent, 0o777, true, true)?;
            mkdir(path, mode, false, exist_ok)
        }
        Err(e) if exist_ok && Path::new(path).is_dir() => {
            let _ = e;
            Ok(())
        }
        Err(e) => Err(oserr(e, path, None)),
    }
}

/// os.utime(path): access and change times to now.
pub fn touch_times(path: &str) -> io::Result<()> {
    let c = std::ffi::CString::new(path).map_err(io::Error::other)?;
    // SAFETY: a NUL-terminated path; null times mean now.
    if unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), std::ptr::null(), 0) } == 0 {
        Ok(())
    } else {
        Err(oserr(io::Error::last_os_error(), path, None))
    }
}

/// Path.touch(): the times to now, or an empty file.
pub fn touch(path: &str) -> io::Result<()> {
    if touch_times(path).is_ok() {
        return Ok(());
    }
    fs::OpenOptions::new().create(true).append(true).open(path).at(path).map(drop)
}

/// shutil.copystat: permission bits and times.
fn copystat(src: &str, dst: &str) -> io::Result<()> {
    let m = fs::metadata(src).at(src)?;
    let times = [
        libc::timespec { tv_sec: m.atime() as libc::time_t, tv_nsec: m.atime_nsec() as _ },
        libc::timespec { tv_sec: m.mtime() as libc::time_t, tv_nsec: m.mtime_nsec() as _ },
    ];
    let c = std::ffi::CString::new(dst).map_err(io::Error::other)?;
    // SAFETY: a NUL-terminated path and two timespecs.
    if unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), 0) } != 0 {
        return Err(oserr(io::Error::last_os_error(), dst, None));
    }
    fs::set_permissions(dst, fs::Permissions::from_mode(m.mode() & 0o7777)).at(dst)
}

/// shutil.copyfile: the contents only, links followed.
pub fn copyfile(src: &str, dst: &str) -> io::Result<()> {
    let mut from = fs::File::open(src).at(src)?;
    let mut to = fs::File::create(dst).at(dst)?;
    io::copy(&mut from, &mut to).at(dst).map(drop)
}

/// shutil.copy2: contents, permission bits and times.
pub fn copy2(src: &str, dst: &str) -> io::Result<()> {
    copyfile(src, dst)?;
    copystat(src, dst)
}

/// shutil.copytree(src, dst, ignore=ignore_patterns(skip...), copy_function=copy,
/// dirs_exist_ok=exist_ok): linked files and folders are copied as what they point at.
pub fn copytree(
    src: &str,
    dst: &str,
    skip: &[&str],
    copy: fn(&str, &str) -> io::Result<()>,
    exist_ok: bool,
) -> io::Result<()> {
    let entries: Vec<fs::DirEntry> = fs::read_dir(src).at(src)?.filter_map(Result::ok).collect();
    if exist_ok {
        fs::create_dir_all(dst).at(dst)?;
    } else {
        if let Some(parent) = Path::new(dst).parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).at(&parent.to_string_lossy())?;
        }
        fs::create_dir(dst).at(dst)?;
    }
    let mut errors = Vec::new();
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if skip.contains(&name.as_str()) {
            continue;
        }
        let (s, d) = (join(src, &name), join(dst, &name));
        let res = if Path::new(&s).is_dir() { copytree(&s, &d, skip, copy, exist_ok) } else { copy(&s, &d) };
        if let Err(err) = res {
            errors.push(err.to_string());
        }
    }
    if let Err(err) = copystat(src, dst) {
        errors.push(err.to_string());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(format!("[{}]", errors.join(", "))))
    }
}

/// shutil.rmtree, which refuses a link to a folder rather than removing it.
pub fn rmtree(path: &str) -> io::Result<()> {
    let m = fs::symlink_metadata(path).at(path)?;
    if m.file_type().is_symlink() {
        return Err(io::Error::other("Cannot call rmtree on a symbolic link"));
    }
    fs::remove_dir_all(path).at(path)
}

/// Removes a file; a missing one is fine (Path.unlink(missing_ok=True)).
pub fn unlink_missing_ok(path: &str) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(oserr(e, path, None)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shlex_like_python() {
        let s = |x: &str| shlex_split(x);
        assert_eq!(s(r#"A=1 B="two words" C='it''s' D=a\ b"#).unwrap(), ["A=1", "B=two words", "C=its", "D=a b"]);
        assert_eq!(s(r#"X="a\"b\\c\d" Y='\n'"#).unwrap(), ["X=a\"b\\c\\d", "Y=\\n"]);
        assert_eq!(s(r#" '' "" x"#).unwrap(), ["", "", "x"]);
        assert_eq!(s("  ").unwrap(), Vec::<String>::new());
        assert!(s("A='x").is_err() && s("A=x\\").is_err());
    }

    #[test]
    fn json_like_python() {
        let v = json!({"b": [1, 2.5, {"z": null}], "a": "é", "c": {}, "d": []});
        assert_eq!(json_dumps(&v, None, true), r#"{"a": "\u00e9", "b": [1, 2.5, {"z": null}], "c": {}, "d": []}"#);
        assert_eq!(json_dumps(&v, Some(1), true), "{\n \"a\": \"\\u00e9\",\n \"b\": [\n  1,\n  2.5,\n  {\n   \"z\": null\n  }\n ],\n \"c\": {},\n \"d\": []\n}");
        assert_eq!(str_of(&json!([1, "a'b", true, null, {"k": 1.0}])), "[1, \"a'b\", True, None, {'k': 1.0}]");
        assert_eq!(
            (setting(Some(&json!(0))), setting(Some(&json!(false))), setting(Some(&json!(40)))),
            ("".into(), "".into(), "40".into())
        );
        for (x, s) in [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1e16, "1e+16"),
            (1.5e-5, "1.5e-05"),
            (1e15, "1000000000000000.0"),
            (-0.0, "-0.0"),
        ] {
            assert_eq!(float_repr(x), s);
        }
    }

    #[test]
    fn paths_like_os_path() {
        assert_eq!(pathlib("/a//b/./c/"), "/a/b/c");
        assert_eq!(pathlib("a/../b"), "a/../b");
        assert_eq!(pjoin("/x/", "/abs"), "/abs");
        assert_eq!(normpath("/a/b/../../../c"), "/c");
        assert_eq!(relpath("/home/u//a/./b/../c", "/home/u"), "a/c");
        assert_eq!(relpath("/home/u/../v/x", "/home/u"), "../v/x");
        assert_eq!(splitlines("a\r\nb\rc\n\nd\u{2028}"), ["a", "b", "c", "", "d"]);
        let e = oserr(io::Error::from_raw_os_error(13), "a'b", Some("c")).to_string();
        assert_eq!(e, "[Errno 13] Permission denied: \"a'b\" -> 'c'");
    }

    #[test]
    fn realpath_follows_what_exists() {
        let d = format!("{}/steamling-py-realpath-{}", std::env::temp_dir().display(), std::process::id());
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(format!("{d}/real/sub")).unwrap();
        std::os::unix::fs::symlink(format!("{d}/real"), format!("{d}/link")).unwrap();
        std::os::unix::fs::symlink("loop", format!("{d}/loop")).unwrap();
        assert_eq!(realpath(&format!("{d}/link/sub/../x/y")), format!("{d}/real/x/y"));
        assert_eq!(realpath(&format!("{d}/loop/z")), format!("{d}/loop/z"));
        let _ = fs::remove_dir_all(&d);
    }
}
