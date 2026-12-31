//! Drives the app the way a writer would: keys and clicks in, the drawn window and saved files out.
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc, time::Instant};
use waraq_app::{app::*, doc::pos, files::Prefs, pdf};
use waraq_core::{import, Block, Kind, Paper};

struct Desk { a: App, g: Gear, now: u64, px: Vec<u32>, w: usize, h: usize, clip: String, dir: PathBuf }
fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("waraq-test-{}-{n}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
fn fixture(n: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Tests/WaraqCoreTests/Fixtures").join(n) }
impl Desk {
    fn new(n: &str) -> Desk { let dir = folder(n); let a = App::new(Rc::new(RefCell::new(Prefs::default())), dir.clone()); let (w, h) = (1360, 880); let mut d = Desk { a, g: Gear::default(), now: 0, px: vec![0; w * h], w, h, clip: String::new(), dir }; d.rest(80); d }
    fn script(n: &str) -> Desk { let mut d = Desk::new(n); d.a.start_blank(); d.rest(400); d }
    fn draw(&mut self) { self.a.redraw = false; self.a.draw(&mut self.px, self.w, self.h, 1., &mut self.g, None) }
    fn rest(&mut self, ms: u64) { for _ in 0..ms.div_ceil(40) { self.now += 40; self.a.tick(self.now); self.a.out.retain(|o| !matches!(o, Out::Caret(_))); let out = std::mem::take(&mut self.a.out); for o in out { match o { Out::Copy(t) => self.clip = t, Out::Paste => { let t = self.clip.clone(); self.a.paste(&t) } _ => {} } } self.draw(); } }
    fn send(&mut self, e: Event) { self.a.handle(e, &mut self.g); self.rest(1) }
    fn press(&mut self, key: Key, mods: Mods) { self.send(Event::Key { key, mods, text: None }) }
    fn key(&mut self, k: Key) { self.press(k, Mods::default()) }
    fn keys(&mut self, k: &[Key]) { for k in k { self.key(*k) } }
    fn ctrl(&mut self, c: char) { self.press(Key::Char(c), Mods { ctrl: true, ..Default::default() }) }
    fn typed(&mut self, t: &str) { for c in t.chars() { self.a.handle(Event::Key { key: Key::Other, mods: Mods::default(), text: Some(c.to_string()) }, &mut self.g); } self.rest(1) }
    fn click(&mut self, f: impl Fn(&Act) -> bool) { self.draw(); let r = self.a.hits.iter().rev().find(|h| f(&h.act)).unwrap_or_else(|| panic!("nothing to click")).r; let (x, y) = (r.cx(), r.cy()); self.a.handle(Event::Move { x, y }, &mut self.g); self.a.handle(Event::Down { x, y, clicks: 1, mods: Mods::default() }, &mut self.g); self.a.handle(Event::Up, &mut self.g); self.rest(1) }
    fn blocks(&self) -> Vec<(Kind, String)> { plain(&self.a.doc.blocks) }
    fn last(&self) -> (Kind, String) { self.blocks().pop().unwrap() }
    fn put(&mut self, i: usize, t: &str) { self.a.doc.set_text(i, t); self.a.changed(); self.rest(1) }
    fn pdf(&mut self) -> Vec<u8> { self.a.pages.update(&mut self.a.doc, &mut self.g.letters); pdf::write(&self.a.doc, &mut self.a.pages, &mut self.g.letters) }
}
fn plain(b: &[Block]) -> Vec<(Kind, String)> { b.iter().map(|b| (b.kind, b.text.clone())).collect() }
fn same(a: &[(Kind, String)], b: &[(Kind, String)]) {
    // Shadda and the vowel over it may be stored in either order; it is the same text.
    let n = |t: &str| { let mut c: Vec<char> = t.chars().collect(); for i in 1..c.len() { if c[i] == '\u{651}' && ('\u{64B}'..='\u{650}').contains(&c[i - 1]) { c.swap(i, i - 1) } } c.into_iter().collect::<String>() };
    for (i, (x, y)) in a.iter().zip(b).enumerate() { assert_eq!((x.0, n(&x.1)), (y.0, n(&y.1)), "block {i}") } assert_eq!(a.len(), b.len()) }
fn page(d: &mut Desk) {
    use Key::*; d.typed("داخلى/ مكتب"); d.keys(&[Escape, Enter]); d.typed("ليل"); d.keys(&[Escape, Enter]); d.typed("منال تجلس وحدها."); d.keys(&[Tab, Escape]); d.typed("منال"); d.keys(&[Escape, Tab]); d.typed("هامسة"); d.keys(&[End, Escape, Enter]);
    d.typed("من هناك؟"); d.key(Enter); d.typed("صمت."); d.keys(&[Tab, Escape]); d.typed("منال"); d.keys(&[Escape, Enter]); d.typed("رد عليّ.");
}

#[test] fn a_new_script_and_a_page_with_return_and_tab_only() {
    let mut d = Desk::new("page"); d.click(|a| *a == Act::Cmd(Cmd::New)); d.a.start_blank(); d.rest(100); assert_eq!(d.blocks(), [(Kind::Transition, "ظهور تدريجي:".into()), (Kind::Scene, String::new())]); assert_eq!(d.a.doc.kind(), Kind::Scene); page(&mut d);
    let want: Vec<(Kind, String)> = [(Kind::Scene, "داخلي. مكتب - ليل"), (Kind::Action, "منال تجلس وحدها."), (Kind::Character, "منال"), (Kind::Parenthetical, "(هامسة)"), (Kind::Dialogue, "من هناك؟"), (Kind::Action, "صمت."), (Kind::Character, "منال (تابع)"), (Kind::Dialogue, "رد عليّ.")].map(|(k, t)| (k, t.to_string())).into(); assert_eq!(d.blocks()[1..], want[..]);
    // A suggestion finishes a name.
    d.keys(&[Key::Enter, Key::Tab]); d.typed("من"); assert!(!d.a.suggestions.is_empty()); d.key(Key::Enter); let b = d.blocks(); assert!(b[b.len() - 2].1.starts_with("منال"), "{b:?}"); assert_eq!(d.last().0, Kind::Dialogue);
    // «خارجي.» in an action line starts a scene.
    d.key(Key::Enter); assert_eq!(d.a.doc.kind(), Kind::Action); d.typed("خارجي."); assert_eq!(d.a.doc.kind(), Kind::Scene); d.key(Key::Escape); d.typed(" شارع - نهار"); d.keys(&[Key::Escape, Key::Enter]); assert_eq!(d.a.pages.scenes.len(), 2);
    // Undo and redo.
    let was = d.blocks(); d.typed("مطر غزير"); d.ctrl('Z'); assert_eq!(d.blocks(), was); d.ctrl('Y'); assert_eq!(d.last().1, "مطر غزير");
    // Bold and underline.
    d.press(Key::Home, Mods { shift: true, ..Default::default() }); d.ctrl('B'); d.ctrl('U'); let e = &d.a.doc.blocks.last().unwrap().emphasis; assert_eq!(e.len(), 1); assert!((e[0].start, e[0].length, e[0].bold, e[0].underline, e[0].strike) == (0, 8, true, true, false)); d.ctrl('U'); assert!(!d.a.doc.blocks.last().unwrap().emphasis[0].underline);
}
#[test] fn copy_cut_paste_and_selection() {
    let mut d = Desk::script("copy"); page(&mut d); let was = d.blocks(); d.ctrl('A'); d.ctrl('C'); assert!(d.clip.contains("من هناك؟")); d.ctrl('X'); assert_eq!(d.blocks().len(), 1); d.ctrl('V'); assert_eq!(d.blocks(), was); d.ctrl('Z'); d.ctrl('Z'); assert_eq!(d.blocks(), was);
    d.ctrl('A'); d.typed("ا"); assert_eq!(d.blocks().len(), 1); d.ctrl('Z'); assert_eq!(d.blocks(), was);
}
#[test] fn a_long_speech_breaks_across_pages_with_its_labels() {
    let mut d = Desk::script("long"); page(&mut d); d.keys(&[Key::Enter, Key::Tab, Key::Escape]); d.typed("فريد"); d.keys(&[Key::Escape, Key::Enter]); d.a.paste(&"كلام طويل يتكرر بلا نهاية. ".repeat(70)); d.rest(300);
    let p = &d.a.pages.pages; assert!(p.len() > 1 && p[0].more.is_some()); let c = p[1].cue.as_ref().unwrap(); assert!(c.contains("فريد") && c.contains("تابع"));
    // The caret on every line goes back to that line when clicked.
    let g = d.a.sheet(); let b = d.a.doc.index(); for i in 0..d.a.pages.lines(b).len() { let r = d.a.pages.lines(b)[i].clone(); let at = pos(b, (r.start + r.end) / 2); let at = pos(b, (at.at..).find(|i| d.a.doc.text(b).is_char_boundary(*i)).unwrap()); let (x, y) = d.a.pages.caret(&d.a.doc, &mut d.g.letters, &g, at); let back = d.a.pages.hit(&d.a.doc, &mut d.g.letters, &g, x, y + 10.); assert_eq!(back, at, "line {i}"); }
}
#[test] fn split_bookmarks_checker_find_cards_title() {
    let mut d = Desk::script("tools"); page(&mut d); d.keys(&[Key::Enter]); d.typed("خارجي. شارع - نهار"); d.keys(&[Key::Escape, Key::Enter]); d.typed("مطر.");
    d.a.command(Cmd::Split); d.rest(80); assert!(d.a.hits.iter().any(|h| h.act == Act::Pane)); d.click(|a| *a == Act::Pane); d.a.command(Cmd::Split); d.rest(80);
    d.a.go(2, false); d.a.command(Cmd::Bookmark(0)); d.a.go(5, false); d.a.command(Cmd::Bookmark(0)); d.a.command(Cmd::Bookmark(1)); assert_eq!(d.a.doc.index(), 2); d.a.command(Cmd::Bookmark(-1)); assert_eq!(d.a.doc.index(), 5);
    d.keys(&[Key::Home, Key::Left, Key::Left, Key::Enter]); let marks = |d: &Desk| d.a.doc.blocks.iter().enumerate().filter(|b| b.1.bookmark).map(|b| b.0).collect::<Vec<_>>(); assert_eq!(marks(&d).len(), 2); d.ctrl('Z'); assert_eq!(marks(&d), [2, 5]);
    d.put(2, "منال  تجلس وحدها, صامتة."); d.a.command(Cmd::Checker); d.rest(700); assert!(!d.a.check.issues.is_empty()); d.a.command(Cmd::FixAll); assert_eq!(d.blocks()[2].1, "منال تجلس وحدها، صامتة.");
    d.put(2, "أحمد يقف. احمد يجلس."); d.a.command(Cmd::Find); d.rest(40); d.typed("احمد"); assert_eq!(d.a.found.len(), 2); d.click(|a| *a == Act::Field(Id::Replace)); d.typed("كريم"); d.click(|a| *a == Act::Cmd(Cmd::ReplaceAll)); assert_eq!(d.blocks()[2].1, "كريم يقف. كريم يجلس."); d.key(Key::Escape); assert!(!d.a.finding);
    // Cards: a note, a colour, then dragging one card onto the other moves the scene with both.
    d.a.command(Cmd::Mode(Mode::Cards)); d.rest(80); d.a.hits.iter().for_each(|_| {}); let id = d.a.doc.blocks[d.a.pages.scenes[1].block].id.clone().unwrap(); d.click(|a| *a == Act::Field(Id::Card(id.clone()))); d.typed("مطاردة"); d.click(|a| *a == Act::Dot(1, 2)); d.draw();
    let at = |d: &Desk, i| { let r = d.a.hits.iter().find(|h| h.act == Act::Card(i)).unwrap().r; (r.cx(), r.y + 14.) }; let ((x, y), (tx, ty)) = (at(&d, 1), at(&d, 0)); for e in [Event::Move { x, y }, Event::Down { x, y, clicks: 1, mods: Mods::default() }, Event::Move { x: tx, y: ty }, Event::Up] { d.send(e) }
    let s: Vec<&Block> = d.a.doc.blocks.iter().filter(|b| b.kind == Kind::Scene).collect(); assert_eq!(s[0].text, "خارجي. شارع - نهار"); let m = s[0].meta.as_ref().unwrap(); assert_eq!((m.synopsis.as_str(), m.color), ("مطاردة", 2));
    d.a.command(Cmd::Mode(Mode::Title)); d.rest(80); d.click(|a| *a == Act::Field(Id::Title)); d.typed("المطر"); d.click(|a| *a == Act::Field(Id::Writers)); d.typed("سارة علي، فريد حسن"); d.a.command(Cmd::Mode(Mode::Write)); d.rest(80); assert_eq!(d.a.doc.title.title, "المطر"); assert_eq!(d.a.doc.title.writers, ["سارة علي", "فريد حسن"]); assert_eq!(d.a.pages.lead, 1);
}
#[test] fn save_autosave_and_every_format_reopens_unchanged() {
    let mut d = Desk::script("save"); page(&mut d); d.a.doc.title.title = "المطر".into(); d.a.doc.title.writers = vec!["سارة علي".into()]; let f = d.dir.join("المطر.waraq"); d.a.save_to(Some(f.clone()), None, &mut d.g); assert!(!d.a.dirty); d.put(0, "اختفاء تدريجي:"); assert!(d.a.dirty); d.rest(3000); assert!(!d.a.dirty); assert!(std::fs::read_to_string(&f).unwrap().contains("اختفاء تدريجي")); let saved = d.blocks();
    let mut e = Desk::new("save2"); assert!(e.a.open(&f)); assert_eq!(e.blocks(), saved);
    for x in [Format::Pdf, Format::Docx, Format::Fdx, Format::Fountain] { let f = d.dir.join(format!("out.{}", x.ext())); d.a.save_to(Some(f.clone()), Some(x), &mut d.g); let mut e = Desk::new(&format!("save-{}", x.ext())); assert!(e.a.open(&f), "{}: {:?}", x.ext(), e.a.dialog.map(|d| d.detail)); assert_eq!(e.blocks(), saved, "{}", x.ext()); assert_eq!(e.a.doc.title.title, "المطر", "{}", x.ext()); }
}
#[test] fn damaged_files_are_refused_and_left_alone() {
    let mut d = Desk::new("broken"); let f = d.dir.join("broken.waraq"); std::fs::write(&f, "{\"version\":1,\"blo").unwrap(); assert!(!d.a.open(&f)); assert!(d.a.dialog.is_some()); assert!(d.a.mode == Mode::Welcome); d.rest(3000); assert_eq!(std::fs::read_to_string(&f).unwrap(), "{\"version\":1,\"blo");
    d.click(|a| *a == Act::Answer(0)); let f = d.dir.join("a.docx"); std::fs::write(&f, [0xD0, 0xCF, 0x11, 0xE0, 0, 0]).unwrap(); assert!(!d.a.open(&f)); assert!(d.a.dialog.take().unwrap().detail.contains("doc")); let f = d.dir.join("b.pdf"); std::fs::write(&f, "%PDF-1.4 nothing").unwrap(); assert!(!d.a.open(&f)); d.a.dialog = None; assert!(d.a.open(&fixture("sample-word.pdf"))); assert_eq!(d.blocks()[1].0, Kind::Scene);
}
#[test] fn unsaved_work_comes_back_after_a_crash() {
    let mut d = Desk::script("crash"); d.typed("داخلي. قبو - ليل"); d.rest(3000); let f: Vec<PathBuf> = std::fs::read_dir(d.dir.join("recovery")).unwrap().map(|f| f.unwrap().path()).collect(); assert_eq!(f.len(), 1); let mut e = App::new(Rc::new(RefCell::new(Prefs::default())), d.dir.clone()); assert!(e.recover(f[0].clone())); assert_eq!(e.doc.blocks[1].text, "داخلي. قبو - ليل"); assert!(e.dirty);
    // Closing asks first, and saying no throws the copy away.
    d.a.close(); assert!(d.a.dialog.is_some() && !d.a.closed); d.rest(1); let i = d.a.dialog.as_ref().unwrap().buttons.iter().position(|b| matches!(b.1, Reply::Discard)).unwrap(); d.click(|a| *a == Act::Answer(i)); assert!(d.a.closed); assert_eq!(std::fs::read_dir(d.dir.join("recovery")).unwrap().count(), 0);
}
#[test] fn typing_stays_fast_in_a_long_script() {
    let mut d = Desk::script("fast"); let mut one = vec![Block::new(Kind::Scene, "داخلي. مكتب - ليل"), Block::new(Kind::Action, "وصف طويل للمكان يملأ أكثر من سطر واحد حتى نقيس السرعة بشكل صحيح ومقنع.")]; for _ in 0..6 { one.push(Block::new(Kind::Character, "منال")); one.push(Block::new(Kind::Dialogue, "جملة حوار متوسطة الطول تمتد على سطرين تقريبًا في الصفحة المطبوعة.")) }
    d.a.doc.replace_all_blocks((0..230).flat_map(|_| one.clone()).collect()); d.a.go(1601, false); d.rest(400); let mut t = vec![]; for i in 0..60 { let a = Instant::now(); d.a.handle(Event::Key { key: Key::Other, mods: Mods::default(), text: Some(["ك", "ل", "م", "ة", " "][i % 5].into()) }, &mut d.g); d.now += 16; d.a.tick(d.now); d.draw(); t.push(a.elapsed()) }
    t.sort(); println!("{} pages, median {:?}, worst {:?}", d.a.pages.pages.len(), t[30], t[59]); assert!(d.a.pages.pages.len() > 100); if !cfg!(debug_assertions) { assert!(t[30].as_millis() < 16, "{:?}", t[30]) }
}
#[test] fn the_reference_breaks_into_the_same_lines_and_pages_as_in_word() {
    let f = fixture("reference.docx"); if !f.exists() { return } let mut d = Desk::new("ref"); assert!(d.a.open(&f)); d.rest(80); let want: Vec<usize> = serde_json::from_slice(&std::fs::read(fixture("reference-lines.json")).unwrap()).unwrap(); let got: Vec<usize> = (0..d.a.doc.blocks.len()).map(|i| d.a.pages.lines(i).len()).collect(); assert_eq!(got, want); assert_eq!(d.a.pages.pages.len(), 18);
    let was = d.blocks(); let p = d.pdf(); let back = import::read(&p, "pdf").unwrap(); same(&plain(&back.blocks), &was);
}
/// Letter sheets, English digits, scene numbers and mixed text go through PDF unharmed.
#[test] fn pdf_keeps_hard_text() {
    let mut d = Desk::script("hard"); d.a.doc.settings.paper = Paper::Letter; d.a.doc.settings.scene_numbers = true; d.a.doc.replace_all_blocks([(Kind::Scene, "داخلي. مقهى Costa - نهار"), (Kind::Action, "تفتح منال البريد: رقم 12 من أصل ٣٤، والعنوان (شارع 9) كما هو."), (Kind::Character, "الدكتور لؤي"), (Kind::Dialogue, "لا إله إلا الله. قُلْتُ لكِ: لأنّ الآن أفضل!"), (Kind::Action, "على الشاشة: Final Draft 13 ثم صمت.")].into_iter().map(|(k, t)| Block::new(k, t)).collect()); d.rest(80);
    let was = d.blocks(); let p = d.pdf(); std::fs::write(d.dir.join("hard.pdf"), &p).unwrap(); same(&plain(&import::read(&p, "pdf").unwrap().blocks), &was);
}
/// Thousands of random keys, clicks and commands: nothing may panic, and the script must stay whole.
#[test] fn random_use() {
    let hands: Vec<_> = (0..4u64).map(|h| std::thread::spawn(move || {
        let (mut d, mut s) = (Desk::script(&format!("random{h}")), 77 + h * 1009 + std::env::var("SEED").ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 7919); let mut r = move |n: usize| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s % n as u64) as usize }; if h % 2 == 1 { let f = d.dir.join("copy.waraq"); std::fs::copy(fixture("sample.waraq"), &f).unwrap(); assert!(d.a.open(&f)); } d.w = 900 + r(500); d.h = 500 + r(400); d.px = vec![0; d.w * d.h];
        let words = ["منال", "داخلي. بيت - ليل", " ", "،", "(", "a b", "بُكْرَةً", "لا", "🎬👨‍👩‍👧", "قطع إلى:", "12:30", "خارجي.", "\u{200f}", "ـ", "كلام طويل يستمر حتى يملأ السطر ثم ينتقل إلى الذي يليه. "]; let all = [Key::Enter, Key::Tab, Key::Escape, Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Backspace, Key::Delete, Key::F(2), Key::F(10), Key::F(11)];
        let start = Instant::now(); let mut n = 0; while start.elapsed().as_secs() < std::env::var("RANDOM").ok().and_then(|s| s.parse().ok()).unwrap_or(8) {
            n += 1; let m = Mods { ctrl: r(4) == 0, shift: r(3) == 0, alt: r(8) == 0 };
            match r(12) {
                0..=3 => { let w = words[r(words.len())]; for c in w.chars() { d.a.handle(Event::Key { key: Key::Other, mods: Mods::default(), text: Some(c.to_string()) }, &mut d.g) } } 4..=6 => { let k = all[r(all.len())]; d.a.handle(Event::Key { key: k, mods: m, text: None }, &mut d.g) }
                7 => { let c = (b'A' + r(26) as u8) as char; if c != 'Q' && c != 'W' && c != 'P' { d.a.handle(Event::Key { key: Key::Char(c), mods: Mods { ctrl: true, shift: r(3) == 0, alt: r(6) == 0 }, text: None }, &mut d.g) } }
                8..=10 => { let (x, y) = (r(d.w) as f32, r(d.h) as f32); d.a.handle(Event::Move { x, y }, &mut d.g); d.a.handle(Event::Down { x, y, clicks: 1 + r(3) as u8, mods: m }, &mut d.g); if r(3) == 0 { d.a.handle(Event::Move { x: r(d.w) as f32, y: r(d.h) as f32 }, &mut d.g); d.rest(40) } d.a.handle(Event::Up, &mut d.g) }
                _ => match r(4) { 0 => d.a.handle(Event::Wheel { dx: r(200) as f32 - 100., dy: r(2000) as f32 - 1000., ctrl: m.ctrl }, &mut d.g), 1 => d.a.handle(Event::Preedit(if r(2) == 0 { "に".into() } else { String::new() }), &mut d.g), 2 => d.a.handle(Event::Focus(r(2) == 0), &mut d.g), _ => { let c = [Cmd::Mode(Mode::Cards), Cmd::Mode(Mode::Title), Cmd::Mode(Mode::Write), Cmd::FixAll, Cmd::Split, Cmd::Focus, Cmd::Typewriter][r(7)].clone(); d.a.command(c) } },
            }
            d.rest(1); let doc = &d.a.doc; assert!(!doc.blocks.is_empty()); for p in [doc.anchor, doc.head] { assert!(p.block < doc.blocks.len() && doc.text(p.block).is_char_boundary(p.at), "{p:?}") } for b in &doc.blocks { let n = waraq_core::utf16_len(&b.text) as i64; let mut at = 0; for e in &b.emphasis { assert!(e.start >= at && e.length > 0 && e.end() <= n, "{:?} in {:?}", e, b.text); at = e.end() } }
            if d.a.mode == Mode::Welcome || d.a.closed { d.a.closed = false; d.a.start_blank() }
            if n % 150 == 0 { let s = d.a.script(); assert_eq!(waraq_core::Script::decode(&s.encoded()).unwrap().blocks, s.blocks); let was = d.blocks(); let mut u = 0; while d.a.doc.can_undo() && u < 300 { d.a.doc.undo(); u += 1 } for _ in 0..u { d.a.doc.redo(); } assert_eq!(d.blocks(), was, "undo then redo"); let p = d.pdf(); assert!(p.len() > 500) }
        } println!("{n} steps, {} blocks", d.a.doc.blocks.len());
    })).collect(); for h in hands { h.join().unwrap() }
}
/// Left alone, the app may only blink its caret: anything more drains a laptop.
#[test] fn rests_when_left_alone() {
    let mut d = Desk::script("rest"); page(&mut d); for m in [Mode::Write, Mode::Cards, Mode::Title] { d.a.command(Cmd::Mode(m)); d.rest(6000); let end = d.now + 10_000; let (mut woke, mut drew) = (0, 0); while d.now < end { let next = d.a.tick(d.now); woke += 1; if d.a.redraw { drew += 1; d.draw(); assert!(!d.a.redraw, "drawing asks for more drawing") } d.now = next.unwrap_or(end).max(d.now + 1) } println!("woke {woke}, drew {drew}"); assert!(woke < 50 && drew < 30, "{woke} {drew}") }
}
