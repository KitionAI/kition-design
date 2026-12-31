//! Type can sit in the empty corner of an illustration's box without belonging to it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::json;

fn poster(top: u32) -> DesignDocument {
    let mut doc = new(1080, 1080);
    let p = page(&doc);
    for (x, y, side) in [(440, 372, 1000), (440, 440, 580), (530, 530, 400)] {
        run(
            &mut doc,
            "shape.add",
            json!({
                "parent": p, "geometry": { "preset": "ellipse" }, "fill": red(),
                "frame": { "x": x, "y": y, "width": side, "height": side }
            }),
        );
    }
    for (y, text, size) in [(top, "Crisp\nWaffles", 136), (950, "Morning sun", 50)] {
        run(
            &mut doc,
            "text.add",
            json!({
                "parent": p, "text": text, "fontFamily": "Inter", "fontSize": size, "frame": { "x": 72, "y": y }
            }),
        );
    }
    doc
}

#[test]
fn round_art_leaves_the_title_on_the_left_and_keeps_the_centre_in_view() {
    let mut doc = poster(60);
    let p = page(&doc);
    for (width, height) in [(1500, 500), (900, 383), (1080, 1920)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": p, "width": width, "height": height }));
        assert_eq!(made["needsReview"], true, "the title now moves independently of the picture");
        let design = doc.inspect().unwrap();
        let layers = &design["pages"].as_array().unwrap().iter().find(|item| item["id"] == made["id"]).unwrap()["layers"];
        let [x, _, w, h] = frame(&mut doc, &id(&layers[0]));
        let [left, top, size, _] = frame(&mut doc, &id(&layers[1]));
        let [title, y, _, high] = frame(&mut doc, &id(&layers[3]));
        let [label, below, wide, _] = frame(&mut doc, &id(&layers[4]));
        assert!(title < f64::from(width) * 0.2, "{width}: title starts at {title}");
        assert!(y + high < below);
        assert!(label + wide <= x + 0.5, "{width}: {} overlaps {x}", label + wide);
        assert!((w - h).abs() < 0.01);
        assert!(left + size <= f64::from(width) + 0.5 && top + size <= f64::from(height) + 0.5, "{width}: {left}, {top}, {size}");
    }
}

#[test]
fn round_art_keeps_type_on_the_paint_with_the_illustration() {
    let mut doc = poster(490);
    let p = page(&doc);
    run(&mut doc, "page.adapt", json!({ "id": p, "width": 1500, "height": 500 }));
    let design = doc.inspect().unwrap();
    let layers = &design["pages"][1]["layers"];
    let [x, y, w, _] = frame(&mut doc, &id(&layers[0]));
    let [left, top, _, _] = frame(&mut doc, &id(&layers[3]));
    assert!((left - x - (72.0 - 440.0) * w / 1000.0).abs() < 0.01);
    assert!((top - y - (490.0 - 372.0) * w / 1000.0).abs() < 0.01);
}

/// An oversized outer ring can cover a whole dimension without being a band.
#[test]
fn round_art_keeps_a_cropped_outer_ring_concentric_with_the_others() {
    let mut doc = new(1000, 1000);
    let p = page(&doc);
    for side in [1200, 800, 320] {
        run(
            &mut doc,
            "shape.add",
            json!({
                "parent": p, "geometry": { "preset": "ellipse" }, "fill": { "none": true },
                "stroke": { "color": { "rgb": "#935840" }, "width": 6 },
                "frame": { "x": 700 - side / 2, "y": 450 - side / 2, "width": side, "height": side }
            }),
        );
    }
    for (width, height) in [(900, 1500), (1200, 630), (1500, 500)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": p, "width": width, "height": height }));
        let design = doc.inspect().unwrap();
        let layers = &design["pages"].as_array().unwrap().iter().find(|item| item["id"] == made["id"]).unwrap()["layers"];
        let [x, y, w, h] = frame(&mut doc, &id(&layers[0]));
        assert!((w - h).abs() < 0.01, "{width} × {height} changed the ring to {w} × {h}");
        for i in [1, 2] {
            let [a, b, c, d] = frame(&mut doc, &id(&layers[i]));
            assert!((a + c / 2.0 - x - w / 2.0).abs() < 0.01);
            assert!((b + d / 2.0 - y - h / 2.0).abs() < 0.01);
        }
    }
}

/// A disc reaching all four edges must not be stretched as if it were a backdrop.
#[test]
fn round_art_on_all_four_edges_stays_round_and_centred() {
    let mut doc = new(1000, 1000);
    let p = page(&doc);
    for side in [1000, 460] {
        run(
            &mut doc,
            "shape.add",
            json!({
                "parent": p, "geometry": { "preset": "ellipse" }, "fill": red(),
                "frame": { "x": 500 - side / 2, "y": 500 - side / 2, "width": side, "height": side }
            }),
        );
    }
    run(&mut doc, "page.adapt", json!({ "id": p, "width": 1200, "height": 630 }));
    let design = doc.inspect().unwrap();
    for layer in design["pages"][1]["layers"].as_array().unwrap() {
        let [x, y, w, h] = frame(&mut doc, &id(layer));
        assert!((w - h).abs() < 0.01);
        assert!((x + w / 2.0 - 600.0).abs() < 0.01);
        assert!((y + h / 2.0 - 315.0).abs() < 0.01);
    }
}
