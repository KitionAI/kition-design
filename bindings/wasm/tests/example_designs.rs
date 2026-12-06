//! The example designs (`examples/`) are the designs `examples/designs.rs` makes with the kit's own
//! code: each committed file holds the content the generator writes (object for object; the
//! document id and the object ids are new in every build that does not count them), `examples/`
//! holds no other design, and each file opens.
//!
//! The development host's sample (`web/public/sample/Sample.kdesign`) is the design the editor's
//! browser tests (`web/tests/`) work on: it opens, saves back to its own bytes, and holds the layers
//! those tests name by id and by name.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

#[path = "../examples/designs.rs"]
#[allow(dead_code)]
mod designs;

use std::io::Read;
use std::path::{Path, PathBuf};

use kition_design_doc::{EffectKind, LayoutMode, LineHeight, Node, NodeId, NodeKind, VariableType};
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Map, Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn content(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    zip.by_name("content.json").unwrap().read_to_end(&mut out).unwrap();
    serde_json::from_slice(&out).unwrap()
}

/// `value` with every object id replaced by the object it names, recursively.
fn resolve(value: &Value, objects: &Map<String, Value>, depth: usize) -> Value {
    assert!(depth < 64, "the content's references nest too deep");
    match value {
        Value::String(text) if objects.contains_key(text) => resolve(&objects[text], objects, depth + 1),
        Value::Array(items) => Value::Array(items.iter().map(|item| resolve(item, objects, depth)).collect()),
        Value::Object(members) => Value::Object(members.iter().map(|(key, item)| (key.clone(), resolve(item, objects, depth))).collect()),
        other => other.clone(),
    }
}

/// A content without its ids: the root object with every reference resolved, and the header
/// without the document id.
fn without_ids(content: &Value) -> Value {
    let objects = content["objects"].as_object().unwrap();
    let roots: Vec<Value> = objects.values().filter(|object| object["$type"] == "Design").map(|root| resolve(root, objects, 0)).collect();
    let mut header = content.as_object().unwrap().clone();
    header.remove("objects");
    header.remove("docId");
    json!({ "header": header, "roots": roots, "objects": objects.len() })
}

#[test]
fn the_examples_are_the_designs_the_generator_makes() {
    let made = designs::files().unwrap();
    assert_eq!(made.len(), 8, "the eight starter templates");
    for (path, bytes) in &made {
        let committed = std::fs::read(repo().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(without_ids(&content(&committed)), without_ids(&content(bytes)), "{path} is the design examples/designs.rs makes");
        let doc = DesignDocument::open("Example.kdesign", &committed).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert!(doc.inspect().unwrap()["layers"].as_u64().unwrap() > 0, "{path} has layers");
    }
    let mut examples: Vec<String> = std::fs::read_dir(repo().join("examples"))
        .unwrap()
        .map(|entry| format!("examples/{}", entry.unwrap().file_name().to_string_lossy()))
        .filter(|path| path.ends_with(".kdesign"))
        .collect();
    examples.sort();
    let mut expected: Vec<String> = made.iter().map(|(path, _)| path.clone()).collect();
    expected.sort();
    assert_eq!(examples, expected, "examples/ holds the generator's designs and no other");
}

/// The layer `id` of `doc`, checked to be a layer of `kind` named `name`.
fn layer<'a>(doc: &'a kition_design_doc::Document, id: u64, kind: &str, name: &str) -> &'a Node {
    let node = doc.node(NodeId(id)).unwrap_or_else(|| panic!("the sample has a layer {id}"));
    assert_eq!((node.kind.type_name(), node.name.as_str()), (kind, name), "layer {id}");
    node
}

#[test]
fn the_sample_opens_saves_to_its_own_bytes_and_holds_the_layers_the_browser_tests_name() {
    let path = "web/public/sample/Sample.kdesign";
    let bytes = std::fs::read(repo().join(path)).unwrap();
    assert_eq!(designs::resaved(&bytes).unwrap(), bytes, "{path} saves to its own bytes");
    let (doc, issues) = kition_design_format::load_bytes(&bytes).unwrap();
    assert!(issues.is_empty(), "{path} opens without repairs: {issues:?}");

    // web/tests/design.mjs, flow.mjs, left.mjs, prototype.mjs, scrub-repeat.mjs, paint.mjs, canvas.mjs.
    let home = layer(&doc, 68, "FRAME", "Home — Light");
    assert_eq!(home.bound.get("fill").map(String::as_str), Some("VariableID:1"), "Home — Light's fill is bound to a variable");
    let dark = layer(&doc, 239, "FRAME", "Home — Dark");
    assert_eq!(
        dark.var_modes.get("VariableCollectionId:1").map(String::as_str),
        Some("VariableCollectionId:1/mode2"),
        "Home — Dark shows the dark mode"
    );
    layer(&doc, 178, "FRAME", "Trail — Light");
    let content = layer(&doc, 79, "FRAME", "Content");
    let auto = content.layout.as_ref().expect("Content has auto layout");
    assert_eq!((auto.mode, auto.gap), (LayoutMode::Vertical, 20.0), "Content's auto layout");
    let save = layer(&doc, 199, "FRAME", "Save");
    assert!(matches!(save.effects.as_slice(), [effect] if matches!(effect.kind, EffectKind::BackgroundBlur(_))), "Save has a background blur");
    assert!((save.fills[0].opacity - 0.22).abs() < 1e-3 && (save.strokes[0].opacity - 0.35).abs() < 1e-3, "Save's 22 % fill and 35 % stroke");
    let title = layer(&doc, 38, "TEXT", "Title");
    let NodeKind::Text(text) = &title.kind else { panic!("Title is a text layer") };
    assert_eq!((text.style.font_style.as_str(), text.style.font_size), ("SemiBold", 17.0), "Title is Inter SemiBold 17");
    assert_eq!(text.style.line_height, LineHeight::Percent(130.0), "Title's line height");
    let label = layer(&doc, 237, "TEXT", "Label");
    let NodeKind::Text(text) = &label.kind else { panic!("Label is a text layer") };
    assert!(text.characters.starts_with("Start hike"), "the button label inside an instance: {:?}", text.characters);
    layer(&doc, 233, "TEXT", "About");
    layer(&doc, 231, "VECTOR", "Line");
    layer(&doc, 177, "RECTANGLE", "Home indicator");
    layer(&doc, 70, "TEXT", "9:41");
    layer(&doc, 80, "FRAME", "Header");
    layer(&doc, 86, "FRAME", "Search");
    layer(&doc, 349, "SECTION", "Components");
    layer(&doc, 28, "COMPONENT_SET", "Button");
    layer(&doc, 20, "COMPONENT", "Style=Primary");
    layer(&doc, 19, "COMPONENT_SET", "Chip");
    layer(&doc, 29, "COMPONENT", "Trail card");
    layer(&doc, 30, "INSTANCE", "Photo");
    layer(&doc, 55, "COMPONENT", "Trail row");
    layer(&doc, 100, "INSTANCE", "Chip");
    layer(&doc, 105, "INSTANCE", "Featured");

    let variables = &doc.variables;
    assert_eq!((variables.collections.len(), variables.variables.len()), (2, 17), "the sample's variable collections and variables");
    let bg = variables.get("VariableID:1").expect("the variable color/bg");
    assert_eq!((bg.name.as_str(), bg.kind, bg.values.len()), ("color/bg", VariableType::Color, 2), "color/bg has a colour in each of its two modes");
}
