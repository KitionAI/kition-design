//! Large areas missed when only space above and below the layers is checked.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::json;

fn block(doc: &mut DesignDocument, x: i32, y: i32, width: i32, height: i32) {
    let frame = json!({ "x": x, "y": y, "width": width, "height": height });
    run(doc, "shape.add", json!({ "parent": page(doc), "frame": frame, "fill": red() }));
}

fn empty(doc: &DesignDocument) -> Vec<String> {
    doc.check().into_iter().filter(|one| one.code == "design.empty-area").map(|one| one.message).collect()
}

#[test]
fn empty_area_on_either_side_despite_a_background_and_a_small_signature() {
    for (x, align, side) in [(1030, "left", "left"), (50, "right", "right")] {
        let mut doc = new(1500, 500);
        let page = page(&doc);
        block(&mut doc, 0, 0, 1500, 500);
        block(&mut doc, x, 50, 420, 400);
        // The signature's box reaches the other edge, but its letters do not.
        run(
            &mut doc,
            "text.add",
            json!({
                "parent": page, "text": "Kite", "fontFamily": "Inter", "fontSize": 48, "align": align,
                "frame": { "x": 56, "y": 392, "width": 1388 }
            }),
        );
        let messages = empty(&doc);
        assert_eq!(messages.len(), 1, "{side}: {messages:?}");
        assert!(messages.iter().any(|message| message.contains(side)), "{messages:?}");
    }
}

#[test]
fn empty_area_at_the_side_of_a_square_ignores_hidden_and_off_page_layers() {
    let mut doc = new(800, 800);
    let page = page(&doc);
    block(&mut doc, 450, 80, 290, 640);
    block(&mut doc, 20, -500, 250, 400);
    run(
        &mut doc,
        "shape.add",
        json!({
            "parent": page, "frame": { "x": 20, "y": 80, "width": 250, "height": 640 }, "hidden": true, "fill": red()
        }),
    );
    assert!(empty(&doc).iter().any(|message| message.contains("left")));
}

#[test]
fn empty_area_leaves_balanced_sides_and_full_page_pictures_alone() {
    let mut doc = new(1500, 500);
    block(&mut doc, 50, 50, 250, 400);
    block(&mut doc, 1200, 50, 250, 400);
    assert!(empty(&doc).is_empty());
    let mut photo = new(1500, 500);
    let page = page(&photo);
    run(&mut photo, "image.add", json!({ "parent": page, "data": picture(1500, 500), "frame": { "width": 1500, "height": 500 } }));
    block(&mut photo, 1200, 50, 250, 400);
    assert!(empty(&photo).is_empty());
}

#[test]
fn empty_area_keeps_the_existing_vertical_message() {
    let mut doc = new(1500, 500);
    block(&mut doc, 1200, 50, 250, 100);
    assert_eq!(empty(&doc), ["Nothing is on the page from 150 to 500 points below its top."]);
}

#[test]
fn empty_area_counts_only_what_is_inside_a_clipping_frame() {
    let mut doc = new(800, 800);
    let page = page(&doc);
    let card = id(&run(&mut doc, "frame.add", json!({ "parent": page, "frame": { "x": 480, "y": 80, "width": 240, "height": 640 }, "clip": true })));
    run(&mut doc, "shape.add", json!({ "parent": card, "frame": { "x": -480, "width": 720, "height": 640 }, "fill": red() }));
    run(
        &mut doc,
        "shape.add",
        json!({
            "parent": page, "frame": { "x": 20, "y": 80, "width": 250, "height": 640 }, "fill": { "none": true }
        }),
    );
    assert!(empty(&doc).iter().any(|message| message.contains("left")));
    run(&mut doc, "frame.set", json!({ "id": card, "clip": false }));
    assert!(empty(&doc).is_empty());
}
