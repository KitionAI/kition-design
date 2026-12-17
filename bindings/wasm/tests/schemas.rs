//! A command's schema offers every parameter its engine reads (KHP A5, A36): a key that drops out
//! of the schema is one an agent never learns the command takes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::json;

#[test]
fn layout_add_offers_its_direction() {
    let doc = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
    let add = doc.commands().into_iter().find(|command| command.id == "layout.add").unwrap();
    let schema = add.schema.unwrap();
    assert_eq!(schema["direction"]["enum"], json!(["horizontal", "vertical", "grid"]), "{schema}");
}

/// Keys the handlers read that the notation wrote in a form the schema did not read (`key? {…}`),
/// so the editor's own call refused them: `fill.pattern`'s spacing among them.
#[test]
fn fill_pattern_declares_its_spacing() {
    let mut doc = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
    let commands = doc.commands();
    let schema = |id: &str| commands.iter().find(|command| command.id == id).and_then(|command| command.schema.clone()).unwrap();
    let pattern = schema("fill.pattern");
    assert_eq!(pattern["spacing"]["type"], "object", "{pattern}");
    assert_eq!(pattern["spacing"]["properties"]["x"]["type"], "number", "{pattern}");
    assert_eq!(pattern["spacing"]["additionalProperties"], false, "{pattern}");
    for (id, key) in [
        ("shape.polygon", "props"),
        ("shape.star", "props"),
        ("shape.line", "props"),
        ("library.publish", "exclude"),
        ("component.playground", "properties"),
        ("component.playground", "language"),
    ] {
        assert!(schema(id).get(key).is_some(), "{id} offers `{key}`: {}", schema(id));
    }
    // The editor's call with spacing runs.
    let id = |answer: serde_json::Value| answer["id"].clone();
    let source = id(doc.execute("frame.add", json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap());
    let target = id(doc.execute("frame.add", json!({"x": 40, "y": 0, "width": 100, "height": 100})).unwrap());
    doc.execute("fill.pattern", json!({"ids": [target], "source": source, "spacing": {"x": 2, "y": 4}})).unwrap();
}
