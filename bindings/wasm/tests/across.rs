//! Edge-to-edge patterns drawn by hand on a poster and in a frame.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

fn shape(doc: &mut DesignDocument, parent: &str, [x, y, width, height]: [u32; 4], geometry: Value) -> String {
    let mut params = json!({ "parent": parent, "frame": { "x": x, "y": y, "width": width, "height": height }, "fill": red() });
    if !geometry.is_null() {
        params["geometry"] = geometry;
    }
    id(&run(doc, "shape.add", params))
}

fn layers(doc: &DesignDocument, made: &Value) -> Value {
    let design = doc.inspect().unwrap();
    design["pages"].as_array().unwrap().iter().find(|p| p["id"] == made["id"]).unwrap()["layers"].clone()
}

fn copy(layers: &Value, source: &str) -> String {
    id(layers.as_array().unwrap().iter().find(|layer| layer["source"] == source).unwrap())
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 0.01, "expected {expected}, got {actual}");
}

#[test]
fn stripes_reach_across_the_stretched_frame_and_follow_their_colors() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let awning = id(&run(&mut doc, "frame.add", json!({ "parent": page, "frame": { "width": 1080, "height": 236 } })));
    let stripes = [(0, 240), (240, 480), (720, 360)].map(|(x, width)| shape(&mut doc, &awning, [x, 0, width, 236], Value::Null));
    for (width, height) in [(1080, 1080), (842, 1191), (1500, 500)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        let content = layers(&doc, &made);
        let [_, _, wide, high] = frame(&mut doc, &copy(&content, &awning));
        near(wide, f64::from(width));
        let inner = &content[0]["layers"];
        let mut edge = 0.0;
        for stripe in &stripes {
            let [x, y, w, h] = frame(&mut doc, &copy(inner, stripe));
            near(x, edge);
            near(y, 0.0);
            near(h, high);
            near(w, frame(&mut doc, stripe)[2] * wide / 1080.0);
            edge = x + w;
        }
        near(edge, wide);
        let first = copy(inner, &stripes[0]);
        let blue = json!({ "color": { "rgb": "#2244CC" } });
        run(&mut doc, "shape.set", json!({ "id": stripes[0], "fill": blue }));
        assert_eq!(get(&mut doc, &first)["drawn"]["fill"], blue);
        run(&mut doc, "shape.set", json!({ "id": first, "fill": red() }));
        run(&mut doc, "shape.set", json!({ "id": stripes[0], "fill": { "color": { "rgb": "#FFCC00" } } }));
        assert_eq!(get(&mut doc, &first)["drawn"]["fill"], red());
    }
}

#[test]
fn tiles_reach_across_the_page_and_keep_the_figures_on_them() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let tiles = [0, 360].map(|y| [0, 360, 720].map(|x| shape(&mut doc, &page, [x, y, 360, 360], Value::Null)));
    let path = json!({ "paths": [{ "d": "M0 0 H360 Q360 360 0 360 Z", "width": 360, "height": 360, "filled": true, "stroked": false }] });
    let arc = shape(&mut doc, &page, [0, 0, 360, 360], path);
    let disc = shape(&mut doc, &page, [780, 420, 240, 240], json!({ "preset": "ellipse" }));
    for (width, height) in [(1080, 1080), (1200, 630)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        let content = layers(&doc, &made);
        let mut at = |source: &str| frame(&mut doc, &copy(&content, source));
        for row in &tiles {
            let mut edge = 0.0;
            for tile in row {
                let [x, _, w, _] = at(tile);
                near(x, edge);
                edge = x + w;
            }
            near(edge, f64::from(width));
        }
        assert_eq!(at(&arc), at(&tiles[0][0]));
        let [left, top, wide, high] = at(&tiles[1][2]);
        let [x, y, w, h] = at(&disc);
        near(w, h);
        near(x + w / 2.0, left + wide / 2.0);
        near(y + h / 2.0, top + high / 2.0);
        assert!(w > 0.0 && w <= wide && h <= high);
    }
}

#[test]
fn a_gap_in_a_row_is_not_closed_across_the_page() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let left = shape(&mut doc, &page, [0, 0, 360, 180], Value::Null);
    let right = shape(&mut doc, &page, [720, 0, 360, 180], Value::Null);
    for omit in [false, true] {
        let mut params = json!({ "id": page, "width": 1080, "height": 1080 });
        if omit {
            shape(&mut doc, &page, [360, 0, 360, 180], Value::Null);
            params["ids"] = json!([left, right]);
        }
        let made = run(&mut doc, "page.adapt", params);
        let content = layers(&doc, &made);
        let [x, _, w, _] = frame(&mut doc, &copy(&content, &left));
        let [start, _, _, _] = frame(&mut doc, &copy(&content, &right));
        assert!(start > x + w);
        if omit {
            assert_eq!(content[2]["hidden"], true);
        }
    }
}

#[test]
fn a_row_across_a_background_keeps_each_outline_with_its_tile() {
    for background in [false, true] {
        let mut doc = new(1080, 1440);
        let page = page(&doc);
        if background {
            shape(&mut doc, &page, [0, 0, 1080, 1440], Value::Null);
        }
        let tiles = [0, 360, 720].map(|x| shape(&mut doc, &page, [x, 0, 360, 360], Value::Null));
        let rim = id(&run(
            &mut doc,
            "shape.add",
            json!({
                "parent": page, "frame": { "x": 360, "width": 360, "height": 360 },
                "fill": { "none": true }, "stroke": { "color": { "rgb": "#123456" }, "width": 3 }
            }),
        ));
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080 }));
        let content = layers(&doc, &made);
        let middle = frame(&mut doc, &copy(&content, &tiles[1]));
        near(middle[2], 360.0);
        assert_eq!(frame(&mut doc, &copy(&content, &rim)), middle);
    }
}

#[test]
fn a_figure_across_a_join_stays_in_the_same_place_on_both_tiles() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let left = shape(&mut doc, &page, [0, 0, 540, 360], Value::Null);
    let right = shape(&mut doc, &page, [540, 0, 540, 360], Value::Null);
    let badge = shape(&mut doc, &page, [450, 90, 180, 180], json!({ "preset": "ellipse" }));
    let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080 }));
    let content = layers(&doc, &made);
    let [x, _, w, h] = frame(&mut doc, &copy(&content, &left));
    let [center, _, diameter, _] = frame(&mut doc, &copy(&content, &badge));
    near(w / h, 1.5);
    near(x + w, center + diameter / 2.0);
    near(x + w, frame(&mut doc, &copy(&content, &right))[0]);
}

#[test]
fn transparent_tiles_and_rounded_squares_are_not_stretched_across_the_page() {
    for rounded in [true, false] {
        let mut doc = new(1080, 1440);
        let page = page(&doc);
        let tiles = [0, 360, 720].map(|x| shape(&mut doc, &page, [x, 0, 360, 360], Value::Null));
        if rounded {
            let corners = json!({ "topLeft": 180, "topRight": 180, "bottomLeft": 180, "bottomRight": 180 });
            for tile in &tiles {
                run(&mut doc, "shape.set", json!({ "id": tile, "corners": corners }));
            }
        } else {
            run(&mut doc, "shape.set", json!({ "id": tiles[1], "fill": { "color": { "rgb": "#0099FF", "alpha": 0 } } }));
        }
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1500, "height": 500 }));
        let content = layers(&doc, &made);
        for tile in tiles {
            let [_, _, width, height] = frame(&mut doc, &copy(&content, &tile));
            near(width, height);
        }
    }
}
