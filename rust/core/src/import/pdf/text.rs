//! Draws a page without drawing it: collects each letter with its place, size and weight.
use super::file::{inflate_partly, space, Dict, Lexer, Obj, PDFFile};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::OnceLock};

#[derive(Clone)]
pub struct Glyph {
    pub x: f64, pub y: f64, pub w: f64, pub size: f64,
    /// Height of the shape's middle above the baseline, for telling dots above from dots below.
    pub mid: f64, pub center: f64,
    pub text: Rc<str>, pub font: Rc<str>, pub bold: bool,
    /// The text came from the shape itself, so a bracket is stored as it looks and not as it is typed.
    pub shaped: bool, pub mark: bool,
    /// Place in the order the page draws.
    pub order: usize,
}
impl Glyph { pub fn right(&self) -> f64 { self.x + self.w } }

pub fn is_mark(c: char) -> bool { matches!(c, '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{E110}'..='\u{E115}' | '\u{300}'..='\u{36F}' | '\u{6D6}'..='\u{6E4}' | '\u{6E7}'..='\u{6ED}') }
fn all_marks(t: &str) -> bool { !t.is_empty() && t.chars().all(is_mark) }

// MARK: shapes

/// The letters behind a shape. The table is made by scripts/make-glyph-table.py from the bundled fonts: shape hash to letters, deflated.
fn letters(hash: u32) -> Option<&'static str> {
    static T: OnceLock<(Vec<u8>, Vec<(u32, u16)>)> = OnceLock::new();
    let (b, at) = T.get_or_init(|| {
        let (b, mut o, mut p) = (inflate_partly(include_bytes!("glyphs.bin"), 1 << 16), vec![], 0);
        while p < b.len() {
            let text = p; p += 1 + usize::from(b[p]);
            let n = usize::from(u16::from_le_bytes([b[p], b[p + 1]])); p += 2;
            for h in b[p..p + 4 * n].chunks_exact(4) { o.push((u32::from_le_bytes([h[0], h[1], h[2], h[3]]), text as u16)) }
            p += 4 * n;
        }
        o.sort_unstable(); (b, o)
    });
    let i = usize::from(at[at.binary_search_by_key(&hash, |x| x.0).ok()?].1);
    std::str::from_utf8(&b[i + 1..i + 1 + usize::from(b[i])]).ok()
}

/// The shapes stored in an embedded TrueType font.
struct Outlines { d: Vec<u8>, glyf: i64, loca: (i64, i64), em: f64, long: bool, codes: HashMap<u16, u16>, left: std::cell::Cell<usize> }
struct Shape { hash: u32, mid: f64, center: f64 }
impl Outlines {
    fn new(d: Vec<u8>) -> Option<Outlines> {
        // Points a font may spend. Real ones stay far below; a file made to stall the app does not.
        let mut o = Outlines { d, glyf: 0, loca: (0, 0), em: 1000., long: false, codes: HashMap::new(), left: std::cell::Cell::new(60_000_000) };
        let mut t: HashMap<&[u8], (i64, i64)> = HashMap::new();
        for i in 0..o.u16(4) { let p = 12 + i * 16; let Some(tag) = o.d.get(p as usize..p as usize + 16) else { break }; t.insert(&tag[..4], (o.u32(p + 8), o.u32(p + 12))); }
        let (glyf, loca, head, cmap) = (t.get(&b"glyf"[..])?.0, *t.get(&b"loca"[..])?, t.get(&b"head"[..])?.0, t.get(&b"cmap"[..]).map(|c| c.0));
        o.glyf = glyf; o.loca = loca; o.em = o.u16(head + 18).max(16) as f64; o.long = o.u16(head + 50) == 1;
        if let Some(c) = cmap { o.codes = o.read_codes(c) }
        Some(o)
    }
    fn byte(&self, i: i64) -> Option<u8> { self.d.get(usize::try_from(i).ok()?).copied() }
    fn u16(&self, i: i64) -> i64 { match (self.byte(i), self.byte(i + 1)) { (Some(a), Some(b)) => i64::from(a) << 8 | i64::from(b), _ => 0 } }
    fn s16(&self, i: i64) -> i64 { i64::from(self.u16(i) as i16) }
    fn u32(&self, i: i64) -> i64 { let h = self.u16(i); if h < 0x4000 { h << 16 | self.u16(i + 2) } else { 0x3FFF_FFFF } }
    fn read_codes(&self, c: i64) -> HashMap<u16, u16> {
        let (mut o, mut left) = (HashMap::new(), 2_000_000);
        for i in 0..self.u16(c + 2).min(20) {
            let t = c + self.u32(c + 4 + i * 8 + 4);
            match self.u16(t) {
                0 => for k in 0..256 { if let Some(g @ 1..) = self.byte(t + 6 + k) { o.insert(k as u16, u16::from(g)); } },
                6 => for k in 0..self.u16(t + 8) { o.insert((self.u16(t + 6) + k) as u16, self.u16(t + 10 + 2 * k) as u16); },
                4 => {
                    let n = self.u16(t + 6);
                    for s in (0..n.min(16384)).step_by(2) {
                        let at = t + 16 + 3 * n + s;
                        let (end, start, delta, off) = (self.u16(t + 14 + s), self.u16(t + 16 + n + s), self.u16(t + 16 + 2 * n + s), self.u16(at));
                        if start > end || end >= 0xFFFF { continue }
                        left -= end - start; if left < 0 { return o }
                        for k in start..=end {
                            let g = if off == 0 { k + delta } else { self.u16(at + off + 2 * (k - start)) };
                            if g > 0 { o.insert(k as u16, (if off == 0 { g } else { g + delta }) as u16); }
                        }
                    }
                }
                _ => {}
            }
        }
        o
    }
    /// For fonts whose text is stored one byte per letter.
    fn glyph(&self, code: u32) -> Option<u32> { let c = code as u16; self.codes.get(&c).or(self.codes.get(&(0xF000 + c))).map(|&g| g.into()) }

    fn range(&self, g: u32) -> Option<(i64, i64)> {
        let (g, l) = (i64::from(g), self.loca);
        if g >= 65536 || (g + 2) * if self.long { 4 } else { 2 } > l.1 { return None }
        let at = |g| if self.long { self.u32(l.0 + g * 4) } else { self.u16(l.0 + g * 2) * 2 };
        let (a, b) = (at(g), at(g + 1));
        if a < b && b < 0x3FF_FFFF && self.glyf + b <= self.d.len() as i64 { Some((self.glyf + a, self.glyf + b)) } else { None }
    }
    fn shape(&self, g: u32) -> Option<Shape> {
        let (a, b) = self.range(g)?; if b - a <= 10 { return None }
        let (mut hash, mut left) = (0x811c9dc5, 4000); self.add(g, &mut hash, 0, &mut left);
        let middle = |i| (self.s16(a + i) + self.s16(a + i + 4)) as f64 / 2. / self.em;
        Some(Shape { hash, mid: middle(4), center: middle(2) })
    }
    /// Matches outline() in scripts/make-glyph-table.py.
    fn add(&self, g: u32, h: &mut u32, depth: usize, left: &mut usize) {
        fn put(h: &mut u32, v: i64) { for b in (v as u16).to_le_bytes() { *h = (*h ^ u32::from(b)).wrapping_mul(0x01000193) } }
        let Some((a, z)) = self.range(g) else { return };
        if depth >= 8 || *left == 0 { return }
        *left -= 1;
        let (n, mut p) = (self.s16(a), a + 10);
        if n < 0 {
            let mut more = true;
            while more && p + 4 <= z && *left > 0 {
                let (f, c) = (self.u16(p), self.u16(p + 2)); p += 4; more = f & 32 != 0;
                let small = |i| i64::from(self.byte(i).unwrap_or(0) as i8);
                let (x, y) = if f & 1 != 0 { p += 4; (self.s16(p - 4), self.s16(p - 2)) } else { p += 2; (small(p - 2), small(p - 1)) };
                p += if f & 8 != 0 { 2 } else if f & 64 != 0 { 4 } else if f & 128 != 0 { 8 } else { 0 };
                put(h, x); put(h, y);
                self.add(c as u32, h, depth + 1, left);
            }
            return
        }
        if n == 0 { return }
        let ends: Vec<i64> = (0..n).map(|i| self.u16(p + 2 * i)).collect(); p += 2 * n; p += 2 + self.u16(p);
        let total = ends[ends.len() - 1] as usize + 1; if total >= 20000 { return }
        let Some(rest) = self.left.get().checked_sub(total + ends.len()) else { return }; self.left.set(rest);
        let mut flags: Vec<u8> = Vec::with_capacity(total);
        while flags.len() < total && p < z {
            let Some(f) = self.byte(p) else { break }; p += 1; flags.push(f);
            if f & 8 != 0 && p < z { let n = usize::from(self.byte(p).unwrap_or(0)).min(total - flags.len()); flags.resize(flags.len() + n, f); p += 1 }
        }
        if flags.len() != total { return }
        let mut axis = |short: u8, same: u8| -> Vec<i64> {
            let mut v = 0;
            flags.iter().map(|f| {
                if f & short != 0 { let b = i64::from(self.byte(p).unwrap_or(0)); v += if f & same != 0 { b } else { -b }; p += 1 } else if f & same == 0 { v += self.s16(p); p += 2 }
                v
            }).collect()
        };
        let (xs, ys) = (axis(2, 16), axis(4, 32));
        for (x, y) in xs.into_iter().zip(ys) { put(h, x); put(h, y) }
        for e in ends { put(h, e) }
    }
}

// MARK: fonts

struct Font {
    wide: bool, name: Rc<str>, bold: bool, widths: HashMap<i64, f64>, normal: f64, unicode: HashMap<u32, Rc<str>>, outlines: Option<Outlines>,
    gids: Option<Vec<u8>>, lengths: Vec<(usize, u32, u32)>, known: RefCell<HashMap<u32, Glyph>>,
}
/// Codes 128 to 159 in the Windows Latin set.
const ODD: [&str; 32] = ["€", "", "‚", "ƒ", "„", "…", "†", "‡", "ˆ", "‰", "Š", "‹", "Œ", "", "Ž", "", "", "‘", "’", "“", "”", "•", "–", "—", "˜", "™", "š", "›", "œ", "", "ž", "Ÿ"];
const NAMED: [(&str, &str); 40] = [("space", " "), ("period", "."), ("comma", ","), ("colon", ":"), ("semicolon", ";"), ("exclam", "!"), ("question", "?"), ("parenleft", "("), ("parenright", ")"), ("hyphen", "-"), ("endash", "–"), ("emdash", "—"),
    ("quoteright", "’"), ("quoteleft", "‘"), ("quotedblleft", "“"), ("quotedblright", "”"), ("quotesingle", "'"), ("quotedbl", "\""), ("guillemotleft", "«"), ("guillemotright", "»"), ("ellipsis", "…"), ("slash", "/"), ("numbersign", "#"), ("ampersand", "&"),
    ("zero", "0"), ("one", "1"), ("two", "2"), ("three", "3"), ("four", "4"), ("five", "5"), ("six", "6"), ("seven", "7"), ("eight", "8"), ("nine", "9"), ("fi", "fi"), ("fl", "fl"), ("eacute", "é"), ("bracketleft", "["), ("bracketright", "]"), ("asterisk", "*")];

fn letter(n: &str) -> Option<Rc<str>> {
    let base = n.split('.').find(|x| !x.is_empty()).unwrap_or(n);
    if let Some(v) = NAMED.iter().find(|x| x.0 == base) { return Some(v.1.into()) }
    if base.len() == 1 { return Some(base.into()) }
    let hex = if let Some(x) = base.strip_prefix("uni") { x.get(..4).unwrap_or(x) } else { base.strip_prefix('u')? };
    if hex.len() < 4 { return None }
    Some(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?.to_string().into())
}
fn number(b: &[u8]) -> u32 { b.iter().take(4).fold(0, |a, &c| a << 8 | u32::from(c)) }
fn utf16(b: &[u8]) -> Rc<str> {
    let one = [0, b.first().copied().unwrap_or(0)];
    let pairs = if b.len() == 1 { &one } else { b }.chunks_exact(2).map(|x| u16::from_be_bytes([x[0], x[1]]));
    char::decode_utf16(pairs).map(|c| c.unwrap_or('\u{FFFD}')).filter(|&c| c != '\0').collect::<String>().into()
}
fn codespace(d: &[u8]) -> Vec<(usize, u32, u32)> {
    let (mut lx, mut out, mut inside, mut p) = (Lexer::new(d, 0), vec![], false, None::<Rc<[u8]>>);
    while let Some(o) = lx.next(0) {
        match o {
            Obj::Op(a, b) => match lx.word(a, b) { b"begincodespacerange" => inside = true, b"endcodespacerange" => inside = false, _ => {} },
            Obj::Str(s) if inside => match p.take() { None => p = Some(s), Some(a) => { let (x, y) = (number(&a), number(&s)); if x <= y && !s.is_empty() { out.push((s.len(), x, y)) } } },
            _ => {}
        }
    }
    if out.len() > 1 || out.first().is_some_and(|x| x.0 == 1) { out } else { vec![] }
}
fn read_map(d: &[u8], m: &mut HashMap<u32, Rc<str>>) {
    let (mut lx, mut mode, mut q, mut o) = (Lexer::new(d, 0), 0, vec![], HashMap::new());
    while let Some(x) = lx.next(0) {
        if let Obj::Op(a, b) = x { mode = match lx.word(a, b) { b"beginbfchar" => 1, b"beginbfrange" => 2, _ => 0 }; q.clear(); continue }
        if mode == 0 || o.len() >= 70000 { continue }
        q.push(x); if q.len() <= mode { continue }
        match &q[..] {
            [Obj::Str(a), Obj::Str(b)] => { o.insert(number(a), utf16(b)); }
            [Obj::Str(a), Obj::Str(b), to] => {
                let x = number(a); let y = number(b).min(x.saturating_add(65535));
                match to {
                    Obj::Arr(l) => for (k, v) in (x..=y).zip(l.iter()) { if let Obj::Str(s) = v { o.insert(k, utf16(s)); } },
                    Obj::Str(s) => if let Some(&e) = s.last() {
                        for k in x..=y {
                            let (mut t, v, n) = (s.to_vec(), u32::from(e) + (k - x), s.len()); t[n - 1] = v as u8;
                            if n > 1 { t[n - 2] = (u32::from(t[n - 2]) + (v >> 8)) as u8 }
                            o.insert(k, utf16(&t));
                        }
                    },
                    _ => {}
                }
            }
            _ => {}
        }
        q.clear();
    }
    m.extend(o);
}

impl Font {
    fn new(f: &PDFFile, o: &Dict) -> Font {
        let mut s = Font { wide: false, name: "".into(), bold: false, widths: HashMap::new(), normal: 1., unicode: HashMap::new(), outlines: None, gids: None, lengths: vec![], known: Default::default() };
        let data = |x: Option<&Obj>| x.and_then(|x| f.data(x));
        let kind = f.get(o.get("Subtype")).name();
        let mut desc = f.dict(o.get("FontDescriptor"));
        if kind == Some("Type0") {
            s.wide = true;
            let de = f.dict(f.arr(o.get("DescendantFonts")).first()); desc = f.dict(de.get("FontDescriptor"));
            s.normal = f.get(de.get("DW")).num().unwrap_or(1000.) / 1000.;
            let w = f.arr(de.get("W")); let at = |i| f.get(w.get(i)); let mut i = 0;
            // A font has at most 65536 letters, so a longer list is damage.
            while i + 1 < w.len() && s.widths.len() < 200_000 {
                let Some(a) = at(i).int() else { break };
                if let Obj::Arr(l) = at(i + 1) { for (k, v) in (a..).zip(l.iter()) { s.widths.insert(k, f.get(Some(v)).num().unwrap_or(0.) / 1000.); } i += 2; continue }
                let (Some(b), Some(v)) = (at(i + 1).int(), at(i + 2).num()) else { break };
                if b < a || b - a >= 70000 { break }
                for k in a..=b { s.widths.insert(k, v / 1000.); } i += 3;
            }
            s.gids = data(de.get("CIDToGIDMap")).map(|m| m.into_owned());
            if let Some(e) = data(o.get("Encoding")) { s.lengths = codespace(&e) }
        } else {
            let mut scale = 0.001;
            if kind == Some("Type3") { scale = f.nums(o.get("FontMatrix")).first().map_or(0.001, |x| x.abs()); if scale == 0. { scale = 0.001 } }
            let first = f.get(o.get("FirstChar")).int().unwrap_or(0);
            for (k, v) in (first..).zip(f.nums(o.get("Widths")).into_iter().take(256)) { s.widths.insert(k, v * scale); }
            s.normal = f.get(desc.get("MissingWidth")).num().unwrap_or(500.) * scale;
            for i in 32..=255u8 { s.unicode.insert(i.into(), if (128..160).contains(&i) { ODD[usize::from(i) - 128].into() } else { char::from(i).to_string().into() }); }
            let mut at = 0u32;
            for x in f.arr(f.dict(o.get("Encoding")).get("Differences")) {
                match f.get(Some(x)) { Obj::Num(n) => at = n.clamp(0., 65535.) as u32, Obj::Name(n) => { if let Some(u) = letter(n) { s.unicode.insert(at, u); } at += 1 } _ => {} }
            }
        }
        let name = |x| f.get(x).name().unwrap_or("");
        s.name = match name(o.get("BaseFont")) { "" => name(desc.get("FontName")), n => n }.into();
        if let Some(u) = data(o.get("ToUnicode")) { read_map(&u, &mut s.unicode) }
        s.outlines = data(desc.get("FontFile2")).and_then(|d| Outlines::new(d.into_owned()));
        let l = s.name.to_lowercase();
        s.bold = ["bold", "black", "heavy"].iter().any(|x| l.contains(x)) || f.get(desc.get("FontWeight")).num().unwrap_or(400.) >= 600. || f.get(desc.get("Flags")).int().unwrap_or(0) & 0x40000 != 0;
        s
    }
    /// The codes in a string, each with the bytes it takes.
    fn codes(&self, s: &[u8]) -> Vec<(u32, usize)> {
        if !self.wide { return s.iter().map(|&c| (c.into(), 1)).collect() }
        if self.lengths.is_empty() { return s.chunks_exact(2).map(|x| (number(x), 2)).collect() }
        let (mut o, mut i) = (vec![], 0);
        while i < s.len() {
            let r = &s[i..];
            let n = (1..=r.len().min(4)).find(|&k| { let v = number(&r[..k]); self.lengths.iter().any(|x| x.0 == k && x.1 <= v && v <= x.2) }).unwrap_or(r.len().min(2));
            o.push((number(&r[..n]), n)); i += n;
        }
        o
    }
    fn glyph(&self, code: u32) -> Glyph {
        if let Some(g) = self.known.borrow().get(&code) { return g.clone() }
        let w = self.widths.get(&code.into()).copied().unwrap_or(self.normal);
        let mut g = Glyph { x: 0., y: 0., w, size: 0., mid: 0.3, center: w / 2., text: self.unicode.get(&code).cloned().unwrap_or_else(|| "".into()), font: self.name.clone(), bold: self.bold, shaped: false, mark: false, order: 0 };
        if let Some(o) = &self.outlines {
            let id = match &self.gids { _ if !self.wide => o.glyph(code), None => Some(code), Some(m) => Some((code as usize).checked_mul(2).and_then(|i| m.get(i..i + 2)).map_or(0, number)) };
            match id.map(|id| o.shape(id)) {
                None => {}
                Some(None) => if w > 0.05 && (!self.wide || self.gids.is_some() || g.text.is_empty()) { g.text = " ".into() },
                Some(Some(s)) => { g.mid = s.mid; g.center = s.center; if let Some(t) = letters(s.hash) { g.text = t.into(); g.shaped = true } }
            }
        }
        g.mark = all_marks(&g.text);
        self.known.borrow_mut().insert(code, g.clone()); g
    }
}

// MARK: drawing

#[derive(Clone, Copy)]
struct Matrix { a: f64, b: f64, c: f64, d: f64, e: f64, f: f64 }
const UNIT: Matrix = Matrix { a: 1., b: 0., c: 0., d: 1., e: 0., f: 0. };
impl Matrix {
    /// self first, then m.
    fn then(self, m: Matrix) -> Matrix { let s = self; Matrix { a: s.a * m.a + s.b * m.c, b: s.a * m.b + s.b * m.d, c: s.c * m.a + s.d * m.c, d: s.c * m.b + s.d * m.d, e: s.e * m.a + s.f * m.c + m.e, f: s.e * m.b + s.f * m.d + m.f } }
    fn of(n: &[f64]) -> Option<Matrix> { if let [a, b, c, d, e, f] = *n { Some(Matrix { a, b, c, d, e, f }) } else { None } }
}
#[derive(Clone)]
struct State { m: Matrix, font: Option<Rc<Font>>, size: f64, char: f64, word: f64, stretch: f64, lead: f64, rise: f64 }

pub struct Page { pub width: f64, pub height: f64, pub glyphs: Vec<Glyph> }
pub struct PDFText<'a> { file: &'a PDFFile<'a>, fonts: HashMap<i64, Rc<Font>>, glyphs: Vec<Glyph>, steps: usize, sideways: usize, pub images: usize }

impl<'a> PDFText<'a> {
    pub fn new(file: &'a PDFFile<'a>) -> PDFText<'a> { PDFText { file, fonts: HashMap::new(), glyphs: vec![], steps: 0, sideways: 0, images: 0 } }
    pub fn read(&mut self) -> Vec<Page> {
        self.file.pages().into_iter().map(|p| {
            let [x, y, r, t] = p.bounds; let (w, h) = (r - x, t - y);
            let mut best: Option<Page> = None;
            // The way the page says it is turned, then the others if its text still lies on its side.
            for turn in [p.rotate, (p.rotate + 270) % 360, (p.rotate + 90) % 360] {
                self.glyphs = vec![]; self.sideways = 0;
                let m = Matrix { e: -x, f: -y, ..UNIT }.then(match turn {
                    90 => Matrix { a: 0., b: -1., c: 1., d: 0., e: 0., f: w },
                    180 => Matrix { a: -1., d: -1., e: w, f: h, ..UNIT },
                    270 => Matrix { a: 0., b: 1., c: -1., d: 0., e: h, f: 0. },
                    _ => UNIT,
                });
                self.draw(&p.content, &p.resources, State { m, font: None, size: 0., char: 0., word: 0., stretch: 1., lead: 0., rise: 0. }, 0);
                for (i, g) in self.glyphs.iter_mut().enumerate() { g.order = i }
                let mut glyphs = std::mem::take(&mut self.glyphs); let n = glyphs.len();
                if best.as_ref().map_or(true, |b| n > b.glyphs.len()) { glyphs.shrink_to_fit(); let (width, height) = if turn % 180 != 0 { (h, w) } else { (w, h) }; best = Some(Page { width, height, glyphs }) }
                if self.sideways <= n { break }
            }
            best.unwrap_or(Page { width: w, height: h, glyphs: vec![] })
        }).collect()
    }
    fn font(&mut self, o: &Obj) -> Rc<Font> {
        let f = self.file; let new = || Rc::new(Font::new(f, &f.dict(Some(o))));
        if let Obj::Ref(id) = o { self.fonts.entry(*id).or_insert_with(new).clone() } else { new() }
    }
    fn show(&mut self, s: &State, tm: &mut Matrix, b: &[u8]) {
        let Some(f) = &s.font else { return }; if self.glyphs.len() >= 400_000 { return }
        for (code, len) in f.codes(b) {
            let mut g = f.glyph(code);
            let t = Matrix { a: s.size * s.stretch, d: s.size, f: s.rise, ..UNIT }.then(*tm).then(s.m);
            let sx = (t.a * t.a + t.b * t.b).sqrt(); let adv = g.w * s.size + s.char + if len == 1 && code == 32 { s.word } else { 0. };
            // Skip sideways text, such as a watermark across the page.
            if t.b.abs() >= 0.2 * sx.max(0.001) || t.a < 0. { self.sideways += 1 } else if t.e.is_finite() && t.f.is_finite() && sx > 0.5 && sx < 1000. {
                g.size = sx.max(t.d.abs()); g.x = t.e; g.y = t.f; g.center = t.e + g.center * t.a; g.mid *= t.d; g.w *= sx;
                self.glyphs.push(g)
            }
            *tm = Matrix { e: adv * s.stretch, ..UNIT }.then(*tm);
        }
    }
    fn draw(&mut self, content: &[u8], res: &Rc<Dict>, start: State, depth: usize) {
        let file = self.file;
        let (mut lx, mut s, mut stack, mut q, mut tm, mut lm) = (Lexer::new(content, 0), start, Vec::<State>::new(), Vec::<Obj>::new(), UNIT, UNIT);
        let [table, forms, props] = ["Font", "XObject", "Properties"].map(|k| file.dict(res.get(k)));
        let (mut local, mut spans) = (HashMap::<Rc<str>, Rc<Font>>::new(), Vec::<(Option<Rc<str>>, usize)>::new());
        fn step(x: f64, y: f64, lm: &mut Matrix, tm: &mut Matrix) { *lm = Matrix { e: x, f: y, ..UNIT }.then(*lm); *tm = *lm }
        while let Some(o) = lx.next(0) {
            let Obj::Op(a, b) = o else { q.push(o); if q.len() > 200 { q.drain(..100); } continue };
            self.steps += 1; if self.steps > 8_000_000 { return }
            let n = |i: usize| q.get(i).and_then(Obj::num).unwrap_or(0.);
            let matrix = || Matrix::of(&q[q.len().saturating_sub(6)..].iter().map(|x| x.num().unwrap_or(0.)).collect::<Vec<_>>());
            match lx.word(a, b) {
                b"q" => if stack.len() < 500 { stack.push(s.clone()) },
                b"Q" => if let Some(l) = stack.pop() { s = l },
                b"cm" => if let Some(m) = matrix() { s.m = m.then(s.m) },
                b"BT" => { tm = UNIT; lm = UNIT }
                b"Tf" => {
                    if let Some(Obj::Name(k)) = q.first() {
                        if !local.contains_key(k) { if let Some(o) = table.get(k) { local.insert(k.clone(), self.font(o)); } }
                        s.font = local.get(k).cloned();
                    }
                    s.size = n(1)
                }
                b"Td" => step(n(0), n(1), &mut lm, &mut tm),
                b"TD" => { s.lead = -n(1); step(n(0), n(1), &mut lm, &mut tm) }
                b"Tm" => if let Some(m) = matrix() { lm = m; tm = m },
                b"T*" => step(0., -s.lead, &mut lm, &mut tm),
                b"TL" => s.lead = n(0),
                b"Tc" => s.char = n(0),
                b"Tw" => s.word = n(0),
                b"Tz" => s.stretch = n(0) / 100.,
                b"Ts" => s.rise = n(0),
                b"Tj" => if let Some(Obj::Str(b)) = q.last() { self.show(&s, &mut tm, b) },
                b"'" => { step(0., -s.lead, &mut lm, &mut tm); if let Some(Obj::Str(b)) = q.last() { self.show(&s, &mut tm, b) } }
                b"\"" => { s.word = n(0); s.char = n(1); step(0., -s.lead, &mut lm, &mut tm); if let Some(Obj::Str(b)) = q.last() { self.show(&s, &mut tm, b) } }
                b"TJ" => if let Some(Obj::Arr(a)) = q.last() {
                    for x in a.iter() { if let Obj::Str(b) = x { self.show(&s, &mut tm, b) } else if let Some(v) = x.num() { tm = Matrix { e: -v / 1000. * s.size * s.stretch, ..UNIT }.then(tm) } }
                },
                b"gs" => if let Some(Obj::Name(g)) = q.last() {
                    let g = file.dict(file.dict(res.get("ExtGState")).get(g));
                    if let [f, size] = file.arr(g.get("Font")) { if let Obj::Ref(_) = f { s.font = Some(self.font(f)) } s.size = file.get(Some(size)).num().unwrap_or(s.size) }
                },
                b"Do" => if let Some(form) = q.last().and_then(|x| forms.get(x.name()?)) {
                    let fd = file.dict(Some(form)); let kind = file.get(fd.get("Subtype")).name();
                    if kind == Some("Image") { self.images += 1 }
                    if kind == Some("Form") && depth < 12 {
                        if let Some(body) = file.data(form) {
                            let m = Matrix::of(&file.nums(fd.get("Matrix"))).unwrap_or(UNIT).then(s.m);
                            let own = fd.get("Resources").map(|r| file.dict(Some(r)));
                            self.draw(&body, own.as_ref().unwrap_or(res), State { m, ..s.clone() }, depth + 1)
                        }
                    }
                },
                b"BDC" => {
                    let d = match q.last() { Some(Obj::Name(k)) => file.dict(props.get(k)), Some(l) => l.dict().cloned().unwrap_or_default(), None => Default::default() };
                    let actual = if let Obj::Str(b) = file.get(d.get("ActualText")) {
                        Some(match &b[..] { [0xFE, 0xFF, t @ ..] => utf16(t), [0xEF, 0xBB, 0xBF, t @ ..] => String::from_utf8_lossy(t).into(), t => t.iter().map(|&c| char::from(c)).collect::<String>().into() })
                    } else { None };
                    spans.push((actual, self.glyphs.len()))
                }
                b"BMC" => spans.push((None, self.glyphs.len())),
                b"EMC" => if let Some((Some(t), at)) = spans.pop() {
                    let part = &self.glyphs[at.min(self.glyphs.len())..];
                    if !part.iter().all(|g| g.shaped || &*g.text == " ") {
                        // The file says what these shapes read as, so they become one piece.
                        let mut g = part[0].clone();
                        let (x, r) = part.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(x, r), g| (x.min(g.x), r.max(g.right())));
                        if let Some(b) = part.iter().find(|g| !g.mark && g.w > 0.) { g.y = b.y }
                        g.x = x; g.w = r - x; g.center = (x + r) / 2.; g.mark = all_marks(&t); g.text = t; g.shaped = false;
                        self.glyphs.truncate(at); self.glyphs.push(g)
                    }
                },
                b"BI" => {
                    // Inline picture: jump to its end.
                    self.images += 1;
                    let end = content.get(lx.p..).and_then(|r| r.windows(4).position(|w| space(w[0]) && &w[1..3] == b"EI" && space(w[3])));
                    lx.p = end.map_or(content.len(), |i| lx.p + i + 3)
                }
                _ => {}
            }
            q.clear();
        }
    }
}
