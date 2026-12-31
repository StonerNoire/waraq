//! Breaks measured blocks into pages by screenplay rules rather than word-processor rules: a heading never ends a page,
//! a name is never separated from its speech, and a speech that crosses a page says so on both sides,
//! «(يتبع)» below and «منال (تابع)» above.
use crate::{digits, standard::{element, BODY_HEIGHT as HEIGHT, LINE}, text::Cue, Block, Digits, Kind};

#[derive(Debug, Clone, PartialEq)]
pub struct Fragment { pub block: usize, pub from: usize, pub to: usize, /** From the top of the text column to the top of the first line. */ pub y: f64 }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub fragments: Vec<Fragment>,
    /// Where to draw «(يتبع)», if the speech goes on overleaf.
    pub more: Option<f64>,
    /// The repeated cue at the top of the page.
    pub cue: Option<String>,
}
impl Page { pub fn end(&self) -> f64 { self.fragments.last().map_or(0., |f| f.y + (f.to - f.from) as f64 * LINE) } }

/// `n[i]` is how many lines block `i` occupies at its own width.
pub fn paginate(b: &[Block], n: &[usize], marks: bool) -> Vec<Page> {
    assert_eq!(b.len(), n.len());
    let (mut pages, mut y, mut cue) = (vec![Page::default()], 0f64, "");
    const EPS: f64 = 0.01;
    // Short action paragraphs stay whole, as in the reference script.
    let can_split = |i: usize| match b[i].kind { Kind::Dialogue => n[i] >= 4, Kind::Action => n[i] >= 5, _ => false };
    let keeps = |i: usize| {
        let Some(x) = b.get(i + 1) else { return false };
        match b[i].kind {
            Kind::Scene | Kind::Shot => true,
            Kind::Character | Kind::Parenthetical => matches!(x.kind, Kind::Dialogue | Kind::Parenthetical),
            Kind::Transition => false,
            _ => x.kind == Kind::Transition && n[i] <= 3,
        }
    };
    // The least height that must be available for block `i` to start here.
    let need = |i: usize| {
        let (mut h, mut j) = (0., i);
        loop {
            if can_split(j) && !keeps(j) { return h + if b[j].kind == Kind::Dialogue && marks { 3. } else { 2. } * LINE }
            h += n[j].max(1) as f64 * LINE;
            if !keeps(j) || h >= HEIGHT { return h }
            j += 1; h += element(b[j].kind).before;
        }
    };
    let new_page = |pages: &mut Vec<Page>, y: &mut f64, cue: &str, speech: bool| {
        let speech = speech && marks;
        if speech { pages.last_mut().unwrap().more = Some(*y) }
        pages.push(Page { cue: speech.then(|| Cue::new(cue).continued(true).text()), ..Default::default() });
        *y = if speech { LINE } else { 0. };
    };
    for i in 0..b.len() {
        let (kind, count) = (b[i].kind, n[i].max(1));
        if kind == Kind::Character { cue = &b[i].text }
        let mid = matches!(kind, Kind::Dialogue | Kind::Parenthetical) && i > 0 && b[i - 1].kind.is_speech() && b[i - 1].kind != Kind::Character;
        let speech = kind == Kind::Dialogue && i > 0 && b[i - 1].kind.is_speech();
        let mut top = if y == 0. { 0. } else { y + element(kind).before };
        if top + need(i) > HEIGHT + EPS && y > 0. { new_page(&mut pages, &mut y, cue, mid); top = y }
        let mut start = 0;
        loop {
            let left = count - start; let fit = ((HEIGHT - top + EPS) / LINE) as usize;
            if left <= fit { pages.last_mut().unwrap().fragments.push(Fragment { block: i, from: start, to: count, y: top }); y = top + left as f64 * LINE; break }
            // At least two lines on each side of the break.
            let take = fit.saturating_sub((speech && marks) as usize).min(left - if left > 3 { 2 } else { 1 }).max(1);
            pages.last_mut().unwrap().fragments.push(Fragment { block: i, from: start, to: start + take, y: top });
            start += take; y = top + take as f64 * LINE;
            new_page(&mut pages, &mut y, cue, speech); top = y;
        }
    }
    pages
}

/// Where each scene starts and how long it is, in pages (2.5 is halfway down the third page), and in eighths of a page,
/// the unit production schedules use.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Span { pub start: f64, pub length: f64, pub eighths: usize }
pub fn spans(b: &[Block], pages: &[Page]) -> Vec<Span> {
    let mut at = vec![0f64; b.len() + 1]; let mut end = 0.;
    for (p, page) in pages.iter().enumerate() { for f in &page.fragments {
        let y = p as f64 * HEIGHT + f.y;
        if f.from == 0 { at[f.block] = y }
        end = y + (f.to - f.from) as f64 * LINE;
    } }
    at[b.len()] = end;
    crate::scenes(b).into_iter().map(|r| {
        let h = (at[r.end] - at[r.start]) / HEIGHT;
        Span { start: at[r.start] / HEIGHT, length: h.max(0.), eighths: (h * 8.).round().max(1.) as usize }
    }).collect()
}
pub fn eighths_label(e: usize, d: Digits) -> String {
    let (w, p) = (e / 8, e % 8);
    digits(&if p == 0 { format!("{w}") } else if w == 0 { format!("{p}/8") } else { format!("{w} {p}/8") }, d)
}
