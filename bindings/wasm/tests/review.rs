//! Review the size the user actually receives, including inherited and rearranged layers.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_kit::KitDocument;
use serde_json::json;

#[test]
fn review_size_another_size_checks_the_text_that_still_fits_in_the_plan() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    let words = json!({
        "title": "Bring a hat", "subtitle": "Outdoor drawing", "details": ["8 May at noon", "North terrace"], "action": "Reserve a seat"
    });
    run(&mut doc, "page.compose", json!({ "id": first, "look": "harvest", "arrangement": "sunrise", "language": "en", "words": words }));
    for (width, height, review) in [(900, 383, true), (1280, 720, true), (1080, 1080, true), (1080, 1920, false)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": first, "width": width, "height": height }));
        assert_eq!(made["needsReview"], review, "{width} × {height}");
    }
}

#[test]
fn review_size_text_can_be_too_small_too_close_to_an_edge_or_too_tall_for_its_box_before_arranging() {
    for (size, x, height) in [(18, 90, 100), (70, 5, 100), (70, 90, 22)] {
        let mut doc = new(1080, 1440);
        let first = page(&doc);
        let frame = json!({ "x": x, "y": 125, "height": height });
        run(&mut doc, "text.add", json!({ "parent": first, "text": "Bring a hat", "fontFamily": "Inter", "fontSize": size, "frame": frame }));
        let made = run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1080 }));
        assert_eq!(made["needsReview"], true, "{size} in {frame}");
    }
}

#[test]
fn review_size_only_a_cover_that_went_along_hides_words_and_review_does_not_add_an_undo_step() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    let title = json!({ "parent": first, "text": "Bring a hat", "fontFamily": "Inter", "fontSize": 70, "frame": { "x": 90, "y": 125 } });
    let title = id(&run(&mut doc, "text.add", title));
    let cover = json!({ "parent": first, "frame": { "x": 75, "y": 100, "width": 580, "height": 145 }, "fill": red() });
    run(&mut doc, "shape.add", cover);
    let covered = run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1080 }));
    assert_eq!(covered["needsReview"], true);
    let clear = run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1080, "ids": [title] }));
    assert_eq!(clear["needsReview"], false);
    run(&mut doc, "edit.undo", json!({}));
    let design = doc.inspect().unwrap();
    assert_eq!(design["pages"].as_array().unwrap().len(), 2);
    assert_eq!(design["pages"][1]["id"], covered["id"]);
}

#[test]
fn review_size_a_full_width_frame_must_not_disguise_a_short_band() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    let frame = id(&run(&mut doc, "frame.add", json!({ "parent": first, "frame": { "width": 1080, "height": 236 } })));
    run(&mut doc, "shape.add", json!({ "parent": frame, "frame": { "width": 1080, "height": 236 }, "fill": red() }));
    let made = run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1080 }));
    let design = doc.inspect().unwrap();
    let band = &design["pages"][1]["layers"][0]["layers"][0];
    let width = band["frame"]["width"].as_f64().unwrap();
    assert!(width >= 1079.0 || made["needsReview"] == true, "Paint ends at {width} on a page 1080 wide");
}

#[test]
fn review_size_a_code_with_modules_too_small_to_scan_needs_review() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    run(&mut doc, "code.add", json!({ "parent": first, "text": "https://example.com/help", "frame": { "x": 115, "y": 115, "width": 44 } }));
    let made = run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1080 }));
    assert_eq!(made["needsReview"], true);
}
