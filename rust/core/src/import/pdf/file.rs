//! The part of PDF needed to read text: objects, compression, pages and fonts.
use crate::ImportError;
use miniz_oxide::inflate::{core as deflate, TINFLStatus};
use std::{borrow::Cow, cell::Cell, collections::{HashMap, HashSet}, rc::Rc};

pub type Dict = HashMap<Rc<str>, Obj>;
/// Strings and lists are shared, so passing an object around costs nothing. A stream or a word is a place in the bytes it was read from.
#[derive(Clone, Debug)]
pub enum Obj { Null, Bool, Num(f64), Str(Rc<[u8]>), Name(Rc<str>), Arr(Rc<Vec<Obj>>), Dict(Rc<Dict>), Ref(i64), Stream(Rc<Dict>, usize, usize), Op(usize, usize) }
impl Obj {
    pub fn num(&self) -> Option<f64> { match self { Obj::Num(v) if v.is_finite() && v.abs() < 1e9 => Some(*v), _ => None } }
    pub fn int(&self) -> Option<i64> { self.num().map(|v| v as i64) }
    pub fn name(&self) -> Option<&str> { if let Obj::Name(v) = self { Some(v) } else { None } }
    pub fn dict(&self) -> Option<&Rc<Dict>> { match self { Obj::Dict(d) | Obj::Stream(d, ..) => Some(d), _ => None } }
}

pub fn space(c: u8) -> bool { matches!(c, 32 | 10 | 13 | 9 | 12 | 0) }
fn delimiter(c: u8) -> bool { b"()<>[]{}/%".contains(&c) }
fn hex(c: u8) -> Option<u8> { (c as char).to_digit(16).map(|v| v as u8) }

/// Reads PDF syntax. Never fails: anything it can't make sense of is skipped.
pub struct Lexer<'a> { pub d: &'a [u8], pub p: usize }
impl<'a> Lexer<'a> {
    pub fn new(d: &'a [u8], p: usize) -> Lexer<'a> { Lexer { d, p } }
    pub fn word(&self, a: usize, b: usize) -> &'a [u8] { &self.d[a..b] }
    fn at(&self, i: usize) -> Option<u8> { self.d.get(i).copied() }
    fn regular(&self) -> Option<u8> { self.at(self.p).filter(|&c| !space(c) && !delimiter(c)) }
    pub fn skip(&mut self) {
        while let Some(c) = self.at(self.p) {
            if space(c) { self.p += 1 } else if c == b'%' { while self.at(self.p).is_some_and(|c| c != 10 && c != 13) { self.p += 1 } } else { return }
        }
    }
    pub fn next(&mut self, depth: usize) -> Option<Obj> {
        let end = self.d.len();
        loop {
            self.skip();
            let c = self.at(self.p)?;
            match c {
                b'/' => {
                    self.p += 1; let mut n = vec![];
                    while let Some(c) = self.regular() {
                        match (self.at(self.p + 1).and_then(hex), self.at(self.p + 2).and_then(hex)) { (Some(a), Some(b)) if c == b'#' => { n.push(a << 4 | b); self.p += 3 } _ => { n.push(c); self.p += 1 } }
                    }
                    return Some(Obj::Name(String::from_utf8_lossy(&n).into()));
                }
                b'(' => return Some(Obj::Str(self.literal().into())),
                b'<' if self.at(self.p + 1) == Some(b'<') => {
                    self.p += 2; if depth >= 60 { self.p = end; return None }
                    let mut o = Dict::new();
                    loop {
                        self.skip();
                        match self.at(self.p) { None => break, Some(b'>') => { self.p = end.min(self.p + 2); break } _ => {} }
                        let key = match self.next(depth + 1) { None | Some(Obj::Op(..)) => break, Some(Obj::Name(k)) => k, _ => continue };
                        self.skip(); if self.at(self.p) == Some(b'>') { continue }
                        match self.value(depth + 1) { None | Some(Obj::Op(..)) => break, Some(v) => { o.insert(key, v); } }
                    }
                    return Some(Obj::Dict(o.into()));
                }
                b'<' => {
                    self.p += 1; let (mut h, mut half) = (vec![], None);
                    while let Some(c) = self.at(self.p).filter(|&c| c != b'>') {
                        if let Some(v) = hex(c) { half = match half { None => Some(v), Some(a) => { h.push(a << 4 | v); None } } }
                        self.p += 1;
                    }
                    self.p += 1; if let Some(a) = half { h.push(a << 4) }
                    return Some(Obj::Str(h.into()));
                }
                b'[' => {
                    self.p += 1; if depth >= 60 { self.p = end; return None }
                    let mut a = vec![];
                    loop {
                        self.skip();
                        match self.at(self.p) { None => break, Some(b']') => { self.p += 1; break } _ => {} }
                        match self.value(depth + 1) { None => break, Some(Obj::Op(x, y)) if [&b"endobj"[..], b"stream"].contains(&self.word(x, y)) => break, Some(v) => a.push(v) }
                    }
                    return Some(Obj::Arr(a.into()));
                }
                b')' | b'>' | b']' | b'{' | b'}' => self.p += 1,
                _ => {
                    let s = self.p; while self.regular().is_some() { self.p += 1 }
                    let w = self.word(s, self.p);
                    if c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.') { if let Some(v) = number(w) { return Some(Obj::Num(v)) } }
                    return Some(match w { b"true" | b"false" => Obj::Bool, b"null" => Obj::Null, _ => Obj::Op(s, self.p) });
                }
            }
        }
    }
    /// An object, joining «12 0 R» into a reference.
    pub fn value(&mut self, depth: usize) -> Option<Obj> {
        let a = self.next(depth)?;
        let n = match a { Obj::Num(n) if n >= 0. && n == n.round() && n < 1e8 => n, _ => return Some(a) };
        let keep = self.p; self.skip();
        if self.at(self.p).is_some_and(|c| c.is_ascii_digit()) && matches!(self.next(depth), Some(Obj::Num(g)) if g < 65536.) {
            self.skip();
            if self.at(self.p) == Some(b'R') && self.at(self.p + 1).map_or(true, |c| space(c) || delimiter(c)) { self.p += 1; return Some(Obj::Ref(n as i64)) }
        }
        self.p = keep; Some(a)
    }
    fn literal(&mut self) -> Vec<u8> {
        self.p += 1; let (mut o, mut level) = (vec![], 1);
        while let Some(c) = self.at(self.p) {
            self.p += 1;
            match c {
                b'(' => { level += 1; o.push(c) }
                b')' => { level -= 1; if level == 0 { return o } o.push(c) }
                b'\\' => {
                    let Some(e) = self.at(self.p) else { return o }; self.p += 1;
                    match e {
                        b'n' => o.push(10), b'r' => o.push(13), b't' => o.push(9), b'b' => o.push(8), b'f' => o.push(12),
                        13 => if self.at(self.p) == Some(10) { self.p += 1 },
                        10 => {}
                        b'0'..=b'7' => {
                            let mut v = u32::from(e - b'0');
                            for _ in 0..2 { match self.at(self.p) { Some(c @ b'0'..=b'7') => { v = v * 8 + u32::from(c - b'0'); self.p += 1 } _ => break } }
                            o.push(v as u8)
                        }
                        _ => o.push(e),
                    }
                }
                _ => o.push(c),
            }
        }
        o
    }
}
fn number(w: &[u8]) -> Option<f64> {
    let (mut neg, mut v, mut f, mut any) = (false, 0., 0., false);
    let sign = |neg, v: f64| Some(if neg { -v } else { v });
    for &c in w {
        match c {
            b'-' => { if any { return sign(neg, v) } neg = true }
            b'+' => {}
            b'.' => { if f > 0. { return sign(neg, v) } f = 1. }
            b'0'..=b'9' => { any = true; let x = f64::from(c - b'0'); if f > 0. { f /= 10.; v += x * f } else { v = v * 10. + x } }
            _ => return if any { sign(neg, v) } else { None },
        }
    }
    if any || f > 0. || neg { sign(neg, v) } else { None }
}

/// What a stream holds. One that breaks off or is damaged still gives everything before that place.
pub fn inflate_partly(s: &[u8], limit: usize) -> Vec<u8> {
    let (mut o, mut r) = (vec![0; limit.min(s.len().saturating_mul(4))], Box::<deflate::DecompressorOxide>::default());
    let (mut read, mut wrote) = (0, 0);
    loop {
        let (status, i, n) = deflate::decompress(&mut r, &s[read..], &mut o, wrote, deflate::inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF);
        read += i; wrote += n;
        if status != TINFLStatus::HasMoreOutput || o.len() >= limit { break }
        o.resize(limit.min(o.len() * 2 + 64), 0);
    }
    o.truncate(wrote); o.shrink_to_fit(); o
}

pub struct Page { pub resources: Rc<Dict>, pub bounds: [f64; 4], pub rotate: i64, pub content: Vec<u8> }
/// What a page takes from the groups it is in: Resources, MediaBox and Rotate.
type Shared = [Option<Obj>; 3];

pub struct PDFFile<'a> {
    d: &'a [u8], objects: HashMap<i64, Obj>, root: Obj, pub encrypted: bool,
    budget: Cell<usize>, dangling: Cell<bool>, missing: Cell<i64>,
}
impl<'a> PDFFile<'a> {
    pub fn new(d: &'a [u8]) -> Result<PDFFile<'a>, ImportError> {
        if d.len() <= 20 || find(d, b"%PDF-", 0, 2048).is_none() { return Err(ImportError::Unreadable) }
        let mut f = PDFFile { d, objects: HashMap::new(), root: Obj::Null, encrypted: false, budget: Cell::new(300_000_000), dangling: Cell::new(false), missing: Cell::new(0) };
        f.scan(); Ok(f)
    }

    /// Reads every object in file order, so damaged or missing indexes don't matter and later versions of an object win.
    fn scan(&mut self) {
        let d = self.d; let mut p = 0;
        while let Some(o) = find(d, b"obj", p, d.len()) {
            p = o + 3;
            // «12 0 obj», read backwards from the keyword.
            let mut i = o;
            let mut back = |f: fn(u8) -> bool| { let e = i; while i > 0 && f(d[i - 1]) { i -= 1 } &d[i..e] };
            let digit = |c: u8| c.is_ascii_digit();
            let (_, g, s, n) = (back(space), back(digit), back(space), back(digit));
            if g.is_empty() || s.is_empty() || n.is_empty() || n.len() > 8 { continue }
            let num = n.iter().fold(0, |a, c| a * 10 + i64::from(c - b'0'));
            let mut lx = Lexer::new(d, o + 3);
            let Some(v) = lx.value(0) else { continue };
            p = p.max(lx.p);
            let Obj::Dict(dict) = &v else { self.objects.insert(num, v); continue };
            lx.skip();
            if !d[lx.p.min(d.len())..].starts_with(b"stream") { self.objects.insert(num, v); continue }
            let mut a = lx.p + 6;
            if d.get(a) == Some(&13) { a += 1 }
            if d.get(a) == Some(&10) { a += 1 }
            let known = dict.get("Length").and_then(Obj::int).and_then(|l| a.checked_add(usize::try_from(l).ok()?)).filter(|&b| b <= d.len());
            let known = known.and_then(|b| Some((b, find(d, b"endstream", b, b.saturating_add(32))? + 9)));
            let (b, next) = known.unwrap_or_else(|| { let b = find(d, b"endstream", a, d.len()).unwrap_or(d.len()); (b, d.len().min(b + 9)) });
            p = next;
            let (st, dict) = (Obj::Stream(dict.clone(), a, b), dict.clone());
            self.objects.insert(num, st.clone());
            match dict.get("Type").and_then(Obj::name) { Some("XRef") => self.merge(&dict), Some("ObjStm") => self.unpack(&dict, &st), _ => {} }
        }
        p = 0;
        while let Some(t) = find(d, b"trailer", p, d.len()) { p = t + 7; if let Some(Obj::Dict(x)) = Lexer::new(d, p).value(0) { self.merge(&x) } }
    }
    /// Objects packed together inside a stream.
    fn unpack(&mut self, dict: &Dict, st: &Obj) {
        let int = |k| dict.get(k).and_then(Obj::int);
        let (Some(n), Some(first)) = (int("N"), int("First")) else { return };
        let Some(body) = self.data(st).map(Cow::into_owned) else { return };
        let mut h = Lexer::new(&body[..body.len().min(usize::try_from(first).unwrap_or(0))], 0);
        // Real objects don't overlap, so reading far more than there is means the offsets are nonsense.
        let mut left = body.len().saturating_mul(8).saturating_add(1_000_000);
        for _ in 0..n.clamp(0, 100_000) {
            let (Some(k), Some(off)) = (h.next(0).and_then(|x| x.int()), h.next(0).and_then(|x| x.int())) else { break };
            let Some(at) = usize::try_from(first + off).ok().filter(|&x| off >= 0 && x < body.len()) else { break };
            let mut x = Lexer::new(&body, at);
            if let Some(v) = x.value(0) { self.objects.insert(k, v); }
            if x.p - at > left { break } left -= x.p - at;
        }
    }
    fn merge(&mut self, t: &Dict) { if let Some(r) = t.get("Root") { self.root = r.clone() } self.encrypted |= t.contains_key("Encrypt") }

    pub fn get<'b>(&'b self, o: Option<&'b Obj>) -> &'b Obj {
        let (mut o, mut n) = (o.unwrap_or(&Obj::Null), 0);
        while let Obj::Ref(i) = o {
            let next = self.objects.get(i); n += 1;
            if next.is_none() && *i > 0 { self.dangling.set(true) }
            o = next.filter(|_| n <= 20).unwrap_or(&Obj::Null);
        }
        o
    }
    pub fn dict(&self, o: Option<&Obj>) -> Rc<Dict> { self.get(o).dict().cloned().unwrap_or_default() }
    pub fn arr<'b>(&'b self, o: Option<&'b Obj>) -> &'b [Obj] { if let Obj::Arr(a) = self.get(o) { a } else { &[] } }
    pub fn nums(&self, o: Option<&Obj>) -> Vec<f64> { self.arr(o).iter().map(|x| self.get(Some(x)).num().unwrap_or(0.)).collect() }

    pub fn data(&self, o: &Obj) -> Option<Cow<'a, [u8]>> {
        let Obj::Stream(dict, a, z) = self.get(Some(o)) else { return None };
        let either = |x, y| self.get(dict.get(x).or(dict.get(y)));
        let (mut b, f, parms) = (Cow::Borrowed(self.d.get(*a..*z)?), either("Filter", "F"), either("DecodeParms", "DP"));
        let names: Vec<&Obj> = match f { Obj::Name(_) => vec![f], _ => self.arr(Some(f)).iter().map(|x| self.get(Some(x))).filter(|x| x.name().is_some()).collect() };
        for (i, n) in names.iter().enumerate() {
            let q = self.dict(match parms { Obj::Arr(a) => a.get(i), _ => Some(parms) });
            b = match n.name()? {
                "FlateDecode" | "Fl" => {
                    if b.len() <= 2 { return Some(Cow::Borrowed(&[])) }
                    // A cut-off stream still gives what it holds.
                    let zlib = b[0] & 15 == 8 && (u32::from(b[0]) << 8 | u32::from(b[1])) % 31 == 0;
                    self.unpredict(self.spend(inflate_partly(if zlib { &b[2..] } else { &b }, self.budget.get().min(120_000_000)))?, &q)?.into()
                }
                "LZWDecode" | "LZW" => self.unpredict(self.spend(lzw(&b, self.get(q.get("EarlyChange")).int().unwrap_or(1)))?, &q)?.into(),
                "ASCIIHexDecode" | "AHx" => {
                    let x = [b"<", &b[..], b">"].concat();
                    match Lexer::new(&x, 0).next(0) { Some(Obj::Str(s)) => self.spend(s.to_vec())?.into(), _ => b }
                }
                "ASCII85Decode" | "A85" => self.spend(a85(&b))?.into(),
                "Crypt" => b,
                _ => return None,
            }
        }
        Some(b)
    }
    /// A small file can unpack to any size, again and again, so there is an end to what one file may take.
    fn spend(&self, o: Vec<u8>) -> Option<Vec<u8>> { let left = self.budget.get().saturating_sub(o.len()); self.budget.set(left); Some(o).filter(|_| left > 0) }
    fn unpredict(&self, b: Vec<u8>, q: &Dict) -> Option<Vec<u8>> {
        let int = |k, or| self.get(q.get(k)).int().unwrap_or(or);
        if int("Predictor", 1) < 10 { return Some(b) }
        let bpp = (int("Colors", 1).checked_mul(int("BitsPerComponent", 8))? / 8).max(1);
        if bpp >= 64 { return Some(b) }
        let bpp = bpp as usize; let row = int("Columns", 1).clamp(1, 100_000) as usize * bpp;
        let (mut out, mut prev, mut cur) = (Vec::with_capacity(b.len()), vec![0u8; row], vec![0u8; row]);
        for line in b.chunks(row + 1) {
            let (t, line) = (line[0], &line[1..]);
            cur[..line.len()].copy_from_slice(line); cur[line.len()..].fill(0);
            for k in 0..row {
                let (l, u, c) = if k >= bpp { (cur[k - bpp], prev[k], prev[k - bpp]) } else { (0, prev[k], 0) };
                let add = match t {
                    1 => l, 2 => u, 3 => ((u16::from(l) + u16::from(u)) / 2) as u8,
                    4 => {
                        let (x, y, z) = (i16::from(l), i16::from(u), i16::from(c)); let e = x + y - z;
                        let (a, bb, cc) = ((e - x).abs(), (e - y).abs(), (e - z).abs());
                        if a <= bb && a <= cc { l } else if bb <= cc { u } else { c }
                    }
                    _ => 0,
                };
                cur[k] = cur[k].wrapping_add(add);
            }
            out.extend_from_slice(&cur); std::mem::swap(&mut prev, &mut cur);
        }
        Some(out)
    }

    /// Cut short: the end is gone and something the pages use went with it.
    pub fn incomplete(&self) -> bool { self.missing.get() > 0 || self.dangling.get() && find(self.d, b"startxref", self.d.len().saturating_sub(2048), self.d.len()).is_none() }
    pub fn pages(&self) -> Vec<Page> {
        let (mut out, mut seen) = (vec![], HashSet::new());
        let top = self.dict(Some(&self.root)); let root = top.get("Pages");
        self.walk(root, &Shared::default(), 0, &mut out, &mut seen);
        // Pages the file promises but no longer holds, as when a download was cut short.
        let count = self.get(self.dict(root).get("Count")).int().unwrap_or(0);
        self.missing.set(self.missing.get() + (count - out.len() as i64).max(0));
        if out.is_empty() {
            let mut all: Vec<i64> = self.objects.keys().copied().collect(); all.sort_unstable();
            for k in all {
                let page = self.get(self.objects.get(&k)).dict().and_then(|x| x.get("Type")).is_some_and(|t| self.get(Some(t)).name() == Some("Page"));
                if page { self.walk(Some(&Obj::Ref(k)), &Shared::default(), 0, &mut out, &mut seen) }
            }
        }
        out
    }
    fn walk(&self, o: Option<&Obj>, up: &Shared, depth: usize, out: &mut Vec<Page>, seen: &mut HashSet<i64>) {
        if let Some(Obj::Ref(i)) = o { if !seen.insert(*i) { return } }
        if depth >= 60 || out.len() >= 3000 { return }
        let n = self.dict(o);
        let mut own = ["Resources", "MediaBox", "Rotate"].map(|k| n.get(k).cloned());
        for (a, b) in own.iter_mut().zip(up) { if a.is_none() { *a = b.clone() } }
        if n.contains_key("Kids") { for k in self.arr(n.get("Kids")) { self.walk(Some(k), &own, depth + 1, out, seen) } return }
        if !n.contains_key("Contents") && self.get(n.get("Type")).name() != Some("Page") { return }
        let b = self.nums(own[1].as_ref());
        let b = match b[..] { [a, b, c, d] if !((c - a).abs() < 10. || (d - b).abs() < 10.) => [a, b, c, d], _ => [0., 0., 612., 792.] };
        let c = self.get(n.get("Contents"));
        if n.contains_key("Contents") && matches!(c, Obj::Null) { self.missing.set(self.missing.get() + 1) }
        let body = |x| self.data(x).unwrap_or_default();
        let content = if let Obj::Arr(a) = c { a.iter().map(body).collect::<Vec<_>>().join(&10) } else { body(c).into_owned() };
        let rotate = self.get(own[2].as_ref()).int().unwrap_or(0).rem_euclid(360);
        out.push(Page { resources: self.dict(own[0].as_ref()), bounds: [b[0].min(b[2]), b[1].min(b[3]), b[0].max(b[2]), b[1].max(b[3])], rotate, content });
    }
}

/// The first place of a word that begins and ends between two others.
fn find(d: &[u8], w: &[u8], from: usize, to: usize) -> Option<usize> {
    let d = d.get(from..to.min(d.len()))?;
    let mut i = 0;
    loop {
        i += d[i..].iter().position(|&c| c == w[0])?;
        if d[i..].starts_with(w) { return Some(from + i) }
        i += 1;
    }
}
fn a85(b: &[u8]) -> Vec<u8> {
    let (mut o, mut t, mut n) = (vec![], 0u32, 0);
    for &c in b {
        match c {
            b'~' => break,
            b'z' if n == 0 => o.extend([0; 4]),
            b'!'..=b'u' => { t = t.wrapping_mul(85).wrapping_add(u32::from(c - 33)); n += 1; if n == 5 { o.extend(t.to_be_bytes()); t = 0; n = 0 } }
            _ => {}
        }
    }
    if n > 1 { for _ in n..5 { t = t.wrapping_mul(85).wrapping_add(84) } o.extend(&t.to_be_bytes()[..n - 1]) }
    o
}
fn lzw(b: &[u8], early: i64) -> Vec<u8> {
    // Every entry after the letters repeats a stretch of what is already written, so its place is enough.
    let (mut out, mut table, mut w, mut buf, mut n) = (Vec::<u8>::new(), Vec::<(usize, usize)>::new(), 9, 0u32, 0);
    let mut prev: Option<(usize, usize)> = None;
    for &x in b {
        buf = (buf << 8 | u32::from(x)) & 0xFF_FFFF; n += 8;
        if n < w { continue }
        let c = (buf >> (n - w) & ((1 << w) - 1)) as usize; n -= w;
        if c == 256 { table.clear(); w = 9; prev = None; continue }
        if c == 257 { break }
        let at = out.len();
        if c < 256 { out.push(c as u8) } else {
            // The entry, or the last piece and its first letter again.
            let Some((a, len)) = table.get(c - 258).copied().or(prev.map(|(a, len)| (a, len + 1))) else { break };
            for k in a..a + len { out.push(out[k]) }
        }
        if let Some((a, len)) = prev { if table.len() + 258 < 4096 { table.push((a, len + 1)) } }
        prev = Some((at, out.len() - at));
        w = match table.len() as i64 + 258 + early { 2048.. => 12, 1024.. => 11, 512.. => 10, _ => 9 };
        if out.len() > 60_000_000 { break }
    }
    out
}
