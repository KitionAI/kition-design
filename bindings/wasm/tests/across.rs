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

/// On a banner the title comes to stand beside the tiles. Both rows then keep clear of it
/// and stay one pattern, also when it is only as high as the first of them.
#[test]
fn rows_do_not_go_across_a_title_that_now_stands_beside_them() {
    for (text, size) in [("Tile\nfair", 170), ("Tile fair", 110)] {
        let mut doc = new(1080, 1440);
        let page = page(&doc);
        let title = id(&run(
            &mut doc,
            "text.add",
            json!({ "parent": page, "text": text, "fontFamily": "Inter", "fontSize": size, "frame": { "x": 80, "y": 80 } }),
        ));
        let rows = [900, 1170].map(|y| [0, 270, 540, 810].map(|x| shape(&mut doc, &page, [x, y, 270, 270], Value::Null)));
        for (width, height, reaches) in [(1080, 1080, true), (1280, 720, true), (1500, 500, false), (900, 383, false)] {
            let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
            let content = layers(&doc, &made);
            let [left, top, wide, high] = frame(&mut doc, &copy(&content, &title));
            let spans = rows.each_ref().map(|row| {
                let cells = row.each_ref().map(|tile| frame(&mut doc, &copy(&content, tile)));
                for [x, y, w, h] in cells {
                    let apart = x >= left + wide - 0.5 || x + w <= left + 0.5 || y >= top + high - 0.5 || y + h <= top + 0.5;
                    assert!(apart, "{text:?} on {width} x {height}: the title at {left}, {top} is covered by the tile at {x}, {y}");
                }
                for pair in cells.windows(2) {
                    near(pair[0][0] + pair[0][2], pair[1][0]);
                }
                (cells[0][0], cells[3][0] + cells[3][2])
            });
            near(spans[0].0, spans[1].0);
            near(spans[0].1, spans[1].1);
            if reaches {
                near(spans[0].0, 0.0);
                near(spans[0].1, f64::from(width));
            } else {
                assert_eq!(made["needsReview"], true);
            }
        }
    }
}

/// A title turned on its side stands beside the tiles on a page that is wider than high. That leaves the
/// pattern short of the edges, so the answer asks for a look.
#[test]
fn rows_do_not_go_across_a_turned_title_beside_them_and_need_a_review() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let title = json!({
        "parent": page, "text": "Tile fair", "fontFamily": "Inter", "fontSize": 80, "rotation": 270,
        "frame": { "x": -160, "y": 380, "width": 600 }
    });
    let title = id(&run(&mut doc, "text.add", title));
    let rows = [900, 1170].map(|y| [0, 270, 540, 810].map(|x| shape(&mut doc, &page, [x, y, 270, 270], Value::Null)));
    let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1440, "height": 1080 }));
    let content = layers(&doc, &made);
    let [x, y, length, height] = frame(&mut doc, &copy(&content, &title));
    let (right, foot) = (x + (length + height) / 2.0, y + (height + length) / 2.0);
    for row in &rows {
        let [left, top, _, _] = frame(&mut doc, &copy(&content, &row[0]));
        assert!(left >= right - 0.5 || top >= foot - 0.5, "the title goes to {right}, {foot}, a row begins at {left}, {top}");
    }
    assert_eq!(made["needsReview"], true);
}

/// A figure across a join of the second row keeps that row as it is, and the first row with it.
#[test]
fn rows_that_touch_go_across_the_page_together_or_not_at_all() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let rows = [0, 360].map(|y| [0, 540].map(|x| shape(&mut doc, &page, [x, y, 540, 360], Value::Null)));
    shape(&mut doc, &page, [450, 450, 180, 180], json!({ "preset": "ellipse" }));
    let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080 }));
    let content = layers(&doc, &made);
    let [first, second] = rows.map(|row| row.map(|tile| frame(&mut doc, &copy(&content, &tile))));
    for (above, below) in first.into_iter().zip(second) {
        near(above[0], below[0]);
        near(above[2], below[2]);
    }
}

/// A disc in the place of a tile, and discs above a strip, belong to the pattern: its joins stay in line. A
/// picture set in from the sides does not, and the strip above it reaches both edges.
#[test]
fn rows_do_not_go_across_without_the_pieces_that_go_on_with_them() {
    let disc = || json!({ "preset": "ellipse" });
    let adapted = |doc: &mut DesignDocument, page: &str| {
        let made = run(doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080 }));
        let content = layers(doc, &made);
        (made, content)
    };

    let mut doc = new(1080, 1440);
    let poster = page(&doc);
    let first = [0, 270, 540, 810].map(|x| shape(&mut doc, &poster, [x, 0, 270, 270], if x == 270 { disc() } else { Value::Null }));
    let second = [0, 270, 540, 810].map(|x| shape(&mut doc, &poster, [x, 270, 270, 270], Value::Null));
    run(
        &mut doc,
        "text.add",
        json!({ "parent": poster, "text": "Tile fair", "fontFamily": "Inter", "fontSize": 110, "frame": { "x": 80, "y": 800 } }),
    );
    let (made, content) = adapted(&mut doc, &poster);
    for (above, below) in first.iter().zip(&second) {
        let [above, below] = [above, below].map(|tile| frame(&mut doc, &copy(&content, tile)));
        near(above[0], below[0]);
        near(above[2], below[2]);
    }
    assert_eq!(made["needsReview"], true);

    let mut doc = new(1080, 1440);
    let poster = page(&doc);
    let discs = [0, 540].map(|x| shape(&mut doc, &poster, [x, 0, 540, 540], disc()));
    let strip = [0, 360, 720].map(|x| shape(&mut doc, &poster, [x, 540, 360, 180], Value::Null));
    let (_, content) = adapted(&mut doc, &poster);
    let [left, right] = discs.map(|disc| frame(&mut doc, &copy(&content, &disc)));
    let [start, _, end] = strip.map(|tile| frame(&mut doc, &copy(&content, &tile)));
    near(left[0], start[0]);
    near(right[0] + right[2], end[0] + end[2]);

    let mut doc = new(1080, 1440);
    let poster = page(&doc);
    let strip = [0, 360, 720].map(|x| shape(&mut doc, &poster, [x, 0, 360, 180], Value::Null));
    shape(&mut doc, &poster, [100, 180, 880, 700], disc());
    let (_, content) = adapted(&mut doc, &poster);
    let [start, _, end] = strip.map(|tile| frame(&mut doc, &copy(&content, &tile)));
    near(start[0], 0.0);
    near(end[0] + end[2], 1080.0);
}

/// Bricks set off by half a tile stay in register with the tiles above them.
#[test]
fn rows_do_not_go_across_when_bricks_below_are_set_off_by_half_a_tile() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let tiles = [0, 270, 540, 810].map(|x| shape(&mut doc, &page, [x, 0, 270, 270], Value::Null));
    let bricks = [135, 405, 675].map(|x| shape(&mut doc, &page, [x, 270, 270, 270], Value::Null));
    let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080 }));
    let content = layers(&doc, &made);
    for (tile, brick) in tiles.iter().zip(&bricks) {
        let [tile, brick] = [tile, brick].map(|layer| frame(&mut doc, &copy(&content, layer)));
        near(brick[0], tile[0] + tile[2] / 2.0);
    }
    assert_eq!(made["needsReview"], true);
}

/// A mark whose pieces keep their places needs no look, on a page of the same proportions or another.
#[test]
fn rows_that_go_across_with_every_piece_need_no_review() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let mark = id(&run(&mut doc, "frame.add", json!({ "parent": page, "frame": { "x": 440, "y": 300, "width": 200, "height": 200 } })));
    for (at, geometry) in [([0, 0], Value::Null), ([100, 0], json!({ "preset": "ellipse" })), ([0, 100], Value::Null), ([100, 100], Value::Null)] {
        shape(&mut doc, &mark, [at[0], at[1], 100, 100], geometry);
    }
    for (width, height) in [(540, 720), (1080, 1080)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        assert_eq!(made["needsReview"], false, "{width} x {height}");
    }
}
