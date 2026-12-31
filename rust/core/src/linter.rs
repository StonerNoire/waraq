//! Checks a script against the standard. Never edits; it proposes. Also what the script is made of.
use crate::text::{self, day_part, trim_set, Cue, DayPart, Heading};
use crate::{flow, Block, Kind, Script};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity { Error, Warning, Note }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub rule: &'static str, pub severity: Severity, pub block: usize, pub ar: String, pub en: String,
    /// The corrected text for the block, when the fix is certain.
    pub fix: Option<String>,
}

pub fn check(script: &Script) -> Vec<Issue> {
    use Severity::*;
    let b = &script.blocks;
    let mut out: Vec<Issue> = vec![];
    let mut add = |rule, severity, block, ar: String, en: String, fix| out.push(Issue { rule, severity, block, ar, en, fix });
    // The most common spelling of each name wins.
    let mut spellings: HashMap<String, BTreeMap<String, usize>> = HashMap::new();
    for x in b.iter().filter(|x| x.kind == Kind::Character) {
        let n = Cue::new(&x.text).name;
        if !n.is_empty() { *spellings.entry(text::key(&n)).or_default().entry(n).or_default() += 1 }
    }
    let preferred = |name: &str| -> String {
        let Some(s) = spellings.get(&text::key(name)) else { return name.into() };
        let most = *s.values().max().unwrap();
        s.iter().find(|x| *x.1 == most).unwrap().0.clone()
    };
    let (mut described, mut met) = (String::new(), HashSet::new());
    for (i, x) in b.iter().enumerate() {
        let t = x.text.trim_matches(|c: char| c.is_whitespace() || c == '\u{200B}');
        if t.is_empty() { continue }
        match x.kind {
            Kind::Scene => {
                if let Some(h) = Heading::parse(t) {
                    if h.location.is_empty() { add("headingLocation", Error, i, "عنوان المشهد بلا مكان".into(), "Scene heading has no location".into(), None) }
                    if h.time.is_empty() { add("headingTime", Error, i, "عنوان المشهد بلا وقت: أضف «- نهار» أو «- ليل»".into(), "Scene heading has no time of day".into(), None) }
                    else if !h.has_standard_time() { add("unknownTime", Note, i, format!("«{}» ليس وقتًا معياريًا. فريق الإنتاج يحتاج نهارًا أو ليلًا للجدولة", h.time), format!("“{}” isn't a standard time. Production schedules by day or night", h.time), None) }
                    let s = h.standard();
                    if !h.location.is_empty() && !h.time.is_empty() && s != t { add("headingForm", Warning, i, format!("الصيغة المعيارية: {s}"), format!("Standard form: {s}"), Some(s)) }
                } else { add("headingPrefix", Error, i, "يبدأ عنوان المشهد بكلمة «داخلي» أو «خارجي»".into(), "A scene heading starts with داخلي or خارجي".into(), None) }
                if b.get(i + 1).map_or(true, |n| n.kind == Kind::Scene) { add("unusedHeading", Warning, i, "مشهد بلا محتوى".into(), "Scene has nothing in it".into(), None) }
            }
            Kind::Character => {
                let c = Cue::new(t); let name = preferred(&c.name);
                if !b.get(i + 1).is_some_and(|n| matches!(n.kind, Kind::Dialogue | Kind::Parenthetical)) { add("emptyCue", Error, i, "اسم شخصية بلا حوار بعده".into(), "Character cue with no dialogue after it".into(), None) }
                if name != c.name {
                    add("nameSpelling", Warning, i, format!("كُتب الاسم «{name}» في مواضع أخرى"), format!("This name is spelled “{name}” elsewhere"), Some(Cue { name: name.clone(), extensions: c.extensions.clone() }.text()))
                } else {
                    let want = flow::should_continue(b, i);
                    if want && !c.is_continued() { add("missingContinued", Warning, i, "الشخصية نفسها تواصل الكلام: أضف «(تابع)»".into(), "Same character keeps speaking: add (تابع)".into(), Some(c.clone().continued(true).text())) }
                    else if !want && c.is_continued() { add("staleContinued", Warning, i, "«(تابع)» زائدة: المتكلم السابق في المشهد شخصية أخرى".into(), "(تابع) isn't needed: someone else spoke last in this scene".into(), Some(c.clone().continued(false).text())) }
                    else if c.text() != t { add("extensionTerm", Warning, i, format!("الصيغة المعيارية: {}", c.text()), format!("Standard form: {}", c.text()), Some(c.text())) }
                }
                let k = text::key(&c.name); let has = |x: &str| c.extensions.iter().any(|e| e == x);
                if !k.is_empty() && met.insert(k.clone()) && !described.contains(&k) && !has(text::VOICE_OVER) && !has(text::OFF_SCREEN) {
                    add("notIntroduced", Note, i, format!("تتكلم «{}» قبل أن يقدّمها الوصف. قدّمها باسمها وعمرها عند ظهورها", c.name), format!("“{}” speaks before the action introduces them by name and age", c.name), None)
                }
            }
            Kind::Dialogue | Kind::Parenthetical => {
                if i == 0 || !b[i - 1].kind.is_speech() { add("orphanSpeech", Error, i, "حوار بلا اسم شخصية فوقه".into(), "Dialogue with no character cue above it".into(), None) }
                if x.kind == Kind::Parenthetical {
                    if !(t.starts_with('(') && t.ends_with(')')) { add("parenthesisForm", Warning, i, "توضع إشارة الأداء بين قوسين".into(), "A parenthetical goes in parentheses".into(), Some(format!("({})", trim_set(t, "() ")))) }
                    if text::words(t) > 6 { add("longParenthetical", Note, i, "إشارة أداء طويلة. انقلها إلى الوصف".into(), "Long parenthetical. Move it to action".into(), None) }
                }
            }
            Kind::Action => {
                described.push(' '); described.push_str(&text::key(t));
                // About four lines at the standard width.
                if t.len() > 330 && text::count(t) > 330 { add("longAction", Note, i, "فقرة وصف أطول من أربعة أسطر. قسّمها".into(), "Action runs past four lines. Split it".into(), None) }
            }
            _ => {}
        }
        if let Some(f) = punctuation(t) { add("latinPunctuation", Warning, i, "علامات ترقيم لاتينية في نص عربي".into(), "Latin punctuation in Arabic text".into(), Some(f)) }
        else if t.contains("  ") {
            let mut f = String::new(); for c in t.chars() { if c != ' ' || !f.ends_with(' ') { f.push(c) } }
            add("doubleSpace", Note, i, "مسافات متكررة".into(), "Repeated spaces".into(), Some(f))
        }
    }
    let mut real = (0..b.len()).filter(|&i| !b[i].text.chars().all(|c| c.is_whitespace() || c == '\u{200B}'));
    if let Some(f) = real.next() {
        if script.scenes().len() > 1 {
            let l = real.last().unwrap_or(f);
            if b[f].kind != Kind::Transition { add("opening", Note, f, "يُفتتح السيناريو عادة بـ«ظهور تدريجي:»".into(), "Scripts usually open with ظهور تدريجي:".into(), None) }
            if !(b[l].kind == Kind::Centered && text::is_end(&b[l].text)) { add("ending", Note, l, "يُختتم السيناريو بكلمة «النهاية» في الوسط".into(), "Scripts end with النهاية, centred".into(), None) }
        }
    }
    out
}

/// Arabic comma, semicolon and question mark, but only next to Arabic letters.
pub fn punctuation(s: &str) -> Option<String> {
    if !s.contains([',', ';', '?']) { return None }
    let (mut o, mut last, mut changed) = (String::new(), None::<char>, false);
    for c in s.chars() {
        let m = match c { ',' => '،', ';' => '؛', '?' => '؟', _ => c };
        if m != c && last.is_some_and(|l| text::has_arabic(l.encode_utf8(&mut [0; 4])) && !l.is_numeric()) { o.push(m); changed = true } else { o.push(c) }
        if !c.is_whitespace() && !text::is_punctuation(c) { last = Some(c) }
    }
    changed.then_some(o)
}

/// Applies every certain fix. Fixes can reveal others (a corrected name may need «(تابع)»), so it repeats.
pub fn apply_fixes(script: &Script) -> (Script, usize) {
    let (mut s, mut n) = (script.clone(), 0);
    for _ in 0..5 {
        let mut done = HashSet::new();
        for i in check(&s) { if let Some(f) = i.fix { if done.insert(i.block) { s.blocks[i.block].text = f; n += 1 } } }
        if done.is_empty() { break }
    }
    (s, n)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speaker { pub name: String, pub speeches: usize, pub words: usize, pub scenes: usize }
/// What the script is made of, for the statistics panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview { pub scenes: usize, pub interior: usize, pub exterior: usize, pub day: usize, pub night: usize, pub other_time: usize, pub words: usize, pub dialogue: usize, pub action: usize }

pub fn overview(b: &[Block]) -> Overview {
    let mut o = Overview::default();
    for x in b {
        let n = text::words(&x.text); o.words += n;
        match x.kind {
            Kind::Dialogue => o.dialogue += n,
            Kind::Action => o.action += n,
            Kind::Scene => {
                o.scenes += 1;
                let Some(h) = Heading::parse(&x.text) else { continue };
                if h.prefix.starts_with(text::INTERIOR) { o.interior += 1 } else { o.exterior += 1 }
                match day_part(&h.time) { DayPart::Day => o.day += 1, DayPart::Night => o.night += 1, _ => o.other_time += 1 }
            }
            _ => {}
        }
    }
    o
}
/// Everyone who speaks, most words first. `skip` leaves one block out: the one being typed.
pub fn speakers(b: &[Block], skip: Option<usize>) -> Vec<Speaker> {
    let mut all: Vec<(String, Speaker, HashSet<usize>)> = vec![]; let mut at: HashMap<String, usize> = HashMap::new();
    let (mut who, mut scene) = (None, 0);
    for (i, x) in b.iter().enumerate() {
        if Some(i) == skip { continue }
        match x.kind {
            Kind::Scene => { scene += 1; who = None }
            Kind::Character => {
                let n = Cue::new(&x.text).name; let k = text::key(&n);
                if k.is_empty() { who = None; continue }
                let j = *at.entry(k.clone()).or_insert_with(|| { all.push((k, Speaker { name: n, speeches: 0, words: 0, scenes: 0 }, HashSet::new())); all.len() - 1 });
                all[j].1.speeches += 1; all[j].2.insert(scene); who = Some(j);
            }
            Kind::Dialogue => if let Some(j) = who { all[j].1.words += text::words(&x.text) },
            _ => {}
        }
    }
    let mut o: Vec<Speaker> = all.into_iter().map(|(_, mut s, n)| { s.scenes = n.len(); s }).collect();
    o.sort_by(|a, b| b.words.cmp(&a.words).then_with(|| a.name.cmp(&b.name)));
    o
}
pub fn locations(b: &[Block], skip: Option<usize>) -> Vec<String> {
    let mut seen = HashSet::new();
    b.iter().enumerate().filter(|(i, x)| x.kind == Kind::Scene && Some(*i) != skip).filter_map(|(_, x)| Heading::parse(&x.text)).map(|h| h.location).filter(|l| !l.is_empty() && seen.insert(text::key(l))).collect()
}
