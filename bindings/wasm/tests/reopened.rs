//! A design closed and opened again from its file takes the editor state its host kept: what a run
//! that fails does to a clean design. (A file of its own: the states of the designs closed last are
//! the process's, so no other test closes designs beside this one.)
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

/// The editor as the person sees it: current page, selection, zoom and tool.
fn editor(doc: &DesignDocument) -> Value {
    let inspected = doc.inspect().unwrap();
    json!({
        "page": inspected["page"],
        "selection": inspected["selection"],
        "tool": inspected["tool"],
        "zoom": doc.session().ds().unwrap().view.zoom,
    })
}

#[test]
fn a_design_opened_again_takes_the_state_of_the_one_that_was_closed() {
    let mut doc = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
    doc.execute("page.add", json!({ "name": "Second" })).unwrap();
    let page = doc.inspect().unwrap()["pages"][1]["id"].clone();
    let layer =
        doc.execute("node.add", json!({ "kind": "rectangle", "parent": page, "x": 10, "y": 10, "width": 40, "height": 40 })).unwrap()["id"].clone();
    let bytes = doc.save(None).unwrap();
    drop(doc);
    let open = || DesignDocument::open("Design.kdesign", &bytes).unwrap();

    let mut doc = open();
    let opened = editor(&doc);
    doc.execute("select.set", json!({ "ids": [layer] })).unwrap();
    doc.execute("tool.rectangle", json!({})).unwrap();
    doc.set_viewport(0.0, 0.0, 800.0, 600.0, 2.0);
    let (left, saved) = (editor(&doc), doc.editor_state());
    assert_ne!(left, opened);
    assert_eq!((&left["page"], &left["zoom"]), (&page, &json!(2.0)));
    drop(doc);

    let mut again = open();
    assert_eq!(editor(&again), opened);
    again.restore_editor_state(&saved).unwrap();
    assert_eq!(editor(&again), left);
    assert!(!again.dirty(), "putting the state back is no edit");
    // A state that was never taken is refused.
    let refused = again.restore_editor_state(&json!({ "snapshot": "0000000000000000" })).unwrap_err();
    assert!(refused.contains("no longer kept"), "{refused}");
    drop(again);

    // A design that lacks what the state names is another one: refused, and the editor stays.
    let mut other = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
    let stays = editor(&other);
    let refused = other.restore_editor_state(&saved).unwrap_err();
    assert!(refused.contains("target") || refused.contains("page"), "{refused}");
    assert_eq!(editor(&other), stays);
}
