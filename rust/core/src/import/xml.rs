//! A small XML reader, so that both apps read a file the same way and a damaged one is refused instead of bringing the app down.
//! It expands no entities of the file's own and opens nothing outside it.
use std::{borrow::Cow, collections::{BTreeMap, HashMap}};

pub type Attrs<'a> = BTreeMap<Cow<'a, str>, Cow<'a, str>>;
pub trait Handler {
    fn start(&mut self, name: &str, a: &Attrs);
    fn text(&mut self, t: &str);
    fn end(&mut self, name: &str);
}

fn space(c: u8) -> bool { matches!(c, b' ' | b'\n' | b'\r' | b'\t') }

struct Cursor<'a> { d: &'a [u8], i: usize }
impl<'a> Cursor<'a> {
    fn has(&self, s: &str) -> bool { self.d[self.i..].starts_with(s.as_bytes()) }
    fn peek(&self) -> Option<u8> { self.d.get(self.i).copied() }
    fn take(&mut self, c: u8) -> bool { let y = self.peek() == Some(c); self.i += y as usize; y }
    fn spaces(&mut self) { while self.peek().is_some_and(space) { self.i += 1 } }
    fn skip_past(&mut self, s: &str) -> bool {
        match self.d[self.i..].windows(s.len()).position(|w| w == s.as_bytes()) { Some(n) => { self.i += n + s.len(); true } None => false }
    }
    fn name(&mut self) -> Option<Cow<'a, str>> {
        let a = self.i;
        while self.peek().is_some_and(|c| !space(c) && !b"<>/='\"&".contains(&c)) { self.i += 1 }
        (self.i > a).then(|| String::from_utf8_lossy(&self.d[a..self.i]))
    }
    /// Text up to `stop`, with entities read. Borrowed when there is nothing to change.
    fn value(&mut self, stop: u8) -> Option<Cow<'a, str>> {
        let a = self.i;
        while self.peek().is_some_and(|c| c != stop && !matches!(c, b'\r' | b'<' | b'&')) { self.i += 1 }
        if self.peek().map_or(true, |c| c == stop) { return Some(String::from_utf8_lossy(&self.d[a..self.i])) }
        let mut o = self.d[a..self.i].to_vec();
        while let Some(c) = self.peek().filter(|c| *c != stop) {
            self.i += 1;
            match c {
                b'\r' => if self.peek() != Some(b'\n') { o.push(b'\n') },
                b'<' => return None,
                b'&' => {
                    let rest = &self.d[self.i..]; let n = rest.iter().take(11).position(|c| *c == b';')?;
                    let k = std::str::from_utf8(&rest[..n]).ok()?; self.i += n + 1;
                    o.push(match k {
                        "amp" => b'&', "lt" => b'<', "gt" => b'>', "quot" => b'"', "apos" => b'\'',
                        _ => {
                            let k = k.strip_prefix('#')?;
                            let v = match k.strip_prefix('x') { Some(h) => u32::from_str_radix(h, 16), None => k.parse() }.ok()?;
                            let c = char::from_u32(v).filter(|c| *c >= ' ' || matches!(c, '\n' | '\t' | '\r'))?;
                            o.extend(c.encode_utf8(&mut [0; 4]).as_bytes()); continue
                        }
                    })
                }
                _ => o.push(c),
            }
        }
        Some(String::from_utf8(o).map_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned(), |s| s).into())
    }
}

fn renamed<'a>(p: &HashMap<String, &str>, s: Cow<'a, str>) -> Cow<'a, str> {
    if p.is_empty() { return s }
    let (a, b) = s.split_once(':').unwrap_or(("", &s));
    p.get(a).map(|x| format!("{x}:{b}").into()).unwrap_or(s)
}

/// False when the file is not well formed. `known` gives a namespace, by part of its address, the prefix the reader expects.
pub fn read(d: &[u8], known: &[(&str, &'static str)], h: &mut impl Handler) -> bool {
    let wide = match d { [0xFF, 0xFE, ..] => Some(false), [0xFE, 0xFF, ..] => Some(true), _ => None };
    if let Some(big) = wide {
        let u = d[2..].chunks_exact(2).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) });
        return char::decode_utf16(u).collect::<Result<String, _>>().is_ok_and(|s| elements(s.as_bytes(), known, h).is_some())
    }
    elements(d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(d), known, h).is_some()
}
fn elements(d: &[u8], known: &[(&str, &'static str)], h: &mut impl Handler) -> Option<()> {
    let mut c = Cursor { d, i: 0 };
    let (mut open, mut prefixes, mut seen): (Vec<Cow<str>>, HashMap<String, &str>, bool) = (vec![], HashMap::new(), false);
    while let Some(b) = c.peek() {
        if b != b'<' {
            if open.is_empty() { if !space(b) { return None } c.i += 1; continue }
            h.text(&c.value(b'<')?); continue
        }
        if c.has("<!--") { c.i += 4; if !c.skip_past("-->") { return None } continue }
        if c.has("<![CDATA[") {
            c.i += 9; let a = c.i;
            if open.is_empty() || !c.skip_past("]]>") { return None }
            h.text(&String::from_utf8_lossy(&d[a..c.i - 3])); continue
        }
        if c.has("<?") { if !c.skip_past("?>") { return None } continue }
        if c.has("<!") {
            if !open.is_empty() || seen { return None }
            let mut depth = 0i64;
            while let Some(b) = c.peek() { c.i += 1; match b { b'[' => depth += 1, b']' => depth -= 1, b'>' if depth <= 0 => break, _ => {} } }
            continue
        }
        if c.has("</") {
            c.i += 2;
            let e = c.name()?;
            if open.last() != Some(&e) { return None }
            c.spaces();
            if !c.take(b'>') { return None }
            open.pop(); h.end(&renamed(&prefixes, e)); continue
        }
        c.i += 1;
        let e = c.name()?;
        if open.is_empty() && seen || open.len() >= 512 { return None }
        let (mut a, mut closed) = (Attrs::new(), false);
        loop {
            c.spaces();
            if c.take(b'>') { break }
            if c.take(b'/') { if !c.take(b'>') { return None } closed = true; break }
            let k = c.name()?;
            c.spaces(); if !c.take(b'=') { return None } c.spaces();
            let q = c.peek().filter(|q| matches!(q, b'"' | b'\''))?; c.i += 1;
            let v = c.value(q)?;
            if !c.take(q) || a.contains_key(&k) { return None }
            if k.starts_with("xmlns") {
                if let Some(w) = known.iter().find(|w| v.contains(w.0)) { let p: String = k.chars().skip(6).collect(); if p != w.1 { prefixes.insert(p, w.1); } }
            }
            a.insert(k, v);
        }
        seen = true;
        if !prefixes.is_empty() { let mut m = Attrs::new(); for (k, v) in a { m.entry(renamed(&prefixes, k)).or_insert(v); } a = m }
        let m = renamed(&prefixes, e.clone());
        h.start(&m, &a);
        if closed { h.end(&m) } else { open.push(e) }
    }
    (seen && open.is_empty()).then_some(())
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"),
            '\n' | '\t' => o.push(c), '\0'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => o.push(c),
        }
    }
    o
}
