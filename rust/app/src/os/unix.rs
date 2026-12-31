use std::{io::{Read, Write}, path::{Path, PathBuf}, process::Command};
use waraq_app::print::Job;
use winit::{raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle}, window::{Icon, Window, WindowAttributes}};
#[path = "bus.rs"] mod bus;

/// The window's X11 number, so the desktop keeps its file window in front of ours. 0 under Wayland.
pub type Owner = u32;
pub fn owner(w: &Window) -> Owner { match w.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Xlib(h)) => h.window as u32, Ok(RawWindowHandle::Xcb(h)) => h.window.get(), _ => 0 } }
pub fn icon() -> Option<Icon> { let p = miniz_oxide::inflate::decompress_to_vec_zlib(include_bytes!("../../linux/icon-64.z")).ok()?; Icon::from_rgba(p, 64, 64).ok() }
/// The name that ties the window to its entry in the applications menu.
pub const ID: &str = "io.github.stonernoire.waraq";
pub fn attributes(a: WindowAttributes) -> WindowAttributes { let a = winit::platform::x11::WindowAttributesExtX11::with_name(a, ID, "waraq"); winit::platform::wayland::WindowAttributesExtWayland::with_name(a, ID, "waraq") }
pub fn dark() -> Option<bool> { bus::dark() }
pub fn plain_path(p: PathBuf) -> PathBuf { p }

fn ask(mut c: Command) -> Option<Option<PathBuf>> {
    use std::os::unix::ffi::OsStringExt; let mut o = c.output().ok()?.stdout; if o.last() == Some(&b'\n') { o.pop(); } Some((!o.is_empty()).then(|| std::ffi::OsString::from_vec(o).into()))
}
/// The desktop's file window; on systems without that service, GNOME's or KDE's small dialog program.
fn choose(owner: Owner, title: &str, name: &str, ext: &[&str], save: Option<(&str, Option<&Path>)>) -> Result<Option<PathBuf>, String> {
    let parent = if owner == 0 { String::new() } else { format!("x11:{owner:x}") }; if let Ok(p) = bus::choose(&parent, title, (name, ext), save) { return Ok(p) }
    let all = ext.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(" "); let at = save.map(|(n, d)| d.map(Path::to_path_buf).or_else(|| std::env::var_os("HOME").map(Into::into)).unwrap_or_default().join(n));
    let mut z = Command::new("zenity"); z.args(["--file-selection", "--title", title, "--file-filter", &format!("{name} | {all}")]); if let Some(a) = &at { z.args(["--save", "--confirm-overwrite", "--filename"]).arg(a); }
    let mut k = Command::new("kdialog"); k.args(["--title", title, if at.is_some() { "--getsavefilename" } else { "--getopenfilename" }]).arg(at.unwrap_or_else(|| ".".into())).arg(format!("{all}|{name}"));
    ask(z).or_else(|| ask(k)).ok_or_else(|| "xdg-desktop-portal, zenity, kdialog".into())
}
/// Where a new script is offered to go. GNOME's file window leaves the name out if it isn't given a folder.
fn documents() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()); let set = std::env::var_os("XDG_CONFIG_HOME").map_or(home.join(".config"), Into::into).join("user-dirs.dirs");
    std::fs::read_to_string(set).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("XDG_DOCUMENTS_DIR=\"").map(|v| v.trim_end_matches('"').replace("$HOME", &home.to_string_lossy()))).map(PathBuf::from)).filter(|d| d.is_dir()).unwrap_or(home)
}
pub fn open(o: Owner, title: &str, name: &str, ext: &[&str]) -> Result<Option<PathBuf>, String> { choose(o, title, name, ext, None) }
/// A file lent to a Flatpak app, at a path that means nothing to the writer.
fn shared(p: &Path) -> bool { p.starts_with("/run/user") || p.starts_with("/run/flatpak") }
pub fn save(o: Owner, title: &str, name: &str, dir: Option<PathBuf>, ext: &str) -> Result<Option<PathBuf>, String> {
    let p = choose(o, title, &ext.to_uppercase(), &[ext], Some((&format!("{name}.{ext}"), Some(&dir.filter(|d| !shared(d)).unwrap_or_else(documents)))))?;
    // Inside Flatpak only the exact name that was chosen may be written.
    Ok(p.map(|p| if shared(&p) || p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { p } else { let mut s = p.into_os_string(); s.push(format!(".{ext}")); s.into() }))
}
fn start(program: &str, f: &Path) -> Result<(), String> { let mut c = Command::new(program).arg(f).spawn().map_err(|e| format!("{program}: {e}"))?; std::thread::spawn(move || c.wait()); Ok(()) }
/// Printing goes through the system's own PDF viewer.
pub fn print(_: Owner, j: Job) -> Result<(), String> {
    let mut l = waraq_app::letters::Letters::new(); let mut d = waraq_app::doc::Doc::new(j.blocks, j.title, j.settings); let mut p = waraq_app::pages::Pages::default(); p.update(&mut d, &mut l); let pdf = waraq_app::pdf::write(&d, &mut p, &mut l);
    let to = waraq_app::files::data_dir().join("print"); let _ = std::fs::remove_dir_all(&to); std::fs::create_dir_all(&to).map_err(|e| e.to_string())?; let f = to.join(format!("{}.pdf", waraq_app::files::clean(&j.name))); std::fs::write(&f, pdf).map_err(|e| e.to_string())?; start("xdg-open", &f)
}
/// Shows a file in the file manager. Inside Flatpak that isn't possible, and the answer is `false`.
pub fn reveal(p: &Path) -> bool { !shared(p) && (bus::show(p).is_ok() || p.parent().is_some_and(|d| start("xdg-open", d).is_ok())) }

fn socket() -> PathBuf { waraq_app::files::data_dir().join("open.sock") }
pub fn hand_over(files: &[PathBuf]) -> bool {
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(socket()) else { return false }; let t = files.iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"); s.write_all(t.as_bytes()).is_ok()
}
pub fn listen(f: impl Fn(Vec<PathBuf>) + Send + 'static) {
    let _ = std::fs::remove_file(socket()); let Ok(l) = std::os::unix::net::UnixListener::bind(socket()) else { return };
    std::thread::spawn(move || for s in l.incoming().flatten() { let mut t = String::new(); if s.take(1 << 20).read_to_string(&mut t).is_ok() { f(t.lines().map(PathBuf::from).collect()) } });
}

/// Wayland gives the clipboard only to the program's own window; X11 to anyone.
#[derive(Default)] pub enum Clipboard { #[default] None, X(arboard::Clipboard), Way(smithay_clipboard::Clipboard) }
impl Clipboard {
    /// Under Wayland it works on the event loop's connection, so `Shell` drops it in `exiting`, while that is still open.
    pub fn begin(&mut self, w: &Window) {
        if !matches!(self, Self::None) { return }
        *self = match w.display_handle().map(|h| h.as_raw()) { Ok(RawDisplayHandle::Wayland(h)) => Self::Way(unsafe { smithay_clipboard::Clipboard::new(h.display.as_ptr()) }), _ => arboard::Clipboard::new().map_or(Self::None, Self::X) }
    }
    pub fn copy(&mut self, _: Owner, t: &str) { match self { Self::X(c) => { let _ = c.set_text(t); } Self::Way(c) => c.store(t), Self::None => {} } }
    pub fn paste(&mut self, _: Owner) -> Option<String> { match self { Self::X(c) => c.get_text().ok(), Self::Way(c) => c.load().ok(), Self::None => None } }
}
