//! `design_check` against its catalogue (`agent/checks.json`): each code has a design in `conformance/`
//! that gives it, and gives nothing else that was not meant.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::diagnostics::{Diagnostic, valid_code};
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(name: &str) -> DesignDocument {
    with_fonts();
    let path = repo().join("conformance").join(name);
    DesignDocument::open(name, &std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))).unwrap()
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
    let found = open("basic.kdesign").check();
    assert_eq!(codes(&found), clean, "{found:#?}");
}

/// A fix is a command to run as it is, and what it was for is gone after it.
#[test]
fn a_fix_runs_as_it_is() {
    for code in ["text-overflow", "covered-text", "unscannable-code", "near-alignment", "uneven-spacing"] {
        let mut doc = open(&format!("check-{code}.kdesign"));
        let found = doc.check();
        let fix = found[0].fix.clone().unwrap_or_else(|| panic!("{code} has no fix"));
        run(&mut doc, &fix.command, fix.params.unwrap());
        let left = doc.check();
        assert!(!codes(&left).contains(format!("design.{code}").as_str()), "{code}: {left:#?}");
    }
}

#[test]
fn what_is_meant_to_be_so_is_not_told() {
    let mut doc = open("check-low-contrast.kdesign");
    let layer = doc.check()[0].target.object_id.as_ref().unwrap().as_str().unwrap().to_owned();
    run(&mut doc, "layer.set", json!({ "ids": [layer], "ignoredChecks": ["design.low-contrast"] }));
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
    let small: Vec<&Diagnostic> = found.iter().filter(|found| found.code == "design.text-too-small").collect();
    assert_eq!(small.len(), 5);
    assert!(small[4].message.contains("7 more"), "{}", small[4].message);
}

/// The design with one text of these words, and what the check says of it.
fn said(text: &str) -> BTreeSet<String> {
    let mut doc = new(1080, 1080);
    let page = page(&doc);
    run(&mut doc, "text.add", json!({ "parent": page, "text": text, "fontSize": 48, "frame": { "x": 80, "y": 80, "width": 900 } }));
    doc.check().into_iter().map(|found| found.code).collect()
}

/// What the kit writes to show what goes there is told, so that nobody publishes it.
#[test]
fn the_words_of_a_sample_are_told() {
    let samples = [
        "Your title",
        "A line below it",
        "Write what people should know.",
        "你的标题",
        "标题下面的一句话",
        "写下大家需要知道的内容。",
        "jobs@example.com",
        "简历发到 jobs@example.com",
        "hello@example.com\n+86 138 0013 8001",
        "example.com",
        "+86 000 0000 0000",
        "+00 000 000 000",
        "010-0000-0000",
        "000 0000 0000",
        "Date to come",
        "时间：待定",
    ];
    let passed: Vec<&str> = samples.into_iter().filter(|text| !said(text).contains("design.placeholder-text")).collect();
    assert!(passed.is_empty(), "{passed:?}");
    let meant = ["+86 138 0013 8001", "1 000 000 000", "10:00 - 18:00", "myexample.com", "The best is yet to come", "Now we know your title"];
    let told: Vec<&str> = meant.into_iter().filter(|text| said(text).contains("design.placeholder-text")).collect();
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn a_code_without_an_address_is_told() {
    let mut doc = new(460, 460);
    let page = page(&doc);
    let code = id(&run(&mut doc, "code.add", json!({ "parent": page, "text": "https://", "frame": { "x": 80, "y": 80, "width": 300 } })));
    assert_eq!(codes(&doc.check()), BTreeSet::from(["design.placeholder-text"]));
    run(&mut doc, "code.set", json!({ "id": code, "text": "https://example.com/market" }));
    assert_eq!(codes(&doc.check()), BTreeSet::new());
}

/// The scripts the kit has no font for, and pictures among letters: README.md and docs/gaps.md name them.
#[test]
fn letters_no_font_has_are_told() {
    let boxes = ["Sale \u{1F389}", "\u{1F600}", "مرحبا", "שלום", "สวัสดี", "नमस्ते", "বাংলা", "தமிழ்", "ქართული", "Հայերեն"];
    let passed: Vec<&str> = boxes.into_iter().filter(|text| !said(text).contains("design.missing-font")).collect();
    assert!(passed.is_empty(), "{passed:?}");
    // It says what is seen, and what to do.
    let mut doc = new(460, 460);
    let page = page(&doc);
    run(&mut doc, "text.add", json!({ "parent": page, "text": "مرحبا", "fontSize": 48, "frame": { "x": 40, "y": 200, "width": 380 } }));
    let told = doc.check().into_iter().find(|found| found.code == "design.missing-font").unwrap().message;
    assert!(told.contains("an empty box is drawn") && told.contains("Take them out"), "{told}");
    for text in ["Déjà vu, Việt Nam", "Привет", "Γειά σου", "你好", "こんにちは", "안녕하세요"] {
        assert!(!said(text).contains("design.missing-font"), "{text}");
    }
}

/// A side, a band and the end of a name can all be missed by whole-page averages.
#[test]
fn check_size_examples_report_the_part_that_is_missing() {
    for (file, code) in [
        ("check-short-band.kdesign", "design.empty-area"),
        ("check-empty-side.kdesign", "design.empty-area"),
        ("check-name-on-circle.kdesign", "design.low-contrast"),
    ] {
        let doc = open(file);
        let found = doc.check();
        assert_eq!(codes(&found), BTreeSet::from([code]), "{file}: {found:?}");
        assert!(!doc.dirty());
    }
}

#[test]
fn check_size_uses_the_painted_row_inside_the_frame() {
    let mut doc = new(1000, 600);
    let page = page(&doc);
    let strip = id(&run(&mut doc, "frame.add", json!({ "parent": page, "frame": { "width": 1000, "height": 120 } })));
    for x in [0, 250, 500, 750] {
        run(&mut doc, "shape.add", json!({ "parent": strip, "fill": red(), "frame": { "x": x, "width": 250, "height": 120 } }));
    }
    run(&mut doc, "shape.add", json!({ "parent": page, "fill": red(), "frame": { "x": 150, "y": 240, "width": 700, "height": 280 } }));
    let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1000, "height": 600 }));
    let stripe = id(&doc.inspect().unwrap()["pages"][1]["layers"][0]["layers"][3]);
    let gaps = |doc: &DesignDocument| doc.check().into_iter().filter(|one| one.code == "design.empty-area").collect::<Vec<_>>();
    assert!(gaps(&doc).is_empty());
    run(&mut doc, "layer.set", json!({ "ids": [stripe], "frame": { "width": 213 } }));
    let warnings = gaps(&doc);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("37"));
    assert_eq!(json!(warnings[0].target)["objectId"], made["id"]);
    run(&mut doc, "layer.set", json!({ "ids": [stripe], "frame": { "width": 250 } }));
    assert!(gaps(&doc).is_empty());
}

#[test]
fn check_size_allows_an_inset_band_or_a_switch_to_a_side_panel() {
    for width in [900, 1000] {
        let mut doc = new(1000, 600);
        let page = page(&doc);
        run(&mut doc, "shape.add", json!({ "parent": page, "fill": red(), "frame": { "width": width, "height": 120 } }));
        run(&mut doc, "shape.add", json!({ "parent": page, "fill": red(), "frame": { "x": 150, "y": 240, "width": 700, "height": 280 } }));
        run(&mut doc, "page.adapt", json!({ "id": page, "width": 1000, "height": 600 }));
        let band = id(&doc.inspect().unwrap()["pages"][1]["layers"][0]);
        let height = if width == 1000 { 600 } else { 120 };
        run(&mut doc, "layer.set", json!({ "ids": [band], "frame": { "width": 120, "height": height } }));
        assert!(!codes(&doc.check()).contains("design.empty-area"));
    }
}
