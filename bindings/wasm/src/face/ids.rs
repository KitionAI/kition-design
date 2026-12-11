//! One id for every object an agent names (agent-interface standard R1, decision D1): a page is
//! `page:<n>`, every other layer `shape:<n>` (a frame, a group, a shape, a text, a component, an
//! instance: the kind is the layer's `kind`, never its prefix), a comment thread `thread:<n>` and a
//! comment `comment:<n>`, `n` the engine's id of it. The object model names them the same
//! (`Node.key`, the comment types' tool ids), so an id one tool answers works in every other.
//!
//! An agent's parameters take only these strings: a bare number, a number in a string, or a
//! layer's id where a page is meant are refused, each refusal naming the one form. The engine
//! keeps its numbers; this module turns one into the other at the agent's edge.

use kition_design_doc::{Document, NodeId};
use serde_json::Value;

pub(crate) use kition_design_kdm::{PAGE, SHAPE};

/// The prefix of a comment thread's id.
pub(crate) const THREAD: &str = "thread:";
/// The prefix of a comment's id.
pub(crate) const COMMENT: &str = "comment:";

/// Where an agent finds the ids it names.
pub(crate) const LISTED: &str = "design_inspect lists the pages' ids, and with `target: {\"id\": \"page:…\"}` the layers' ids of one page";

/// The id `id` has for an agent: `page:<n>` for a page of `doc`, else `shape:<n>`.
pub(crate) fn typed(doc: &Document, id: NodeId) -> String {
    kition_design_kdm::node_key(id, doc.pages.contains(&id))
}

/// [`typed`] as a JSON string.
pub(crate) fn typed_value(doc: &Document, id: NodeId) -> Value {
    Value::String(typed(doc, id))
}

/// What kind of object a parameter names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Names {
    /// A layer on a page (or in the library store): `shape:<n>`.
    Layer,
    /// A page: `page:<n>`.
    Page,
    /// A layer or a page: a parent, a place a layer goes.
    LayerOrPage,
}

impl Names {
    fn form(self) -> &'static str {
        match self {
            Names::Layer => "a layer's id, \"shape:<n>\"",
            Names::Page => "a page's id, \"page:<n>\"",
            Names::LayerOrPage => "a page's id, \"page:<n>\", or a layer's, \"shape:<n>\"",
        }
    }
}

/// The engine's id of the object `value` (the parameter `at`) names, as `names` says it must be;
/// refused with the one form otherwise.
pub(crate) fn engine_id(doc: &Document, value: &Value, at: &str, names: Names) -> Result<NodeId, String> {
    let wrong = |what: String| format!("invalid-params: `{at}` is {what}: it is {}; {LISTED}", names.form());
    let text = match value {
        Value::String(text) => text.as_str(),
        Value::Number(number) => {
            let example = number
                .as_u64()
                .map(|n| doc.pages.contains(&NodeId(n)))
                .map_or("shape:12".to_owned(), |page| format!("{}{number}", if page { PAGE } else { SHAPE }));
            return Err(format!(
                "invalid-params: `{at}` holds the number {number}: an object is named by its id, a string such as \"{example}\", as the tools answer it; {LISTED}"
            ));
        }
        other => return Err(wrong(other.to_string())),
    };
    let Some(id) = kition_design_kdm::text_node(text) else {
        return Err(wrong(format!("{text:?}")));
    };
    let page = doc.pages.contains(&id);
    let prefix_page = text.starts_with(PAGE);
    if !doc.contains(id) {
        return Err(format!("not-found: `{at}` is {text:?}, which the design does not have; {LISTED}"));
    }
    if prefix_page != page {
        let right = typed(doc, id);
        return Err(format!(
            "invalid-params: `{at}` is {text:?}, but {right:?} is its id ({}): give {right:?}",
            if page { "a page" } else { "a layer" }
        ));
    }
    match (names, page) {
        (Names::Layer, true) => Err(format!("invalid-params: `{at}` is {text:?}, a page: it is {}; {LISTED}", names.form())),
        (Names::Page, false) => Err(format!("invalid-params: `{at}` is {text:?}, a layer: it is {}; {LISTED}", names.form())),
        _ => Ok(id),
    }
}

/// The engine's ids of the objects list `value` (the parameter `at`) names; an empty list or a
/// single id outside a list is refused with the one form.
pub(crate) fn engine_ids(doc: &Document, value: &Value, at: &str, names: Names) -> Result<Vec<NodeId>, String> {
    let Some(items) = value.as_array() else {
        return Err(format!("invalid-params: `{at}` is {value}: it is a list of ids, `[\"shape:12\"]`, even for one object; {LISTED}"));
    };
    if items.is_empty() {
        return Err(format!("invalid-params: `{at}` is empty: name at least one object, `[\"shape:12\"]`; {LISTED}"));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let id = engine_id(doc, item, &format!("{at}[{index}]"), names)?;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// A thread's engine id from `thread:<n>`.
pub(crate) fn thread_id(value: &Value, at: &str) -> Result<u64, String> {
    prefixed(value, at, THREAD, "a comment thread's id, \"thread:<n>\", as comment.list reads it")
}

/// A comment's engine id from `comment:<n>`.
pub(crate) fn comment_id(value: &Value, at: &str) -> Result<u64, String> {
    prefixed(value, at, COMMENT, "a comment's id, \"comment:<n>\", as comment.list reads it")
}

fn prefixed(value: &Value, at: &str, prefix: &str, form: &str) -> Result<u64, String> {
    value
        .as_str()
        .and_then(|text| text.strip_prefix(prefix))
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| format!("invalid-params: `{at}` is {value}: it is {form}"))
}

/// The tool id of an object the guard's hooks name as the engine does: a layer or a page of `doc`
/// by its number, a comment thread by its number (`thread:<n>`); every other value (a style's or a variable's key,
/// an id already typed) as it is.
pub(crate) fn tool_value(doc: &Document, value: &Value) -> Value {
    match value {
        Value::Number(number) => match number.as_u64() {
            // A comment thread's number is no layer's (`repair_comment_ids`).
            Some(n) if !doc.contains(NodeId(n)) && doc.comments.iter().any(|thread| thread.id == n) => Value::String(format!("{THREAD}{n}")),
            Some(n) => typed_value(doc, NodeId(n)),
            None => value.clone(),
        },
        _ => value.clone(),
    }
}

/// The engine's name of an object the guard names by its tool id: a layer's, page's or comment
/// thread's number; every other value as it is.
pub(crate) fn engine_value(value: &Value) -> Value {
    match value.as_str() {
        Some(text) => match kition_design_kdm::text_node(text) {
            Some(id) => Value::from(id.0),
            None => [THREAD, COMMENT]
                .iter()
                .find_map(|prefix| text.strip_prefix(prefix))
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse::<u64>().ok())
                .map_or_else(|| value.clone(), Value::from),
        },
        None => value.clone(),
    }
}

/// `params` with each layer number of its `ids` as the layer's id, for the person's editor, which
/// names layers by the engine's numbers.
pub(crate) fn typed_layers(doc: &Document, params: &Value) -> Value {
    let mut params = params.clone();
    if let Some(Value::Array(items)) = params.get_mut("ids") {
        for item in items.iter_mut() {
            if let Some(n) = item.as_u64().map(NodeId).filter(|n| doc.contains(*n)) {
                *item = typed_value(doc, n);
            }
        }
    }
    params
}

/// A derived value the guard reads (`~hierarchy`, `~children`, `~assets`, …) with every layer and
/// page named by its id, as an agent writes them back (R1); a style by its key, as the object model
/// names it.
pub(crate) fn typed_derived(doc: &Document, name: &str, value: &mut Value) {
    let layer = |value: &mut Value| {
        if let Some(n) = value.as_u64() {
            *value = typed_value(doc, NodeId(n));
        }
    };
    let layers = |value: &mut Value| value.as_array_mut().into_iter().flatten().for_each(layer);
    match name {
        "hierarchy" => value.get_mut("parent").into_iter().for_each(layer),
        "children" | "textNodes" => layers(value),
        "codeOwners" => value.as_object_mut().into_iter().flat_map(|owners| owners.values_mut()).for_each(layers),
        "assets" => value.get_mut("components").into_iter().for_each(layers),
        "libraryUsage" => {
            for node in value.get_mut("nodes").and_then(Value::as_array_mut).into_iter().flatten() {
                node.get_mut("id").into_iter().for_each(layer);
                node.get_mut("component").into_iter().for_each(layer);
                node.get_mut("ancestors").into_iter().for_each(layers);
            }
        }
        _ => {}
    }
}
