//! Arabic and Latin lettering: joins letters, orders mixed directions, breaks lines, and remembers what it has drawn.
use crate::gfx::{cover, Canvas, Color, Mask};
use rustybuzz::{ttf_parser::{GlyphId, OutlineBuilder}, Direction, Face, UnicodeBuffer};
use std::{collections::HashMap, ops::Range};
use tiny_skia::{PathBuilder, Transform};
use unicode_segmentation::UnicodeSegmentation;

pub type Font = u8;
pub const AMIRI: Font = 0; pub const AMIRI_BOLD: Font = 1; pub const KUFI: Font = 2; pub const RUQAA: Font = 3; pub const UI: Font = 4; pub const UI_BOLD: Font = 5;
/// The fonts inside the app, as files.
pub static FILES: [&[u8]; 6] = [include_bytes!("../fonts/Amiri-Regular.ttf"), include_bytes!("../fonts/Amiri-Bold.ttf"), include_bytes!("../fonts/ReemKufi-Regular.ttf"), include_bytes!("../fonts/ArefRuqaa-Bold.ttf"), include_bytes!("../fonts/Vazirmatn-Regular.ttf"), include_bytes!("../fonts/Vazirmatn-SemiBold.ttf")];

#[derive(Debug, Clone, Copy)]
pub struct Glyph { pub font: Font, pub id: u16, pub x: f32, pub y: f32, /** The letter it came from, as a byte offset. */ pub at: u32, pub advance: f32, pub rtl: bool }
/// One line of text, ready to draw, with its origin at the left end of the baseline.
#[derive(Debug, Clone, Default)]
pub struct Line { pub width: f32, /** Space at the end of the line, which hangs outside the column. */ pub hang: f32, pub glyphs: Vec<Glyph> }

struct Pen(PathBuilder);
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.0.move_to(x, -y) }
    fn line_to(&mut self, x: f32, y: f32) { self.0.line_to(x, -y) }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.0.quad_to(a, -b, x, -y) }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.0.cubic_to(a, -b, c, -d, x, -y) }
    fn close(&mut self) { self.0.close() }
}

pub struct Letters {
    pub faces: Vec<Face<'static>>, files: Vec<&'static [u8]>, system: std::vec::IntoIter<(std::path::PathBuf, u32)>, homes: HashMap<char, Font>,
    masks: HashMap<(Font, u16, u32, u8), Option<Mask>>, weight: usize, pub icons: HashMap<(usize, u32), Option<Mask>>,
}
impl Default for Letters { fn default() -> Self { Letters::new() } }
impl Letters {
    pub fn new() -> Letters {
        Letters { faces: FILES.iter().map(|f| Face::from_slice(f, 0).expect("built-in font")).collect(), files: FILES.to_vec(), system: system_fonts().into_iter(), homes: HashMap::new(), masks: HashMap::new(), weight: 0, icons: HashMap::new() }
    }
    pub fn file(&self, f: Font) -> &'static [u8] { self.files[f as usize] }
    /// Height above and below the baseline for a font at size 1, as the font itself states them.
    pub fn metrics(&self, f: Font) -> (f32, f32, f32) { let a = &self.faces[f as usize]; let k = a.units_per_em() as f32; (a.ascender() as f32 / k, -a.descender() as f32 / k, a.line_gap() as f32 / k) }
    /// Where the baseline goes in a line of a given height, measured from its top.
    pub fn baseline(&self, f: Font, size: f32, height: f32) -> f32 { let (a, d, _) = self.metrics(f); (height - (a + d) * size) / 2. + a * size }

    /// The font that can draw `c`, preferring `want`. Letters outside the app's own fonts come from the system's.
    fn home(&mut self, c: char, want: Font) -> Font {
        if (c as u32) < 0x20 || self.faces[want as usize].glyph_index(c).is_some() { return want }
        if let Some(&f) = self.homes.get(&c) { return f }
        let near = if want == AMIRI_BOLD || want == UI_BOLD { UI_BOLD } else { UI };
        let mut at = [near, UI, AMIRI].into_iter().chain(6..self.faces.len() as u8).find(|&f| self.faces[f as usize].glyph_index(c).is_some());
        while at.is_none() && self.faces.len() < 40 {
            let Some((path, index)) = self.system.next() else { break };
            let Ok(d) = std::fs::read(path) else { continue };
            // Kept for as long as the app runs; only read once something needs it.
            let d: &'static [u8] = Box::leak(d.into_boxed_slice());
            let Some(f) = Face::from_slice(d, index) else { continue };
            self.faces.push(f); self.files.push(d);
            if self.faces.last().unwrap().glyph_index(c).is_some() { at = Some(self.faces.len() as u8 - 1) }
        }
        let f = at.unwrap_or(want); self.homes.insert(c, f); f
    }

    /// Shapes one line. `spans` says which font each part wants and covers the whole text.
    pub fn shape(&mut self, text: &str, spans: &[(Range<usize>, Font)], size: f32, rtl: bool) -> Line {
        let mut line = Line::default(); if text.is_empty() { return line }
        // Give every letter a font that has it. Marks and joiners stay with the letter before them.
        let mut parts: Vec<(Range<usize>, Font)> = vec![];
        for (r, want) in spans {
            for (i, c) in text[r.clone()].char_indices() {
                let i = i + r.start; let e = i + c.len_utf8();
                let joins = matches!(c, '\u{200C}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{300}'..='\u{36F}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
                let f = match parts.last() { Some(l) if joins && i > r.start => l.1, _ => self.home(c, *want) };
                match parts.last_mut() { Some(l) if l.1 == f && l.0.end == i => l.0.end = e, _ => parts.push((i..e, f)) }
            }
        }
        let info = unicode_bidi::BidiInfo::new(text, Some(if rtl { unicode_bidi::Level::rtl() } else { unicode_bidi::Level::ltr() }));
        let mut x = 0f32;
        for p in &info.paragraphs {
            let (levels, runs) = info.visual_runs(p, p.range.clone());
            for run in runs {
                let back = levels[run.start].is_rtl();
                let mut seg: Vec<(Range<usize>, Font)> = parts.iter().filter(|q| q.0.start < run.end && q.0.end > run.start).map(|q| (q.0.start.max(run.start)..q.0.end.min(run.end), q.1)).collect();
                if back { seg.reverse() }
                for (r, f) in seg {
                    let face = &self.faces[f as usize]; let k = size / face.units_per_em() as f32;
                    let mut b = UnicodeBuffer::new(); let t = &text[r.clone()];
                    // Control characters are drawn as spaces, never as empty boxes.
                    if t.contains(|c: char| c < ' ') { b.push_str(&t.replace(|c: char| c < ' ', " ")) } else { b.push_str(t) }
                    b.set_pre_context(&text[..r.start]); b.set_post_context(&text[r.end..]);
                    b.set_direction(if back { Direction::RightToLeft } else { Direction::LeftToRight }); b.guess_segment_properties();
                    let g = rustybuzz::shape(face, &[], b);
                    for (i, p) in g.glyph_infos().iter().zip(g.glyph_positions()) {
                        let at = r.start + i.cluster as usize; let mut advance = p.x_advance as f32 * k;
                        if text.as_bytes()[at] == b'\t' { advance *= 4. }
                        line.glyphs.push(Glyph { font: f, id: i.glyph_id as u16, x: x + p.x_offset as f32 * k, y: -p.y_offset as f32 * k, at: at as u32, advance, rtl: back });
                        x += advance;
                    }
                }
            }
        }
        line.width = x;
        let end = text.trim_end_matches([' ', '\t']).len() as u32; line.hang = line.glyphs.iter().filter(|g| g.at >= end).map(|g| g.advance).sum();
        line
    }
    pub fn plain(&mut self, text: &str, font: Font, size: f32, rtl: bool) -> Line { self.shape(text, &[(0..text.len(), font)], size, rtl) }
    pub fn width(&mut self, text: &str, font: Font, size: f32) -> f32 { self.plain(text, font, size, true).width }

    /// Breaks text into lines no wider than `width`. Each range is one line, without the line end that closes it.
    pub fn wrap(&mut self, text: &str, spans: &[(Range<usize>, Font)], size: f32, width: f32, rtl: bool) -> Vec<Range<usize>> {
        let (mut out, mut at) = (vec![], 0);
        for para in text.split('\n') {
            let end = at + para.len(); let base = at; at = end + 1;
            if para.is_empty() { out.push(base..end); continue }
            let mine: Vec<(Range<usize>, Font)> = spans.iter().filter(|s| s.0.start < end && s.0.end > base).map(|s| (s.0.start.max(base) - base..s.0.end.min(end) - base, s.1)).collect();
            let l = self.shape(para, &mine, size, rtl);
            if l.width - l.hang <= width + 0.01 { out.push(base..end); continue }
            let mut advance = vec![0f32; para.len() + 1]; for g in &l.glyphs { advance[g.at as usize] += g.advance }
            let breaks: Vec<usize> = unicode_linebreak::linebreaks(para).map(|b| b.0).collect();
            let (mut start, mut last, mut w, mut from) = (0, 0, 0f32, 0);
            for b in breaks {
                loop {
                    let word = para[from..b].trim_end_matches([' ', '\t']).len() + from; let solid: f32 = advance[from..word].iter().sum();
                    if w + solid <= width + 0.01 { w += solid + advance[word..b].iter().sum::<f32>(); from = b; last = b; break }
                    if last > start { out.push(base + start..base + last); start = last; w = 0.; continue }
                    // One word wider than the column: cut it between letters.
                    let (mut x, mut cut) = (0., start);
                    for (i, g) in para[start..b].grapheme_indices(true) { x += advance[start + i..start + i + g.len()].iter().sum::<f32>(); if x > width && i > 0 { cut = start + i; break } }
                    if cut == start { from = b; last = b; break }
                    out.push(base + start..base + cut); start = cut; from = cut; last = cut; w = 0.;
                }
            }
            out.push(base + start..end);
        }
        out
    }

    pub fn draw(&mut self, to: &mut Canvas, line: &Line, x: f32, y: f32, zoom: f32, size: f32, c: Color, a: f32) {
        let s = to.s; let px = size * zoom * s; let key = (px * 64.) as u32; let base = (y * s).round() as i32; let seen = to.clipped();
        for g in &line.glyphs {
            let gx = x + g.x * zoom; if gx > seen.right() + size * zoom * 2. || gx < seen.x - size * zoom * 3. { continue }
            // Quarter-pixel steps keep the spacing even without drawing every glyph afresh.
            let q = (gx * s * 4.).round() as i32; let (ix, sub) = (q.div_euclid(4), q.rem_euclid(4) as u8); let lift = (g.y * zoom * s).round() as i32;
            if self.weight > 6 << 20 { self.masks.clear(); self.weight = 0 }
            let (faces, weight) = (&self.faces, &mut self.weight);
            let m = self.masks.entry((g.font, g.id, key, sub)).or_insert_with(|| {
                let f = &faces[g.font as usize]; let k = px / f.units_per_em() as f32; let mut p = Pen(PathBuilder::new());
                f.outline_glyph(GlyphId(g.id), &mut p)?;
                let m = cover(&p.0.finish()?, Transform::from_row(k, 0., 0., k, sub as f32 / 4., 0.), None)?; *weight += m.data.len() + 64; Some(m)
            });
            if let Some(m) = m { to.stamp(m, ix, base + lift, c, a) }
        }
    }
}

/// Where the caret can stand in a line: each letter boundary and its distance from the line's left end.
pub fn stops(text: &str, line: &Line, rtl: bool) -> Vec<(usize, f32)> {
    if text.is_empty() { return vec![(0, 0.)] }
    // Glyphs that came from the same letters share one box.
    let mut boxes: Vec<(usize, f32, f32, bool)> = vec![]; let mut x = 0.;
    for g in &line.glyphs {
        match boxes.last_mut() { Some(b) if b.0 == g.at as usize => b.2 = x + g.advance, _ => boxes.push((g.at as usize, x, x + g.advance, g.rtl)) }
        x += g.advance;
    }
    boxes.sort_by_key(|b| b.0);
    let letters: Vec<usize> = text.grapheme_indices(true).map(|g| g.0).collect();
    let (mut out, mut i) = (Vec::with_capacity(letters.len() + 1), 0);
    let mut last = if rtl { line.width } else { 0. };
    for (n, &(at, a, b, back)) in boxes.iter().enumerate() {
        let next = boxes.get(n + 1).map_or(text.len(), |b| b.0);
        let from = i; while i < letters.len() && letters[i] < next { i += 1 }
        let k = i - from;
        for j in 0..k { let t = (b - a) * j as f32 / k as f32; out.push((letters[from + j], if back { b - t } else { a + t })) }
        if k > 0 || at < next { last = if back { a } else { b } }
    }
    out.push((text.len(), last)); out
}

/// Fonts to look in for letters the app's own fonts lack, most useful first.
fn system_fonts() -> Vec<(std::path::PathBuf, u32)> {
    let mut o = vec![];
    if cfg!(windows) {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
        for f in ["segoeui.ttf", "tahoma.ttf", "arial.ttf", "seguisym.ttf", "seguiemj.ttf", "msyh.ttc", "simsun.ttc", "msgothic.ttc", "YuGothM.ttc", "malgun.ttf", "gulim.ttc", "Nirmala.ttc", "Nirmala.ttf", "mangal.ttf", "leelawui.ttf", "ebrima.ttf", "arialuni.ttf"] { o.push((dir.join(f), 0)) }
    } else {
        let mut dirs: Vec<std::path::PathBuf> = ["/usr/share/fonts", "/usr/local/share/fonts", "/run/host/fonts", "/app/share/fonts"].iter().map(Into::into).collect(); let mut n = 0;
        if let Some(h) = std::env::var_os("HOME") { dirs.push(std::path::Path::new(&h).join(".local/share/fonts")) }
        while let Some(d) = dirs.pop() {
            n += 1; if n > 400 { break }
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path(); let name = e.file_name().to_string_lossy().to_lowercase();
                if p.is_dir() { dirs.push(p) } else if (name.ends_with(".ttf") || name.ends_with(".otf") || name.ends_with(".ttc")) && (name.contains("regular") || ["dejavusans.ttf", "freesans.ttf"].contains(&name.as_str())) { o.push((p, 0)) }
            }
        }
        // The widest-ranging fonts first, and never more than a handful.
        let rank = |p: &std::path::PathBuf| { let n = p.file_name().unwrap().to_string_lossy().to_lowercase(); ["dejavusans.", "notosans-", "freesans", "symbols", "cjk", "emoji"].iter().position(|k| n.contains(k)).unwrap_or(9) };
        o.sort_by_key(|x| (rank(&x.0), x.0.clone())); o.truncate(30);
    }
    o
}
