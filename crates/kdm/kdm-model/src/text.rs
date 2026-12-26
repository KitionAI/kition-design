//! A text layer's characters as one rich `text` field (`Node.text`, `docs/features/kdm.md`
//! section 2.4), after kition-layout's stories.
//!
//! - **Characters.** The field holds the engine's characters plus one final `\n`: every paragraph,
//!   the last included, ends with a break that carries its paragraph mark. The bridge adds the
//!   final break when the layer becomes a text and never writes over it: its edits are computed on
//!   the engine's characters, so every index stays before it. A field without it (an agent's
//!   batch deleted it) reads whole as the characters, the last paragraph with no mark.
//! - **Character marks** ([`CHAR_MARKS`]): each character carries every set field of its style as
//!   the engine's serde form has it, one mark per field, all `expand: "after"`, so two people
//!   formatting overlapping ranges with different fields both win. The values are absolute (never
//!   relative to the layer's base style), so a character reads the same whatever happens to the
//!   base: a field the engine leaves unset (no fills of its own, no link) is no mark.
//! - **Paragraph marks:** a paragraph's list settings (`ParaList`) other than the plain ones are
//!   the `list` mark on its break, `expand: "none"`: typing never extends it.
//! - The layer's base style (`TextData.style`, what an empty text and new text take), its default
//!   list style and its box settings stay in `Node.kind`.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

use kition_design_doc::{ParaList, StyleRun, TextData, TextStyle};
use kition_kit::session::{TextEdit, TextRun, diff_text};
use serde_json::{Map, Value};

use crate::{KdmResult, kdm_err};

/// The `TextStyle` fields (serde keys) and the character mark each one is.
pub const CHAR_MARKS: &[(&str, &str)] = &[
    ("fontFamily", "fontFamily"),
    ("fontStyle", "fontStyle"),
    ("fontSize", "fontSize"),
    ("lineHeight", "lineHeight"),
    ("letterSpacing", "letterSpacing"),
    ("decoration", "decoration"),
    ("decorationLook", "decorationLook"),
    ("case", "case"),
    ("fills", "fills"),
    ("link", "link"),
    ("variations", "variations"),
    ("styleId", "styleId"),
];

/// The paragraph mark: a paragraph's list settings, on its break.
pub const LIST: &str = "list";

/// The keys of a text's serde form (`TextData`) the `text` field holds; the rest is `kind`'s.
pub const TEXT_KEYS: &[&str] = &["characters", "runs", "paragraphs"];

type Marks = BTreeMap<String, Value>;

/// A style's character marks: every field its serde form sets (null is unset).
pub fn char_marks(style: &TextStyle) -> KdmResult<Marks> {
    let Value::Object(map) = serde_json::to_value(style).map_err(kdm_err)? else {
        return Err(kdm_err("a text style is not an object"));
    };
    let mut out = Marks::new();
    for (key, mark) in CHAR_MARKS {
        if let Some(v) = map.get(*key).filter(|v| !v.is_null()) {
            out.insert((*mark).to_owned(), v.clone());
        }
    }
    Ok(out)
}

/// The style a character's marks give (other keys are ignored). A field whose mark does not read
/// (a peer wrote a value of another shape) is left at its default, the others kept: the result
/// depends on the marks alone.
pub fn style_from(marks: &Marks) -> TextStyle {
    let mut map = Map::new();
    for (key, mark) in CHAR_MARKS {
        if let Some(v) = marks.get(*mark).filter(|v| !v.is_null()) {
            map.insert((*key).to_owned(), v.clone());
        }
    }
    if let Ok(style) = serde_json::from_value(Value::Object(map.clone())) {
        return style;
    }
    let mut kept = Map::new();
    for (key, _) in CHAR_MARKS {
        let Some(v) = map.get(*key) else { continue };
        kept.insert((*key).to_owned(), v.clone());
        if serde_json::from_value::<TextStyle>(Value::Object(kept.clone())).is_err() {
            kept.remove(*key);
        }
    }
    serde_json::from_value(Value::Object(kept)).unwrap_or_default()
}

/// A paragraph's mark: its list settings unless they are the plain ones.
fn para_mark(para: ParaList) -> KdmResult<Option<Value>> {
    if para == ParaList::default() { Ok(None) } else { serde_json::to_value(para).map(Some).map_err(kdm_err) }
}

/// Builds runs, merging adjacent text with the same marks.
#[derive(Default)]
struct Runs {
    out: Vec<TextRun>,
}

impl Runs {
    fn push(&mut self, text: &str, attributes: &Marks) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.out.last_mut()
            && last.attributes == *attributes
        {
            last.insert.push_str(text);
            return;
        }
        self.out.push(TextRun { insert: text.to_owned(), attributes: attributes.clone() });
    }
}

/// The engine's characters of `t` as runs, without the final break ([`final_mark`] is its mark).
pub fn runs_of(t: &TextData) -> KdmResult<Vec<TextRun>> {
    let text = &t.characters;
    let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain(std::iter::once(text.len())).collect();
    let mut runs = Runs::default();
    let mut para = 0usize;
    let mut cache: Vec<(TextStyle, Marks)> = Vec::new();
    for (start, end, style) in t.spans() {
        let marks = match cache.iter().find(|(s, _)| s == style) {
            Some((_, m)) => m.clone(),
            None => {
                let m = char_marks(style)?;
                cache.push((style.clone(), m.clone()));
                m
            }
        };
        let (Some(&from), Some(&to)) = (bytes.get(start), bytes.get(end)) else { continue };
        let Some(segment) = text.get(from..to) else { continue };
        for piece in segment.split_inclusive('\n') {
            match piece.strip_suffix('\n') {
                Some(body) => {
                    runs.push(body, &marks);
                    let mut at_break = marks.clone();
                    if let Some(v) = para_mark(t.para_list(para))? {
                        at_break.insert(LIST.to_owned(), v);
                    }
                    runs.push("\n", &at_break);
                    para += 1;
                }
                None => runs.push(piece, &marks),
            }
        }
    }
    Ok(runs.out)
}

/// The final break's marks: the last paragraph's list settings, if they are not the plain ones.
pub fn final_mark(t: &TextData) -> KdmResult<Option<Value>> {
    para_mark(t.para_list(t.paragraph_count().saturating_sub(1)))
}

/// The whole field as `t` makes it: [`runs_of`] and the final break with [`final_mark`].
pub fn field_runs(t: &TextData) -> KdmResult<Vec<TextRun>> {
    let mut runs = runs_of(t)?;
    let mut last = TextRun::new("\n");
    if let Some(v) = final_mark(t)? {
        last.attributes.insert(LIST.to_owned(), v);
    }
    runs.push(last);
    Ok(runs)
}

/// Puts a `text` field's runs into `t` (whose base style and list style came from `kind`): its
/// characters, the style runs that differ from the base, and the paragraphs' list settings (none
/// when every paragraph has the default list at level 0, as the engine keeps them).
pub fn apply_runs(t: &mut TextData, runs: &[TextRun]) {
    let full_len: usize = runs.iter().map(|r| r.insert.chars().count()).sum();
    let has_final = runs.last().is_some_and(|r| r.insert.ends_with('\n'));
    let body_len = if has_final { full_len - 1 } else { full_len };
    let mut characters = String::new();
    let mut style_runs: Vec<StyleRun> = Vec::new();
    let mut paras: Vec<ParaList> = Vec::new();
    let mut at = 0usize;
    let mut cache: Vec<(Marks, TextStyle)> = Vec::new();
    for run in runs {
        let style = match cache.iter().find(|(m, _)| *m == run.attributes) {
            Some((_, s)) => s.clone(),
            None => {
                let s = style_from(&run.attributes);
                cache.push((run.attributes.clone(), s.clone()));
                s
            }
        };
        let breaks = run.insert.matches('\n').count();
        if breaks > 0 {
            let para = run.attributes.get(LIST).and_then(|v| serde_json::from_value::<ParaList>(v.clone()).ok()).unwrap_or_default();
            paras.extend(std::iter::repeat_n(para, breaks));
        }
        let len = run.insert.chars().count();
        let take = len.min(body_len.saturating_sub(at));
        if take > 0 {
            characters.extend(run.insert.chars().take(take));
            if style != t.style {
                match style_runs.last_mut() {
                    Some(last) if last.end == at && last.style == style => last.end = at + take,
                    _ => style_runs.push(StyleRun { start: at, end: at + take, style }),
                }
            }
        }
        at += len;
    }
    t.characters = characters;
    t.runs = style_runs;
    let count = t.paragraph_count();
    paras.resize(count, ParaList::default());
    let plain = ParaList { list: t.list, ..ParaList::default() };
    t.paragraphs = if paras.iter().all(|p| *p == plain) { Vec::new() } else { paras };
}

/// `t` as the KDM state holds it: the same characters, styles and paragraphs in the bridge's one form
/// (runs only where the style differs from the base, merged; paragraphs spelled out unless all
/// are plain), for comparing a view with the engine's document.
pub fn canonical(t: &TextData) -> TextData {
    let mut out = t.clone();
    if let Ok(runs) = field_runs(t) {
        apply_runs(&mut out, &runs);
    }
    out
}

/// What was done to a text's characters since it began: which of those it began with are still
/// there, and between which of them the others were written. It is kept edit by edit
/// ([`Splices::replace`]). Told from the text before and after alone ([`Splices::between`]) a letter
/// that stands twice can be taken for the other one, and two far places changed for everything
/// between them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Splices {
    /// How many characters the text began with.
    len: usize,
    stretches: Vec<Stretch>,
}

/// Characters side by side: `kept` ones, which stood at `at..at + len` when the text began, or ones
/// written before the character that stood at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stretch {
    at: usize,
    len: usize,
    kept: bool,
}

impl Stretch {
    /// Its characters `from..to`.
    fn part(self, from: usize, to: usize) -> Self {
        Self { at: if self.kept { self.at + from } else { self.at }, len: to.saturating_sub(from), kept: self.kept }
    }

    /// The place in the text as it began right after these characters.
    fn after(self) -> usize {
        if self.kept { self.at + self.len } else { self.at }
    }
}

impl Splices {
    /// Nothing done to a text of `len` characters.
    pub fn new(len: usize) -> Self {
        let mut out = Self { len, stretches: Vec::new() };
        out.push(Stretch { at: 0, len, kept: true });
        out
    }

    /// What may have made `after` of `before`, told from the two alone.
    pub fn between(before: &str, after: &str) -> Self {
        let mut out = Self::new(before.chars().count());
        for edit in diff_text(before, after).iter().rev() {
            out.replace(edit.index, edit.index + edit.delete, edit.insert.chars().count());
        }
        out
    }

    /// What `edits`, one after the other, made of the field of `before` where they made the field of
    /// `after` of it; `None` where they made something else.
    pub fn of_edits(before: &TextData, after: &TextData, edits: &[TextEdit]) -> Option<Self> {
        let field = |t: &TextData| t.characters.chars().chain(std::iter::once('\n')).collect::<Vec<char>>();
        let (mut now, len) = (field(before), before.char_count());
        let mut out = Self::new(len + 1);
        for edit in edits {
            let to = edit.index.checked_add(edit.delete).filter(|to| *to <= now.len())?;
            now.splice(edit.index..to, edit.insert.chars());
            out.replace(edit.index, to, edit.insert.chars().count());
        }
        // The final break is the field's, not the text's.
        let last = out.stretches.last_mut().filter(|last| last.kept && last.after() == len + 1)?;
        last.len -= 1;
        if last.len == 0 {
            out.stretches.pop();
        }
        out.len = len;
        (now == field(after)).then_some(out)
    }

    fn push(&mut self, stretch: Stretch) {
        if stretch.len == 0 {
            return;
        }
        match self.stretches.last_mut() {
            Some(last) if last.kept == stretch.kept && last.after() == stretch.at => last.len += stretch.len,
            _ => self.stretches.push(stretch),
        }
    }

    /// One more edit: the characters `from..to` of the text as it is now gave way to `written` others.
    /// These stand after the character before them, wherever the ones they took the place of stood.
    pub fn replace(&mut self, from: usize, to: usize, written: usize) {
        let mut rest = Vec::new();
        let mut at = 0usize;
        for stretch in std::mem::take(&mut self.stretches) {
            let end = at + stretch.len;
            if at < from {
                self.push(stretch.part(0, from.min(end) - at));
            }
            if end > to {
                rest.push(stretch.part(to.max(at) - at, stretch.len));
            }
            at = end;
        }
        self.write(written);
        for stretch in rest {
            self.push(stretch);
        }
    }

    /// `count` more characters written at the end of what is there so far.
    fn write(&mut self, count: usize) {
        let at = self.stretches.last().map_or(0, |last| last.after());
        self.push(Stretch { at, len: count, kept: false });
    }

    /// Whether this can be what made `after` of `before`: the characters it kept are the same.
    fn explains(&self, before: &str, after: &str) -> bool {
        let (before, after): (Vec<char>, Vec<char>) = (before.chars().collect(), after.chars().collect());
        let count: usize = self.stretches.iter().map(|stretch| stretch.len).sum();
        let mut now = 0usize;
        self.len == before.len()
            && count == after.len()
            && self.stretches.iter().all(|stretch| {
                let at = now;
                now += stretch.len;
                !stretch.kept || before.get(stretch.at..stretch.after()).is_some_and(|was| after.get(at..now) == Some(was))
            })
    }

    /// Where each character the text began with is now (`None`: deleted).
    fn places(&self) -> Vec<Option<usize>> {
        let mut out = vec![None; self.len];
        let mut now = 0usize;
        for stretch in &self.stretches {
            if stretch.kept {
                for (i, slot) in out.iter_mut().skip(stretch.at).take(stretch.len).enumerate() {
                    *slot = Some(now + i);
                }
            }
            now += stretch.len;
        }
        out
    }

    /// The characters written, as they are now, by the character they were written before.
    fn written(&self) -> BTreeMap<usize, Range<usize>> {
        let mut out = BTreeMap::new();
        let mut now = 0usize;
        for stretch in &self.stretches {
            if !stretch.kept {
                out.insert(stretch.at, now..now + stretch.len);
            }
            now += stretch.len;
        }
        out
    }

    /// Where a selection made in the text as it began is now ([`Rejoined::selection`]). A caret alone
    /// goes behind what was written where it stood.
    pub fn selection(&self, anchor: usize, caret: usize) -> (usize, usize) {
        let places = self.places();
        selected(&places, anchor, caret).unwrap_or_else(|| {
            let end = self.stretches.iter().map(|stretch| stretch.len).sum();
            let at = places.iter().skip(anchor.min(caret)).flatten().next().copied().unwrap_or(end);
            (at, at)
        })
    }
}

/// Where the selection from `anchor` to `caret` is once its characters are at `places`: its ends hold
/// to the first and the last selected character still there, so that what someone else writes beside
/// them stays outside, and it keeps its direction. `None` when nothing selected is left.
fn selected(places: &[Option<usize>], anchor: usize, caret: usize) -> Option<(usize, usize)> {
    let (from, to) = (anchor.min(caret), anchor.max(caret));
    let mut there = places.get(from..to.min(places.len()))?.iter().flatten().copied();
    let first = there.next()?;
    let end = there.next_back().unwrap_or(first) + 1;
    Some(if anchor < caret { (first, end) } else { (end, first) })
}

/// A text two people changed at once, as [`rejoin`] puts it together.
#[derive(Clone, Debug)]
pub struct Rejoined {
    pub text: TextData,
    /// What was edited here, as if it were done to the other one's text.
    pub splices: Splices,
    /// Where each character of the text as edited here is now (`None`: the other one deleted it).
    places: Vec<Option<usize>>,
}

impl Rejoined {
    /// Where the caret before character `at` of the text as edited here is now: after the character
    /// it stood after, or after the nearest one before that which is still there.
    pub fn caret(&self, at: usize) -> usize {
        self.places.iter().take(at).rev().find_map(|place| place.map(|p| p + 1)).unwrap_or(0)
    }

    /// Where the selection from `anchor` to `caret` of the text as edited here is now: its ends hold
    /// to the selected characters. Where none of them is left, and for a caret alone,
    /// [`Rejoined::caret`].
    pub fn selection(&self, anchor: usize, caret: usize) -> (usize, usize) {
        selected(&self.places, anchor, caret).unwrap_or_else(|| {
            let at = self.caret(anchor.min(caret));
            (at, at)
        })
    }
}

/// A text's characters without the final break, each with its marks.
struct Characters {
    runs: Vec<Marks>,
    /// Each character and the run it is in.
    chars: Vec<(char, usize)>,
}

impl Characters {
    fn of(t: &TextData) -> KdmResult<Self> {
        let mut out = Self { runs: Vec::new(), chars: Vec::new() };
        for run in runs_of(t)? {
            let at = out.runs.len();
            out.chars.extend(run.insert.chars().map(|c| (c, at)));
            out.runs.push(run.attributes);
        }
        Ok(out)
    }

    fn marks(&self, at: usize) -> Option<&Marks> {
        self.runs.get(self.chars.get(at)?.1)
    }
}

/// `theirs` with what `mine` changed of `base`, key by key.
fn joined<'a>(base: &Marks, mine: &'a Marks, theirs: &'a Marks) -> Cow<'a, Marks> {
    if mine == base {
        return Cow::Borrowed(theirs);
    }
    if theirs == base {
        return Cow::Borrowed(mine);
    }
    let mut out = theirs.clone();
    for key in base.keys().chain(mine.keys()).filter(|key| mine.get(*key) != base.get(*key)) {
        match mine.get(key) {
            Some(value) => out.insert(key.clone(), value.clone()),
            None => out.remove(key),
        };
    }
    Cow::Owned(out)
}

/// A text's settings outside its field and its base style, by serde key.
fn settings(t: &TextData) -> KdmResult<Marks> {
    let Value::Object(map) = serde_json::to_value(t).map_err(kdm_err)? else {
        return Err(kdm_err("a text is not an object"));
    };
    Ok(map.into_iter().filter(|(key, _)| key != "style" && !TEXT_KEYS.contains(&key.as_str())).collect())
}

/// The text `other`, someone else's change of `base`, with what `edited` changed of `base` done to it
/// again: the characters each of the two wrote are there, those either deleted are not, and a
/// character's marks, a paragraph's and the text's settings are `edited`'s where it changed them,
/// `other`'s elsewhere. `mine` and `theirs` are what was done to the characters on the way to `edited`
/// and to `other`, where it is known. What the two wrote at one place stands there one after the other,
/// `other`'s first, and before what either wrote over the text that follows. Both take on what the
/// other one changed of the style around them.
pub fn rejoin(base: &TextData, (edited, mine): (&TextData, Option<&Splices>), (other, theirs): (&TextData, Option<&Splices>)) -> KdmResult<Rejoined> {
    let known = |splices: Option<&Splices>, now: &TextData| {
        let splices = splices.filter(|splices| splices.explains(&base.characters, &now.characters));
        splices.cloned().unwrap_or_else(|| Splices::between(&base.characters, &now.characters))
    };
    let (my_splices, their_splices) = (known(mine, edited), known(theirs, other));
    let (was, mine, theirs) = (Characters::of(base)?, Characters::of(edited)?, Characters::of(other)?);
    let (to_mine, to_theirs) = (my_splices.places(), their_splices.places());
    let len = was.chars.len();

    // The style new characters are in, written before character `index` of `base`, once the other
    // one's change of the style there is done to them too: that of the character before the place, or
    // after it at the start.
    let (base_style, my_style, other_style) = (char_marks(&base.style)?, char_marks(&edited.style)?, char_marks(&other.style)?);
    let taking_on = |marks: &Marks, index: usize, changed: &Characters, places: &[Option<usize>], style: &Marks| {
        let near = index.saturating_sub(1);
        let around = if len == 0 {
            Some((&base_style, style))
        } else {
            was.marks(near).zip(places.get(near).copied().flatten().and_then(|at| changed.marks(at)))
        };
        let mut out = around.map_or_else(|| marks.clone(), |(was, is)| joined(was, marks, is).into_owned());
        // A list is a paragraph's, not the style around it.
        match marks.get(LIST) {
            Some(list) => out.insert(LIST.to_owned(), list.clone()),
            None => out.remove(LIST),
        };
        out
    };

    let mut runs = Runs::default();
    let mut now: Vec<Option<usize>> = vec![None; mine.chars.len()];
    // What was edited here, done to the other one's text.
    let mut splices = Splices { len: theirs.chars.len(), stretches: Vec::new() };
    let mut count = 0usize;
    let mut put = |c: char, marks: &Marks, of_mine: Option<usize>, of_theirs: Option<usize>| {
        runs.push(c.encode_utf8(&mut [0; 4]), marks);
        if let Some(slot) = of_mine.and_then(|i| now.get_mut(i)) {
            *slot = Some(count);
        }
        match of_theirs {
            Some(at) => splices.push(Stretch { at, len: 1, kept: true }),
            None => splices.write(1),
        }
        count += 1;
    };
    let (my_words, their_words) = (my_splices.written(), their_splices.written());
    for place in 0..=len {
        let (m, t) = (to_mine.get(place).copied().flatten(), to_theirs.get(place).copied().flatten());
        for over in [false, true] {
            // Written over the character that stood here, or beside it.
            if (place < len && t.is_none()) == over {
                for i in their_words.get(&place).cloned().unwrap_or_default() {
                    let (Some(&(c, _)), Some(marks)) = (theirs.chars.get(i), theirs.marks(i)) else { continue };
                    put(c, &taking_on(marks, place, &mine, &to_mine, &my_style), None, Some(i));
                }
            }
            if (place < len && m.is_none()) == over {
                for i in my_words.get(&place).cloned().unwrap_or_default() {
                    let (Some(&(c, _)), Some(marks)) = (mine.chars.get(i), mine.marks(i)) else { continue };
                    put(c, &taking_on(marks, place, &theirs, &to_theirs, &other_style), Some(i), None);
                }
            }
        }
        // One that either deleted stays deleted.
        let (Some(m), Some(t)) = (m, t) else { continue };
        let (Some(was), Some(edited), Some(&(c, _)), Some(marks)) = (was.marks(place), mine.marks(m), theirs.chars.get(t), theirs.marks(t)) else {
            continue;
        };
        put(c, &joined(was, edited, marks), Some(m), Some(t));
    }
    let last = |t: &TextData| -> KdmResult<Marks> { Ok(final_mark(t)?.map(|v| (LIST.to_owned(), v)).into_iter().collect()) };
    runs.push("\n", &joined(&last(base)?, &last(edited)?, &last(other)?));

    let kept = joined(&settings(base)?, &settings(edited)?, &settings(other)?).into_owned();
    let mut text: TextData = serde_json::from_value(Value::Object(kept.into_iter().collect())).map_err(kdm_err)?;
    text.style = style_from(&joined(&base_style, &my_style, &other_style));
    apply_runs(&mut text, &runs.out);
    Ok(Rejoined { text, splices, places: now })
}

/// Whether two texts give the same field (characters, styles, paragraphs).
pub fn same_field(a: &TextData, b: &TextData) -> bool {
    a.characters == b.characters && a.style == b.style && a.runs == b.runs && a.paragraphs == b.paragraphs && a.list == b.list
}

#[cfg(test)]
mod tests {
    use super::*;
    use kition_design_doc::ListStyle;

    fn text(chars: &str) -> TextData {
        TextData::new(chars)
    }

    #[test]
    fn every_style_field_is_one_mark() {
        let mut s =
            TextStyle { fills: Some(Vec::new()), link: Some("https://example.com".into()), style_id: Some("S:1".into()), ..TextStyle::default() };
        s.variations.insert("wght".into(), 550.0);
        s.set_look(|l| l.skip_ink = !l.skip_ink);
        let Value::Object(map) = serde_json::to_value(&s).unwrap() else { panic!() };
        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
        let mut declared: Vec<&str> = CHAR_MARKS.iter().map(|(k, _)| *k).collect();
        declared.sort_unstable();
        let mut keys = keys;
        keys.sort_unstable();
        assert_eq!(keys, declared, "every TextStyle field has a mark");
        assert_eq!(style_from(&char_marks(&s).unwrap()), s);
    }

    #[test]
    fn the_schema_declares_every_mark() {
        let schema: Value = serde_json::from_str(crate::SCHEMA_JSON).unwrap();
        let marks = schema["types"]["Node"]["fields"]["text"]["marks"].as_object().cloned().unwrap();
        for (_, mark) in CHAR_MARKS {
            assert_eq!(marks.get(*mark).and_then(|m| m["expand"].as_str()), Some("after"), "{mark}");
        }
        assert_eq!(marks.get(LIST).and_then(|m| m["expand"].as_str()), Some("none"));
        assert_eq!(marks.len(), CHAR_MARKS.len() + 1);
    }

    #[test]
    fn a_text_reads_back_with_its_runs_and_paragraphs() {
        let mut t = text("Hello world\nsecond\n\nlast");
        t.restyle(6, 11, |s| s.font_style = "Bold".into());
        t.restyle(12, 14, |s| s.font_size = 30.0);
        t.set_para_lists(12, 12, |p| {
            p.list = ListStyle::Bulleted;
            p.indent = 1;
        });
        let runs = field_runs(&t).unwrap();
        assert!(runs.last().unwrap().insert.ends_with('\n'));
        let mut back = TextData { characters: String::new(), runs: Vec::new(), paragraphs: Vec::new(), ..t.clone() };
        apply_runs(&mut back, &runs);
        assert_eq!(back.characters, t.characters);
        assert_eq!(back.runs, t.runs);
        assert_eq!((0..4).map(|p| back.para_list(p)).collect::<Vec<_>>(), (0..4).map(|p| t.para_list(p)).collect::<Vec<_>>());
    }

    #[test]
    fn the_last_paragraph_keeps_its_list_on_the_final_break() {
        let mut t = text("a\nb");
        t.set_para_lists(2, 2, |p| p.list = ListStyle::Numbered);
        let runs = field_runs(&t).unwrap();
        let last = runs.last().unwrap();
        assert_eq!(last.insert, "\n");
        assert!(last.attributes.contains_key(LIST));
        let mut back = TextData { characters: String::new(), paragraphs: Vec::new(), ..t.clone() };
        apply_runs(&mut back, &runs);
        assert_eq!(back.para_list(1).list, ListStyle::Numbered);
        assert_eq!(back.para_list(0).list, ListStyle::None);
    }

    #[test]
    fn an_empty_text_is_one_break() {
        let t = text("");
        let runs = field_runs(&t).unwrap();
        assert_eq!(runs, vec![TextRun::new("\n")]);
        let mut back = t.clone();
        apply_runs(&mut back, &runs);
        assert_eq!(back, t);
    }

    #[test]
    fn a_text_without_its_final_break_reads_whole() {
        let mut t = text("");
        apply_runs(&mut t, &[TextRun::new("ab\ncd")]);
        assert_eq!(t.characters, "ab\ncd");
        assert!(t.runs.is_empty());
    }

    #[test]
    fn marks_are_absolute_so_a_base_change_leaves_marked_characters_alone() {
        // The base style is `kind`'s: characters carry their whole style, never a difference.
        let t = text("ab");
        let runs = runs_of(&t).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].attributes.get("fontSize"), Some(&serde_json::json!(12.0)));
        let mut bigger = t.clone();
        bigger.style.font_size = 20.0;
        apply_runs(&mut bigger, &runs);
        assert_eq!(bigger.style_at(0).font_size, 12.0);
        assert_eq!(bigger.runs.len(), 1, "the characters keep their size; the base is 20");
    }

    /// `base` edited by both: the characters, and where a caret at `at` of `mine` is.
    fn both(base: &str, mine: &str, theirs: &str, at: usize) -> (String, usize) {
        let joined = rejoin(&text(base), (&text(mine), None), (&text(theirs), None)).unwrap();
        assert!(joined.text.runs.is_empty(), "one style: {:?}", joined.text.runs);
        let caret = joined.caret(at);
        (joined.text.characters, caret)
    }

    #[test]
    fn characters_both_wrote_are_there() {
        assert_eq!(both("one", "one two", "Big one", 7), ("Big one two".into(), 11));
        assert_eq!(both("one", "one two", "one six", 7), ("one six two".into(), 11), "at the same place: after theirs");
        assert_eq!(both("one end", "one two end", "one six end", 7), ("one six two end".into(), 11));
        assert_eq!(both("one", "two", "one!", 3), ("two!".into(), 3), "one word written over");
        assert_eq!(both("", "mine", "theirs", 4), ("theirsmine".into(), 10));
        assert_eq!(both("a b c", "a b c!", "c", 6), ("c!".into(), 2), "the caret after what is left");
        assert_eq!(both("abcd", "aXbcd", "aYZ", 2), ("aXYZ".into(), 2), "beside the letter it was typed after");
        assert_eq!(both("ab\ncd", "ab\ncd\nef", "ab\nxcd", 8), ("ab\nxcd\nef".into(), 9));
    }

    #[test]
    fn characters_either_deleted_are_gone() {
        assert_eq!(both("one two", "one", "one two!", 3), ("one!".into(), 3));
        assert_eq!(both("one two", "one two three", "two", 13), ("two three".into(), 9));
        assert_eq!(both("one two", "two", "one", 0), (String::new(), 0));
        assert_eq!(both("one two", "", "one new two", 0), ("new ".into(), 0), "but what the other one wrote is not");
    }

    /// Written over the same characters or beside them, the words of the two stand in one order,
    /// whichever of the two is here.
    #[test]
    fn words_written_over_others_stay_where_those_were() {
        assert_eq!(both("abc", "X", "abc!", 1), ("X!".into(), 1));
        assert_eq!(both("abc", "abc!", "X", 4), ("X!".into(), 2));
        assert_eq!(both("abc def", "XYZ def", "abc, def", 3), ("XYZ, def".into(), 3));
        assert_eq!(both("abc def", "abc, def", "XYZ def", 4), ("XYZ, def".into(), 4));
        assert_eq!(both("abc def", "abc XYZ", ">abc def", 7), (">abc XYZ".into(), 8));
        assert_eq!(both("abc", "X", "Y", 1), ("YX".into(), 2), "both wrote over it: theirs first");
    }

    /// `edits` (from, to, what is written) done one after the other to `base`: the text, and them.
    fn done(base: &str, edits: &[(usize, usize, &str)]) -> (TextData, Splices) {
        let mut t = text(base);
        let mut splices = Splices::new(t.char_count());
        for (from, to, with) in edits {
            t.replace_range(*from, *to, with);
            splices.replace(*from, *to, with.chars().count());
        }
        (t, splices)
    }

    /// What was typed is put together edit by edit: a letter that stands twice, or much written at
    /// one end and a little at the other, is not taken for something else.
    #[test]
    fn what_each_did_counts_not_what_the_texts_look_like() {
        // The first `a` is deleted here and the second one there: none is left.
        let (mine, my_splices) = done("aab", &[(0, 1, "")]);
        let (theirs, their_splices) = done("aab", &[(1, 2, "")]);
        let joined = rejoin(&text("aab"), (&mine, Some(&my_splices)), (&theirs, Some(&their_splices))).unwrap();
        assert_eq!(joined.text.characters, "b");
        // Another `l` typed between the two, and a word written after the first of them.
        let (mine, my_splices) = done("ball", &[(3, 3, "l")]);
        let (theirs, their_splices) = done("ball", &[(4, 4, " two")]);
        let joined = rejoin(&text("ball"), (&mine, Some(&my_splices)), (&theirs, Some(&their_splices))).unwrap();
        assert_eq!((joined.text.characters.as_str(), joined.caret(4)), ("balll two", 4));

        // A long paste at the start and a letter at the end, while the other one deletes the middle.
        let paste = "x".repeat(1024);
        let (mine, splices) = done("abc", &[(0, 0, &paste), (1027, 1027, "!")]);
        let theirs = text("ac");
        let joined = rejoin(&text("abc"), (&mine, Some(&splices)), (&theirs, None)).unwrap();
        assert_eq!(joined.text.characters, format!("{paste}ac!"), "the deleted letter stays deleted");
        assert_eq!(joined.caret(1028), 1027);
    }

    /// The edits of what is put together are those done here, on the other one's text now: the next
    /// change of theirs is put together with them as well.
    #[test]
    fn a_second_change_of_theirs_finds_the_edits_still_known() {
        let (mine, splices) = done("abc", &[(0, 3, "X"), (1, 1, "Y")]);
        let first = text("abc!");
        let joined = rejoin(&text("abc"), (&mine, Some(&splices)), (&first, None)).unwrap();
        assert_eq!(joined.text.characters, "XY!");
        assert!(joined.splices.explains("abc!", "XY!"));
        assert_eq!(joined.splices, done("abc!", &[(0, 3, "XY")]).1);
        let second = text(">abc!?");
        let joined = rejoin(&first, (&joined.text, Some(&joined.splices)), (&second, None)).unwrap();
        assert_eq!(joined.text.characters, ">XY!?");
    }

    #[test]
    fn edits_that_do_not_make_the_text_are_not_taken() {
        let edit = |index: usize, delete: usize, insert: &str| TextEdit { index, delete, insert: insert.into() };
        let (before, after) = (text("aab"), text("ab!"));
        let edits = [edit(1, 1, ""), edit(2, 0, "!")];
        assert_eq!(Splices::of_edits(&before, &after, &edits), Some(done("aab", &[(1, 2, ""), (2, 2, "!")]).1));
        assert_eq!(Splices::of_edits(&before, &after, &edits[..1]), None, "one is missing");
        assert_eq!(Splices::of_edits(&before, &after, &[edit(7, 1, "")]), None);
        assert_eq!(Splices::of_edits(&text("a"), &text(""), &[edit(0, 2, ""), edit(0, 0, "\n")]), None, "the final break written anew");
        assert_eq!(Splices::of_edits(&text("a"), &text(""), &[edit(0, 1, "")]), Some(done("a", &[(0, 1, "")]).1));
        // Splices that are not those of the text are left aside.
        let (_, other) = done("aab", &[(0, 1, "")]);
        let joined = rejoin(&before, (&text("aabc"), Some(&other)), (&after, None)).unwrap();
        assert_eq!(joined.text.characters, "ab!c");
    }

    /// The ends of a selection hold to the selected text.
    #[test]
    fn a_selection_holds_to_its_text() {
        let select = |base: &str, mine: &str, theirs: &str, anchor: usize, caret: usize| {
            let joined = rejoin(&text(base), (&text(mine), None), (&text(theirs), None)).unwrap();
            let (anchor, caret) = joined.selection(anchor, caret);
            (joined.text.characters, anchor, caret)
        };
        assert_eq!(select("ab", "ab!", "aXb", 1, 2), ("aXb!".into(), 2, 3), "`b` alone");
        assert_eq!(select("ab", "ab!", "aXb", 2, 1), ("aXb!".into(), 3, 2), "and in its direction");
        assert_eq!(select("abc", "abc!", "abXc", 1, 2), ("abXc!".into(), 1, 2), "at its other end too");
        assert_eq!(select("abcd", "abcd!", "abXcd", 1, 3), ("abXcd!".into(), 1, 4), "what is written inside is in it");
        assert_eq!(select("abcd", "abcd!", "ad", 1, 3), ("ad!".into(), 1, 1), "nothing of it is left");
        assert_eq!(select("abcd", "abcd!", "acd", 1, 3), ("acd!".into(), 1, 2));

        // The same where nothing was typed yet; a caret alone goes behind what is written at it.
        let after = |before: &str, after: &str, anchor: usize, caret: usize| Splices::between(before, after).selection(anchor, caret);
        assert_eq!(after("ab", "aXb", 1, 2), (2, 3));
        assert_eq!(after("ab", "aXb", 2, 1), (3, 2));
        assert_eq!(after("ab", "abX", 1, 2), (1, 2));
        assert_eq!(after("ab", "aXb", 1, 1), (2, 2));
        assert_eq!(after("ab", "abX", 2, 2), (3, 3));
        assert_eq!(after("abc", "a", 1, 2), (1, 1));
    }

    #[test]
    fn styles_both_set_are_there() {
        let base = text("one two");
        let mut mine = base.clone();
        mine.restyle(4, 7, |s| s.font_style = "Bold".into());
        mine.replace_range(7, 7, " three");
        let mut theirs = base.clone();
        theirs.restyle(0, 7, |s| s.font_size = 40.0);
        theirs.replace_range(0, 0, "Big ");
        theirs.align_h = kition_design_doc::TextAlignH::Center;
        let joined = rejoin(&base, (&mine, None), (&theirs, None)).unwrap().text;
        assert_eq!(joined.characters, "Big one two three");
        assert_eq!((joined.style.font_size, joined.align_h), (40.0, kition_design_doc::TextAlignH::Center));
        for (i, bold) in [(0, false), (4, false), (8, true), (10, true), (16, true)] {
            let style = joined.style_at(i);
            assert_eq!((style.font_size, style.font_style == "Bold"), (40.0, bold), "character {i}");
        }
        assert_eq!(rejoin(&base, (&theirs, None), (&mine, None)).unwrap().text, joined, "whichever of the two is here");
        assert_eq!(rejoin(&base, (&mine, None), (&base, None)).unwrap().text, canonical(&mine), "with no change of theirs, the text as edited");
        assert_eq!(rejoin(&base, (&base, None), (&theirs, None)).unwrap().text, canonical(&theirs));
    }

    #[test]
    fn a_list_made_beside_typing_is_kept() {
        let base = text("a\nb");
        let mut mine = base.clone();
        mine.replace_range(3, 3, "\nc");
        let mut theirs = base.clone();
        theirs.set_para_lists(0, 0, |p| p.list = ListStyle::Bulleted);
        let joined = rejoin(&base, (&mine, None), (&theirs, None)).unwrap().text;
        assert_eq!(joined.characters, "a\nb\nc");
        assert_eq!((0..3).map(|p| joined.para_list(p).list).collect::<Vec<_>>(), [ListStyle::Bulleted, ListStyle::None, ListStyle::None]);
    }

    #[test]
    fn canonical_form_is_stable() {
        let mut t = text("abc\ndef");
        t.restyle(1, 2, |s| s.font_size = 40.0);
        let c = canonical(&t);
        assert_eq!(canonical(&c), c);
        assert_eq!((0..7).map(|i| c.style_at(i).clone()).collect::<Vec<_>>(), (0..7).map(|i| t.style_at(i).clone()).collect::<Vec<_>>());
    }
}
