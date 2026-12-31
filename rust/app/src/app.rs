//! One window: its script, what it is showing, and what every key and click does.
//! Knows nothing about the operating system, so the tests can drive it without a screen.
use crate::{doc::{pos, Doc, Mark, Pos}, files::{self, Prefs}, gfx::*, letters::Letters, pages::Pages, ui::*};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};
use waraq_core::{import, linter::{self, Issue, Overview, Speaker}, smart::{self, Suggestion}, standard::{self, Sheet}, Digits, Kind, Paper, Script, TitlePage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Welcome, Title, Write, Cards }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel { None, Checker, Stats }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format { Pdf, Docx, Fdx, Fountain }
impl Format { pub fn ext(self) -> &'static str { match self { Format::Pdf => "pdf", Format::Docx => "docx", Format::Fdx => "fdx", Format::Fountain => "fountain" } } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    New, Open, Import, Save, SaveAs, Export(Format), Print, Close, Quit, Undo, Redo, Cut, Copy, Paste, SelectAll, Mark(Mark), Find, Kind(Kind), Mode(Mode),
    SceneNumbers, PageMarks, Paper(Paper), Digits(Digits), Bookmark(i8), Checker, FixAll, Stats, Split, Nav, Timeline, Typewriter, Focus, White, ZoomIn, ZoomOut, ZoomReset, ZoomFit,
    Appearance(u8), English(bool), FullScreen, ShowMenu, KindMenu, CreditMenu, Credit(u8), FindNext, FindBack, Replace, ReplaceAll, CloseFind,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Id { Find, Replace, Title, Format, Writers, Based, Draft, Date, Contact, Card(String) }
/// The areas that scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone { Page, Pane, Nav, Side, Cards, Form, Recent, Card }
pub const ZONES: usize = 8;
#[derive(Debug, Clone, PartialEq)]
pub enum Act { Nothing, Cmd(Cmd), Scene(usize), Issue(usize), Fix(usize), Top(usize), Item(usize), Sub(usize), Field(Id), Page, Pane, Thumb(Zone), Card(usize), Dot(usize, i64), Team(bool), Suggest(usize), Answer(usize), Zoom, Recent(usize) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key { Enter, Tab, Escape, Left, Right, Up, Down, Home, End, PageUp, PageDown, Backspace, Delete, F(u8), Char(char), Other }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods { pub ctrl: bool, pub shift: bool, pub alt: bool }
#[derive(Debug, Clone)]
pub enum Event { Down { x: f32, y: f32, clicks: u8, mods: Mods }, Move { x: f32, y: f32 }, Up, Wheel { dx: f32, dy: f32, ctrl: bool }, Key { key: Key, mods: Mods, text: Option<String> }, Text(String), Preedit(String), Focus(bool), Drop(PathBuf), DragOver(bool) }

/// What the window asks of the system around it.
#[derive(Debug, Clone)]
pub enum Out {
    New, Quit, Close, Title(String), FullScreen, Prefs, OpenPath(PathBuf), OpenDialog { import: bool }, SaveDialog { name: String, dir: Option<PathBuf>, ext: &'static str, export: Option<Format> },
    Print, Copy(String), Paste, ShowFile(PathBuf), Caret(Rect),
}
pub struct Dialog { pub title: String, pub detail: String, pub buttons: Vec<(String, Reply)> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply { Ok, SaveThenClose, Discard, Cancel }
pub struct Popup { pub which: Which, pub anchor: Rect, pub items: Vec<Item>, pub at: Option<usize>, pub sub: Option<usize>, pub sub_at: Option<usize> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which { Top(usize), Show, Kinds, Credit }
#[derive(Debug, Clone, Default)]
pub struct Item { pub label: String, pub key: &'static str, pub cmd: Option<Cmd>, pub on: bool, pub ruled: bool, pub sub: Vec<Item> }
#[derive(Debug, Clone, Copy, Default)]
pub struct Scroll { pub at: f32, pub to: f32, pub max: f32, pub area: Rect }
#[derive(Debug, Clone, PartialEq)]
pub enum Drag { None, Select { by: u8, from: (Pos, Pos) }, Thumb(Zone, f32), Field(Id), Zoom(Rect), Card { from: usize, x: f32, y: f32, moved: bool } }
#[derive(Default)]
pub struct Check { pub issues: Vec<Issue>, pub speakers: Vec<Speaker>, pub overview: Option<Overview>, pub version: u64 }

pub struct Gear { pub letters: Letters, pub shelf: Shelf }
impl Default for Gear { fn default() -> Self { Gear { letters: Letters::new(), shelf: Shelf::default() } } }

pub const CREDITS: [&str; 5] = ["تأليف", "سيناريو وحوار", "قصة وسيناريو وحوار", "سيناريو", "كتابة"];

pub struct App {
    pub doc: Doc, pub pages: Pages, pub prefs: Rc<RefCell<Prefs>>, pub data: PathBuf, pub system_dark: bool,
    pub mode: Mode, pub panel: Panel, pub focus: bool, pub split: bool, pub typewriter: bool, pub zoom: f32, pub shown: f32, pub wide: bool, pub slide: f32,
    pub path: Option<PathBuf>, pub name: String, pub dirty: bool, pub recovery: Option<PathBuf>, closing: bool, pub closed: bool,
    pub check: Check, opening: Option<usize>, pub suggestions: Vec<Suggestion>, pub pick: Option<usize>, pub preedit: String,
    pub finding: bool, pub query: String, pub with: String, pub found: Vec<(Pos, Pos)>, pub found_at: usize, found_version: u64,
    pub field: Option<(Id, Field)>, pub writers: String, pub popup: Option<Popup>, pub dialog: Option<Dialog>,
    pub scroll: [Scroll; ZONES], pub drag: Drag, pub mouse: (f32, f32), pub tip: Option<(u64, String, Rect)>, pub dropping: bool, pub active: bool,
    pub hits: Vec<Hit<Act>>, pub boxes: Vec<(Id, Rect, bool, f32)>, pub size: Rect, pub pane_scale: f32, pub blink: bool, goal: Option<f64>,
    pub now: u64, check_at: Option<u64>, save_at: Option<u64>, prefs_at: Option<u64>, blink_at: u64, still: u64,
    pub out: Vec<Out>, pub redraw: bool, pub shown_title: String, inner: Option<(String, Vec<waraq_core::Block>)>, pub slide_nav: Option<usize>, want: Option<Want>,
}
/// Where the view should go once the layout is known.
#[derive(Clone, Copy, PartialEq)]
enum Want { Caret, Block(usize), Found }

impl App {
    pub fn new(prefs: Rc<RefCell<Prefs>>, data: PathBuf) -> App {
        let zoom = prefs.borrow().view.zoom.clamp(0.5, 3.);
        App {
            doc: Doc::new(vec![], TitlePage::default(), Default::default()), pages: Pages::default(), prefs, data, system_dark: false, mode: Mode::Welcome, panel: Panel::None, focus: false, split: false, typewriter: false, zoom, shown: zoom, wide: false, slide: 0.,
            path: None, name: String::new(), dirty: false, recovery: None, closing: false, closed: false, check: Check::default(), opening: None, suggestions: vec![], pick: None, preedit: String::new(), finding: false, query: String::new(), with: String::new(), found: vec![], found_at: 0, found_version: 0,
            field: None, writers: String::new(), popup: None, dialog: None, scroll: Default::default(), drag: Drag::None, mouse: (-1., -1.), tip: None, dropping: false, active: true, hits: vec![], boxes: vec![], size: rect(0., 0., 1360., 880.), pane_scale: 1., blink: true, goal: None,
            now: 0, check_at: None, save_at: None, prefs_at: None, blink_at: 0, still: 0, out: vec![], redraw: true, shown_title: String::new(), inner: None, slide_nav: None, want: None,
        }
    }
    pub fn en(&self) -> bool { self.prefs.borrow().en() }
    pub fn l<'a>(&self, ar: &'a str, en: &'a str) -> &'a str { if self.en() { en } else { ar } }
    pub fn num(&self, n: impl std::fmt::Display) -> String { waraq_core::digits(&n.to_string(), if self.en() { Digits::Latin } else { Digits::Arabic }) }
    pub fn sheet(&self) -> Sheet { standard::sheet(self.doc.settings.paper) }
    pub fn theme(&self) -> Theme { let dark = match self.prefs.borrow().appearance.as_str() { "dark" => true, "light" => false, _ => self.system_dark }; if dark { DARK } else { LIGHT } }
    /// Pixels on screen for each point on paper.
    pub fn scale(&self) -> f32 { self.shown * 4. / 3. }
    pub fn display_name(&self) -> String { if !self.name.is_empty() { self.name.clone() } else if !self.doc.title.title.is_empty() { self.doc.title.title.clone() } else { self.l("بلا عنوان", "Untitled").into() } }
    pub fn script(&self) -> Script { Script { version: 1, title_page: self.doc.title.clone(), settings: self.doc.settings.clone(), blocks: self.doc.blocks.clone() } }
    pub fn scene(&self) -> Option<usize> { self.pages.scene_at(self.doc.index()) }

    // MARK: files

    pub fn start_blank(&mut self) { let s = Script::blank(); self.show(s, String::new()); let e = self.doc.last(); self.doc.place(e); self.dirty = false; self.save_at = None }
    fn show(&mut self, s: Script, name: String) {
        self.doc = Doc::new(s.blocks, s.title_page, s.settings); self.pages = Pages::default(); self.name = name; self.writers = self.doc.title.writers.join("، ");
        self.check = Check::default(); self.opening = None; self.scroll = Default::default(); self.suggestions.clear(); self.found.clear(); self.finding = false; self.field = None;
        self.check_at = Some(self.now); self.set_mode(Mode::Write); self.want = None; self.redraw = true;
    }
    /// Opens a file here. Says why if it can't. A `.waraq` file is only saved over once it has opened properly.
    pub fn open(&mut self, p: &Path) -> bool {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let d = match std::fs::read(p) { Ok(d) => d, Err(_) => { self.prefs.borrow_mut().recent.retain(|r| r != p); self.out.push(Out::Prefs); self.tell("تعذّر فتح الملف", "This file can’t be opened", &p.display().to_string()); return false } };
        let own = ext == "waraq";
        match if own { Script::decode(&d) } else { import::read(&d, &ext) } {
            Ok(s) => {
                self.show(s, p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                if own { self.path = Some(p.into()); self.dirty = false; self.save_at = None; self.prefs.borrow_mut().remember(p); self.out.push(Out::Prefs) } else { self.path = None; self.changed() }
                true
            }
            Err(e) => { let (ar, en) = (e.arabic(), e.english()); let m = self.l(ar, en).to_string(); self.tell("تعذّر فتح هذا الملف", "This file can’t be opened", &m); false }
        }
    }
    /// Unsaved work left by a crash or a power cut opens again as an unsaved script.
    pub fn recover(&mut self, p: PathBuf) -> bool {
        let Some(s) = std::fs::read(&p).ok().and_then(|d| Script::decode(&d).ok()) else { return false };
        let n = self.l("نسخة مستعادة", "Recovered script").to_string(); self.show(s, n); self.recovery = Some(p); self.dirty = true; true
    }
    pub fn tell(&mut self, ar: &str, en: &str, detail: &str) { let ok = self.l("حسنًا", "OK").to_string(); self.dialog = Some(Dialog { title: self.l(ar, en).into(), detail: detail.into(), buttons: vec![(ok, Reply::Ok)] }); self.redraw = true }
    fn ask_save(&mut self, export: Option<Format>) {
        let dir = self.path.as_ref().and_then(|p| p.parent()).map(Into::into);
        self.out.push(Out::SaveDialog { name: files::clean(&self.display_name()), dir, ext: export.map_or("waraq", Format::ext), export });
    }
    pub fn save(&mut self) { match self.path.clone() { Some(p) => self.save_script(p), None => self.ask_save(None) } }
    /// The answer to a save or export window. None means it was closed.
    pub fn save_to(&mut self, p: Option<PathBuf>, export: Option<Format>, g: &mut Gear) {
        self.redraw = true;
        let Some(p) = p else { self.closing = false; return };
        if let Some(f) = export {
            self.pages.update(&mut self.doc, &mut g.letters);
            let d = match f { Format::Pdf => crate::pdf::write(&self.doc, &mut self.pages, &mut g.letters), Format::Docx => import::word_export::write(&self.script()), Format::Fdx => import::fdx::write(&self.script()), Format::Fountain => import::fountain::write(&self.script()).into_bytes() };
            match files::write(&p, &d) { Ok(()) => self.out.push(Out::ShowFile(p)), Err(e) => self.tell("تعذّر التصدير", "The export failed", &e.to_string()) }
        } else { self.save_script(p) }
    }
    fn save_script(&mut self, p: PathBuf) {
        match files::write(&p, &self.script().encoded()) {
            Ok(()) => {
                if self.path.as_ref() != Some(&p) || self.prefs.borrow().recent.first() != Some(&p) { self.prefs.borrow_mut().remember(&p); self.out.push(Out::Prefs) }
                self.name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); self.path = Some(p); self.dirty = false; self.save_at = None; self.drop_recovery();
                if self.closing { self.closed = true; self.out.push(Out::Close) }
            }
            Err(e) if self.closing => { self.closing = false; let b = vec![(self.l("العودة إلى السيناريو", "Back to the Script").to_string(), Reply::Cancel), (self.l("إغلاق دون حفظ", "Close Without Saving").to_string(), Reply::Discard)]; self.dialog = Some(Dialog { title: self.l("تعذّر الحفظ", "The script can’t be saved").into(), detail: e.to_string(), buttons: b }) }
            Err(e) => self.tell("تعذّر الحفظ", "The script can’t be saved", &e.to_string()),
        }
    }
    fn autosave(&mut self) {
        self.save_at = None; if !self.dirty || self.mode == Mode::Welcome { return }
        match &self.path {
            // Failing quietly keeps the script marked as unsaved, and it is tried again after the next change.
            Some(p) => if files::write(p, &self.script().encoded()).is_ok() { self.dirty = false; self.redraw = true },
            None => {
                let p = self.recovery.get_or_insert_with(|| { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()); self.data.join("recovery").join(format!("{t}.waraq")) }).clone();
                let _ = std::fs::create_dir_all(p.parent().unwrap()); let _ = files::write(&p, &self.script().encoded());
            }
        }
    }
    fn drop_recovery(&mut self) { if let Some(p) = self.recovery.take() { let _ = std::fs::remove_file(p); } }
    /// The window's own close button. The window goes once `closed` is set.
    pub fn close(&mut self) {
        if self.mode == Mode::Welcome || !self.dirty { self.closed = true; self.out.push(Out::Close); return }
        self.commit_field();
        if self.path.is_some() { self.closing = true; self.save(); return }
        let b = [("حفظ", "Save", Reply::SaveThenClose), ("عدم الحفظ", "Don’t Save", Reply::Discard), ("إلغاء", "Cancel", Reply::Cancel)].map(|(a, e, r)| (self.l(a, e).to_string(), r)).into();
        self.dialog = Some(Dialog { title: self.l("هل تريد حفظ هذا السيناريو؟", "Save this script?").into(), detail: self.l("سيضيع ما كتبته إن لم تحفظه.", "What you wrote is lost if you don’t save it.").into(), buttons: b }); self.redraw = true;
    }
    fn answer(&mut self, r: Reply) {
        self.dialog = None; self.redraw = true;
        match r { Reply::Ok | Reply::Cancel => self.closing = false, Reply::SaveThenClose => { self.closing = true; self.save() } Reply::Discard => { self.drop_recovery(); self.closed = true; self.out.push(Out::Close) } }
    }

    // MARK: time

    /// Marks the script as changed and sets the checks and the autosave going.
    pub fn changed(&mut self) { self.dirty = true; self.redraw = true; self.check_at = Some(self.now + 350); self.save_at = Some(self.now + 2000); self.poke() }
    /// Keeps the caret lit while the writer is busy.
    fn poke(&mut self) { self.blink = true; self.blink_at = self.now + 530; self.still = self.now + 15000 }
    /// Does whatever is due, and says when to come back.
    pub fn tick(&mut self, now: u64) -> Option<u64> {
        self.now = now; self.doc.now = now;
        if self.check_at.is_some_and(|t| t <= now) { self.check_at = None; self.run_check() }
        if self.save_at.is_some_and(|t| t <= now) { self.autosave() }
        if self.prefs_at.is_some_and(|t| t <= now) { self.prefs_at = None; self.out.push(Out::Prefs) }
        let writing = self.active && (self.mode == Mode::Write || self.field.is_some()) && self.doc.is_empty();
        // After a while the caret stays lit, so a window left open costs nothing.
        if writing && now < self.still && self.blink_at <= now { self.blink = !self.blink; self.blink_at = now + 530; self.redraw = true }
        else if writing && now >= self.still && !self.blink { self.blink = true; self.redraw = true }
        let mut next = [self.check_at, self.save_at, self.prefs_at, (writing && now < self.still).then_some(self.blink_at), self.tip.as_ref().filter(|t| t.0 > now).map(|t| t.0)].into_iter().flatten().min();
        if self.tip.as_ref().is_some_and(|t| t.0 <= now && t.0 + 40 > now) { self.redraw = true }
        for s in &mut self.scroll { if (s.to - s.at).abs() > 0.4 { s.at += (s.to - s.at) * 0.38; self.redraw = true; next = Some(now + 12) } else if s.at != s.to { s.at = s.to; self.redraw = true } }
        if let Drag::Select { .. } = self.drag {
            let a = self.scroll[Zone::Page as usize].area; let d = if self.mouse.1 < a.y { self.mouse.1 - a.y } else if self.mouse.1 > a.bottom() { self.mouse.1 - a.bottom() } else { 0. };
            if d != 0. { self.scroll_by(Zone::Page, d.clamp(-60., 60.) * 0.5); self.redraw = true; next = Some(now + 25) }
        }
        next
    }
    pub fn run_check(&mut self) {
        let s = Script { blocks: std::mem::take(&mut self.doc.blocks), ..Default::default() };
        self.check = Check { issues: linter::check(&s), speakers: linter::speakers(&s.blocks, None), overview: Some(linter::overview(&s.blocks)), version: self.doc.version };
        self.doc.blocks = s.blocks; if self.opening.is_none() { self.opening = self.check.overview.as_ref().map(|o| o.words) } self.redraw = true;
    }
    pub fn session_words(&self) -> usize { self.check.overview.as_ref().map_or(0, |o| o.words).saturating_sub(self.opening.unwrap_or(0)) }

    // MARK: commands

    pub fn set_mode(&mut self, m: Mode) { self.commit_field(); self.mode = m; self.suggestions.clear(); self.popup = None; if m != Mode::Write { self.finding = false; self.found.clear() } else { self.want = Some(Want::Caret) } self.redraw = true }
    fn keep_view(&mut self) { self.prefs_at = Some(self.now + 400) }
    pub fn command(&mut self, c: Cmd) {
        use Cmd::*;
        self.redraw = true; self.popup = None; self.tip = None;
        match c {
            New => { self.out.push(Out::New); return } Open => { self.out.push(Out::OpenDialog { import: false }); return } Import => { self.out.push(Out::OpenDialog { import: true }); return }
            Close => return self.close(), Quit => { self.out.push(Out::Quit); return } FullScreen => { self.out.push(Out::FullScreen); return }
            English(e) => { self.prefs.borrow_mut().lang = if e { "en" } else { "ar" }.into(); self.out.push(Out::Prefs); return }
            Appearance(a) => { self.prefs.borrow_mut().appearance = ["system", "light", "dark"][a as usize].into(); self.out.push(Out::Prefs); return }
            _ => {}
        }
        if self.mode == self::Mode::Welcome { return }
        // Commands about letters go to the text box being typed in, if there is one.
        if let Some((_, f)) = &mut self.field { match c {
            Undo | Redo => { f.undo(c == Undo); return self.field_changed() } SelectAll => { f.anchor = 0; f.caret = f.text.len(); return }
            Copy | Cut => { let t = f.selected().to_string(); if t.is_empty() { return } if c == Cut { f.insert("") } self.inner = None; self.out.push(Out::Copy(t)); return self.field_changed() }
            Mark(_) => return, _ => {}
        } }
        let v = self.doc.version; let writing = self.mode == self::Mode::Write;
        match c {
            Save => self.save(), SaveAs => self.ask_save(None), Export(f) => self.ask_save(Some(f)), Print => self.out.push(Out::Print),
            Undo => { self.doc.undo(); self.after_edit(v, false) } Redo => { self.doc.redo(); self.after_edit(v, false) }
            Copy | Cut if writing => {
                let b = self.doc.copied(); if b.is_empty() { return } let t = b.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("\n");
                self.out.push(Out::Copy(t.clone())); self.inner = Some((t, b)); if c == Cut { self.doc.cut_selection(); self.after_edit(v, false) }
            }
            Paste => self.out.push(Out::Paste), SelectAll if writing => { let e = self.doc.last(); self.doc.select(pos(0, 0), e); self.suggestions.clear() }
            Mark(m) if writing => { self.doc.toggle(m); self.after_edit(v, false) } Kind(k) if writing => { self.doc.set_kind(k); self.after_edit(v, false) }
            Find => { if !writing { self.set_mode(self::Mode::Write) } self.finding = true; let q = self.query.clone(); let mut f = Field::new(&q, false); f.anchor = 0; self.field = Some((Id::Find, f)); self.search(0) }
            FindNext => self.search(1), FindBack => self.search(-1), CloseFind => { self.finding = false; self.found.clear(); self.field = None }
            Replace | ReplaceAll => { let f: Vec<_> = if c == ReplaceAll { self.found.clone() } else { self.found.get(self.found_at).copied().into_iter().collect() }; if f.is_empty() { return } let w = self.with.clone(); self.doc.replace(&f, &w); self.after_edit(v, false); self.want = None; self.search(0) }
            Mode(m) => self.set_mode(m),
            Bookmark(0) => { if !writing { self.set_mode(self::Mode::Write) } self.doc.toggle_bookmark(); self.after_edit(v, false) }
            Bookmark(d) => { if !writing { self.set_mode(self::Mode::Write) } if let Some(i) = self.doc.bookmark(d > 0) { self.go(i, false) } }
            Split => { self.split = !self.split; self.focus = false; if !writing { self.set_mode(self::Mode::Write) } self.wide = false; if self.split { let s = self.scroll[Zone::Page as usize].at / self.scale(); self.scroll[Zone::Pane as usize].at = s * self.pane_scale; self.scroll[Zone::Pane as usize].to = s * self.pane_scale; self.scroll[Zone::Pane as usize].max = f32::MAX } }
            Nav | Timeline | White => { { let v = &mut self.prefs.borrow_mut().view; match c { Nav => v.nav = !v.nav, Timeline => v.timeline = !v.timeline, _ => v.white = !v.white } } self.keep_view() }
            Typewriter => { self.typewriter = !self.typewriter; self.want = Some(Want::Caret) }
            Focus => { self.focus = !self.focus; if !writing { self.set_mode(self::Mode::Write) } self.want = Some(Want::Caret) }
            Checker => self.panel = if self.panel == Panel::Checker { Panel::None } else { Panel::Checker }, Stats => self.panel = if self.panel == Panel::Stats { Panel::None } else { Panel::Stats },
            SceneNumbers => { self.doc.settings.scene_numbers ^= true; self.changed() } PageMarks => { self.doc.settings.page_marks ^= true; self.changed() }
            Paper(p) => { self.doc.settings.paper = p; self.changed() } Digits(d) => { self.doc.settings.digits = d; self.changed() }
            FixAll => { let (s, n) = linter::apply_fixes(&Script::of(self.doc.blocks.clone())); if n > 0 { self.doc.set_all(&s.blocks); self.after_edit(v, false); self.want = None } }
            ZoomIn => self.set_zoom((self.shown * 10. + 1.).round() / 10.), ZoomOut => self.set_zoom((self.shown * 10. - 1.).round() / 10.), ZoomReset => self.set_zoom(1.), ZoomFit => self.set_zoom(self.fit_zoom()),
            ShowMenu | KindMenu | CreditMenu => { let w = match c { ShowMenu => Which::Show, KindMenu => Which::Kinds, _ => Which::Credit }; let a = self.hits.iter().rev().find(|h| h.act == Act::Cmd(c)).map_or(Rect::default(), |h| h.r); self.open_popup(w, a) }
            Credit(i) => { self.doc.title.credit = CREDITS[i as usize].into(); self.changed() }
            _ => {}
        }
    }
    fn after_edit(&mut self, was: u64, typed: bool) { self.goal = None; self.poke(); if self.doc.version != was { self.changed() } self.want = Some(Want::Caret); self.suggest(typed && self.doc.version != was) }
    pub fn fit_zoom(&self) -> f32 { let w = self.scroll[Zone::Page as usize].area.w; if w <= 0. { return 1. } (w - 40.) / (self.sheet().width as f32 * 4. / 3.) }
    pub fn set_zoom(&mut self, z: f32) {
        let z = z.clamp(0.5, 3.); let s = &mut self.scroll[Zone::Page as usize]; let mid = s.at + s.area.h / 2.; let k = z / self.shown; let at = (mid * k - s.area.h / 2.).max(0.); s.at = at; s.to = at; s.max = f32::MAX;
        self.zoom = z; self.shown = z; self.wide = z > self.fit_zoom() + 0.01; self.prefs.borrow_mut().view.zoom = z; self.suggestions.clear(); self.keep_view(); self.redraw = true;
    }
    pub fn go(&mut self, i: usize, select: bool) { if self.mode != Mode::Write { self.set_mode(Mode::Write) } let i = i.min(self.doc.blocks.len() - 1); let e = self.doc.end(i); self.doc.select(if select { pos(i, 0) } else { e }, e); self.field = None; self.suggestions.clear(); self.want = Some(Want::Block(i)); self.poke(); self.redraw = true }
    pub fn scroll_by(&mut self, z: Zone, d: f32) { let s = &mut self.scroll[z as usize]; s.to = (s.to + d).clamp(0., s.max); if z == Zone::Page { self.suggestions.clear() } }

    /// Called once the layout is up to date and the page area is known: brings what matters into view.
    pub fn settle(&mut self, l: &mut Letters) {
        if self.finding && self.found_version != self.doc.version { self.refind() }
        let Some(w) = self.want.take() else { return }; let (g, k) = (self.sheet(), self.scale()); let h = self.scroll[Zone::Page as usize].area.h; let pad = self.page_pad();
        let at = self.scroll[Zone::Page as usize].to; let line = standard::LINE as f32 * k;
        let to = match w {
            Want::Block(i) => (self.pages.top(&g, i) as f32 * k + pad - h * 0.25).max(0.),
            Want::Found => { let Some(&(a, _)) = self.found.get(self.found_at) else { return }; let y = self.pages.caret(&self.doc, l, &g, a).1 as f32 * k + pad; if y > at + 40. && y + line < at + h - 40. { at } else { y - h * 0.4 } }
            Want::Caret => { let y = self.pages.caret(&self.doc, l, &g, self.doc.head).1 as f32 * k + pad; if self.typewriter { y + line / 2. - h / 2. } else if y < at + 30. { y - 60. } else if y + line > at + h - 40. { y + line - h + 90. } else { at } }
        };
        let s = &mut self.scroll[Zone::Page as usize]; s.to = to.clamp(0., s.max.max(0.)); if (s.to - s.at).abs() > h * 2. { s.at = s.to } if s.to != s.at { self.redraw = true }
    }
    /// Space above the first sheet. In typewriter mode any line can come to the middle.
    pub fn page_pad(&self) -> f32 { if self.typewriter { self.scroll[Zone::Page as usize].area.h * 0.45 } else { 22. } }

    // MARK: finding

    fn refind(&mut self) { self.found = self.doc.find(&self.query); self.found_version = self.doc.version; self.found_at = self.found_at.min(self.found.len().saturating_sub(1)) }
    fn search(&mut self, step: isize) { self.refind(); let n = self.found.len(); if n > 0 { self.found_at = (self.found_at as isize + step).rem_euclid(n as isize) as usize; self.want = Some(Want::Found) } self.redraw = true }

    // MARK: text boxes

    pub fn field_text(&self, id: &Id) -> String {
        let t = &self.doc.title;
        match id { Id::Find => self.query.clone(), Id::Replace => self.with.clone(), Id::Title => t.title.clone(), Id::Format => t.format.clone(), Id::Writers => self.writers.clone(), Id::Based => t.based_on.clone(), Id::Draft => t.draft.clone(), Id::Date => t.date.clone(), Id::Contact => t.contact.clone(),
            Id::Card(c) => self.doc.blocks.iter().find(|b| b.id.as_ref() == Some(c)).and_then(|b| b.meta.as_ref()).map_or(String::new(), |m| m.synopsis.clone()) }
    }
    fn field_changed(&mut self) {
        let Some((id, f)) = &self.field else { return }; let (id, x) = (id.clone(), f.text.clone()); self.redraw = true; self.poke(); if x == self.field_text(&id) { return } let t = &mut self.doc.title;
        match &id {
            Id::Find => { self.query = x; self.found_at = 0; return self.search(0) } Id::Replace => { self.with = x; return }
            Id::Title => t.title = x, Id::Format => t.format = x, Id::Based => t.based_on = x, Id::Draft => t.draft = x, Id::Date => t.date = x, Id::Contact => t.contact = x,
            Id::Writers => { t.writers = x.split([',', '،']).map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect(); self.writers = x }
            Id::Card(c) => self.doc.set_meta(c, |m| m.synopsis = x),
        }
        self.changed();
    }
    fn commit_field(&mut self) { if self.field.is_some() { self.field_changed(); self.field = None } }
    fn enter_field(&mut self, id: Id, g: &mut Gear, x: f32, y: f32, extend: bool) {
        let Some((_, r, multi, size)) = self.boxes.iter().find(|b| b.0 == id).cloned() else { return };
        if self.field.as_ref().map(|f| &f.0) != Some(&id) { self.commit_field(); let t = self.field_text(&id); self.field = Some((id.clone(), Field::new(&t, multi))) }
        let en = self.en(); let f = &mut self.field.as_mut().unwrap().1; let b = Box::new(&mut g.letters, r, &f.text, multi, en, size);
        let row = if multi { ((y - r.y + f.scroll) / b.gap).max(0.) as usize } else { 0 }; let at = b.hit(&mut g.letters, &f.text, x + if multi { 0. } else { f.scroll }, row); f.go(at, extend); self.poke(); self.redraw = true;
    }
    fn next_field(&mut self, back: bool) {
        let Some((id, _)) = &self.field else { return }; let all: Vec<Id> = self.boxes.iter().map(|b| b.0.clone()).collect(); let Some(i) = all.iter().position(|x| x == id) else { return };
        let n = all[(i + if back { all.len() - 1 } else { 1 }) % all.len()].clone(); self.commit_field(); let multi = self.boxes.iter().find(|b| b.0 == n).unwrap().2; let mut f = Field::new(&self.field_text(&n), multi); f.anchor = 0; self.field = Some((n, f)); self.redraw = true;
    }

    // MARK: suggestions

    fn suggest(&mut self, typed: bool) {
        self.suggestions.clear(); self.pick = None;
        let h = self.doc.head; if !typed || self.mode != Mode::Write || !self.doc.is_empty() || h != self.doc.end(h.block) || !self.active { return }
        self.suggestions = smart::suggest(&self.doc.blocks, h.block, 7); self.pick = (!self.doc.text(h.block).is_empty() && !self.suggestions.is_empty()).then_some(0);
    }
    fn accept(&mut self, i: usize) { let Some(s) = self.suggestions.get(i).cloned() else { return }; let v = self.doc.version; self.doc.accept(&s); self.after_edit(v, !s.finishes || self.doc.kind() != Kind::Action) }

    // MARK: events

    pub fn handle(&mut self, e: Event, g: &mut Gear) {
        self.pages.update(&mut self.doc, &mut g.letters);
        match e {
            Event::Move { x, y } => self.moved(x, y, g), Event::Down { x, y, clicks, mods } => self.down(x, y, clicks, mods, g), Event::Up => self.up(),
            Event::Wheel { dx, dy, ctrl } => {
                if self.dialog.is_some() { return } if ctrl { return self.set_zoom(self.shown * (dy / 400.).exp()) }
                self.popup = None; self.tip = None; let (x, y) = self.mouse; let Some(z) = (0..ZONES).rev().find(|&z| self.scroll[z].area.has(x, y) && (self.scroll[z].max > 0. || z == 0)) else { return };
                if z == Zone::Page as usize && dx != 0. { self.slide -= dx } let z = [Zone::Page, Zone::Pane, Zone::Nav, Zone::Side, Zone::Cards, Zone::Form, Zone::Recent, Zone::Card][z]; self.scroll_by(z, -dy); self.redraw = true;
            }
            Event::Key { key, mods, text } => self.key(key, mods, text, g),
            Event::Text(t) => { self.preedit.clear(); self.type_text(&t) } Event::Preedit(t) => { self.preedit = t; self.redraw = true }
            Event::Focus(on) => { self.active = on; if !on { self.popup = None; self.suggestions.clear(); self.drag = Drag::None } self.poke(); self.redraw = true }
            Event::DragOver(on) => { self.dropping = on; self.redraw = true } Event::Drop(p) => { self.dropping = false; self.redraw = true; self.out.push(Out::OpenPath(p)) }
        }
        self.pages.update(&mut self.doc, &mut g.letters);
    }
    fn type_text(&mut self, t: &str) {
        let t: String = t.chars().filter(|c| *c >= ' ' && *c != '\u{7F}').collect(); if t.is_empty() || self.dialog.is_some() || self.popup.is_some() { return }
        if let Some((_, f)) = &mut self.field { f.insert(&t); return self.field_changed() }
        if self.mode == Mode::Write { let v = self.doc.version; self.doc.insert(&t); self.after_edit(v, true) }
    }
    /// The clipboard's text, once the system has handed it over.
    pub fn paste(&mut self, t: &str) {
        self.redraw = true;
        if let Some((_, f)) = &mut self.field { f.insert(t); return self.field_changed() }
        if self.mode != Mode::Write { return } let v = self.doc.version;
        match &self.inner { Some((own, b)) if own.replace('\r', "") == t.replace('\r', "") => { let b = b.clone(); self.doc.paste(b) } _ => self.doc.paste_text(t) }
        self.after_edit(v, false);
    }
    fn key(&mut self, key: Key, m: Mods, text: Option<String>, g: &mut Gear) {
        self.redraw = true; self.tip = None;
        if let Some(d) = &self.dialog { match key { Key::Enter => { let r = d.buttons[0].1; self.answer(r) } Key::Escape => { let r = d.buttons.iter().map(|b| b.1).find(|r| *r != Reply::SaveThenClose && *r != Reply::Discard).unwrap_or(Reply::Cancel); self.answer(r) } _ => {} } return }
        if self.popup.is_some() && self.popup_key(key) { return }
        if let Some(c) = self.shortcut(key, m) { return self.command(c) }
        if key == Key::F(10) { return self.top(0) }
        let printed = text.filter(|t| (!m.ctrl && !m.alt || m.ctrl && m.alt) && t.chars().all(|c| c >= ' ' && c != '\u{7F}') && !t.is_empty());
        if self.field.is_some() { return self.field_key(key, m, printed, g) }
        if key == Key::Escape { if !self.suggestions.is_empty() { self.suggestions.clear() } else if self.finding { self.command(Cmd::CloseFind) } else if self.focus { self.command(Cmd::Focus) } return }
        if self.mode != Mode::Write { return self.view_key(key) }
        if !self.suggestions.is_empty() && !m.ctrl && !m.alt {
            let n = self.suggestions.len();
            match key {
                Key::Down => { self.pick = Some(self.pick.map_or(0, |p| (p + 1) % n)); return } Key::Up => { self.pick = Some(self.pick.map_or(n - 1, |p| (p + n - 1) % n)); return }
                Key::Enter | Key::Tab if !m.shift => if let Some(p) = self.pick { return self.accept(p) }, _ => {}
            }
        }
        let v = self.doc.version; let geo = self.sheet();
        let d = &mut self.doc; let l = &mut g.letters; let h = d.head;
        let to = match key {
            Key::Enter if m.shift => { d.insert("\n"); return self.after_edit(v, false) } Key::Enter => { d.step(false); return self.after_edit(v, true) }
            Key::Tab if m.shift => { d.set_kind(Kind::Action); return self.after_edit(v, false) } Key::Tab => { d.step(true); return self.after_edit(v, true) }
            Key::Backspace | Key::Delete => { d.delete(key == Key::Backspace, m.ctrl); return self.after_edit(v, true) }
            Key::Left | Key::Right => {
                let left = key == Key::Left;
                if !d.is_empty() && !m.shift { let (a, z) = d.range(); if left { z } else { a } } else if m.ctrl { d.word(h, left) } else { self.pages.sideways(d, l, h, left) }
            }
            Key::Home => if m.ctrl { pos(0, 0) } else { let r = self.pages.row(h); pos(h.block, self.pages.lines(h.block)[r].start) },
            Key::End => if m.ctrl { d.last() } else { let r = self.pages.row(h); let n = self.pages.lines(h.block); let e = n[r].end; if r + 1 < n.len() && n[r + 1].start == e { d.letter(pos(h.block, e), false) } else { pos(h.block, e) } },
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                let x = match self.goal { Some(x) => x, None => self.pages.caret(d, l, &geo, h).0 }; let n = if matches!(key, Key::PageUp | Key::PageDown) { ((self.scroll[0].area.h / (standard::LINE as f32 * self.shown * 4. / 3.)) as usize).max(4) - 3 } else { 1 };
                let down = matches!(key, Key::Down | Key::PageDown); let mut p = h; for _ in 0..n { match self.pages.beside(d, p, down) { Some((b, r)) => p = pos(b, self.pages.lines(b)[r].start), None => { p = if down { d.last() } else { pos(0, 0) }; let a = if m.shift { d.anchor } else { p }; d.select(a, p); self.want = Some(Want::Caret); self.poke(); self.suggestions.clear(); return } } }
                let r = self.pages.row(p); let p = self.pages.nearest(d, l, &geo, p.block, r, x); let a = if m.shift { d.anchor } else { p }; d.select(a, p); self.goal = Some(x); self.want = Some(Want::Caret); self.poke(); self.suggestions.clear(); return;
            }
            _ => { if let Some(t) = printed { self.type_text(&t) } return }
        };
        let a = if m.shift { d.anchor } else { to }; d.select(a, to); self.goal = None; self.want = Some(Want::Caret); self.poke(); self.suggestions.clear();
    }
    /// Keys in the views that have no caret.
    fn view_key(&mut self, key: Key) {
        let z = match self.mode { Mode::Cards => Zone::Cards, Mode::Title => Zone::Form, _ => { if key == Key::Enter { self.out.push(Out::New) } return } }; let h = self.scroll[z as usize].area.h;
        match key { Key::Down => self.scroll_by(z, 60.), Key::Up => self.scroll_by(z, -60.), Key::PageDown => self.scroll_by(z, h * 0.9), Key::PageUp => self.scroll_by(z, -h * 0.9), Key::Home => self.scroll_by(z, f32::MIN), Key::End => self.scroll_by(z, f32::MAX), Key::Tab if self.mode == Mode::Title => { if let Some(b) = self.boxes.first().cloned() { self.field = Some((b.0.clone(), Field::new(&self.field_text(&b.0), b.2))) } } _ => {} }
    }
    fn field_key(&mut self, key: Key, m: Mods, printed: Option<String>, g: &mut Gear) {
        let (id, f) = self.field.as_mut().unwrap(); let id = id.clone(); let en = self.prefs.borrow().en();
        let rtl = reads_rtl(&f.text, !en);
        match key {
            Key::Escape => { let find = matches!(id, Id::Find | Id::Replace); self.commit_field(); if find { self.command(Cmd::CloseFind) } return }
            Key::Tab => return self.next_field(m.shift),
            Key::Enter if id == Id::Find => return self.search(if m.shift { -1 } else { 1 }), Key::Enter if id == Id::Replace => return self.command(Cmd::Replace),
            Key::Enter if f.multi => f.insert("\n"), Key::Enter => return self.next_field(false),
            Key::Backspace | Key::Delete => f.delete(key == Key::Backspace, m.ctrl),
            Key::Left | Key::Right => { let on = (key == Key::Left) == rtl; let r = f.range(); let to = if !r.is_empty() && !m.shift { if on { r.end } else { r.start } } else { f.step(on, m.ctrl) }; f.go(to, m.shift) }
            Key::Home => { let a = f.text[..f.caret].rfind('\n').map_or(0, |i| i + 1); f.go(a, m.shift) } Key::End => { let a = f.text[f.caret..].find('\n').map_or(f.text.len(), |i| i + f.caret); f.go(a, m.shift) }
            Key::Up | Key::Down => if let Some((_, r, multi, size)) = self.boxes.iter().find(|b| b.0 == id).cloned() {
                let b = Box::new(&mut g.letters, r, &f.text, multi, en, size); let (x, row) = b.caret(&mut g.letters, &f.text, f.caret); let to = if key == Key::Up { if row == 0 { 0 } else { b.hit(&mut g.letters, &f.text, x, row - 1) } } else if row + 1 >= b.lines.len() { f.text.len() } else { b.hit(&mut g.letters, &f.text, x, row + 1) }; f.go(to, m.shift)
            },
            _ => match printed { Some(t) => f.insert(&t), None => return },
        }
        self.field_changed(); self.poke();
    }

    // MARK: the pointer

    fn under(&self, x: f32, y: f32) -> Option<&Hit<Act>> { self.hits.iter().rev().find(|h| h.r.has(x, y)) }
    pub fn cursor(&self) -> Cursor { match self.drag { Drag::Select { .. } | Drag::Field(_) => Cursor::Text, Drag::Card { moved: true, .. } => Cursor::Grab, _ => self.under(self.mouse.0, self.mouse.1).map_or(Cursor::Arrow, |h| h.cursor) } }
    /// The letter under a point in the page area.
    fn page_point(&mut self, x: f32, y: f32, g: &mut Gear) -> Pos {
        let (geo, k) = (self.sheet(), self.scale()); let s = self.scroll[Zone::Page as usize]; let left = self.page_left(s.area); let y = y.clamp(s.area.y, s.area.bottom() - 1.);
        self.pages.hit(&self.doc, &mut g.letters, &geo, ((x - left) / k) as f64, ((y - s.area.y + s.at - self.page_pad()) / k) as f64)
    }
    pub fn page_left(&self, a: Rect) -> f32 { let w = self.sheet().width as f32 * self.scale(); if w <= a.w - 20. { a.x + (a.w - w) / 2. } else { let room = (w - a.w) / 2. + 20.; a.x + (a.w - w) / 2. + self.slide.clamp(-room, room) } }
    fn moved(&mut self, x: f32, y: f32, g: &mut Gear) {
        let was = self.under(self.mouse.0, self.mouse.1).map(|h| h.act.clone()); self.mouse = (x, y);
        match self.drag.clone() {
            Drag::Select { by, from } => { let p = self.page_point(x, y, g); let (a, z) = self.grown(p, by); if a < from.0 { self.doc.select(from.1, a) } else { self.doc.select(from.0, if by == 1 { p } else { z.max(from.1) }) } self.redraw = true; return }
            Drag::Field(id) => return self.enter_field(id, g, x, y, true),
            Drag::Thumb(z, grab) => { let s = &mut self.scroll[z as usize]; let h = thumb(s).h; let t = ((y - grab - s.area.y - 2.) / (s.area.h - h - 4.).max(1.)).clamp(0., 1.); s.at = t * s.max; s.to = s.at; self.redraw = true; return }
            Drag::Zoom(r) => return self.slide_zoom(r, x),
            Drag::Card { from, x: a, y: b, moved } => { if moved || (x - a).hypot(y - b) > 5. { self.drag = Drag::Card { from, x: a, y: b, moved: true }; self.redraw = true } return }
            Drag::None => {}
        }
        let h = self.under(x, y); let act = h.map(|h| h.act.clone()); if act == was { return }
        let tip = h.and_then(|h| h.tip.clone().map(|t| (t, h.r))); self.redraw = true;
        // Menus follow the pointer: along the bar once one is open, and into lists within lists.
        if let Some(p) = &mut self.popup { match act { Some(Act::Top(i)) if matches!(p.which, Which::Top(j) if j != i) => return self.top(i), Some(Act::Item(i)) => { p.at = Some(i); p.sub = (!p.items[i].sub.is_empty()).then_some(i); p.sub_at = None } Some(Act::Sub(i)) => p.sub_at = Some(i), _ => {} } return }
        if let Some(Act::Suggest(i)) = act { self.pick = Some(i) }
        self.tip = tip.map(|(t, r)| (self.now + 550, t, r));
    }
    fn grown(&self, p: Pos, by: u8) -> (Pos, Pos) { match by { 1 => (p, p), 2 => self.doc.word_at(p), _ => (pos(p.block, 0), self.doc.end(p.block)) } }
    fn slide_zoom(&mut self, r: Rect, x: f32) { let t = ((x - r.x) / r.w).clamp(0., 1.); let t = if self.en() { t } else { 1. - t }; self.set_zoom(((0.5 + t * 2.5) * 100.).round() / 100.) }
    fn down(&mut self, x: f32, y: f32, clicks: u8, m: Mods, g: &mut Gear) {
        self.mouse = (x, y); self.tip = None; self.redraw = true; self.poke();
        let Some((act, r)) = self.under(x, y).map(|h| (h.act.clone(), h.r)) else { self.popup = None; self.commit_field(); return };
        if self.popup.is_some() && !matches!(act, Act::Item(_) | Act::Sub(_) | Act::Nothing) { let was = self.popup.take(); if let (Some(p), Act::Top(i)) = (&was, &act) { if p.which == Which::Top(*i) { return } } if !matches!(act, Act::Top(_)) { return } }
        if !matches!(act, Act::Field(_) | Act::Cmd(Cmd::FindNext | Cmd::FindBack | Cmd::Replace | Cmd::ReplaceAll | Cmd::CreditMenu) | Act::Thumb(_) | Act::Answer(_) | Act::Nothing | Act::Team(_)) { self.commit_field() }
        match act {
            Act::Nothing => {} Act::Cmd(c) => self.command(c), Act::Scene(i) => if let Some(b) = self.pages.scenes.get(i).map(|s| s.block) { self.go(b, false) },
            Act::Issue(i) => if let Some(b) = self.check.issues.get(i).map(|i| i.block) { self.go(b, true) },
            Act::Fix(i) => if self.check.version == self.doc.version { if let Some((b, t)) = self.check.issues.get(i).and_then(|i| i.fix.clone().map(|f| (i.block, f))) { let v = self.doc.version; self.doc.set_text(b, &t); self.after_edit(v, false); self.want = None; self.check_at = Some(self.now) } },
            Act::Top(i) => self.top(i), Act::Item(i) => self.choose(i, None), Act::Sub(i) => { let s = self.popup.as_ref().and_then(|p| p.sub); if let Some(s) = s { self.choose(s, Some(i)) } }
            Act::Field(id) => { self.enter_field(id.clone(), g, x, y, m.shift); if let Some((_, f)) = &mut self.field { if clicks == 2 { let a = f.step(false, true); f.anchor = a; f.caret = a; let z = f.step(true, true); f.go(z, true) } else if clicks > 2 { f.anchor = 0; f.caret = f.text.len() } } if clicks < 2 { self.drag = Drag::Field(id) } }
            Act::Page => {
                self.suggestions.clear(); self.goal = None; let p = self.page_point(x, y, g); let by = clicks.clamp(1, 3);
                if m.shift && clicks == 1 { let a = self.doc.anchor; self.doc.select(a, p); self.drag = Drag::Select { by: 1, from: (a, a) } } else { let (a, z) = self.grown(p, by); self.doc.select(a, z); self.drag = Drag::Select { by, from: (a, z) } }
            }
            Act::Pane => { let (geo, s) = (self.sheet(), self.scroll[Zone::Pane as usize]); let y = ((y - s.area.y + s.at - 22.) / self.pane_scale) as f64 + self.pages.page_top(&geo, 0); let p = self.pages.hit(&self.doc, &mut g.letters, &geo, geo.width / 2., y); self.go(p.block, false) }
            Act::Thumb(z) => { let t = thumb(&self.scroll[z as usize]); self.drag = Drag::Thumb(z, if t.has(x, y) { y - t.y } else { t.h / 2. }); self.moved(x, y, g) }
            Act::Card(i) => if clicks == 2 { self.command_scene(i) } else { self.drag = Drag::Card { from: i, x, y, moved: false } },
            Act::Dot(i, c) => if let Some(id) = self.pages.scenes.get(i).and_then(|s| self.doc.blocks[s.block].id.clone()) { self.doc.set_meta(&id, |m| m.color = c); self.changed() },
            Act::Team(t) => { self.doc.title.writers_are_team = t; self.changed() } Act::Suggest(i) => self.accept(i),
            Act::Answer(i) => if let Some(r) = self.dialog.as_ref().and_then(|d| d.buttons.get(i)).map(|b| b.1) { self.answer(r) },
            Act::Zoom => { self.drag = Drag::Zoom(r.inset(6., 0.)); self.slide_zoom(r.inset(6., 0.), x) }
            Act::Recent(i) => { let p = self.prefs.borrow().recent.get(i).cloned(); if let Some(p) = p { self.out.push(Out::OpenPath(p)) } }
        }
    }
    fn command_scene(&mut self, i: usize) { if let Some(s) = self.pages.scenes.get(i) { let b = s.block; self.go(b, false) } }
    fn up(&mut self) {
        let d = std::mem::replace(&mut self.drag, Drag::None); self.redraw = true;
        if let Drag::Card { from, moved: true, .. } = d { if let Some(Act::Card(to)) = self.under(self.mouse.0, self.mouse.1).map(|h| h.act.clone()) { self.move_scene(from, to) } }
    }
    /// Drops one scene on another. A scene dropped on a later one goes after it.
    pub fn move_scene(&mut self, from: usize, onto: usize) { if from == onto { return } let mut s = Script::of(self.doc.blocks.clone()); s.move_scene(from, if from < onto { onto + 1 } else { onto }); self.doc.replace_all_blocks(s.blocks); self.changed() }

    // MARK: menus

    fn top(&mut self, i: usize) { let a = self.hits.iter().find(|h| h.act == Act::Top(i)).map_or(Rect::default(), |h| h.r); self.open_popup(Which::Top(i), a) }
    fn open_popup(&mut self, which: Which, anchor: Rect) {
        let c = |s: &App, ar: &str, en: &str, cmd, on| Item { label: s.l(ar, en).into(), cmd: Some(cmd), on, ..Default::default() }; let v = self.prefs.borrow().view.clone();
        let items = match which {
            Which::Top(i) => self.menus().swap_remove(i).1,
            Which::Show => vec![c(self, "قائمة المشاهد", "Scene list", Cmd::Nav, v.nav), c(self, "الخط الزمني", "Timeline", Cmd::Timeline, v.timeline), c(self, "ترقيم المشاهد", "Scene numbers", Cmd::SceneNumbers, self.doc.settings.scene_numbers), c(self, "ورق أبيض دائمًا", "Always white paper", Cmd::White, v.white)],
            Which::Kinds => Kind::ALL.iter().map(|&k| c(self, k.arabic(), k.english(), Cmd::Kind(k), k == self.doc.kind())).collect(),
            Which::Credit => CREDITS.iter().enumerate().map(|(i, t)| c(self, t, t, Cmd::Credit(i as u8), *t == self.doc.title.credit)).collect(),
        };
        self.suggestions.clear(); self.popup = Some(Popup { which, anchor, items, at: None, sub: None, sub_at: None }); self.redraw = true;
    }
    fn choose(&mut self, i: usize, sub: Option<usize>) {
        let Some(p) = &mut self.popup else { return }; let it = &p.items[i];
        if sub.is_none() && !it.sub.is_empty() { p.sub = Some(i); return }
        if let Some(c) = sub.map_or(it.cmd, |s| it.sub[s].cmd) { self.command(c) }
    }
    fn popup_key(&mut self, key: Key) -> bool {
        let en = self.en(); let Some(p) = &mut self.popup else { return false }; let n = p.items.len(); let step = |at: Option<usize>, n: usize, d: usize| Some(at.map_or(if d == 1 { 0 } else { n - 1 }, |a| (a + d) % n));
        let (on, back) = if en { (Key::Right, Key::Left) } else { (Key::Left, Key::Right) };
        if let (Some(s), Some(_)) = (p.sub, p.sub_at) {
            let m = p.items[s].sub.len();
            match key { Key::Down => p.sub_at = step(p.sub_at, m, 1), Key::Up => p.sub_at = step(p.sub_at, m, m - 1), Key::Enter => { let t = p.sub_at; self.choose(s, t) } k if k == back || k == Key::Escape => { p.sub_at = None } _ => {} }
            return true;
        }
        match key {
            Key::Escape => self.popup = None, Key::Down => { p.at = step(p.at, n, 1); p.sub = None } Key::Up => { p.at = step(p.at, n, n - 1); p.sub = None }
            Key::Enter => if let Some(a) = p.at { if p.items[a].sub.is_empty() { self.choose(a, None) } else { p.sub = Some(a); p.sub_at = Some(0) } },
            k if k == on || k == back => match (p.at, p.which) { (Some(a), _) if k == on && !p.items[a].sub.is_empty() => { p.sub = Some(a); p.sub_at = Some(0) } (_, Which::Top(i)) => self.top((i + if k == on { 1 } else { 3 }) % 4), _ => {} },
            _ => {}
        }
        true
    }
    fn shortcut(&self, key: Key, m: Mods) -> Option<Cmd> {
        let k = match key { Key::Char(c) => c.to_ascii_uppercase().to_string(), Key::F(n) => format!("F{n}"), _ => return None };
        let s = format!("{}{}{}{k}", if m.ctrl { "Ctrl+" } else { "" }, if m.alt { "Alt+" } else { "" }, if m.shift { "Shift+" } else { "" });
        if !m.ctrl && !matches!(key, Key::F(_)) { return None }
        if s == "Ctrl+Shift+Z" { return Some(Cmd::Redo) } if s == "Ctrl+Shift+=" { return Some(Cmd::ZoomIn) }
        fn look(i: &[Item], s: &str) -> Option<Cmd> { i.iter().find_map(|i| if i.key == s { i.cmd } else { look(&i.sub, s) }) }
        self.menus().iter().find_map(|x| look(&x.1, &s))
    }
    pub fn menus(&self) -> Vec<(String, Vec<Item>)> {
        use Cmd::*;
        let c = |ar: &str, en: &str, cmd, key| Item { label: self.l(ar, en).into(), key, cmd: Some(cmd), ..Default::default() }; let r = |i: Item| Item { ruled: true, ..i }; let on = |i: Item, on| Item { on, ..i };
        let sub = |ar: &str, en: &str, sub| Item { label: self.l(ar, en).into(), sub, ..Default::default() }; let (s, p) = (&self.doc.settings, self.prefs.borrow()); let v = &p.view;
        const KEYS: [&str; 8] = ["Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7", "Ctrl+8"];
        let mut script: Vec<Item> = self::Kind::ALL.iter().zip(KEYS).map(|(&k, key)| c(k.arabic(), k.english(), Kind(k), key)).collect();
        script.extend([
            r(c("صفحة العنوان", "Title Page", Mode(self::Mode::Title), "Ctrl+T")), on(c("ترقيم المشاهد", "Scene Numbers", SceneNumbers, ""), s.scene_numbers), on(c("«يتبع» و«تابع» بين الصفحات", "Mark Speeches That Cross Pages", PageMarks, ""), s.page_marks),
            sub("حجم الورق", "Paper Size", vec![on(c("ليتر", "US Letter", Paper(self::Paper::Letter), ""), s.paper == self::Paper::Letter), on(c("A4", "A4", Paper(self::Paper::A4), ""), s.paper == self::Paper::A4)]),
            sub("الأرقام", "Numerals", vec![on(c("١ ٢ ٣", "١ ٢ ٣", Digits(self::Digits::Arabic), ""), s.digits == self::Digits::Arabic), on(c("1 2 3", "1 2 3", Digits(self::Digits::Latin), ""), s.digits == self::Digits::Latin)]),
            r(c("وضع علامة أو إزالتها", "Add or Remove Bookmark", Bookmark(0), "Ctrl+F2")), c("العلامة التالية", "Next Bookmark", Bookmark(1), "F2"), c("العلامة السابقة", "Previous Bookmark", Bookmark(-1), "Shift+F2"),
            r(c("المدقق", "Checker", Checker, "Ctrl+K")), c("تصحيح الكل", "Fix All", FixAll, "Ctrl+Shift+K"), c("الإحصاءات", "Statistics", Stats, "Ctrl+Alt+U"),
        ]);
        vec![
            (self.l("ملف", "File").into(), vec![
                c("سيناريو جديد", "New Script", New, "Ctrl+N"), c("فتح…", "Open…", Open, "Ctrl+O"), c("استيراد…", "Import…", Import, "Ctrl+Shift+I"), r(c("حفظ", "Save", Save, "Ctrl+S")), c("حفظ باسم…", "Save As…", SaveAs, "Ctrl+Shift+S"),
                r(sub("تصدير", "Export", vec![c("PDF…", "PDF…", Export(Format::Pdf), "Ctrl+E"), c("وورد…", "Word…", Export(Format::Docx), ""), c("فاينل درافت…", "Final Draft…", Export(Format::Fdx), ""), c("فاونتن…", "Fountain…", Export(Format::Fountain), "")])),
                c("طباعة…", "Print…", Print, "Ctrl+P"), r(c("إغلاق", "Close", Close, "Ctrl+W")), c("خروج", "Exit", Quit, "Ctrl+Q")]),
            (self.l("تحرير", "Edit").into(), vec![
                c("تراجع", "Undo", Undo, "Ctrl+Z"), c("إعادة", "Redo", Redo, "Ctrl+Y"), r(c("قص", "Cut", Cut, "Ctrl+X")), c("نسخ", "Copy", Copy, "Ctrl+C"), c("لصق", "Paste", Paste, "Ctrl+V"), c("تحديد الكل", "Select All", SelectAll, "Ctrl+A"),
                r(c("أسود عريض", "Bold", Mark(crate::doc::Mark::Bold), "Ctrl+B")), c("تحته خط", "Underline", Mark(crate::doc::Mark::Underline), "Ctrl+U"), c("يتوسطه خط", "Strikethrough", Mark(crate::doc::Mark::Strike), "Ctrl+Shift+X"), r(c("بحث واستبدال…", "Find and Replace…", Find, "Ctrl+F"))]),
            (self.l("السيناريو", "Script").into(), script),
            (self.l("عرض", "View").into(), vec![
                on(c("الكتابة", "Write", Mode(self::Mode::Write), "Ctrl+Alt+1"), self.mode == self::Mode::Write), on(c("البطاقات", "Cards", Mode(self::Mode::Cards), "Ctrl+Alt+2"), self.mode == self::Mode::Cards),
                r(on(c("تقسيم الشاشة", "Split View", Split, "Ctrl+\\"), self.split)), on(c("قائمة المشاهد", "Scene List", Nav, "Ctrl+L"), v.nav), on(c("الخط الزمني", "Timeline", Timeline, "Ctrl+Alt+L"), v.timeline), on(c("وضع الآلة الكاتبة", "Typewriter Mode", Typewriter, "Ctrl+Alt+T"), self.typewriter), on(c("وضع التركيز", "Focus Mode", Focus, "Ctrl+Shift+D"), self.focus), on(c("ورق أبيض دائمًا", "Always White Paper", White, ""), v.white),
                r(c("تكبير", "Zoom In", ZoomIn, "Ctrl+=")), c("تصغير", "Zoom Out", ZoomOut, "Ctrl+-"), c("الحجم المعتاد", "Normal Size", ZoomReset, "Ctrl+0"), c("ملء العرض", "Fit Width", ZoomFit, "Ctrl+9"),
                r(sub("المظهر", "Appearance", [("حسب النظام", "Match System", "system"), ("فاتح", "Light", "light"), ("داكن", "Dark", "dark")].iter().enumerate().map(|(i, x)| on(c(x.0, x.1, Appearance(i as u8), ""), p.appearance == x.2)).collect())),
                sub("اللغة", "Language", vec![on(c("العربية", "العربية", English(false), ""), !p.en()), on(c("English", "English", English(true), ""), p.en())]), c("ملء الشاشة", "Full Screen", FullScreen, "F11")]),
        ]
    }
    /// Shrinks the page to fit beside open panels, unless the writer chose a size larger than the window.
    pub fn fit(&mut self) {
        let z = if self.wide { self.zoom } else { self.zoom.min(self.fit_zoom()).max(0.5) }; if (z - self.shown).abs() < 0.002 { return }
        let s = &mut self.scroll[Zone::Page as usize]; let k = z / self.shown; s.at *= k; s.to *= k; self.shown = z;
    }
}
/// The handle of a scroll bar, at the edge of its area.
pub fn thumb(s: &Scroll) -> Rect { let h = (s.area.h * s.area.h / (s.area.h + s.max)).max(34.).min(s.area.h - 4.); rect(s.area.right() - 10., s.area.y + 2. + (s.area.h - h - 4.) * (s.at / s.max.max(1.)).clamp(0., 1.), 8., h) }
