//! A host-mounted viewer's commands.

use kition_kit::KitDocument;
use serde_json::{Value, json};

use crate::DesignDocument;

fn run(doc: &mut DesignDocument, command: &str, params: Value) -> Value {
    doc.execute(command, params).unwrap_or_else(|error| panic!("{command}: {error}"))
}

fn selection(doc: &DesignDocument) -> Value {
    json!(doc.session().selection())
}

/// A viewer doesn't work inside frames: Select all selects the page's top level even when a layer
/// inside a frame is selected. An editor selects the selected layer's siblings.
#[test]
fn viewer_select_all_selects_the_page_top_level() {
    let mut doc = DesignDocument::create("Untitled.kdesign", 64, 64).unwrap_or_else(|error| panic!("{error}"));
    let frame = run(&mut doc, "frame.add", json!({"x": 0, "y": 0, "width": 200, "height": 200, "name": "Poster"}))["id"].clone();
    let title = run(&mut doc, "text.add", json!({"text": "Title", "x": 10, "y": 10, "parent": frame}))["id"].clone();
    let body = run(&mut doc, "text.add", json!({"text": "Body", "x": 10, "y": 60, "parent": frame}))["id"].clone();
    let other = run(&mut doc, "frame.add", json!({"x": 300, "y": 0, "width": 100, "height": 100}))["id"].clone();

    run(&mut doc, "select.set", json!({"ids": [title]}));
    run(&mut doc, "edit.selectAll", json!({}));
    assert_eq!(selection(&doc), json!([title, body]), "an editor selects the title's siblings");

    doc.viewer = true;
    run(&mut doc, "select.set", json!({"ids": [title]}));
    run(&mut doc, "edit.selectAll", json!({}));
    let viewer = selection(&doc);
    let selected = |id: &Value| viewer.as_array().is_some_and(|ids| ids.contains(id));
    assert!(selected(&frame) && selected(&other), "a viewer selects the page's top level: {viewer}");
    assert!(!selected(&title) && !selected(&body), "not the layers inside the frame: {viewer}");
}
