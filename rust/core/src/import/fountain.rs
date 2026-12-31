//! Reads and writes Fountain, with Hekaya's Arabic additions, so scripts move freely between the two.
use super::{ends, starts};
use crate::emphasis::marked as marks;
use crate::text::{self, count, key, trim, trim_set, Cue, Heading};
use crate::{Block, Kind, SceneMeta, Script, TitlePage};
use regex_lite::Regex;
use std::{borrow::Cow, collections::HashSet, sync::OnceLock};

pub const TITLE_KEYS: [&str; 17] = ["title", "العنوان", "format", "النوع", "source", "المصدر", "draft", "مسوده", "المسوده", "draft date", "date", "تاريخ", "التاريخ", "تاريخ المسوده", "contact", "تواصل", "بيانات الاتصال"];
const AUTHOR_KEYS: [&str; 6] = ["author", "authors", "سيناريو", "كتابه", "تاليف", "سيناريو وحوار"];
const OTHER_KEYS: [&str; 6] = ["credit", "copyright", "notes", "direction", "ملاحظات", "حقوق النشر"];
fn field<'a>(t: &'a mut TitlePage, k: &str) -> Option<&'a mut String> {
    Some(match TITLE_KEYS.iter().position(|x| *x == k)? { 0 | 1 => &mut t.title, 2 | 3 => &mut t.format, 4 | 5 => &mut t.based_on, 6..=8 => &mut t.draft, 9..=13 => &mut t.date, _ => &mut t.contact })
}
fn key_value(l: &str) -> Option<(String, &str)> {
    let (k, v) = l.split_once(':')?; let k = trim(&key(k)).to_string();
    [&TITLE_KEYS[..], &AUTHOR_KEYS, &OTHER_KEYS].iter().any(|x| x.contains(&k.as_str())).then(|| (k, trim(v)))
}

/// Takes out every stretch from `a` to the next `b`. One that never ends stays.
fn cut(s: String, a: &str, b: &str) -> String {
    let (mut o, mut at) = (String::new(), 0);
    while let Some(i) = s[at..].find(a) {
        let Some(n) = s[at + i + a.len()..].find(b) else { break };
        o.push_str(&s[at..at + i]); at += i + a.len() + n + b.len();
    }
    if at == 0 { return s }
    o + &s[at..]
}

pub fn parse(source: &str) -> Script {
    let mut src = source.replace("\r\n", "\n").replace('\r', "\n").replace('\u{FEFF}', "");
    // «\*» is a star the writer typed, not the start of bold text.
    if src.contains('\\') { for (i, c) in ESCAPED.iter().enumerate() { src = src.replace(&format!("\\{c}"), held(i).encode_utf8(&mut [0; 4])) } }
    src = cut(cut(src, "/*", "*/"), "[[", "]]");
    let lines: Vec<&str> = src.split('\n').map(|l| trim_set(l, " \t\u{200E}\u{200F}")).skip_while(|l| l.is_empty()).collect();
    let (mut s, mut i) = (Script::default(), 0);

    // Title page: "key: value" lines before the first blank line.
    if lines.first().is_some_and(|l| key_value(l).is_some()) {
        let (mut k, t) = (String::new(), &mut s.title_page);
        while i < lines.len() && !lines[i].is_empty() {
            let mut v = lines[i];
            if let Some(kv) = key_value(v) { (k, v) = kv }
            if v.is_empty() {}
            else if AUTHOR_KEYS.contains(&k.as_str()) {
                if text::has_arabic(&k) { t.credit = lines[i].split(':').find(|x| !x.is_empty()).unwrap_or("").into() }
                t.writers_are_team = v.contains('&');
                t.writers.extend(v.split(['&', '،', ',']).map(trim).filter(|w| !w.is_empty()).map(String::from));
            }
            else if k == "credit" { t.credit = v.into() }
            else if let Some(f) = field(t, &k) { if !f.is_empty() { f.push('\n') } f.push_str(v) }
            i += 1;
        }
    }

    let (mut names, mut synopsis, mut scene): (HashSet<String>, Vec<&str>, Option<usize>) = Default::default();
    let mut speech = false;
    let b = &mut s.blocks;
    let push = |b: &mut Vec<Block>, k: Kind, t: &str| b.push(Block::new(k, marked(t)));
    /// Another line of the same element.
    fn more(b: &mut [Block], t: &str) { if let Some(b) = b.last_mut() { b.text.push('\n'); b.text.push_str(&marked(t)) } }
    fn action(b: &mut Vec<Block>, t: &str, fresh: bool) { if !fresh && b.last().is_some_and(|b| b.kind == Kind::Action) { more(b, t) } else { b.push(Block::new(Kind::Action, marked(t))) } }
    fn attach(b: &mut [Block], synopsis: &mut Vec<&str>, scene: Option<usize>) {
        if let Some(k) = scene.filter(|_| !synopsis.is_empty()) { b[k].meta = Some(SceneMeta { synopsis: synopsis.join(" "), color: 0 }); synopsis.clear() }
    }
    while i < lines.len() {
        let l = lines[i]; let fresh = i == 0 || lines[i - 1].is_empty(); let next = lines.get(i + 1).copied().unwrap_or("");
        i += 1;
        if l.is_empty() { speech = false; continue }
        let first = if l.is_char_boundary(1) && starts(l, &l[..1]) { l.as_bytes()[0] } else { 0 };
        // All that the marks at the start of a line are used for is ASCII, one byte long.
        let after = || trim(&l[1..]);
        if speech {
            let bare = trim_set(l, "*_"); let words = if first == b'~' { after() } else { l };
            if starts(bare, "(") && ends(bare, ")") { push(b, Kind::Parenthetical, l) }
            else if b.last().is_some_and(|b| b.kind == Kind::Dialogue) { more(b, words) }
            else { push(b, Kind::Dialogue, words) }
            continue
        }
        match first {
            b'=' => { let bar = l.trim_end_matches(['\u{85}', '\u{2028}', '\u{2029}']); if bar.len() < 3 || bar.bytes().any(|c| c != b'=') { synopsis.push(after()); attach(b, &mut synopsis, scene) } continue }
            b'#' => continue,
            b'>' if ends(l, "<") => { push(b, Kind::Centered, trim(&l[1..l.len() - 1])); continue }
            b'>' => { push(b, Kind::Transition, after()); continue }
            b'!' => { action(b, after(), fresh); continue }
            b'@' => { let c = Cue::new(&after().replace('^', "")); names.insert(key(&c.name)); push(b, Kind::Character, &c.text()); speech = true; continue }
            b'.' if !starts(l, "..") => {
                let t = strip_number(after());
                if Heading::parse(t).is_none() { push(b, Kind::Shot, t) } else { scene = Some(b.len()); push(b, Kind::Scene, t) }
                continue
            }
            _ => {}
        }
        if fresh || next.is_empty() {
            let t = strip_number(l);
            if let Some(h) = Some(t).filter(|_| count(l) < 120).and_then(Heading::parse).filter(|h| !h.location.is_empty()) {
                scene = Some(b.len()); if h.time.is_empty() { push(b, Kind::Scene, t) } else { push(b, Kind::Scene, &h.standard()) }
                attach(b, &mut synopsis, scene); continue
            }
        }
        if fresh {
            if text::is_transition(l) { push(b, Kind::Transition, trim_set(l, " -–—")); continue }
            if text::is_end(l) { push(b, Kind::Centered, l); continue }
            if text::is_shot(l) { push(b, Kind::Shot, l); continue }
            if !next.is_empty() {
                let c = Cue::new(&l.replace('^', ""));
                if c.name.contains(|c: char| c.is_ascii_uppercase()) && c.name == c.name.to_uppercase() || names.contains(&key(&c.name)) { push(b, Kind::Character, &c.text()); speech = true; continue }
            }
        }
        action(b, l, fresh);
    }
    for b in b { let (t, e) = marks::read(&released(&b.text)); b.text = t; b.emphasis = if b.kind.takes_emphasis() { e } else { vec![] } }
    s
}

/// Characters that a backslash keeps as typed. While reading, private-use characters stand for them.
const ESCAPED: [char; 5] = ['\\', '*', '_', '/', '['];
fn held(i: usize) -> char { ['\u{E106}', '\u{E107}', '\u{E108}', '\u{E109}', '\u{E10A}'][i] }
fn released(t: &str) -> String { t.chars().map(|c| if ('\u{E106}'..='\u{E10A}').contains(&c) { ESCAPED[c as usize - 0xE106] } else { c }).collect() }

/// Only what would be read as something else is escaped, so ordinary text stays as typed.
fn plain(t: &str, styled: bool) -> String {
    let many = |m: char| styled || t.matches(m).count() > 1;
    let (stars, lines) = (many('*'), many('_'));
    let mut o = String::with_capacity(t.len());
    for (i, c) in t.char_indices() {
        let next = t[i + c.len_utf8()..].chars().next();
        if match c {
            '\\' => next.map_or(true, |n| ESCAPED.contains(&n)),
            '*' => stars, '_' => lines,
            '/' => next.map_or(true, |n| n == '*'),
            _ => false,
        } { o.push('\\') }
        o.push(c);
    }
    o.replace("[[", "\\[[")
}

/// Without the «#12#» some programs put after a heading.
fn strip_number(s: &str) -> &str {
    let number = |s: &str| { let t = s.trim_end().strip_suffix('#')?; let a = t.rfind('#')?; (a + 1 < t.len()).then(|| s[..a].trim_end().len()) };
    &s[..number(s).unwrap_or(s.len())]
}
/// Bold and underline become marks; the page has no italics, so those stars are dropped.
fn marked(s: &str) -> String {
    static R: OnceLock<[Regex; 2]> = OnceLock::new();
    let [bold, slant] = R.get_or_init(|| [r"\*{2,3}([^*\n]+)\*{2,3}", r"\*([^*\n]+)\*"].map(|p| Regex::new(p).unwrap()));
    let mut s = Cow::Borrowed(s);
    if s.contains('*') {
        s = bold.replace_all(&s, format!("{}${{1}}{}", marks::BOLD_ON, marks::BOLD_OFF)).into_owned().into();
        s = slant.replace_all(&s, "${1}").into_owned().into();
    }
    // «_» inside a word, as in a file name, is only a character.
    let (mut o, mut at, mut from) = (String::new(), 0, 0);
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    while let Some(a) = s[from..].find('_').map(|a| a + from) {
        from = a + 1;
        let Some(z) = s[from..].find(['_', '\n']).map(|z| z + from) else { break };
        if z == from || s[z..].starts_with('\n') || word(s[..a].chars().next_back()) || word(s[z + 1..].chars().next()) { continue }
        o.push_str(&s[at..a]); o.push(marks::LINE_ON); o.push_str(&s[a + 1..z]); o.push(marks::LINE_OFF); at = z + 1; from = at;
    }
    o + &s[at..]
}
/// Marks may not cross a line break, so a longer stretch is marked line by line.
fn text(b: &Block) -> String {
    if !b.kind.takes_emphasis() { return plain(&b.text, false) }
    let escape = !b.emphasis.is_empty() || b.text.contains('\n');
    let mut o = String::with_capacity(b.text.len());
    for r in b.runs() {
        for (i, p) in r.text.split('\n').enumerate() {
            if i > 0 { o.push('\n') }
            // The marks hug the words; other programs ignore them when a space comes between.
            let words = trim(p);
            if words.is_empty() { o.push_str(p); continue }
            let at = p.find(words).unwrap_or(0); let (u, s) = (if r.underline { "_" } else { "" }, if r.bold { "**" } else { "" });
            for x in [&p[..at], u, s, &plain(words, escape), s, u, &p[at + words.len()..]] { o.push_str(x) }
        }
    }
    o
}

pub fn write(s: &Script) -> String {
    let (mut o, t) = (String::new(), &s.title_page);
    let authors = if t.writers.is_empty() { ("", String::new()) } else { (if t.credit.is_empty() { "تأليف" } else { &t.credit }, t.writers.join(if t.writers_are_team { " & " } else { "، " })) };
    for (k, v) in [("العنوان", t.title.as_str()), ("النوع", &t.format), ("Credit", authors.0), ("Author", &authors.1), ("المصدر", &t.based_on), ("مسودة", &t.draft), ("تاريخ", &t.date), ("تواصل", &t.contact)] {
        if !v.is_empty() { for x in [k, ": ", &v.replace('\n', "\n    "), "\n"] { o.push_str(x) } }
    }
    if !o.is_empty() { o.push('\n') }
    for b in &s.blocks {
        let x = b.text.as_str();
        let (before, y, after): (_, Cow<str>, _) = match b.kind {
            Kind::Scene => ("\n", if Heading::parse(x).is_none() { format!(".{x}").into() } else { x.into() }, "\n"),
            Kind::Shot => ("\n.", x.into(), "\n"),
            Kind::Action => {
                let risky = starts_marked(x) || Heading::parse(x).is_some() || text::is_transition(x) || text::is_shot(x) || text::is_end(x);
                (if risky { "\n!" } else { "\n" }, text(b).into(), "\n")
            }
            Kind::Character => ("\n@", x.into(), "\n"),
            Kind::Parenthetical | Kind::Dialogue => ("", text(b).into(), "\n"),
            Kind::Transition => ("\n> ", x.into(), "\n"),
            Kind::Centered => ("\n>", text(b).into(), "<\n"),
        };
        for x in [before, &y, after] { o.push_str(x) }
        if let Some(m) = b.meta.as_ref().filter(|m| b.kind == Kind::Scene && !m.synopsis.is_empty()) { for x in ["\n= ", &m.synopsis.replace('\n', " "), "\n"] { o.push_str(x) } }
    }
    let mut o = o.trim_matches(|c| matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')).to_string();
    o.push('\n');
    o
}
/// Begins with a character that Fountain gives a meaning.
fn starts_marked(x: &str) -> bool { ["@", ".", ">", "#", "=", "~", "!"].iter().any(|m| starts(x, m)) }
