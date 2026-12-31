//! shot <script or -> <out.png> [command...]: draws the window without a screen, for looking at.
use std::{cell::RefCell, rc::Rc}; use waraq_app::{app::*, files::Prefs};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let size: Vec<usize> = std::env::var("SIZE").unwrap_or("1360x880".into()).split('x').map(|n| n.parse().unwrap()).collect(); let (w, h, s) = (size[0], size[1], std::env::var("SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1f32));
    let mut p = Prefs::default(); if std::env::var_os("EN").is_some() { p.lang = "en".into() } if std::env::var_os("DARK").is_some() { p.appearance = "dark".into() }
    let mut app = App::new(Rc::new(RefCell::new(p)), std::env::temp_dir().join("waraq-shot")); let mut g = Gear::default();
    if a[1] != "-" { app.open(std::path::Path::new(&a[1])); }
    let (pw, ph) = ((w as f32 * s) as usize, (h as f32 * s) as usize); let mut px = vec![0u32; pw * ph]; let mut now = 0; let mut times = vec![];
    let mut settle = |app: &mut App, g: &mut Gear| for _ in 0..60 { now += 40; app.tick(now); let t = std::time::Instant::now(); app.draw(&mut px, pw, ph, s, g, None); times.push(t.elapsed().as_micros()); };
    settle(&mut app, &mut g);
    for c in &a[3..] {
        let (k, v) = c.split_once(':').unwrap_or((c, ""));
        match k {
            "type" => for ch in v.chars() { app.handle(Event::Key { key: if ch == '\n' { Key::Enter } else if ch == '\t' { Key::Tab } else { Key::Other }, mods: Mods::default(), text: Some(ch.to_string()) }, &mut g) },
            "go" => app.go(v.parse().unwrap(), false), "click" | "dbl" | "move" => { let (x, y) = v.split_once(',').unwrap(); let (x, y) = (x.parse().unwrap(), y.parse().unwrap()); app.handle(Event::Move { x, y }, &mut g); if k != "move" { app.handle(Event::Down { x, y, clicks: if k == "dbl" { 2 } else { 1 }, mods: Mods::default() }, &mut g); app.handle(Event::Up, &mut g) } }
            "cards" => app.command(Cmd::Mode(Mode::Cards)), "title" => app.command(Cmd::Mode(Mode::Title)), "write" => app.command(Cmd::Mode(Mode::Write)), "checker" => app.command(Cmd::Checker), "stats" => app.command(Cmd::Stats), "split" => app.command(Cmd::Split), "find" => app.command(Cmd::Find), "all" => app.command(Cmd::SelectAll), "close" => app.close(), "new" => app.start_blank(), "nav" => app.command(Cmd::Nav), "focus" => app.command(Cmd::Focus), _ => panic!("{k}"),
        }
        settle(&mut app, &mut g);
    }
    times.sort(); eprintln!("first {}us, median {}us, {} pages, {} blocks", times.last().unwrap(), times[times.len() / 2], app.pages.pages.len(), app.doc.blocks.len());
    let mut m = tiny_skia::Pixmap::new(pw as u32, ph as u32).unwrap(); for (d, p) in m.data_mut().chunks_mut(4).zip(&px) { d.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]) } std::fs::write(&a[2], waraq_app::png(m.data(), pw, ph)).unwrap();
}
