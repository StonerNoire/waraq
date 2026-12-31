//! Opens any file Waraq can bring in. The contents decide, so a wrongly named file still opens or says what is wrong with it.
use crate::{ImportError, Script};
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};
pub mod fdx;
pub mod fountain;
pub mod word;
pub mod word_export;
pub mod pdf;
pub mod xml;
pub mod zip;

/// What the open window offers, besides Waraq's own files.
pub const EXTENSIONS: [&str; 6] = ["docx", "pdf", "fdx", "fountain", "hekaya", "txt"];

pub fn read(d: &[u8], ext: &str) -> Result<Script, ImportError> {
    let (ext, head) = (ext.to_lowercase(), &d[..d.len().min(1024)]);
    if d.is_empty() { return Err(ImportError::Empty) }
    if head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) { return Err(if locked(d) { ImportError::Locked } else { ImportError::OldWord }) }
    let script = if ext == "pdf" || head.windows(5).any(|w| w == b"%PDF-") { pdf::read(d)? }
    else if ext == "docx" || head.starts_with(b"PK\x03\x04") { word::read(d)? }
    else if ext == "fdx" { fdx::read(d)? }
    else if head.starts_with(b"{\\rtf") || ext == "doc" || ext == "rtf" { return Err(ImportError::OldWord) }
    else {
        let t = text(d);
        if t.chars().take(4000).any(|c| c == '\0') { return Err(ImportError::Unreadable) }
        if ext == "fountain" || ext == "hekaya" { fountain::parse(&t) } else { word::read_plain_text(&t) }
    };
    if script.blocks.iter().all(|b| b.text.is_empty()) { return Err(ImportError::Empty) }
    Ok(script.tidied())
}

/// Word keeps a document with a password in the old kind of container, under this name.
fn locked(d: &[u8]) -> bool { let n: Vec<u8> = b"EncryptedPackage".iter().flat_map(|b| [*b, 0]).collect(); d.windows(n.len()).any(|w| w == n) }

/// Text in the encodings Arabic files come in: UTF-8, UTF-16, and Windows Arabic from older programs.
pub fn text(d: &[u8]) -> String {
    if let Some(s) = std::str::from_utf8(d).ok().filter(|s| !s.contains('\0')) { return s.strip_prefix('\u{FEFF}').unwrap_or(s).into() }
    if d.starts_with(&[0xFF, 0xFE]) || d.starts_with(&[0xFE, 0xFF]) { return units(&d[2..], d[0] == 0xFE) }
    // Without a mark: Arabic letters are 06xx, and spaces and Latin 00xx.
    let sample = &d[..d.len().min(4000)]; let half = (sample.len() / 2).max(1);
    for big in [false, true] {
        if sample.iter().enumerate().filter(|(i, b)| (i % 2 == 0) == big && matches!(b, 0 | 6)).count() * 10 > half * 8 { return units(d, big) }
    }
    // A few broken bytes in a UTF-8 file, as against a file that never was one.
    let loose = String::from_utf8_lossy(d);
    if loose.chars().filter(|c| *c == '\u{FFFD}').count() * 20 < loose.chars().count() { return loose.into() }
    d.iter().map(|&b| if b < 128 { b as char } else { WINDOWS_ARABIC[b as usize - 128] }).collect()
}
fn units(b: &[u8], big: bool) -> String {
    let u = b.chunks_exact(2).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) });
    char::decode_utf16(u).map(|c| c.unwrap_or('\u{FFFD}')).collect()
}
const WINDOWS_ARABIC: [char; 128] = [
    '\u{20AC}', '\u{67E}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2C6}', '\u{2030}', '\u{679}', '\u{2039}', '\u{152}', '\u{686}', '\u{698}', '\u{688}',
    '\u{6AF}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{6A9}', '\u{2122}', '\u{691}', '\u{203A}', '\u{153}', '\u{200C}', '\u{200D}', '\u{6BA}',
    '\u{A0}', '\u{60C}', '\u{A2}', '\u{A3}', '\u{A4}', '\u{A5}', '\u{A6}', '\u{A7}', '\u{A8}', '\u{A9}', '\u{6BE}', '\u{AB}', '\u{AC}', '\u{AD}', '\u{AE}', '\u{AF}',
    '\u{B0}', '\u{B1}', '\u{B2}', '\u{B3}', '\u{B4}', '\u{B5}', '\u{B6}', '\u{B7}', '\u{B8}', '\u{B9}', '\u{61B}', '\u{BB}', '\u{BC}', '\u{BD}', '\u{BE}', '\u{61F}',
    '\u{6C1}', '\u{621}', '\u{622}', '\u{623}', '\u{624}', '\u{625}', '\u{626}', '\u{627}', '\u{628}', '\u{629}', '\u{62A}', '\u{62B}', '\u{62C}', '\u{62D}', '\u{62E}', '\u{62F}',
    '\u{630}', '\u{631}', '\u{632}', '\u{633}', '\u{634}', '\u{635}', '\u{636}', '\u{D7}', '\u{637}', '\u{638}', '\u{639}', '\u{63A}', '\u{640}', '\u{641}', '\u{642}', '\u{643}',
    '\u{E0}', '\u{644}', '\u{E2}', '\u{645}', '\u{646}', '\u{647}', '\u{648}', '\u{E7}', '\u{E8}', '\u{E9}', '\u{EA}', '\u{EB}', '\u{649}', '\u{64A}', '\u{EE}', '\u{EF}',
    '\u{64B}', '\u{64C}', '\u{64D}', '\u{64E}', '\u{F4}', '\u{64F}', '\u{650}', '\u{F7}', '\u{651}', '\u{F9}', '\u{652}', '\u{FB}', '\u{FC}', '\u{200E}', '\u{200F}', '\u{6D2}',
];

// Swift compares text letter by letter, so a bracket that carries a mark of its own is not a bracket. These do the same.
pub(crate) fn starts(s: &str, p: &str) -> bool { s.starts_with(p) && whole(s, p.len()) }
pub(crate) fn ends(s: &str, p: &str) -> bool { s.ends_with(p) && whole(s, s.len() - p.len()) }
fn whole(s: &str, at: usize) -> bool { GraphemeCursor::new(at, s.len(), true).is_boundary(s, 0).unwrap_or(true) }
/// Cuts spaces and line ends, and the space of no width that pasted text can end with.
pub(crate) fn trim_all(s: &str) -> &str { s.trim_matches(|c: char| c.is_whitespace() || c == '\u{200B}') }
/// The last letter with its marks; empty when there is none.
pub(crate) fn last(s: &str) -> &str { s.graphemes(true).next_back().unwrap_or("") }
