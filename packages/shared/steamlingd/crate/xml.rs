// A small XML tree with Python ElementTree's model and output: elements with ordered attributes,
// text (before the first child) and tail (after the element), comments and processing
// instructions dropped as ElementTree's parser drops them. indent() and tostring() write what
// ET.indent and ET.tostring(encoding="unicode") write, so config files the Python tools used to
// rewrite come out byte for byte the same.

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub text: Option<String>,
    pub tail: Option<String>,
    pub children: Vec<Element>,
}

impl Element {
    pub fn new(tag: &str) -> Element {
        Element { tag: tag.to_string(), ..Default::default() }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, name: &str, value: &str) {
        match self.attrs.iter_mut().find(|(k, _)| k == name) {
            Some(a) => a.1 = value.to_string(),
            None => self.attrs.push((name.to_string(), value.to_string())),
        }
    }

    /// The first direct child with this tag (ET's find with a plain tag).
    pub fn find(&self, tag: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.tag == tag)
    }

    /// findtext: the child's text, "" for a child without text, None without the child.
    pub fn findtext(&self, tag: &str) -> Option<&str> {
        self.find(tag).map(|c| c.text.as_deref().unwrap_or(""))
    }

    /// Every element with this tag, this one included, in document order (ET's iter).
    pub fn iter<'a>(&'a self, tag: &'a str, out: &mut Vec<&'a Element>) {
        if self.tag == tag {
            out.push(self);
        }
        for c in &self.children {
            c.iter(tag, out);
        }
    }
}

fn entity(name: &str) -> Option<String> {
    Some(match name {
        "lt" => "<".into(),
        "gt" => ">".into(),
        "amp" => "&".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        _ => {
            let code = if let Some(hex) = name.strip_prefix("#x") {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                name.strip_prefix('#')?.parse().ok()?
            };
            char::from_u32(code).filter(|&c| is_xml_char(c))?.to_string()
        }
    })
}

/// XML's Char production: no control characters but tab and line ends, no U+FFFE or U+FFFF.
fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// Text with its references resolved.
pub fn unescape(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let end = rest[i..].find(';').ok_or("undefined entity")?;
        let name = &rest[i + 1..i + end];
        out.push_str(&entity(name).ok_or_else(|| {
            if name.starts_with('#') {
                "reference to invalid character number".to_string()
            } else {
                format!("undefined entity &{name};")
            }
        })?);
        rest = &rest[i + end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':') || c as u32 > 0x7f
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.s[self.pos..]
    }

    fn err<T>(&self, what: &str) -> Result<T, String> {
        let line = self.s[..self.pos].matches('\n').count() + 1;
        let col = self.pos - self.s[..self.pos].rfind('\n').map_or(0, |i| i + 1);
        Err(format!("{what}: line {line}, column {col}"))
    }

    fn skip_ws(&mut self) {
        let n = self.rest().len() - self.rest().trim_start_matches([' ', '\t', '\n', '\r']).len();
        self.pos += n;
    }

    fn name(&mut self) -> Result<String, String> {
        let n: usize = self.rest().chars().take_while(|&c| is_name_char(c)).map(char::len_utf8).sum();
        if n == 0 {
            return self.err("not well-formed (invalid token)");
        }
        let name = self.rest()[..n].to_string();
        self.pos += n;
        Ok(name)
    }

    fn between_elements(&mut self) -> Result<(), String> {
        loop {
            self.skip_ws();
            if !self.skip_misc()? {
                return Ok(());
            }
        }
    }

    /// Skips a comment, processing instruction or doctype at pos; false if none is there.
    fn skip_misc(&mut self) -> Result<bool, String> {
        for (open, close) in [("<!--", "-->"), ("<?", "?>")] {
            if self.rest().starts_with(open) {
                match self.rest()[open.len()..].find(close) {
                    Some(i) => self.pos += open.len() + i + close.len(),
                    None => return self.err("unclosed token"),
                }
                return Ok(true);
            }
        }
        if self.rest().starts_with("<!DOCTYPE") {
            // No internal subset in any file this reads; up to the closing bracket or '>'.
            let end =
                if let Some(b) = self.rest().find('[').filter(|&b| b < self.rest().find('>').unwrap_or(usize::MAX)) {
                    self.rest()[b..].find("]>").map(|e| b + e + 2)
                } else {
                    self.rest().find('>').map(|e| e + 1)
                };
            match end {
                Some(e) => self.pos += e,
                None => return self.err("unclosed token"),
            }
            return Ok(true);
        }
        Ok(false)
    }

    fn element(&mut self) -> Result<Element, String> {
        self.pos += 1; // '<'
        let mut el = Element::new(&self.name()?);
        loop {
            self.skip_ws();
            if self.rest().starts_with("/>") {
                self.pos += 2;
                return Ok(el);
            }
            if self.rest().starts_with('>') {
                self.pos += 1;
                break;
            }
            let attr = self.name()?;
            self.skip_ws();
            if !self.rest().starts_with('=') {
                return self.err("not well-formed (invalid token)");
            }
            self.pos += 1;
            self.skip_ws();
            let q = match self.rest().chars().next() {
                Some(q @ ('"' | '\'')) => q,
                _ => return self.err("not well-formed (invalid token)"),
            };
            self.pos += 1;
            let Some(end) = self.rest().find(q) else { return self.err("unclosed token") };
            // Attribute-value normalization: each whitespace character becomes a space.
            let raw = self.rest()[..end].replace(['\t', '\n'], " ");
            self.pos += end + 1;
            if el.get(&attr).is_some() {
                return self.err("duplicate attribute");
            }
            el.attrs.push((attr, unescape(&raw)?));
        }
        // Content: text, children, CDATA; the text before the first child is the element's
        // text, after a child that child's tail.
        let mut buf = String::new();
        loop {
            let r = self.rest();
            if r.is_empty() {
                return self.err("no element found");
            }
            if r.starts_with("</") {
                self.pos += 2;
                let name = self.name()?;
                if name != el.tag {
                    return self.err("mismatched tag");
                }
                self.skip_ws();
                if !self.rest().starts_with('>') {
                    return self.err("not well-formed (invalid token)");
                }
                self.pos += 1;
                flush(&mut el, &mut buf);
                return Ok(el);
            }
            if r.starts_with("<![CDATA[") {
                let Some(end) = r.find("]]>") else { return self.err("unclosed CDATA section") };
                buf.push_str(&r[9..end]);
                self.pos += end + 3;
                continue;
            }
            let tag = r.starts_with('<');
            if self.skip_misc()? {
                continue;
            }
            if tag {
                flush(&mut el, &mut buf);
                let child = self.element()?;
                el.children.push(child);
                continue;
            }
            let r = self.rest();
            let end = r.find('<').unwrap_or(r.len());
            let text = unescape(&r[..end]).or_else(|e| self.err(&e))?;
            buf.push_str(&text);
            self.pos += end;
        }
    }
}

/// Text read so far goes to the element's text, or the last child's tail.
fn flush(el: &mut Element, buf: &mut String) {
    if buf.is_empty() {
        return;
    }
    let slot = match el.children.last_mut() {
        Some(c) => &mut c.tail,
        None => &mut el.text,
    };
    slot.get_or_insert_with(String::new).push_str(buf);
    buf.clear();
}

/// ET.fromstring: the root element; line ends normalized to \n first, as the parser does.
pub fn parse(data: &str) -> Result<Element, String> {
    document(data, None)
}

/// ES-DE can put a separate emulator choice before the game list.
pub fn gamelist(data: &str) -> Result<Element, String> {
    document(data, Some("alternativeEmulator"))
}

fn document(data: &str, header: Option<&str>) -> Result<Element, String> {
    let norm = data.replace("\r\n", "\n").replace('\r', "\n");
    let mut p = Parser { s: norm.trim_start_matches('\u{feff}'), pos: 0 };
    // expat refuses a character XML doesn't allow anywhere in the document
    if let Some((at, _)) = p.s.char_indices().find(|&(_, c)| !is_xml_char(c)) {
        p.pos = at;
        return p.err("not well-formed (invalid token)");
    }
    p.between_elements()?;
    if !p.rest().starts_with('<') {
        return if p.rest().is_empty() { p.err("no element found") } else { p.err("syntax error") };
    }
    let mut root = p.element()?;
    if header == Some(root.tag.as_str()) {
        p.between_elements()?;
        if !p.rest().starts_with('<') {
            return p.err("expected gameList after alternativeEmulator");
        }
        root = p.element()?;
        if root.tag != "gameList" {
            return p.err("expected gameList after alternativeEmulator");
        }
    }
    p.between_elements()?;
    if !p.rest().is_empty() {
        return p.err("junk after document element");
    }
    Ok(root)
}

/// A string as it's written in an attribute, which is also right between tags.
pub fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    escape_attr(s, &mut out);
    out
}

fn escape_text(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

fn escape_attr(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#09;"),
            _ => out.push(c),
        }
    }
}

fn write(el: &Element, out: &mut String) {
    out.push('<');
    out.push_str(&el.tag);
    for (k, v) in &el.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        escape_attr(v, out);
        out.push('"');
    }
    let text = el.text.as_deref().unwrap_or("");
    if !text.is_empty() || !el.children.is_empty() {
        out.push('>');
        escape_text(text, out);
        for c in &el.children {
            write(c, out);
        }
        out.push_str("</");
        out.push_str(&el.tag);
        out.push('>');
    } else {
        out.push_str(" />");
    }
    if let Some(tail) = &el.tail {
        escape_text(tail, out);
    }
}

/// ET.tostring(el, encoding="unicode").
pub fn tostring(el: &Element) -> String {
    let mut out = String::new();
    write(el, &mut out);
    out
}

/// ET.indent(el, space): whitespace-only text and tails become a newline and one `space` per level.
pub fn indent(el: &mut Element, space: &str) {
    fn children(el: &mut Element, level: usize, space: &str) {
        let own = format!("\n{}", space.repeat(level));
        let child = format!("\n{}", space.repeat(level + 1));
        if el.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            el.text = Some(child.clone());
        }
        for c in el.children.iter_mut() {
            if !c.children.is_empty() {
                children(c, level + 1, space);
            }
            if c.tail.as_deref().is_none_or(|t| t.trim().is_empty()) {
                c.tail = Some(child.clone());
            }
        }
        if let Some(last) = el.children.last_mut() {
            if last.tail.as_deref().is_none_or(|t| t.trim().is_empty()) {
                last.tail = Some(own);
            }
        }
    }
    if !el.children.is_empty() {
        children(el, 0, space);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_like_elementtree() {
        let doc = "<?xml version=\"1.0\"?>\r\n<!-- c --><gameList>\n <game id='1'><path>./a&amp;b.sfc</path><name>A <!--x-->B</name>\
                   <favorite>true</favorite><desc><![CDATA[x < y]]></desc></game>\n <game><name>&#233;&#x41;</name></game>\n</gameList>\n";
        let root = parse(doc).unwrap();
        let mut games = Vec::new();
        root.iter("game", &mut games);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].get("id"), Some("1"));
        assert_eq!(games[0].findtext("path"), Some("./a&b.sfc"));
        assert_eq!(games[0].findtext("name"), Some("A B"));
        assert_eq!(games[0].findtext("desc"), Some("x < y"));
        assert_eq!(games[1].findtext("name"), Some("éA"));
        assert_eq!(games[1].findtext("favorite"), None);
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>&nope;</a>").is_err());
        assert!(parse("").is_err());
        assert!(parse("<a>\u{1c}</a>").is_err() && parse("<a b=\"\u{1}\"/>").is_err() && parse("<a>&#1;</a>").is_err());
        assert!(parse("<a>\t&#x10FFFF;\u{e000}</a>").is_ok());
    }

    #[test]
    fn writes_like_elementtree() {
        // ET.indent(root, space="    "); ET.tostring(root, encoding="unicode")
        let mut root = parse("<content><Graphic><VSync>0</VSync><api /></Graphic>\
                              <GamePaths><Entry>a</Entry><Entry>b&lt;</Entry></GamePaths><x a=\"1&quot;\n\"/></content>").unwrap();
        indent(&mut root, "    ");
        assert_eq!(tostring(&root), "<content>\n    <Graphic>\n        <VSync>0</VSync>\n        <api />\n    </Graphic>\n    \
            <GamePaths>\n        <Entry>a</Entry>\n        <Entry>b&lt;</Entry>\n    </GamePaths>\n    <x a=\"1&quot; \" />\n</content>");
    }
}
