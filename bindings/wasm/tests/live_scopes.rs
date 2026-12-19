//! The leases a live edit takes are planned from what its trial run would write (G9): document
//! settings, variable collections and their modes, and other document-level objects take scopes of
//! their own, so two people changing the same one exclude each other, while creating a new object
//! needs none.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

fn design() -> DesignDocument {
    let mut doc = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
    doc.execute("shape.rectangle", json!({ "x": 40, "y": 40, "width": 120, "height": 80 })).unwrap();
    let bytes = doc.save_file(None).unwrap();
    let doc = DesignDocument::open("Design.kdesign", &bytes).unwrap();
    assert!(doc.has_kdm_state());
    doc
}

fn scopes(doc: &DesignDocument, command: &str, params: Value) -> Vec<Value> {
    doc.collaboration_scopes(&json!({ "command": command, "params": params })).unwrap().iter().map(|s| serde_json::from_str(s).unwrap()).collect()
}

fn on_design(scopes: &[Value]) -> Vec<String> {
    scopes.iter().filter(|s| s["type"] == "object" && s["page"] == "design").map(|s| s["id"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_new_collection_needs_no_lease_and_changing_it_leases_it() {
    let mut doc = design();
    assert_eq!(scopes(&doc, "variable.addCollection", json!({ "name": "Theme", "modes": ["Light", "Dark"] })), Vec::<Value>::new());
    let id =
        doc.execute("variable.addCollection", json!({ "name": "Theme", "modes": ["Light", "Dark"] })).unwrap()["id"].as_str().unwrap().to_owned();

    let rename = on_design(&scopes(&doc, "variable.renameCollection", json!({ "collection": id, "name": "Brand" })));
    assert_eq!(rename.len(), 1, "renaming a collection leases its object: {rename:?}");
    let delete = on_design(&scopes(&doc, "variable.deleteCollection", json!({ "collection": id })));
    assert!(delete.contains(&rename[0]), "deleting it leases the same object: {delete:?}");

    let mode = on_design(&scopes(&doc, "variable.renameMode", json!({ "collection": id, "mode": format!("{id}/mode2"), "name": "Night" })));
    assert_eq!(mode.len(), 1, "renaming a mode leases the mode: {mode:?}");
    assert_ne!(mode, rename, "a mode is an object of its own");
}

#[test]
fn a_document_setting_is_leased_by_its_key() {
    let doc = design();
    let profile = on_design(&scopes(&doc, "file.colorProfile", json!({ "profile": "displayP3", "convert": false })));
    assert!(profile.iter().any(|id| id == "settings/colorProfile"), "the colour profile is a setting: {profile:?}");
}

#[test]
fn planning_changes_nothing() {
    let mut doc = design();
    let before = doc.state_json().unwrap();
    let version = doc.version().unwrap();
    scopes(&doc, "file.colorProfile", json!({ "profile": "displayP3", "convert": false }));
    assert_eq!(doc.state_json().unwrap(), before);
    assert_eq!(doc.version().unwrap(), version);
}
