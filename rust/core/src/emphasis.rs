use serde::{Deserialize, Serialize};

/// A bold, underlined or struck-out stretch of one block. Offsets count UTF-16 units, as the Mac app's do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Emphasis { pub start: i64, pub length: i64, pub bold: bool, pub underline: bool, pub strike: bool }
impl Emphasis { pub fn end(&self) -> i64 { self.start.wrapping_add(self.length) } }

/// One stretch of a block's text that looks the same throughout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run<'a> { pub text: &'a str, pub bold: bool, pub underline: bool, pub strike: bool }

/// In order, inside the text, without overlaps or neighbours that say the same thing.
pub fn tidy(e: &[Emphasis], n: usize) -> Vec<Emphasis> {
    let n = n as i64;
    if e.is_empty() || n == 0 { return vec![] }
    // Nearly always in order already. Then one pass will do, where the general way compares each with all.
    if e.iter().all(|x| x.length >= 0 && x.start >= 0) && e.windows(2).all(|w| w[0].end() <= w[1].start) {
        let mut out: Vec<Emphasis> = vec![];
        for x in e {
            let s = Emphasis { length: x.end().min(n) - x.start, ..*x };
            if s.length <= 0 || !(s.bold || s.underline || s.strike) { continue }
            match out.last_mut() { Some(l) if l.end() == s.start && (l.bold, l.underline, l.strike) == (s.bold, s.underline, s.strike) => l.length += s.length, _ => out.push(s) }
        }
        return out
    }
    let mut c = vec![0, n];
    for x in e { c.push(x.start.clamp(0, n)); c.push(x.end().clamp(0, n)) }
    c.sort_unstable(); c.dedup();
    let mut out: Vec<Emphasis> = vec![];
    for w in c.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mut s = Emphasis { start: a, length: b - a, ..Default::default() };
        for x in e.iter().filter(|x| x.start <= a && x.end() >= b) { s.bold |= x.bold; s.underline |= x.underline; s.strike |= x.strike }
        if !(s.bold || s.underline || s.strike) { continue }
        match out.last_mut() {
            Some(l) if l.end() == a && (l.bold, l.underline, l.strike) == (s.bold, s.underline, s.strike) => l.length += b - a,
            _ => out.push(s),
        }
    }
    out
}

/// The byte offset of a UTF-16 offset. One that falls inside a character moves to its end.
pub fn byte_at(t: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in t.char_indices() { if n >= units { return i } n += c.len_utf16() }
    t.len()
}
pub fn units_at(t: &str, byte: usize) -> usize { crate::utf16_len(&t[..byte]) }

pub fn runs<'a>(t: &'a str, e: &[Emphasis]) -> Vec<Run<'a>> {
    let e = tidy(e, crate::utf16_len(t));
    if e.is_empty() { return vec![Run { text: t, bold: false, underline: false, strike: false }] }
    // Each search starts where the last one ended, so a long text is walked once.
    let (mut o, mut at, mut place) = (vec![], 0, (0, 0));
    let mut byte = |units: i64| { let (b, u) = place; place = (b + byte_at(&t[b..], (units as usize).saturating_sub(u)), 0); place.1 = u + units_at(&t[b..], place.0 - b); place.0 };
    let mut add = |end: usize, b, u, s| if end > at { o.push(Run { text: &t[at..end], bold: b, underline: u, strike: s }); at = end };
    for x in &e { add(byte(x.start), false, false, false); add(byte(x.end()), x.bold, x.underline, x.strike) }
    add(t.len(), false, false, false);
    o
}

/// Carries emphasis through text clean-up as private-use marks, which are taken out again at the end.
pub mod marked {
    use super::*;
    pub const BOLD_ON: char = '\u{E100}'; pub const BOLD_OFF: char = '\u{E101}';
    pub const LINE_ON: char = '\u{E102}'; pub const LINE_OFF: char = '\u{E103}';
    pub const STRIKE_ON: char = '\u{E104}'; pub const STRIKE_OFF: char = '\u{E105}';
    pub fn wrap(t: &str, bold: bool, underline: bool, strike: bool) -> String {
        if !(bold || underline || strike) || t.is_empty() { return t.to_string() }
        let mut o = String::new();
        if bold { o.push(BOLD_ON) } if underline { o.push(LINE_ON) } if strike { o.push(STRIKE_ON) }
        o.push_str(t);
        if strike { o.push(STRIKE_OFF) } if underline { o.push(LINE_OFF) } if bold { o.push(BOLD_OFF) }
        o
    }
    pub fn strip(t: &str) -> String { t.chars().filter(|c| !(BOLD_ON..=STRIKE_OFF).contains(c)).collect() }
    pub fn read(t: &str) -> (String, Vec<Emphasis>) {
        let (mut out, mut at, mut now, mut e) = (String::new(), 0i64, Emphasis::default(), Vec::<Emphasis>::new());
        for c in t.chars() {
            match c {
                BOLD_ON => now.bold = true, BOLD_OFF => now.bold = false,
                LINE_ON => now.underline = true, LINE_OFF => now.underline = false,
                STRIKE_ON => now.strike = true, STRIKE_OFF => now.strike = false,
                _ => {
                    let n = c.len_utf16() as i64;
                    if now.bold || now.underline || now.strike {
                        match e.last_mut() { Some(l) if l.end() == at && Emphasis { start: 0, length: 0, ..*l } == now => l.length += n, _ => e.push(Emphasis { start: at, length: n, ..now }) }
                    }
                    out.push(c); at += n;
                }
            }
        }
        let e = tidy(&e, at as usize);
        (out, e)
    }
}
