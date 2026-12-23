//! `design_check` as an agent reads it: each diagnostic's `fix` is a step `design_run` takes as it
//! is (KHP A21). The check names a repair as the person's editor makes it; an agent sets the value
//! itself with `node.set`, and what `kit.json` keeps for the person (`agent.editorOnly`) with no
//! other way (prototype flows, variables, removing a style) has no `fix`.

use kition_design_doc::{Document, Node};
use kition_kit::diagnostics::{Diagnostic, Fix};
use serde_json::{Map, Value, json};

use super::ids::{self, Names};
use super::kept;

/// `found` with each fix as the step an agent runs, or without one.
pub(crate) fn for_agent(doc: &Document, found: Vec<Diagnostic>) -> Vec<Diagnostic> {
    found
        .into_iter()
        .map(|mut diagnostic| {
            diagnostic.fix = diagnostic.fix.take().and_then(|fix| agent_fix(doc, fix));
            diagnostic
        })
        .collect()
}

/// `fix`, as the check gives it, as the step an agent runs.
fn agent_fix(doc: &Document, fix: Fix) -> Option<Fix> {
    let params = fix.params.unwrap_or_default();
    let props = match fix.command.as_str() {
        "fill.remove" => without_paint(doc, &params, "fills")?,
        "stroke.remove" => without_paint(doc, &params, "strokes")?,
        "arrange.roundToPixels" => json!({ "frame": on_pixels(doc, &params)? }),
        "node.set" => own_members(params["props"].as_object()?),
        command if kept::kept(command).is_some() => return Some(Fix { command: fix.command, params: Some(params) }),
        _ => return None,
    };
    let ids = if params["ids"].is_array() { params["ids"].clone() } else { json!([params["id"]]) };
    Some(Fix { command: "node.set".to_owned(), params: Some(json!({ "ids": ids, "props": props })) })
}

/// The one layer a fix is for.
fn layer<'a>(doc: &'a Document, params: &Value) -> Option<&'a Node> {
    let id = params.pointer("/ids/0").or_else(|| params.get("id"))?;
    doc.node(ids::engine_id(doc, id, "ids", Names::Layer).ok()?)
}

/// The layer's `list` (`fills`, `strokes`) without the paint the fix removes.
///
/// None where no host keeps the design's pictures (the headless kit): a picture not in the file
/// may be in the person's editor, and its paint is what still names it.
fn without_paint(doc: &Document, params: &Value, list: &str) -> Option<Value> {
    if kition_design_format::packages_every_file() {
        return None;
    }
    let index = usize::try_from(params["index"].as_u64()?).ok()?;
    let mut paints: Vec<Value> = kition_design_kdm::items::items(layer(doc, params)?, list).ok()?.into_iter().map(|item| item.value).collect();
    if index >= paints.len() {
        return None;
    }
    paints.remove(index);
    Some(json!({ list: paints }))
}

/// The layer's box on whole pixels: its place in its parent, and the sizes that are its own (not
/// what its content or its frame gives it).
fn on_pixels(doc: &Document, params: &Value) -> Option<Value> {
    let node = layer(doc, params)?;
    let now = kept::read_frame(doc, node.id);
    let at = node.transform.as_coeffs();
    let mut frame = Map::new();
    for (key, value, place) in [("x", now.x?, at[4]), ("y", now.y?, at[5])] {
        frame.insert(key.to_owned(), json!(kept::round(value + place.round() - place)));
    }
    let (wide, high) = crate::check::own_size(node);
    for (key, own, size) in [("width", wide, node.width), ("height", high, node.height)] {
        if own && (size - size.round()).abs() > f64::EPSILON {
            frame.insert(key.to_owned(), json!(size.round().max(1.0)));
        }
    }
    Some(Value::Object(frame))
}

/// The engine's `props` of a fix as an agent writes them (`node.set`'s members).
fn own_members(props: &Map<String, Value>) -> Value {
    let mut out = Map::new();
    for (key, value) in props {
        let (member, value) = match key.as_str() {
            "textAutoResize" => ("kind", json!({ "autoResize": value })),
            "absolute" => ("childLayout", json!({ "absolute": value })),
            "fills" => ("fills", value.as_array().into_iter().flatten().map(solid).collect()),
            other => (other, value.clone()),
        };
        out.insert(member.to_owned(), value);
    }
    Value::Object(out)
}

/// A paint as an agent writes it: a colour alone is a solid paint of it.
fn solid(paint: &Value) -> Value {
    if paint.get("kind").is_some() { paint.clone() } else { json!({ "kind": "solid", "color": paint }) }
}
