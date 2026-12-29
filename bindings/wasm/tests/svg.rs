//! An SVG that is opened itself: read as layers, and saved as the SVG it was with what changed.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::time::Duration;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::session::model::KdmStatePort;
use kition_kit::{KitDocument, testing};
use resvg::tiny_skia::Pixmap;
use serde_json::{Value, json};

/// A drawing as other programs write one: with a style sheet, notes of its own, a filter, and spaces as they please.
const DRAWING: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<!-- Drawn by hand; keep this note -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:app="urn:example:app" width="400" height="300" viewBox="0 0 400 300">
  <metadata><app:note who='me'>42</app:note></metadata>
  <style>
    .sea { fill: #005BBB }
  </style>
  <defs>
    <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#88CCFF"/><stop offset="1" stop-color="#FFFFFF"/></linearGradient>
    <filter id="soft"><feGaussianBlur stdDeviation="3"/></filter>
  </defs>
  <rect width="400" height="300" fill="#F6EFE2"/>
  <rect id="Sky"   x="20" y="20" width="200" height="100"   fill="url(#sky)" app:kept="yes"/>
  <rect id="Sea" class="sea" x="20" y="140" width="200" height="60"/>
  <g id="Boat" transform="translate(240 40)" stroke="#111111">
    <rect id="Hull" x="0" y="60" width="100" height="30" fill="#C8102E"/>
    <path id="Sail" d="M50 0L90 50L50 50Z" fill="#FFFFFF"/>
  </g>
  <circle id="Sun" cx="330" cy="200" r="30" fill="#E8742A" filter="url(#soft)"/>
  <text id="Name" x="20" y="260" font-family="Inter" font-size="32" fill="#111111">Harbour</text>
</svg>
"##;

fn open(text: &str) -> DesignDocument {
    with_fonts();
    DesignDocument::open("Harbour.svg", text.as_bytes()).unwrap_or_else(|error| panic!("{error}: {text}"))
}

fn saved(doc: &DesignDocument) -> String {
    String::from_utf8(doc.save(None).unwrap()).unwrap()
}

/// The id of the layer of this name, wherever it lies.
#[track_caller]
fn named(doc: &DesignDocument, name: &str) -> String {
    fn find(of: &Value, name: &str) -> Option<String> {
        of["layers"].as_array().into_iter().flatten().find_map(|layer| {
            let is_it = layer["name"] == name;
            if is_it { layer["id"].as_str().map(str::to_owned) } else { find(layer, name) }
        })
    }
    let design = doc.inspect().unwrap();
    find(&design["pages"][0], name).unwrap_or_else(|| panic!("there is no {name}: {design}"))
}

fn names(doc: &DesignDocument) -> Vec<String> {
    doc.inspect().unwrap()["pages"][0]["layers"].as_array().unwrap().iter().map(|layer| layer["name"].as_str().unwrap().to_owned()).collect()
}

fn seen(doc: &mut DesignDocument) -> Pixmap {
    let page = page(doc);
    Pixmap::decode_png(&bytes(&run(doc, "file.render", json!({ "target": { "objectId": page } }))["png"])).unwrap()
}

/// The file that was saved looks as the design does. Answers it, opened.
#[track_caller]
fn same_again(doc: &mut DesignDocument) -> DesignDocument {
    let text = saved(doc);
    let mut again = open(&text);
    let (one, other) = (seen(doc), seen(&mut again));
    assert_eq!((one.width(), one.height()), (other.width(), other.height()), "{text}");
    let sum: u64 = one.data().iter().zip(other.data()).map(|(one, other)| u64::from(one.abs_diff(*other))).sum();
    let apart = sum as f64 / one.data().len() as f64;
    assert!(apart < 0.4, "{apart} apart: {text}");
    assert_eq!(saved(&again), text, "a file that was saved and opened is that file");
    again
}

/// The lines of the drawing that another text has not.
fn lines_gone(text: &str) -> Vec<&'static str> {
    DRAWING.lines().filter(|line| !text.lines().any(|other| other == *line)).map(str::trim).collect()
}

#[test]
fn an_svg_nobody_changed_is_saved_as_it_was() {
    let files = [
        DRAWING.to_owned(),
        format!("\u{FEFF}{DRAWING}"),
        DRAWING.replace('\n', "\r\n"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#.to_owned(),
        r##"<!DOCTYPE svg [<!ENTITY red "#C8102E">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="4" height="4" fill="&red;"/></svg>"##.to_owned(),
    ];
    for file in files {
        let mut doc = open(&file);
        assert_eq!(saved(&doc), file);
        assert!(!doc.dirty());
        let page = page(&doc);
        run(&mut doc, "page.set", json!({ "id": page, "fill": { "color": { "rgb": "#22AA44" } } }));
        assert!(doc.dirty() && saved(&doc) != file);
        run(&mut doc, "edit.undo", json!({}));
        assert_eq!(saved(&doc), file, "an undone change is none");
    }
}

#[test]
fn a_change_of_one_element_leaves_the_others_as_they_are_written() {
    let mut doc = open(DRAWING);
    let sky = named(&doc, "Sky");
    run(&mut doc, "layer.set", json!({ "ids": [sky], "frame": { "x": 60, "y": 30 } }));
    let text = saved(&doc);
    assert!(matches!(lines_gone(&text).as_slice(), [line] if line.contains("id=\"Sky\"")), "{text}");
    assert!(text.contains("app:kept=\"yes\"") && text.contains("url(#sky)"), "{text}");
    let mut again = same_again(&mut doc);
    let sky = named(&again, "Sky");
    assert_eq!(frame(&mut again, &sky).map(f64::round), [60.0, 30.0, 200.0, 100.0]);

    // The color a style sheet gives.
    let sea = named(&doc, "Sea");
    run(&mut doc, "layer.set", json!({ "ids": [sea], "fill": red() }));
    let text = saved(&doc);
    assert!(text.contains(".sea { fill: #005BBB }") && text.contains("class=\"sea\""), "{text}");
    let mut again = same_again(&mut doc);
    let sea = named(&again, "Sea");
    assert_eq!(get(&mut again, &sea)["fill"]["color"]["rgb"], "#C8102E");
}

#[test]
fn layers_are_added_taken_out_and_put_elsewhere_in_an_svg() {
    let mut doc = open(DRAWING);
    let page = page(&doc);
    let (sky, sea, boat) = (named(&doc, "Sky"), named(&doc, "Sea"), named(&doc, "Boat"));
    let words = json!({ "parent": page, "text": "Sunday & <Monday>", "fontFamily": "Inter", "fontSize": 24, "frame": { "x": 200, "y": 240 } });
    run(&mut doc, "text.add", words);
    assert!(saved(&doc).contains("Sunday &amp; &lt;Monday&gt;</"), "words are written as words: {}", saved(&doc));
    assert_eq!(lines_gone(&saved(&doc)), Vec::<&str>::new());
    same_again(&mut doc);

    run(&mut doc, "edit.delete", json!({ "ids": [sky] }));
    assert!(matches!(lines_gone(&saved(&doc)).as_slice(), [line] if line.contains("id=\"Sky\"")), "{}", saved(&doc));
    same_again(&mut doc);

    run(&mut doc, "layer.move", json!({ "ids": [sea] }));
    let again = same_again(&mut doc);
    assert_eq!(names(&again).last().unwrap(), "Sea");

    run(&mut doc, "arrange.ungroup", json!({ "ids": [boat] }));
    let again = same_again(&mut doc);
    assert!(names(&again).contains(&"Hull".to_owned()), "{:?}", names(&again));

    let (sun, hull) = (named(&doc, "Sun"), named(&doc, "Hull"));
    run(&mut doc, "arrange.group", json!({ "ids": [sun, hull], "name": "Pair" }));
    let again = same_again(&mut doc);
    assert!(names(&again).contains(&"Pair".to_owned()), "{:?}", names(&again));
    let text = saved(&doc);
    assert!(text.contains("filter=\"url(#soft)\"") && text.contains("<app:note who='me'>42</app:note>"), "{text}");
}

#[test]
fn a_page_of_an_svg_gets_another_size_and_color() {
    let mut doc = open(DRAWING);
    let page = page(&doc);
    run(&mut doc, "page.set", json!({ "id": page, "width": 500, "height": 300, "fill": { "color": { "rgb": "#FFE08A" } } }));
    let again = same_again(&mut doc);
    let design = again.inspect().unwrap();
    assert_eq!((&design["pages"][0]["size"]["width"], &design["pages"][0]["fill"]["color"]["rgb"]), (&json!(500.0), &json!("#FFE08A")));
}

/// Nothing but SVG is written, whatever a design can have.
#[test]
fn a_new_svg_holds_what_a_design_has() {
    with_fonts();
    let mut doc = DesignDocument::create("Card.svg", 600, 400).unwrap();
    assert_eq!(doc.inspect().unwrap()["name"], "Card");
    let page = page(&doc);
    run(&mut doc, "image.add", json!({ "parent": page, "data": picture(40, 30), "frame": { "x": 20, "y": 20, "width": 200, "height": 150 } }));
    let shadow = json!({ "shadow": { "color": { "rgb": "#000000", "alpha": 0.4 }, "blur": 12, "distance": 6, "angle": 90 } });
    run(
        &mut doc,
        "shape.add",
        json!({ "parent": page, "name": "Card", "frame": { "x": 260, "y": 20, "width": 200, "height": 150 }, "fill": red(), "effects": shadow }),
    );
    run(&mut doc, "code.add", json!({ "parent": page, "text": "https://example.com", "frame": { "x": 20, "y": 200, "width": 160 } }));
    run(
        &mut doc,
        "text.add",
        json!({ "parent": page, "text": "Open 10 to 18", "fontFamily": "Inter", "fontSize": 40, "frame": { "x": 260, "y": 220 } }),
    );
    let text = saved(&doc);
    assert!(text.starts_with("<svg ") && !text.to_lowercase().contains("kition"), "{text}");
    same_again(&mut doc);
}

/// A QR code stays one: what it says can be changed after the file was closed. One another program drew over is shapes.
#[test]
fn a_qr_code_in_an_svg_is_still_one_when_it_is_opened() {
    let mut doc = open(DRAWING);
    let page = page(&doc);
    let says = "https://example.com/?a=1&b=\"two\"";
    let code = json!({ "parent": page, "name": "Menu", "text": says, "fill": red(), "frame": { "x": 250, "y": 20, "width": 120 }, "rotation": 15 });
    run(&mut doc, "code.add", code);
    let mut again = same_again(&mut doc);
    let menu = named(&again, "Menu");
    let layer = get(&mut again, &menu);
    assert_eq!((&layer["kind"], &layer["text"], &layer["rotation"]), (&json!("code"), &json!(says), &json!(15)), "{layer}");
    assert_eq!(layer["fill"]["color"]["rgb"], "#C8102E");

    run(&mut again, "layer.set", json!({ "ids": [menu], "frame": { "x": 200, "y": 30, "width": 150, "height": 150 } }));
    let mut larger = same_again(&mut again);
    let menu = named(&larger, "Menu");
    assert_eq!(get(&mut larger, &menu)["kind"], "code");
    assert_eq!(frame(&mut larger, &menu).map(f64::round), [200.0, 30.0, 150.0, 150.0]);
    run(&mut larger, "code.set", json!({ "id": menu, "text": "https://example.com/new" }));
    let text = saved(&larger);
    assert!(text.contains("data-code=\"https://example.com/new\"") && !text.contains("two"), "{text}");
    same_again(&mut larger);

    let other = open(&text.replace("data-code=\"https://example.com/new\"", "data-code=\"https://example.com/old\""));
    let menu = named(&other, "Menu");
    let mut other = other;
    assert_eq!(get(&mut other, &menu)["kind"], "group");
}

/// A picture in the file is one layer of several: what lies beside it stays what it is, and so does the file.
#[test]
fn an_svg_with_a_picture_is_taken_apart_as_any_other() {
    let image =
        |more: &str| format!(r#"<image id="Photo" x="20" y="20" width="120" height="90" {more} href="data:image/png;base64,{}"/>"#, picture(40, 30));
    for more in ["", r#"transform="translate(10 0)""#, r#"preserveAspectRatio="xMidYMid slice""#] {
        let file = DRAWING.replace("  <circle ", &format!("  {}\n  <circle ", image(more)));
        let mut doc = open(&file);
        assert_eq!(saved(&doc), file);
        assert_eq!(names(&doc), ["Sky", "Sea", "Boat", "Photo", "Sun", "Harbour"], "{more}");
        let photo = named(&doc, "Photo");
        assert_eq!(get(&mut doc, &photo)["kind"], "image");
        let sea = named(&doc, "Sea");
        run(&mut doc, "layer.set", json!({ "ids": [sea], "fill": red() }));
        assert!(saved(&doc).contains(&image(more)), "{more}");
        same_again(&mut doc);
    }
}

/// What an SVG does not say of a layer is in the state the host keeps; what it says is as the file has it.
#[test]
fn a_design_kept_of_an_svg_knows_more_than_the_file() {
    let mut doc = open(DRAWING);
    let page = page(&doc);
    let brand = id(&run(&mut doc, "swatch.add", json!({ "name": "Brand", "color": { "rgb": "#C8102E" } })));
    let shadow = json!({ "shadow": { "color": { "rgb": "#000000", "alpha": 0.4 }, "blur": 12, "distance": 6, "angle": 90 } });
    let badge = json!({ "parent": page, "name": "Badge", "frame": { "x": 100, "y": 100, "width": 80, "height": 40 }, "fillSwatch": brand, "effects": shadow });
    let badge = id(&run(&mut doc, "shape.add", badge));
    let sea = named(&doc, "Sea");
    run(&mut doc, "layer.set", json!({ "ids": [sea], "locked": true }));
    let (text, state) = (saved(&doc), doc.model_export(&[]).unwrap());
    doc.mark_saved();

    let mut again = DesignDocument::open_with_kdm_state("Harbour.svg", text.as_bytes(), &state, &[]).unwrap();
    assert_eq!(again.doc_id(), doc.doc_id());
    let kept = get(&mut again, &badge);
    assert_eq!(kept["fillSwatch"], json!(brand), "{kept}");
    assert_eq!(kept["effects"]["shadow"]["blur"], 12, "{kept}");
    assert_eq!(get(&mut again, &sea)["locked"], true);
    assert_eq!(saved(&again), text);

    // The file was changed by another program since.
    let other = text.replace("width=\"200\" height=\"60\"", "width=\"120\" height=\"60\"").replace("Harbour</text>", "Haven</text>");
    assert_ne!(other, text);
    let mut again = DesignDocument::open_with_kdm_state("Harbour.svg", other.as_bytes(), &state, &[]).unwrap();
    assert_eq!(saved(&again), other);
    assert_eq!(frame(&mut again, &sea)[2].round(), 120.0);
    assert_eq!(get(&mut again, &sea)["locked"], true);
    assert_eq!(get(&mut again, &badge)["fillSwatch"], json!(brand));

    // And the same while it is open.
    assert!(doc.reconcile_reread(&open(&other)).unwrap());
    assert!(!doc.dirty());
    assert_eq!(saved(&doc), other);
    assert_eq!(frame(&mut doc, &sea)[2].round(), 120.0);
    assert_eq!(get(&mut doc, &badge)["effects"]["shadow"]["blur"], 12);
}

#[test]
fn an_svg_has_one_page() {
    let mut doc = open(DRAWING);
    let page = page(&doc);
    assert!(doc.disabled_commands().contains(&"page.insert".to_owned()));
    for (command, params) in [
        ("page.insert", json!({ "width": 100, "height": 100 })),
        ("page.adapt", json!({ "id": page, "width": 100, "height": 100 })),
        ("edit.duplicate", json!({ "ids": [page] })),
    ] {
        assert!(refused(&mut doc, command, params).contains(".kdesign"), "{command}");
    }
    assert_eq!(saved(&doc), DRAWING);
}

#[test]
fn an_svg_is_saved_as_a_design_when_asked() {
    let doc = open(DRAWING);
    let design = DesignDocument::open("Harbour.kdesign", &doc.save(Some("Harbour.kdesign")).unwrap()).unwrap();
    assert_eq!(names(&design), names(&doc));
    assert!(design.save(Some("Harbour.svg")).unwrap_err().contains("file.export"));
}

#[test]
fn an_svg_keeps_the_kit_sdk_contract() {
    let shapes =
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect x="10" y="10" width="50" height="40" fill="#005BBB"/></svg>"##;
    let edit = |doc: &mut DesignDocument| {
        let page = doc.inspect()?["pages"][0]["id"].clone();
        doc.execute("page.set", json!({ "id": page, "fill": { "color": { "rgb": "#22AA44" } } })).map(|_| ())
    };
    testing::check_contract::<DesignDocument>(shapes.as_bytes(), "Shapes.svg", edit).unwrap();
}

/// Every damaged variant of a drawing opens to an error, or to a design that is read and drawn.
#[test]
fn a_damaged_svg_is_refused_without_a_panic_or_a_hang() {
    with_fonts();
    if let Err(problems) = testing::check_malformed::<DesignDocument>("Harbour.svg", &[DRAWING.as_bytes()], Duration::from_secs(60)) {
        panic!("{problems:#?}");
    }
}

/// A file that could not be opened again is not written: the one that is there stays, and the design is saved as its own kind.
#[test]
fn an_svg_that_is_too_large_to_be_opened_again_is_not_saved() {
    let mut doc = open(DRAWING);
    let page = page(&doc);
    // A small picture in a large file, as cameras write them.
    let mut file = bytes(&json!(picture(40, 30)));
    file.resize(6 << 20, 0);
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &file);
    let photo = id(&run(&mut doc, "image.add", json!({ "parent": page, "data": data, "frame": { "x": 20, "y": 20, "width": 40, "height": 30 } })));
    run(&mut doc, "edit.duplicate", json!({ "ids": [photo], "offset": { "x": 10, "y": 10 } }));
    DesignDocument::open("Harbour.svg", &doc.save(None).unwrap()).unwrap();
    for _ in 0..7 {
        run(&mut doc, "edit.duplicate", json!({ "ids": [photo], "offset": { "x": 10, "y": 10 } }));
    }
    let error = doc.save(None).unwrap_err();
    assert!(error.contains("64 MB is the most") && error.contains(".kdesign"), "{error}");
    let design = doc.save(Some("Harbour.kdesign")).unwrap();
    assert!(design.len() < 8 << 20);
    DesignDocument::open("Harbour.kdesign", &design).unwrap();
}
