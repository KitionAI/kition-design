//! Where layers lie and what is drawn, down to the pixel.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use kition_design_kdm::{DesignModel, create_kdm_state, fields, types};
use kition_design_scene::{Behind, Drawing, Letters, Options, Pictures, page_svg, sheet};
use kition_kit::kdm::{ActorId, KdmState, ObjectId, Origin};
use kition_kit::session::MemoryBlobs;
use serde_json::{Value, json};

fn id(text: &str) -> ObjectId {
    ObjectId::from_string(text)
}

/// A page of 100 × 100 with these layers: who holds it, its id and its fields.
fn page(layers: &[(&str, &str, Value)]) -> KdmState {
    let mut state = create_kdm_state("Test", 100.0, 100.0, ActorId::random(), &Origin::system("create")).unwrap();
    state
        .transact(&Origin::person("person:test"), |tx| {
            for (holder, name, value) in layers {
                tx.create_with_id(types::LAYER, &id(name), fields(value.clone()))?;
                let at = tx.list_items(&id(holder), "layers")?.len();
                tx.list_insert(&id(holder), "layers", at, &id(name))?;
            }
            Ok(())
        })
        .unwrap();
    state
}

fn boxed(kind: &str, [x, y, w, h]: [f64; 4], more: Value) -> Value {
    let mut layer = json!({ "kind": kind, "name": kind, "position": { "x": x, "y": y }, "size": { "width": w, "height": h } });
    if let (Value::Object(layer), Value::Object(more)) = (&mut layer, more) {
        layer.extend(more);
    }
    layer
}

fn red() -> Value {
    json!({ "fill": { "color": { "rgb": "#FF0000" } } })
}

/// Where each layer lies in what holds it.
fn frames(state: &KdmState) -> Vec<(String, [f64; 4])> {
    let model = DesignModel::read(state);
    let sheet = sheet(&model.pages[0]);
    let frame = |placed: &kition_design_scene::Placed<'_>| [placed.position.x, placed.position.y, placed.size.width, placed.size.height];
    sheet.every().into_iter().map(|(placed, _)| (placed.layer.id.as_str().to_owned(), frame(placed))).collect()
}

fn pixel(state: &KdmState, x: f64, y: f64) -> [u8; 4] {
    let model = DesignModel::read(state);
    let blobs = MemoryBlobs::default();
    let drawing = Drawing::of(&sheet(&model.pages[0]), &blobs, Behind::Page).unwrap();
    drawing.rgba(x, y, 1.0, 1, 1).unwrap().try_into().unwrap()
}

#[test]
fn a_row_shares_the_room_that_is_left() {
    let row =
        json!({ "layout": { "direction": "horizontal", "gap": 10, "padding": { "left": 5, "right": 5, "top": 5, "bottom": 5 }, "align": "center" } });
    let fill = json!({ "sizing": { "horizontal": "fill", "vertical": "fixed" } });
    let state = page(&[
        ("page", "row", boxed("frame", [0.0, 0.0, 100.0, 50.0], row)),
        ("row", "a", boxed("shape", [9.0, 9.0, 20.0, 10.0], json!({}))),
        ("row", "b", boxed("shape", [0.0, 0.0, 1.0, 20.0], fill.clone())),
        ("row", "c", boxed("shape", [0.0, 0.0, 1.0, 40.0], fill)),
    ]);
    let all = frames(&state);
    assert_eq!(all[1].1, [5.0, 20.0, 20.0, 10.0]);
    assert_eq!(all[2].1, [35.0, 15.0, 25.0, 20.0]);
    assert_eq!(all[3].1, [70.0, 5.0, 25.0, 40.0]);
}

#[test]
fn a_frame_hugs_a_column_in_a_row_and_hidden_layers_take_no_room() {
    let layout = |direction: &str| json!({ "layout": { "direction": direction, "gap": 4, "distribute": "spaceBetween" }, "sizing": { "horizontal": "hug", "vertical": "hug" } });
    let state = page(&[
        ("page", "row", boxed("frame", [0.0, 0.0, 1.0, 1.0], layout("horizontal"))),
        ("row", "column", boxed("frame", [0.0, 0.0, 1.0, 1.0], layout("vertical"))),
        ("column", "a", boxed("shape", [0.0, 0.0, 20.0, 10.0], json!({}))),
        ("column", "gone", boxed("shape", [0.0, 0.0, 90.0, 90.0], json!({ "hidden": true }))),
        ("column", "b", boxed("shape", [0.0, 0.0, 5.0, 10.0], json!({ "sizing": { "horizontal": "fill", "vertical": "fixed" } }))),
        ("row", "c", boxed("shape", [0.0, 0.0, 10.0, 10.0], json!({}))),
    ]);
    let all: std::collections::BTreeMap<String, [f64; 4]> = frames(&state).into_iter().collect();
    assert_eq!(all["row"], [0.0, 0.0, 34.0, 24.0]);
    assert_eq!(all["column"], [0.0, 0.0, 20.0, 24.0]);
    assert_eq!(all["b"], [0.0, 14.0, 20.0, 10.0]);
    assert_eq!(all["c"], [24.0, 0.0, 10.0, 10.0]);
}

#[test]
fn a_turned_layer_in_a_turned_group_lies_where_it_is_drawn() {
    let state = page(&[
        ("page", "group", boxed("group", [20.0, 20.0, 0.0, 0.0], json!({ "rotation": 90 }))),
        ("group", "a", boxed("shape", [0.0, 0.0, 40.0, 20.0], red())),
    ]);
    let model = DesignModel::read(&state);
    let sheet = sheet(&model.pages[0]);
    let (placed, spot) = sheet.every()[1];
    let bounds = spot.bounds(placed.size).map(f64::round);
    assert_eq!(bounds, [30.0, 10.0, 50.0, 50.0]);
    assert_eq!((pixel(&state, 40.0, 12.0), pixel(&state, 25.0, 30.0)), ([255, 0, 0, 255], [255, 255, 255, 255]));
}

#[test]
fn layers_are_drawn_clipped_rounded_and_through_each_other() {
    let clip = json!({ "clip": true, "corners": { "topLeft": 20, "topRight": 0, "bottomRight": 0, "bottomLeft": 0 } });
    let half = json!({ "fill": { "color": { "rgb": "#0000FF" } }, "opacity": 0.5 });
    let state = page(&[
        ("page", "frame", boxed("frame", [10.0, 10.0, 40.0, 40.0], clip)),
        ("frame", "a", boxed("shape", [0.0, 0.0, 90.0, 90.0], red())),
        ("page", "b", boxed("shape", [80.0, 80.0, 10.0, 10.0], half)),
    ]);
    assert_eq!(pixel(&state, 45.0, 45.0), [255, 0, 0, 255]);
    assert_eq!(pixel(&state, 60.0, 60.0), [255, 255, 255, 255], "outside the frame");
    assert_eq!(pixel(&state, 11.0, 11.0), [255, 255, 255, 255], "outside its corner");
    let [r, g, b, _] = pixel(&state, 85.0, 85.0);
    assert!(r.abs_diff(128) < 2 && g.abs_diff(128) < 2 && b == 255, "{r} {g} {b}");
}

#[test]
fn a_shadow_falls_and_a_code_can_be_read() {
    let shadow = json!({ "fill": { "color": { "rgb": "#FF0000" } }, "effects": { "shadow": { "color": { "rgb": "#000000" }, "blur": 0, "distance": 10, "angle": 90 } } });
    let state = page(&[
        ("page", "a", boxed("shape", [10.0, 10.0, 20.0, 20.0], shadow)),
        ("page", "code", boxed("code", [50.0, 50.0, 50.0, 50.0], json!({ "text": "https://kition.ai" }))),
    ]);
    assert_eq!((pixel(&state, 15.0, 15.0), pixel(&state, 15.0, 35.0)), ([255, 0, 0, 255], [0, 0, 0, 255]));
    // The squares in three corners, after four of white.
    assert_eq!((pixel(&state, 52.0, 52.0), pixel(&state, 57.0, 60.0)), ([255, 255, 255, 255], [0, 0, 0, 255]));
}

#[test]
fn a_picture_covers_its_box_about_its_focus() {
    // Two pixels: red and blue.
    let mut pixels = resvg_png(2, 1, &[[255, 0, 0, 255], [0, 0, 255, 255]]);
    let hash = kition_kit::kdm::asset::sha256_hex(&pixels);
    let blobs = MemoryBlobs([(hash.clone(), std::mem::take(&mut pixels).into())].into());
    let at = |focus: f64| {
        let image = json!({ "asset": { "asset": format!("kition-asset:{hash}"), "mime": "image/png" }, "focus": { "x": focus, "y": 0.5 } });
        let state = page(&[("page", "a", boxed("image", [0.0, 0.0, 100.0, 100.0], image))]);
        let model = DesignModel::read(&state);
        let drawing = Drawing::of(&sheet(&model.pages[0]), &blobs, Behind::Page).unwrap();
        // A quarter of a pixel from the outer edge of the picture. In the middle of a pixel the renderer's bicubic filter
        // takes an eighteenth of the color from the one beside it, and between the two one goes over into the other.
        let rgba = drawing.rgba(24.5 + 50.0 * focus, 49.5, 1.0, 1, 1).unwrap();
        (rgba[0], rgba[2])
    };
    assert!(at(0.0) == (255, 0) && at(1.0) == (0, 255), "{:?} {:?}", at(0.0), at(1.0));
}

fn resvg_png(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut map = resvg::tiny_skia::Pixmap::new(width, height).unwrap();
    for (to, [r, g, b, a]) in map.pixels_mut().iter_mut().zip(pixels) {
        *to = resvg::tiny_skia::ColorU8::from_rgba(*r, *g, *b, *a).premultiply();
    }
    map.encode_png().unwrap()
}

#[test]
fn the_editor_finds_its_layers_and_an_exported_page_names_none() {
    let state = page(&[("page", "a", boxed("shape", [0.0, 0.0, 10.0, 10.0], red()))]);
    let model = DesignModel::read(&state);
    let blobs = MemoryBlobs::default();
    let svg = |marks| {
        page_svg(
            &sheet(&model.pages[0]),
            &Options { pictures: Pictures::Inline, blobs: &blobs, marks, behind: Behind::Nothing, letters: Letters::Outlines, hole: false },
        )
    };
    assert!(svg(true).contains(r#"data-layer="a""#) && !svg(false).contains("data-layer"));
    assert!(!svg(false).contains("<rect"), "no background");
}
