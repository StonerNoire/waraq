//! What is on each sheet, as finished lines at fixed places. The screen, the PDF and the printer all draw from this,
//! so paper breaks exactly where the screen does.
use crate::{doc::Doc, letters::{Letters, Line}, pages::{font, Pages}, ui::covered};
use std::rc::Rc;
use waraq_core::{digits, emphasis, standard::{self, Sheet, TitleLine, LINE}, text::MORE, Block, Kind, TitlePage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone { Text, /** What the app adds: page numbers, scene numbers, «(يتبع)». Blue on screen, black on paper. */ App }
#[derive(Clone)]
pub struct Row { pub line: Rc<Line>, pub text: String, pub size: f32, pub x: f64, /** The baseline, from the top of the sheet. */ pub y: f64, pub tone: Tone, /** Under- and strike-lines: left, width, height above the baseline. */ pub rules: Vec<(f64, f64, f64)>, /** (block, line) */ pub from: Option<(usize, usize)> }

/// Where the baseline sits in a line of the script.
pub fn base(l: &Letters, k: Kind) -> f64 { let e = standard::element(k); l.baseline(font(e.face, e.bold), e.size as f32, LINE as f32) as f64 }

/// A page of the script, numbered from 0. Lines outside `seen` (heights on the sheet) are left out.
pub fn page(d: &Doc, p: &mut Pages, l: &mut Letters, g: &Sheet, n: usize, seen: (f64, f64)) -> Vec<Row> {
    let mut o = vec![]; let page = p.pages[n].clone(); let ds = d.settings.digits;
    let aside = |l: &mut Letters, b: Block, y: f64, tone| {
        let e = standard::element(b.kind); let line = Rc::new(l.plain(&b.text, font(e.face, e.bold), e.size as f32, true));
        Row { x: Pages::left(g, &b, &line), y: g.top + y + base(l, b.kind), line, text: b.text, size: e.size as f32, tone, rules: vec![], from: None }
    };
    if n > 0 { let t = digits(&format!("{}.", n + 1), ds); let line = Rc::new(l.plain(&t, crate::letters::AMIRI, 15., true)); o.push(Row { x: g.outer, y: 32. + l.baseline(crate::letters::AMIRI, 15., 24.) as f64, line, text: t, size: 15., tone: Tone::App, rules: vec![], from: None }) }
    if let Some(y) = page.more { o.push(aside(l, Block::new(Kind::Character, format!("({MORE})")), y, Tone::App)) }
    if let Some(c) = &page.cue { o.push(aside(l, Block::new(Kind::Character, c.as_str()), 0., Tone::App)) }
    for f in &page.fragments {
        let b = &d.blocks[f.block]; let e = standard::element(b.kind); let drop = base(l, b.kind);
        if f.from == 0 && b.kind == Kind::Scene && d.settings.scene_numbers { if let Some(i) = p.scenes.iter().position(|s| s.block == f.block) {
            let t = digits(&(i + 1).to_string(), ds); let line = Rc::new(l.plain(&t, crate::letters::KUFI, 15., true)); let w = line.width as f64; let y = g.top + f.y + l.baseline(crate::letters::KUFI, 15., LINE as f32) as f64;
            for x in [g.width - g.binding + 22., g.outer - 22. - w] { o.push(Row { x, y, line: line.clone(), text: t.clone(), size: 15., tone: Tone::App, rules: vec![], from: None }) }
        } }
        for i in f.from..f.to {
            let top = g.top + f.y + (i - f.from) as f64 * LINE; if top + LINE * 1.5 < seen.0 || top - LINE * 0.5 > seen.1 { continue }
            let line = p.line(d, l, f.block, i); let r = p.lines(f.block)[i].clone(); let x = Pages::left(g, b, &line);
            let mut rules = vec![];
            for m in &b.emphasis { if m.underline || m.strike {
                let (a, z) = (emphasis::byte_at(&b.text, m.start as usize).max(r.start), emphasis::byte_at(&b.text, m.end() as usize).min(r.start + b.text[r.clone()].trim_end().len())); if a >= z { continue }
                for (dx, w) in covered(&line, a - r.start..z - r.start) { if m.underline { rules.push((dx as f64, w as f64, -3.)) } if m.strike { rules.push((dx as f64, w as f64, 3.6)) } }
            } }
            o.push(Row { x, y: top + drop, line, text: b.text[r].to_string(), size: e.size as f32, tone: Tone::Text, rules, from: Some((f.block, i)) });
        }
    }
    o
}
/// The title page. With `sample`, what one could look like.
pub fn title(t: &TitlePage, l: &mut Letters, g: &Sheet) -> Vec<Row> {
    let (mut o, mut y) = (vec![], 72.); let (a, z) = (g.outer, g.width - g.binding);
    for TitleLine { text, face, size, bold, center, before } in standard::title_lines(t) {
        let f = font(face, bold); let (asc, desc, gap) = l.metrics(f); let tall = if size > 20. { ((asc + desc + gap) * size as f32) as f64 } else { LINE }; y += before;
        for r in l.wrap(&text, &[(0..text.len(), f)], size as f32, (z - a) as f32, true) {
            let line = Rc::new(l.plain(&text[r.clone()], f, size as f32, true)); let w = (line.width - line.hang) as f64;
            o.push(Row { x: if center { (a + z - w) / 2. - line.hang as f64 } else { z - line.width as f64 }, y: y + l.baseline(f, size as f32, tall as f32) as f64, line, text: text[r].to_string(), size: size as f32, tone: Tone::Text, rules: vec![], from: None }); y += tall;
        }
    }
    o
}
/// Every sheet in order, as it goes on paper.
pub fn all(d: &Doc, p: &mut Pages, l: &mut Letters) -> Vec<Vec<Row>> {
    let g = standard::sheet(d.settings.paper); let mut o = vec![]; if !d.title.is_empty() { o.push(title(&d.title, l, &g)) }
    for n in 0..p.pages.len() { o.push(page(d, p, l, &g, n, (0., f64::MAX))) } o
}
