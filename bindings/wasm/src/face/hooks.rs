//! The guard's hooks ([`kition_kit::KitDocument::under`] and the three beside it) name objects by
//! their tool ids, as the object model does: `shape:<n>` and `page:<n>`. The kit's premises
//! ([`crate::rests`]) work in the engine's numbers; these turn one into the other.

use kition_design_doc::Document;
use kition_kit::{CoveredAsk, CoveredAt, Under};

use super::ids::{engine_value, tool_value};

/// `under` with every object it names by its tool id.
pub(crate) fn tool_under(doc: &Document, mut under: Under) -> Under {
    for object in &mut under.objects {
        *object = tool_value(doc, object);
    }
    for within in &mut under.within {
        within.parent = tool_value(doc, &within.parent);
    }
    for order in &mut under.orders {
        order.parent = tool_value(doc, &order.parent);
        for object in &mut order.objects {
            *object = tool_value(doc, object);
        }
    }
    for premise in &mut under.premises {
        premise.id = tool_value(doc, &premise.id);
    }
    for content in &mut under.content {
        content.id = tool_value(doc, &content.id);
    }
    under
}

/// The guard's questions with each object by the engine's number.
pub(crate) fn engine_asks(asks: &[CoveredAsk]) -> Vec<CoveredAsk> {
    asks.iter()
        .map(|ask| {
            let mut ask = ask.clone();
            ask.id = engine_value(&ask.id);
            ask
        })
        .collect()
}

/// `covered`'s answer with every object by its tool id.
pub(crate) fn tool_covered(doc: &Document, mut at: CoveredAt) -> CoveredAt {
    for object in &mut at.under {
        *object = tool_value(doc, object);
    }
    for covered in &mut at.covered {
        covered.id = tool_value(doc, &covered.id);
    }
    at
}

/// A step's parameters as the kit's premises read them: every id an agent writes (`shape:<n>`,
/// `page:<n>`, `thread:<n>`, `comment:<n>`) as the engine's number, wherever it is. The step itself
/// refuses a wrong spelling when it runs; the guard only asks what it would rest on.
pub(crate) fn engine_numbers(value: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::String(text) => {
            let number = kition_design_kdm::text_node(text).map(|id| id.0).or_else(|| {
                [super::ids::THREAD, super::ids::COMMENT]
                    .iter()
                    .find_map(|prefix| text.strip_prefix(prefix))
                    .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|digits| digits.parse().ok())
            });
            number.map_or_else(|| value.clone(), Value::from)
        }
        Value::Array(items) => Value::Array(items.iter().map(engine_numbers).collect()),
        Value::Object(members) => Value::Object(members.iter().map(|(k, v)| (k.clone(), engine_numbers(v))).collect()),
        other => other.clone(),
    }
}
