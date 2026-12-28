//! Writes the conformance designs of `visual_check`, one for each code of `agent/checks.json`:
//!
//! `KITION_REPRODUCIBLE_IDS=1798000001 cargo run -p kition-visual-kit --example checks` writes
//! `conformance/check-*.kvisual`, the same bytes each time.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;

use kition_kit::KitDocument;
use kition_visual_kit::VisualDocument;
use kition_visual_text::fonts;
use serde_json::{Value, json};

/// A design that nothing is wrong with, and the ids of what is in it.
struct Design {
    doc: VisualDocument,
    page: String,
    title: String,
    date: String,
    block: String,
    place: String,
}

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn solid(rgb: &str) -> Value {
    json!({ "color": { "rgb": rgb } })
}

impl Design {
    fn new() -> Self {
        let mut design = Self {
            doc: VisualDocument::create("Check.kvisual", 1080, 1440).unwrap(),
            page: "page:page".to_owned(),
            title: String::new(),
            date: String::new(),
            block: String::new(),
            place: String::new(),
        };
        design.title = design.text("Autumn market", 90.0, 110.0, 700);
        design.date = design.text("Saturday 10 October, 10 to 18", 290.0, 44.0, 400);
        design.block = design.block(80.0, 420.0, 920.0, 700.0, "#C8102E");
        design.place = design.text("Old harbour, hall 3", 1180.0, 44.0, 400);
        design.text("Free entry, bring a bag", 1270.0, 44.0, 400);
        design
    }

    fn run(&mut self, command: &str, params: Value) -> Value {
        self.doc.execute(command, params.clone()).unwrap_or_else(|error| panic!("{command} {params}: {error}"))
    }

    fn add(&mut self, command: &str, params: Value) -> String {
        self.run(command, params)["id"].as_str().unwrap().to_owned()
    }

    fn text(&mut self, text: &str, y: f64, size: f64, weight: u32) -> String {
        let frame = json!({ "x": 80, "y": y, "width": 920 });
        self.add("text.add", json!({ "parent": self.page, "text": text, "frame": frame, "fontFamily": "Inter", "fontSize": size, "fontWeight": weight, "color": { "rgb": "#111111" } }))
    }

    fn block(&mut self, x: f64, y: f64, width: f64, height: f64, rgb: &str) -> String {
        let frame = json!({ "x": x, "y": y, "width": width, "height": height });
        self.add("shape.add", json!({ "parent": self.page, "frame": frame, "fill": solid(rgb) }))
    }

    /// The photo in place of the block, `width` × `height` pixels.
    fn photo(&mut self, width: u32, height: u32) -> String {
        use base64::Engine as _;
        let mut picture = VisualDocument::create("Photo.kvisual", width, height).unwrap();
        picture.execute("page.set", json!({ "id": "page:page", "fill": solid("#7AA2C4") })).unwrap();
        let data = base64::engine::general_purpose::STANDARD.encode(picture.export("png", &json!({})).unwrap());
        self.run("edit.delete", json!({ "ids": [self.block] }));
        self.add(
            "image.add",
            json!({ "parent": self.page, "data": data, "name": "Photo", "frame": { "x": 80, "y": 420, "width": 920, "height": 700 } }),
        )
    }

    /// The same design half as large, and the copy of `layer` on it.
    fn smaller(&mut self, layer: &str) -> String {
        let page = self.add("page.adapt", json!({ "id": self.page, "width": 540, "height": 720, "name": "Small" }));
        let design = self.doc.inspect().unwrap();
        let page = design["pages"].as_array().unwrap().iter().find(|own| own["id"] == page.as_str()).unwrap().clone();
        page["layers"].as_array().unwrap().iter().find(|own| own["source"] == layer).unwrap()["id"].as_str().unwrap().to_owned()
    }
}

fn designs() -> Vec<(&'static str, Vec<u8>)> {
    let made = |change: &dyn Fn(&mut Design)| {
        let mut design = Design::new();
        change(&mut design);
        design.doc.save(None).unwrap()
    };
    let set = |params: Value| {
        made(&|design| {
            let mut params = params.clone();
            params["id"] = json!(design.date);
            design.run("text.set", params);
        })
    };
    // The design names the photo, and its file does not carry it.
    let missing_image = {
        let bytes = made(&|design| {
            design.photo(1000, 800);
        });
        let mut file = kition_visual_kvisual::read(&bytes).unwrap();
        file.extra.clear();
        kition_visual_kvisual::write(&file).unwrap()
    };
    vec![
        ("text-overflow", set(json!({ "frame": { "height": 20 } }))),
        (
            "covered-text",
            made(&|design| {
                design.block(80.0, 290.0, 920.0, 60.0, "#EEEEEE");
            }),
        ),
        (
            "unscannable-code",
            made(&|design| {
                design.add(
                    "code.add",
                    json!({ "parent": design.page, "text": "https://example.com/market", "frame": { "x": 860, "y": 1180, "width": 70 } }),
                );
            }),
        ),
        ("missing-image", missing_image),
        ("placeholder-text", set(json!({ "text": "Your text here" }))),
        (
            "missing-from-size",
            made(&|design| {
                let place = design.place.clone();
                let copy = design.smaller(&place);
                design.run("edit.delete", json!({ "ids": [copy] }));
            }),
        ),
        ("low-contrast", set(json!({ "color": { "rgb": "#CCCCCC" } }))),
        ("text-too-small", set(json!({ "fontSize": 20 }))),
        (
            "low-resolution",
            made(&|design| {
                design.photo(92, 70);
            }),
        ),
        ("outside-page", set(json!({ "frame": { "x": -60 } }))),
        (
            "overlap-text",
            made(&|design| {
                design.text("Sunday too", 310.0, 44.0, 400);
            }),
        ),
        ("missing-font", set(json!({ "fontFamily": "A font nobody has" }))),
        (
            "weak-heading",
            made(&|design| {
                design.run("text.set", json!({ "id": design.title, "fontSize": 50 }));
            }),
        ),
        ("near-alignment", set(json!({ "frame": { "x": 84 } }))),
        (
            "near-edge",
            made(&|design| {
                design.text("Come by bicycle", 1384.0, 44.0, 400);
            }),
        ),
        (
            "empty-area",
            made(&|design| {
                design.run("edit.delete", json!({ "ids": [design.block] }));
            }),
        ),
        (
            "too-many-fonts",
            made(&|design| {
                for (layer, family) in
                    [(design.title.clone(), "Lora"), (design.date.clone(), "JetBrains Mono"), (design.place.clone(), "Bricolage Grotesque")]
                {
                    design.run("text.set", json!({ "id": layer, "fontFamily": family }));
                }
            }),
        ),
        (
            "too-many-colors",
            made(&|design| {
                let colors = ["#F94144", "#F3722C", "#F8961E", "#F9C74F", "#90BE6D", "#43AA8B", "#577590", "#277DA1", "#7209B7"];
                for (at, rgb) in colors.into_iter().enumerate() {
                    design.block(120.0 + 90.0 * at as f64, 980.0, 60.0, 60.0, rgb);
                }
            }),
        ),
        (
            "off-brand-color",
            made(&|design| {
                design.add("swatch.add", json!({ "name": "Red", "color": { "rgb": "#C8102E" } }));
                design.run("text.set", json!({ "id": design.date, "color": { "rgb": "#005BBB" } }));
            }),
        ),
        (
            "uneven-spacing",
            made(&|design| {
                for y in [500.0, 600.0, 706.0] {
                    design.block(400.0, y, 200.0, 60.0, "#FFFFFF");
                }
            }),
        ),
        (
            "detached-from-source",
            made(&|design| {
                let date = design.date.clone();
                let copy = design.smaller(&date);
                design.run("text.set", json!({ "id": copy, "text": "Saturday, 10 to 18" }));
            }),
        ),
    ]
}

fn main() {
    let files = kition_resources::RepositoryFiles::of(&repo()).unwrap();
    for font in fonts::PACKAGE {
        fonts::book().unpack(font.file, files.read(&format!("fonts/{}", font.file)).unwrap());
    }
    for (code, bytes) in designs() {
        std::fs::write(repo().join(format!("conformance/check-{code}.kvisual")), bytes).unwrap();
    }
}
