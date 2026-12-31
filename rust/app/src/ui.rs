//! The pieces every view is built from. A view is drawn afresh each time, and leaves behind the places that can be clicked.
use crate::{gfx::*, icons::{Icon, OUTLINES}, letters::{self, Font, Letters, Line, UI, UI_BOLD}};
use std::{collections::HashMap, hash::{Hash, Hasher}, rc::Rc};
use tiny_skia::{PathBuilder, Transform};

/// Black is the writer's. Blue ink is the app's. Red appears only when something breaks the standard.
#[derive(Clone, Copy, PartialEq)]
pub struct Theme { pub dark: bool, pub desk: Color, pub panel: Color, pub page: Color, pub text: Color, pub muted: Color, pub line: Color, pub ink: Color, pub red: Color, pub amber: Color, pub field: Color, pub raised: Color, pub colors: [Color; 6], pub shade: f32 }
pub const LIGHT: Theme = Theme { dark: false, desk: 0xDDE1E6, panel: 0xF3F5F7, page: 0xFFFFFF, text: 0x14161A, muted: 0x5F6773, line: 0xCDD2D9, ink: 0x2142C7, red: 0xC22F1D, amber: 0x8F5A00, field: 0xFFFFFF, raised: 0xFFFFFF, colors: [0xCDD2D9, 0x2142C7, 0x0F7B6C, 0xB7791F, 0xC22F1D, 0x7A3E9D], shade: 0.24 };
pub const DARK: Theme = Theme { dark: true, desk: 0x0F1114, panel: 0x1C1F24, page: 0x2B2F36, text: 0xF1F2F4, muted: 0x969EAA, line: 0x363B43, ink: 0x93A8FF, red: 0xFF8A78, amber: 0xF0B75A, field: 0x14161A, raised: 0x4A505B, colors: [0x363B43, 0x93A8FF, 0x5CCDB9, 0xF0B75A, 0xFF8A78, 0xCB97EA], shade: 0.5 };
impl Theme {
    /// The colours on a sheet of paper, which can stay white in the dark.
    pub fn paper(&self, white: bool) -> Theme { if self.dark && white { Theme { page: LIGHT.page, text: LIGHT.text, ink: LIGHT.ink, muted: LIGHT.muted, ..*self } } else { *self } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor { Arrow, Text, Hand, Grab }
pub struct Hit<A> { pub r: Rect, pub act: A, pub cursor: Cursor, pub tip: Option<String> }
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side { Start, Middle, End }

#[derive(Default)]
pub struct Shelf { lines: HashMap<u64, Rc<Line>>, cuts: HashMap<u64, String> }

pub struct Ui<'a, A> {
    pub c: Canvas<'a>, pub l: &'a mut Letters, pub shelf: &'a mut Shelf, pub t: Theme,
    /// English runs from the left; the Arabic interface is its mirror.
    pub en: bool, pub mouse: (f32, f32), pub hits: Vec<Hit<A>>,
}
fn hash(x: impl Hash) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); x.hash(&mut h); h.finish() }
/// The direction a text reads in: that of its first letter.
pub fn reads_rtl(t: &str, or: bool) -> bool {
    use unicode_bidi::{bidi_class, BidiClass::*};
    t.chars().find_map(|c| match bidi_class(c) { L => Some(false), R | AL => Some(true), _ => None }).unwrap_or(or)
}
impl<'a, A: Clone + PartialEq> Ui<'a, A> {
    /// Places something `w` wide at a distance from the start of `area`, whichever side that is.
    pub fn at(&self, area: Rect, start: f32, w: f32) -> f32 { if self.en { area.x + start } else { area.right() - start - w } }
    pub fn part(&self, area: Rect, start: f32, w: f32) -> Rect { rect(self.at(area, start, w), area.y, w, area.h) }
    pub fn line(&mut self, t: &str, f: Font, size: f32, rtl: bool) -> Rc<Line> {
        if self.shelf.lines.len() > 3000 { self.shelf.lines.clear(); self.shelf.cuts.clear() }
        let k = hash((t, f, size.to_bits(), rtl)); if let Some(l) = self.shelf.lines.get(&k) { return l.clone() }
        let l = Rc::new(self.l.plain(t, f, size, rtl)); self.shelf.lines.insert(k, l.clone()); l
    }
    pub fn width(&mut self, t: &str, f: Font, size: f32) -> f32 { let r = reads_rtl(t, !self.en); self.line(t, f, size, r).width }
    /// Text in a box, centred on its height, cut with «…» if it is too long. Returns the width drawn.
    pub fn text(&mut self, r: Rect, t: &str, f: Font, size: f32, c: Color, side: Side) -> f32 {
        if t.is_empty() || r.w <= 0. { return 0. }
        let rtl = reads_rtl(t, !self.en); let mut l = self.line(t, f, size, rtl);
        if l.width > r.w + 0.5 {
            let k = hash((t, f, size.to_bits(), r.w.to_bits()));
            let s = match self.shelf.cuts.get(&k) { Some(s) => s.clone(), None => {
                let ends: Vec<usize> = t.char_indices().map(|c| c.0).collect(); let (mut a, mut b) = (0, ends.len());
                while a + 1 < b { let m = (a + b) / 2; if self.l.plain(&format!("{}…", t[..ends[m]].trim_end()), f, size, rtl).width <= r.w { a = m } else { b = m } }
                let s = format!("{}…", t[..ends[a]].trim_end()); self.shelf.cuts.insert(k, s.clone()); s
            } };
            l = self.line(&s, f, size, rtl);
        }
        let w = l.width; let x = match (side, self.en) { (Side::Middle, _) => r.x + (r.w - w) / 2., (Side::Start, true) | (Side::End, false) => r.x, _ => r.right() - w };
        let y = r.y + self.l.baseline(f, size, r.h); self.l.draw(&mut self.c, &l, x, y, 1., size, c, 1.); w
    }
    /// Text over several lines, `gap` apart. Returns how many lines there were.
    pub fn para(&mut self, r: Rect, t: &str, f: Font, size: f32, c: Color, gap: f32, most: usize) -> usize {
        let rtl = reads_rtl(t, !self.en); let all = self.l.wrap(t, &[(0..t.len(), f)], size, r.w, rtl); let n = all.len().min(most);
        for (i, l) in all[..n].iter().enumerate() {
            // The last line that fits takes the rest, so what is left out shows as «…».
            let s = if i + 1 == n { &t[l.start..] } else { &t[l.clone()] };
            self.text(rect(r.x, r.y + i as f32 * gap, r.w, gap), s.split('\n').next().unwrap_or("").trim_end(), f, size, c, Side::Start);
        }
        n
    }
    pub fn icon(&mut self, i: Icon, cx: f32, cy: f32, size: f32, c: Color) { self.draw_icon(i, cx, cy, size, c, false) }
    /// An arrow that points along the reading direction.
    pub fn arrow(&mut self, i: Icon, cx: f32, cy: f32, size: f32, c: Color) { let f = !self.en; self.draw_icon(i, cx, cy, size, c, f) }
    fn draw_icon(&mut self, i: Icon, cx: f32, cy: f32, size: f32, c: Color, flip: bool) {
        let px = size * self.c.s; let key = (i as usize * 2 + flip as usize, (px * 8.) as u32);
        let m = self.l.icons.entry(key).or_insert_with(|| {
            let mut b = PathBuilder::new();
            let o = OUTLINES[i as usize]; let mut marks = o.match_indices(|c: char| c.is_ascii_uppercase()).peekable();
            while let Some((at, kind)) = marks.next() {
                let n: Vec<f32> = o[at + 1..marks.peek().map_or(o.len(), |m| m.0)].split_whitespace().filter_map(|v| v.parse().ok()).collect();
                match (kind, n.len()) { ("M", 2) => b.move_to(n[0], n[1]), ("L", 2) => b.line_to(n[0], n[1]), ("Q", 4) => b.quad_to(n[0], n[1], n[2], n[3]), ("C", 6) => b.cubic_to(n[0], n[1], n[2], n[3], n[4], n[5]), ("Z", _) => b.close(), _ => {} }
            }
            let k = px / 24.; let t = if flip { Transform::from_row(-k, 0., 0., k, px, 0.) } else { Transform::from_scale(k, k) };
            // Small drawings get a slightly heavier line, or they fade.
            cover(&b.finish()?, t, Some(if size < 16. { 2. } else { 1.75 }))
        });
        if let Some(m) = m { let s = self.c.s; self.c.stamp(m, ((cx - size / 2.) * s).round() as i32, ((cy - size / 2.) * s).round() as i32, c, 1.) }
    }
    pub fn hover(&self, r: Rect) -> bool { r.has(self.mouse.0, self.mouse.1) && self.c.clipped().has(self.mouse.0, self.mouse.1) }
    pub fn hit(&mut self, r: Rect, act: A) -> bool { self.spot(r, act, Cursor::Arrow, None) }
    pub fn spot(&mut self, r: Rect, act: A, cursor: Cursor, tip: Option<String>) -> bool {
        let v = r.meet(&self.c.clipped()); if v.w <= 0. || v.h <= 0. { return false }
        let h = self.hover(r); self.hits.push(Hit { r: v, act, cursor, tip }); h
    }
    /// A tint of the text colour, for things under the pointer.
    pub fn wash(&mut self, r: Rect, radius: f32, a: f32) { let c = self.t.text; self.c.round_tint(r, radius, c, a) }
    pub fn inked(&mut self, r: Rect, radius: f32, a: f32) { let c = self.t.ink; self.c.round_tint(r, radius, c, a) }
    pub fn button(&mut self, r: Rect, label: &str, act: A) {
        let h = self.hit(r, act); let (f, l) = (self.t.field, if h { self.t.ink } else { self.t.line });
        self.c.round(r, 5., f); self.c.outline(r, 5., 1., l); let c = self.t.text; self.text(r, label, UI, 13., c, Side::Middle);
    }
    pub fn primary(&mut self, r: Rect, label: &str, act: A) { let h = self.hit(r, act); let c = if h { mix(self.t.text, self.t.ink, 0.12) } else { self.t.ink }; self.c.round(r, 5., c); let c = self.t.page; self.text(r, label, UI_BOLD, 13., c, Side::Middle); }
    pub fn link(&mut self, r: Rect, label: &str, act: A, size: f32) { let c = self.t.ink; let w = self.text(r, label, UI, size, c, Side::Start); let x = self.at(r, 0., w); let q = rect(x, r.y, w, r.h); if self.spot(q, act, Cursor::Hand, None) { self.c.fill(rect(x, r.cy() + size * 0.55, w, 1.), c) } }
    /// The floating box that menus and lists sit in.
    pub fn sheet(&mut self, r: Rect) { self.c.shadow(r, 6., 16., 0.24); let (p, l) = (self.t.panel, self.t.line); self.c.round(r, 8., p); self.c.outline(r, 8., 1., l) }
}

// MARK: text boxes

/// The text box being typed in.
#[derive(Debug, Clone, Default)]
pub struct Field { pub text: String, pub caret: usize, pub anchor: usize, pub multi: bool, pub scroll: f32, past: Vec<(String, usize)>, next: Vec<(String, usize)>, typing: bool }
impl Field {
    pub fn new(text: &str, multi: bool) -> Field { Field { text: text.into(), caret: text.len(), anchor: text.len(), multi, ..Default::default() } }
    pub fn range(&self) -> std::ops::Range<usize> { self.caret.min(self.anchor)..self.caret.max(self.anchor) }
    pub fn selected(&self) -> &str { &self.text[self.range()] }
    fn keep(&mut self, typing: bool) { if !(typing && self.typing) { self.past.push((self.text.clone(), self.caret)); if self.past.len() > 200 { self.past.remove(0); } } self.typing = typing; self.next.clear() }
    pub fn insert(&mut self, t: &str) {
        let t = waraq_core::plain_lines(t); let t = if self.multi { t } else { t.replace('\n', " ") }; self.keep(self.anchor == self.caret && !t.contains(' '));
        let r = self.range(); self.text.replace_range(r.clone(), &t); self.caret = r.start + t.len(); self.anchor = self.caret;
    }
    pub fn undo(&mut self, back: bool) { let (a, b) = if back { (&mut self.past, &mut self.next) } else { (&mut self.next, &mut self.past) }; if let Some((t, c)) = a.pop() { b.push((std::mem::replace(&mut self.text, t), self.caret)); self.caret = c; self.anchor = c; self.typing = false } }
    pub fn step(&self, on: bool, word: bool) -> usize {
        use unicode_segmentation::UnicodeSegmentation as U; let (a, b) = self.text.split_at(self.caret); let solid = |w: &str| w.chars().any(char::is_alphanumeric);
        match (on, word) {
            (true, false) => self.caret + U::graphemes(b, true).next().map_or(0, str::len), (false, false) => self.caret - U::graphemes(a, true).next_back().map_or(0, str::len),
            (true, true) => { let mut n = self.caret; for w in b.split_word_bounds() { n += w.len(); if solid(w) { break } } n } (false, true) => { let mut n = self.caret; for w in a.split_word_bounds().rev() { n -= w.len(); if solid(w) { break } } n }
        }
    }
    pub fn go(&mut self, to: usize, extend: bool) { self.caret = to; if !extend { self.anchor = to } self.typing = false }
    pub fn delete(&mut self, back: bool, word: bool) { self.keep(false); if self.caret == self.anchor { self.anchor = self.step(!back, word) } let r = self.range(); self.text.replace_range(r.clone(), ""); self.caret = r.start; self.anchor = r.start }
}
/// How a text box lays out its text: its lines, and where each starts.
pub struct Box { pub lines: Vec<std::ops::Range<usize>>, pub rtl: bool, pub inner: Rect, pub gap: f32, pub size: f32 }
impl Box {
    pub fn new(l: &mut Letters, r: Rect, text: &str, multi: bool, en: bool, size: f32) -> Box {
        let gap = size * 1.7; let rtl = reads_rtl(text, !en); let inner = if multi { r } else { rect(r.x, r.cy() - gap / 2., r.w, gap) };
        let lines = if multi { l.wrap(text, &[(0..text.len(), UI)], size, r.w, rtl) } else { vec![0..text.len()] }; Box { lines, rtl, inner, gap, size }
    }
    pub fn row(&self, at: usize) -> usize { self.lines.iter().rposition(|r| r.start <= at).unwrap_or(0) }
    fn line(&self, l: &mut Letters, text: &str, row: usize) -> (Line, f32) { let n = l.plain(&text[self.lines[row].clone()], UI, self.size, self.rtl); let x = if self.rtl { self.inner.right() - n.width } else { self.inner.x }; (n, x) }
    pub fn caret(&self, l: &mut Letters, text: &str, at: usize) -> (f32, usize) { let row = self.row(at); let (n, x) = self.line(l, text, row); let r = self.lines[row].clone(); (x + letters::stops(&text[r.clone()], &n, self.rtl).iter().rev().find(|s| s.0 <= at - r.start).map_or(0., |s| s.1), row) }
    pub fn hit(&self, l: &mut Letters, text: &str, x: f32, row: usize) -> usize { let row = row.min(self.lines.len() - 1); let (n, left) = self.line(l, text, row); let r = self.lines[row].clone(); r.start + letters::stops(&text[r.clone()], &n, self.rtl).iter().min_by(|a, b| (a.1 + left - x).abs().total_cmp(&(b.1 + left - x).abs())).map_or(0, |s| s.0) }
}
/// Parts of a line covered by a stretch of its text, as (left, width).
pub fn covered(l: &Line, r: std::ops::Range<usize>) -> Vec<(f32, f32)> {
    let (mut o, mut x): (Vec<(f32, f32)>, f32) = (vec![], 0.);
    for g in &l.glyphs { if r.contains(&(g.at as usize)) { match o.last_mut() { Some(b) if (b.0 + b.1 - x).abs() < 0.01 => b.1 += g.advance, _ => o.push((x, g.advance)) } } x += g.advance }
    o
}
