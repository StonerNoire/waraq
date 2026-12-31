//! The small part of ZIP that .docx needs.
use miniz_oxide::inflate::{core::{decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF, DecompressorOxide}, TINFLStatus};
use std::{borrow::Cow, collections::BTreeMap};

/// A crafted file may unpack to no more than this, all parts together.
const LIMIT: usize = 200_000_000;

fn u16(d: &[u8], i: usize) -> Option<usize> { d.get(i..i.checked_add(2)?).map(|b| b[0] as usize | (b[1] as usize) << 8) }
/// Nothing here is near 1 GB, and larger numbers would overflow where usize has 32 bits.
fn u32(d: &[u8], i: usize) -> Option<usize> { let hi = u16(d, i.checked_add(2)?).filter(|h| *h < 0x4000)?; Some(u16(d, i)? | hi << 16) }

/// The parts by name. Pictures and other stored parts are borrowed, not copied.
pub fn read(d: &[u8]) -> Option<BTreeMap<String, Cow<'_, [u8]>>> {
    let mut e = d.len().checked_sub(22)?;
    while d[e..e + 4] != *b"PK\x05\x06" { if e == 0 || e + 66000 <= d.len() { return None } e -= 1 }
    let (mut p, mut left, mut out) = (u32(d, e + 16)?, LIMIT, BTreeMap::new());
    for _ in 0..u16(d, e + 10)? {
        if u32(d, p)? != 0x02014b50 { return None }
        let (method, packed, size, off) = (u16(d, p + 10)?, u32(d, p + 20)?, u32(d, p + 24)?, u32(d, p + 42)?);
        let names = p + 46 + u16(d, p + 28)?;
        let name = String::from_utf8_lossy(d.get(p + 46..names)?).into_owned();
        let start = off + 30 + u16(d, off + 26)? + u16(d, off + 28)?;
        let body = d.get(start..start + packed)?;
        // Refuse absurd sizes rather than exhausting memory on a crafted file.
        if size >= LIMIT { return None }
        match method {
            0 => { out.insert(name, Cow::Borrowed(body)); }
            8 if name.ends_with(".xml") || name.ends_with(".rels") => {
                let (b, whole) = inflate(body, size.min(left));
                if !whole { return None }
                left -= b.len(); out.insert(name, Cow::Owned(b));
            }
            _ => {}
        }
        p = names + u16(d, p + 30)? + u16(d, p + 32)?;
    }
    Some(out)
}

/// Parts are stored as they are, which every program reads.
pub fn write(files: &[(&str, String)]) -> Vec<u8> {
    fn p16(d: &mut Vec<u8>, v: usize) { d.extend((v as u16).to_le_bytes()) }
    fn p32(d: &mut Vec<u8>, v: usize) { d.extend((v as u32).to_le_bytes()) }
    let (mut out, mut dir) = (Vec::with_capacity(files.iter().map(|f| f.1.len() + 200).sum()), vec![]);
    for (name, body) in files {
        let (off, crc) = (out.len(), crc32(body.as_bytes()) as usize);
        let common = |d: &mut Vec<u8>| {
            for v in [20, 0x0800, 0, 0, 0x5A21] { p16(d, v) }
            for v in [crc, body.len(), body.len()] { p32(d, v) }
            p16(d, name.len()); p16(d, 0);
        };
        p32(&mut out, 0x04034b50); common(&mut out); out.extend(name.as_bytes()); out.extend(body.as_bytes());
        p32(&mut dir, 0x02014b50); p16(&mut dir, 20); common(&mut dir);
        for _ in 0..3 { p16(&mut dir, 0) }
        p32(&mut dir, 0); p32(&mut dir, off); dir.extend(name.as_bytes());
    }
    let start = out.len();
    out.extend(&dir);
    p32(&mut out, 0x06054b50); p16(&mut out, 0); p16(&mut out, 0); p16(&mut out, files.len()); p16(&mut out, files.len());
    p32(&mut out, dir.len()); p32(&mut out, start); p16(&mut out, 0);
    out
}

pub fn crc32(d: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let (mut t, mut i) = ([0; 256], 0);
        while i < 256 { let (mut c, mut k) = (i as u32, 0); while k < 8 { c = if c & 1 == 1 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; k += 1 } t[i] = c; i += 1 }
        t
    };
    !d.iter().fold(!0, |c, b| TABLE[((c ^ *b as u32) & 255) as usize] ^ (c >> 8))
}

/// Whatever could be read before the data ran out or went wrong.
pub fn inflate_partly(s: &[u8], limit: usize) -> Vec<u8> { inflate(s, limit).0 }
/// The unpacked bytes, never more than `limit`, and whether that is all of them.
fn inflate(s: &[u8], limit: usize) -> (Vec<u8>, bool) {
    let most = limit.saturating_add(1);
    let mut out = vec![0; s.len().saturating_mul(2).max(256).min(most)];
    let (mut state, mut input, mut at) = (Box::<DecompressorOxide>::default(), s, 0);
    let whole = loop {
        let (status, used, made) = decompress(&mut state, input, &mut out, at, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF);
        at += made;
        if status != TINFLStatus::HasMoreOutput || out.len() >= most { break status == TINFLStatus::Done }
        input = &input[used.min(input.len())..];
        let n = out.len().saturating_mul(2).min(most); out.resize(n, 0);
    };
    out.truncate(at.min(limit));
    (out, whole && at <= limit)
}
