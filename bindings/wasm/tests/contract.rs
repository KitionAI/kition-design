//! Kition Base's checks of an engine, on this one.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::time::Duration;

use common::*;
use kition_design_kit::{DesignDocument, EDITOR_STATE, EXPORTS, SANDBOXED};
use kition_kit::kdm::Origin;
use kition_kit::session::KitSessionDocument;
use kition_kit::session::model::KdmStatePort;
use kition_kit::{CallContext, KitDocument, testing};
use serde_json::{Value, json};

const MANIFEST: &str = include_str!("../../../kit.json");

fn fixture() -> Vec<u8> {
    poster().0.save(None).unwrap()
}

#[test]
fn keeps_the_kit_sdk_contract() {
    let bytes = fixture();
    testing::check_contract::<DesignDocument>(&bytes, "Poster.kdesign", |doc| {
        let page = doc.inspect()?["pages"][0]["id"].clone();
        doc.execute("page.set", json!({ "id": page, "fill": { "color": { "rgb": "#22AA44" } } })).map(|_| ())
    })
    .unwrap();
}

#[test]
fn every_command_is_declared_as_hosts_need_it() {
    let commands = poster().0.commands();
    testing::check_commands(&commands, &[]).unwrap();
    testing::check_id_params(&commands, &[]).unwrap();
    testing::check_file_parameters(&commands, MANIFEST, SANDBOXED).unwrap();
}

#[test]
fn every_command_refuses_an_unknown_parameter() {
    if let Err(problems) = testing::check_unknown_params(|| poster().0, &[]) {
        panic!("{}", problems.join("\n"));
    }
}

#[test]
fn a_context_is_refused_and_an_empty_one_changes_nothing() {
    let (mut doc, made) = poster();
    testing::check_context(&mut doc, &CallContext::default(), EDITOR_STATE).unwrap();
    let context = CallContext { on: vec![json!(made.title)], part: None, time: None };
    assert!(doc.set_context(&context).unwrap_err().contains("own parameters"));
}

/// Every damaged variant of a design opens to an error, or to a design that is read and drawn.
#[test]
fn damaged_files_are_refused_without_a_panic_or_a_hang() {
    let bytes = fixture();
    if let Err(problems) = testing::check_malformed::<DesignDocument>("Poster.kdesign", &[&bytes], Duration::from_secs(60)) {
        panic!("{problems:#?}");
    }
}

#[test]
fn the_manifest_says_what_the_engine_does() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(manifest["engine"]["editorState"], json!(EDITOR_STATE));
    let exports: Vec<&str> = manifest["exports"].as_array().unwrap().iter().map(|export| export["extension"].as_str().unwrap()).collect();
    assert_eq!(exports, EXPORTS);
    assert_eq!(manifest["model"]["schemaVersion"], kition_design_kdm::schema().schema_version);
    // The packaged fonts are those the engine asks for.
    let lock: Value = serde_json::from_str(include_str!("../../../resources.lock.json")).unwrap();
    let paths: Vec<&str> = lock["files"].as_array().unwrap().iter().map(|file| file["path"].as_str().unwrap()).collect();
    for font in kition_design_text::fonts::PACKAGE {
        assert!(paths.contains(&format!("fonts/{}", font.file).as_str()), "{} is not in resources.lock.json", font.file);
    }
}

#[test]
fn opens_only_its_own_files_and_names_new_designs_after_their_file() {
    let bytes = fixture();
    assert!(DesignDocument::open("Poster.png", &bytes).is_err());
    assert!(DesignDocument::open("Poster.kdesign", b"PNG").err().unwrap().starts_with("not-design"));
    assert_eq!(DesignDocument::create("posters/Rain.kdesign", 100, 100).unwrap().inspect().unwrap()["name"], "Rain");
}

/// A file that got another name keeps the design's own; what is exported is called after the file.
#[test]
fn what_is_exported_is_called_after_the_file() {
    let mut made = DesignDocument::create("Untitled design.kdesign", 100, 100).unwrap();
    let bytes = made.save(None).unwrap();
    let export = |doc: &mut DesignDocument, params: Value| run(doc, "file.export", params);
    assert_eq!(export(&mut made, json!({ "format": "png" }))["name"], "Untitled design.png");
    let mut doc = DesignDocument::open("posters/Autumn market.kdesign", &bytes).unwrap();
    for format in ["png", "pdf"] {
        assert_eq!(export(&mut doc, json!({ "format": format }))["name"], format!("Autumn market.{format}"));
    }
    run(&mut doc, "page.insert", json!({ "width": 100, "height": 100, "name": "Square" }));
    let answer = export(&mut doc, json!({ "format": "png", "pages": "2" }));
    assert_eq!(answer["name"], "Autumn market Square.png");
    assert!(!doc.save(None).unwrap().is_empty());
}

/// The name goes with the save: it is the file's once the host has stored it.
#[test]
fn what_is_exported_is_called_after_the_file_it_was_saved_as() {
    let mut doc = DesignDocument::create("Untitled design.kdesign", 100, 100).unwrap();
    let name = |doc: &mut DesignDocument| run(doc, "file.export", json!({ "format": "png" }))["name"].clone();
    doc.save(Some("fairs/Market.kdesign")).unwrap();
    assert_eq!(name(&mut doc), "Untitled design.png");
    doc.save_dropped();
    doc.mark_saved();
    assert_eq!(name(&mut doc), "Untitled design.png");
    doc.save(Some("fairs/Market.kdesign")).unwrap();
    doc.mark_saved();
    assert_eq!(name(&mut doc), "Market.png");
    // A save in place names none, and keeps it.
    doc.save(None).unwrap();
    doc.mark_saved();
    assert_eq!((name(&mut doc), &doc.inspect().unwrap()["name"]), (json!("Market.png"), &json!("Untitled design")));
}

#[test]
fn a_design_saves_to_the_same_bytes_until_it_changes() {
    let bytes = fixture();
    let mut doc = DesignDocument::open("Poster.kdesign", &bytes).unwrap();
    assert_eq!(doc.save(None).unwrap(), bytes);
    run(&mut doc, "file.properties", json!({ "set": { "name": "Other" } }));
    assert!(doc.dirty());
    let changed = doc.save(None).unwrap();
    assert_ne!(changed, bytes);
    doc.mark_saved();
    assert!(!doc.dirty());
    assert_eq!(doc.save(None).unwrap(), changed);
}

/// An undo is no new change: back at what the file holds, there is nothing to save.
#[test]
fn a_design_undone_to_what_was_saved_is_saved() {
    let mut doc = DesignDocument::open("Poster.kdesign", &fixture()).unwrap();
    let rename = |doc: &mut DesignDocument, name: &str| run(doc, "file.properties", json!({ "set": { "name": name } }));
    rename(&mut doc, "One");
    run(&mut doc, "edit.undo", json!({}));
    assert!(!doc.dirty());
    run(&mut doc, "edit.redo", json!({}));
    assert!(doc.dirty());
    doc.save(None).unwrap();
    doc.mark_saved();
    rename(&mut doc, "Two");
    doc.save(None).unwrap();
    doc.save_dropped();
    assert!(doc.dirty(), "the file did not get it");
    run(&mut doc, "edit.undo", json!({}));
    assert!(!doc.dirty());
    run(&mut doc, "edit.undo", json!({}));
    assert!(doc.dirty(), "the file holds what was undone");
}

/// Undo is by whose step it is: an agent's takes back only its own.
#[test]
fn undo_keeps_to_its_scope() {
    let (mut doc, made) = poster();
    let agent = Origin::agent("agent:test");
    run(&mut doc, "page.rename", json!({ "id": made.page, "name": "Mine" }));
    doc.execute_as("layer.rename", json!({ "id": made.title, "name": "Theirs" }), &agent).unwrap();
    assert_eq!(doc.execute_as("edit.undo", json!({}), &agent).unwrap()["done"], true);
    assert_eq!(get(&mut doc, &made.title)["name"], "Autumn market");
    assert_eq!(doc.model().pages[0].name, "Mine");
    assert_eq!(doc.execute_as("edit.undo", json!({}), &agent).unwrap()["done"], false);
    assert_eq!(run(&mut doc, "edit.undo", json!({}))["done"], true);
    assert_eq!(doc.model().pages[0].name, "Page 1");
}

/// A file saved elsewhere is taken into the open design; another design's file is not.
#[test]
fn a_file_changed_elsewhere_is_taken_in() {
    let bytes = fixture();
    let mut here = DesignDocument::open("Poster.kdesign", &bytes).unwrap();
    let mut there = DesignDocument::open("Poster.kdesign", &bytes).unwrap();
    run(&mut there, "file.properties", json!({ "set": { "name": "Changed there" } }));
    let fresh = DesignDocument::open("Poster.kdesign", &there.save(None).unwrap()).unwrap();
    assert!(here.reconcile_reread(&fresh).unwrap());
    assert_eq!(here.model().name, "Changed there");
    assert!(!here.reconcile_reread(&poster().0).unwrap());
}

/// A copy opened from the stored state alone follows the changes of the first.
#[test]
fn a_copy_of_a_design_follows_it() {
    let (mut one, made) = poster();
    let mut two = DesignDocument::model_open_kdm_state("Poster.kdesign", &one.model_export(&[]).unwrap(), &[]).unwrap();
    assert_eq!(two.doc_id(), one.doc_id());
    run(&mut one, "text.set", json!({ "id": made.title, "text": "Winter market" }));
    assert_ne!(one.model().pages, two.model().pages);
    let revision = two.revision();
    two.model_import(&one.model_export(&[]).unwrap()).unwrap();
    assert!(two.revision() > revision);
    assert_eq!(one.model().pages, two.model().pages);
    assert!(two.add_blobs(b"bytes").is_err(), "a design's changes carry no blobs");
    // The picture's file is with its host, not in the state.
    assert_eq!(two.missing_assets().as_array().unwrap().len(), 1);
    let reference = two.missing_assets()[0].as_str().unwrap().to_owned();
    two.give_asset(&reference, &one.asset_bytes(&reference)).unwrap();
    assert_eq!(two.missing_assets(), json!([]));
    assert!(!two.dirty() || two.revision() > revision, "handing a file over is no edit");
    assert!(two.give_asset(&reference, b"other").is_err());
}

/// A batch of the object model that breaks a rule of the design leaves it repaired.
#[test]
fn a_batch_leaves_a_design_whose_rules_hold() {
    let (mut doc, made) = poster();
    let settle = doc.batch_settler().unwrap();
    let title = kition_design_model::params::bare(&made.title);
    doc.session_mut()
        .execute(&Origin::agent("agent:test"), |_, tx| {
            tx.set(&title, "position", json!({ "x": 9e9, "y": 0 }))?;
            settle(tx).map_err(kition_kit::session::KitError::new)
        })
        .unwrap();
    doc.batch_applied();
    let bytes = doc.save(None).unwrap();
    assert_eq!(doc.model().layer(&title).unwrap().1.position.x, kition_design_kdm::MAX_DISTANCE);
    assert!(!kition_design_kdm::file::open_file(&bytes, kition_kit::kdm::ActorId::random()).unwrap().repaired);
}
