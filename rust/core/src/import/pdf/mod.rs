//! Turns a PDF back into a script: letters into lines, lines into paragraphs, then the same rules as a Word file.
use super::{fountain, last, starts, word::{classify, clean, name_like, Para}};
use crate::{emphasis::marked, standard, text::{self as vocab, Cue, Heading}, ImportError, Kind, Paper, Script};
use std::{collections::{BTreeMap, HashMap}, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;
mod file;
mod text;
use file::PDFFile;
use text::{is_mark, Glyph, Page, PDFText};

#[derive(Clone, Default)]
struct Line {
    text: String, x: f64, right: f64, y: f64, size: f64, bold: bool, font: String, arabic: bool,
    /// Width of the first word, to tell a line that wrapped from one the writer ended.
    first: f64, space: f64, number: bool,
    /// Which of its words are set in bold.
    strong: Vec<bool>,
}

pub fn read(d: &[u8]) -> Result<Script, ImportError> {
    let (pages, images) = {
        let f = PDFFile::new(d)?;
        if f.encrypted { return Err(ImportError::Locked) }
        let mut t = PDFText::new(&f); let pages = t.read();
        // Half a script must never pass for a whole one.
        if f.incomplete() { return Err(ImportError::Damaged) }
        (pages, t.images)
    };
    if !pages.iter().flat_map(|p| &p.glyphs).any(|g| !g.text.is_empty() && &*g.text != " ") { return Err(if images > 0 { ImportError::Scanned } else { ImportError::Empty }) }
    check(&pages)?;
    let flipped = mirrored(&pages);
    let mut widths: Vec<f64> = pages.iter().map(|p| p.width).collect(); widths.sort_by(f64::total_cmp);
    let sizes: Vec<(f64, f64)> = pages.iter().map(|p| (p.width, p.height)).collect();
    // The letters are the biggest thing in memory, so each page lets go of its own once it is read.
    let mut lines: Vec<Vec<Line>> = pages.into_iter().map(|p| self::lines(&p.glyphs, flipped)).collect();
    let all = || lines.iter().flatten();
    let arabic = all().filter(|l| l.arabic).count() * 3 > all().filter(|l| has_letter(&l.text)).count();
    if arabic && scrambled(all()) { return Err(ImportError::Garbled) }
    let numbered = furniture(&mut lines, &sizes, arabic);
    let mut s = if arabic {
        let (paras, marks) = paragraphs(&lines, &sizes);
        let mut s = classify(&paras);
        if widths[widths.len() / 2] < 603. { s.settings.paper = Paper::A4 }
        s.settings.page_marks = marks; s
    } else { latin(&lines) };
    s.settings.scene_numbers = numbered; Ok(s)
}

// MARK: letters as the reader counts them

fn letters(t: &str) -> impl DoubleEndedIterator<Item = &str> { t.graphemes(true) }
fn is_letter(g: &str) -> bool { g.starts_with(char::is_alphabetic) }
fn is_numeric(g: &str) -> bool { g.starts_with(char::is_numeric) }
fn has_letter(t: &str) -> bool { letters(t).any(is_letter) }
fn split(t: &str) -> Vec<&str> { split_on(t, |g| g == " ") }
fn split_on(t: &str, f: impl Fn(&str) -> bool) -> Vec<&str> {
    let (mut o, mut a) = (vec![], 0);
    for (i, g) in t.grapheme_indices(true) { if f(g) { if i > a { o.push(&t[a..i]) } a = i + g.len() } }
    if a < t.len() { o.push(&t[a..]) }
    o
}
fn words(t: &str) -> usize { split_on(t, |g| g == " " || g == "\n").len() }
fn last_in(t: &str, set: &[&str]) -> bool { set.contains(&last(t)) }

// MARK: is the text usable?

/// Some programs store wrong letters behind the right shapes. Better to say so than to open nonsense.
fn check(pages: &[Page]) -> Result<(), ImportError> {
    let (mut bad, mut all) = (0, 0);
    for g in pages.iter().flat_map(|p| &p.glyphs).filter(|g| !g.mark && &*g.text != " ") {
        all += 1;
        if g.text.is_empty() || g.text.contains(|c| c == '\u{FFFD}' || ('\u{E000}'..='\u{F8FF}').contains(&c) && c != '\u{E11F}' || c < ' ') { bad += 1 }
    }
    if all > 20 && bad * 5 > all { Err(ImportError::Garbled) } else { Ok(()) }
}
/// «ة» never comes inside a word. Real scripts have a stray typo; scrambled ones have it everywhere.
fn scrambled<'a>(lines: impl Iterator<Item = &'a Line>) -> bool {
    let (mut all, mut odd) = (0, 0);
    for l in lines {
        for w in split_on(&l.text, |g| !is_letter(g)) {
            let inner = &w[..w.len() - last(w).len()];
            if inner.is_empty() || !vocab::has_arabic(w) { continue }
            all += 1; if letters(inner).any(|g| g == "ة" || g == "ى") { odd += 1 }
        }
    }
    all > 30 && odd * 12 > all
}

// MARK: letters into lines

fn pair(t: &str) -> Option<&'static str> { Some(match t { "(" => ")", ")" => "(", "«" => "»", "»" => "«", "[" => "]", "]" => "[", "{" => "}", "}" => "{", "<" => ">", ">" => "<", "‹" => "›", "›" => "‹", _ => return None }) }
/// Highest first; letters on the same spot keep the order the page drew them in.
fn down(a: f64, b: f64) -> std::cmp::Ordering { b.partial_cmp(&a).unwrap_or(std::cmp::Ordering::Equal) }

/// Whether brackets are stored the way they look. Files differ, so ask the lines that hold a matching pair.
fn mirrored(pages: &[Page]) -> bool {
    let (mut looks, mut typed) = (0, 0);
    for l in pages.iter().flat_map(|p| group(&p.glyphs)) {
        if !l.iter().any(|g| vocab::has_arabic(&g.text)) { continue }
        let mut row: Vec<&Glyph> = l.into_iter().filter(|g| !g.shaped).collect(); row.sort_by(|a, b| down(a.x, b.x));
        let Some(a) = row.iter().position(|g| "()«»".contains(&*g.text)) else { continue };
        let holds = |t| row[a..].iter().any(|g| &*g.text == t);
        match &*row[a].text { ")" => looks += i32::from(holds("(")), "»" => looks += i32::from(holds("«")), "(" => typed += i32::from(holds(")")), "«" => typed += i32::from(holds("»")), _ => {} }
    }
    looks > typed
}

fn group(glyphs: &[Glyph]) -> Vec<Vec<&Glyph>> {
    let mut rows: Vec<(f64, f64, Vec<&Glyph>)> = vec![];
    let mut all: Vec<&Glyph> = glyphs.iter().filter(|g| !g.mark && &*g.text != " " && !g.text.is_empty()).collect(); all.sort_by(|a, b| down(a.y, b.y));
    for g in all {
        // Joined letters may sit a little above or below each other, and more so in Ruqaa.
        if let Some(r) = rows.iter_mut().rev().find(|r| (r.0 - g.y).abs() < 0.42 * r.1.max(g.size)) {
            r.2.push(g); r.1 = r.1.max(g.size); r.0 += (g.y - r.0) / r.2.len() as f64;
        } else { rows.push((g.y, g.size, vec![g])) }
    }
    rows.sort_by(|a, b| down(a.0, b.0));
    rows.into_iter().map(|r| r.2).collect()
}

/// A letter without its dots, and the dots that sit on it.
fn dotted(t: &str) -> Option<&'static str> {
    Some(match t {
        "ٮ\u{E110}" | "ں\u{E110}" | "ى\u{E110}" => "ن", "ٮ\u{E111}" | "ں\u{E111}" | "ى\u{E111}" => "ت", "ٮ\u{E112}" | "ں\u{E112}" | "ى\u{E112}" => "ث", "ٮ\u{E113}" | "ں\u{E113}" | "ى\u{E113}" => "ب",
        "ٮ\u{E114}" | "ں\u{E114}" | "ى\u{E114}" => "ي", "ٮ\u{654}" | "ں\u{654}" | "ى\u{654}" => "ئ", "ٮ\u{E115}" | "ں\u{E115}" | "ى\u{E115}" => "پ",
        "ح\u{E110}" => "خ", "ح\u{E113}" => "ج", "ح\u{E115}" => "چ", "د\u{E110}" => "ذ", "ر\u{E110}" => "ز", "ص\u{E110}" => "ض", "ط\u{E110}" => "ظ", "ع\u{E110}" => "غ", "ڡ\u{E110}" | "ٯ\u{E110}" => "ف",
        "ڡ\u{E111}" | "ٯ\u{E111}" => "ق", "ڡ\u{E112}" => "ڤ", "ه\u{E111}" => "ة", "س\u{E112}" => "ش", "ا\u{654}" => "أ", "ا\u{655}" => "إ", "ا\u{653}" => "آ", "و\u{654}" => "ؤ",
        _ => return None,
    })
}
/// Letters stored by their joined shapes as the plain letters they stand for. The list holds U+FB50 to U+FDFF, then U+FE70 to U+FEFC, one place each.
fn plain(t: &Rc<str>) -> Rc<str> {
    let slot = |c: char| match c { '\u{FB50}'..='\u{FDFF}' => Some(c as usize - 0xFB50), '\u{FE70}'..='\u{FEFC}' => Some(c as usize - 0xFE70 + 688), _ => None };
    if !t.contains(|c| slot(c).is_some()) { return t.clone() }
    static F: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
    let f = F.get_or_init(|| include_str!("forms.txt").split('|').collect());
    let mut o: Vec<char> = vec![];
    for c in t.chars() { match slot(c).and_then(|i| f.get(i)) { Some(x) if !x.is_empty() => o.extend(x.chars()), _ => o.push(c) } }
    // Vowel signs have an order of their own, and a hamza or madda after its letter becomes one letter with it.
    let order = |c: char| match c { '\u{64B}'..='\u{652}' => c as u32 - 0x64B, '\u{670}' => 8, '\u{655}' => 9, '\u{653}' | '\u{654}' => 10, _ => 99 };
    for marks in o.split_mut(|&c| order(c) == 99) { marks.sort_by_key(|&c| order(c)) }
    let mut i = 0;
    while i < o.len() {
        let one = |m| Some(match (o[i], m) { ('ا', '\u{653}') => 'آ', ('ا', '\u{654}') => 'أ', ('ا', '\u{655}') => 'إ', ('و', '\u{654}') => 'ؤ', ('ي', '\u{654}') => 'ئ', ('\u{6C1}', '\u{654}') => '\u{6C2}', ('\u{6D2}', '\u{654}') => '\u{6D3}', ('\u{6D5}', '\u{654}') => '\u{6C0}', _ => return None });
        let mut seen = 99; // Only the first of its rank is next to the letter.
        let hit = o[i + 1..].iter().take_while(|&&c| order(c) < 99).enumerate().find_map(|(k, &m)| { let next = order(m) != seen; seen = order(m); Some((k, one(m).filter(|_| next)?)) });
        if let Some((k, c)) = hit { o[i] = c; o.remove(i + 1 + k); }
        i += 1;
    }
    let o: String = o.into_iter().collect();
    o.into()
}
/// Shapes without dots are read as the letter they most often are, unless a vowel sign sits on them.
fn undotted(t: &str) -> String {
    let mut o = String::with_capacity(t.len()); let mut c = t.chars().peekable();
    while let Some(x) = c.next() {
        if c.peek().is_some_and(|&m| is_mark(m) && m < '\u{E000}' || ('\u{610}'..='\u{61A}').contains(&m)) { o.push(x); continue }
        match x { '\u{E11F}' => {} 'ٮ' => o.push('ى'), 'ں' => o.push('ن'), 'ڡ' => o.push('ف'), 'ٯ' => o.push('ق'), _ => o.push(x) }
    }
    o
}

struct Cell<'a> { g: Glyph, m: Vec<&'a Glyph> }
fn lines(all: &[Glyph], flipped: bool) -> Vec<Line> {
    let marks: Vec<&Glyph> = all.iter().filter(|g| g.mark).collect(); let blanks: Vec<&Glyph> = all.iter().filter(|g| &*g.text == " " && g.w > 0.).collect();
    let mut rows: Vec<Vec<Cell>> = group(all).into_iter().map(|row| {
        let mut r: Vec<Cell> = row.into_iter().map(|g| Cell { g: Glyph { text: plain(&g.text), ..g.clone() }, m: vec![] }).collect();
        r.sort_by(|a, b| down(a.g.right(), b.g.right())); r
    }).collect();
    // Lam-alef can put two letters on one spot. There the drawing order decides, whichever way this file draws.
    let forward: i64 = rows.iter().flat_map(|r| r.windows(2)).map(|w| if w[0].g.order > w[1].g.order { 1 } else { -1 }).sum();
    for r in &mut rows { for k in 1..r.len() {
        let (a, b) = (&r[k - 1].g, &r[k].g);
        if (a.x + a.w - b.x - b.w).abs() < 0.03 * a.size && (a.order > b.order) != (forward > 0) { r.swap(k - 1, k) }
    } }
    let heights: Vec<f64> = rows.iter().map(|r| r.iter().fold(0., |a, c| a + c.g.y) / r.len() as f64).collect();
    // Dots and vowel signs belong to the letter they sit on. Programs draw them right before or right after that letter,
    // always the same way, so see which it is here and only go by position alone when neither is near.
    let mut place: Vec<Option<(usize, usize)>> = vec![None; all.len()];
    for (i, r) in rows.iter().enumerate() { for (k, c) in r.iter().enumerate() { place[c.g.order] = Some((i, k)) } }
    let aside = |m: &Glyph, b: &Glyph| 0f64.max(b.x - m.center).max(m.center - b.x - b.w);
    let off = |rows: &[Vec<Cell>], m: &Glyph, at: (usize, usize)| { let b = &rows[at.0][at.1].g; aside(m, b) + 0f64.max((b.y - m.y).abs() - 1.3 * m.size) };
    let beside = |m: &Glyph, back: bool| {
        for n in 1..6 {
            let i = if back { m.order.checked_sub(n)? } else { m.order + n };
            if let Some(p) = *place.get(i)? { return Some(p) }
            if !all[i].mark { return None }
        }
        None
    };
    let cost = |back| marks.iter().fold(0., |a, m| a + beside(m, back).map_or(1., |p| 1f64.min(off(&rows, m, p) / m.size)));
    let before = cost(true) < cost(false);
    for m in marks {
        if let Some(p) = beside(m, before).filter(|&p| off(&rows, m, p) < 0.45 * m.size) { rows[p.0][p.1].m.push(m); continue }
        let mut best = (f64::INFINITY, 0, 0);
        for (i, r) in rows.iter().enumerate().filter(|(i, _)| (heights[*i] - m.y).abs() < 1.3 * m.size) {
            for (k, Cell { g: b, .. }) in r.iter().enumerate() {
                let dx = aside(m, b); let d = dx * 3. + (b.y - m.y).abs() + (b.x + b.w / 2. - m.center).abs() * 0.05;
                if dx < 0.6 * m.size && d < best.0 { best = (d, i, k) }
            }
        }
        if best.0 < f64::INFINITY { rows[best.1][best.2].m.push(m) }
    }
    for c in rows.iter_mut().flatten() { c.m.sort_by_key(|k| rank(&k.text)) }
    rows.iter().map(|r| line(r, &blanks, flipped)).filter(|l| !l.text.is_empty()).collect()
}

struct Piece { text: String, gap: bool, strong: bool, digit: bool, bold: bool }
fn line(row: &[Cell], blanks: &[&Glyph], flipped: bool) -> Line {
    let (n, gs) = (row.len(), || row.iter().map(|c| &c.g));
    let size = gs().fold(0., |a: f64, g| a.max(g.size));
    let mut l = Line {
        size, y: gs().fold(0., |a, g| a + g.y) / n as f64, x: gs().fold(f64::INFINITY, |a, g| a.min(g.x)), right: gs().fold(f64::NEG_INFINITY, |a, g| a.max(g.right())),
        bold: gs().filter(|g| g.bold).count() * 2 > n, font: row[n / 2].g.font.to_string(), space: size * 0.3,
        arabic: gs().any(|g| vocab::has_arabic(&g.text)), ..Line::default()
    };
    if !l.arabic { return finish_latin(row, l) }

    // Each blank the file draws opens the one space nearest to it, however tight the font sets it.
    let mut blank = vec![false; n];
    for b in blanks.iter().filter(|b| (b.y - l.y).abs() < 0.6 * l.size) {
        let c = b.x + b.w / 2.; let (mut best, mut edge) = (((0.35 * l.size).min((l.x - c).abs()).min((l.right - c).abs()), 0), row[0].g.x);
        for (k, g) in gs().enumerate().skip(1) { let d = ((edge + g.x + g.w) / 2. - c).abs(); if d < best.0 { best = (d, k) } edge = edge.min(g.x) }
        if best.1 > 0 { blank[best.1] = true }
    }

    // Pieces from right to left, with a blank wherever the page shows one.
    let (mut out, mut left) = (Vec::<Piece>::new(), f64::INFINITY);
    for (at, Cell { g, m }) in row.iter().enumerate() {
        let mut t = g.text.to_string();
        for k in m {
            let above = k.y + k.mid > g.y + g.mid;
            let x = match &*k.text {
                "\u{E111}" | "\u{E114}" => if above { "\u{E111}" } else { "\u{E114}" },
                "\u{64B}" | "\u{64D}" if k.shaped => if above { "\u{64B}" } else { "\u{64D}" },
                "\u{64E}" | "\u{650}" if k.shaped => if above { "\u{64E}" } else { "\u{650}" },
                x => x,
            };
            let base = t.len() - letters(&t).next_back().map_or(0, str::len);
            if let Some(c) = dotted(&format!("{}{x}", &t[base..])) { t.truncate(base); t.push_str(c) } else if !x.contains(|c| ('\u{E110}'..='\u{E115}').contains(&c)) { t.push_str(x) }
        }
        t = undotted(&t);
        if g.shaped || flipped { if let Some(p) = pair(&t) { t = p.into() } }
        let gap = left < f64::INFINITY && (left - g.right() > space(g) || blank[at]);
        left = left.min(g.x);
        let Some(u) = t.chars().next() else { continue };
        let digit = t.chars().all(|c| matches!(c, '0'..='9' | '٠'..='٩' | '۰'..='۹'));
        out.push(Piece { gap, strong: !digit && u.is_alphabetic() && !('\u{590}'..='\u{8FF}').contains(&u), digit, bold: g.bold, text: t });
    }
    left_to_right(&mut out);

    let join = |bold: bool| clean(&out.iter().map(|p| format!("{}{}{}", if p.gap { " " } else { "" }, if bold && p.bold { "\u{E100}" } else { "" }, p.text)).collect::<String>());
    if gs().any(|g| g.bold) { l.strong = split(&join(true)).iter().map(|w| letters(w).any(|g| g == "\u{E100}")).collect() }
    l.text = join(false);
    let mut edge = l.right;
    for g in gs() { if edge - g.right() > space(g) { break } edge = edge.min(g.x); l.first = l.right - edge }
    l
}
/// Numbers and Latin words read left to right inside the line.
fn left_to_right(out: &mut [Piece]) {
    let mut i = 0;
    while i < out.len() {
        if !(out[i].strong || out[i].digit) { i += 1; continue }
        let (mut j, mut end, mut latin) = (i + 1, i + 1, out[i].strong);
        while j < out.len() {
            let p = &out[j]; let side = p.strong || p.digit;
            if side { end = j + 1; latin |= p.strong } else if vocab::has_arabic(&p.text) && !p.text.chars().all(|c| c == '٫' || c == '٬') { break }
            if !latin && j > end { break }
            if !latin && p.gap && !out[j..].iter().take_while(|p| !vocab::has_arabic(&p.text)).any(|p| p.strong) { if side { end = j } break }
            j += 1;
        }
        if !latin { // A number may hold one separator between digits, as in ٢٫٥ or 10:30.
            end = i + 1; let mut k = i + 1;
            while k < out.len() && !out[k].gap {
                if out[k].digit { end = k + 1; k += 1 } else if out.get(k + 1).is_some_and(|p| p.digit && !p.gap) && ".,:/٫٬".contains(&out[k].text) { k += 1 } else { break }
            }
        }
        let part = &mut out[i..end];
        let gaps: Vec<bool> = part.iter().map(|p| p.gap).collect(); part.reverse();
        for (k, p) in part.iter_mut().enumerate() { p.gap = gaps[if k == 0 { 0 } else { gaps.len() - k }]; if latin { if let Some(x) = pair(&p.text) { p.text = x.into() } } }
        i = end;
    }
}
/// Kufi leaves 0.13 between words and up to 0.10 inside one, after letters such as «ر».
fn space(g: &Glyph) -> f64 { if g.shaped && g.font.contains("Kufi") { 0.117 * g.size } else { 0.17 * g.size } }
fn rank(s: &str) -> u8 { match s.chars().next() { None => 3, Some('\u{E110}'.. | '\u{653}'..='\u{655}') => 0, Some('\u{651}') => 1, _ => 2 } }
fn finish_latin(row: &[Cell], mut l: Line) -> Line {
    let (mut last, mut t, mut done) = (f64::NEG_INFINITY, String::new(), false);
    let mut gs: Vec<&Glyph> = row.iter().map(|c| &c.g).collect(); gs.sort_by(|a, b| down(b.x, a.x));
    for g in gs {
        if last > f64::NEG_INFINITY && g.x - last > 0.17 * g.size { t.push(' '); if !done { l.first = last - l.x; done = true } }
        t.push_str(&g.text); last = last.max(g.right())
    }
    if !done { l.first = l.right - l.x }
    l.text = clean(&t); l
}

// MARK: page numbers and scene numbers

fn is_number(t: &str) -> bool {
    let x: Vec<&str> = letters(t).filter(|g| ![" ", ".", "-", "–", "—", "(", ")", "/"].contains(g)).collect(); let n = x.iter().filter(|g| is_numeric(g)).count();
    x.len() <= 5 && n > 0 && x.len() - n <= 1
}
/// Removes what the page adds around the script. Returns whether the scenes were numbered.
fn furniture(pages: &mut [Vec<Line>], size: &[(f64, f64)], arabic: bool) -> bool {
    // The same words at the very top or bottom of most pages are a running header.
    let key = |t: &str| letters(&vocab::key(t)).filter(|g| !is_numeric(g)).collect::<String>();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for p in pages.iter() {
        let mut ends: Vec<String> = p.first().into_iter().chain(p.last()).map(|l| key(&l.text)).collect(); ends.dedup();
        for t in ends { if letters(&t).nth(1).is_some() { *seen.entry(t).or_default() += 1 } }
    }
    let marks = [vocab::MORE, vocab::CONTD].map(|w| key(&format!("({w})")));
    let (mut headings, mut numbered, count) = (0, 0, pages.len());
    for (p, &(_, h)) in pages.iter_mut().zip(size) {
        let ys: Vec<f64> = p.iter().map(|l| l.y).collect();
        p.retain(|l| {
            if !(l.y > h * 0.87 || l.y < h * 0.11) { return true }
            if is_number(&l.text) { return false }
            // A header stands apart from the text. A name or «قطع» that happens to open many pages does not.
            if count <= 3 || alone(&l.text) || ys.iter().any(|y| (y - l.y).abs() > 3. && (y - l.y).abs() < 26.) { return true }
            let k = key(&l.text); marks.contains(&k) || seen.get(&k).copied().unwrap_or(0) * 2 <= count
        });
        for l in p.iter_mut().filter(|_| arabic) {
            // «١   داخلي. مكتب - ليل   ١»
            let w = split(&l.text); if w.len() <= 2 { continue }
            let first = is_number(w[0]); let mut inner = if first { &w[1..] } else { &w[..] };
            if first && inner.len() > 2 && inner[inner.len() - 1] == w[0] { inner = &inner[..inner.len() - 1] }
            let plain = Heading::parse(&l.text).is_some_and(|h| !h.location.is_empty()); let inner = inner.join(" ");
            if plain { headings += 1; if !first { continue } } else if first && Heading::parse(&inner).is_some_and(|h| !h.location.is_empty() && !h.time.is_empty()) { headings += 1 } else { continue }
            numbered += 1; l.text = inner; l.number = true;
        }
    }
    numbered > 0 && numbered * 2 > headings
}

// MARK: lines into paragraphs

/// How often each value comes up, after rounding to a step.
fn common(v: impl Iterator<Item = f64>, step: f64) -> BTreeMap<i64, usize> { let mut o = BTreeMap::new(); for x in v { *o.entry((x / step).round() as i64).or_default() += 1 } o }

/// Lines that never share a paragraph with anything.
fn alone(t: &str) -> bool {
    Heading::parse(t).is_some_and(|h| !h.location.is_empty() && !h.time.is_empty()) || vocab::count(t) < 60 && (vocab::is_transition(t) || vocab::is_shot(t) || vocab::is_end(t))
}

fn paragraphs(pages: &[Vec<Line>], size: &[(f64, f64)]) -> (Vec<Para>, bool) {
    let all: Vec<&Line> = pages.iter().flatten().filter(|l| !l.number).collect(); let total = all.len();
    // The edge most lines start from, taking the outermost one that is really used.
    let edges = common(all.iter().map(|l| l.right), 3.);
    let edge = edges.iter().rev().find(|e| e.1 * 25 >= total).or(edges.iter().max_by_key(|e| (e.1, e.0))).map_or(540., |e| *e.0 as f64 * 3.);
    let used = |right: f64| edges.get(&((right / 3.).round() as i64)).is_some_and(|&n| n >= 3.max(total / 40));
    let gaps: Vec<f64> = pages.iter().flat_map(|p| p.windows(2)).map(|w| w[0].y - w[1].y).filter(|&d| d > 4.).collect();
    // Usual distance between lines of one paragraph: the smallest that comes up often.
    let tally = common(gaps.iter().copied(), 1.); let most = tally.values().copied().max().unwrap_or(1);
    let pitch = tally.iter().find(|t| t.1 * 5 >= most).map_or(20., |t| *t.0 as f64);

    // How far left each column runs. Descriptions fill theirs, and the standard says how speech sits inside it.
    let widest = |indent: f64| all.iter().filter(move |l| (edge - l.right - indent).abs() < 5.).map(|l| l.right - l.x);
    let body = if widest(0.).count() > 5 { widest(0.).fold(0., f64::max) + 1. } else { standard::BODY_WIDTH };
    let column = |indent: f64| {
        if indent < 8. { return body }
        let widest = widest(indent).reduce(f64::max).unwrap_or(body);
        for k in [Kind::Dialogue, Kind::Parenthetical] {
            let e = standard::element(k); let w = body.min(standard::BODY_WIDTH) - e.start - e.end;
            if (e.start - indent).abs() < 8. && widest <= w + 4. { return w }
        }
        widest + 1.
    };
    let middle = |l: &Line, w: f64| if edge - l.right < 24. { 99. } else { ((l.x + l.right) / 2. - (edge - body / 2.)).abs().min(((l.x + l.right) / 2. - w / 2.).abs()) };
    // Some scripts centre every speech. Elsewhere a centred line is one that shares its edge with nothing else.
    let sized = || pages.iter().zip(size).flat_map(|(p, z)| p.iter().map(move |l| (l, z.0)));
    let centred = sized().filter(|(l, w)| middle(l, *w) < 2.).count() * 4 > total;
    let center = |l: &Line, w: f64| if centred { middle(l, w) < 4. } else { middle(l, w) < 12. && !used(l.right) };
    let middle_column = sized().filter(|(l, w)| center(l, *w)).map(|(l, _)| l.right - l.x).reduce(f64::max).unwrap_or(0.);
    let mut widths: HashMap<i64, f64> = HashMap::new();
    let mut wrapped = |a: &Line, b: &Line, both: bool| {
        let need = a.right - a.x + a.space + b.first;
        if both { need > middle_column + 1. } else { need > *widths.entry(((edge - a.right) / 4.) as i64).or_insert_with(|| column(edge - a.right)) - 1.5 }
    };
    // With space between paragraphs, lines without it belong together.
    let spaced = gaps.iter().filter(|&&g| g > pitch * 1.3).count() * 5 > gaps.len();
    let strong = |l: &Line| { let n = words(&l.text); if l.strong.len() == n { l.strong.clone() } else { vec![false; n] } };

    let (mut out, mut breaks, mut last, mut marks, mut carry) = (Vec::<Para>::new(), BTreeMap::<usize, Vec<(bool, &str)>>::new(), None::<&Line>, false, false);
    let more = format!("({})", vocab::key(vocab::MORE));
    for (p, &(width, _)) in pages.iter().zip(size) {
        let mut top = true;
        for l in p {
            if vocab::key(&l.text) == more { marks = true; carry = true; continue }
            if top && carry && Cue::new(&l.text).is_continued() { top = false; continue }
            let (indent, mid, mut joined) = ((edge - l.right).max(0.), center(l, width), false);
            let at = out.len().wrapping_sub(1);
            if let (Some(a), Some(q)) = (last.filter(|a| !l.number && !a.number), out.last_mut()) {
                let same_look = a.bold == l.bold && (a.size - l.size).abs() < 1.5;
                let both = mid && center(a, width); let same = both || (a.right - l.right).abs() < 5.;
                let (begins, closed) = (starts(&l.text, "("), starts(&q.text, "(") && last_in(&a.text, &[")"]));
                let heading = alone(&l.text) || alone(&q.text);
                let (flows, speech) = (wrapped(a, l, both), indent > 20.);
                let near = if top { speech || !last_in(&a.text, &[".", "!", "؟", "?", ":", "»", "…"]) } else { a.y - l.y < pitch * 1.22 };
                if same && same_look && near && !heading && !(begins && !flows) && !closed && (speech || flows || spaced && !top) && !(top && (a.bold || both && name_like(&l.text))) {
                    q.text.push(' '); q.text.push_str(&l.text); breaks.entry(at).or_default().push((flows, &l.text)); q.strong.extend(strong(l)); joined = true
                }
            }
            if !joined {
                if last.is_some_and(|a| !top && a.y - l.y > pitch * 1.3) { out.push(Para::default()) }
                out.push(Para { text: l.text.clone(), indent: if mid { 0. } else { indent }, center: mid, size: l.size, bold: l.bold, font: l.font.clone(), strong: strong(l), ..Para::default() })
            }
            last = Some(l); top = false; carry = false;
        }
        if !p.is_empty() { if let Some(q) = out.last_mut() { q.page_break_after = true } }
    }
    // Verse: once one line of a speech ends early, the writer ended them all, save a word or two that ran over.
    for (i, b) in breaks {
        if b.iter().all(|x| x.0) { continue }
        let length: usize = b.iter().map(|x| vocab::count(x.1) + 1).sum(); let t = &mut out[i].text;
        t.truncate(t.grapheme_indices(true).rev().nth(length - 1).map_or(0, |x| x.0));
        for (flows, x) in b { t.push(if flows && split(x).len() < 3 { ' ' } else { '\n' }); t.push_str(x) }
    }
    // A name set just like its speech, seen again and again on a first line, is a name.
    let named = |l: &str| vocab::key(&Cue::new(l).name);
    let mut names: HashMap<String, usize> = HashMap::new();
    for p in &out { if let Some((l, _)) = p.text.split_once('\n') { if name_like(l) { *names.entry(named(l)).or_default() += 1 } } }
    let mut all = Vec::with_capacity(out.len());
    for p in out {
        let ls: Vec<&str> = p.text.split('\n').collect(); let mut parts: Vec<Vec<&str>> = vec![vec![]];
        for (i, l) in ls.iter().enumerate() {
            // Centred speeches with no space between them run together, so there every such line begins a new one.
            let name = (i == 0 || p.center) && i + 1 < ls.len() && name_like(l) && names.get(&named(l)).is_some_and(|&n| n > 1);
            if name { parts.extend([vec![*l], vec![]]) } else if let Some(x) = parts.last_mut() { x.push(l) }
        }
        parts.retain(|x| !x.is_empty());
        if parts.len() < 2 { all.push(p); continue }
        let (mut used, n) = (0, parts.len());
        for (i, x) in parts.iter().enumerate() {
            let k = words(&x.join(" "));
            all.push(Para { strong: p.strong.iter().skip(used).take(k).copied().collect(), text: x.join("\n"), page_break_after: p.page_break_after && i == n - 1, ..p.clone() }); used += k;
        }
    }
    for p in &mut all { p.marked = mark_bold(p) }
    (all, marks)
}
/// The text with its bold words marked. Neighbouring ones are one stretch, spaces included.
fn mark_bold(p: &Para) -> String {
    if !p.strong.contains(&true) || p.strong.len() != words(&p.text) { return p.text.clone() }
    let (mut next, mut inside, mut between, mut m) = (p.strong.iter().copied().peekable(), false, true, String::new());
    for c in letters(&p.text) {
        let space = c == " " || c == "\n";
        if !space && between && next.next() == Some(true) && !inside { m.push(marked::BOLD_ON); inside = true }
        if space && inside && next.peek() != Some(&true) { m.push(marked::BOLD_OFF); inside = false }
        m.push_str(c); between = space;
    }
    if inside { m.push(marked::BOLD_OFF) }
    m
}

/// English pages: spacing becomes Fountain, which already knows these elements.
fn latin(pages: &[Vec<Line>]) -> Script {
    let all: Vec<&Line> = pages.iter().flatten().collect();
    let left = common(all.iter().map(|l| l.x), 3.).iter().find(|e| e.1 * 25 >= all.len()).map(|e| *e.0 as f64 * 3.).or(all.iter().map(|l| l.x).reduce(f64::min)).unwrap_or(72.);
    let indent = |l: &Line| l.x - left;
    let cue = |l: &Line| indent(l) > 90. && l.text == l.text.to_uppercase() && has_letter(&l.text) && !last_in(&l.text, &[":"]) && !starts(&l.text, "(");
    // How wide each column runs: a line that had no room for the next word wrapped by itself.
    let column = |l: &Line| (indent(l) / 12.).round() as i64;
    let mut widths: HashMap<i64, f64> = HashMap::new();
    for l in &all { let w = widths.entry(column(l)).or_default(); *w = w.max(l.right - l.x) }
    let (mut t, mut last, mut carry) = (String::new(), None::<&Line>, false);
    for p in pages {
        let mut top = true;
        for l in p {
            let k: String = letters(&l.text.to_uppercase()).filter(|g| is_letter(g)).collect();
            if starts(&l.text, "(") && k == "MORE" { carry = true; continue }
            if top && carry && k.ends_with("CONTD") { top = false; continue }
            if let Some(a) = last {
                let speech = indent(a) > 60. && indent(l) > 36. && !cue(l); let wrapped = a.right - a.x + a.space + l.first > widths.get(&column(a)).copied().unwrap_or(0.);
                let same = (a.x - l.x).abs() < 6.; let near = if top { speech || same && !a.text.is_empty() && !last_in(&a.text, &[".", "!", "?", ":"]) } else { a.y - l.y <= 1.5 * l.size };
                t.push_str(if near && same && !cue(l) && wrapped { " " } else if near && !cue(l) && (same || speech) { "\n" } else { "\n\n" });
            }
            t.push_str(&l.text); last = Some(l); top = false; carry = false;
        }
    }
    fountain::parse(&t)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pdf(content: &str, extra: &str) -> Vec<u8> {
        format!("%PDF-1.4\n1 0 obj<</Pages 2 0 R>>endobj 2 0 obj<</Kids[3 0 R]/Count 1>>endobj 3 0 obj<</Type/Page/Contents 4 0 R/Resources<</Font<</F<</Subtype/Type1>>>>>>>>endobj 4 0 obj<<>>stream\n{content}\nendstream endobj trailer<</Root 1 0 R{extra}>>").into_bytes()
    }
    #[test] fn reads_or_says_why() {
        let page = "BT /F 12 Tf 72 700 Td (INT. ROOM - DAY) Tj 0 -40 Td (A clock ticks.) Tj ET";
        let s = read(&pdf(page, "")).unwrap();
        assert_eq!(s.blocks.iter().map(|b| b.kind).collect::<Vec<_>>(), [Kind::Scene, Kind::Action]);
        assert_eq!(read(&pdf(page, "/Encrypt 9 0 R")), Err(ImportError::Locked));
        assert_eq!(read(&pdf("BI x\nEI ", "")), Err(ImportError::Scanned));
        assert_eq!(read(&pdf("", "")), Err(ImportError::Empty));
        assert_eq!(read(&[b"%PDF-1.4\n1 0 obj ".to_vec(), vec![b'['; 100_000], vec![b')'; 100_000]].concat()), Err(ImportError::Empty));
    }
    #[test] fn joined_shapes_become_plain_letters() {
        for (a, b) in [("ﺳ", "س"), ("ﻵ", "لآ"), ("ﺍ\u{64E}\u{654}", "أ\u{64E}"), ("س", "س")] { assert_eq!(&*plain(&a.into()), b) }
        assert_eq!(undotted("ٮٮ\u{64E}"), "ىٮ\u{64E}");
    }
}
