//! What Return and Tab do. This is how the writer moves between lanes without touching the mouse.
use crate::{text::{self, Cue}, Block, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step { New(Kind), Convert(Kind) }
impl Step { pub fn kind(self) -> Kind { match self { Step::New(k) | Step::Convert(k) => k } } }

pub fn on_return(k: Kind, empty: bool) -> Step {
    use Kind::*;
    // Return on an empty line steps back out: speech → action → new scene.
    if empty { return Step::Convert(if k == Action { Scene } else { Action }) }
    Step::New(match k { Scene | Shot | Action | Dialogue | Centered => Action, Character | Parenthetical => Dialogue, Transition => Scene })
}
pub fn on_tab(k: Kind, empty: bool) -> Step {
    use Kind::*;
    if !empty { return Step::New(match k { Character | Dialogue => Parenthetical, Parenthetical => Dialogue, _ => Character }) }
    Step::Convert(match k { Action => Character, Character => Transition, Transition => Scene, Dialogue => Parenthetical, Parenthetical => Dialogue, Scene | Shot | Centered => Action })
}
/// Recognises an element from what is being typed into an action line.
pub fn detect(t: &str, k: Kind) -> Option<Kind> {
    if k == Kind::Dialogue && t == "(" { return Some(Kind::Parenthetical) }
    if k != Kind::Action { return None }
    let w = t.strip_suffix(['.', '/'])?;
    ["داخلي", "خارجي", "داخلى", "خارجى"].contains(&w).then_some(Kind::Scene)
}
/// Whether the cue at `i` needs «(تابع)»: the same character spoke last in this scene, with only action in between.
pub fn should_continue(b: &[Block], i: usize) -> bool {
    if b[i].kind != Kind::Character { return false }
    let me = text::key(&Cue::new(&b[i].text).name);
    for x in b[..i].iter().rev() {
        match x.kind {
            Kind::Scene | Kind::Transition | Kind::Centered => return false,
            Kind::Character => return !me.is_empty() && text::key(&Cue::new(&x.text).name) == me,
            _ => {}
        }
    }
    false
}
