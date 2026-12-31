//! The script being written: its paragraphs, the caret, and everything that can be undone.
//! Every change goes through `splice`, so undo, page layout and saving all see the same thing.
use std::{collections::HashSet, ops::Range};
use unicode_segmentation::UnicodeSegmentation;
use waraq_core::{emphasis::{self, Emphasis}, flow::{self, Step as Flow}, plain_lines, smart::Suggestion, text::{Cue, Heading}, utf16_len, Block, Kind, SceneMeta, Settings, TitlePage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos { pub block: usize, /** A byte offset, always between letters. */ pub at: usize }
pub fn pos(block: usize, at: usize) -> Pos { Pos { block, at } }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style { pub bold: bool, pub underline: bool, pub strike: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark { Bold, Underline, Strike }
impl Style { pub fn get(self, m: Mark) -> bool { match m { Mark::Bold => self.bold, Mark::Underline => self.underline, Mark::Strike => self.strike } } pub fn set(&mut self, m: Mark, on: bool) { match m { Mark::Bold => self.bold = on, Mark::Underline => self.underline = on, Mark::Strike => self.strike = on } } }

struct Patch { at: usize, old: Vec<Block>, new: Vec<Block> }
struct Edit { patches: Vec<Patch>, before: (Pos, Pos), after: (Pos, Pos) }
/// Typing that follows on from typing is one step. Anything else stands alone.
#[derive(Clone, Copy, PartialEq)]
enum Run { None, Typing, Deleting }
const DEPTH: usize = 2000;

pub struct Doc {
    pub blocks: Vec<Block>, pub title: TitlePage, pub settings: Settings,
    pub anchor: Pos, pub head: Pos,
    /// What the next typed letter looks like, if the writer chose it.
    pub stored: Option<Style>,
    /// Goes up with every change to the text.
    pub version: u64,
    /// Blocks changed since the page layout last looked: (at, removed, inserted).
    pub touched: Vec<(usize, usize, usize)>,
    /// Milliseconds, from the app's clock.
    pub now: u64,
    undo: Vec<Edit>, redo: Vec<Edit>, open: Option<Edit>, run: (Run, u64, Pos), new_ids: bool,
}

fn uid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let r = |n: u64| { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_u64(n); h.finish() };
    let (a, b) = (r(1), r(2));
    format!("{:08X}-{:04X}-4{:03X}-{:04X}-{:012X}", a >> 32, a >> 16 & 0xFFFF, a & 0xFFF, 0x8000 | b >> 48 & 0x3FFF, b & 0xFFFF_FFFF_FFFF)
}
fn style_at(b: &Block, unit: i64) -> Style { b.emphasis.iter().find(|e| e.start <= unit && e.end() > unit).map_or(Style::default(), |e| Style { bold: e.bold, underline: e.underline, strike: e.strike }) }
/// Part of a block, with its emphasis.
fn cut(b: &Block, r: Range<usize>) -> Block {
    let (a, z) = (emphasis::units_at(&b.text, r.start) as i64, emphasis::units_at(&b.text, r.end) as i64);
    let mut o = b.clone(); o.text = b.text[r].to_string();
    o.emphasis = b.emphasis.iter().filter_map(|e| { let (s, t) = (e.start.max(a), e.end().min(z)); (t > s).then(|| Emphasis { start: s - a, length: t - s, ..*e }) }).collect(); o
}
/// `a` followed by `b`, keeping the identity of `a`.
fn join(a: &Block, b: &Block) -> Block {
    let mut o = a.clone(); let n = utf16_len(&a.text) as i64; o.text.push_str(&b.text);
    let e: Vec<_> = a.emphasis.iter().copied().chain(b.emphasis.iter().map(|e| Emphasis { start: e.start + n, ..*e })).collect();
    o.emphasis = emphasis::tidy(&e, utf16_len(&o.text)); o
}
fn styled(t: &str, s: Style) -> Block { let mut b = Block::new(Kind::Action, t); if s != Style::default() && !t.is_empty() { b.emphasis = vec![Emphasis { start: 0, length: utf16_len(t) as i64, bold: s.bold, underline: s.underline, strike: s.strike }] } b }
/// `b` with one stretch of its text replaced.
fn patched(b: &Block, r: Range<usize>, t: &str, s: Style) -> Block { let (a, m, z) = (cut(b, 0..r.start), styled(t, s), cut(b, r.end..b.text.len())); let mut o = join(&join(&a, &m), &z); o.bookmark = b.bookmark; o }
/// The stretch that differs between two texts: (start, end in old, end in new), between whole characters.
fn difference(old: &str, new: &str) -> (usize, usize, usize) {
    let a: usize = old.chars().zip(new.chars()).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum();
    let z: usize = old[a..].chars().rev().zip(new[a..].chars().rev()).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum();
    (a, old.len() - z, new.len() - z)
}

impl Doc {
    pub fn new(mut blocks: Vec<Block>, title: TitlePage, settings: Settings) -> Doc {
        if blocks.is_empty() { blocks.push(Block::new(Kind::Action, "")) }
        let n = blocks.len();
        let mut d = Doc { blocks: vec![], title, settings, anchor: pos(0, 0), head: pos(0, 0), stored: None, version: 1, touched: vec![(0, 0, n)], now: 0, undo: vec![], redo: vec![], open: None, run: (Run::None, 0, pos(0, 0)), new_ids: false };
        d.blocks = blocks; d.tidy(0..n); d
    }
    pub fn text(&self, i: usize) -> &str { &self.blocks[i].text }
    pub fn end(&self, i: usize) -> Pos { pos(i, self.blocks[i].text.len()) }
    pub fn last(&self) -> Pos { self.end(self.blocks.len() - 1) }
    pub fn index(&self) -> usize { self.head.block }
    pub fn kind(&self) -> Kind { self.blocks[self.head.block].kind }
    pub fn is_empty(&self) -> bool { self.anchor == self.head }
    pub fn range(&self) -> (Pos, Pos) { (self.anchor.min(self.head), self.anchor.max(self.head)) }
    pub fn place(&mut self, p: Pos) { self.select(p, p) }
    pub fn select(&mut self, a: Pos, h: Pos) { let (a, h) = (self.snap(a), self.snap(h)); if (a, h) != (self.anchor, self.head) { self.anchor = a; self.head = h; self.stored = None; if self.open.is_none() { self.run.0 = Run::None } } }
    /// The nearest place a caret may stand.
    fn snap(&self, p: Pos) -> Pos {
        let block = p.block.min(self.blocks.len() - 1); let t = &self.blocks[block].text; let mut at = p.at.min(t.len());
        while !t.is_char_boundary(at) { at -= 1 }
        pos(block, at)
    }

    // MARK: changes

    fn begin(&mut self) { if self.open.is_none() { self.open = Some(Edit { patches: vec![], before: (self.anchor, self.head), after: (self.anchor, self.head) }) } }
    fn splice(&mut self, r: Range<usize>, new: Vec<Block>) {
        self.begin();
        self.new_ids |= new.iter().any(|b| b.kind == Kind::Scene);
        let n = new.len(); let old: Vec<Block> = self.blocks.splice(r.clone(), new).collect();
        self.touched.push((r.start, old.len(), n)); self.version += 1;
        self.tidy(r.start..r.start + n);
        let new = self.blocks[r.start..r.start + n].to_vec();
        self.open.as_mut().unwrap().patches.push(Patch { at: r.start, old, new });
    }
    /// What must be true of every block, however it got here.
    fn tidy(&mut self, r: Range<usize>) {
        for b in &mut self.blocks[r] {
            if b.kind == Kind::Scene { if b.id.is_none() { b.id = Some(uid()) } if b.meta.as_ref().is_some_and(|m| m.is_empty()) { b.meta = None } } else { b.id = None; b.meta = None }
            if b.text.is_empty() { b.bookmark = false }
            if !b.kind.takes_emphasis() { b.emphasis.clear() }
        }
    }
    fn commit(&mut self, run: Run) {
        if self.new_ids {
            // Copying a heading copies its identity; every scene needs its own.
            self.new_ids = false; let mut seen = HashSet::new();
            let twice: Vec<usize> = (0..self.blocks.len()).filter(|&i| self.blocks[i].id.as_ref().is_some_and(|id| !seen.insert(id.clone()))).collect();
            for i in twice { let mut b = self.blocks[i].clone(); b.id = Some(uid()); b.meta = None; self.splice(i..i + 1, vec![b]); self.new_ids = false }
        }
        let Some(mut e) = self.open.take() else { return };
        if e.patches.is_empty() { return }
        self.anchor = self.snap(self.anchor); self.head = self.snap(self.head); e.after = (self.anchor, self.head); self.redo.clear();
        let follows = run != Run::None && self.run.0 == run && self.now.saturating_sub(self.run.1) < 700 && self.run.2 == e.before.1 && e.before.0 == e.before.1;
        match self.undo.last_mut() {
            Some(l) if follows => {
                // Typing in one block keeps one patch, not one for every letter.
                match (l.patches.last_mut(), e.patches.len()) { (Some(p), 1) if p.at == e.patches[0].at && p.new.len() == 1 && e.patches[0].old.len() == 1 && e.patches[0].new.len() == 1 => p.new = std::mem::take(&mut e.patches[0].new), _ => l.patches.append(&mut e.patches) }
                l.after = e.after;
            }
            _ => { self.undo.push(e); if self.undo.len() > DEPTH { self.undo.remove(0); } }
        }
        self.run = (run, self.now, self.head);
    }
    fn play(&mut self, e: &Edit, back: bool) {
        let mut put = |at: usize, gone: usize, new: &[Block]| { self.blocks.splice(at..at + gone, new.iter().cloned()); self.touched.push((at, gone, new.len())) };
        if back { for p in e.patches.iter().rev() { put(p.at, p.new.len(), &p.old) } } else { for p in &e.patches { put(p.at, p.old.len(), &p.new) } }
        let (a, h) = if back { e.before } else { e.after }; self.version += 1; self.run.0 = Run::None; self.stored = None;
        self.anchor = self.snap(a); self.head = self.snap(h);
    }
    pub fn undo(&mut self) -> bool { let Some(e) = self.undo.pop() else { return false }; self.play(&e, true); self.redo.push(e); true }
    pub fn redo(&mut self) -> bool { let Some(e) = self.redo.pop() else { return false }; self.play(&e, false); self.undo.push(e); true }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }

    fn erase(&mut self) {
        let (a, z) = self.range(); if a == z { return }
        let first = cut(&self.blocks[a.block], 0..a.at); let tail = cut(&self.blocks[z.block], z.at..self.blocks[z.block].text.len());
        // A line that is taken out whole gives way to the one after it.
        let mut b = if a.at == 0 && a.block != z.block && !tail.text.is_empty() { tail } else { join(&first, &tail) };
        if a.block == z.block { b.bookmark = self.blocks[a.block].bookmark }
        self.splice(a.block..z.block + 1, vec![b]); self.anchor = a; self.head = a;
    }
    /// The look of whatever is typed now: chosen, or carried on from the letter before.
    pub fn style(&self) -> Style {
        if let Some(s) = self.stored { return s }
        let (a, z) = self.range(); let b = &self.blocks[a.block]; let u = emphasis::units_at(&b.text, a.at) as i64;
        if a == z && u > 0 { style_at(b, u - 1) } else { style_at(b, u) }
    }

    // MARK: typing

    pub fn insert(&mut self, t: &str) {
        let t: String = plain_lines(t); if t.is_empty() { return }
        self.begin();
        if self.is_empty() && self.typed(&t) { self.commit(Run::None); return }
        let s = self.style(); let plain = self.is_empty(); self.erase();
        let p = self.head; let b = patched(&self.blocks[p.block], p.at..p.at, &t, s);
        self.splice(p.block..p.block + 1, vec![b]); self.head = pos(p.block, p.at + t.len()); self.anchor = self.head;
        self.commit(if plain && !t.contains('\n') { Run::Typing } else { Run::None });
    }
    /// «داخلي.» in an action line starts a scene; «(» in a speech starts a direction.
    fn typed(&mut self, t: &str) -> bool {
        let (p, k) = (self.head, self.kind()); let b = &self.blocks[p.block];
        if p.at != b.text.len() || p.at > 40 || !matches!(k, Kind::Action | Kind::Dialogue) { return false }
        let now = format!("{}{t}", b.text); let Some(kind) = flow::detect(&now, k) else { return false };
        let at = now.len(); let mut n = b.clone(); n.kind = kind; n.text = now; n.emphasis.clear();
        if kind == Kind::Parenthetical { n.text.push(')') }
        self.splice(p.block..p.block + 1, vec![n]); self.place(pos(p.block, at)); true
    }
    pub fn delete(&mut self, back: bool, word: bool) {
        self.begin(); let run = if self.is_empty() && !word { Run::Deleting } else { Run::None };
        if !self.is_empty() { self.erase(); self.commit(Run::None); return }
        let p = self.head; let n = self.blocks.len(); let len = self.blocks[p.block].text.len();
        if back && p.at == 0 || !back && p.at == len {
            let i = if back { p.block } else { p.block + 1 };
            if i == 0 {
                // Nothing before the first line; an empty one goes back to being plain.
                if back && len == 0 && self.kind() != Kind::Action { let mut b = self.blocks[0].clone(); b.kind = Kind::Action; self.splice(0..1, vec![b]) }
            } else if i < n {
                let (a, b) = (&self.blocks[i - 1], &self.blocks[i]); let at = a.text.len();
                let j = if a.text.is_empty() { b.clone() } else { join(a, b) };
                self.splice(i - 1..i + 1, vec![j]); self.place(pos(i - 1, at));
            }
            self.commit(Run::None); return;
        }
        let to = if word { self.word(p, !back) } else { self.letter(p, !back) };
        self.anchor = p.min(to); self.head = p.max(to); self.erase(); self.commit(run);
    }
    /// The next caret place, in reading order.
    pub fn letter(&self, p: Pos, on: bool) -> Pos {
        let t = self.text(p.block);
        if on { match t[p.at..].graphemes(true).next() { Some(g) => pos(p.block, p.at + g.len()), None if p.block + 1 < self.blocks.len() => pos(p.block + 1, 0), None => p } }
        else { match t[..p.at].graphemes(true).next_back() { Some(g) => pos(p.block, p.at - g.len()), None if p.block > 0 => self.end(p.block - 1), None => p } }
    }
    /// The next word edge, in reading order.
    pub fn word(&self, p: Pos, on: bool) -> Pos {
        let t = self.text(p.block); let solid = |w: &str| w.chars().any(|c| c.is_alphanumeric());
        if on { if p.at == t.len() { return self.letter(p, true) } let mut at = p.at; for w in t[p.at..].split_word_bounds() { at += w.len(); if solid(w) { break } } pos(p.block, at) }
        else { if p.at == 0 { return self.letter(p, false) } let mut at = p.at; for w in t[..p.at].split_word_bounds().rev() { at -= w.len(); if solid(w) { break } } pos(p.block, at) }
    }
    pub fn word_at(&self, p: Pos) -> (Pos, Pos) {
        let t = self.text(p.block); let mut at = 0;
        for w in t.split_word_bounds() { if p.at < at + w.len() || at + w.len() == t.len() { return (pos(p.block, at), pos(p.block, at + w.len())) } at += w.len() }
        (p, p)
    }

    // MARK: moving between elements

    pub fn set_kind(&mut self, k: Kind) {
        self.begin(); let (a, z) = self.range();
        let new: Vec<Block> = self.blocks[a.block..=z.block].iter().map(|b| Block { kind: k, ..b.clone() }).collect();
        if new.iter().zip(&self.blocks[a.block..=z.block]).any(|(x, y)| x.kind != y.kind) { self.splice(a.block..z.block + 1, new) }
        if k == Kind::Parenthetical && self.text(self.head.block).is_empty() { let i = self.head.block; let mut b = self.blocks[i].clone(); b.text = "()".into(); self.splice(i..i + 1, vec![b]); self.place(pos(i, 1)) }
        self.stored = None; self.commit(Run::None);
    }
    /// Return and Tab. The rules come from the engine; this carries them out as one undoable step.
    pub fn step(&mut self, tab: bool) {
        self.begin(); self.erase();
        let (p, k) = (self.head, self.kind()); let i = p.block; let mut b = self.blocks[i].clone();
        if k == Kind::Parenthetical && b.text.chars().all(|c| "() ".contains(c)) { b.text.clear(); b.emphasis.clear() }
        let empty = b.text.is_empty();
        let next = match if tab { flow::on_tab(k, empty) } else { flow::on_return(k, empty) } {
            Flow::Convert(n) => { if b != self.blocks[i] { self.splice(i..i + 1, vec![b]); self.place(pos(i, 0)) } self.set_kind(n); return }
            Flow::New(n) => n,
        };
        if matches!(k, Kind::Action | Kind::Dialogue) && p.at < b.text.len() {
            let (x, mut y) = (cut(&b, 0..p.at), cut(&b, p.at..b.text.len())); y.bookmark = x.text.is_empty() && b.bookmark;
            self.splice(i..i + 1, vec![x, y]); self.place(pos(i + 1, 0)); self.commit(Run::None); return;
        }
        match k {
            Kind::Character => { let c = Cue::new(&b.text); b.text = if c.name.is_empty() { b.text } else { let on = c.is_continued() || flow::should_continue(&self.blocks, i); c.continued(on).text() } }
            Kind::Scene => if let Some(h) = Heading::parse(&b.text) {
                // A heading needs a time of day. Ask for it once, but never trap the writer.
                if h.time.is_empty() && !h.location.is_empty() {
                    if !b.text.trim().ends_with('-') { b.text = h.standard() + " - "; self.splice(i..i + 1, vec![b]); self.place(self.end(i)); self.commit(Run::None); return }
                } else if !h.time.is_empty() { b.text = h.standard() }
            },
            _ => {}
        }
        let mut new = Block::new(next, if next == Kind::Parenthetical { "()" } else { "" }); if next == Kind::Scene { new.id = Some(uid()) }
        if b == self.blocks[i] { self.splice(i + 1..i + 1, vec![new]) } else { self.splice(i..i + 1, vec![b, new]) }
        self.place(pos(i + 1, (next == Kind::Parenthetical) as usize)); self.commit(Run::None);
    }
    /// Replaces a block's text. Only the letters that differ are touched, so bold and underline stay.
    fn retext(&mut self, i: usize, t: &str) -> bool {
        let old = &self.blocks[i]; if old.text == t { return false }
        let (a, x, y) = difference(&old.text, t); let u = emphasis::units_at(&old.text, a) as i64;
        let b = patched(old, a..x, &t[a..y], style_at(old, (u - 1).max(0))); self.splice(i..i + 1, vec![b]); true
    }
    pub fn set_text(&mut self, i: usize, t: &str) { if i < self.blocks.len() { self.begin(); self.retext(i, t); self.commit(Run::None) } }
    /// Puts corrected text into many blocks as one undoable step.
    pub fn set_all(&mut self, t: &[Block]) { self.begin(); for i in 0..t.len().min(self.blocks.len()) { self.retext(i, &t[i].text); } self.commit(Run::None) }
    pub fn accept(&mut self, s: &Suggestion) {
        let i = self.index(); self.begin(); self.retext(i, &s.text); self.place(self.end(i)); self.commit(Run::None);
        if s.finishes { self.step(false) }
    }
    pub fn replace_all_blocks(&mut self, b: Vec<Block>) { self.begin(); self.splice(0..self.blocks.len(), b); self.commit(Run::None) }
    pub fn set_meta(&mut self, id: &str, f: impl FnOnce(&mut SceneMeta)) {
        let Some(i) = self.blocks.iter().position(|b| b.id.as_deref() == Some(id)) else { return };
        let mut b = self.blocks[i].clone(); let mut m = b.meta.take().unwrap_or_default(); f(&mut m); b.meta = Some(m);
        // Typing on a card joins up as one step too: the caret does not move, so it follows itself.
        self.begin(); self.splice(i..i + 1, vec![b]); self.commit(Run::Typing);
    }
    pub fn toggle(&mut self, m: Mark) {
        if self.is_empty() { if self.kind().takes_emphasis() { let mut s = self.style(); s.set(m, !s.get(m)); self.stored = Some(s) } return }
        let on = !self.marked(m); let (a, z) = self.range(); self.begin();
        for i in a.block..=z.block {
            let b = &self.blocks[i]; if !b.kind.takes_emphasis() { continue }
            let (x, y) = (if i == a.block { a.at } else { 0 }, if i == z.block { z.at } else { b.text.len() }); if x == y { continue }
            let (u, v) = (emphasis::units_at(&b.text, x) as i64, emphasis::units_at(&b.text, y) as i64);
            let mut cuts = vec![u, v]; for e in &b.emphasis { cuts.extend([e.start, e.end()].into_iter().filter(|c| *c > u && *c < v)) } cuts.sort_unstable(); cuts.dedup();
            let mut e: Vec<Emphasis> = cut(b, 0..x).emphasis; e.extend(b.emphasis.iter().filter(|e| e.end() > v).map(|e| { let s = e.start.max(v); Emphasis { start: s, length: e.end() - s, ..*e } }));
            for w in cuts.windows(2) { let mut s = style_at(b, w[0]); s.set(m, on); e.push(Emphasis { start: w[0], length: w[1] - w[0], bold: s.bold, underline: s.underline, strike: s.strike }) }
            let mut n = b.clone(); n.emphasis = emphasis::tidy(&e, utf16_len(&n.text)); self.splice(i..i + 1, vec![n]);
        }
        self.commit(Run::None);
    }
    /// Whether the whole selection, or the next letter, has this look.
    pub fn marked(&self, m: Mark) -> bool {
        if self.is_empty() { return self.style().get(m) }
        let (a, z) = self.range(); let mut any = false;
        for i in a.block..=z.block {
            let b = &self.blocks[i]; if !b.kind.takes_emphasis() { continue }
            let (x, y) = (if i == a.block { a.at } else { 0 }, if i == z.block { z.at } else { b.text.len() }); if x == y { continue }
            any = true; let (u, v) = (emphasis::units_at(&b.text, x) as i64, emphasis::units_at(&b.text, y) as i64); let mut at = u;
            for e in &b.emphasis { if e.start <= at && e.end() > at && (Style { bold: e.bold, underline: e.underline, strike: e.strike }).get(m) { at = e.end() } }
            if at < v { return false }
        }
        any
    }
    pub fn toggle_bookmark(&mut self) { let i = self.index(); let mut b = self.blocks[i].clone(); if b.text.is_empty() { return } b.bookmark = !b.bookmark; self.begin(); self.splice(i..i + 1, vec![b]); self.commit(Run::None) }
    /// The next bookmarked block in a direction, going round at the ends.
    pub fn bookmark(&self, on: bool) -> Option<usize> {
        let all: Vec<usize> = (0..self.blocks.len()).filter(|&i| self.blocks[i].bookmark).collect(); let at = self.index();
        if on { all.iter().find(|&&i| i > at).or(all.first()).copied() } else { all.iter().rev().find(|&&i| i < at).or(all.last()).copied() }
    }

    // MARK: copy and paste

    pub fn copied(&self) -> Vec<Block> {
        let (a, z) = self.range(); if a == z { return vec![] }
        (a.block..=z.block).map(|i| cut(&self.blocks[i], if i == a.block { a.at } else { 0 }..if i == z.block { z.at } else { self.text(i).len() })).collect()
    }
    pub fn cut_selection(&mut self) { self.begin(); self.erase(); self.commit(Run::None) }
    /// Blocks copied inside Waraq keep their elements and emphasis.
    pub fn paste(&mut self, mut new: Vec<Block>) {
        if new.is_empty() { return }
        self.begin(); self.erase(); let p = self.head; let here = self.blocks[p.block].clone();
        let (a, z) = (cut(&here, 0..p.at), cut(&here, p.at..here.text.len()));
        // Into an empty line, blocks go in as they are. Otherwise the first and last join the text around them.
        let n = new.len(); let whole = here.text.is_empty();
        let mut end = new[n - 1].text.len();
        if n == 1 && !whole { end += a.text.len(); let mut b = join(&join(&a, &new[0]), &z); b.bookmark = here.bookmark; new = vec![b] }
        else if !whole {
            if !a.text.is_empty() { new[0] = join(&a, &new[0]) }
            if !z.text.is_empty() { new[n - 1] = join(&new[n - 1], &z) }
        }
        self.splice(p.block..p.block + 1, new); self.place(pos(p.block + n - 1, end)); self.commit(Run::None);
    }
    /// Text from other programs joins the standard: each line is given its element.
    pub fn paste_text(&mut self, t: &str) {
        let t = plain_lines(t); let t = t.trim_matches('\n'); if t.is_empty() { return }
        if !t.contains('\n') { self.run.0 = Run::None; self.insert(t); self.run.0 = Run::None; return }
        self.paste(waraq_core::import::word::read_plain_text(t).blocks.into_iter().filter(|b| !b.text.is_empty()).collect());
    }

    // MARK: find

    pub fn find(&self, query: &str) -> Vec<(Pos, Pos)> {
        let q = fold(query).0; let mut o = vec![]; if q.is_empty() { return o }
        for (i, b) in self.blocks.iter().enumerate() {
            let (s, at) = fold(&b.text); let mut from = 0;
            while from + q.len() <= s.len() { match s[from..].windows(q.len()).position(|w| w == q) { Some(k) => { let k = k + from; from = k + q.len(); o.push((pos(i, at[k]), pos(i, at[from - 1] + b.text[at[from - 1]..].graphemes(true).next().map_or(0, str::len)))) } None => break } }
        }
        o
    }
    pub fn replace(&mut self, found: &[(Pos, Pos)], t: &str) {
        self.begin();
        for (a, z) in found.iter().rev() { let b = &self.blocks[a.block]; let s = style_at(b, emphasis::units_at(&b.text, a.at) as i64); let n = patched(b, a.at..z.at, t, s); self.splice(a.block..a.block + 1, vec![n]) }
        self.commit(Run::None);
    }
}
/// Letters that writers type interchangeably count as the same when searching; marks are ignored.
fn fold(t: &str) -> (Vec<char>, Vec<usize>) {
    let (mut s, mut at) = (vec![], vec![]);
    for (i, c) in t.char_indices() {
        let c = match c { '\u{64B}'..='\u{652}' | '\u{670}' | '\u{640}' => continue, 'أ' | 'إ' | 'آ' | 'ٱ' => 'ا', 'ى' => 'ي', 'ة' => 'ه', '\u{A0}' => ' ', c => { let mut l = c.to_lowercase(); match (l.next(), l.next()) { (Some(x), None) => x, _ => c } } };
        s.push(c); at.push(i);
    }
    (s, at)
}
