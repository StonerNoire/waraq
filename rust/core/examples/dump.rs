//! Prints everything the engine thinks of a file, in the same words as the Swift engine's own tool, so the two can be compared.
use waraq_core::{flow, linter, paginator, smart, standard, text, Block, Digits, ImportError, Script};

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('\n', "\\n") }
fn show(s: &Script) {
    let p = &s.title_page; let team = p.writers_are_team.to_string(); let w = p.writers.join(";");
    println!("TITLE {}", [&p.title, &p.format, &p.credit, &w, &team, &p.based_on, &p.draft, &p.date, &p.contact].map(|x| esc(x)).join("|"));
    println!("SET {} {} {} {}", format!("{:?}", s.settings.paper).to_lowercase(), format!("{:?}", s.settings.digits).to_lowercase(), s.settings.scene_numbers, s.settings.page_marks);
    for b in &s.blocks {
        let e: Vec<String> = b.emphasis.iter().map(|e| format!("{}+{}{}{}{}", e.start, e.length, if e.bold { "b" } else { "" }, if e.underline { "u" } else { "" }, if e.strike { "s" } else { "" })).collect();
        println!("B {} {} [{}] {} {} {}", b.kind.id(), esc(&b.text), e.join(","), if b.bookmark { "mark" } else { "-" }, b.meta.as_ref().map_or("-".into(), |m| format!("{}:{}", m.color, esc(&m.synopsis))), b.id.as_deref().unwrap_or("-"));
    }
}
fn think(s: &Script) {
    let b = &s.blocks; let dash = |x: Option<&String>| x.map_or("-".into(), |x| esc(x));
    for i in linter::check(s) { println!("ISSUE {} {} {} {} {} {}", i.rule, i.severity as u8, i.block, i.ar, i.en, dash(i.fix.as_ref())) }
    let (f, n) = linter::apply_fixes(s); println!("FIXED {n}"); for x in &f.blocks { println!("F {}", esc(&x.text)) }
    let o = linter::overview(b); println!("OVER {} {} {} {} {} {} {} {} {}", o.scenes, o.interior, o.exterior, o.day, o.night, o.other_time, o.words, o.dialogue, o.action);
    for c in linter::speakers(b, None) { println!("WHO {} {} {} {}", c.name, c.speeches, c.words, c.scenes) }
    for l in linter::locations(b, None) { println!("PLACE {l}") }
    for marks in [true, false] { for k in [38, 11] {
        let c: Vec<usize> = b.iter().map(|b| b.text.split('\n').map(|l| ((l.chars().count() + k - 1) / k).max(1)).sum()).collect();
        let pages = paginator::paginate(b, &c, marks);
        for p in &pages { println!("PAGE {} {} {}", p.more.map_or("-".into(), |y| format!("{y:.3}")), dash(p.cue.as_ref()), p.fragments.iter().map(|f| format!("{}:{}-{}@{:.3}", f.block, f.from, f.to, f.y)).collect::<Vec<_>>().join(" ")) }
        for x in paginator::spans(b, &pages) { println!("SPAN {:.3} {:.3} {} {}", x.start, x.length, x.eighths, paginator::eighths_label(x.eighths, Digits::Arabic)) }
    } }
    for i in 0..b.len() {
        let g: Vec<&str> = unicode_segmentation::UnicodeSegmentation::graphemes(b[i].text.as_str(), true).collect();
        for cut in [g.len(), 0, 1, g.len() / 2] {
            let mut c: Vec<Block> = b.clone(); c[i].text = g[..cut.min(g.len())].concat();
            println!("SUG {i} {cut} {}", smart::suggest(&c, i, 7).iter().map(|s| format!("{}>{}>{}", esc(&s.label), esc(&s.text), s.finishes)).collect::<Vec<_>>().join("|"));
        }
        let t = &b[i].text;
        if let Some(h) = text::Heading::parse(t) { println!("HEAD {i} {} {} {} {}", esc(&h.prefix), esc(&h.location), esc(&h.time), esc(&h.standard())) }
        let c = text::Cue::new(t);
        println!("CUE {i} {} {} {} {} {} {} {} {}", esc(&c.name), c.extensions.iter().map(|x| esc(x)).collect::<Vec<_>>().join(";"), flow::should_continue(b, i), text::is_transition(t), text::is_shot(t), text::is_end(t), flow::detect(t, b[i].kind).map_or("-", |k| k.id()), text::key(t) == text::key(&text::key(t)));
    }
    for l in standard::title_lines(&s.title_page) { println!("TL {} {} {:?} {} {} {:?}", esc(&l.text), l.face.name(), l.size, l.bold, l.center, l.before) }
    let n = s.scenes().len();
    if n > 1 { let mut m = s.clone(); m.move_scene(0, n); println!("MOVE {}", m.blocks.iter().map(|b| esc(&unicode_segmentation::UnicodeSegmentation::graphemes(b.text.as_str(), true).take(6).collect::<String>())).collect::<Vec<_>>().join("|")) }
}
fn read(f: &str) -> Result<Script, ImportError> {
    let d = std::fs::read(f).map_err(|_| ImportError::Unreadable)?;
    if f.ends_with(".waraq") { return Script::decode(&d) }
    waraq_core::import::read(&d, f.rsplit('.').next().unwrap())
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let mode = a[0].as_str();
    for f in &a[1..] {
        println!("FILE {}", f.rsplit('/').next().unwrap());
        match read(f) {
            Err(e) => println!("ERROR {}", e.name()),
            Ok(s) => {
                show(&s);
                if mode != "read" { think(&s) }
                if mode == "fmt" {
                    use waraq_core::import::{fdx, fountain, word, word_export};
                    let again = |r: Result<Script, ImportError>| match r { Ok(s) => show(&s), Err(_) => println!("ERROR") };
                    println!("FOUNTAIN {}", esc(&fountain::write(&s))); println!("AGAIN fountain"); show(&fountain::parse(&fountain::write(&s)));
                    println!("FDX {}", esc(&String::from_utf8_lossy(&fdx::write(&s)))); println!("AGAIN fdx"); again(fdx::read(&fdx::write(&s)));
                    println!("AGAIN docx"); again(word::read(&word_export::write(&s)));
                }
            }
        }
    }
}
