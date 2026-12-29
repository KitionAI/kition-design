//! What is read of a design: its structure, a layer with all it has, the fonts there are.

use std::collections::BTreeSet;

use kition_design_kdm::view::{Look, Sizing, Words};
use kition_design_kdm::{DesignModel, Kind, Page, types};
use kition_design_scene::{Placed, Spot, sheet, svg};
use kition_design_text::fonts;
use kition_kit::kdm::ObjectId;
use serde_json::{Map, Value, json};

use crate::params::{Params, Result, missing, typed};

/// How much of a text the structure says.
const SHOWN: usize = 200;

/// An object without the members that say nothing.
fn said<const N: usize>(members: [(&str, Value); N]) -> Value {
    let empty = |value: &Value| {
        value.is_null() || *value == json!(false) || value.as_array().is_some_and(Vec::is_empty) || value.as_object().is_some_and(Map::is_empty)
    };
    Value::Object(members.into_iter().filter(|(_, value)| !empty(value)).map(|(name, value)| (name.to_owned(), value)).collect())
}

fn reference(ty: &str, value: Option<&Value>) -> Value {
    value.and_then(Value::as_str).map_or(Value::Null, |id| typed(ty, &ObjectId::from_string(id)))
}

/// `value` with the ids in it as they are read and written.
fn with_ids(field: &str, value: &Value) -> Value {
    match field {
        "fillSwatch" | "strokeSwatch" | "colorSwatch" => reference(types::SWATCH, Some(value)),
        "textStyle" => reference(types::TEXT_STYLE, Some(value)),
        "source" => reference(types::LAYER, Some(value)),
        "ranges" => {
            let mut ranges = value.clone();
            for range in ranges.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
                if let Some(id) = range.get("colorSwatch").cloned() {
                    range.insert("colorSwatch".into(), reference(types::SWATCH, Some(&id)));
                }
            }
            ranges
        }
        _ => value.clone(),
    }
}

/// A layer in the structure: what it is, where it lies and what is in it.
fn outline(placed: &Placed<'_>) -> Value {
    let layer = placed.layer;
    let text = layer.words.as_ref().map(|words| words.text.as_str()).or((layer.kind == Kind::Code).then_some(layer.content.as_str()));
    let short =
        text.map(|text| if text.chars().count() > SHOWN { format!("{}…", text.chars().take(SHOWN).collect::<String>()) } else { text.to_owned() });
    said([
        ("id", typed(types::LAYER, &layer.id)),
        ("kind", json!(layer.kind.word())),
        ("name", json!(layer.name)),
        ("frame", svg::frame(placed)),
        ("text", json!(short)),
        ("fontSize", json!(layer.words.as_ref().map(|words| svg_number(words.look.size)))),
        ("direction", json!(layer.layout.as_ref().map(|layout| if layout.vertical { "vertical" } else { "horizontal" }))),
        ("hidden", json!(layer.hidden)),
        ("locked", json!(layer.locked)),
        ("source", reference(types::LAYER, layer.own.get("source"))),
        ("layers", placed.layers.iter().map(outline).collect()),
    ])
}

fn svg_number(value: f64) -> f64 {
    kition_design_scene::paint::num(value)
}

fn page(page: &Page) -> Value {
    said([
        ("id", typed(types::PAGE, &page.id)),
        ("name", json!(page.name)),
        ("size", json!({ "width": page.size.width, "height": page.size.height })),
        ("fill", page.own.get("fill").cloned().unwrap_or_default()),
        ("fillSwatch", reference(types::SWATCH, page.own.get("fillSwatch"))),
        ("source", reference(types::PAGE, page.own.get("source"))),
        ("layers", sheet(page).layers.iter().map(outline).collect()),
    ])
}

/// `file.inspect`: the pages with their layers from back to front, and the brand.
pub fn design(model: &DesignModel) -> Value {
    let swatches: Vec<Value> =
        model.swatches.iter().map(|swatch| json!({ "id": typed(types::SWATCH, &swatch.id), "name": swatch.name, "color": swatch.color })).collect();
    let style = |style: &kition_design_kdm::TextStyle| {
        let mut value = Map::from_iter([("id".to_owned(), typed(types::TEXT_STYLE, &style.id)), ("name".to_owned(), json!(style.name))]);
        value.extend(style.own.iter().filter(|(name, _)| *name != "name").map(|(name, value)| (name.clone(), with_ids(name, value))));
        Value::Object(value)
    };
    json!({
        "name": model.name,
        "pages": model.pages.iter().map(page).collect::<Vec<_>>(),
        "swatches": swatches,
        "textStyles": model.text_styles.iter().map(style).collect::<Vec<_>>(),
    })
}

fn look(look: &Look) -> Value {
    json!({ "fontFamily": look.family, "fontWeight": look.weight, "fontSize": svg_number(look.size), "color": look.color, "letterSpacing": look.letter_spacing })
}

fn words(words: &Words) -> [(&'static str, Value); 5] {
    [
        ("text", json!(words.text)),
        ("align", json!(words.align)),
        ("verticalAlign", json!(words.vertical_align)),
        ("lineSpacing", json!(words.line_spacing)),
        ("look", look(&words.look)),
    ]
}

/// `layer.get`: every field a layer holds itself, by the names the commands take, and what it is drawn with.
pub fn layer(model: &DesignModel, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    let (page, layer) = model.layer(&id).ok_or_else(|| missing(types::LAYER, &id))?;
    let sheet = sheet(page);
    let every = sheet.every();
    let (placed, spot) = every.iter().find(|(placed, _)| placed.layer.id == id).ok_or_else(|| missing(types::LAYER, &id))?;
    let mut value = Map::from_iter([("id".to_owned(), typed(types::LAYER, &id)), ("page".to_owned(), typed(types::PAGE, &page.id))]);
    if let Some(holder) = model.holder_of(&id) {
        value.insert("parent".into(), typed(if model.page(holder).is_some() { types::PAGE } else { types::LAYER }, holder));
    }
    value.insert("frame".into(), svg::frame(placed));
    let [left, top, right, bottom] = spot.bounds(placed.size).map(svg_number);
    value.insert("bounds".into(), json!({ "x": left, "y": top, "width": svg_number(right - left), "height": svg_number(bottom - top) }));
    value.extend(
        layer.own.iter().filter(|(name, _)| !["position", "size"].contains(&name.as_str())).map(|(name, held)| (name.clone(), with_ids(name, held))),
    );
    let mut drawn: Map<String, Value> = Map::new();
    if let Some(held) = &layer.words {
        for (name, held) in words(held) {
            match held {
                Value::Object(look) if name == "look" => drawn.extend(look),
                held => {
                    drawn.insert(name.to_owned(), held);
                }
            }
        }
        if let Some(laid) = &placed.words {
            drawn.insert("lines".into(), json!(laid.lines.len()));
            drawn.insert("textHeight".into(), json!(svg_number(laid.height)));
        }
    }
    for (name, held) in [("fill", &layer.fill), ("stroke", &layer.stroke), ("effects", &layer.effects)] {
        if let Some(held) = held {
            drawn.insert(name.to_owned(), held.clone());
        }
    }
    if let Some(source) = layer.source.as_ref().and_then(|source| model.layer(source)) {
        let inherited: BTreeSet<&String> = source
            .1
            .own
            .keys()
            .filter(|name| kition_design_kdm::validate::FOLLOWED.contains(&name.as_str()) && !layer.own.contains_key(*name))
            .collect();
        value.insert("inherited".into(), json!(inherited));
    }
    value.insert("drawn".into(), Value::Object(drawn));
    value.insert("layers".into(), layer.layers.iter().map(|inner| typed(types::LAYER, &inner.id)).collect());
    if layer.sizing == [Sizing::Fixed; 2] {
        value.remove("sizing");
    }
    Ok(Value::Object(value))
}

/// Where a layer lies: what a command that made or changed it answers.
pub fn frame_of(model: &DesignModel, id: &ObjectId) -> Option<Value> {
    let page = model.page_of(id)?;
    let sheet = sheet(page);
    let every = sheet.every();
    every.iter().find(|(placed, _)| placed.layer.id == *id).map(|(placed, _)| svg::frame(placed))
}

/// The box on its page of a layer or a page, for whoever draws a part of it: left, top, right, bottom.
pub fn bounds_of<'a>(model: &'a DesignModel, id: &ObjectId) -> Option<(&'a Page, [f64; 4])> {
    let page = model.page_of(id)?;
    if page.id == *id {
        return Some((page, [0.0, 0.0, page.size.width, page.size.height]));
    }
    let sheet = sheet(page);
    let mut found = None;
    for layer in &sheet.layers {
        layer.each(Spot::default(), &mut |placed, spot| {
            if placed.layer.id == *id {
                found = Some(spot.bounds(placed.size));
            }
        });
    }
    found.map(|bounds| (page, bounds))
}

/// `font.list`: the families words can be set in.
pub fn fonts(given: Params<'_>) -> Result<Value> {
    let query = given.opt_text("query")?.unwrap_or_default().trim().to_lowercase();
    let mut all: Vec<Value> = Vec::new();
    for family in fonts::families() {
        let faces: Vec<_> = fonts::PACKAGE.iter().filter(|font| font.family == family).collect();
        let weights: Vec<Value> = faces
            .iter()
            .map(|font| {
                font.weights.map_or_else(|| json!({ "from": font.weight, "to": font.weight }), |(from, to)| json!({ "from": from, "to": to }))
            })
            .collect();
        let chinese = faces.iter().any(|font| font.covers('字'));
        all.push(json!({ "fontFamily": family, "weights": weights, "chinese": chinese }));
    }
    let lent = fonts::book().lendable();
    for family in lent.iter().filter(|family| !fonts::families().contains(&family.name.as_str())) {
        all.push(json!({ "fontFamily": family.name, "names": family.local_names }));
    }
    let matches = |font: &Value| query.is_empty() || font.to_string().to_lowercase().contains(&query);
    let found: Vec<Value> = all.into_iter().filter(|font| matches(font)).collect();
    let more = found.len().saturating_sub(MOST_FONTS);
    Ok(json!({ "fonts": found.into_iter().take(MOST_FONTS).collect::<Vec<_>>(), "more": more }))
}

/// The most families one answer lists.
pub const MOST_FONTS: usize = 60;
