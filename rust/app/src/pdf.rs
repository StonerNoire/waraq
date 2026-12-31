//! Writes the script as a PDF with real, searchable text. Only the letters used are put in the file.
use crate::{doc::Doc, letters::{Font, Letters}, pages::Pages, paper};
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write};
use waraq_core::standard;

struct Used { glyphs: BTreeMap<u16, String> }
fn hex(t: &str) -> String { t.encode_utf16().fold(String::new(), |mut o, u| { let _ = write!(o, "{u:04X}"); o }) }
fn num(v: f64) -> String { let s = format!("{v:.3}"); let s = s.trim_end_matches('0').trim_end_matches('.'); if s == "-0" { "0".into() } else { s.into() } }

pub fn write(d: &Doc, p: &mut Pages, l: &mut Letters) -> Vec<u8> {
    let g = standard::sheet(d.settings.paper); let mut fonts: BTreeMap<Font, Used> = BTreeMap::new(); let mut sheets = vec![];
    for rows in paper::all(d, p, l) {
        let mut c = String::from("0 g\n");
        for r in &rows {
            let y = g.height - r.y; let mut paths = String::new(); let _ = writeln!(c, "BT"); let mut pen = f64::NAN; let mut now: Option<Font> = None; let mut rise = 0f32; let mut open = false; let size = r.size as f64;
            // Letters that came from the same characters: the first carries them all.
            let mut starts: Vec<usize> = r.line.glyphs.iter().map(|g| g.at as usize).collect(); starts.sort_unstable(); starts.dedup(); let mut told = BTreeSet::new();
            for q in &r.line.glyphs {
                let at = q.at as usize; let end = starts.iter().find(|s| **s > at).copied().unwrap_or(r.text.len()); let from: &str = if told.insert(at) { r.text.get(at..end).unwrap_or("") } else { "" };
                let wanted = r.x + q.x as f64;
                if from == "\t" { continue }
                let face = &l.faces[q.font as usize]; let em = face.units_per_em() as f64;
                if face.tables().glyf.is_none() { let k = size / em; let mut o = Outline(String::new(), k, wanted, y - q.y as f64); face.outline_glyph(GlyphId(q.id), &mut o); paths += &o.0; if !o.0.is_empty() { paths += "f\n" } continue }
                let u = fonts.entry(q.font).or_insert_with(|| Used { glyphs: BTreeMap::new() }).glyphs.entry(q.id).or_default(); if u.is_empty() && !from.is_empty() { *u = from.into() }
                if now != Some(q.font) { if open { c += "] TJ\n"; open = false } let _ = writeln!(c, "/F{} {} Tf", q.font, num(size)); if now.is_none() { let _ = writeln!(c, "1 0 0 1 {} {} Tm", num(r.x), num(y)); pen = r.x } now = Some(q.font) }
                if (rise - -q.y).abs() > 0.001 { if open { c += "] TJ\n"; open = false } rise = -q.y; let _ = writeln!(c, "{} Ts", num(rise as f64)); }
                if !open { c += "["; open = true }
                let shift = (pen - wanted) * 1000. / size; if shift.abs() > 0.05 { let _ = write!(c, "{} ", num(shift)); }
                let _ = write!(c, "<{:04X}>", q.id); pen = wanted + face.glyph_hor_advance(GlyphId(q.id)).unwrap_or(0) as f64 * size / em;
            }
            if open { c += "] TJ\n" } if rise != 0. { c += "0 Ts\n" } c += "ET\n"; c += &paths;
            for (dx, w, up) in &r.rules { let _ = writeln!(c, "{} {} {} 0.8 re f", num(r.x + dx), num(y + up - 0.8), num(*w)); }
        }
        sheets.push(c);
    }
    let mut o = Out { d: b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec(), at: vec![] };
    // 1 catalog, 2 page tree, 3 facts, then five objects for each font and two for each page.
    let first = 4 + fonts.len() * 5; let n = sheets.len();
    o.object(1, "<< /Type /Catalog /Pages 2 0 R /Lang (ar) /ViewerPreferences << /Direction /R2L >> >>");
    o.object(2, &format!("<< /Type /Pages /Count {n} /Kids [{}] /MediaBox [0 0 {} {}] /Resources << /Font << {} >> >> >>", (0..n).map(|i| format!("{} 0 R ", first + i * 2)).collect::<String>(), num(g.width), num(g.height), fonts.keys().enumerate().map(|(i, f)| format!("/F{f} {} 0 R ", 4 + i * 5)).collect::<String>()));
    o.object(3, &format!("<< /Title <FEFF{}> /Author <FEFF{}> /Producer (Waraq) >>", hex(&d.title.title), hex(&d.title.writers.join("، "))));
    for (i, (f, u)) in fonts.iter().enumerate() {
        let at = 4 + i * 5; let face = &l.faces[*f as usize]; let k = 1000. / face.units_per_em() as f64; let b = face.global_bounding_box(); let name = format!("WARAQ{}+Font{f}", (b'A' + i as u8) as char);
        o.object(at, &format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>", at + 1, at + 4));
        let w: String = u.glyphs.keys().map(|&g| format!("{g} [{}] ", num(face.glyph_hor_advance(GlyphId(g)).unwrap_or(0) as f64 * k))).collect();
        o.object(at + 1, &format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /CIDToGIDMap /Identity /DW 0 /W [{w}] >>", at + 2));
        o.object(at + 2, &format!("<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R >>", num(b.x_min as f64 * k), num(b.y_min as f64 * k), num(b.x_max as f64 * k), num(b.y_max as f64 * k), num(face.ascender() as f64 * k), num(face.descender() as f64 * k), num(face.capital_height().unwrap_or(700) as f64 * k), at + 3));
        let file = subset(face, &u.glyphs.keys().copied().collect()); o.stream(at + 3, &format!("/Length1 {}", file.len()), &file);
        let known: Vec<_> = u.glyphs.iter().filter(|g| !g.1.is_empty()).collect(); let mut m = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Waraq def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
        for c in known.chunks(100) { let _ = writeln!(m, "{} beginbfchar", c.len()); for (g, t) in c { let _ = writeln!(m, "<{g:04X}> <{}>", hex(t)); } m += "endbfchar\n" }
        m += "endcmap CMapName currentdict /CMap defineresource pop end end"; o.stream(at + 4, "", m.as_bytes());
    }
    for (i, c) in sheets.iter().enumerate() { let at = first + i * 2; o.object(at, &format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>", at + 1)); o.stream(at + 1, "", c.as_bytes()) }
    o.finish()
}
struct Outline(String, f64, f64, f64);
impl Outline { fn p(&self, x: f32, y: f32) -> String { format!("{} {} ", num(self.2 + x as f64 * self.1), num(self.3 + y as f64 * self.1)) } }
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) { let p = self.p(x, y); self.0 += &(p + "m\n") }
    fn line_to(&mut self, x: f32, y: f32) { let p = self.p(x, y); self.0 += &(p + "l\n") }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { let p = self.p(a, b) + &self.p(x, y); self.0 += &(p + "v\n") }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { let p = self.p(a, b) + &self.p(c, d) + &self.p(x, y); self.0 += &(p + "c\n") }
    fn close(&mut self) { self.0 += "h\n" }
}
struct Out { d: Vec<u8>, at: Vec<(usize, usize)> }
impl Out {
    fn object(&mut self, n: usize, t: &str) { self.at.push((n, self.d.len())); self.d.extend(format!("{n} 0 obj\n{t}\nendobj\n").bytes()) }
    fn stream(&mut self, n: usize, more: &str, d: &[u8]) { let z = miniz_oxide::deflate::compress_to_vec_zlib(d, 8); self.at.push((n, self.d.len())); self.d.extend(format!("{n} 0 obj\n<< /Length {} /Filter /FlateDecode {more} >>\nstream\n", z.len()).bytes()); self.d.extend(z); self.d.extend(b"\nendstream\nendobj\n") }
    fn finish(mut self) -> Vec<u8> {
        self.at.sort_unstable(); let x = self.d.len(); let mut t = format!("xref\n0 {}\n0000000000 65535 f \n", self.at.len() + 1); for (_, a) in &self.at { let _ = write!(t, "{a:010} 00000 n \n"); }
        let _ = write!(t, "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{x}\n%%EOF\n", self.at.len() + 1); self.d.extend(t.bytes()); self.d
    }
}
/// The font with every unused letter emptied. Numbers stay the same, so nothing else needs changing.
fn subset(f: &rustybuzz::ttf_parser::Face, used: &BTreeSet<u16>) -> Vec<u8> {
    let raw = f.raw_face(); let table = |t: &[u8; 4]| raw.table(Tag::from_bytes(t)).unwrap_or(&[]); let (glyf, loca, head) = (table(b"glyf"), table(b"loca"), table(b"head")); let long = head.get(51) == Some(&1); let n = f.number_of_glyphs() as usize;
    let u16at = |d: &[u8], i: usize| d.get(i..i + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]])); let place = |i: usize| if long { loca.get(i * 4..i * 4 + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize) } else { u16at(loca, i * 2) as usize * 2 };
    let shape = |g: u16| glyf.get(place(g as usize)..place(g as usize + 1)).unwrap_or(&[]);
    let mut keep: BTreeSet<u16> = used.iter().copied().chain([0]).collect(); let mut todo: Vec<u16> = keep.iter().copied().collect();
    while let Some(g) = todo.pop() {
        // Letters built from other letters need those too.
        let d = shape(g); if d.len() < 10 || d[0] & 0x80 == 0 { continue } let mut i = 10;
        loop { let (flags, part) = (u16at(d, i), u16at(d, i + 2)); if (part as usize) < n && keep.insert(part) { todo.push(part) } i += 4 + if flags & 1 != 0 { 4 } else { 2 } + if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 }; if flags & 0x20 == 0 || i + 4 > d.len() { break } }
    }
    let (mut g, mut at) = (vec![], Vec::with_capacity(n * 4 + 4)); for i in 0..n { at.extend((g.len() as u32).to_be_bytes()); if keep.contains(&(i as u16)) { g.extend_from_slice(shape(i as u16)); while g.len() % 4 != 0 { g.push(0) } } } at.extend((g.len() as u32).to_be_bytes());
    let mut h = head.to_vec(); if h.len() > 51 { h[8..12].fill(0); h[50] = 0; h[51] = 1 }
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"cvt ", table(b"cvt ").into()), (b"fpgm", table(b"fpgm").into()), (b"glyf", g), (b"head", h), (b"hhea", table(b"hhea").into()), (b"hmtx", table(b"hmtx").into()), (b"loca", at), (b"maxp", table(b"maxp").into()), (b"prep", table(b"prep").into())]; tables.retain(|t| !t.1.is_empty());
    let c = tables.len() as u16; let e = 15 - c.leading_zeros() as u16; let r = 16u16 << e; let mut o = vec![0, 1, 0, 0]; for v in [c, r, e, c * 16 - r] { o.extend(v.to_be_bytes()) }
    let mut pos = 12 + tables.len() * 16; for (t, d) in &tables { let sum = d.chunks(4).fold(0u32, |a, b| { let mut w = [0; 4]; w[..b.len()].copy_from_slice(b); a.wrapping_add(u32::from_be_bytes(w)) }); o.extend_from_slice(&t[..]); for v in [sum, pos as u32, d.len() as u32] { o.extend(v.to_be_bytes()) } pos += d.len().div_ceil(4) * 4 }
    for (_, d) in &tables { o.extend_from_slice(d); while o.len() % 4 != 0 { o.push(0) } } o
}
