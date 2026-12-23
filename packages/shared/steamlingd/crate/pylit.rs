// Reads one module-level assignment out of a Python script the way ast.literal_eval would read
// its value: dicts, lists, tuples, strings, numbers, True, False and None. steamling-game-launch
// takes Proton's per-game FEX table (fex_application_profiles) from the proton script this way.
use crate::py::{float_repr, repr_str};

#[derive(Debug, Clone, PartialEq)]
pub enum Lit {
    Str(String),
    Bytes(Vec<u8>),
    Int(String), // decimal digits, with a leading '-' when negative
    Float(f64),
    Bool(bool),
    None,
    List(Vec<Lit>),
    Tuple(Vec<Lit>),
    Dict(Vec<(Lit, Lit)>), // one entry per key: a repeated key keeps its place and takes the last value
}

impl Lit {
    fn num(&self) -> Option<f64> {
        match self {
            Lit::Int(s) => s.parse().ok(),
            Lit::Float(f) => Some(*f),
            Lit::Bool(b) => Some(*b as u8 as f64),
            _ => None,
        }
    }

    /// Equal as dict keys: 1, 1.0 and True are one key.
    fn same_key(&self, other: &Lit) -> bool {
        match (self.num(), other.num()) {
            (Some(a), Some(b)) => a == b,
            _ => self == other,
        }
    }

    fn repr(&self) -> String {
        match self {
            Lit::Str(s) => repr_str(s),
            other => other.str(),
        }
    }

    /// str().
    pub fn str(&self) -> String {
        let items = |v: &[Lit]| v.iter().map(Lit::repr).collect::<Vec<_>>().join(", ");
        match self {
            Lit::Str(s) => s.clone(),
            Lit::Bytes(b) => {
                let text: String = b
                    .iter()
                    .map(|&c| match c {
                        b'\\' => "\\\\".into(),
                        b'\'' => "\\'".into(),
                        b'\n' => "\\n".into(),
                        b'\r' => "\\r".into(),
                        b'\t' => "\\t".into(),
                        0x20..=0x7e => (c as char).to_string(),
                        _ => format!("\\x{c:02x}"),
                    })
                    .collect();
                format!("b'{text}'")
            }
            Lit::Int(s) => s.clone(),
            Lit::Float(f) => float_repr(*f).replace("Infinity", "inf"),
            Lit::Bool(b) => if *b { "True" } else { "False" }.into(),
            Lit::None => "None".into(),
            Lit::List(v) => format!("[{}]", items(v)),
            Lit::Tuple(v) if v.len() == 1 => format!("({},)", v[0].repr()),
            Lit::Tuple(v) => format!("({})", items(v)),
            Lit::Dict(v) => format!(
                "{{{}}}",
                v.iter().map(|(k, x)| format!("{}: {}", k.repr(), x.repr())).collect::<Vec<_>>().join(", ")
            ),
        }
    }

    /// dict.get(key) for a str key.
    pub fn get(&self, key: &str) -> Option<&Lit> {
        match self {
            Lit::Dict(v) => v.iter().find(|(k, _)| *k == Lit::Str(key.into())).map(|(_, x)| x),
            _ => None,
        }
    }
}

struct P<'a> {
    s: &'a [char],
    i: usize,
    depth: usize, // inside brackets line ends are only space
}

type R<T> = Result<T, ()>;

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn at(&self, word: &str) -> bool {
        word.chars().enumerate().all(|(k, c)| self.s.get(self.i + k) == Some(&c))
    }

    /// Spaces, comments, joined lines, and inside brackets line ends too.
    fn space(&mut self) {
        while let Some(c) = self.peek() {
            match c {
                ' ' | '\t' | '\u{c}' => self.i += 1,
                '\\' if matches!(self.s.get(self.i + 1), Some('\n')) => self.i += 2,
                '\\' if self.at("\\\r\n") => self.i += 3,
                '#' => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.i += 1;
                    }
                }
                '\n' | '\r' if self.depth > 0 => self.i += 1,
                _ => break,
            }
        }
    }

    fn name(&mut self) -> Option<String> {
        let start = self.i;
        if !self.peek().is_some_and(|c| c.is_alphabetic() || c == '_') {
            return None;
        }
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.i += 1;
        }
        Some(self.s[start..self.i].iter().collect())
    }

    /// One literal or a tuple of them (the value of `x = 1, 2`).
    fn value(&mut self) -> R<Lit> {
        let first = self.expr()?;
        self.space();
        if self.peek() != Some(',') {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.peek() == Some(',') {
            self.i += 1;
            self.space();
            if self.peek().is_none_or(|c| matches!(c, '\n' | '\r' | ';' | ')')) {
                break;
            }
            items.push(self.expr()?);
            self.space();
        }
        Ok(Lit::Tuple(items))
    }

    fn seq(&mut self, close: char) -> R<(Vec<Lit>, bool)> {
        self.depth += 1;
        let (mut items, mut comma) = (Vec::new(), false);
        loop {
            self.space();
            if self.peek() == Some(close) {
                self.i += 1;
                self.depth -= 1;
                return Ok((items, comma));
            }
            items.push(self.expr()?);
            self.space();
            match self.peek() {
                Some(',') => {
                    self.i += 1;
                    comma = true;
                }
                Some(c) if c == close => {}
                _ => return Err(()),
            }
        }
    }

    fn expr(&mut self) -> R<Lit> {
        self.space();
        match self.peek().ok_or(())? {
            '{' => {
                self.i += 1;
                self.depth += 1;
                let mut out: Vec<(Lit, Lit)> = Vec::new();
                loop {
                    self.space();
                    if self.peek() == Some('}') {
                        self.i += 1;
                        self.depth -= 1;
                        return Ok(Lit::Dict(out));
                    }
                    let k = self.expr()?;
                    self.space();
                    if self.peek() != Some(':') {
                        return Err(()); // a set, or not a literal
                    }
                    self.i += 1;
                    let v = self.expr()?;
                    if matches!(k, Lit::List(_) | Lit::Dict(_)) {
                        return Err(()); // unhashable
                    }
                    match out.iter_mut().find(|(x, _)| x.same_key(&k)) {
                        Some(e) => e.1 = v,
                        None => out.push((k, v)),
                    }
                    self.space();
                    match self.peek() {
                        Some(',') => self.i += 1,
                        Some('}') => {}
                        _ => return Err(()),
                    }
                }
            }
            '[' => {
                self.i += 1;
                Ok(Lit::List(self.seq(']')?.0))
            }
            '(' => {
                self.i += 1;
                let (items, comma) = self.seq(')')?;
                if items.len() == 1 && !comma {
                    Ok(items.into_iter().next().unwrap())
                } else {
                    Ok(Lit::Tuple(items))
                }
            }
            '-' | '+' => {
                let neg = self.peek() == Some('-');
                self.i += 1;
                self.space();
                match self.number()? {
                    Lit::Int(d) if neg && d != "0" => Ok(Lit::Int(format!("-{d}"))),
                    Lit::Float(f) if neg => Ok(Lit::Float(-f)),
                    n => Ok(n),
                }
            }
            c if c.is_ascii_digit() || (c == '.' && self.s.get(self.i + 1).is_some_and(char::is_ascii_digit)) => {
                self.number()
            }
            _ => {
                let save = self.i;
                if let Some(word) = self.name() {
                    match word.as_str() {
                        "True" => return Ok(Lit::Bool(true)),
                        "False" => return Ok(Lit::Bool(false)),
                        "None" => return Ok(Lit::None),
                        _ => self.i = save,
                    }
                }
                self.strings()
            }
        }
    }

    fn number(&mut self) -> R<Lit> {
        let start = self.i;
        while self.peek().is_some_and(|c| {
            c.is_ascii_alphanumeric()
                || c == '_'
                || c == '.'
                || ((c == '+' || c == '-')
                    && matches!(self.s.get(self.i.wrapping_sub(1)), Some('e' | 'E'))
                    && !self.s[start..self.i].iter().any(|x| matches!(x, 'x' | 'X')))
        }) {
            self.i += 1;
        }
        let text: String = self.s[start..self.i].iter().filter(|&&c| c != '_').collect();
        let lower = text.to_ascii_lowercase();
        for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
            if let Some(d) = lower.strip_prefix(prefix) {
                return u128::from_str_radix(d, radix).map(|n| Lit::Int(n.to_string())).map_err(drop);
            }
        }
        if lower.ends_with('j') {
            return Err(()); // complex: not read here
        }
        if lower.bytes().all(|b| b.is_ascii_digit()) {
            let d = lower.trim_start_matches('0');
            if d.len() < lower.len() && !d.is_empty() {
                return Err(()); // 012 is a syntax error
            }
            return Ok(Lit::Int(if d.is_empty() { "0".into() } else { d.into() }));
        }
        lower.parse::<f64>().map(Lit::Float).map_err(drop)
    }

    /// One or more string literals side by side, joined as Python joins them.
    fn strings(&mut self) -> R<Lit> {
        let mut out: Option<Lit> = None;
        loop {
            let save = self.i;
            let prefix = self.name().unwrap_or_default().to_ascii_lowercase();
            if !matches!(self.peek(), Some('"' | '\''))
                || !matches!(prefix.as_str(), "" | "r" | "u" | "b" | "br" | "rb")
            {
                self.i = save;
                break;
            }
            let lit = self.string(prefix.contains('r'), prefix.contains('b'))?;
            out = Some(match (out, lit) {
                (None, l) => l,
                (Some(Lit::Str(a)), Lit::Str(b)) => Lit::Str(a + &b),
                (Some(Lit::Bytes(mut a)), Lit::Bytes(b)) => {
                    a.extend(b);
                    Lit::Bytes(a)
                }
                _ => return Err(()), // bytes beside str
            });
            self.space();
        }
        out.ok_or(())
    }

    fn string(&mut self, raw: bool, bytes: bool) -> R<Lit> {
        let q = self.peek().unwrap();
        let triple = self.s.get(self.i + 1) == Some(&q) && self.s.get(self.i + 2) == Some(&q);
        self.i += if triple { 3 } else { 1 };
        let mut text = String::new();
        loop {
            let c = self.peek().ok_or(())?;
            if c == q && (!triple || (self.s.get(self.i + 1) == Some(&q) && self.s.get(self.i + 2) == Some(&q))) {
                self.i += if triple { 3 } else { 1 };
                break;
            }
            if (c == '\n' || c == '\r') && !triple {
                return Err(());
            }
            self.i += 1;
            if c != '\\' {
                text.push(c);
                continue;
            }
            let n = self.peek().ok_or(())?;
            self.i += 1;
            if raw {
                text.push('\\');
                text.push(n);
                continue;
            }
            let hex = |p: &mut Self, len: usize| -> R<char> {
                let d: String = p.s.get(p.i..p.i + len).ok_or(())?.iter().collect();
                if !d.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(());
                }
                p.i += len;
                char::from_u32(u32::from_str_radix(&d, 16).map_err(drop)?).ok_or(())
            };
            match n {
                '\n' => {}
                '\r' => {
                    if self.peek() == Some('\n') {
                        self.i += 1;
                    }
                }
                '\\' | '\'' | '"' => text.push(n),
                'a' => text.push('\u{7}'),
                'b' => text.push('\u{8}'),
                'f' => text.push('\u{c}'),
                'n' => text.push('\n'),
                'r' => text.push('\r'),
                't' => text.push('\t'),
                'v' => text.push('\u{b}'),
                '0'..='7' => {
                    let mut v = n.to_digit(8).unwrap();
                    for _ in 0..2 {
                        match self.peek().and_then(|c| c.to_digit(8)) {
                            Some(d) => {
                                v = v * 8 + d;
                                self.i += 1;
                            }
                            None => break,
                        }
                    }
                    text.push(char::from_u32(v).ok_or(())?);
                }
                'x' => text.push(hex(self, 2)?),
                'u' if !bytes => text.push(hex(self, 4)?),
                'U' if !bytes => text.push(hex(self, 8)?),
                'N' if !bytes => return Err(()), // named characters: not read here
                other => {
                    text.push('\\');
                    text.push(other);
                }
            }
        }
        if bytes {
            // a bytes literal holds ASCII and escapes; \x80-\xff come through as those chars
            if text.chars().any(|c| c as u32 > 0xff) {
                return Err(());
            }
            return Ok(Lit::Bytes(text.chars().map(|c| c as u8).collect()));
        }
        Ok(Lit::Str(text))
    }

    /// Skips one top-level statement, strings and brackets included, to the start of the next line.
    fn skip_statement(&mut self) {
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '#' => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.i += 1;
                    }
                }
                '\\' => self.i += 2,
                '"' | '\'' => {
                    let raw = self.i > 0 && matches!(self.s[self.i - 1], 'r' | 'R');
                    if self.string(raw, false).is_err() {
                        // an unclosed string runs to the end of the line
                        while self.peek().is_some_and(|c| c != '\n') {
                            self.i += 1;
                        }
                    }
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    self.i += 1;
                }
                ')' | ']' | '}' => {
                    depth = depth.saturating_sub(1);
                    self.i += 1;
                }
                '\n' if depth == 0 => {
                    self.i += 1;
                    return;
                }
                _ => self.i += 1,
            }
        }
    }
}

/// The value of the module-level `name = <literal>`: None when the script has no such line,
/// Some(Err) when its value isn't a plain literal (ast.literal_eval's ValueError).
pub fn assigned(source: &str, name: &str) -> Option<Result<Lit, ()>> {
    let chars: Vec<char> = source.chars().collect();
    let mut p = P { s: &chars, i: 0, depth: 0 };
    while p.i < chars.len() {
        let line = p.i;
        // a statement of the module itself starts in the first column
        if let Some(first) = p.name() {
            let mut targets = vec![first];
            loop {
                p.space();
                if p.peek() == Some('=') && p.s.get(p.i + 1) != Some(&'=') {
                    p.i += 1;
                    p.space();
                    let save = p.i;
                    if let Some(next) = p.name() {
                        p.space();
                        if p.peek() == Some('=') && p.s.get(p.i + 1) != Some(&'=') {
                            targets.push(next);
                            continue;
                        }
                    }
                    p.i = save;
                    if targets.iter().any(|t| t == name) {
                        let value = p.value();
                        p.space();
                        let end = p.peek().is_none_or(|c| matches!(c, '\n' | '\r' | ';'));
                        return Some(value.and_then(|v| if end { Ok(v) } else { Err(()) }));
                    }
                }
                break;
            }
        }
        p.i = line;
        p.skip_statement();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_protons_table() {
        let src = "#!/usr/bin/env python3\nimport os\n\"\"\"fex_application_profiles = 1\n\"\"\"\n\
                   def f():\n    fex_application_profiles = 2\nfex_application_profiles = {\n    \"292030\" : { # Witcher\n        \
                   \"setup*\": {\n            \"X87ReducedPrecision\": \"0\", 'n': 1, \"x\": r'a\\b' 'c',\n        }\n    },\n    1: True,\n}\n";
        let table = assigned(src, "fex_application_profiles").unwrap().unwrap();
        let entry = table.get("292030").unwrap();
        let Lit::Dict(e) = entry else { panic!() };
        let Lit::Dict(inner) = &e[0].1 else { panic!() };
        let strs: Vec<(String, String)> = inner.iter().map(|(k, v)| (k.str(), v.str())).collect();
        assert_eq!(
            strs,
            [("X87ReducedPrecision".into(), "0".into()), ("n".into(), "1".into()), ("x".into(), "a\\bc".into())]
        );
        assert!(table.get("1").is_none());
    }

    #[test]
    fn values_and_failures_like_literal_eval() {
        let v = |s: &str| assigned(&format!("x = {s}\n"), "x").unwrap();
        assert_eq!(v("{1: 'a', 1.0: 'b', True: 'c'}").unwrap().str(), "{1: 'c'}");
        assert_eq!(v("(1,)").unwrap().str(), "(1,)");
        assert_eq!(v("1, -2.5, 0x1F, 1_000, 'a\\x41\\101\\u00e9'").unwrap().str(), "(1, -2.5, 31, 1000, 'aAAé')");
        assert_eq!(v("[None, b'a\\x00']").unwrap().str(), "[None, b'a\\x00']");
        assert_eq!(v("1e16").unwrap().str(), "1e+16");
        for bad in ["{1, 2}", "f'x'", "os.environ", "{'a': 1} | {}", "1 + 2", "'a' b'b'", "[1, 2"] {
            assert!(v(bad).is_err(), "{bad}");
        }
        assert!(assigned("y = 1\nx: dict = {}\n", "x").is_none());
        assert_eq!(assigned("a = x = {'k': 1}\n", "x").unwrap().unwrap().str(), "{'k': 1}");
        assert!(assigned("x == 1\n", "x").is_none());
    }
}
