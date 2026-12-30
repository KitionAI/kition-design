//! The rules every design keeps, and the repair of one that does not: run after a file opens, after an
//! import of changes, an undo or a redo, and at the end of a merge. Commands refuse to break a rule;
//! two edits that are each fine can still break one together. A healthy design writes nothing.
//!
//! What is written depends only on the state, and every choice between equals goes by id, so two KDM
//! states that see the same design write the same repair.
//!
//! | Rule | Broken | Repair |
//! | --- | --- | --- |
//! | V1 | a list names an object there is not, or one a second time | drop the entry |
//! | V2 | an object nothing holds | delete it |
//! | V3 | no page | add an empty one |
//! | V4 | layers in a layer that is no frame and no group, or deeper than [`MAX_DEPTH`] | delete them |
//! | V5 | a page that is another size of itself, of a page there is not, or of one that is another size | it stands for itself: what it left out is written into it |
//! | V6 | a layer that came from one its page's source does not hold, or of another kind | it stands for itself, as in V5 |
//! | V7 | a size or a place that is no number or out of range | the nearest in range |
//! | V8 | parts of a text that overlap, are out of order or lie beyond its end | sorted, cut to the words, and what is left empty dropped |
//!
//! A layer that names a brand color, a text style or a picture there is not is kept, and `design_check`
//! reports it, so the undo of the deletion brings all back.

use std::collections::{BTreeMap, BTreeSet};

use kition_kit::kdm::{ObjectId, Tx};
use kition_kit::session::Result;
use serde_json::{Value, json};

use crate::view::DEFAULT_SIZE;
use crate::{MAX_DEPTH, MAX_DISTANCE, MAX_SIDE, MIN_SIDE, first_page_id, page_fields, root_id, types};

/// What a layer takes from the one it came from when it leaves it out. Its name and its kind are always its own.
pub const FOLLOWED: [&str; 30] = [
    "position",
    "size",
    "rotation",
    "opacity",
    "blendMode",
    "fill",
    "fillSwatch",
    "stroke",
    "strokeSwatch",
    "effects",
    "corners",
    "geometry",
    "text",
    "textStyle",
    "fontFamily",
    "fontWeight",
    "fontSize",
    "color",
    "colorSwatch",
    "align",
    "verticalAlign",
    "lineSpacing",
    "letterSpacing",
    "ranges",
    "asset",
    "crop",
    "focus",
    "layout",
    "sizing",
    "clip",
];

/// What of that is how a layer is arranged, and not its words or its look: another size has its own.
pub const ARRANGED: [&str; 7] = ["position", "size", "rotation", "align", "verticalAlign", "layout", "sizing"];

struct Repair<'a, 'b> {
    tx: &'a mut Tx<'b>,
    wrote: bool,
}

/// Runs the rules on the transaction's state; answers whether it wrote anything.
pub fn repair(tx: &mut Tx<'_>) -> Result<bool> {
    if !tx.exists(&root_id()) {
        return Ok(false);
    }
    let mut repair = Repair { tx, wrote: false };
    repair.holders()?;
    repair.sources()?;
    repair.numbers()?;
    repair.ranges()?;
    Ok(repair.wrote)
}

/// Writes into `layer` everything it takes from the one it came from, and lets go of that one: it looks as it did.
pub fn stand_alone(tx: &mut Tx<'_>, layer: &ObjectId) -> Result<()> {
    let source = tx.get(layer, "source")?.as_str().map(ObjectId::from_string);
    if let Some(source) = source.filter(|id| tx.exists(id)) {
        let own = |tx: &Tx<'_>, field: &str| tx.get(layer, field).ok().filter(|value| !value.is_null());
        let scale = own(tx, "sourceScale").and_then(|scale| scale.as_f64()).unwrap_or(1.0);
        let paired = |tx: &Tx<'_>, field: &str| match field {
            "fill" | "fillSwatch" => own(tx, "fill").or_else(|| own(tx, "fillSwatch")).is_some(),
            "color" | "colorSwatch" => own(tx, "color").or_else(|| own(tx, "colorSwatch")).is_some(),
            _ => own(tx, field).is_some(),
        };
        let taken: Vec<(&str, Value)> = FOLLOWED
            .into_iter()
            .filter(|field| !paired(tx, field))
            .filter_map(|field| Some((field, tx.get(&source, field).ok().filter(|value| !value.is_null())?)))
            .collect();
        for (field, value) in taken {
            tx.set(layer, field, larger(field, value, scale))?;
        }
        // A size that comes from a text style, or from nowhere, is one of its own now.
        let is_text = own(tx, "kind").is_some_and(|kind| kind == json!("text"));
        if is_text && scale != 1.0 && own(tx, "fontSize").is_none() {
            let style = own(tx, "textStyle").and_then(|style| style.as_str().map(ObjectId::from_string));
            let size = style.and_then(|style| tx.get(&style, "fontSize").ok()?.as_f64()).unwrap_or(DEFAULT_SIZE);
            tx.set(layer, "fontSize", json!(size * scale))?;
        }
    }
    for field in ["source", "sourceScale"] {
        if !tx.get(layer, field)?.is_null() {
            tx.set(layer, field, Value::Null)?;
        }
    }
    Ok(())
}

/// How wide a line that says nothing of it is.
pub const LINE_WIDTH: f64 = 1.0;

/// The value of a layer's field with all lengths in it but its place and its size `scale` times as long.
pub fn larger(field: &str, mut value: Value, scale: f64) -> Value {
    if scale == 1.0 {
        return value;
    }
    let by = |value: &mut Value| {
        if let Some(length) = value.as_f64() {
            *value = json!(length * scale);
        }
    };
    match field {
        "fontSize" => by(&mut value),
        "ranges" => value.as_array_mut().into_iter().flatten().filter_map(|range| range.get_mut("fontSize")).for_each(by),
        "corners" => value.as_object_mut().into_iter().flatten().for_each(|(_, radius)| by(radius)),
        "stroke" => {
            let width = value.get("width").and_then(Value::as_f64).unwrap_or(LINE_WIDTH);
            if let Some(stroke) = value.as_object_mut() {
                stroke.insert("width".into(), json!(width * scale));
            }
        }
        "effects" => {
            for effect in ["shadow", "innerShadow", "glow"] {
                for length in ["blur", "distance", "size"] {
                    value.get_mut(effect).and_then(|effect| effect.get_mut(length)).into_iter().for_each(by);
                }
            }
            value.get_mut("softEdge").into_iter().for_each(by);
        }
        "layout" => {
            value.get_mut("gap").into_iter().for_each(by);
            value.get_mut("padding").and_then(Value::as_object_mut).into_iter().flatten().for_each(|(_, side)| by(side));
        }
        _ => {}
    }
    value
}

/// The layers of `holder` and all in them, each after the one that holds it.
pub fn layers_in(tx: &Tx<'_>, holder: &ObjectId) -> Vec<ObjectId> {
    let (mut all, mut seen) = (Vec::new(), BTreeSet::new());
    let mut open: Vec<ObjectId> = tx.list_items(holder, "layers").unwrap_or_default();
    open.reverse();
    while let Some(id) = open.pop() {
        if !tx.exists(&id) || !seen.insert(id.clone()) {
            continue;
        }
        open.extend(tx.list_items(&id, "layers").unwrap_or_default().into_iter().rev());
        all.push(id);
    }
    all
}

impl Repair<'_, '_> {
    fn set(&mut self, id: &ObjectId, field: &str, value: Value) -> Result<()> {
        self.wrote = true;
        Ok(self.tx.set(id, field, value)?)
    }

    fn get(&self, id: &ObjectId, field: &str) -> Value {
        self.tx.get(id, field).unwrap_or(Value::Null)
    }

    fn reference(&self, id: &ObjectId, field: &str) -> Option<ObjectId> {
        self.get(id, field).as_str().map(ObjectId::from_string)
    }

    fn of_type(&self, ty: &str) -> Vec<ObjectId> {
        let mut ids = self.tx.objects_of_type(ty);
        ids.sort();
        ids
    }

    /// V1: answers what stays in the list.
    fn list(&mut self, holder: &ObjectId, field: &str, seen: &mut BTreeSet<ObjectId>) -> Result<Vec<ObjectId>> {
        let items = self.tx.list_items(holder, field)?;
        let mut kept = Vec::with_capacity(items.len());
        let mut doomed = Vec::new();
        for (at, id) in items.into_iter().enumerate() {
            if self.tx.exists(&id) && seen.insert(id.clone()) { kept.push(id) } else { doomed.push(at) }
        }
        for at in doomed.into_iter().rev() {
            self.wrote = true;
            self.tx.list_remove(holder, field, at)?;
        }
        Ok(kept)
    }

    /// V1 to V4.
    fn holders(&mut self) -> Result<()> {
        let root = root_id();
        let mut seen = BTreeSet::new();
        for field in ["swatches", "textStyles"] {
            self.list(&root, field, &mut seen)?;
        }
        let mut pages = self.list(&root, "pages", &mut seen)?;
        if pages.is_empty() {
            self.wrote = true;
            let id = first_page_id();
            if !self.tx.exists(&id) {
                self.tx.create_with_id(types::PAGE, &id, page_fields("Page 1", 1080.0, 1080.0))?;
            }
            self.tx.list_insert(&root, "pages", 0, &id)?;
            seen.insert(id.clone());
            pages.push(id);
        }
        let mut open: Vec<(ObjectId, usize)> = pages.into_iter().rev().map(|page| (page, 0)).collect();
        while let Some((holder, depth)) = open.pop() {
            let holds = depth == 0 || matches!(self.get(&holder, "kind").as_str(), Some("frame" | "group"));
            if !holds || depth >= MAX_DEPTH {
                // What it lists is held by nothing then, and goes with V2.
                for at in (0..self.tx.list_items(&holder, "layers")?.len()).rev() {
                    self.wrote = true;
                    self.tx.list_remove(&holder, "layers", at)?;
                }
                continue;
            }
            let layers = self.list(&holder, "layers", &mut seen)?;
            open.extend(layers.into_iter().rev().map(|layer| (layer, depth + 1)));
        }
        for ty in [types::PAGE, types::LAYER, types::SWATCH, types::TEXT_STYLE] {
            for id in self.of_type(ty) {
                if !seen.contains(&id) && self.tx.exists(&id) {
                    self.wrote = true;
                    self.tx.delete(&id)?;
                }
            }
        }
        Ok(())
    }

    /// V5 and V6.
    fn sources(&mut self) -> Result<()> {
        let pages = self.tx.list_items(&root_id(), "pages")?;
        let sources: BTreeMap<ObjectId, ObjectId> = pages.iter().filter_map(|page| Some((page.clone(), self.reference(page, "source")?))).collect();
        for page in &pages {
            let source = sources.get(page).filter(|source| pages.contains(source) && !sources.contains_key(source) && *source != page);
            if source.is_none() && sources.contains_key(page) {
                self.page_alone(page)?;
            }
            let from: BTreeSet<ObjectId> = source.map(|source| layers_in(self.tx, source).into_iter().collect()).unwrap_or_default();
            for layer in layers_in(self.tx, page) {
                let Some(came) = self.reference(&layer, "source") else { continue };
                if !from.contains(&came) || self.get(&came, "kind") != self.get(&layer, "kind") {
                    self.wrote = true;
                    stand_alone(self.tx, &layer)?;
                }
            }
        }
        Ok(())
    }

    /// The page stands for itself: its background is written into it.
    fn page_alone(&mut self, page: &ObjectId) -> Result<()> {
        let bare = self.get(page, "fill").is_null() && self.get(page, "fillSwatch").is_null();
        if let Some(source) = self.reference(page, "source").filter(|source| bare && self.tx.exists(source)) {
            for field in ["fill", "fillSwatch"] {
                let value = self.get(&source, field);
                if !value.is_null() {
                    self.set(page, field, value)?;
                }
            }
        }
        self.set(page, "source", Value::Null)
    }

    /// V7.
    fn numbers(&mut self) -> Result<()> {
        for page in self.of_type(types::PAGE) {
            self.pair(&page, "size", ["width", "height"], MIN_SIDE, MAX_SIDE, 1080.0)?;
        }
        for layer in self.of_type(types::LAYER) {
            let follows = !self.get(&layer, "source").is_null();
            for (field, names, least, instead) in [("size", ["width", "height"], 0.0, 100.0), ("position", ["x", "y"], -MAX_DISTANCE, 0.0)] {
                if !(follows && self.get(&layer, field).is_null()) {
                    self.pair(&layer, field, names, least, MAX_DISTANCE, instead)?;
                }
            }
        }
        Ok(())
    }

    fn pair(&mut self, id: &ObjectId, field: &str, names: [&str; 2], least: f64, most: f64, instead: f64) -> Result<()> {
        let held = self.get(id, field);
        let right = |name: &str| held.get(name).and_then(Value::as_f64).map_or(instead, |number| number.clamp(least, most));
        let [first, second] = names.map(right);
        let same = |name: &str, number: f64| held.get(name).and_then(Value::as_f64) == Some(number);
        let [one, other] = names;
        if same(one, first) && same(other, second) {
            return Ok(());
        }
        self.set(id, field, json!({ one: first, other: second }))
    }

    /// V8, for the layers whose words are their own: those of a page of another size follow both.
    fn ranges(&mut self) -> Result<()> {
        for layer in self.of_type(types::LAYER) {
            let Value::Array(ranges) = self.get(&layer, "ranges") else { continue };
            let mut text = self.get(&layer, "text");
            if text.is_null()
                && let Some(source) = self.reference(&layer, "source")
            {
                text = self.get(&source, "text");
            }
            let count = text.as_str().map_or(0, |text| text.chars().count());
            let kept = in_order(&ranges, count);
            if kept != ranges {
                self.set(&layer, "ranges", if kept.is_empty() { Value::Null } else { Value::Array(kept) })?;
            }
        }
        Ok(())
    }
}

/// `ranges` sorted, cut to `count` characters and to where the one before ends, without empty ones.
pub fn in_order(ranges: &[Value], count: usize) -> Vec<Value> {
    let at = |range: &Value, name: &str| range.get(name).and_then(Value::as_u64).map_or(0, |at| (at as usize).min(count));
    let mut sorted: Vec<&Value> = ranges.iter().filter(|range| range.is_object()).collect();
    sorted.sort_by_key(|range| (at(range, "start"), at(range, "end")));
    let mut kept = Vec::with_capacity(sorted.len());
    let mut from = 0;
    for range in sorted {
        let (start, end) = (at(range, "start").max(from), at(range, "end"));
        if start < end
            && let Some(mut members) = range.as_object().cloned()
        {
            members.insert("start".into(), json!(start));
            members.insert("end".into(), json!(end));
            kept.push(Value::Object(members));
            from = end;
        }
    }
    kept
}
