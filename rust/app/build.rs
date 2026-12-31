//! Puts the icon, version and manifest into the Windows program.
use std::{env::var, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=windows/waraq.rc"); println!("cargo:rerun-if-changed=windows/waraq.manifest"); println!("cargo:rerun-if-changed=windows/icon.ico"); if var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return }
    let arch = var("CARGO_CFG_TARGET_ARCH").unwrap(); let (tool, format) = match arch.as_str() { "x86" => ("i686-w64-mingw32-windres", "pe-i386"), "aarch64" => ("aarch64-w64-mingw32-windres", "pe-aarch64"), _ => ("x86_64-w64-mingw32-windres", "pe-x86-64") };
    let v = var("CARGO_PKG_VERSION").unwrap(); let out = format!("{}/waraq.o", var("OUT_DIR").unwrap()); let mut c = Command::new(tool); if arch != "aarch64" { c.args(["-F", format]); }
    let ok = c.args(["-O", "coff", "-D", &format!("VERSION_COMMAS={},0", v.replace('.', ",")), "-D", &format!("VERSION_TEXT=\\\"{v}\\\""), "-i", "windows/waraq.rc", "-o", &out]).status().map_or(false, |s| s.success()); assert!(ok, "{tool} failed"); println!("cargo:rustc-link-arg-bins={out}");
}
