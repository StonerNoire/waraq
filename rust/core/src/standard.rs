//! معيار الورق — page geometry, in points (72 = 1 inch). Every number was measured from the reference script.
//! They are Hollywood's margins mirrored for a page that is bound on the right.
use crate::{text, Block, Kind, Paper, TitlePage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face { Amiri, ReemKufi, ArefRuqaa }
impl Face { pub fn name(self) -> &'static str { match self { Face::Amiri => "Amiri", Face::ReemKufi => "Reem Kufi", Face::ArefRuqaa => "Aref Ruqaa" } } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align { Start, Center, End }

pub const LINE: f64 = 23.;
/// The text column has one width and one height on every paper size, so Letter and A4 give the same page count.
pub const BODY_WIDTH: f64 = 432.;
pub const BODY_HEIGHT: f64 = 648.;

/// `start` is measured from the right (binding) edge of the text column, `end` from its left edge.
#[derive(Debug, Clone, Copy)]
pub struct Element { pub face: Face, pub size: f64, pub bold: bool, pub start: f64, pub end: f64, pub before: f64, pub align: Align }
impl Element { pub fn width(&self) -> f64 { BODY_WIDTH - self.start - self.end } }

pub fn element(k: Kind) -> Element {
    let e = |start, end, before, align| Element { face: Face::Amiri, size: 15., bold: false, start, end, before, align };
    match k {
        Kind::Scene | Kind::Shot => Element { face: Face::ReemKufi, size: 17., ..e(0., 0., 20., Align::Start) },
        Kind::Action => e(0., 0., 10., Align::Start),
        Kind::Character => Element { bold: true, ..e(158.4, 0., 10., Align::Start) },
        Kind::Parenthetical => e(122.4, 64.8, 0., Align::Start),
        Kind::Dialogue => e(72., 43.2, 0., Align::Start),
        Kind::Transition => e(0., 0., 14., Align::End),
        Kind::Centered => e(0., 0., 14., Align::Center),
    }
}
/// An opening «ظهور تدريجي:» sits at the start of the line. Every other transition sits at the end.
pub fn alignment(b: &Block) -> Align {
    if b.kind == Kind::Transition && text::key(&b.text).starts_with(&text::key("ظهور تدريجي")) { return Align::Start }
    element(b.kind).align
}

#[derive(Debug, Clone, Copy)]
pub struct Sheet { pub width: f64, pub height: f64, pub top: f64, pub binding: f64, pub outer: f64 }
pub fn sheet(p: Paper) -> Sheet {
    match p {
        Paper::Letter => Sheet { width: 612., height: 792., top: 72., binding: 108., outer: 72. },
        Paper::A4 => Sheet { width: 595., height: 842., top: 90., binding: 98., outer: 65. },
    }
}

#[derive(Debug, Clone)]
pub struct TitleLine { pub text: String, pub face: Face, pub size: f64, pub bold: bool, pub center: bool, pub before: f64 }
pub fn title_lines(t: &TitlePage) -> Vec<TitleLine> {
    if t.is_empty() { return vec![] }
    let l = |text: &str, before| TitleLine { text: text.into(), face: Face::Amiri, size: 15., bold: false, center: true, before };
    let mut o = vec![TitleLine { face: Face::ArefRuqaa, size: if text::count(&t.title) > 14 { 42. } else { 60. }, bold: true, ..l(&t.title, 150.) }];
    if !t.format.is_empty() { o.push(TitleLine { face: Face::ReemKufi, size: 16., ..l(&t.format, 10.) }) }
    if !t.writers.is_empty() { o.push(l(&t.credit, 50.)); o.push(l(&t.writers_line(), 6.)) }
    if !t.based_on.is_empty() { o.push(l(&t.based_on, 30.)) }
    let mut gap = 120.;
    for x in [t.draft.as_str(), &t.date].into_iter().chain(t.contact.split('\n')).filter(|x| !x.is_empty()) { o.push(TitleLine { center: false, ..l(x, gap) }); gap = 0. }
    o
}
