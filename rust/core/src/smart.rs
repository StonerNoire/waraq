//! Completes from the standard vocabulary and from what the writer has already used in this script.
use crate::{linter, text::{self, trim, Cue}, Block, Kind};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// What the list shows.
    pub label: String,
    /// The full text of the block once accepted.
    pub text: String,
    /// Whether accepting it finishes the block, so Return can move on.
    pub finishes: bool,
}

fn matching(options: impl IntoIterator<Item = String>, typed: &str) -> Vec<String> {
    let k = text::key(typed); let mut seen = HashSet::new();
    let all: Vec<(String, String)> = options.into_iter().filter(|x| !x.is_empty()).map(|x| (text::key(&x), x)).filter(|x| seen.insert(x.0.clone())).collect();
    if k.is_empty() { return all.into_iter().map(|x| x.1).collect() }
    let inside = format!(" {k}");
    let (first, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|x| x.0.starts_with(&k));
    first.into_iter().chain(rest.into_iter().filter(|x| x.0.contains(&inside))).map(|x| x.1).collect()
}
fn list(x: &[&str]) -> Vec<String> { x.iter().map(|s| s.to_string()).collect() }

pub fn suggest(b: &[Block], at: usize, limit: usize) -> Vec<Suggestion> {
    let Some(x) = b.get(at) else { return vec![] };
    let raw = x.text.as_str();
    let done = |o: Vec<String>, f: bool, t: &dyn Fn(&str) -> String| -> Vec<Suggestion> { o.into_iter().map(|l| Suggestion { text: t(&l), label: l, finishes: f }).collect() };
    let mut out = match x.kind {
        Kind::Scene => match raw.split_once('.') {
            None => done(matching(list(&text::PREFIXES), raw), false, &|l| format!("{l}. ")),
            Some((head, rest)) => match rest.rfind(" - ") {
                Some(d) => done(matching(list(&text::TIMES), trim(&rest[d + 3..])), true, &|l| format!("{head}.{} - {l}", &rest[..d])),
                None => done(matching(linter::locations(b, Some(at)), trim(rest)), false, &|l| format!("{head}. {l} - ")),
            },
        },
        Kind::Character => match raw.rfind('(') {
            Some(o) if !raw[o..].contains(')') => { let base = trim(&raw[..o]); done(matching(list(&text::EXTENSIONS), &raw[o + 1..]), true, &|l| format!("{base} ({l})")) }
            Some(_) => vec![],
            None => done(matching(names(b, at), raw), true, &|l| l.into()),
        },
        Kind::Transition => done(matching(list(&text::TRANSITIONS), raw), true, &|l| l.into()),
        Kind::Shot => done(matching(list(&text::SHOTS), raw), true, &|l| l.into()),
        _ => vec![],
    };
    out.retain(|s| s.text != raw && trim(&s.text) != raw);
    out.truncate(limit);
    out
}
/// The person most likely to speak next comes first: whoever spoke before the last speaker in this scene.
fn names(b: &[Block], at: usize) -> Vec<String> {
    let mut o: Vec<String> = vec![];
    for x in b[..at].iter().rev().take_while(|x| x.kind != Kind::Scene).filter(|x| x.kind == Kind::Character) {
        let n = Cue::new(&x.text).name; if !o.contains(&n) { o.push(n) }
    }
    if o.len() > 1 { o.swap(0, 1) }
    o.extend(linter::speakers(b, Some(at)).into_iter().map(|s| s.name));
    o
}
