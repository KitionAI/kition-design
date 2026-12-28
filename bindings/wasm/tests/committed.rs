//! The designs this repository ships are what the engine writes: they open without a repair and save
//! to the same bytes. `examples/sample.rs` makes them.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::path::Path;

use common::{bytes, with_fonts};
use kition_kit::KitDocument;
use kition_visual_kit::VisualDocument;
use serde_json::json;

fn read(path: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn open(path: &str) -> (Vec<u8>, VisualDocument) {
    with_fonts();
    let bytes = read(path);
    let design = VisualDocument::open("Design.kvisual", &bytes).unwrap();
    (bytes, design)
}

#[test]
fn committed_designs_are_as_the_engine_writes_them() {
    for path in ["web/public/sample/Sample.kvisual", "conformance/basic.kvisual"] {
        let (bytes, design) = open(path);
        // Written anew, not the bytes it was opened from.
        let mut copy = VisualDocument::open("Design.kvisual", &bytes).unwrap();
        copy.execute("file.properties", json!({ "set": { "name": "Other" } })).unwrap();
        copy.execute("edit.undo", json!({})).unwrap();
        assert!(copy.save(None).unwrap() == bytes, "{path} is not what the engine writes: make it again with the sample example");
        assert!(!design.dirty(), "{path} was repaired");
        assert_eq!(design.model().pages.len(), 3);
    }
}

/// How far a part of a pixel may be from the expected one, and how many pixels may be further: the curves
/// are drawn in floating point, which processors round their own way.
#[test]
fn the_conformance_design_looks_as_expected() {
    let (_, mut design) = open("conformance/basic.kvisual");
    let drawn = design.execute("file.render", json!({ "scale": 0.5 })).unwrap();
    let pixels = |png: &[u8]| {
        let pixmap = resvg::tiny_skia::Pixmap::decode_png(png).unwrap();
        (pixmap.width(), pixmap.data().to_vec())
    };
    let ((width, drawn), (expected_width, expected)) = (pixels(&bytes(&drawn["png"])), pixels(&read("conformance/expected/basic.png")));
    let tolerance: serde_json::Value = serde_json::from_slice(&read("conformance/expected/tolerance.json")).unwrap();
    let (delta, most) = (tolerance["maxChannelDelta"].as_u64().unwrap(), tolerance["maxDifferentPixels"].as_u64().unwrap());
    assert_eq!((width, drawn.len()), (expected_width, expected.len()));
    let far = drawn.iter().zip(&expected).filter(|(one, other)| u64::from(one.abs_diff(**other)) > delta).count() as u64;
    assert!(far <= most, "{far} parts of pixels of conformance/basic.kvisual changed");
}

/// `conformance/edit.json` is a change the conformance design takes.
#[test]
fn the_conformance_edit_changes_the_design() {
    let (_, mut design) = open("conformance/basic.kvisual");
    let edit: serde_json::Value = serde_json::from_slice(&read("conformance/edit.json")).unwrap();
    let step = &edit["steps"][0];
    let before = design.model().every_layer().len();
    design.execute(step["command"].as_str().unwrap(), step["params"].clone()).unwrap();
    assert!(design.dirty());
    assert_eq!(design.model().every_layer().len(), before + 1);
}
