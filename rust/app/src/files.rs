//! What the app keeps on disk besides the scripts: the writer's preferences and copies of unsaved work.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct View { pub nav: bool, pub timeline: bool, pub white: bool, pub zoom: f32 }
impl Default for View { fn default() -> Self { View { nav: true, timeline: true, white: false, zoom: 1. } } }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs { pub lang: String, pub appearance: String, pub recent: Vec<PathBuf>, pub view: View }
impl Default for Prefs { fn default() -> Self { Prefs { lang: "ar".into(), appearance: "system".into(), recent: vec![], view: View::default() } } }
impl Prefs {
    pub fn load(dir: &Path) -> Prefs { std::fs::read(dir.join("prefs.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default() }
    pub fn save(&self, dir: &Path) { let _ = std::fs::create_dir_all(dir); if let Ok(d) = serde_json::to_vec(self) { let _ = write(&dir.join("prefs.json"), &d); } }
    pub fn remember(&mut self, p: &Path) { self.recent.retain(|r| r != p); self.recent.insert(0, p.into()); self.recent.truncate(10) }
    pub fn en(&self) -> bool { self.lang == "en" }
}
/// Writes beside the file and then swaps it in, so a power cut never leaves half a script.
pub fn write(p: &Path, d: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut t = p.as_os_str().to_owned(); t.push(format!(".{}.tmp", std::process::id())); let t = PathBuf::from(t);
    let put = || { let mut f = std::fs::File::create(&t)?; f.write_all(d)?; f.sync_all()?; drop(f); std::fs::rename(&t, p) };
    put().map_err(|e| { let _ = std::fs::remove_file(&t); e })
}
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("WARAQ_DATA") { return d.into() }
    if cfg!(windows) { return PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Waraq") }
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")).join("Waraq")
}
pub fn clean(name: &str) -> String { let n: String = name.chars().map(|c| if "\\/:*?\"<>|\n\r\t".contains(c) { '-' } else { c }).take(80).collect(); let n = n.trim().trim_end_matches('.'); if n.is_empty() { "سيناريو".into() } else { n.into() } }
