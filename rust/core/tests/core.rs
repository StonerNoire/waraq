//! The same checks as the Mac engine's, so the two can't drift apart.
use std::path::Path;
use waraq_core::{digits, emphasis::Emphasis, flow::{self, Step}, import::{self, fdx, fountain, word, word_export}, linter::{self, Severity}, paginator, smart, text::{self, Cue, Heading}, Block, Digits, ImportError, Kind::{self, *}, Script};

fn b(k: Kind, t: &str) -> Block { Block::new(k, t) }
fn kinds(s: &Script) -> Vec<Kind> { s.blocks.iter().map(|b| b.kind).collect() }
fn texts(s: &Script) -> Vec<&str> { s.blocks.iter().map(|b| b.text.as_str()).collect() }
fn fixture(n: &str) -> Vec<u8> { std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Tests/WaraqCoreTests/Fixtures").join(n)).unwrap() }
fn dice() -> impl FnMut(usize) -> usize { let mut x = 7u64; move |n| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n.max(1) as u64) as usize } }

#[test] fn headings_and_cues() {
    for v in ["داخلي. مكتب سامي - نهار", "داخلي - مكتب سامي - نهار", "داخلي / مكتب سامي / نهار", "نهار داخلي / مكتب سامي", "مشهد 1 - نهار / داخلي - مكتب سامي", "مشهد (١) داخلي - مكتب سامي - نهار", "INT. مكتب سامي - DAY"] { assert_eq!(Heading::parse(v).unwrap().standard(), "داخلي. مكتب سامي - نهار", "{v}") }
    assert_eq!(Heading::parse("داخلي/خارجي. سيارة - ليل").unwrap().prefix, "داخلي/خارجي"); assert_eq!(Heading::parse("خارجي. شارع - المعادي - ليل").unwrap().location, "شارع - المعادي"); assert_eq!(Heading::parse("خارجي. محطة القطار - الموعد").unwrap().time, "الموعد");
    for v in ["منال تجلس", "ليل طويل يمر", "interior of a house"] { assert!(Heading::parse(v).is_none(), "{v}") }
    assert_eq!(Cue::new("منال (تابع) (V.O.)").text(), "منال (تعليق صوتي) (تابع)"); assert_eq!(Cue::new("منال").continued(true).text(), "منال (تابع)"); assert_eq!(text::key("الضَّابطُ الأوّل"), text::key("الضابط الاول"));
}
#[test] fn checker() {
    let s = Script::of(vec![b(Scene, "داخلي - بيت - ليل"), b(Action, "منال (30) تجلس, وحدها."), b(Character, "منال"), b(Dialogue, "من هناك?"), b(Action, "صمت."), b(Character, "منالٌ"), b(Parenthetical, "بخوف"), b(Dialogue, "من؟"), b(Character, "منال (تابع)"), b(Dialogue, "رد!")]);
    let f = linter::apply_fixes(&s).0; assert_eq!(texts(&f), ["داخلي. بيت - ليل", "منال (30) تجلس، وحدها.", "منال", "من هناك؟", "صمت.", "منال (تابع)", "(بخوف)", "من؟", "منال (تابع)", "رد!"]); assert!(linter::check(&f).iter().all(|i| i.fix.is_none()));
    let bad = Script::of(vec![b(Scene, "غرفة"), b(Dialogue, "كلام"), b(Character, "هاني")]); assert_eq!(linter::check(&bad).iter().filter(|i| i.severity == Severity::Error).count(), 3); assert!(linter::punctuation("Hello, world?").is_none()); assert!(linter::punctuation("الساعة 1,500").is_none());
}
#[test] fn pages() {
    for n in 1..=40 { let mut v = vec![b(Action, "س"); n]; v.extend([b(Scene, "داخلي. بيت - ليل"), b(Action, "ص"), b(Character, "منال"), b(Dialogue, "ق")]); for p in paginator::paginate(&v, &vec![1; v.len()], true) { let k = v[p.fragments.last().unwrap().block].kind; assert!(k != Scene && k != Character, "n={n}") } }
    // Every line appears once, in order, and no page overflows.
    let mut r = dice(); for _ in 0..400 {
        let (mut v, mut n) = (vec![], vec![]); for _ in 0..60 { match r(5) { 0 => { v.push(b(Scene, "داخلي. بيت - ليل")); n.push(1) } 1 | 2 => { v.push(b(Action, "س")); n.push(1 + r(9)) } _ => { v.push(b(Character, "منال")); n.push(1); v.push(b(Dialogue, "ق")); n.push(1 + r(70)) } } }
        let p = paginator::paginate(&v, &n, true); let (mut block, mut line) = (0, 0); for f in p.iter().flat_map(|p| &p.fragments) { if line == n[block] { block += 1; line = 0 } assert_eq!((f.block, f.from), (block, line)); assert!(f.to > f.from); line = f.to } assert_eq!((block, line), (v.len() - 1, *n.last().unwrap())); for q in &p { assert!(q.end() <= waraq_core::standard::sheet(waraq_core::Paper::A4).height, "{}", q.end()) }
    }
    assert_eq!(paginator::paginate(&[], &[], true).len(), 1); assert_eq!(digits("12.", Digits::Arabic), "١٢."); assert_eq!(paginator::eighths_label(11, Digits::Latin), "1 3/8");
}
#[test] fn plain_word_script() {
    let s = word::read_plain_text("مشهد 1\nمشهد 2 - ليل / داخلي - شقة أحمد\nأحمد يدخل الشقة.\nأحمد: حد هنا؟\nمنى: أنا.\nأحمد: (بغضب) ليه؟\nقطع\nخارجي - الشارع - نهار\nزحمة.\nالنهاية");
    assert_eq!(kinds(&s).iter().filter(|k| **k == Scene).count(), 2); assert!(s.blocks.contains(&b(Character, "أحمد"))); assert!(s.blocks.contains(&b(Transition, "قطع"))); assert_eq!(s.blocks.last().unwrap().kind, Centered);
}
#[test] fn hekaya_markup() {
    let s = fountain::parse("العنوان: آخر أيام الصيف\nسيناريو: سمير عبدالحميد\nمسودة: المسودة الأولى\n\nداخلي - قهوة بلدي - نهار #١#\n\n= ملخص\n\nسمير قاعد.\n\n@سمير\n(لنفسه)\nكل يوم.\n\nسمير\nنفس المنظر.\n\n- قطع -\n\n>النهاية<\n");
    assert_eq!(s.title_page.title, "آخر أيام الصيف"); assert_eq!(s.title_page.writers, ["سمير عبدالحميد"]); assert_eq!(kinds(&s), [Scene, Action, Character, Parenthetical, Dialogue, Character, Dialogue, Transition, Centered]); assert_eq!(s.blocks[0].text, "داخلي. قهوة بلدي - نهار"); assert_eq!(s.blocks[0].meta.as_ref().unwrap().synopsis, "ملخص");
}
#[test] fn moving_scenes() {
    let mut s = Script::of(vec![b(Transition, "ظهور تدريجي:"), b(Scene, "أ"), b(Action, "1"), b(Scene, "ب"), b(Action, "2"), b(Scene, "ج"), b(Action, "3"), b(Transition, "اختفاء تدريجي."), b(Centered, "النهاية")]);
    s.move_scene(2, 0); assert_eq!(texts(&s), ["ظهور تدريجي:", "ج", "3", "أ", "1", "ب", "2", "اختفاء تدريجي.", "النهاية"]); s.move_scene(0, 3); assert_eq!(texts(&s), ["ظهور تدريجي:", "أ", "1", "ب", "2", "ج", "3", "اختفاء تدريجي.", "النهاية"]);
}
#[test] fn pdf_from_waraq_and_from_a_word_processor() {
    let want = Script::decode(&fixture("sample.waraq")).unwrap(); for n in ["sample.pdf", "sample-word.pdf"] { let got = import::read(&fixture(n), "pdf").unwrap(); assert_eq!(texts(&got), texts(&want), "{n}"); assert_eq!(kinds(&got), kinds(&want), "{n}"); assert_eq!(got.title_page.title, want.title_page.title); assert_eq!(got.title_page.writers, want.title_page.writers) }
}
#[test] fn encodings() {
    let t = "داخلي. غرفة - ليل\r\n\r\nضوء خافت.\r\n\r\nمنال\r\n(هامسة)\r\nمن هناك؟\r\n\r\nفريد\r\nأنا، يا منال.\r\n"; let want = word::read_plain_text(t); assert_eq!(kinds(&want), [Scene, Action, Character, Parenthetical, Dialogue, Character, Dialogue]);
    let le: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect(); let be: Vec<u8> = t.encode_utf16().flat_map(u16::to_be_bytes).collect(); for (n, d) in [("mark", [&[0xEF, 0xBB, 0xBF], t.as_bytes()].concat()), ("little", [&[0xFF, 0xFE], &le[..]].concat()), ("big", [&[0xFE, 0xFF], &be[..]].concat()), ("no mark", le.clone())] { assert_eq!(import::read(&d, "txt").unwrap().blocks, want.blocks, "{n}") }
    let old = [0xE3, 0xE4, 0xC7, 0xE1, 0x3A, 0x20, 0xE1, 0xC7, 0x2E, 0x0A].repeat(2); assert_eq!(import::read(&old, "txt").unwrap().blocks, [b(Character, "منال"), b(Dialogue, "لا."), b(Character, "منال"), b(Dialogue, "لا.")]);
}
#[test] fn wrong_files_say_why() {
    let why = |d: &[u8], e: &str| import::read(d, e).err(); let mut ole = vec![0xD0, 0xCF, 0x11, 0xE0]; ole.extend([0; 600]); let pdf = fixture("sample.pdf"); let locked = [&ole[..], &"EncryptedPackage".bytes().flat_map(|c| [c, 0]).collect::<Vec<_>>()].concat();
    assert_eq!(why(b"", "docx"), Some(ImportError::Empty)); assert_eq!(why(b"  \n", "txt"), Some(ImportError::Empty)); assert_eq!(why(&ole, "docx"), Some(ImportError::OldWord)); assert_eq!(why(&locked, "docx"), Some(ImportError::Locked)); assert_eq!(why(b"{\\rtf1}", "rtf"), Some(ImportError::OldWord)); assert_eq!(why(&[0; 300], "txt"), Some(ImportError::Unreadable)); assert_eq!(why(&pdf[..pdf.len() / 2], "pdf"), Some(ImportError::Damaged));
    assert_eq!(why(b"<!DOCTYPE a [<!ENTITY b \"c\">]><FinalDraft>&b;</FinalDraft>", "fdx"), Some(ImportError::Unreadable)); assert_eq!(why(&pdf, "docx"), None);
}
#[test] fn damaged_files_never_crash() {
    let s = Script::decode(&fixture("sample.waraq")).unwrap(); let mut r = dice(); for (e, d) in [("docx", word_export::write(&s)), ("fdx", fdx::write(&s)), ("fountain", fountain::write(&s).into_bytes()), ("pdf", fixture("sample.pdf")), ("waraq", s.encoded())] { for _ in 0..200 { let mut d = d.clone(); for _ in 0..1 + r(8) { if r(3) == 0 { let i = r(d.len()); let j = (i + 1 + r(90)).min(d.len()); d.drain(i..j); } else { let i = r(d.len()); d[i] = r(256) as u8 } } if let Ok(s) = if e == "waraq" { Script::decode(&d).map_err(|_| ImportError::Damaged) } else { import::read(&d, e) } { linter::check(&s); word_export::write(&s); } } }
}
#[test] fn exports_reopen_unchanged() {
    let s = Script::decode(&fixture("sample.waraq")).unwrap(); for (e, d) in [("docx", word_export::write(&s)), ("fdx", fdx::write(&s)), ("fountain", fountain::write(&s).into_bytes())] { let t = import::read(&d, e).unwrap(); assert_eq!(texts(&t), texts(&s), "{e}"); assert_eq!(kinds(&t), kinds(&s), "{e}") }
    let s = Script::of(vec![b(Dialogue, "سطر\u{B}آخر\u{1}")]); assert_eq!(Script::decode(&s.encoded()).unwrap().blocks[0].text, "سطر\nآخر"); for (e, d) in [("docx", word_export::write(&s)), ("fdx", fdx::write(&s))] { assert!(import::read(&d, e).is_ok(), "{e}") }
    let t = "تمشي سعر * الكيلو * ٢ / ٣ و_هكذا_ \\"; let mut e = b(Action, "تمشي 🎬 ببطء"); e.emphasis = vec![Emphasis { start: 5, length: 2, bold: true, ..Default::default() }]; let r = fountain::parse(&fountain::write(&Script::of(vec![b(Action, t), e]))); assert_eq!(texts(&r), [t, "تمشي 🎬 ببطء"]); assert_eq!(r.blocks[1].emphasis[0].length, 2);
}
/// Files made to be slow must not freeze the app.
#[test] fn hostile_files_finish() {
    let t = std::time::Instant::now(); for s in ["داخلي ".to_string() + &" - ".repeat(200_000), "**ا** ".repeat(60_000), "(".repeat(300_000), "منال: ".repeat(100_000), "- ".repeat(300_000) + "ليل"] { for e in ["txt", "fountain"] { if let Ok(s) = import::read(s.as_bytes(), e) { linter::check(&s); } } } if !cfg!(debug_assertions) { assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed()) }
}
#[test] fn flow_and_suggestions() {
    assert_eq!(flow::on_return(Character, false), Step::New(Dialogue)); assert_eq!(flow::on_tab(Action, true), Step::Convert(Character)); assert_eq!(flow::detect("داخلي.", Action), Some(Scene)); assert_eq!(flow::detect("داخلي", Action), None);
    let v = vec![b(Scene, "داخلي. مكتب سامي - ليل"), b(Character, "منال"), b(Dialogue, "أ"), b(Character, "هاني"), b(Dialogue, "ب"), b(Character, "")]; assert_eq!(smart::suggest(&v, 5, 7).iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["منال", "هاني"]);
    for (k, t, want) in [(Scene, "خا", "خارجي. "), (Scene, "داخلي. مك", "داخلي. مكتب سامي - "), (Scene, "داخلي. مكتب سامي - ن", "داخلي. مكتب سامي - نهار"), (Character, "هاني (خ", "هاني (خارج الكادر)")] { let mut v = v.clone(); v.push(b(k, t)); assert_eq!(smart::suggest(&v, 6, 7)[0].text, want) } let mut v = v.clone(); v.push(b(Character, "هاني")); assert!(smart::suggest(&v, 6, 7).is_empty());
}
