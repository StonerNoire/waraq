//! A small D-Bus client: enough to ask the desktop for its file windows, its dark mode and its file manager.
//! Works the same in and out of Flatpak and adds no libraries.
use std::{io::{Error, ErrorKind, Read, Result, Write}, os::unix::{ffi::OsStrExt, fs::MetadataExt, net::UnixStream}, path::{Path, PathBuf}, time::Duration};

/// Bytes on their way out, in the sender's own (little-endian) order.
#[derive(Default)] pub struct Out(Vec<u8>);
impl Out {
    fn pad(&mut self, n: usize) { while self.0.len() % n != 0 { self.0.push(0) } }
    pub fn u32(&mut self, v: u32) -> &mut Self { self.pad(4); self.0.extend(v.to_le_bytes()); self }
    pub fn str(&mut self, s: &str) -> &mut Self { let s = s.replace('\0', ""); self.u32(s.len() as u32); self.0.extend(s.as_bytes()); self.0.push(0); self }
    fn sig(&mut self, s: &str) -> &mut Self { self.0.push(s.len() as u8); self.0.extend(s.as_bytes()); self.0.push(0); self }
    /// An array: its length, then whatever `f` writes. `n` is what its items line up on.
    pub fn array(&mut self, n: usize, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.u32(0); let at = self.0.len() - 4; self.pad(n); let from = self.0.len(); f(self); let l = (self.0.len() - from) as u32; self.0[at..at + 4].copy_from_slice(&l.to_le_bytes()); self
    }
    /// One entry of an `a{sv}`.
    pub fn entry(&mut self, key: &str, sig: &str, f: impl FnOnce(&mut Self)) { self.pad(8); self.str(key); self.sig(sig); f(self) }
}
/// Bytes that came in. Every read is checked, so a broken message gives an error and never a crash.
pub struct In<'a> { b: &'a [u8], at: usize }
fn bad() -> Error { Error::new(ErrorKind::InvalidData, "D-Bus") }
impl<'a> In<'a> {
    fn pad(&mut self, n: usize) { self.at = self.at.div_ceil(n) * n }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> { let e = self.at.checked_add(n).ok_or_else(bad)?; let r = self.b.get(self.at..e).ok_or_else(bad)?; self.at = e; Ok(r) }
    fn u8(&mut self) -> Result<u8> { Ok(self.take(1)?[0]) }
    pub fn u32(&mut self) -> Result<u32> { self.pad(4); Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
    pub fn str(&mut self) -> Result<String> { let n = self.u32()? as usize; let s = String::from_utf8_lossy(self.take(n)?).into_owned(); self.take(1)?; Ok(s) }
    fn sig(&mut self) -> Result<String> { let n = self.u8()? as usize; let s = String::from_utf8_lossy(self.take(n)?).into_owned(); self.take(1)?; Ok(s) }
    fn array(&mut self, align: usize) -> Result<usize> { let n = self.u32()? as usize; self.pad(align); let e = self.at.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(bad)?; Ok(e) }
    /// Steps over one value of the type at the start of `s` and returns the rest of `s`.
    fn skip<'s>(&mut self, s: &'s str, deep: u8) -> Result<&'s str> {
        if deep > 32 { return Err(bad()) } let c = s.chars().next().ok_or_else(bad)?; let rest = &s[c.len_utf8()..];
        match c {
            'y' => { self.take(1)?; } 'n' | 'q' => { self.pad(2); self.take(2)?; } 'b' | 'i' | 'u' | 'h' => { self.u32()?; } 'x' | 't' | 'd' => { self.pad(8); self.take(8)?; }
            's' | 'o' => { self.str()?; } 'g' => { self.sig()?; } 'v' => { let t = self.sig()?; self.skip(&t, deep + 1)?; }
            'a' => { let e = self.array(match rest.as_bytes().first() { Some(b'(' | b'{' | b'x' | b't' | b'd') => 8, Some(b'n' | b'q') => 2, Some(b'y' | b'g' | b'v') => 1, _ => 4 })?; self.at = e; return after(rest) }
            '(' | '{' => { self.pad(8); let mut r = rest; while !r.starts_with([')', '}']) { r = self.skip(r, deep + 1)? } return Ok(&r[1..]) }
            _ => return Err(bad()),
        }
        Ok(rest)
    }
    fn strings(&mut self) -> Result<Vec<String>> { let e = self.array(4)?; let mut v = vec![]; while self.at < e { v.push(self.str()?) } Ok(v) }
}
/// What follows the first whole type in a signature.
fn after(s: &str) -> Result<&str> {
    let mut depth = 0; for (i, c) in s.char_indices() { match c { '(' | '{' => depth += 1, ')' | '}' => { depth -= 1; if depth == 0 { return Ok(&s[i + 1..]) } if depth < 0 { return Err(bad()) } } 'a' => {} _ => if depth == 0 { return Ok(&s[i + c.len_utf8()..]) } } } Err(bad())
}

struct Message { kind: u8, path: String, member: String, reply: u32, body: Vec<u8> }
pub struct Bus { s: UnixStream, serial: u32 }
impl Bus {
    pub fn new() -> Result<Self> {
        let list = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| format!("unix:path={}/bus", std::env::var("XDG_RUNTIME_DIR").unwrap_or_default())); let mut s = Err(bad());
        for a in list.split(';') { if let Some(a) = a.strip_prefix("unix:") { for kv in a.split(',') { match kv.split_once('=') {
            Some(("path", p)) => s = UnixStream::connect(plain(p)),
            #[cfg(target_os = "linux")] Some(("abstract", n)) => { use std::os::linux::net::SocketAddrExt; s = std::os::unix::net::SocketAddr::from_abstract_name(plain(n).as_os_str().as_bytes()).and_then(|a| UnixStream::connect_addr(&a)) }
            _ => {}
        } if s.is_ok() { break } } } if s.is_ok() { break } }
        let mut s = s?; s.set_read_timeout(Some(Duration::from_secs(30)))?; s.set_write_timeout(Some(Duration::from_secs(5)))?;
        let id: String = std::fs::metadata("/proc/self")?.uid().to_string().bytes().map(|b| format!("{b:02x}")).collect(); s.write_all(format!("\0AUTH EXTERNAL {id}\r\n").as_bytes())?;
        let mut line = vec![]; let mut c = [0u8]; while !line.ends_with(b"\r\n") { s.read_exact(&mut c)?; line.push(c[0]); if line.len() > 512 { return Err(bad()) } } if !line.starts_with(b"OK ") { return Err(Error::new(ErrorKind::PermissionDenied, "D-Bus")) }
        s.write_all(b"BEGIN\r\n")?; let mut b = Bus { s, serial: 0 }; b.call(["org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello"], "", Out::default())?; Ok(b)
    }
    fn next(&mut self) -> Result<Message> {
        let mut h = [0u8; 16]; self.s.read_exact(&mut h)?; if h[0] != b'l' { return Err(bad()) } let n = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap()) as usize; let (body, fields) = (n(4), n(12)); if body > 1 << 26 || fields > 1 << 26 { return Err(bad()) }
        let mut b = h.to_vec(); b.resize(16 + fields.div_ceil(8) * 8 + body, 0); self.s.read_exact(&mut b[16..])?; let mut m = Message { kind: h[1], path: String::new(), member: String::new(), reply: 0, body: b[16 + fields.div_ceil(8) * 8..].to_vec() };
        let mut i = In { b: &b[..16 + fields], at: 16 }; while i.at < 16 + fields { i.pad(8); let c = i.u8()?; let s = i.sig()?; match c { 1 => m.path = i.str()?, 3 => m.member = i.str()?, 5 => m.reply = i.u32()?, _ => { i.skip(&s, 0)?; } } } Ok(m)
    }
    /// Sends a request (to, object, interface, method) and waits for its answer.
    fn call(&mut self, to: [&str; 4], sig: &str, body: Out) -> Result<Vec<u8>> {
        self.serial += 1; let mut o = Out(vec![b'l', 1, 0, 1]); o.u32(body.0.len() as u32).u32(self.serial);
        o.array(8, |o| { for (c, t, v) in [(1u8, "o", to[1]), (2, "s", to[2]), (3, "s", to[3]), (6, "s", to[0])] { o.pad(8); o.0.push(c); o.sig(t); o.str(v); } if !sig.is_empty() { o.pad(8); o.0.push(8); o.sig("g"); o.sig(sig); } });
        o.pad(8); o.0.extend(&body.0); self.s.write_all(&o.0)?;
        loop { let m = self.next()?; if m.reply == self.serial { return if m.kind == 2 { Ok(m.body) } else { Err(Error::new(ErrorKind::Unsupported, In { b: &m.body, at: 0 }.str().unwrap_or_default())) } } }
    }
}
/// Undoes the %-escapes in bus addresses and file links.
fn plain(s: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt; let b = s.as_bytes(); let mut o = vec![]; let mut i = 0;
    while i < b.len() { if let Some(v) = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3 } else { o.push(b[i]); i += 1 } } std::ffi::OsString::from_vec(o).into()
}
pub fn link(p: &Path) -> String { p.as_os_str().as_bytes().iter().fold("file://".into(), |mut s, b| { if b.is_ascii_alphanumeric() || b"/-_.~".contains(b) { s.push(*b as char) } else { s += &format!("%{b:02X}") } s }) }

const PORTAL: &str = "org.freedesktop.portal.Desktop"; const DESK: &str = "/org/freedesktop/portal/desktop";
/// The desktop's own file window. An error means there is no such service; `None` means the writer cancelled.
pub fn choose(parent: &str, title: &str, filter: (&str, &[&str]), save: Option<(&str, Option<&Path>)>) -> Result<Option<PathBuf>> {
    let mut b = Bus::new()?; let mut o = Out::default(); o.str(parent).str(title);
    // Files are matched whatever the case of their ending.
    let any = |e: &str| e.chars().fold("*.".to_string(), |s, c| if c.is_ascii_alphabetic() { format!("{s}[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase()) } else { format!("{s}{c}") });
    o.array(8, |o| {
        o.entry("modal", "b", |o| { o.u32(1); });
        o.entry("filters", "a(sa(us))", |o| { o.array(8, |o| { o.pad(8); o.str(filter.0); o.array(8, |o| for e in filter.1 { o.pad(8); o.u32(0).str(&any(e)); }); }); });
        if let Some((name, dir)) = save { o.entry("current_name", "s", |o| { o.str(name); }); if let Some(d) = dir { o.entry("current_folder", "ay", |o| { o.array(1, |o| { o.0.extend(d.as_os_str().as_bytes()); o.0.push(0) }); }) } }
    });
    let r = b.call([PORTAL, DESK, "org.freedesktop.portal.FileChooser", if save.is_some() { "SaveFile" } else { "OpenFile" }], "ssa{sv}", o)?; let at = In { b: &r, at: 0 }.str()?;
    b.s.set_read_timeout(None)?;
    loop {
        let m = b.next()?; if m.kind != 4 || m.member != "Response" || m.path != at { continue }
        let mut i = In { b: &m.body, at: 0 }; if i.u32()? != 0 { return Ok(None) } let e = i.array(8)?;
        while i.at < e { i.pad(8); let k = i.str()?; let s = i.sig()?; if k == "uris" && s == "as" { return Ok(i.strings()?.first().and_then(|u| u.strip_prefix("file://")).map(plain)) } i.skip(&s, 0)?; } return Ok(None)
    }
}
/// Whether the desktop is set to dark. `None` if it doesn't say.
pub fn dark() -> Option<bool> {
    let mut b = Bus::new().ok()?; b.s.set_read_timeout(Some(Duration::from_secs(2))).ok()?; let mut o = Out::default(); o.str("org.freedesktop.appearance").str("color-scheme");
    let r = b.call([PORTAL, DESK, "org.freedesktop.portal.Settings", "Read"], "ss", o).ok()?; let mut i = In { b: &r, at: 0 }; let mut s = i.sig().ok()?; while s == "v" { s = i.sig().ok()? } if s != "u" { return None } match i.u32().ok()? { 1 => Some(true), 2 => Some(false), _ => None }
}
/// Shows a file, picked out, in the file manager.
pub fn show(p: &Path) -> Result<()> { let mut o = Out::default(); o.array(4, |o| { o.str(&link(p)); }).str(""); Bus::new()?.call(["org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems"], "ass", o).map(|_| ()) }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn links() { let p = Path::new("/tmp/سيناريو 100%.waraq"); let l = link(p); assert!(l.is_ascii()); assert_eq!(plain(l.strip_prefix("file://").unwrap()), p); assert_eq!(plain("a%zz%4"), Path::new("a%zz%4")) }
    #[test] fn signatures() { assert_eq!(after("a{sv}u").unwrap(), "u"); assert_eq!(after("(sa(us))s").unwrap(), "s"); assert!(after("(").is_err()) }
    #[test] fn broken_messages() {
        let mut o = Out::default(); o.array(8, |o| { o.entry("choices", "a(ss)", |o| { o.array(8, |o| { o.pad(8); o.str("a").str("b"); }); }); o.entry("uris", "as", |o| { o.array(4, |o| { o.str("file:///x"); }); }) });
        let read = |b: &[u8]| -> Result<Vec<String>> { let mut i = In { b, at: 0 }; let e = i.array(8)?; while i.at < e { i.pad(8); let k = i.str()?; let s = i.sig()?; if k == "uris" { return i.strings() } i.skip(&s, 0)?; } Ok(vec![]) };
        assert_eq!(read(&o.0).unwrap(), ["file:///x"]); for n in 0..o.0.len() { let _ = read(&o.0[..n]); for v in [0, 1, 40, 97, 255] { let mut b = o.0.clone(); b[n] = v; let _ = read(&b); } }
    }
}
