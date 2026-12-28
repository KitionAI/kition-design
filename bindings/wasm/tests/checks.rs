//! `visual_check` against its catalogue (`agent/checks.json`): each code has a design in `conformance/`
//! that gives it, and gives nothing else that was not meant.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::*;
use kition_kit::KitDocument;
use kition_kit::diagnostics::{Diagnostic, valid_code};
use kition_visual_kit::VisualDocument;
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(name: &str) -> VisualDocument {
    with_fonts();
    let path = repo().join("conformance").join(name);
    VisualDocument::open(name, &std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))).unwrap()
}

fn codes(found: &[Diagnostic]) -> BTreeSet<&str> {
    found.iter().map(|found| found.code.as_str()).collect()
}

#[test]
fn every_code_has_a_design_that_gives_it_alone() {
    let catalogue: Vec<Value> = serde_json::from_slice(&std::fs::read(repo().join("agent/checks.json")).unwrap()).unwrap();
    assert_eq!(catalogue.len(), 21);
    let mut wrong = Vec::new();
    for entry in &catalogue {
        let code = entry["code"].as_str().unwrap();
        assert!(valid_code(code), "{code}");
        let doc = open(entry["fixture"].as_str().unwrap());
        let found = doc.check();
        let severity = found.first().map(|found| serde_json::to_value(found.severity).unwrap());
        if codes(&found) != BTreeSet::from([code]) || severity.as_ref() != Some(&entry["severity"]) {
            wrong.push(format!("{code}: {found:#?}"));
        }
        assert!(!doc.dirty() && doc.revision() == 0, "a check changes nothing");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_new_design_and_the_conformance_design_are_clean() {
    let clean = BTreeSet::new();
    let found = new(1080, 1080).check();
    assert_eq!(codes(&found), clean);
    let found = open("basic.kvisual").check();
    assert_eq!(codes(&found), clean, "{found:#?}");
}

/// A fix is a command to run as it is, and what it was for is gone after it.
#[test]
fn a_fix_runs_as_it_is() {
    for code in ["text-overflow", "covered-text", "unscannable-code", "near-alignment", "uneven-spacing"] {
        let mut doc = open(&format!("check-{code}.kvisual"));
        let found = doc.check();
        let fix = found[0].fix.clone().unwrap_or_else(|| panic!("{code} has no fix"));
        run(&mut doc, &fix.command, fix.params.unwrap());
        let left = doc.check();
        assert!(!codes(&left).contains(format!("visual.{code}").as_str()), "{code}: {left:#?}");
    }
}

#[test]
fn what_is_meant_to_be_so_is_not_told() {
    let mut doc = open("check-low-contrast.kvisual");
    let layer = doc.check()[0].target.object_id.as_ref().unwrap().as_str().unwrap().to_owned();
    run(&mut doc, "layer.set", json!({ "ids": [layer], "ignoredChecks": ["visual.low-contrast"] }));
    assert_eq!(codes(&doc.check()), BTreeSet::new());
}

/// A page with many of one kind of problem is told of a few, and how many there are.
#[test]
fn many_of_a_kind_are_told_shortly() {
    let mut doc = new(1080, 1080);
    let page = page(&doc);
    for at in 0..12 {
        run(&mut doc, "text.add", json!({ "parent": page, "text": "tiny", "fontSize": 10, "frame": { "x": 100, "y": 100 + at * 60 } }));
    }
    let found = doc.check();
    let small: Vec<&Diagnostic> = found.iter().filter(|found| found.code == "visual.text-too-small").collect();
    assert_eq!(small.len(), 5);
    assert!(small[4].message.contains("7 more"), "{}", small[4].message);
}
