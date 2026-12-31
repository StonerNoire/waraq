//! Waraq: opens windows, passes on keys and clicks, and talks to the operating system.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{cell::RefCell, collections::HashMap, num::NonZeroU32, path::PathBuf, rc::Rc, time::{Duration, Instant}};
use waraq_app::{app::*, files::{self, Prefs}, gfx::Rect, print::Job, ui::Cursor};
use winit::{application::ApplicationHandler, dpi::{LogicalPosition, LogicalSize}, event::{ElementState, Ime, MouseButton, MouseScrollDelta, StartCause, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy}, keyboard::{Key as WKey, KeyCode, ModifiersState, NamedKey, PhysicalKey}, window::{CursorIcon, Fullscreen, Window, WindowId}};
mod os;

/// Answers that come back from other threads: dialogs, the printer, a second copy of the app.
#[derive(Debug)]
pub enum News { Opened(WindowId, Result<Option<PathBuf>, String>), Saved(WindowId, Result<Option<PathBuf>, String>, Option<Format>), Failed(WindowId, String), Second(Vec<PathBuf>), Dark(bool) }

struct Pane { app: App, window: Rc<Window>, surface: softbuffer::Surface<Rc<Window>, Rc<Window>>, _context: softbuffer::Context<Rc<Window>>, scale: f32, click: (Instant, f32, f32, u8), mods: ModifiersState, caret: Option<Rect>, lit: bool, cursor: Cursor, asking: bool, drawn: bool }
struct Shell { panes: HashMap<WindowId, Pane>, prefs: Rc<RefCell<Prefs>>, data: PathBuf, gear: Gear, start: Instant, proxy: EventLoopProxy<News>, first: Vec<PathBuf>, begun: bool, clipboard: os::Clipboard, dark: bool }

impl Shell {
    fn now(&self) -> u64 { self.start.elapsed().as_millis() as u64 }
    fn blank(&self) -> App { App::new(self.prefs.clone(), self.data.clone()) }
    fn window(&mut self, el: &ActiveEventLoop, mut app: App) {
        let screen = el.primary_monitor().or_else(|| el.available_monitors().next()).map(|m| m.size().to_logical::<f64>(m.scale_factor())); let (w, h) = screen.map_or((1360., 880.), |s| (1360f64.min(s.width * 0.96), 880f64.min(s.height * 0.86)));
        let a = Window::default_attributes().with_title("ورق").with_inner_size(LogicalSize::new(w, h)).with_min_inner_size(LogicalSize::new(780f64.min(w), 480f64.min(h))).with_visible(false).with_window_icon(os::icon()); let a = os::attributes(a);
        let window = match el.create_window(a) { Ok(w) => Rc::new(w), Err(e) => { eprintln!("window: {e}"); return el.exit() } };
        let (context, surface) = match softbuffer::Context::new(window.clone()).and_then(|c| softbuffer::Surface::new(&c, window.clone()).map(|s| (c, s))) { Ok(x) => x, Err(e) => { eprintln!("surface: {e}"); return el.exit() } };
        window.set_ime_allowed(true); self.clipboard.begin(&window); app.system_dark = self.dark || window.theme() == Some(winit::window::Theme::Dark); let scale = window.scale_factor() as f32; let id = window.id(); app.tick(self.now());
        self.panes.insert(id, Pane { app, window: window.clone(), surface, _context: context, scale, click: (Instant::now(), 0., 0., 0), mods: ModifiersState::empty(), caret: None, lit: true, cursor: Cursor::Arrow, asking: false, drawn: false });
        self.draw(id); window.set_visible(true); window.request_redraw(); self.follow(el, id);
    }
    fn draw(&mut self, id: WindowId) {
        let Some(p) = self.panes.get_mut(&id) else { return }; let s = p.window.inner_size(); let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) else { return };
        if p.surface.resize(w, h).is_err() { return } let Ok(mut b) = p.surface.buffer_mut() else { return }; p.app.redraw = false;
        p.app.draw(&mut b, s.width as usize, s.height as usize, p.scale, &mut self.gear, None); p.drawn = true; p.lit = p.app.blink; let _ = b.present();
    }
    /// The caret going on and off touches only the pixels under it.
    fn blink(&mut self, id: WindowId) -> bool {
        let Some(p) = self.panes.get_mut(&id) else { return false }; let Some(c) = p.caret else { return false }; let s = p.window.inner_size(); let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) else { return false };
        let Ok(mut b) = p.surface.buffer_mut() else { return false }; if b.age() != 1 || b.len() != (s.width * s.height) as usize { return false }
        let r = c.inset(-2., -2.); p.app.draw(&mut b, s.width as usize, s.height as usize, p.scale, &mut self.gear, Some(r)); p.lit = p.app.blink; p.app.redraw = false; let k = p.scale; let f = |v: f32| (v * k).max(0.) as u32;
        b.present_with_damage(&[softbuffer::Rect { x: f(r.x).min(s.width - 1), y: f(r.y).min(s.height - 1), width: w.min(NonZeroU32::new(f(r.w) + 1).unwrap()), height: h.min(NonZeroU32::new(f(r.h) + 1).unwrap()) }]).is_ok()
    }
    /// Opens a file in this window if it is still empty, or else in a new one.
    fn open(&mut self, el: &ActiveEventLoop, from: Option<WindowId>, path: PathBuf) {
        let path = path.canonicalize().map(os::plain_path).unwrap_or(path);
        if let Some(p) = self.panes.values().find(|p| p.app.path.as_ref() == Some(&path)) { p.window.set_minimized(false); p.window.focus_window(); return }
        let from = from.or_else(|| self.panes.iter().find(|p| p.1.app.mode == Mode::Welcome).map(|p| *p.0));
        if let Some(p) = from.and_then(|f| self.panes.get_mut(&f)) {
            if p.app.mode == Mode::Welcome { p.app.open(&path); p.window.request_redraw(); return }
            let mut a = App::new(self.prefs.clone(), self.data.clone()); a.tick(self.start.elapsed().as_millis() as u64); if a.open(&path) { self.window(el, a) } else { p.app.dialog = a.dialog; p.app.redraw = true; p.window.request_redraw() }
        } else { let mut a = self.blank(); a.open(&path); self.window(el, a) }
    }
    /// Does what a window has asked for since last time.
    fn follow(&mut self, el: &ActiveEventLoop, id: WindowId) {
        let Some(p) = self.panes.get_mut(&id) else { return }; let out = std::mem::take(&mut p.app.out); let mut everywhere = false;
        for o in out {
            let Some(p) = self.panes.get_mut(&id) else { return }; let proxy = self.proxy.clone();
            match o {
                Out::New => if p.app.mode == Mode::Welcome { p.app.start_blank() } else { let mut a = self.blank(); a.start_blank(); self.window(el, a) },
                Out::OpenPath(f) => self.open(el, Some(id), f), Out::Close => { self.panes.remove(&id); if self.panes.is_empty() { el.exit() } return }
                Out::Quit => { let all: Vec<WindowId> = self.panes.keys().copied().collect(); for w in all { if let Some(p) = self.panes.get_mut(&w) { p.app.close(); p.window.request_redraw() } if w != id { self.follow(el, w) } } if let Some(p) = self.panes.get(&id) { if p.app.closed { self.panes.remove(&id); if self.panes.is_empty() { el.exit() } return } } }
                Out::Title(_) => {} Out::FullScreen => { let on = p.window.fullscreen().is_some(); p.window.set_fullscreen(if on { None } else { Some(Fullscreen::Borderless(None)) }) }
                Out::Prefs => { self.prefs.borrow().save(&self.data); everywhere = true }
                Out::OpenDialog { import } => if !p.asking { p.asking = true; let (title, name) = (p.app.l("فتح", "Open").to_string(), p.app.l("سيناريو", "Scripts").to_string()); let owner = os::owner(&p.window); std::thread::spawn(move || { let mut e: Vec<&str> = waraq_core::import::EXTENSIONS.to_vec(); if !import { e.insert(0, "waraq") } let _ = proxy.send_event(News::Opened(id, os::open(owner, &title, &name, &e))); }); },
                Out::SaveDialog { name, dir, ext, export } => if !p.asking { p.asking = true; let title = if export.is_some() { p.app.l("تصدير", "Export") } else { p.app.l("حفظ باسم", "Save As") }.to_string(); let owner = os::owner(&p.window); std::thread::spawn(move || { let _ = proxy.send_event(News::Saved(id, os::save(owner, &title, &name, dir, ext), export)); }); },
                Out::Print => { let owner = os::owner(&p.window); let j = Job { title: p.app.doc.title.clone(), settings: p.app.doc.settings.clone(), blocks: p.app.doc.blocks.clone(), name: p.app.display_name() }; std::thread::spawn(move || if let Err(e) = os::print(owner, j) { let _ = proxy.send_event(News::Failed(id, e)); }); }
                Out::Copy(t) => self.clipboard.copy(os::owner(&p.window), &t),
                Out::Paste => if let Some(t) = self.clipboard.paste(os::owner(&p.window)) { p.app.paste(&t.replace("\r\n", "\n").replace('\r', "\n")) },
                Out::ShowFile(f) => if !os::reveal(&f) { p.app.tell("تم التصدير", "Exported", &f.file_name().unwrap_or_default().to_string_lossy()) }, Out::Caret(r) => { if p.caret != Some(r) { let q = r; p.window.set_ime_cursor_area(LogicalPosition::new(q.x, q.y), LogicalSize::new(q.w.max(1.), q.h)); } p.caret = Some(r) }
            }
        }
        if everywhere { for p in self.panes.values_mut() { p.app.redraw = true } }
        for p in self.panes.values_mut() {
            let t = if p.app.mode == Mode::Welcome { "ورق".to_string() } else { format!("{}{} — ورق", if p.app.dirty { "• " } else { "" }, p.app.display_name()) }; if t != p.app.shown_title { p.window.set_title(&t); p.app.shown_title = t }
            let c = p.app.cursor(); if c != p.cursor { p.cursor = c; p.window.set_cursor(match c { Cursor::Arrow => CursorIcon::Default, Cursor::Text => CursorIcon::Text, Cursor::Hand => CursorIcon::Pointer, Cursor::Grab => CursorIcon::Grab }); } if p.app.redraw { p.window.request_redraw() }
        }
        if self.panes.get(&id).is_some_and(|p| !p.app.out.iter().all(|o| matches!(o, Out::Caret(_)))) { self.follow(el, id) }
    }
}
/// The letter on a key whatever language the keyboard is set to, so Ctrl+B works while writing Arabic.
fn latin(k: KeyCode) -> Option<char> {
    let s = format!("{k:?}"); if let Some(c) = s.strip_prefix("Key") { return c.chars().next() } if let Some(c) = s.strip_prefix("Digit") { return c.chars().next() }
    Some(match k { KeyCode::Backslash | KeyCode::IntlBackslash => '\\', KeyCode::Equal => '=', KeyCode::Minus => '-', _ => return None })
}
impl ApplicationHandler<News> for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.begun { return } self.begun = true; let mut any = false;
        // Unsaved work left by a crash or a power cut comes back first.
        for f in std::fs::read_dir(self.data.join("recovery")).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "waraq")) { let mut a = self.blank(); if a.recover(f) { self.window(el, a); any = true } }
        for f in std::mem::take(&mut self.first) { self.open(el, None, f); any = true } if !any { let a = self.blank(); self.window(el, a) }
    }
    fn exiting(&mut self, _: &ActiveEventLoop) { self.clipboard = Default::default() }
    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {}
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = self.now(); let mut next: Option<u64> = None; let ids: Vec<WindowId> = self.panes.keys().copied().collect();
        for id in ids {
            let Some(p) = self.panes.get_mut(&id) else { continue }; let was = (p.app.redraw, p.app.blink); if let Some(t) = p.app.tick(now) { next = Some(next.map_or(t, |n: u64| n.min(t))) }
            let only_caret = !was.0 && p.app.redraw && p.app.blink != was.1 && p.app.blink != p.lit && p.app.field.is_none() && p.app.tip.is_none() && !p.app.scroll.iter().any(|s| s.at != s.to) && p.drawn && !p.app.out.iter().any(|o| !matches!(o, Out::Caret(_)));
            if only_caret { p.app.redraw = false; if !self.blink(id) { if let Some(p) = self.panes.get_mut(&id) { p.app.redraw = true } } } self.follow(el, id);
        }
        el.set_control_flow(match next { Some(t) => ControlFlow::WaitUntil(self.start + Duration::from_millis(t.max(now + 1))), None => ControlFlow::Wait });
    }
    fn user_event(&mut self, el: &ActiveEventLoop, n: News) {
        let id = match &n { News::Opened(i, _) | News::Saved(i, ..) | News::Failed(i, _) => Some(*i), News::Second(_) | News::Dark(_) => None }; const NO: (&str, &str) = ("تعذّر فتح نافذة الملفات", "The file window could not open");
        match n {
            News::Opened(i, f) => { if let Some(p) = self.panes.get_mut(&i) { p.asking = false; if let Err(e) = &f { p.app.tell(NO.0, NO.1, e) } } if let Ok(Some(f)) = f { self.open(el, Some(i), f) } }
            News::Saved(i, f, e) => if let Some(p) = self.panes.get_mut(&i) { p.asking = false; let f = f.unwrap_or_else(|e| { p.app.tell(NO.0, NO.1, &e); None }); p.app.save_to(f, e, &mut self.gear) },
            News::Failed(i, e) => if let Some(p) = self.panes.get_mut(&i) { p.app.tell("تعذّرت الطباعة", "Printing failed", &e) },
            News::Dark(d) => { self.dark = d; for p in self.panes.values_mut() { p.app.system_dark = d; p.app.redraw = true } }
            News::Second(f) => if f.is_empty() { let a = self.blank(); self.window(el, a) } else { for f in f { self.open(el, None, f) } },
        }
        if let Some(i) = id { self.follow(el, i) } else { for i in self.panes.keys().copied().collect::<Vec<_>>() { self.follow(el, i) } }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        let now = self.now(); let Some(p) = self.panes.get_mut(&id) else { return }; p.app.tick(now); let m = Mods { ctrl: p.mods.control_key(), shift: p.mods.shift_key(), alt: p.mods.alt_key() }; let g = &mut self.gear;
        match e {
            WindowEvent::RedrawRequested => { self.draw(id); } WindowEvent::Resized(_) => p.app.redraw = true, WindowEvent::ScaleFactorChanged { scale_factor, .. } => { p.scale = scale_factor as f32; p.app.redraw = true }
            WindowEvent::ThemeChanged(t) => { p.app.system_dark = t == winit::window::Theme::Dark; p.app.redraw = true } WindowEvent::CloseRequested => p.app.close(), WindowEvent::Focused(f) => p.app.handle(Event::Focus(f), g), WindowEvent::ModifiersChanged(m) => p.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => { let (x, y) = (position.x as f32 / p.scale, position.y as f32 / p.scale); if (x, y) != p.app.mouse { p.app.handle(Event::Move { x, y }, g) } } WindowEvent::CursorLeft { .. } => if p.app.drag == Drag::None { p.app.handle(Event::Move { x: -1., y: -1. }, g) },
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => { let (x, y) = p.app.mouse; let c = p.click; let n = if c.0.elapsed().as_millis() < 420 && (c.1 - x).abs() < 4. && (c.2 - y).abs() < 4. { c.3 % 3 + 1 } else { 1 }; p.click = (Instant::now(), x, y, n); p.app.handle(Event::Down { x, y, clicks: n, mods: m }, g) }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => p.app.handle(Event::Up, g),
            WindowEvent::MouseWheel { delta, .. } => { let (dx, dy) = match delta { MouseScrollDelta::LineDelta(x, y) => (x * 90., y * 90.), MouseScrollDelta::PixelDelta(d) => (d.x as f32 / p.scale, d.y as f32 / p.scale) }; let (dx, dy) = if m.shift && dx == 0. { (dy, 0.) } else { (dx, dy) }; p.app.handle(Event::Wheel { dx, dy, ctrl: m.ctrl }, g) }
            WindowEvent::Ime(Ime::Commit(t)) => p.app.handle(Event::Text(t), g), WindowEvent::Ime(Ime::Preedit(t, _)) => p.app.handle(Event::Preedit(t), g),
            WindowEvent::HoveredFile(_) => p.app.handle(Event::DragOver(true), g), WindowEvent::HoveredFileCancelled => p.app.handle(Event::DragOver(false), g), WindowEvent::DroppedFile(f) => p.app.handle(Event::Drop(f), g),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let text = event.text.as_ref().map(|t| t.to_string());
                let key = match &event.logical_key {
                    WKey::Named(n) => match n { NamedKey::Enter => Key::Enter, NamedKey::Tab => Key::Tab, NamedKey::Escape => Key::Escape, NamedKey::ArrowLeft => Key::Left, NamedKey::ArrowRight => Key::Right, NamedKey::ArrowUp => Key::Up, NamedKey::ArrowDown => Key::Down, NamedKey::Home => Key::Home, NamedKey::End => Key::End, NamedKey::PageUp => Key::PageUp, NamedKey::PageDown => Key::PageDown, NamedKey::Backspace => Key::Backspace, NamedKey::Delete => Key::Delete, NamedKey::F2 => Key::F(2), NamedKey::F10 => Key::F(10), NamedKey::F11 => Key::F(11), _ => Key::Other },
                    WKey::Character(c) if m.ctrl => { let own = c.chars().next().filter(|c| c.is_ascii_alphanumeric()); let place = if let PhysicalKey::Code(k) = event.physical_key { latin(k) } else { None }; own.filter(|c| c.is_ascii_alphabetic()).or(place).or(own).map_or(Key::Other, Key::Char) }
                    _ => if let (true, PhysicalKey::Code(k)) = (m.ctrl, event.physical_key) { latin(k).map_or(Key::Other, Key::Char) } else { Key::Other },
                };
                p.app.handle(Event::Key { key, mods: m, text }, g)
            }
            _ => {}
        }
        self.follow(el, id);
    }
}

fn main() {
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.is_file()).map(|p| std::env::current_dir().map_or(p.clone(), |d| d.join(p))).collect(); let data = files::data_dir(); let _ = std::fs::create_dir_all(&data);
    // A second copy hands its files to the first and leaves.
    if os::hand_over(&files) { return }
    let el = match EventLoop::<News>::with_user_event().build() { Ok(e) => e, Err(e) => { eprintln!("{e}"); std::process::exit(1) } }; let proxy = el.create_proxy(); { let p = proxy.clone(); os::listen(move |f| { let _ = p.send_event(News::Second(f)); }) }
    { let p = proxy.clone(); std::thread::spawn(move || if let Some(d) = os::dark() { let _ = p.send_event(News::Dark(d)); }); }
    let mut s = Shell { panes: HashMap::new(), prefs: Rc::new(RefCell::new(Prefs::load(&data))), data, gear: Gear::default(), start: Instant::now(), proxy, first: files, begun: false, clipboard: Default::default(), dark: false };
    if let Err(e) = el.run_app(&mut s) { eprintln!("{e}"); std::process::exit(1) }
}
