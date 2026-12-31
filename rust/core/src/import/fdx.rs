//! Final Draft XML.
use super::{trim_all, word::{self, Para}, xml::{self, escape}};
use crate::emphasis::marked;
use crate::standard::{alignment, Align};
use crate::{text, Block, ImportError, Kind, SceneMeta, Script};

fn name(k: Kind) -> &'static str { if k == Kind::Centered { "General" } else { k.english() } }

pub fn write(s: &Script) -> Vec<u8> {
    let line = |t: &str| format!("<Text>{}</Text>", escape(t));
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n");
    for b in &s.blocks {
        // Final Draft has no RTL paragraph flag; right alignment is what its Arabic users set by hand.
        let align = if b.kind == Kind::Centered { "Center" } else if alignment(b) == Align::End { "Left" } else { "Right" };
        o += &format!("    <Paragraph Alignment=\"{align}\" Type=\"{}\">", name(b.kind));
        if let Some(m) = b.meta.as_ref().filter(|m| b.kind == Kind::Scene && !m.synopsis.is_empty()) { o += &format!("<SceneProperties><Summary><Paragraph>{}</Paragraph></Summary></SceneProperties>", line(&m.synopsis)) }
        for r in b.runs() {
            let style: Vec<&str> = [(r.bold, "Bold"), (r.underline, "Underline"), (r.strike, "Strikeout")].iter().filter(|x| x.0).map(|x| x.1).collect();
            o += &if style.is_empty() || !b.kind.takes_emphasis() { line(r.text) } else { format!("<Text Style=\"{}\">{}</Text>", style.join("+"), escape(r.text)) };
        }
        o += "</Paragraph>\n";
    }
    o += "  </Content>\n  <TitlePage><Content>\n";
    let t = &s.title_page;
    for l in [t.title.as_str(), &t.format, if t.writers.is_empty() { "" } else { &t.credit }, &t.writers_line(), &t.based_on, &t.draft, &t.date, &t.contact] {
        if !l.is_empty() { o += &format!("    <Paragraph Alignment=\"Center\">{}</Paragraph>\n", line(l)) }
    }
    o += "  </Content></TitlePage>\n</FinalDraft>\n";
    o.into_bytes()
}

pub fn read(d: &[u8]) -> Result<Script, ImportError> {
    let mut h = Reader::default();
    if !xml::read(d, &[], &mut h) || !h.root { return Err(ImportError::Unreadable) }
    let mut s = Script::of(h.blocks);
    let title: Vec<Para> = h.title.into_iter().filter(|t| !t.is_empty()).map(|t| Para { center: true, ..Para::new(t) }).collect();
    word::read_title_page(&title, &mut s.title_page);
    Ok(s)
}

#[derive(Default)]
struct Reader { root: bool, blocks: Vec<Block>, title: Vec<String>, stack: Vec<String>, kind: String, buf: String, summary: String, run: String, bold: bool, line: bool, strike: bool }
impl Reader { fn inside(&self, e: &str) -> bool { self.stack.iter().any(|x| x == e) } }
impl xml::Handler for Reader {
    fn start(&mut self, e: &str, a: &xml::Attrs) {
        if e == "FinalDraft" { self.root = true }
        if e == "Paragraph" && !self.inside("Summary") { self.kind = a.get("Type").map_or("", |t| t).into(); self.buf.clear(); self.summary.clear() }
        self.stack.push(e.into());
        if e == "Text" { let s = a.get("Style").map_or("", |t| t); self.bold = s.contains("Bold"); self.line = s.contains("Underline"); self.strike = s.contains("Strikeout"); self.run.clear() }
    }
    fn text(&mut self, t: &str) {
        if self.stack.last().map_or(true, |x| x != "Text") { return }
        if self.inside("Summary") { self.summary += t } else if !self.inside("ScriptNote") { self.run += t }
    }
    fn end(&mut self, e: &str) {
        self.stack.pop();
        if e == "Text" { self.buf += &marked::wrap(&self.run, self.bold, self.line, self.strike); self.run.clear() }
        if e != "Paragraph" || self.inside("Summary") || self.inside("ScriptNote") { return }
        if self.inside("TitlePage") { self.title.push(trim_all(&marked::strip(&self.buf)).into()) }
        else if self.stack.last().is_some_and(|x| x == "Content" || x == "DualDialogue") {
            let (t, e) = marked::read(&self.buf);
            if t.is_empty() { return }
            let kind = Kind::ALL.into_iter().find(|k| name(*k) == self.kind).filter(|k| *k != Kind::Centered || text::is_end(&t)).unwrap_or(Kind::Action);
            let meta = (!self.summary.is_empty()).then(|| SceneMeta { synopsis: self.summary.clone(), color: 0 });
            self.blocks.push(Block::with(kind, t, meta, if kind.takes_emphasis() { e } else { vec![] }));
        }
    }
}
