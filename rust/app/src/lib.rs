pub mod gfx; pub mod letters; pub mod icons; pub mod doc; pub mod pages; pub mod ui; pub mod files; pub mod app; pub mod paper; pub mod views; pub mod pdf; pub mod print;

/// A plain PNG, for screenshots in tests.
pub fn png(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let crc = |d: &[u8]| { let mut c = !0u32; for b in d { c ^= *b as u32; for _ in 0..8 { c = if c & 1 == 1 { c >> 1 ^ 0xEDB88320 } else { c >> 1 } } } !c };
    let mut raw = Vec::with_capacity((w * 4 + 1) * h); for row in rgba.chunks(w * 4) { raw.push(0); raw.extend_from_slice(row) }
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec(); let mut put = |k: &[u8], d: &[u8]| { o.extend((d.len() as u32).to_be_bytes()); let b = [k, d].concat(); o.extend(&b); o.extend(crc(&b).to_be_bytes()) };
    put(b"IHDR", &[&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes()[..], &[8, 6, 0, 0, 0]].concat()); put(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6)); put(b"IEND", &[]); o
}
