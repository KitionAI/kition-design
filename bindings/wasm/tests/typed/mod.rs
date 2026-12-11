//! The guard's hooks take and answer layers and pages by their ids (`shape:<n>`, `page:<n>`), as
//! an agent's step names them. These tests build their calls from the engine's numbers: this turns
//! the numbers an agent's parameters hold into ids, and an id back into its number.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use serde_json::{Map, Value};

/// Parameters that name a layer or a page (the agent's face, `face::NAMING` and `id`).
const NAMING: &[&str] = &["id", "ids", "parent", "node", "component", "dest", "layer", "source"];

/// `params` as an agent writes them: every layer or page number in a naming parameter as its id.
pub fn agent_params(doc: &DesignDocument, params: &Value) -> Value {
    let Some(given) = params.as_object() else { return params.clone() };
    let mut out = Map::new();
    for (key, value) in given {
        let value = if NAMING.contains(&key.as_str()) { typed(doc, value) } else { value.clone() };
        out.insert(key.clone(), value);
    }
    Value::Object(out)
}

/// A layer or page number (or a list of them) as its id; any other value as it is.
pub fn typed(doc: &DesignDocument, value: &Value) -> Value {
    let doc_ref = doc.session().doc().unwrap();
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| typed(doc, item)).collect()),
        other => match other.as_u64().map(kition_design_doc::NodeId).filter(|id| doc_ref.contains(*id)) {
            Some(id) => Value::String(kition_design_kdm::node_key(id, doc_ref.pages.contains(&id))),
            None => other.clone(),
        },
    }
}

/// An id's number (a layer's, a page's or a comment thread's); any other value as it is.
pub fn number(value: &Value) -> Value {
    match value.as_str().and_then(kition_design_kdm::text_node) {
        Some(id) => Value::from(id.0),
        None => value
            .as_str()
            .and_then(|text| text.strip_prefix("thread:"))
            .and_then(|n| n.parse::<u64>().ok())
            .map_or_else(|| value.clone(), Value::from),
    }
}

/// `doc.under` as an agent asks it: the parameters' numbers as ids, the answer's ids as numbers.
pub fn under(doc: &DesignDocument, command: &str, params: &Value) -> Result<Option<kition_kit::Under>, String> {
    use kition_kit::KitDocument;
    let answer = doc.under(command, &agent_params(doc, params))?;
    Ok(answer.map(|mut under| {
        for object in &mut under.objects {
            *object = number(object);
        }
        for within in &mut under.within {
            within.parent = number(&within.parent);
        }
        for order in &mut under.orders {
            order.parent = number(&order.parent);
            for object in &mut order.objects {
                *object = number(object);
            }
        }
        for premise in &mut under.premises {
            premise.id = number(&premise.id);
        }
        for content in &mut under.content {
            content.id = number(&content.id);
        }
        under
    }))
}

/// `doc.derived` with its ids as an agent's tools give them, answered as numbers.
pub fn derived(doc: &DesignDocument, ids: &[Value], names: &[String]) -> Result<Vec<kition_kit::DerivedValues>, String> {
    use kition_kit::KitDocument;
    let ids: Vec<Value> = ids.iter().map(|id| typed(doc, id)).collect();
    Ok(doc
        .derived(&ids, names)?
        .into_iter()
        .map(|mut v| {
            v.id = number(&v.id);
            v
        })
        .collect())
}

/// `doc.carried` with its ids as an agent's tools give them, answered as numbers.
pub fn carried(doc: &DesignDocument, ids: &[Value], changes: &[Value]) -> Result<Vec<kition_kit::Carried>, String> {
    use kition_kit::KitDocument;
    let ids: Vec<Value> = ids.iter().map(|id| typed(doc, id)).collect();
    Ok(doc
        .carried(&ids, changes)?
        .into_iter()
        .map(|mut v| {
            v.id = number(&v.id);
            v
        })
        .collect())
}
