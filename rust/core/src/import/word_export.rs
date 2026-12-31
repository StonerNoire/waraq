//! Writes a .docx laid out exactly like the reference script, with real named styles so the file stays editable.
use super::{xml::escape, zip};
use crate::standard::{self, Align, Face};
use crate::{digits, Kind, Script};

pub fn style_id(k: Kind) -> &'static str {
    match k { Kind::Scene => "WScene", Kind::Action => "WAction", Kind::Character => "WCharacter", Kind::Parenthetical => "WParenthetical", Kind::Dialogue => "WDialogue", Kind::Transition => "WTransition", Kind::Shot => "WShot", Kind::Centered => "WCentered" }
}
/// Points as Word's twentieths.
fn tw(v: f64) -> i64 { (v * 20.).round() as i64 }
fn fonts(f: Face) -> String { let f = f.name(); format!("<w:rFonts w:ascii=\"{f}\" w:hAnsi=\"{f}\" w:cs=\"{f}\" w:eastAsia=\"{f}\"/>") }
fn size(p: f64) -> String { let v = (p * 2.) as i64; format!("<w:sz w:val=\"{v}\"/><w:szCs w:val=\"{v}\"/>") }
fn run(t: &str, look: &str) -> String {
    let lines: Vec<String> = t.split('\n').map(|l| format!("<w:t xml:space=\"preserve\">{}</w:t>", escape(l))).collect();
    format!("<w:r><w:rPr>{look}<w:rtl/></w:rPr>{}</w:r>", lines.join("<w:br/>"))
}
const BOLD: &str = "<w:b/><w:bCs/>";

pub fn write(s: &Script) -> Vec<u8> {
    let page = standard::sheet(s.settings.paper);
    let when = |on: bool, x: &'static str| if on { x } else { "" };
    let mut styles = format!("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:pPr><w:widowControl/><w:bidi/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{}\" w:lineRule=\"exact\"/><w:jc w:val=\"left\"/></w:pPr><w:rPr>{}{}</w:rPr></w:style>", tw(standard::LINE), fonts(Face::Amiri), size(15.));
    for k in Kind::ALL {
        let e = standard::element(k);
        let jc = match e.align { Align::Center => "center", Align::End => "right", Align::Start => "left" };
        styles += &format!("<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{}\"><w:name w:val=\"{}\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr>{}{}<w:spacing w:before=\"{}\"/><w:ind w:left=\"{}\" w:right=\"{}\"/><w:jc w:val=\"{jc}\"/>{}</w:pPr><w:rPr>{}{}{}</w:rPr></w:style>",
            style_id(k), k.arabic(), when(k.is_heading() || matches!(k, Kind::Character | Kind::Parenthetical), "<w:keepNext/>"), when(k != Kind::Dialogue, "<w:keepLines/>"),
            tw(e.before), tw(e.start), tw(e.end), when(k == Kind::Scene, "<w:outlineLvl w:val=\"0\"/>"), fonts(e.face), when(e.bold, BOLD), size(e.size));
    }

    let geometry = format!("<w:pgSz w:w=\"{}\" w:h=\"{}\"/><w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
        tw(page.width), tw(page.height), tw(page.top), tw(page.binding), tw(page.height - page.top - standard::BODY_HEIGHT), tw(page.outer));
    let mut body = String::new();
    for l in standard::title_lines(&s.title_page) {
        body += &format!("<w:p><w:pPr><w:bidi/><w:spacing w:before=\"{}\"{}/><w:jc w:val=\"{}\"/></w:pPr>{}</w:p>", tw(l.before), when(l.size > 20., " w:line=\"240\" w:lineRule=\"auto\""),
            if l.center { "center" } else { "left" }, run(&l.text, &format!("{}{}{}", fonts(l.face), when(l.bold, BOLD), size(l.size))));
    }
    if !body.is_empty() { body += &format!("<w:p><w:pPr><w:sectPr>{geometry}</w:sectPr></w:pPr></w:p>") }
    let mut n = 0;
    for (i, b) in s.blocks.iter().enumerate() {
        body += &format!("<w:p><w:pPr><w:pStyle w:val=\"{}\"/><w:bidi/>{}{}</w:pPr>", style_id(b.kind), when(i == 0, "<w:spacing w:before=\"0\"/>"),
            when(b.kind == Kind::Transition && standard::alignment(b) == Align::Start, "<w:jc w:val=\"left\"/>"));
        if b.kind == Kind::Scene { n += 1 }
        if b.kind == Kind::Scene && s.settings.scene_numbers { body += &run(&format!("{}. {}", digits(&n.to_string(), s.settings.digits), b.text), "") }
        else if b.kind.takes_emphasis() {
            for r in b.runs() { body += &run(r.text, &[when(r.bold, BOLD), when(r.strike, "<w:strike/>"), when(r.underline, "<w:u w:val=\"single\"/>")].concat()) }
        }
        else { body += &run(&b.text, "") }
        body += "</w:p>";
    }
    body += &format!("<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId2\"/>{geometry}<w:pgNumType w:start=\"1\"/><w:titlePg/></w:sectPr>");

    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
    const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.";
    let rels = |r: &[(&str, &str)]| {
        let all: String = r.iter().enumerate().map(|(i, (kind, to))| format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}\" Target=\"{to}\"/>", i + 1)).collect();
        format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{all}</Relationships>")
    };
    let plain = "<w:r><w:rPr><w:rtl/></w:rPr>";
    zip::write(&[
        ("[Content_Types].xml", format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"{CT}document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"{CT}styles+xml\"/><Override PartName=\"/word/header1.xml\" ContentType=\"{CT}header+xml\"/></Types>")),
        ("_rels/.rels", rels(&[("officeDocument", "word/document.xml")])),
        ("word/_rels/document.xml.rels", rels(&[("styles", "styles.xml"), ("header", "header1.xml")])),
        ("word/styles.xml", format!("{HEAD}<w:styles {W}>{styles}</w:styles>")),
        ("word/header1.xml", format!("{HEAD}<w:hdr {W}><w:p><w:pPr><w:bidi/><w:jc w:val=\"right\"/></w:pPr>{plain}<w:fldChar w:fldCharType=\"begin\"/></w:r>{plain}<w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>{plain}<w:fldChar w:fldCharType=\"end\"/></w:r>{plain}<w:t>.</w:t></w:r></w:p></w:hdr>")),
        ("word/document.xml", format!("{HEAD}<w:document {W}><w:body>{body}</w:body></w:document>")),
    ])
}
