use std::{io::{Read, Write}, path::{Path, PathBuf}, process::Command};
use waraq_app::print::Job;
use winit::window::{Icon, Window, WindowAttributes};

pub type Owner = ();
pub fn owner(_: &Window) -> Owner {}
pub fn icon() -> Option<Icon> { None }
pub fn attributes(a: WindowAttributes) -> WindowAttributes { use winit::platform::x11::WindowAttributesExtX11; a.with_name("waraq", "waraq") }
pub fn plain_path(p: PathBuf) -> PathBuf { p }

fn ask(mut c: Command) -> Option<Option<PathBuf>> {
    let o = c.output().ok()?; let t = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string(); Some((o.status.success() && !t.is_empty()).then(|| t.into()))
}
pub fn open(_: Owner, title: &str, name: &str, ext: &[&str]) -> Option<PathBuf> {
    let all: String = ext.iter().map(|e| format!("*.{e} ")).collect(); let mut z = Command::new("zenity"); z.args(["--file-selection", "--title", title, "--file-filter", &format!("{name} | {all}")]);
    ask(z).unwrap_or_else(|| { let mut k = Command::new("kdialog"); k.args(["--title", title, "--getopenfilename", ".", &format!("{all}|{name}")]); ask(k).flatten() })
}
pub fn save(_: Owner, title: &str, name: &str, dir: Option<PathBuf>, ext: &str) -> Option<PathBuf> {
    let home = dir.unwrap_or_else(|| std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()); let at = home.join(format!("{name}.{ext}")); let at = at.to_string_lossy().into_owned();
    let mut z = Command::new("zenity"); z.args(["--file-selection", "--save", "--confirm-overwrite", "--title", title, "--filename", &at]);
    let p = ask(z).unwrap_or_else(|| { let mut k = Command::new("kdialog"); k.args(["--title", title, "--getsavefilename", &at]); ask(k).flatten() })?;
    Some(if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { p } else { let mut s = p.into_os_string(); s.push(format!(".{ext}")); s.into() })
}
/// Printing goes through the system's own PDF viewer or print queue.
pub fn print(_: Owner, j: Job) -> Result<(), String> {
    let mut l = waraq_app::letters::Letters::new(); let mut d = waraq_app::doc::Doc::new(j.blocks, j.title, j.settings); let mut p = waraq_app::pages::Pages::default(); p.update(&mut d, &mut l); let pdf = waraq_app::pdf::write(&d, &mut p, &mut l);
    let f = std::env::temp_dir().join(format!("{}.pdf", waraq_app::files::clean(&j.name))); std::fs::write(&f, pdf).map_err(|e| e.to_string())?; Command::new("xdg-open").arg(&f).spawn().map(|_| ()).map_err(|e| e.to_string())
}
pub fn reveal(p: &Path) { if let Some(d) = p.parent() { let _ = Command::new("xdg-open").arg(d).spawn(); } }

fn socket() -> PathBuf { waraq_app::files::data_dir().join("open.sock") }
pub fn hand_over(files: &[PathBuf]) -> bool {
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(socket()) else { return false }; let t = files.iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"); s.write_all(t.as_bytes()).is_ok()
}
pub fn listen(f: impl Fn(Vec<PathBuf>) + Send + 'static) {
    let _ = std::fs::remove_file(socket()); let Ok(l) = std::os::unix::net::UnixListener::bind(socket()) else { return };
    std::thread::spawn(move || for s in l.incoming().flatten() { let mut t = String::new(); if s.take(1 << 20).read_to_string(&mut t).is_ok() { f(t.lines().map(PathBuf::from).collect()) } });
}

#[derive(Default)] pub struct Clipboard(Option<arboard::Clipboard>);
impl Clipboard {
    fn it(&mut self) -> Option<&mut arboard::Clipboard> { if self.0.is_none() { self.0 = arboard::Clipboard::new().ok() } self.0.as_mut() }
    pub fn copy(&mut self, _: Owner, t: &str) { if let Some(c) = self.it() { let _ = c.set_text(t); } }
    pub fn paste(&mut self, _: Owner) -> Option<String> { self.it()?.get_text().ok() }
}
