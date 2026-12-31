use crate::emphasis::{self, Emphasis};
use crate::text;
use serde::{Deserialize, Serialize};

/// The eight elements a screenplay page is made of. Nothing else may appear on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Scene, Action, Character, Parenthetical, Dialogue, Transition, Shot, Centered }

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::Scene, Kind::Action, Kind::Character, Kind::Parenthetical, Kind::Dialogue, Kind::Transition, Kind::Shot, Kind::Centered];
    /// Headings, names and transitions have one fixed look. Emphasis belongs to the writing itself.
    pub fn takes_emphasis(self) -> bool { matches!(self, Kind::Action | Kind::Dialogue | Kind::Parenthetical | Kind::Centered) }
    pub fn is_speech(self) -> bool { matches!(self, Kind::Character | Kind::Parenthetical | Kind::Dialogue) }
    /// Scene headings and shots share a look, but only a scene heading starts a scene.
    pub fn is_heading(self) -> bool { matches!(self, Kind::Scene | Kind::Shot) }
    /// The name used in files.
    pub fn id(self) -> &'static str {
        match self { Kind::Scene => "scene", Kind::Action => "action", Kind::Character => "character", Kind::Parenthetical => "parenthetical", Kind::Dialogue => "dialogue", Kind::Transition => "transition", Kind::Shot => "shot", Kind::Centered => "centered" }
    }
    pub fn from_id(s: &str) -> Option<Kind> { Kind::ALL.into_iter().find(|k| k.id() == s) }
    pub fn arabic(self) -> &'static str {
        match self { Kind::Scene => "عنوان مشهد", Kind::Action => "وصف", Kind::Character => "شخصية", Kind::Parenthetical => "إشارة أداء", Kind::Dialogue => "حوار", Kind::Transition => "انتقال", Kind::Shot => "لقطة", Kind::Centered => "نص في الوسط" }
    }
    pub fn english(self) -> &'static str {
        match self { Kind::Scene => "Scene Heading", Kind::Action => "Action", Kind::Character => "Character", Kind::Parenthetical => "Parenthetical", Kind::Dialogue => "Dialogue", Kind::Transition => "Transition", Kind::Shot => "Shot", Kind::Centered => "Centered" }
    }
}

/// Writer-only information shown on a scene's card. Never printed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SceneMeta { pub synopsis: String, pub color: i64 }
impl SceneMeta { pub fn is_empty(&self) -> bool { self.synopsis.is_empty() && self.color == 0 } }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub kind: Kind,
    /// Lines inside one element (verse, for example) are separated by "\n".
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<SceneMeta>,
    /// Bold, underlined and struck-out stretches, in order. Offsets count UTF-16 units. Empty when there are none.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub emphasis: Vec<Emphasis>,
    /// true where the writer left a bookmark. Never printed.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "std::ops::Not::not")]
    pub bookmark: bool,
}
fn or_default<'de, D: serde::Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> { Ok(Option::<T>::deserialize(d)?.unwrap_or_default()) }

pub fn utf16_len(s: &str) -> usize { s.chars().map(char::len_utf16).sum() }

impl Block {
    pub fn new(kind: Kind, text: impl Into<String>) -> Block { Block { kind, text: text.into(), id: None, meta: None, emphasis: vec![], bookmark: false } }
    pub fn with(kind: Kind, text: impl Into<String>, meta: Option<SceneMeta>, e: Vec<Emphasis>) -> Block {
        let mut b = Block::new(kind, text); b.meta = meta; b.emphasis = emphasis::tidy(&e, utf16_len(&b.text)); b
    }
    /// The text cut wherever its emphasis changes, covering all of it in order.
    pub fn runs(&self) -> Vec<emphasis::Run<'_>> { emphasis::runs(&self.text, &self.emphasis) }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitlePage {
    pub title: String,
    /// For example «سيناريو فيلم قصير».
    pub format: String,
    /// For example «تأليف» or «سيناريو وحوار».
    pub credit: String,
    pub writers: Vec<String>,
    /// true: the writers worked as one team, joined with «&». false: separately, joined with «و».
    pub writers_are_team: bool,
    pub based_on: String,
    pub draft: String,
    pub date: String,
    pub contact: String,
}
impl Default for TitlePage {
    fn default() -> Self { TitlePage { title: String::new(), format: String::new(), credit: "تأليف".into(), writers: vec![], writers_are_team: false, based_on: String::new(), draft: String::new(), date: String::new(), contact: String::new() } }
}
impl TitlePage {
    pub fn writers_line(&self) -> String { self.writers.join(if self.writers_are_team { " & " } else { " و" }) }
    pub fn is_empty(&self) -> bool { [&self.title, &self.format, &self.based_on, &self.draft, &self.date, &self.contact].iter().all(|s| s.is_empty()) && self.writers.is_empty() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paper { Letter, A4 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Digits { Arabic, Latin }

/// Settings added after a file was saved take their defaults, so older scripts keep opening.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub paper: Paper,
    pub digits: Digits,
    pub scene_numbers: bool,
    /// «(يتبع)» and «(تابع)» where a speech crosses a page. Off for Word scripts that never used them, so their pages stay put.
    pub page_marks: bool,
}
impl Default for Settings { fn default() -> Self { Settings { paper: Paper::Letter, digits: Digits::Arabic, scene_numbers: false, page_marks: true } } }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Script { pub version: i64, pub title_page: TitlePage, pub settings: Settings, pub blocks: Vec<Block> }
impl Default for Script { fn default() -> Self { Script { version: 1, title_page: TitlePage::default(), settings: Settings::default(), blocks: vec![] } } }

impl Script {
    pub fn of(blocks: Vec<Block>) -> Script { Script { blocks, ..Default::default() } }
    /// What a new script opens with.
    pub fn blank() -> Script { Script::of(vec![Block::new(Kind::Transition, "ظهور تدريجي:"), Block::new(Kind::Scene, "")]) }
    pub fn encoded(&self) -> Vec<u8> {
        // Through a Value, so keys come out in alphabetical order as the Mac app writes them.
        serde_json::to_value(self).and_then(|v| serde_json::to_vec_pretty(&v)).expect("a script is always valid JSON")
    }
    pub fn decode(d: &[u8]) -> Result<Script, crate::ImportError> { serde_json::from_slice::<Script>(d).map(Script::tidied).map_err(|_| crate::ImportError::Unreadable) }
    /// One kind of line end and no invisible control characters, which text copied from other programs can carry.
    pub fn tidied(mut self) -> Script {
        for b in &mut self.blocks {
            let t = plain_lines(&b.text);
            if t != b.text { b.text = t; b.emphasis = emphasis::tidy(&b.emphasis, utf16_len(&b.text)) }
        }
        self
    }
    /// Index ranges of scenes. A range starts at its heading; material before the first heading is not in any scene.
    pub fn scenes(&self) -> Vec<std::ops::Range<usize>> { scenes(&self.blocks) }
    /// Moves a whole scene. `to` is the scene index it will be inserted before, in the original numbering.
    pub fn move_scene(&mut self, from: usize, to: usize) {
        let r = self.scenes();
        if from >= r.len() || to > r.len() || to == from || to == from + 1 { return }
        let mut chunks: Vec<Vec<Block>> = r.iter().map(|x| self.blocks[x.clone()].to_vec()).collect();
        let mut all = self.blocks[..r[0].start].to_vec();
        // A closing transition and «النهاية» belong to the end of the film, not to the last scene.
        let last = chunks.last_mut().unwrap(); let mut n = last.len();
        while n > 0 && (last[n - 1].kind == Kind::Centered || last[n - 1].kind == Kind::Transition && text::is_closing(&last[n - 1].text)) { n -= 1 }
        let tail = last.split_off(n);
        let moved = chunks.remove(from);
        chunks.insert(if to > from { to - 1 } else { to }, moved);
        all.extend(chunks.into_iter().flatten()); all.extend(tail);
        self.blocks = all;
    }
}
pub fn scenes(b: &[Block]) -> Vec<std::ops::Range<usize>> {
    let s: Vec<usize> = (0..b.len()).filter(|&i| b[i].kind == Kind::Scene).collect();
    s.iter().enumerate().map(|(i, &a)| a..s.get(i + 1).copied().unwrap_or(b.len())).collect()
}

pub fn plain_lines(t: &str) -> String {
    let odd = |c: char| (c as u32) < 32 && c != '\n' && c != '\t' || matches!(c as u32, 0x7F | 0x85 | 0x2028 | 0x2029 | 0xFFFE | 0xFFFF);
    if !t.contains(odd) { return t.to_string() }
    let (mut o, mut last) = (String::with_capacity(t.len()), '\0');
    for c in t.chars() {
        match c as u32 {
            10 => if last != '\r' { o.push(c) },
            11 | 12 | 13 | 0x85 | 0x2028 | 0x2029 => o.push('\n'),
            0..=8 | 14..=31 | 0x7F | 0xFFFE | 0xFFFF => {}
            _ => o.push(c),
        }
        last = c;
    }
    o
}

pub fn digits(s: &str, d: Digits) -> String {
    if d == Digits::Latin { return s.to_string() }
    s.chars().map(|c| if c.is_ascii_digit() { char::from_u32(0x0660 + c as u32 - 48).unwrap() } else { c }).collect()
}
