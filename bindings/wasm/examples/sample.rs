//! Writes the designs this repository ships: the editor's sample, which is the conformance file too.
//!
//! `KITION_REPRODUCIBLE_IDS=1798000000 cargo run -p kition-visual-kit --example sample` writes
//! `web/public/sample/Sample.kvisual` and `conformance/basic.kvisual`, the same bytes each time. With
//! `-- picture` it draws the conformance file instead, as `conformance/expected/basic.png`: an
//! expected result, which only a maintainer changes. With `-- look` it draws every page of every design
//! in `conformance/` to `target/look/`, with what the check says of each in `check.txt`, for a person.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;

use kition_kit::KitDocument;
use kition_visual_kit::VisualDocument;
use kition_visual_text::fonts;
use serde_json::{Value, json};

fn run(doc: &mut VisualDocument, command: &str, params: Value) -> Value {
    doc.execute(command, params.clone()).unwrap_or_else(|error| panic!("{command} {params}: {error}"))
}

fn id(answer: &Value) -> Value {
    answer["id"].clone()
}

/// A poster for a market, and the same in a square and for a story.
fn market() -> VisualDocument {
    let mut doc = VisualDocument::create("秋日市集.kvisual", 1080, 1440).unwrap();
    let page = json!("page:page");
    let mut swatch = |name: &str, rgb: &str| id(&run(&mut doc, "swatch.add", json!({ "name": name, "color": { "rgb": rgb } })));
    let (paper, ink, leaf, sun) = (swatch("Paper", "#F6EFE2"), swatch("Ink", "#23302A"), swatch("Leaf", "#1F5C45"), swatch("Sun", "#E8742A"));
    let mut style = |name: &str, more: Value| {
        let mut params = json!({ "name": name, "colorSwatch": ink });
        params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        id(&run(&mut doc, "style.add", params))
    };
    let heading = style("Heading", json!({ "fontFamily": "Smiley Sans", "fontSize": 236, "lineSpacing": 1.05, "colorSwatch": leaf }));
    let lead = style("Lead", json!({ "fontFamily": "Screen Sans SC", "fontWeight": 700, "fontSize": 52, "lineSpacing": 1.4 }));
    let small = style("Small", json!({ "fontFamily": "Screen Sans SC", "fontSize": 40, "lineSpacing": 1.5 }));
    run(&mut doc, "page.set", json!({ "id": page, "fillSwatch": paper }));
    run(&mut doc, "page.rename", json!({ "id": page, "name": "海报" }));
    run(
        &mut doc,
        "shape.add",
        json!({ "parent": page, "name": "太阳", "geometry": { "preset": "ellipse" }, "fillSwatch": sun, "frame": { "x": 600, "y": -160, "width": 640, "height": 640 } }),
    );
    run(&mut doc, "text.add", json!({ "parent": page, "text": "秋日\n市集", "textStyle": heading, "frame": { "x": 80, "y": 330 } }));
    run(&mut doc, "text.add", json!({ "parent": page, "text": "把一整个秋天，搬到江边", "textStyle": lead, "frame": { "x": 88, "y": 870 } }));
    let foot = id(&run(
        &mut doc,
        "frame.add",
        json!({
            "parent": page, "name": "信息", "frame": { "x": 80, "y": 1060, "width": 920 }, "fillSwatch": leaf,
            "corners": { "topLeft": 28, "topRight": 28, "bottomRight": 28, "bottomLeft": 28 },
            "layout": { "direction": "horizontal", "gap": 40, "align": "center", "distribute": "spaceBetween", "padding": { "left": 48, "top": 44, "right": 48, "bottom": 44 } },
        }),
    ));
    let facts = id(&run(
        &mut doc,
        "frame.add",
        json!({ "parent": foot, "name": "时间地点", "sizing": { "horizontal": "fill", "vertical": "hug" }, "layout": { "direction": "vertical", "gap": 12 } }),
    ));
    let white = json!({ "rgb": "#FFFFFF" });
    let fill = json!({ "horizontal": "fill", "vertical": "hug" });
    run(
        &mut doc,
        "text.add",
        json!({ "parent": facts, "text": "10 月 10 日 周六 10:00–18:00", "textStyle": small, "fontWeight": 700, "color": white, "sizing": fill }),
    );
    run(&mut doc, "text.add", json!({ "parent": facts, "text": "老码头 3 号仓，免费入场", "textStyle": small, "color": white, "sizing": fill }));
    run(
        &mut doc,
        "code.add",
        json!({ "parent": foot, "text": "https://example.com/market", "frame": { "width": 176 }, "corners": { "topLeft": 12, "topRight": 12, "bottomRight": 12, "bottomLeft": 12 } }),
    );
    run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080, "name": "方图" }));
    run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1920, "name": "竖屏" }));
    doc
}

/// Draws the designs of `conformance/` for a person to look at.
fn look(root: &Path) {
    let to = root.join("target/look");
    std::fs::create_dir_all(&to).unwrap();
    let mut said = String::new();
    let mut paths: Vec<_> = std::fs::read_dir(root.join("conformance")).unwrap().map(|entry| entry.unwrap().path()).collect();
    paths.sort();
    for path in paths.iter().filter(|path| path.extension().is_some_and(|extension| extension == "kvisual")) {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let mut doc = VisualDocument::open(&format!("{name}.kvisual"), &std::fs::read(path).unwrap()).unwrap();
        for found in doc.check() {
            said.push_str(&format!("{name}: {} {}\n", found.code, found.message));
        }
        let pages: Vec<String> = doc.model().pages.iter().map(|page| format!("page:{}", page.id.as_str())).collect();
        for (at, page) in pages.iter().enumerate() {
            use base64::Engine as _;
            let drawn = run(&mut doc, "file.render", json!({ "target": { "objectId": page }, "maxSize": 700 }));
            let png = base64::engine::general_purpose::STANDARD.decode(drawn["png"].as_str().unwrap()).unwrap();
            std::fs::write(to.join(format!("{name}-{}.png", at + 1)), png).unwrap();
        }
    }
    std::fs::write(to.join("check.txt"), said).unwrap();
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = kition_resources::RepositoryFiles::of(&root).unwrap();
    for font in fonts::PACKAGE {
        fonts::book().unpack(font.file, files.read(&format!("fonts/{}", font.file)).unwrap());
    }
    if std::env::args().any(|argument| argument == "picture") {
        let bytes = std::fs::read(root.join("conformance/basic.kvisual")).unwrap();
        let png = VisualDocument::open("basic.kvisual", &bytes).unwrap().export("png", &json!({ "scale": 0.5 })).unwrap();
        std::fs::write(root.join("conformance/expected/basic.png"), png).unwrap();
        return;
    }
    if std::env::args().any(|argument| argument == "look") {
        return look(&root);
    }
    let bytes = market().save(None).unwrap();
    std::fs::create_dir_all(root.join("web/public/sample")).unwrap();
    for path in ["web/public/sample/Sample.kvisual", "conformance/basic.kvisual"] {
        std::fs::write(root.join(path), &bytes).unwrap();
    }
}
