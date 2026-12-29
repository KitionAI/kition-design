//! `edit.find` and `edit.replace`: words in the texts of a design. Only a text's own words are looked at:
//! one that follows another page's text changes with that.

use kition_design_kdm::{DesignModel, Kind, Layer, types};
use kition_kit::kdm::ObjectId;
use serde_json::{Value, json};

use crate::Edit;
use crate::layers;
use crate::params::{Params, Result, invalid, typed};
use crate::values::MAX_TEXT;

/// What is looked for, and how it matches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Query {
    text: Vec<char>,
    match_case: bool,
    whole_word: bool,
}

impl Query {
    pub fn of(given: &Params<'_>) -> Result<Self> {
        let text: Vec<char> = given.text("text")?.replace("\r\n", "\n").chars().collect();
        if text.is_empty() {
            return Err(given.wrong("text", "is empty: say what to look for"));
        }
        let flag = |name: &str| given.flag(name).map(Option::unwrap_or_default);
        Ok(Self { text, match_case: flag("matchCase")?, whole_word: flag("wholeWord")? })
    }

    fn same(&self, one: char, other: char) -> bool {
        one == other || (!self.match_case && one.to_lowercase().eq(other.to_lowercase()))
    }

    /// Where it is in `words`, in characters: matches do not lie on each other.
    fn spans(&self, words: &str) -> Vec<(usize, usize)> {
        let words: Vec<char> = words.chars().collect();
        let long = self.text.len();
        let in_word = |at: Option<&char>| at.is_some_and(|letter| letter.is_alphanumeric() || *letter == '_');
        let cut = |before: Option<&char>, after: Option<&char>| in_word(before) && in_word(after);
        let (mut found, mut next) = (Vec::new(), 0);
        for (start, window) in words.windows(long).enumerate() {
            let end = start + long;
            let same = || window.iter().zip(&self.text).all(|(one, other)| self.same(*one, *other));
            let whole = || {
                let before = start.checked_sub(1).and_then(|at| words.get(at));
                !cut(before, window.first()) && !cut(window.last(), words.get(end))
            };
            if start >= next && same() && (!self.whole_word || whole()) {
                found.push((start, end));
                next = end;
            }
        }
        found
    }
}

/// A place where words were found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Match {
    pub id: ObjectId,
    pub start: usize,
    pub end: usize,
}

/// The words a text has of its own.
fn own_words(layer: &Layer) -> Option<&str> {
    layer.own.get("text").and_then(Value::as_str).filter(|_| layer.kind == Kind::Text)
}

/// Every place `query` is found at, page by page, each from back to front.
pub fn matches(model: &DesignModel, query: &Query) -> Vec<Match> {
    let texts = model.every_layer().into_iter().filter_map(|(_, layer)| Some((&layer.id, own_words(layer)?)));
    texts.flat_map(|(id, words)| query.spans(words).into_iter().map(move |(start, end)| Match { id: id.clone(), start, end })).collect()
}

/// Which of `found` comes next from a place in a text: the first at it or after it, with `past` only after it,
/// with `backward` the last before it. Beyond the last comes the first again.
pub fn next(model: &DesignModel, found: &[Match], from: Option<(&ObjectId, usize)>, past: bool, backward: bool) -> Option<usize> {
    let last = found.len().checked_sub(1)?;
    let every = model.every_layer();
    let place = |id: &ObjectId| every.iter().position(|(_, layer)| layer.id == *id);
    let Some(from) = from.and_then(|(id, start)| Some((place(id)?, start))) else { return Some(if backward { last } else { 0 }) };
    let at = |one: &Match| (place(&one.id).unwrap_or(usize::MAX), one.start);
    if backward {
        return found.iter().rposition(|one| at(one) < from).or(Some(last));
    }
    found.iter().position(|one| if past { at(one) > from } else { at(one) >= from }).or(Some(0))
}

/// `{ count, current }`, the match shown counted from 1 and 0 for none, and where that is.
pub fn answer(found: &[Match], shown: Option<usize>) -> Value {
    let mut answer = json!({ "count": found.len(), "current": shown.map_or(0, |at| at + 1) });
    if let (Some(one), Some(answer)) = (shown.and_then(|at| found.get(at)), answer.as_object_mut()) {
        answer.insert("id".into(), typed(types::LAYER, &one.id));
        answer.insert("start".into(), json!(one.start));
        answer.insert("end".into(), json!(one.end));
    }
    answer
}

/// Other words in place of those found at `spans` of a text. They look as the first letter they replace did.
fn put(edit: &mut Edit<'_, '_>, id: &ObjectId, spans: &[(usize, usize)], replacement: &str) -> Result<()> {
    let (_, layer) = edit.layer(id)?;
    let Some(words) = own_words(layer) else { return Ok(()) };
    let long = replacement.chars().count();
    let taken: usize = spans.iter().map(|(start, end)| end - start).sum();
    let becomes = (words.chars().count() - taken).saturating_add(spans.len().saturating_mul(long));
    if becomes > MAX_TEXT {
        return Err(invalid(format!("the words of {:?} become {becomes} characters long, and a text has at most {MAX_TEXT}", layer.name)));
    }
    let mut text = String::new();
    for (at, letter) in words.chars().enumerate() {
        match spans.iter().find(|(start, end)| (*start..*end).contains(&at)) {
            Some((start, _)) if *start == at => text.push_str(replacement),
            Some(_) => {}
            None => text.push(letter),
        }
    }
    // Where a place in the old words is in the new ones: one within what was replaced is behind it.
    let to = |at: usize| {
        let before = spans.iter().filter(|(start, _)| *start < at);
        before.fold(at, |moved, (start, end)| moved + long - (at.min(*end) - start))
    };
    let mut params = json!({ "id": id.as_str(), "text": text });
    if let (Some(ranges), Some(params)) = (layer.own.get("ranges").and_then(Value::as_array), params.as_object_mut()) {
        let side = |range: &Value, side: &str| range.get(side).and_then(Value::as_u64).map_or(0, |at| to(at as usize));
        let moved = ranges.iter().filter_map(|range| {
            let (start, end) = (side(range, "start"), side(range, "end"));
            let mut range = range.as_object().filter(|_| end > start)?.clone();
            range.extend([("start".to_owned(), json!(start)), ("end".to_owned(), json!(end))]);
            Some(Value::Object(range))
        });
        params.insert("ranges".into(), moved.collect());
    }
    layers::set(edit, Params::new(&params)?, Some(Kind::Text), None).map(drop)
}

/// `edit.replace`: every match, or the one at or after `from`. Answers how many were replaced and where the
/// search goes on: `id` and `start`, behind the new words.
pub fn replace(edit: &mut Edit<'_, '_>, given: Params<'_>, from: Option<(&ObjectId, usize)>) -> Result<Value> {
    let (query, all) = (Query::of(&given)?, given.flag("all")?.unwrap_or_default());
    let replacement = given.require("replacement", given.opt_text("replacement")?)?.replace("\r\n", "\n");
    let mut found = matches(edit.model, &query);
    if !all {
        let one = next(edit.model, &found, from, false, false).and_then(|at| found.get(at).cloned());
        found = one.into_iter().collect();
    }
    for same in found.chunk_by(|one, other| one.id == other.id) {
        let spans: Vec<(usize, usize)> = same.iter().map(|one| (one.start, one.end)).collect();
        if let Some(first) = same.first() {
            put(edit, &first.id, &spans, &replacement)?;
        }
    }
    let mut answer = json!({ "replaced": found.len() });
    if let (Some(one), false, Some(answer)) = (found.first(), all, answer.as_object_mut()) {
        answer.insert("id".into(), typed(types::LAYER, &one.id));
        answer.insert("start".into(), json!(one.start + replacement.chars().count()));
    }
    Ok(answer)
}
