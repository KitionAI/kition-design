//! A hand-built program in a tall poster, then again on a wide cover.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

fn program() -> (DesignDocument, [String; 5]) {
    let mut doc = new(1000, 1320);
    let p = page(&doc);
    let text = |parent: &str, words: &str, size: u32, x: u32, y: u32| json!({ "parent": parent, "text": words, "fontFamily": "Inter", "fontSize": size, "frame": { "x": x, "y": y } });
    let title = id(&run(&mut doc, "text.add", text(&p, "Night\nclass", 136, 60, 60)));
    let agenda = id(&run(
        &mut doc,
        "frame.add",
        json!({
            "parent": p, "frame": { "x": 60, "y": 480, "width": 880 },
            "layout": { "direction": "vertical", "gap": 30 }
        }),
    ));
    for line in ["Mixing pigments", "Printing a first copy", "Making a small book"] {
        run(&mut doc, "text.add", json!({ "parent": agenda, "text": line, "fontFamily": "Inter", "fontSize": 60 }));
    }
    let code = id(&run(
        &mut doc,
        "code.add",
        json!({
            "parent": p, "text": "https://example.com/weekend-class", "frame": { "x": 60, "y": 1010, "width": 220 }
        }),
    ));
    let date = id(&run(&mut doc, "text.add", text(&p, "Friday, 7 PM", 56, 320, 1010)));
    let note = id(&run(&mut doc, "text.add", text(&p, "Seating is limited", 40, 320, 1120)));
    (doc, [title, agenda, code, date, note])
}

fn copies<const N: usize>(doc: &DesignDocument, made: &Value, ids: &[String; N]) -> [String; N] {
    let design = doc.inspect().unwrap();
    let page = design["pages"].as_array().unwrap().iter().find(|item| item["id"] == made["id"]).unwrap();
    ids.each_ref().map(|source| id(page["layers"].as_array().unwrap().iter().find(|item| item["source"] == *source).unwrap()))
}

#[test]
fn wide_columns_leave_the_program_beside_the_title_and_keep_the_code_scannable() {
    let (mut doc, ids) = program();
    let p = page(&doc);
    for (width, height) in [(900, 383), (1200, 630), (1280, 720), (1500, 500)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": p, "width": width, "height": height }));
        let [title, agenda, code, date, note] = copies(&doc, &made, &ids);
        let [x, y, w, h] = frame(&mut doc, &title);
        let [left, top, wide, high] = frame(&mut doc, &agenda);
        assert!(x + w < left && y < top + high && top < y + h, "{width} × {height}: heading ends at {}, list starts at {left}", x + w);
        assert!(left + wide <= f64::from(width) && top + high <= f64::from(height));
        let [u, v, side, tall] = frame(&mut doc, &code);
        assert!(y + h < v && u + side < left && v + tall <= f64::from(height));
        assert_eq!(side, tall);
        for item in [date, note] {
            let [a, b, w, h] = frame(&mut doc, &item);
            assert!(a > u + side && a + w < left && b > y + h && b + h <= f64::from(height));
        }
        let found = doc.check();
        assert!(
            !found.iter().any(|f| f.code == "design.unscannable-code" || f.code == "design.text-overflow" || f.code == "design.overlap-text"),
            "{found:?}"
        );
        run(&mut doc, "text.set", json!({ "id": ids[0], "text": "Day\nclass" }));
        assert_eq!(get(&mut doc, &title)["drawn"]["text"], "Day\nclass");
        run(&mut doc, "text.set", json!({ "id": title, "text": "Local" }));
        run(&mut doc, "text.set", json!({ "id": ids[0], "text": "Night\nclass" }));
        assert_eq!(get(&mut doc, &title)["drawn"]["text"], "Local");
    }
}

#[test]
fn wide_columns_leave_a_portrait_or_a_partial_selection_alone() {
    let (mut doc, ids) = program();
    let p = page(&doc);
    let portrait = run(&mut doc, "page.adapt", json!({ "id": p, "width": 800, "height": 1056 }));
    let [title, agenda, ..] = copies(&doc, &portrait, &ids);
    let [x, y, _, h] = frame(&mut doc, &title);
    let [left, top, ..] = frame(&mut doc, &agenda);
    assert!((x - left).abs() < 0.01 && y + h < top);
    let partial = run(&mut doc, "page.adapt", json!({ "id": p, "width": 1200, "height": 630, "ids": [ids[0], ids[1]] }));
    let [_, _, code, ..] = copies(&doc, &partial, &ids);
    assert_eq!(get(&mut doc, &code)["hidden"], true);
}

#[test]
fn wide_columns_fit_the_heading_art_without_covering_the_sign_up_details() {
    let (mut doc, ids) = program();
    let p = page(&doc);
    let disc = id(&run(
        &mut doc,
        "shape.add",
        json!({
            "parent": p, "fill": red(), "geometry": { "preset": "ellipse" },
            "frame": { "x": 640, "y": -80, "width": 420, "height": 420 }
        }),
    ));
    for (width, height) in [(900, 383), (1500, 500)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": p, "width": width, "height": height }));
        let [title, agenda, code, ..] = copies(&doc, &made, &ids);
        let [art] = copies(&doc, &made, std::array::from_ref(&disc));
        let [x, y, w, h] = frame(&mut doc, &art);
        let [start, _, wide, _] = frame(&mut doc, &title);
        assert_eq!(w, h);
        assert!(w > 0.0 && y < 0.0 && y + h > 0.0);
        assert!(start + wide < x && x + w < frame(&mut doc, &agenda)[0]);
        assert!(y + h < frame(&mut doc, &code)[1]);
    }
}

#[test]
fn wide_columns_give_a_short_list_more_room_but_keep_the_heading_largest() {
    let (mut doc, ids) = program();
    let p = page(&doc);
    let made = run(&mut doc, "page.adapt", json!({ "id": p, "width": 1500, "height": 500 }));
    let [title, agenda, code, ..] = copies(&doc, &made, &ids);
    let own = |item: &Value| item["sourceScale"].as_f64().unwrap_or(1.0);
    let list = get(&mut doc, &agenda);
    assert!(own(&list) > own(&get(&mut doc, &code)), "use the spare width of the right column");
    let row = list["layers"][0].as_str().unwrap();
    let size = |item: &Value| item["drawn"]["fontSize"].as_f64().unwrap();
    assert!(size(&get(&mut doc, &title)) > size(&get(&mut doc, row)));
}
