// A small backtracking regex with Python's re.search semantics, for the patterns steamling's own
// seed policies use: literals, ., \d \w \s and their negations, classes [..], groups (..) and
// (?:..), alternation, lookahead (?=..) and (?!..), the quantifiers * + ? {m,n} and their lazy
// forms, and the anchors ^ and $. Anything else is an error, so a policy with an unsupported
// pattern fails loudly instead of matching the wrong keys.

#[derive(Debug, Clone)]
enum Node {
    Char(char),
    Any,
    Class(Vec<(char, char)>, bool), // ranges, negated
    Digit(bool),
    Word(bool),
    Space(bool),
    Start,
    End,
    Group(Vec<Vec<Node>>),                 // alternatives
    Look(Vec<Vec<Node>>, bool),            // alternatives, negative
    Repeat(Box<Node>, usize, usize, bool), // min, max, lazy
}

pub struct Regex {
    alts: Vec<Vec<Node>>,
}

struct Parser<'a> {
    c: Vec<char>,
    i: usize,
    src: &'a str,
}

impl Parser<'_> {
    fn err<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{what} at position {} in {:?}", self.i, self.src))
    }

    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn alts(&mut self) -> Result<Vec<Vec<Node>>, String> {
        let mut alts = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.i += 1;
            alts.push(self.seq()?);
        }
        Ok(alts)
    }

    fn seq(&mut self) -> Result<Vec<Node>, String> {
        let mut seq = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == '|' || ch == ')' {
                break;
            }
            let atom = self.atom()?;
            seq.push(self.quantified(atom)?);
        }
        Ok(seq)
    }

    /// The {m,n} here: both numbers and where it closes. Without that form a { only means itself.
    fn counted(&self) -> Option<(usize, usize, usize)> {
        let open = self.i + 1;
        let close = open + self.c.get(open..)?.iter().position(|c| !(c.is_ascii_digit() || *c == ','))?;
        let body: String = self.c[open..close].iter().collect();
        if self.c[close] != '}' || body.is_empty() || body.matches(',').count() > 1 {
            return None;
        }
        let number = |text: &str, none| if text.is_empty() { Some(none) } else { text.parse().ok() };
        let (min, max) = body.split_once(',').unwrap_or((&body, &body));
        Some((number(min, 0)?, number(max, usize::MAX)?, close))
    }

    fn quantified(&mut self, atom: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                let Some((min, max, close)) = self.counted() else { return Ok(atom) };
                if max < min {
                    return self.err("min repeat greater than max repeat");
                }
                self.i = close;
                (min, max)
            }
            _ => return Ok(atom),
        };
        if matches!(atom, Node::Start | Node::End | Node::Look(..)) {
            return self.err("nothing to repeat");
        }
        self.i += 1;
        let lazy = self.peek() == Some('?');
        if lazy {
            self.i += 1;
        }
        if self.peek() == Some('{') && self.counted().is_some() {
            return self.err("multiple repeat");
        }
        Ok(Node::Repeat(Box::new(atom), min, max, lazy))
    }

    fn escape(&mut self) -> Result<Node, String> {
        let Some(e) = self.peek() else { return self.err("bad escape (end of pattern)") };
        self.i += 1;
        Ok(match e {
            'd' => Node::Digit(false),
            'D' => Node::Digit(true),
            'w' => Node::Word(false),
            'W' => Node::Word(true),
            's' => Node::Space(false),
            'S' => Node::Space(true),
            'n' => Node::Char('\n'),
            't' => Node::Char('\t'),
            c if !c.is_alphanumeric() => Node::Char(c),
            _ => return self.err("unsupported escape"),
        })
    }

    fn class(&mut self) -> Result<Node, String> {
        let negated = self.peek() == Some('^');
        if negated {
            self.i += 1;
        }
        let mut ranges = Vec::new();
        let mut first = true;
        loop {
            let Some(c) = self.peek() else { return self.err("unterminated character set") };
            self.i += 1;
            if c == ']' && !first {
                break;
            }
            first = false;
            let lo = if c == '\\' {
                let Some(e) = self.peek() else { return self.err("bad escape") };
                self.i += 1;
                match e {
                    'd' => {
                        ranges.push(('0', '9'));
                        continue;
                    }
                    'n' => '\n',
                    't' => '\t',
                    c if !c.is_alphanumeric() => c,
                    _ => return self.err("unsupported class escape"),
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.c.get(self.i + 1).is_some_and(|&n| n != ']') {
                let hi = self.c[self.i + 1];
                if hi == '\\' || hi < lo {
                    return self.err("unsupported character range");
                }
                self.i += 2;
                ranges.push((lo, hi));
            } else {
                ranges.push((lo, lo));
            }
        }
        Ok(Node::Class(ranges, negated))
    }

    fn atom(&mut self) -> Result<Node, String> {
        let c = self.peek().unwrap();
        if c == '{' && self.counted().is_some() {
            return self.err("nothing to repeat");
        }
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '\\' => self.escape()?,
            '[' => self.class()?,
            '(' => {
                let kind = if self.peek() == Some('?') {
                    let k = self.c.get(self.i + 1).copied();
                    self.i += 2;
                    match k {
                        Some(':') => 0,
                        Some('=') => 1,
                        Some('!') => 2,
                        _ => return self.err("unsupported group"),
                    }
                } else {
                    0
                };
                let alts = self.alts()?;
                if self.peek() != Some(')') {
                    return self.err("missing )");
                }
                self.i += 1;
                match kind {
                    0 => Node::Group(alts),
                    k => Node::Look(alts, k == 2),
                }
            }
            '*' | '+' | '?' => return self.err("nothing to repeat"),
            ')' => return self.err("unbalanced parenthesis"),
            c => Node::Char(c),
        })
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Python's str.isspace, which also counts the separator controls 0x1c-0x1f.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn one(n: &Node, c: char) -> bool {
    match n {
        Node::Char(x) => *x == c,
        Node::Any => c != '\n',
        Node::Class(r, neg) => r.iter().any(|&(lo, hi)| lo <= c && c <= hi) != *neg,
        Node::Digit(neg) => c.is_ascii_digit() != *neg,
        Node::Word(neg) => is_word(c) != *neg,
        Node::Space(neg) => is_space(c) != *neg,
        _ => false,
    }
}

/// Matches seq[k..] at s[i..], then the continuation; the end position on success.
fn m(seq: &[Node], k: usize, s: &[char], i: usize, cont: &mut dyn FnMut(usize) -> bool) -> bool {
    let Some(node) = seq.get(k) else { return cont(i) };
    match node {
        Node::Start => i == 0 && m(seq, k + 1, s, i, cont),
        Node::End => (i == s.len() || (i + 1 == s.len() && s[i] == '\n')) && m(seq, k + 1, s, i, cont),
        Node::Group(alts) => alts.iter().any(|alt| m(alt, 0, s, i, &mut |j| m(seq, k + 1, s, j, cont))),
        Node::Look(alts, neg) => {
            let found = alts.iter().any(|alt| m(alt, 0, s, i, &mut |_| true));
            found != *neg && m(seq, k + 1, s, i, cont)
        }
        Node::Repeat(inner, min, max, lazy) => rep(inner, *min, *max, *lazy, 0, seq, k, s, i, cont),
        n => i < s.len() && one(n, s[i]) && m(seq, k + 1, s, i + 1, cont),
    }
}

#[allow(clippy::too_many_arguments)]
fn rep(
    inner: &Node,
    min: usize,
    max: usize,
    lazy: bool,
    done: usize,
    seq: &[Node],
    k: usize,
    s: &[char],
    i: usize,
    cont: &mut dyn FnMut(usize) -> bool,
) -> bool {
    let more = |cont: &mut dyn FnMut(usize) -> bool| {
        done < max
            && m(std::slice::from_ref(inner), 0, s, i, &mut |j| {
                if j != i {
                    rep(inner, min, max, lazy, done + 1, seq, k, s, j, cont)
                } else {
                    // An empty step could be made any number of times, so it's enough for the least
                    // there have to be, and trying more of them would never end.
                    done < min && m(seq, k + 1, s, i, cont)
                }
            })
    };
    let stop = done >= min;
    // Both arms try the same two things; which one first is what lazy means.
    #[allow(clippy::if_same_then_else)]
    if lazy {
        (stop && m(seq, k + 1, s, i, cont)) || more(cont)
    } else {
        more(cont) || (stop && m(seq, k + 1, s, i, cont))
    }
}

impl Regex {
    pub fn new(pattern: &str) -> Result<Regex, String> {
        let mut p = Parser { c: pattern.chars().collect(), i: 0, src: pattern };
        let alts = p.alts()?;
        if p.i != p.c.len() {
            return p.err("unbalanced parenthesis");
        }
        Ok(Regex { alts })
    }

    /// re.search: a match starting anywhere.
    pub fn search(&self, text: &str) -> bool {
        let s: Vec<char> = text.chars().collect();
        (0..=s.len()).any(|i| self.alts.iter().any(|alt| m(alt, 0, &s, i, &mut |_| true)))
    }
}

/// fnmatch.fnmatchcase: * and ? match anything (slashes too), [seq] and [!seq] a set.
pub fn fnmatch(name: &str, pat: &str) -> bool {
    fn go(n: &[char], p: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| go(&n[i..], &p[1..])),
            Some('?') => !n.is_empty() && go(&n[1..], &p[1..]),
            Some('[') => {
                // a set; an unclosed [ is a literal, as in fnmatch
                let mut j = 1;
                if p.get(j) == Some(&'!') {
                    j += 1;
                }
                if p.get(j) == Some(&']') {
                    j += 1;
                }
                while j < p.len() && p[j] != ']' {
                    j += 1;
                }
                if j >= p.len() {
                    return !n.is_empty() && n[0] == '[' && go(&n[1..], &p[1..]);
                }
                let Some(&c) = n.first() else { return false };
                let body = &p[1..j];
                let (neg, body) = match body.first() {
                    Some('!') => (true, &body[1..]),
                    _ => (false, body),
                };
                let mut hit = false;
                let mut x = 0;
                while x < body.len() {
                    if x + 2 < body.len() && body[x + 1] == '-' {
                        hit |= body[x] <= c && c <= body[x + 2];
                        x += 3;
                    } else {
                        hit |= body[x] == c;
                        x += 1;
                    }
                }
                hit != neg && go(&n[1..], &p[j + 1..])
            }
            Some(&c) => n.first() == Some(&c) && go(&n[1..], &p[1..]),
        }
    }
    go(&name.chars().collect::<Vec<_>>(), &pat.chars().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(p: &str, t: &str) -> bool {
        Regex::new(p).unwrap().search(t)
    }

    #[test]
    fn the_policy_patterns() {
        assert!(s(r"^input_player\d+_(btn|axis|key|mbtn)_", "input_player12_btn_a"));
        assert!(!s(r"^input_player\d+_(btn|axis|key|mbtn)_", "input_player_btn_a"));
        assert!(!s(r"^input_player\d+_(btn|axis|key|mbtn)_", "xinput_player1_btn_a"));
        assert!(s(r"^audio_(volume|mixer_volume)", "audio_mixer_volume"));
        assert!(s(r"^video_(window|fullscreen_x|fullscreen_y)", "video_window_save_positions"));
        assert!(s(r"^Folders/(?!Bios$)", "Folders/Games"));
        assert!(!s(r"^Folders/(?!Bios$)", "Folders/Bios"));
        assert!(s(r"^Folders/(?!Bios$)", "Folders/Bios2"));
    }

    #[test]
    fn the_rest_of_the_subset() {
        assert!(s("a.c", "xxabcxx") && !s("^a.c$", "xabc"));
        assert!(s("^ab*c$", "ac") && s("^ab+?c$", "abbc") && !s("^ab+c$", "ac"));
        assert!(s("^a{2,3}$", "aaa") && !s("^a{2,3}$", "aaaa") && s("^a{2}$", "aa"));
        assert!(s("^[a-c_]+$", "ab_c") && !s("^[^a-c]$", "b") && s(r"^[\d.]+$", "1.25"));
        assert!(s("^(?:x|yz)+$", "xyzx") && s("(?=foo)f", "afoo") && s(r"\w+\s\S", "ab c"));
        assert!(s("x$", "abx\n"));
        assert!(s("^a{b{2}$", "a{bb") && !s("a{b{2}", "ab") && s("^a{}$", "a{}") && s("^a{,2}$", ""));
        assert!(s("^(?:)+$", "") && s("^(a?){3}$", "a") && s("(){2}b", "ab"));
        assert!(Regex::new(r"[\b]").is_err() && Regex::new(r"[a-\d]").is_err() && Regex::new("[b-a]").is_err());
        assert!(Regex::new("{2}").is_err() && Regex::new("a{2}{3}").is_err() && Regex::new("a{3,2}").is_err());
        assert!(Regex::new("a(b").is_err() && Regex::new("*a").is_err() && Regex::new(r"\q").is_err());
    }

    #[test]
    fn globs_like_fnmatchcase() {
        assert!(fnmatch("MemoryCards/Slot1", "MemoryCards/*"));
        assert!(fnmatch("SPU2/Output/StandardVolume", "SPU2/Output/*Volume"));
        assert!(fnmatch("window_x", "window_*") && !fnmatch("Window_x", "window_*"));
        assert!(fnmatch("a/b/c", "a*c") && fnmatch("ab", "a?") && !fnmatch("a", "a?"));
        assert!(fnmatch("pad1", "pad[0-9]") && fnmatch("padx", "pad[!0-9]") && fnmatch("a[b", "a[b"));
    }
}
