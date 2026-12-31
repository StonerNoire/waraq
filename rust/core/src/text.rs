//! The controlled vocabulary of the standard, and Arabic text handling. One spelling for each idea.
use regex_lite::{Regex, RegexBuilder};
use std::sync::OnceLock;
use unicode_segmentation::UnicodeSegmentation;

pub const INTERIOR: &str = "داخلي";
pub const PREFIXES: [&str; 4] = ["داخلي", "خارجي", "داخلي/خارجي", "خارجي/داخلي"];
pub const TIMES: [&str; 11] = ["نهار", "ليل", "فجر", "صباح", "ظهر", "عصر", "غروب", "مساء", "مستمر", "بعد قليل", "في الوقت نفسه"];
pub const CONTD: &str = "تابع";
pub const MORE: &str = "يتبع";
pub const VOICE_OVER: &str = "تعليق صوتي";
pub const OFF_SCREEN: &str = "خارج الكادر";
/// voice-over, off-screen, on the phone, continued
pub const EXTENSIONS: [&str; 4] = [VOICE_OVER, OFF_SCREEN, "عبر الهاتف", CONTD];
pub const TRANSITIONS: [&str; 8] = ["ظهور تدريجي:", "قطع إلى:", "قطع مفاجئ إلى:", "قطع متطابق إلى:", "مزج إلى:", "مسح إلى:", "تلاشي إلى أسود.", "اختفاء تدريجي."];
pub const SHOTS: [&str; 9] = ["لقطة قريبة", "لقطة واسعة", "لقطة تأسيسية", "من وجهة نظر", "إدراج", "مونتاج", "فلاش باك", "تداخل بين", "عودة إلى المشهد"];
pub const THE_END: &str = "النهاية";
const TRANSITION_WORDS: [&str; 22] = ["ظهور تدريجي", "اختفاء تدريجي", "قطع", "قطع إلى", "قطع مباشر", "قطع مفاجئ", "قطع مفاجئ إلى", "قطع متطابق", "قطع متطابق إلى", "قطع قافز", "مزج", "مزج إلى", "مسح", "مسح إلى", "تلاشي", "تلاشي إلى أسود", "تلاشي إلى أبيض", "ذوبان", "fade in", "fade out", "cut to", "dissolve to"];

// MARK: Characters

/// A space of any width or a tab, but not a line end.
pub fn is_blank(c: char) -> bool { matches!(c, '\t' | '\u{200B}') || c.is_whitespace() && !matches!(c, '\n' | '\r' | '\u{B}' | '\u{C}' | '\u{85}' | '\u{2028}' | '\u{2029}') }
pub fn trim(s: &str) -> &str { s.trim_matches(is_blank) }
/// Splits at a letter standing on its own: one that carries a mark is something else.
pub fn split_letter<'a>(s: &'a str, at: &str) -> Vec<&'a str> { let (mut o, mut from) = (vec![], 0); for (i, g) in s.grapheme_indices(true) { if g == at { o.push(&s[from..i]); from = i + g.len() } } o.push(&s[from..]); o }
pub fn trim_set<'a>(s: &'a str, set: &str) -> &'a str { s.trim_matches(|c| set.contains(c)) }
/// Letters as a reader counts them: a letter and its tashkeel are one.
pub fn count(s: &str) -> usize { s.graphemes(true).count() }
pub fn is_punctuation(c: char) -> bool {
    matches!(c, '!'..='#' | '%'..='*' | ','..='/' | ':' | ';' | '?' | '@' | '['..=']' | '_' | '{' | '}' | '¡' | '§' | '«' | '¶' | '·' | '»' | '¿'
        | '\u{609}' | '\u{60A}' | '\u{60C}' | '\u{60D}' | '\u{61B}' | '\u{61D}'..='\u{61F}' | '\u{66A}'..='\u{66D}' | '\u{6D4}' | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{2043}' | '\u{2045}'..='\u{2051}' | '\u{2053}'..='\u{205E}'
        | '\u{3001}'..='\u{3003}' | '\u{3008}'..='\u{3011}' | '\u{FD3E}' | '\u{FD3F}')
}
/// Folds the spellings Arabic writers mix freely (أ/ا, ى/ي, ة/ه, tashkeel, tatweel) so two names can be compared.
pub fn key(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{640}' | '\u{200C}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => {}
            '\u{622}' | '\u{623}' | '\u{625}' | '\u{671}' => o.push('\u{627}'),
            '\u{649}' => o.push('\u{64A}'),
            '\u{629}' => o.push('\u{647}'),
            ' ' | '\t' | '\u{A0}' => if !o.is_empty() && !o.ends_with(' ') { o.push(' ') },
            _ => o.extend(c.to_lowercase()),
        }
    }
    while o.ends_with(' ') { o.pop(); }
    o
}
pub fn has_arabic(s: &str) -> bool { s.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c)) }
pub fn words(s: &str) -> usize { s.split(char::is_whitespace).filter(|w| w.graphemes(true).any(|g| g.starts_with(char::is_alphanumeric))).count() }

// MARK: Vocabulary

/// Synonyms writers bring from Word files, mapped to the standard term.
pub fn standard_extension(s: &str) -> String {
    let t = trim(s);
    match t.to_lowercase().as_str() {
        "صوت من خارج المشهد" | "ص.خ" | "voice over" | "v.o." | "vo" => VOICE_OVER.into(),
        "خارج الشاشة" | "خ.ش" | "o.s." | "os" | "o.c." => OFF_SCREEN.into(),
        "cont'd" | "cont’d" | "مستمر" | "يتابع" | "تتابع" => CONTD.into(),
        _ => t.into(),
    }
}
pub fn is_transition(s: &str) -> bool {
    static W: OnceLock<Vec<String>> = OnceLock::new();
    let w = W.get_or_init(|| TRANSITION_WORDS.iter().chain(&["smash cut to", "match cut to"]).map(|x| key(x)).collect());
    w.contains(&key(trim_set(s, " \t-–—:.>")))
}
pub fn is_closing(s: &str) -> bool { let k = key(s); k.starts_with(&key("اختفاء")) || k.starts_with(&key("تلاشي")) || k.starts_with("fade out") }
pub fn is_shot(s: &str) -> bool {
    let k = key(s);
    if count(&k) >= 60 || k.ends_with('.') { return false }
    static KEYS: OnceLock<Vec<String>> = OnceLock::new();
    KEYS.get_or_init(|| SHOTS.iter().map(|x| key(x)).collect()).iter().any(|w| { k == *w || k.strip_prefix(w.as_str()).is_some_and(|r| r.starts_with([' ', ':'])) })
}
pub fn is_end(s: &str) -> bool { ["النهايه", "تمت", "the end"].contains(&trim_set(&key(s), " .-*")) }

// MARK: Scene headings

/// «داخلي. مكتب سامي - نهار»
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heading { pub prefix: String, pub location: String, pub time: String }

macro_rules! re { ($p:expr) => {{ static R: OnceLock<Regex> = OnceLock::new(); R.get_or_init(|| RegexBuilder::new(&$p.replace("\\s", S).replace("[S", S_IN)).case_insensitive(true).build().unwrap()) }} }
// The light regex engine only knows English spaces, so the others are spelled out.
const S: &str = r"[ \t\n\x0B\x0C\r\x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}]";
const S_IN: &str = r"[ \t\n\x0B\x0C\r\x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}";
const TIME_WORDS: &str = "(نهارا|نهار|ليلا|ليل|فجر|صباحا|صباح|ظهر|عصر|غروب|مساء)";

impl Heading {
    pub fn standard(&self) -> String {
        let mut o = self.prefix.clone(); o.push('.');
        if !self.location.is_empty() { o.push(' '); o.push_str(&self.location) }
        if !self.time.is_empty() { o.push_str(" - "); o.push_str(&self.time) }
        o
    }
    pub fn has_standard_time(&self) -> bool { TIMES.contains(&self.time.as_str()) }

    /// Understands the standard form and the usual variants: «مشهد 3 - ليل داخلي / شقة أحمد», «INT. HOUSE - DAY».
    pub fn parse(raw: &str) -> Option<Heading> {
        let mut s = trim(raw);
        // Most lines are not headings. A cheap look saves the patterns for those that might be.
        // Nor is anything this long, and the patterns would take seconds on a page of dashes.
        if s.is_empty() || s.len() > 4000 { return None }
        if let Some(m) = re!(r"^(ال)?مشهد\s*[(\[]?\s*[0-9٠-٩]+\s*[)\]]?\s*[:.\-–—/،]*\s*").find(s) { s = &s[m.end()..] }
        else if let Some(m) = re!(r"^[0-9٠-٩]+\s*[:.\-–—/)]+\s*").find(s) { s = &s[m.end()..] }
        let place = [re!(r"^(داخلي\s*/\s*خارجي|خارجي\s*/\s*داخلي|int\.?\s*/\s*ext|i/e)"), re!(r"^(داخلى|داخلي|خارجى|خارجي|int|ext)")];
        let when = [re!(format!("^{TIME_WORDS}"))];
        fn take<'a>(s: &mut &'a str, any: &[&Regex]) -> Option<&'a str> {
            let (t, rest) = any.iter().filter_map(|r| Some(s.split_at(r.find(s)?.end()))).find(|(_, r)| r.is_empty() || r.starts_with(|c: char| c.is_whitespace() || ".-–—/|،:".contains(c)))?;
            *s = &rest[re!(r"^\s*[.\-–—/|،:]*\s*").find(rest).map_or(0, |q| q.end())..];
            Some(t)
        }
        let (prefix, mut time);
        if let Some(p) = take(&mut s, &place) { prefix = p; time = take(&mut s, &when).unwrap_or("").to_string() }
        else { time = take(&mut s, &when)?.to_string(); prefix = take(&mut s, &place)? }
        let p: String = prefix.to_lowercase().chars().filter(|c| *c != ' ' && *c != '.').map(|c| if c == 'ى' { 'ي' } else { c }).collect();
        let prefix = match p.as_str() { "int" => PREFIXES[0].into(), "ext" => PREFIXES[1].into(), "int/ext" | "i/e" => PREFIXES[2].into(), _ => p };
        let mut location = s;
        if time.is_empty() {
            // The time is whatever follows the last spaced dash, or a known time word after any separator.
            let (dash, later) = (re!(r"\s+[-–—]+\s+"), re!(r"\s[-–—]+\s"));
            let mut at = 0; let mut last = None;
            while let Some(m) = dash.find_at(s, at) {
                let rest = &s[m.end()..]; let line = rest.find('\n').unwrap_or(rest.len());
                if later.find(rest).map_or(true, |x| x.start() > line) { last = Some(m); break }
                at = m.start() + s[m.start()..].chars().next().unwrap().len_utf8();
            }
            if let Some(m) = last { location = &s[..m.start()]; time = s[m.end()..].into() }
            else if let Some(m) = re!(format!(r"\s*[/\-–—،]\s*{TIME_WORDS}\s*\.?$")).find(s) { location = &s[..m.start()]; time = trim_set(m.as_str(), " /-–—،.").into() }
        }
        let edge = " \t.-–—/،";
        time = trim_set(&time, edge).into();
        let known = match time.to_lowercase().as_str() {
            "day" | "نهارا" => "نهار", "night" | "ليلا" => "ليل", "dawn" => "فجر", "morning" | "صباحا" => "صباح", "evening" => "مساء", "sunset" | "dusk" => "غروب",
            "noon" => "ظهر", "afternoon" => "عصر", "continuous" => "مستمر", "later" => "بعد قليل", _ => "",
        };
        if !known.is_empty() { time = known.into() }
        Some(Heading { prefix, location: trim_set(location, edge).into(), time })
    }
}

/// The light a scene is shot in, for icons and schedules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayPart { Day, Night, Edge, Unknown }
pub fn day_part(time: &str) -> DayPart {
    match time { "نهار" | "صباح" | "ظهر" | "عصر" => DayPart::Day, "ليل" | "مساء" => DayPart::Night, "فجر" | "غروب" => DayPart::Edge, _ => DayPart::Unknown }
}

// MARK: Cues

/// «منال (تعليق صوتي) (تابع)»
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cue { pub name: String, pub extensions: Vec<String> }
impl Cue {
    pub fn new(raw: &str) -> Cue {
        let mut s = raw.trim_matches(|c: char| c.is_whitespace() || c == '\u{200B}'); let mut e: Vec<String> = vec![];
        while let Some(t) = s.strip_suffix(')') {
            let Some(open) = t.rfind(['(', ')']) else { break };
            if t[open..].starts_with(')') { break }
            let inner = t[open + 1..].trim_matches(|c: char| c.is_whitespace() || c == '(' || c == ')');
            e.splice(0..0, split_letter(inner, "،").into_iter().filter(|x| !x.is_empty()).map(standard_extension));
            s = t[..open].trim_end();
        }
        Cue { name: s.into(), extensions: e.into_iter().filter(|x| !x.is_empty()).collect() }
    }
    pub fn is_continued(&self) -> bool { self.extensions.iter().any(|x| x == CONTD) }
    pub fn text(&self) -> String {
        // «تابع» always comes last.
        let mut o = self.name.clone();
        for x in self.extensions.iter().filter(|x| *x != CONTD) { o.push_str(&format!(" ({x})")) }
        if self.is_continued() { o.push_str(&format!(" ({CONTD})")) }
        o
    }
    pub fn continued(mut self, on: bool) -> Cue { self.extensions.retain(|x| x != CONTD); if on { self.extensions.push(CONTD.into()) } self }
}
