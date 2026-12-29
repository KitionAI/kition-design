//! The `.kdesign` file: what is saved is what is read, to the byte; other bytes are refused by name.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use kition_design_kdesign as kdesign;
use kition_design_kdm::file::{Assets, open_file, save_package};
use kition_design_kdm::{DesignModel, KIT, schema, schema_json, types};
use kition_kit::kdm::ActorId;
use kition_kit::kdm::asset::sha256_hex;
use serde_json::{Value, json};

fn carrying(files: &[&[u8]]) -> Assets {
    files.iter().map(|file| (sha256_hex(file), Arc::new(file.to_vec()))).collect()
}

#[test]
fn the_schema_names_the_kit_and_describes_every_value() {
    let schema = schema();
    assert_eq!((schema.kit.as_str(), schema.schema_version, schema.root.as_str()), (KIT, 1, types::DESIGN));
    assert!(schema.undescribed().is_empty(), "{:?}", schema.undescribed());
    assert!(schema_json().ends_with("}\n"));
}

#[test]
fn content_follows_the_schema() {
    kition_kit::kdm::testing::conformance(&design()).unwrap();
}

#[test]
fn a_design_saves_and_opens_as_itself() {
    let state = design();
    let saved = save_package(&state, None, &Assets::new()).unwrap();
    let opened = open_file(&saved.bytes, ActorId::random()).unwrap();
    assert!(!opened.repaired);
    assert_eq!(opened.kdm_state.doc_id(), state.doc_id());
    assert_eq!(DesignModel::read(&opened.kdm_state), DesignModel::read(&state));
    let again = save_package(&opened.kdm_state, Some(&opened.base), &Assets::new()).unwrap();
    assert_eq!(again.bytes, saved.bytes, "the same design, the same bytes");
}

#[test]
fn a_file_carries_its_pictures_and_no_others() {
    let mut state = design();
    let hash = sha256_hex(b"picture");
    write(&mut state, |tx| tx.set(&id("photo"), "asset", json!({ "asset": format!("kition-asset:{hash}"), "mime": "image/png" })).unwrap());
    let saved = save_package(&state, None, &carrying(&[b"picture", b"other"])).unwrap();
    let opened = open_file(&saved.bytes, ActorId::random()).unwrap();
    assert_eq!(opened.assets, carrying(&[b"picture"]));
}

/// Kition Mockup had this kit's name, and its files their name and kit id.
#[test]
fn a_file_of_the_kit_that_had_this_name_is_refused() {
    let mut parts = kdesign::read(&save_package(&design(), None, &Assets::new()).unwrap().bytes).unwrap();
    let mut content: Value = serde_json::from_slice(&parts.content).unwrap();
    let page = "01a2815b-1e04-7492-81ee-18b8ec8c9833";
    content["objects"] = json!({
        page: { "$type": "Node", "name": "Page 1", "key": "page:1", "kind": { "kind": "page" } },
        "design": { "$type": "Design", "nodes": [[0, page]], "settings": { "name": "Dashboard" } },
    });
    parts.content = serde_json::to_vec(&content).unwrap();
    let said = open_file(&kdesign::write(&parts).unwrap(), ActorId::random()).err().unwrap().to_string();
    assert!(said.starts_with("not-design") && said.contains("Kition Mockup"), "{said}");
}

#[test]
fn what_is_no_design_is_refused_by_name() {
    let bytes = save_package(&design(), None, &Assets::new()).unwrap().bytes;
    let refused = |bytes: &[u8]| open_file(bytes, ActorId::random()).err().unwrap().to_string();
    assert!(refused(b"%PDF").starts_with("not-design"), "{}", refused(b"%PDF"));
    for cut in (0..bytes.len()).step_by(97) {
        let said = refused(&bytes[..cut]);
        assert!(said.starts_with("not-design") || said.starts_with("damaged"), "{cut}: {said}");
    }
}
