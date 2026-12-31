//! Turns a Word script into standard elements, from geometry first and wording second.
use super::{ends, fountain, last, starts, trim_all, word_export, xml, zip};
use crate::emphasis::{self, marked};
use crate::text::{self, count, key, trim, trim_set, Cue, Heading};
use crate::{Block, ImportError, Kind, Paper, Script, TitlePage};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub text: String,
    pub center: bool,
    pub end: bool,
    pub bold: bool,
    /// Indent from the right (start) edge, in points.
    pub indent: f64,
    pub size: f64,
    pub font: String,
    pub page_break_after: bool,
    /// The same text with its bold and underlined runs marked.
    pub marked: String,
    /// For a PDF, which words are bold.
    pub strong: Vec<bool>,
    /// The element, when the file came from Waraq and says so itself.
    pub kind: Option<Kind>,
}
impl Para { pub fn new(text: impl Into<String>) -> Para { Para { text: text.into(), ..Default::default() } } }

pub fn read(d: &[u8]) -> Result<Script, ImportError> {
    if d.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) { return Err(ImportError::OldWord) }
    let files = zip::read(d).ok_or(ImportError::Unreadable)?;
    let main = files.get("word/document.xml").or_else(|| files.iter().find(|(k, _)| k.starts_with("word/document") && k.ends_with(".xml")).map(|x| x.1)).ok_or(ImportError::Unreadable)?;
    // Word writes «w:p», but any prefix is allowed and a few programs use their own.
    let word = [("wordprocessingml", "w")];
    let mut h = Reader::default();
    if let Some(s) = files.get("word/styles.xml") { let mut r = Reader::default(); xml::read(s, &word, &mut r); h.styles = r.resolved() }
    if !xml::read(main, &word, &mut h) { return Err(ImportError::Unreadable) }
    let mut s = classify(&h.paras);
    // Keep the pages the writer knows: their paper, and markers only if they used them.
    if h.page_width > 0. && h.page_width < 603. { s.settings.paper = Paper::A4 }
    let more = format!("({})", key(text::MORE));
    s.settings.page_marks = h.paras.iter().any(|p| key(&p.text).contains(&more));
    s.blocks.retain(|b| key(&b.text) != more);
    Ok(s)
}

/// Short, unpunctuated and not a word scripts repeat on its own.
pub fn name_like(t: &str) -> bool {
    let l = last(t);
    if !(l == ")" || l.starts_with(char::is_alphabetic)) || t.contains('\n') || starts(t, "(") || count(t) > 30 { return false }
    let n = Cue::new(t).name;
    !n.is_empty() && text::words(&n) <= 3 && !n.contains(|c| ".,،:؛!؟?".contains(c))
        && !["صمت", "لحظه صمت", "لحظه", "قطع", "يتبع", "تابع", "فاصل", "سكون", "ظلام", "اظلام", "النهايه", "تمت"].contains(&key(&n).as_str())
        && !text::is_transition(t) && !text::is_shot(t) && Heading::parse(t).is_none()
}

/// Plain text pasted from anywhere. Fountain/Hekaya marks win if present; otherwise wording decides.
pub fn read_plain_text(t: &str) -> Script {
    let marks = |l: &str| { let x = trim(l); starts(x, "@") || starts(x, ">") || starts(x, ".") && !starts(x, "..") };
    let titled = || { let k = key(t); fountain::TITLE_KEYS.iter().any(|x| k.strip_prefix(x).is_some_and(|r| starts(r, ":"))) };
    if !text::has_arabic(t) || t.split('\n').any(marks) || titled() { return fountain::parse(t) }
    classify(&t.replace("\r\n", "\n").split(['\n', '\r', '\u{2029}']).map(Para::new).collect::<Vec<_>>())
}

/// A heading that says where, which «داخلي» alone does not.
fn placed(t: &str) -> Option<Heading> { Heading::parse(t).filter(|h| !h.location.is_empty()) }

pub fn classify(input: &[Para]) -> Script {
    let mut s = Script::default();
    let mut paras: Vec<Para> = input.iter().map(|p| Para { text: clean(&p.text), marked: clean(&p.marked), ..p.clone() }).collect();

    // Title page: everything before the first heading, if it ends in a page break or looks like one.
    let first = paras.iter().position(|p| placed(&p.text).is_some() || text::is_transition(&p.text)).unwrap_or(paras.len());
    if first < paras.len() && first > 0 {
        let head = &paras[..first];
        let br = head.iter().rposition(|p| p.page_break_after);
        if br.is_some() || head.iter().any(|p| credit_word(&p.text).is_some() || p.size >= 20. && !p.text.is_empty()) {
            let title: Vec<Para> = paras.drain(..br.map_or(first, |b| b + 1)).filter(|p| !p.text.is_empty()).collect();
            read_title_page(&title, &mut s.title_page);
        }
    }

    // «أحمد: كلام» scripts: a short label counts as a name once it is used twice.
    let mut labels: HashMap<String, usize> = HashMap::new();
    for p in &paras { if let Some((n, _)) = inline_cue(&p.text) { *labels.entry(key(n)).or_default() += 1 } }
    labels.retain(|_, n| *n >= 2);

    // Typed with no layout at all: a name is then a short line of its own that keeps coming back before other text.
    let mut names: HashSet<String> = HashSet::new();
    if labels.is_empty() && !paras.iter().any(|p| p.indent >= 36. || p.center && name_like(&p.text) || p.kind.is_some()) {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (i, p) in paras.iter().enumerate().take(paras.len().saturating_sub(1)).filter(|(_, p)| name_like(&p.text)) {
            let k = key(&Cue::new(&p.text).name);
            // Where empty lines separate everything, a short line stuck to the one below it is a name too.
            if i > 0 && paras[i - 1].text.is_empty() && !paras[i + 1].text.is_empty() { names.insert(k.clone()); }
            *seen.entry(k).or_default() += 1;
        }
        names.extend(seen.into_iter().filter(|x| x.1 >= 2).map(|x| x.0));
    }

    let mut in_speech = false;
    for (i, p) in paras.iter().enumerate() {
        let t = p.text.as_str();
        let last_kind = s.blocks.last().map(|b| b.kind);
        if t.is_empty() { if i > 0 && last_kind == Some(Kind::Dialogue) { in_speech = false } continue }
        let was_speech = in_speech;
        let mut push = |k: Kind, x: &str| {
            let (plain, e) = if k.takes_emphasis() { marked::read(&p.marked) } else { Default::default() };
            s.blocks.push(Block::with(k, x, None, if plain == x { e } else { vec![] })); in_speech = k.is_speech();
        };
        let follows = || paras[i + 1..].iter().find(|p| !p.text.is_empty());
        let (one_line, letters) = (!t.contains('\n'), count(t));
        let bracketed = |x: &str| starts(x, "(") && ends(x, ")");
        let after_name = matches!(last_kind, Some(Kind::Character | Kind::Parenthetical));

        if let Some(k) = p.kind { push(k, t); continue }
        if letters < 120 && one_line && p.indent < 36. {
            if let Some(h) = placed(t) { if h.time.is_empty() { push(Kind::Scene, t) } else { push(Kind::Scene, &h.standard()) } continue }
        }
        if text::is_transition(t) { push(Kind::Transition, trim_set(t, " -–—")); continue }
        if text::is_end(t) { push(Kind::Centered, t); continue }
        if was_speech && one_line && letters < 80 && bracketed(t) { push(Kind::Parenthetical, t); continue }
        if p.indent < 36. && text::is_shot(t) { push(Kind::Shot, t); continue }
        if let Some((n, rest)) = inline_cue(t).filter(|x| labels.contains_key(&key(x.0))) {
            push(Kind::Character, &Cue::new(n).text());
            if !rest.is_empty() { push(Kind::Dialogue, rest) }
            continue
        }
        if !names.is_empty() && !after_name && name_like(t) {
            let known = |f: &Para| (names.contains(&key(&Cue::new(t).name)) || bracketed(&f.text)) && placed(&f.text).is_none();
            if follows().is_some_and(known) { push(Kind::Character, &Cue::new(t).text()); continue }
        }
        if was_speech && after_name { push(Kind::Dialogue, t); continue }
        if letters <= 45 && one_line && !".!؟?،…".contains(last(t)) && (p.indent >= 130. || p.center && text::words(t) <= 6 || p.bold && p.indent >= 60.) {
            let speaks = match follows() {
                Some(f) => (f.indent >= 20. || f.center || p.center || starts(&f.text, "(")) && Heading::parse(&f.text).is_none(),
                None => p.indent >= 130. && name_like(t),
            };
            if speaks { push(Kind::Character, &Cue::new(t).text()); continue }
        }
        if p.indent >= 36. && p.indent < 200. && (after_name || last_kind == Some(Kind::Dialogue)) { push(Kind::Dialogue, t); continue }
        push(if p.center { Kind::Centered } else { Kind::Action }, t);
    }
    // When most paragraphs are bold from end to end, bold is that file's typeface, not emphasis.
    let prose = || s.blocks.iter().filter(|b| matches!(b.kind, Kind::Action | Kind::Dialogue));
    let solid = |b: &&Block| !b.emphasis.is_empty() && b.emphasis.iter().all(|e| e.bold) && b.emphasis.iter().map(|e| e.length).sum::<i64>() == crate::utf16_len(&b.text) as i64;
    if prose().filter(solid).count() * 2 > prose().count() {
        for b in &mut s.blocks { for e in &mut b.emphasis { e.bold = false } b.emphasis = emphasis::tidy(&b.emphasis, crate::utf16_len(&b.text)) }
    }
    s
}

/// One space between words, and none (nor direction marks) at the ends of lines.
pub fn clean(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for (i, l) in s.split('\n').enumerate() {
        if i > 0 { o.push('\n') }
        let from = o.len(); let mut gap = false;
        for c in l.chars() {
            let blank = matches!(c, '\t' | '\u{A0}' | ' ');
            if !blank { o.push(c) } else if !gap { o.push(' ') }
            gap = blank;
        }
        let edge = |c| matches!(c, ' ' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202C}');
        o.truncate(from + o[from..].trim_end_matches(edge).len());
        let lead = o.len() - from - o[from..].trim_start_matches(edge).len(); o.drain(from..from + lead);
    }
    o.trim_matches(|c| matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')).to_string()
}

/// «أحمد: كلام» as its name and its words.
pub fn inline_cue(t: &str) -> Option<(&str, &str)> {
    let i = crate::text::split_letter(t, ":").first().map(|n| n.len()).filter(|n| *n < t.len())?; let (n, rest) = (&t[..i], &t[i + 1..]);
    let n = trim(n);
    if n.is_empty() || n.contains(['.', '،']) || count(n) > 30 || text::words(&Cue::new(n).name) > 3 { return None }
    Some((n, trim_all(rest)))
}

fn credit_word(s: &str) -> Option<&str> {
    let k = key(s);
    ["تاليف", "كتابه", "سيناريو", "سيناريو وحوار", "قصه وسيناريو وحوار", "تاليف وسيناريو وحوار", "قصه وسيناريو", "written by", "by"].contains(&trim_set(&k, " :")).then(|| trim_set(s, " :"))
}

/// «سارة علي وفريد حسن» is two people, «محمد وليد» and «علي وجدي حسن» are one.
fn writers(t: &str) -> Vec<String> {
    const NAMES: [&str; 20] = ["ولي", "وائل", "وجد", "وجي", "وحي", "وسا", "وسي", "ورد", "وفا", "وفي", "ودا", "ودي", "وهب", "وهي", "وصف", "ولا", "وئا", "وعد", "وحد", "وطف"];
    let mut w: Vec<&str> = t.split(' ').filter(|x| !x.is_empty()).collect();
    let (mut o, mut from) = (vec![], 0);
    while let Some(i) = (from + 2..w.len().saturating_sub(1)).find(|&i| starts(w[i], "و") && count(w[i]) > 3 && !NAMES.iter().any(|n| starts(w[i], n))) {
        o.push(w[from..i].join(" ")); w[i] = &w[i]["و".len()..]; from = i;
    }
    o.push(if from == 0 { trim(t).into() } else { trim(&w[from..].join(" ")).into() });
    o
}

pub fn read_title_page(lines: &[Para], t: &mut TitlePage) {
    let ps: Vec<(&str, f64)> = lines.iter().flat_map(|p| p.text.split('\n').filter(|x| !x.is_empty()).map(move |x| (x, p.size))).collect();
    if ps.is_empty() { return }
    let big = ps.iter().fold(ps[0].1, |m, p| if p.1 > m { p.1 } else { m });
    let title = if big == 0. { 0 } else { ps.iter().position(|p| p.1 == big).unwrap_or(0) };
    t.title = ps[title].0.into();
    let mut writer_next = false;
    for (i, &(x, _)) in ps.iter().enumerate() {
        if i == title { continue }
        if let Some(c) = credit_word(x) { t.credit = c.into(); writer_next = true; continue }
        if std::mem::take(&mut writer_next) {
            t.writers_are_team = x.contains('&');
            t.writers = x.split(['&', '،', ',']).flat_map(writers).filter(|w| !w.is_empty()).collect();
            continue
        }
        if let Some((c, rest)) = x.split_once(':').and_then(|(a, b)| Some((credit_word(a)?, b))) { t.credit = c.into(); t.writers = vec![trim(rest).into()]; continue }
        let k = key(x); let says = |w: &[&str]| w.iter().any(|w| starts(&k, w));
        let digits = x.split(|c: char| !matches!(c, '0'..='9' | '٠'..='٩')).map(|d| d.chars().count()).max().unwrap_or(0);
        if says(&["عن ", "مقتبس", "ماخوذ"]) { t.based_on = x.into() }
        else if k.contains("مسود") || k.contains("draft") { t.draft = x.into() }
        else if says(&["سيناريو", "مسلسل", "فيلم"]) { t.format = x.into() }
        // A year, but not a telephone number.
        else if (4..7).contains(&digits) && !x.contains('@') && count(x) < 40 && t.date.is_empty() { t.date = x.into() }
        else { if !t.contact.is_empty() { t.contact.push('\n') } t.contact.push_str(x) }
    }
}

const HIDDEN: [&str; 4] = ["mc:Fallback", "w:del", "w:moveFrom", "w:txbxContent"];

#[derive(Default)]
struct Reader {
    paras: Vec<Para>, styles: HashMap<String, Para>, page_width: f64,
    /// What each style says itself, and the style it starts from.
    own: HashMap<String, HashMap<String, String>>, said: HashMap<String, String>,
    cur: Option<Para>, in_run: bool, in_text: bool, in_ppr: bool, skip: usize,
    style: Option<String>, chars: usize, bold_chars: usize, bold: bool, line: bool, strike: bool, bidi: bool, jc: String, run: String,
}
impl Reader {
    /// Styles with what they take from the ones they are based on.
    fn resolved(&self) -> HashMap<String, Para> {
        self.styles.keys().map(|id| {
            let (mut p, mut chain, mut at) = (Para::default(), vec![], Some(id));
            // Word itself stops long before a hundred; more is a file made to waste time.
            while let Some(x) = at.filter(|x| chain.len() < 100 && !chain.contains(x)) { let Some(o) = self.own.get(x) else { break }; chain.push(x); at = o.get("based") }
            for x in chain.into_iter().rev() {
                let (o, Some(q)) = (&self.own[x], self.styles.get(x)) else { continue };
                if o.contains_key("ind") { p.indent = q.indent } if o.contains_key("b") { p.bold = q.bold } if o.contains_key("sz") { p.size = q.size }
                if o.contains_key("jc") { p.center = q.center; p.end = q.end }
            }
            (id.clone(), p)
        }).collect()
    }
    fn finish_align(&mut self) {
        let Some(c) = &mut self.cur else { return };
        if self.jc.is_empty() { return }
        // In a right-to-left paragraph Word's "right" means the end of the line, which is on the left.
        c.center = self.jc == "center"; c.end = self.bidi && (self.jc == "right" || self.jc == "end");
    }
}
impl xml::Handler for Reader {
    fn start(&mut self, e: &str, a: &xml::Attrs) {
        // Alternate content repeats the same text for old readers, and deleted text is not part of the script.
        if HIDDEN.contains(&e) { self.skip += 1 }
        if self.skip > 0 { return }
        let get = |k: &str| a.get(k).map(|v| v.as_ref());
        let val = get("w:val"); let on = !matches!(val, Some("0" | "false" | "off"));
        let number = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
        if self.style.is_some() { self.said.insert(e.chars().skip(2).collect::<String>().replace("Cs", "").replace("CS", ""), val.unwrap_or("").into()); }
        match e {
            "w:style" => { self.style = get("w:styleId").map(Into::into); self.said.clear(); self.cur = Some(Para::default()); self.bidi = true; self.jc.clear() }
            "w:basedOn" => { if let Some(v) = val { self.said.insert("based".into(), v.into()); } }
            "w:pageBreakBefore" => if self.in_ppr && self.style.is_none() && on { if let Some(p) = self.paras.last_mut() { p.page_break_after = true } },
            "w:noBreakHyphen" => if self.in_run { self.run.push('-') },
            "w:p" => { self.cur = Some(Para::default()); self.chars = 0; self.bold_chars = 0; self.bidi = false; self.jc.clear() }
            "w:pPr" => self.in_ppr = true,
            "w:pStyle" => {
                if let Some(s) = val.and_then(|v| self.styles.get(v)) { self.cur = Some(s.clone()) }
                if let Some(c) = &mut self.cur { c.kind = Kind::ALL.into_iter().find(|&k| Some(word_export::style_id(k)) == val) }
            }
            "w:bidi" => self.bidi = on,
            "w:jc" => self.jc = val.unwrap_or("").into(),
            "w:ind" => if let Some(c) = &mut self.cur {
                let first = number("w:firstLine").unwrap_or(0.);
                if let Some(v) = number(if a.contains_key("w:start") { "w:start" } else { "w:left" }) { c.indent = (v + first) / 20. } else if first > 0. { c.indent = first / 20. }
            },
            "w:pgSz" => self.page_width = number("w:w").unwrap_or(0.) / 20.,
            "w:sectPr" => if self.in_ppr { if let Some(c) = &mut self.cur { c.page_break_after = true } },
            "w:r" => { self.in_run = true; self.bold = self.cur.as_ref().is_some_and(|c| c.bold); self.line = false; self.strike = false; self.run.clear() }
            "w:b" | "w:bCs" => if self.in_run { self.bold = on } else if self.style.is_some() { if let Some(c) = &mut self.cur { c.bold = on } },
            "w:u" => if self.in_run { self.line = val != Some("none") },
            "w:strike" => if self.in_run { self.strike = on },
            "w:sz" | "w:szCs" => if self.in_run || self.style.is_some() { if let (Some(v), Some(c)) = (number("w:val"), &mut self.cur) { c.size = if self.in_run { c.size.max(v / 2.) } else { (v / 2.).max(0.) } } },
            "w:rFonts" => if self.in_run { if let (Some(f), Some(c)) = (get("w:cs"), &mut self.cur) { c.font = f.into() } },
            "w:t" => self.in_text = true,
            // Tabs before the first word are how some writers indent; half an inch each unless set otherwise.
            "w:tab" => if self.in_run { match &mut self.cur { c if !self.run.is_empty() || c.as_ref().is_some_and(|c| !c.text.is_empty()) => self.run.push(' '), Some(c) => c.indent += 36., None => {} } },
            "w:br" => if self.in_run { if get("w:type") == Some("page") { if let Some(c) = &mut self.cur { c.page_break_after = true } } else { self.run.push('\n') } },
            "w:cr" => if self.in_run { self.run.push('\n') },
            _ => {}
        }
    }
    fn text(&mut self, t: &str) { if self.in_text && self.skip == 0 { self.run.push_str(t) } }
    fn end(&mut self, e: &str) {
        if HIDDEN.contains(&e) { self.skip = self.skip.saturating_sub(1); return }
        if self.skip > 0 { return }
        match e {
            "w:t" => self.in_text = false,
            "w:pPr" => self.in_ppr = false,
            "w:r" => {
                self.in_run = false;
                if let Some(c) = &mut self.cur { c.text.push_str(&self.run); c.marked.push_str(&marked::wrap(&self.run, self.bold, self.line, self.strike)) }
                let n = count(&self.run); self.chars += n; if self.bold { self.bold_chars += n }
            }
            "w:style" => {
                self.finish_align();
                if let (Some(id), Some(p)) = (self.style.take(), self.cur.take()) { self.styles.insert(id.clone(), p); self.own.insert(id, std::mem::take(&mut self.said)); }
                self.cur = None;
            }
            "w:p" => if self.style.is_none() {
                self.finish_align();
                if let Some(mut p) = self.cur.take() { p.bold = self.chars > 0 && self.bold_chars * 2 > self.chars; self.paras.push(p) }
            },
            _ => {}
        }
    }
}
