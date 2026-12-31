use std::{io::Write, path::{Path, PathBuf}, ptr::{null, null_mut}};
use waraq_app::print::{Job, Print};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, Storage::{FileSystem::*, Xps::*}, System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT, Pipes::*, RemoteDesktop::ProcessIdToSessionId, Threading::GetCurrentProcessId}, UI::{Controls::Dialogs::*, WindowsAndMessaging::*}};
use winit::{platform::windows::IconExtWindows, raw_window_handle::{HasWindowHandle, RawWindowHandle}, window::{Icon, Window, WindowAttributes}};

pub type Owner = isize;
pub fn owner(w: &Window) -> Owner { match w.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(), _ => 0 } }
pub fn icon() -> Option<Icon> { Icon::from_resource(1, None).ok() }
pub fn attributes(a: WindowAttributes) -> WindowAttributes { a }
/// Without the «\\?\» that some calls put in front, so the same file always has the same name.
pub fn dark() -> Option<bool> { None }
pub fn plain_path(p: PathBuf) -> PathBuf { match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) { Some(s) if !s.starts_with("UNC\\") && s.len() < 250 => s.into(), Some(s) if s.starts_with("UNC\\") => format!(r"\\{}", &s[4..]).into(), _ => p } }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// The system's own file window: the Vista one on Windows 7, the current one on 10 and 11.
fn choose(owner: Owner, title: &str, filter: &str, name: &str, dir: Option<PathBuf>, ext: &str, save: bool) -> Option<PathBuf> {
    let mut file: Vec<u16> = wide(name); file.resize(32768, 0); let (title, filter, ext) = (wide(title), wide(filter), wide(ext)); let dir = dir.map(|d| wide(&d.to_string_lossy()));
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32; o.hwndOwner = owner; o.lpstrFilter = filter.as_ptr(); o.nFilterIndex = 1; o.lpstrFile = file.as_mut_ptr(); o.nMaxFile = file.len() as u32; o.lpstrTitle = title.as_ptr(); o.lpstrInitialDir = dir.as_ref().map_or(null(), |d| d.as_ptr()); o.lpstrDefExt = ext.as_ptr();
    o.Flags = OFN_EXPLORER | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    if unsafe { if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } } == 0 { return None }
    let n = file.iter().position(|c| *c == 0)?; use std::os::windows::ffi::OsStringExt; Some(std::ffi::OsString::from_wide(&file[..n]).into())
}
pub fn open(owner: Owner, title: &str, name: &str, ext: &[&str]) -> Result<Option<PathBuf>, String> { Ok({ let all = ext.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";"); choose(owner, title, &format!("{name}\0{all}\0"), "", None, "", false) }) }
pub fn save(owner: Owner, title: &str, name: &str, dir: Option<PathBuf>, ext: &str) -> Result<Option<PathBuf>, String> { Ok({ choose(owner, title, &format!("{}\0*.{ext}\0", if ext == "waraq" { "Waraq".into() } else { ext.to_uppercase() }), &format!("{name}.{ext}"), dir, ext, true) }) }
pub fn reveal(p: &Path) -> bool { use std::os::windows::process::CommandExt; std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().is_ok() }

/// Asks which printer and pages, then sends each sheet as dots, in strips.
pub fn print(owner: Owner, j: Job) -> Result<(), String> {
    let name = wide(&j.name); let mut p = Print::new(j); let n = p.sheets.len();
    unsafe {
        let mut d: PRINTDLGW = std::mem::zeroed(); d.lStructSize = std::mem::size_of::<PRINTDLGW>() as u32; d.hwndOwner = owner; d.Flags = PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE; d.nFromPage = 1; d.nToPage = n.min(65535) as u16; d.nMinPage = 1; d.nMaxPage = d.nToPage; d.nCopies = 1;
        if PrintDlgW(&mut d) == 0 { let e = CommDlgExtendedError(); return if e == 0 { Ok(()) } else { Err(format!("0x{e:04X}")) } }
        let dc = d.hDC; let (from, to) = if d.Flags & PD_PAGENUMS != 0 { (d.nFromPage.max(1) as usize, (d.nToPage as usize).min(n)) } else { (1, n) };
        let r = sheets(dc, &name, &mut p, from, to); DeleteDC(dc); for m in [d.hDevMode, d.hDevNames] { if !m.is_null() { GlobalFree(m); } } r
    }
}
unsafe fn sheets(dc: HDC, name: &[u16], p: &mut Print, from: usize, to: usize) -> Result<(), String> {
    let cap = |i| GetDeviceCaps(dc, i as i32); let (dx, dy) = (cap(LOGPIXELSX) as f32, cap(LOGPIXELSY) as f32); let (pw, ph) = (cap(PHYSICALWIDTH) as f32, cap(PHYSICALHEIGHT) as f32); let (ox, oy) = (cap(PHYSICALOFFSETX), cap(PHYSICALOFFSETY)); if dx <= 0. || dy <= 0. { return Err("printer".into()) }
    // Finer than 600 dots to the inch cannot be seen and only takes longer.
    let (w, h) = (p.size.width as f32, p.size.height as f32); let fit = if pw > 0. && ph > 0. { (pw / dx * 72. / w).min(ph / dy * 72. / h).min(1.) } else { 1. }; let k = dy.min(600.) / 72. * fit; let (sw, sh) = ((w * k).ceil() as usize, (h * k).ceil() as usize); let (gx, gy) = (dx / 72. * fit / k, dy / 72. * fit / k);
    let (left, top) = ((pw - w * dx / 72. * fit).max(0.) / 2. - ox as f32, (ph - h * dy / 72. * fit).max(0.) / 2. - oy as f32);
    let info = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: name.as_ptr(), lpszOutput: null(), lpszDatatype: null(), fwType: 0 }; if StartDocW(dc, &info) <= 0 { return if GetLastError() == ERROR_CANCELLED { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) } }
    const STRIP: usize = 256; let mut px = vec![0u32; sw * STRIP]; SetStretchBltMode(dc, HALFTONE);
    for s in from..=to {
        if StartPage(dc) <= 0 { AbortDoc(dc); return Err(std::io::Error::last_os_error().to_string()) }
        let mut y = 0; while y < sh {
            let n = STRIP.min(sh - y); p.strip(s - 1, &mut px, sw, n, y, k); let mut b: BITMAPINFO = std::mem::zeroed(); b.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: sw as i32, biHeight: -(n as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
            // Empty strips are skipped, which keeps the print job small.
            if px[..sw * n].iter().any(|p| *p != 0xFFFFFF) { let (a, z) = ((top + y as f32 * gy).round() as i32, (top + (y + n) as f32 * gy).round() as i32); StretchDIBits(dc, left.round() as i32, a, (sw as f32 * gx).round() as i32, z - a, 0, 0, sw as i32, n as i32, px.as_ptr().cast(), &b, DIB_RGB_COLORS, SRCCOPY); } y += n;
        }
        if EndPage(dc) <= 0 { AbortDoc(dc); return Err(std::io::Error::last_os_error().to_string()) }
    }
    EndDoc(dc); Ok(())
}

fn pipe() -> String { let mut s = 0; unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut s); } format!(r"\\.\pipe\waraq-{s}-{}", std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect::<String>()) }
pub fn hand_over(files: &[PathBuf]) -> bool {
    let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(pipe()) else { return false };
    // Lets the first copy bring its window to the front.
    unsafe { AllowSetForegroundWindow(ASFW_ANY); } f.write_all(files.iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n").as_bytes()).is_ok()
}
pub fn listen(f: impl Fn(Vec<PathBuf>) + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let name = wide(&pipe());
        loop {
            let h = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_INBOUND, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 4, 0, 65536, 0, null()); if h == INVALID_HANDLE_VALUE { return }
            if ConnectNamedPipe(h, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED {
                let (mut all, mut b, mut n) = (vec![], [0u8; 4096], 0u32); while ReadFile(h, b.as_mut_ptr(), b.len() as u32, &mut n, null_mut()) != 0 && n > 0 && all.len() < 1 << 20 { all.extend_from_slice(&b[..n as usize]) }
                f(String::from_utf8_lossy(&all).lines().map(PathBuf::from).collect());
            }
            DisconnectNamedPipe(h); CloseHandle(h);
        }
    });
}

/// The clipboard. Another program can be holding it for a moment, so opening it is tried a few times.
#[derive(Default)] pub struct Clipboard;
struct Held; impl Drop for Held { fn drop(&mut self) { unsafe { CloseClipboard(); } } }
fn hold(w: Owner) -> Option<Held> { for _ in 0..10 { if unsafe { OpenClipboard(w) } != 0 { return Some(Held) } std::thread::sleep(std::time::Duration::from_millis(8)) } None }
impl Clipboard {
    pub fn begin(&mut self, _: &Window) {}
    pub fn copy(&mut self, w: Owner, t: &str) {
        let d = wide(&t.replace('\n', "\r\n")); let Some(_h) = hold(w) else { return };
        unsafe { EmptyClipboard(); let m = GlobalAlloc(GMEM_MOVEABLE, d.len() * 2); if m.is_null() { return } let p = GlobalLock(m) as *mut u16; if p.is_null() { GlobalFree(m as _); return } std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len()); GlobalUnlock(m); if SetClipboardData(CF_UNICODETEXT as u32, m as _) == 0 { GlobalFree(m as _); } }
    }
    pub fn paste(&mut self, w: Owner) -> Option<String> {
        let _h = hold(w)?; unsafe { let m = GetClipboardData(CF_UNICODETEXT as u32); if m == 0 { return None } let p = GlobalLock(m as _) as *const u16; if p.is_null() { return None } let d = std::slice::from_raw_parts(p, GlobalSize(m as _) / 2); let n = d.iter().position(|c| *c == 0).unwrap_or(d.len()); let t = String::from_utf16_lossy(&d[..n]); GlobalUnlock(m as _); Some(t) }
    }
}
