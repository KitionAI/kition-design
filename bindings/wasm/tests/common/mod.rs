//! A design to run commands on, and what the tests have in common.
#![allow(dead_code, clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;
use std::sync::Once;

use base64::Engine as _;
use kition_kit::KitDocument;
use kition_visual_kit::VisualDocument;
use kition_visual_text::fonts;
use serde_json::{Value, json};

/// Reads the kit's fonts, as a host gives them.
pub fn with_fonts() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let files = kition_resources::RepositoryFiles::of(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        for font in fonts::PACKAGE {
            fonts::book().unpack(font.file, files.read(&format!("fonts/{}", font.file)).unwrap());
        }
    });
}

pub fn new(width: u32, height: u32) -> VisualDocument {
    with_fonts();
    VisualDocument::create("Design.kvisual", width, height).unwrap()
}

#[track_caller]
pub fn run(doc: &mut VisualDocument, command: &str, params: Value) -> Value {
    doc.execute(command, params.clone()).unwrap_or_else(|error| panic!("{command} {params}: {error}"))
}

#[track_caller]
pub fn refused(doc: &mut VisualDocument, command: &str, params: Value) -> String {
    match doc.execute(command, params.clone()) {
        Ok(answer) => panic!("{command} {params} was not refused: {answer}"),
        Err(error) => error,
    }
}

pub fn id(answer: &Value) -> String {
    answer["id"].as_str().unwrap().to_owned()
}

/// The first page's id.
pub fn page(doc: &VisualDocument) -> String {
    doc.inspect().unwrap()["pages"][0]["id"].as_str().unwrap().to_owned()
}

pub fn get(doc: &mut VisualDocument, layer: &str) -> Value {
    run(doc, "layer.get", json!({ "id": layer }))
}

/// `[x, y, width, height]` of a layer in what it lies in.
pub fn frame(doc: &mut VisualDocument, layer: &str) -> [f64; 4] {
    let frame = &get(doc, layer)["frame"];
    ["x", "y", "width", "height"].map(|side| frame[side].as_f64().unwrap())
}

pub fn red() -> Value {
    json!({ "color": { "rgb": "#C8102E" } })
}

/// A picture of one color, `width` × `height` pixels, made by the kit itself.
pub fn picture(width: u32, height: u32) -> String {
    let mut doc = new(width, height);
    let page = page(&doc);
    run(&mut doc, "page.set", json!({ "id": page, "fill": { "color": { "rgb": "#3366CC" } } }));
    run(&mut doc, "file.export", json!({ "format": "png" }))["base64"].as_str().unwrap().to_owned()
}

pub fn bytes(base64: &Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(base64.as_str().unwrap()).unwrap()
}

/// A poster: a brand color and a heading style, a title, a card that lays out its two texts, and a picture.
pub struct Made {
    pub page: String,
    pub red: String,
    pub heading: String,
    pub title: String,
    pub card: String,
    pub first: String,
    pub second: String,
    pub photo: String,
}

pub fn poster() -> (VisualDocument, Made) {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let red = id(&run(&mut doc, "swatch.add", json!({ "name": "Red", "color": { "rgb": "#C8102E" } })));
    let heading =
        id(&run(&mut doc, "style.add", json!({ "name": "Heading", "fontFamily": "Inter", "fontWeight": 700, "fontSize": 96, "colorSwatch": red })));
    let photo = id(&run(
        &mut doc,
        "image.add",
        json!({ "parent": page, "data": picture(400, 300), "frame": { "x": 80, "y": 760, "width": 920, "height": 600 } }),
    ));
    let title = id(&run(
        &mut doc,
        "text.add",
        json!({ "parent": page, "text": "Autumn market", "textStyle": heading, "frame": { "x": 80, "y": 80, "width": 920 } }),
    ));
    let card = id(&run(
        &mut doc,
        "frame.add",
        json!({
            "parent": page, "name": "Card", "frame": { "x": 80, "y": 420, "width": 600 }, "fill": { "color": { "rgb": "#F4EFE6" } },
            "layout": { "direction": "vertical", "gap": 16, "padding": { "left": 32, "top": 32, "right": 32, "bottom": 32 } },
        }),
    ));
    let words =
        |text: &str| json!({ "parent": card, "text": text, "fontFamily": "Inter", "fontSize": 40, "sizing": { "width": "fill", "height": "hug" } });
    let first = id(&run(&mut doc, "text.add", words("Saturday, 10 to 18")));
    let second = id(&run(&mut doc, "text.add", words("Old harbour")));
    (doc, Made { page, red, heading, title, card, first, second, photo })
}
