//! What `file.import` makes of other files.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use resvg::tiny_skia::Pixmap;
use serde_json::{Value, json};

/// Brings in an SVG as a page of its own; its page as it is read, and the answer.
#[track_caller]
fn svg(doc: &mut DesignDocument, inner: &str) -> (Value, Value) {
    let file = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="400" height="300" viewBox="0 0 400 300">{inner}</svg>"#
    );
    let answer = run(doc, "file.import", json!({ "base64": STANDARD.encode(file) }));
    let design = doc.inspect().unwrap();
    let page = design["pages"].as_array().unwrap().iter().find(|page| page["id"] == answer["pages"][0]).unwrap().clone();
    (page, answer)
}

/// The layers of a page or a layer, each as it is read alone.
fn layers(doc: &mut DesignDocument, of: &Value) -> Vec<Value> {
    of["layers"].as_array().into_iter().flatten().map(|layer| get(doc, layer["id"].as_str().unwrap())).collect()
}

fn at(layer: &Value) -> [f64; 4] {
    ["x", "y", "width", "height"].map(|side| layer["frame"][side].as_f64().unwrap())
}

#[track_caller]
fn close(one: [f64; 4], other: [f64; 4], near: f64) {
    assert!(one.iter().zip(other).all(|(one, other)| (one - other).abs() <= near), "{one:?} is not {other:?}");
}

/// A page as it looks.
fn seen(doc: &mut DesignDocument, page: &str) -> Pixmap {
    let picture = run(doc, "file.render", json!({ "target": { "objectId": page } }));
    Pixmap::decode_png(&bytes(&picture["png"])).unwrap()
}

/// How far the colors of two pictures are apart, in the mean of all their points, from 0 to 255.
#[track_caller]
fn apart(one: &Pixmap, other: &Pixmap) -> f64 {
    assert_eq!((one.width(), one.height()), (other.width(), other.height()));
    let sum: u64 = one.data().iter().zip(other.data()).map(|(one, other)| u64::from(one.abs_diff(*other))).sum();
    sum as f64 / one.data().len() as f64
}

#[test]
fn shapes_of_an_svg_are_shapes() {
    let mut doc = new(100, 100);
    let (page, answer) = svg(
        &mut doc,
        r##"<rect width="400" height="300" fill="#F6EFE2"/>
        <rect id="Card" x="20" y="30" width="200" height="100" rx="12" fill="#1F5C45" stroke="#E8742A" stroke-width="4"/>
        <ellipse cx="300" cy="80" rx="60" ry="40" fill="#E8742A" fill-opacity="0.5"/>
        <rect x="40" y="180" width="100" height="40" transform="rotate(30 90 200)" fill="#111111"/>
        <path d="M200 200L300 200L250 280Z" style="fill: light-dark(#005BBB, var(--dark, #FFFFFF))"/>"##,
    );
    assert_eq!((page["size"]["width"].as_f64(), page["size"]["height"].as_f64()), (Some(400.0), Some(300.0)));
    assert_eq!(page["fill"]["color"]["rgb"], "#F6EFE2", "a box behind everything is what fills the page");
    assert_eq!((&answer["ids"], &answer["drawnAsPictures"], &answer["missingImages"]), (&json!([]), &json!([]), &json!(0)));
    let layers = layers(&mut doc, &page);
    assert!(layers.len() == 4 && layers.iter().all(|layer| layer["kind"] == "shape"), "{layers:?}");
    let [card, ellipse, turned, triangle] = [0, 1, 2, 3].map(|at| &layers[at]);
    close(at(card), [20.0, 30.0, 200.0, 100.0], 0.01);
    assert_eq!((card["name"].as_str(), card["stroke"]["width"].as_f64()), (Some("Card"), Some(4.0)));
    assert!((card["corners"]["topLeft"].as_f64().unwrap() - 12.0).abs() < 0.3, "{card}");
    assert_eq!((&ellipse["geometry"]["preset"], ellipse["fill"]["color"]["alpha"].as_f64()), (&json!("ellipse"), Some(0.5)));
    close(at(turned), [40.0, 180.0, 100.0, 40.0], 0.05);
    assert_eq!((turned["rotation"].as_f64(), turned.get("geometry")), (Some(30.0), None));
    close(at(triangle), [200.0, 200.0, 100.0, 80.0], 0.01);
    assert_eq!(triangle["fill"]["color"]["rgb"], "#005BBB", "a design has the light look");
}

#[test]
fn what_is_clear_leaves_the_page_white() {
    let mut doc = new(100, 100);
    let (page, _) =
        svg(&mut doc, r##"<rect width="400" height="300" fill="transparent"/><rect x="10" y="10" width="50" height="50" fill="#111111"/>"##);
    assert_eq!((page["layers"].as_array().unwrap().len(), page["fill"]["color"]["rgb"].as_str()), (1, Some("#FFFFFF")), "{page}");
    let (page, _) = svg(&mut doc, r##"<rect width="400" height="300" fill="#FF0000" fill-opacity="0.5"/>"##);
    assert_eq!(page["layers"].as_array().unwrap().len(), 1, "half clear, it lies on the white page: {page}");
    let picture = seen(&mut doc, page["id"].as_str().unwrap());
    let point = picture.pixel(200, 150).unwrap();
    assert!(point.alpha() == 255 && point.red() == 255 && (126..=129).contains(&point.green()), "{point:?}");
}

#[test]
fn a_gradient_runs_where_it_ran() {
    let mut doc = new(100, 100);
    let (page, _) = svg(
        &mut doc,
        r##"<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#FF0000"/><stop offset="1" stop-color="#0000FF"/></linearGradient></defs>
        <rect x="100" y="50" width="200" height="200" fill="url(#g)"/>"##,
    );
    let layers = layers(&mut doc, &page);
    let stops = layers[0]["fill"]["gradient"]["stops"].as_array().unwrap();
    assert!(stops.len() >= 2, "{layers:?}");
    let picture = seen(&mut doc, page["id"].as_str().unwrap());
    let [left, right] = [104, 296].map(|x| picture.pixel(x, 150).unwrap());
    assert!(left.red() > 240 && left.blue() < 15 && right.blue() > 240 && right.red() < 15, "{left:?} {right:?}");
}

#[test]
fn words_of_an_svg_can_be_written_over() {
    let mut doc = new(100, 100);
    let (page, answer) = svg(
        &mut doc,
        r##"<text x="20" y="60" font-family="Inter" font-weight="700" font-size="40" fill="#C8102E">Autumn</text>
        <text x="200" y="150" font-family="Inter" font-size="20" text-anchor="middle"><tspan x="200">One line</tspan><tspan x="200" y="180">and another</tspan></text>
        <text x="20" y="250" font-family="Nobody Has This" font-size="20">Elsewhere</text>"##,
    );
    let layers = layers(&mut doc, &page);
    assert!(layers.len() == 3 && layers.iter().all(|layer| layer["kind"] == "text"), "{layers:?}");
    let [title, lines, other] = [0, 1, 2].map(|at| &layers[at]);
    assert_eq!((title["text"].as_str(), title["fontSize"].as_f64(), title["fontWeight"].as_u64()), (Some("Autumn"), Some(40.0), Some(700)));
    assert_eq!((title["fontFamily"].as_str(), title["color"]["rgb"].as_str()), (Some("Inter"), Some("#C8102E")));
    assert!((title["frame"]["x"].as_f64().unwrap() - 20.0).abs() < 0.5, "{title}");
    assert_eq!(
        (lines["text"].as_str(), lines["align"].as_str(), lines["lineSpacing"].as_f64()),
        (Some("One line\nand another"), Some("center"), Some(1.5))
    );
    let [x, _, width, _] = at(lines);
    assert!((x + width / 2.0 - 200.0).abs() < 1.0, "about where the file has its middle: {lines}");
    assert_eq!((other["fontFamily"].as_str(), &answer["missingFonts"]), (Some("Nobody Has This"), &json!(["Nobody Has This"])));
    // The baseline is where it was: the foot of an A stands on it.
    let picture = seen(&mut doc, page["id"].as_str().unwrap());
    let inked = |y: u32| (20..50).any(|x| picture.pixel(x, y).unwrap().green() < 128);
    assert!(inked(57) && !inked(63), "{title}");
}

#[test]
fn an_outline_cuts_and_what_a_design_has_not_is_a_picture() {
    let mut doc = new(100, 100);
    let photo = picture(200, 100);
    let (page, answer) = svg(
        &mut doc,
        &format!(
            r##"<defs><clipPath id="round"><circle cx="100" cy="50" r="40"/></clipPath><clipPath id="box"><rect x="220" y="20" width="100" height="60"/></clipPath>
            <mask id="fade"><rect x="20" y="180" width="100" height="100" fill="#888888"/></mask></defs>
            <image clip-path="url(#round)" width="200" height="100" xlink:href="data:image/png;base64,{photo}"/>
            <g id="Window" clip-path="url(#box)"><circle cx="220" cy="20" r="40" fill="#C8102E"/><circle cx="320" cy="80" r="40" fill="#005BBB"/></g>
            <g mask="url(#fade)"><rect x="20" y="180" width="100" height="100" fill="#22AA44"/></g>
            <image x="200" y="200" width="50" height="50" xlink:href="https://example.com/photo.png"/>"##
        ),
    );
    let layers = layers(&mut doc, &page);
    assert_eq!(layers.iter().map(|layer| layer["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["image", "frame", "image"], "{layers:?}");
    let [cut, window, masked] = [0, 1, 2].map(|at| &layers[at]);
    close(at(cut), [60.0, 10.0, 80.0, 80.0], 0.05);
    assert_eq!((&cut["geometry"]["preset"], cut["crop"]["left"].as_f64()), (&json!("ellipse"), Some(0.3)));
    close(at(window), [220.0, 20.0, 100.0, 60.0], 0.05);
    assert_eq!((window["name"].as_str(), window["clip"].as_bool()), (Some("Window"), Some(true)));
    close(at(masked), [20.0, 180.0, 100.0, 100.0], 1.0);
    assert_eq!((&answer["drawnAsPictures"], answer["missingImages"].as_u64()), (&json!([masked["id"]]), Some(1)));
    let picture = seen(&mut doc, page["id"].as_str().unwrap());
    let point = |x, y| picture.pixel(x, y).map(|point| [point.red(), point.green(), point.blue()]).unwrap();
    assert_eq!((point(100, 50), point(62, 12)), ([0x33, 0x66, 0xCC], [255; 3]), "a picture in a circle");
    assert_eq!((point(230, 30), point(210, 15)), ([0xC8, 0x10, 0x2E], [255; 3]), "cut by a box");
    let [red, green, _] = point(70, 230);
    assert!(red > 0x22 && red < 255 && green > 0xAA, "half seen through the mask: {:?}", point(70, 230));
}

/// The kit's own file of a poster looks the same when it comes back, in each kind it can.
#[test]
fn what_the_kit_writes_looks_the_same_when_it_is_read() {
    let (mut doc, made) = poster();
    let before = seen(&mut doc, &made.page);
    for (format, most) in [("svg", 0.5), ("pdf", 1.5), ("png", 0.5)] {
        let file = run(&mut doc, "file.export", json!({ "format": format, "pages": "1" }))["base64"].clone();
        let answer = run(&mut doc, "file.import", json!({ "base64": file, "name": format }));
        let after = seen(&mut doc, answer["pages"][0].as_str().unwrap());
        let apart = apart(&before, &after);
        assert!(apart < most, "{format}: {apart}");
    }
    let names: Vec<Value> = doc.inspect().unwrap()["pages"].as_array().unwrap().iter().map(|page| page["name"].clone()).collect();
    assert_eq!(names[1..], [json!("svg"), json!("pdf"), json!("png")]);
}

/// A page is measured in points, 72 to an inch: a business card comes out of the printer 3.5 inches wide.
#[test]
fn a_card_is_printed_as_large_as_a_card() {
    let kinds: Value = serde_json::from_str(include_str!("../../../crates/engine/model/data/kinds.json")).unwrap();
    let card = kinds.as_array().or_else(|| kinds["kinds"].as_array()).unwrap().iter().find(|kind| kind["id"] == "card").unwrap().clone();
    let [width, height] = ["width", "height"].map(|side| card[side].as_f64().unwrap());
    assert_eq!((width / 72.0, height / 72.0), (3.5, 2.0));
    let mut doc = new(width as u32, height as u32);
    let page = page(&doc);
    let words = json!({ "title": "Ming Zhou", "subtitle": "Product manager", "details": ["28 Plane Tree Road"] });
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "cardPlain", "look": "ivory", "words": words }));
    let wrong: Vec<_> = doc.check().into_iter().filter(|found| found.severity != kition_kit::diagnostics::Severity::Info).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let pdf = run(&mut doc, "file.export", json!({ "format": "pdf" }))["base64"].clone();
    let mut other = new(100, 100);
    run(&mut other, "file.import", json!({ "base64": pdf, "index": 0 }));
    let printed = other.inspect().unwrap()["pages"][0]["size"].clone();
    assert_eq!((printed["width"].as_f64(), printed["height"].as_f64()), (Some(252.0), Some(144.0)));
}

#[test]
fn pages_of_a_pdf_are_pages_in_the_order_asked_for() {
    let (mut doc, made) = poster();
    run(&mut doc, "page.adapt", json!({ "id": made.page, "width": 1080, "height": 1080, "name": "Square" }));
    run(&mut doc, "page.insert", json!({ "width": 600, "height": 400, "name": "Wide" }));
    let pdf = run(&mut doc, "file.export", json!({ "format": "pdf" }))["base64"].clone();
    let mut other = new(100, 100);
    let answer = run(&mut other, "file.import", json!({ "base64": pdf, "pages": "3,1", "index": 0, "name": "Set" }));
    let pages = other.inspect().unwrap()["pages"].as_array().unwrap().clone();
    let sizes: Vec<_> = pages.iter().map(|page| (page["size"]["width"].as_f64().unwrap(), page["size"]["height"].as_f64().unwrap())).collect();
    assert_eq!(sizes, [(600.0, 400.0), (1080.0, 1440.0), (100.0, 100.0)]);
    assert_eq!((&answer["pages"][0], &answer["pages"][1]), (&pages[0]["id"], &pages[1]["id"]));
    assert_eq!(pages[1]["layers"][0]["kind"], "image");
    // One of them goes in a page; several do not.
    let into = |pages: &str| json!({ "base64": pdf, "parent": answer["pages"][0], "pages": pages });
    assert!(refused(&mut other, "file.import", into("1-2")).contains("pages"));
    assert!(refused(&mut other, "file.import", into("4")).contains("1 to 3"));
    run(&mut other, "file.import", into("2"));
}

#[test]
fn a_file_goes_in_a_page_as_one_layer_and_one_step() {
    let (mut doc, made) = poster();
    let before = doc.inspect().unwrap();
    let held = doc.held_assets();
    let logo = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="200" height="100"><circle cx="50" cy="50" r="40" fill="#C8102E"/><rect x="100" y="30" width="90" height="40" fill="#111111"/><image x="110" y="35" width="30" height="30" xlink:href="data:image/png;base64,{}"/></svg>"##,
        picture(30, 30)
    );
    let logo = STANDARD.encode(logo);
    let answer = run(
        &mut doc,
        "file.import",
        json!({ "base64": logo, "parent": made.page, "name": "Logo", "frame": { "x": 600, "y": 40, "width": 400 }, "index": 0 }),
    );
    let one = answer["ids"][0].as_str().unwrap().to_owned();
    let group = get(&mut doc, &one);
    assert_eq!((group["kind"].as_str(), group["name"].as_str(), group["parent"].as_str()), (Some("group"), Some("Logo"), Some(made.page.as_str())));
    close(at(&group), [620.0, 60.0, 360.0, 160.0], 0.05);
    assert_eq!(doc.inspect().unwrap()["pages"][0]["layers"][0]["id"], one.as_str(), "behind the others");
    assert_eq!(doc.held_assets().as_array().unwrap().len(), held.as_array().unwrap().len() + 1);
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(doc.inspect().unwrap()["pages"], before["pages"], "one step");
    // No larger than what it goes in, and in a layout where that puts it.
    let small = id(&run(&mut doc, "frame.add", json!({ "parent": made.page, "frame": { "x": 0, "y": 0, "width": 100, "height": 100 } })));
    let fitted = run(&mut doc, "file.import", json!({ "base64": logo, "parent": small }))["ids"][0].as_str().unwrap().to_owned();
    close(frame(&mut doc, &fitted), [5.0, 5.0, 90.0, 40.0], 0.05);
    run(&mut doc, "file.import", json!({ "base64": logo, "parent": made.card, "frame": { "width": 100 } }));
    let error = refused(&mut doc, "file.import", json!({ "base64": logo, "parent": made.card, "frame": { "x": 1 } }));
    assert!(error.starts_with("invalid-params") && error.contains("layout"), "{error}");
    assert!(refused(&mut doc, "file.import", json!({ "base64": logo, "frame": { "x": 1 } })).contains("parent"));
}

#[test]
fn a_file_of_another_kind_is_refused_with_what_to_do() {
    let mut doc = new(100, 100);
    let before = doc.inspect().unwrap();
    let files: [(&[u8], &str); 7] = [
        (b"%!PS-Adobe-3.0 EPSF-3.0", "PDF or SVG"),
        (b"8BPS\0\x01", "PNG or PDF"),
        (b"PK\x03\x04", "PDF"),
        (b"\x1F\x8B\x08", "unpack"),
        (b"hello", "SVG, PDF"),
        (b"<html><body>no</body></html>", "SVG"),
        (b"%PDF-1.7 and nothing more", "PDF"),
    ];
    for (file, told) in files {
        let error = refused(&mut doc, "file.import", json!({ "base64": STANDARD.encode(file) }));
        assert!(error.starts_with("unsupported-format") && error.contains(told), "{error}");
    }
    for wrong in [json!({}), json!({ "base64": "%" }), json!({ "base64": "aGVsbG8=", "path": "Other.svg" })] {
        assert!(refused(&mut doc, "file.import", wrong).starts_with("invalid-params"));
    }
    assert_eq!((doc.inspect().unwrap(), doc.held_assets()), (before, json!([])), "nothing of a refused one is kept");
}
