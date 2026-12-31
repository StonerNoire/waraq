//! Where every line of the script falls: on which page, at what height, and where the caret stands in it.
//! Measured in points on the paper, so zooming never moves a line break.
use crate::{doc::{pos, Doc, Pos}, letters::{self, Font, Letters, Line}};
use std::{ops::Range, rc::Rc};
use waraq_core::{paginator::{self, Fragment, Page, Span}, standard::{self, Align, Face, Sheet, BODY_HEIGHT, LINE}, text::{day_part, DayPart, Heading}, Block};

/// The space between two sheets on screen.
pub const GAP: f64 = 28.;
pub fn font(f: Face, bold: bool) -> Font { match f { Face::Amiri => if bold { letters::AMIRI_BOLD } else { letters::AMIRI }, Face::ReemKufi => letters::KUFI, Face::ArefRuqaa => letters::RUQAA } }
pub fn spans(b: &Block) -> Vec<(Range<usize>, Font)> {
    let e = standard::element(b.kind); let mut at = 0;
    b.runs().into_iter().map(|r| { let s = at; at += r.text.len(); (s..at, font(e.face, e.bold || r.bold)) }).collect()
}

struct Lay { lines: Vec<Range<usize>>, drawn: Vec<Option<Rc<Line>>> }
#[derive(Debug, Clone)]
pub struct Scene { pub block: usize, pub text: String, pub place: String, pub location: String, pub time: String, pub part: DayPart, pub span: Span }

#[derive(Default)]
pub struct Pages {
    pub pages: Vec<Page>, pub scenes: Vec<Scene>, lays: Vec<Option<Lay>>,
    /// For each block, the page and height where it starts.
    pub starts: Vec<(usize, f64)>,
    /// 1 when a title page comes first.
    pub lead: usize, shaped: usize, seen: (u64, bool),
}
impl Pages {
    pub fn update(&mut self, d: &mut Doc, l: &mut Letters) {
        self.lead = !d.title.is_empty() as usize;
        for (at, gone, new) in d.touched.drain(..) { self.lays.splice(at..at + gone.min(self.lays.len() - at), (0..new).map(|_| None)); }
        if self.seen == (d.version, d.settings.page_marks) { return }
        self.seen = (d.version, d.settings.page_marks);
        self.lays.resize_with(d.blocks.len(), || None);
        for (b, lay) in d.blocks.iter().zip(&mut self.lays) { if lay.is_none() {
            let e = standard::element(b.kind); let lines = l.wrap(&b.text, &spans(b), e.size as f32, e.width() as f32, true);
            *lay = Some(Lay { drawn: vec![None; lines.len()], lines });
        } }
        let counts: Vec<usize> = self.lays.iter().map(|l| l.as_ref().unwrap().lines.len()).collect();
        self.pages = paginator::paginate(&d.blocks, &counts, d.settings.page_marks);
        self.starts = vec![(0, 0.); d.blocks.len()];
        for (p, page) in self.pages.iter().enumerate() { for f in &page.fragments { if f.from == 0 { self.starts[f.block] = (p, f.y) } } }
        let spans = paginator::spans(&d.blocks, &self.pages); let old = std::mem::take(&mut self.scenes); let mut old = old.into_iter().peekable();
        for (r, span) in d.scenes_ranges().into_iter().zip(spans) {
            let t = &d.blocks[r.start].text;
            // Most headings are the same as a moment ago.
            while old.peek().is_some_and(|o| o.text != *t && o.block < r.start) { old.next(); }
            let s = match old.next_if(|o| o.text == *t) { Some(o) => Scene { block: r.start, span, ..o }, None => { let h = Heading::parse(t).unwrap_or_default(); Scene { block: r.start, text: t.clone(), part: day_part(&h.time), place: h.prefix, location: h.location, time: h.time, span } } };
            self.scenes.push(s);
        }
    }
    pub fn scene_at(&self, block: usize) -> Option<usize> { self.scenes.iter().rposition(|s| s.block <= block) }
    pub fn lines(&self, block: usize) -> &[Range<usize>] { &self.lays[block].as_ref().unwrap().lines }
    /// One line, shaped. Only lines that have been on screen are kept.
    pub fn line(&mut self, d: &Doc, l: &mut Letters, block: usize, line: usize) -> Rc<Line> {
        if self.shaped > 4000 { self.shaped = 0; for x in self.lays.iter_mut().flatten() { x.drawn.iter_mut().for_each(|d| *d = None) } }
        let lay = self.lays[block].as_mut().unwrap(); let r = lay.lines[line].clone(); let shaped = &mut self.shaped;
        lay.drawn[line].get_or_insert_with(|| {
            *shaped += 1; let b = &d.blocks[block];
            let s: Vec<_> = spans(b).into_iter().filter(|s| s.0.start < r.end && s.0.end > r.start).map(|s| (s.0.start.max(r.start) - r.start..s.0.end.min(r.end) - r.start, s.1)).collect();
            Rc::new(l.shape(&b.text[r], &s, standard::element(b.kind).size as f32, true))
        }).clone()
    }

    // MARK: geometry

    pub fn page_top(&self, g: &Sheet, page: usize) -> f64 { (page + self.lead) as f64 * (g.height + GAP) }
    pub fn height(&self, g: &Sheet) -> f64 { self.page_top(g, self.pages.len()) - GAP }
    /// Top of a block, from the top of the sheet stack.
    pub fn top(&self, g: &Sheet, block: usize) -> f64 { let (p, y) = self.starts.get(block).copied().unwrap_or_default(); self.page_top(g, p) + g.top + y }
    /// How far into the script a block starts, in pages.
    pub fn progress(&self, block: usize) -> f64 { let (p, y) = self.starts.get(block).copied().unwrap_or_default(); p as f64 + (y / BODY_HEIGHT).min(1.) }
    /// The left end of a line on the sheet.
    pub fn left(g: &Sheet, b: &Block, l: &Line) -> f64 {
        let e = standard::element(b.kind); let (a, z) = (g.outer + e.end, g.width - g.binding - e.start); let (w, h) = (l.width as f64, l.hang as f64);
        match standard::alignment(b) { Align::Start => z - w, Align::End => a - h, Align::Center => (a + z - (w - h)) / 2. - h }
    }
    /// The line of its block that a caret is on.
    pub fn row(&self, p: Pos) -> usize { self.lines(p.block).iter().rposition(|r| r.start <= p.at).unwrap_or(0) }
    fn fragment(&self, block: usize, line: usize) -> (usize, &Fragment) {
        for (n, p) in self.pages.iter().enumerate().skip(self.starts[block].0) { if let Some(f) = p.fragments.iter().find(|f| f.block == block && line >= f.from && line < f.to) { return (n, f) } }
        (0, &self.pages[0].fragments[0])
    }
    /// The caret: its distance from the sheet's left edge, and the top of its line in the sheet stack.
    pub fn caret(&mut self, d: &Doc, l: &mut Letters, g: &Sheet, p: Pos) -> (f64, f64) {
        let row = self.row(p); let line = self.line(d, l, p.block, row); let r = self.lines(p.block)[row].clone(); let b = &d.blocks[p.block];
        let x = letters::stops(&b.text[r.clone()], &line, true).iter().rev().find(|s| s.0 <= p.at - r.start).map_or(0., |s| s.1) as f64;
        let e = standard::element(b.kind); let x = (Self::left(g, b, &line) + x).clamp(g.outer + e.end - 1., g.width - g.binding - e.start);
        let (n, f) = self.fragment(p.block, row); (x, self.page_top(g, n) + g.top + f.y + (row - f.from) as f64 * LINE)
    }
    /// The letter boundary nearest to a point in the sheet stack.
    pub fn hit(&mut self, d: &Doc, l: &mut Letters, g: &Sheet, x: f64, y: f64) -> Pos {
        let step = g.height + GAP; let n = ((y / step).floor().max(0.) as usize).saturating_sub(self.lead).min(self.pages.len() - 1);
        let y = y - self.page_top(g, n) - g.top; let p = &self.pages[n];
        let Some(f) = p.fragments.iter().rev().find(|f| f.y <= y).or(p.fragments.first()) else { return d.last() };
        let (block, row) = (f.block, f.from + (((y - f.y) / LINE).floor().max(0.) as usize).min(f.to - f.from - 1));
        self.nearest(d, l, g, block, row, x)
    }
    pub fn nearest(&mut self, d: &Doc, l: &mut Letters, g: &Sheet, block: usize, row: usize, x: f64) -> Pos {
        let line = self.line(d, l, block, row); let b = &d.blocks[block]; let r = self.lines(block)[row].clone(); let x = (x - Self::left(g, b, &line)) as f32;
        let mut s = letters::stops(&b.text[r.clone()], &line, true);
        // The end of a wrapped line is the start of the next, so the caret stays before the last space.
        if row + 1 < self.lines(block).len() && self.lines(block)[row + 1].start == r.end && s.len() > 1 { s.pop(); }
        pos(block, r.start + s.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(0, |s| s.0))
    }
    /// One step to the left or right, as the eye sees it, through mixed Arabic and Latin.
    pub fn sideways(&mut self, d: &Doc, l: &mut Letters, p: Pos, left: bool) -> Pos {
        let row = self.row(p); let r = self.lines(p.block)[row].clone(); let line = self.line(d, l, p.block, row);
        let s = letters::stops(&d.blocks[p.block].text[r.clone()], &line, true); let at = p.at - r.start;
        let x = s.iter().rev().find(|s| s.0 <= at).map_or(0., |s| s.1);
        let next = if left { s.iter().filter(|s| s.1 < x - 0.01).max_by(|a, b| a.1.total_cmp(&b.1)) } else { s.iter().filter(|s| s.1 > x + 0.01).min_by(|a, b| a.1.total_cmp(&b.1)) };
        match next { Some(n) => pos(p.block, r.start + n.0), None if left => { let e = pos(p.block, r.end); if e.at > p.at { e } else { d.letter(e, true) } } None => d.letter(pos(p.block, r.start), false) }
    }
    /// The line above or below, crossing blocks and pages.
    pub fn beside(&self, d: &Doc, p: Pos, down: bool) -> Option<(usize, usize)> {
        let row = self.row(p);
        if down { if row + 1 < self.lines(p.block).len() { Some((p.block, row + 1)) } else if p.block + 1 < d.blocks.len() { Some((p.block + 1, 0)) } else { None } }
        else if row > 0 { Some((p.block, row - 1)) } else if p.block > 0 { Some((p.block - 1, self.lines(p.block - 1).len() - 1)) } else { None }
    }
}
impl Doc { fn scenes_ranges(&self) -> Vec<Range<usize>> { waraq_core::scenes(&self.blocks) } }
