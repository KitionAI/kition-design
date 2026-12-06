//! The example designs (`examples/`) and the development host's sample
//! (`web/public/sample/Sample.kdesign`) are the designs `examples/designs.rs` makes with the kit's
//! own code: each committed file holds the content the generator writes (object for object; the
//! document id and the object ids are new in every build that does not count them), `examples/`
//! holds no other design, and each file opens.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

#[path = "../examples/designs.rs"]
#[allow(dead_code)]
mod designs;

use std::io::Read;
use std::path::{Path, PathBuf};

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
fn the_examples_and_the_sample_are_the_designs_the_generator_makes() {
    let made = designs::files().unwrap();
    assert_eq!(made.len(), 9, "eight starter templates and the sample");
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
    let mut expected: Vec<String> = made.iter().map(|(path, _)| path.clone()).filter(|path| path.starts_with("examples/")).collect();
    expected.sort();
    assert_eq!(examples, expected, "examples/ holds the generator's designs and no other");
}
