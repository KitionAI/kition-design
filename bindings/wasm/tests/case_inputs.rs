//! The `.kdesign` inputs of the `design.agent.*` eval cases are the designs `examples/inputs.rs`
//! makes with the kit's own commands: each committed file holds the content the generator writes
//! (object for object; the document id and the object ids are new in every build), and each is the
//! design its case describes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

#[path = "../examples/inputs.rs"]
#[allow(dead_code)]
mod inputs;

use std::io::Read;
use std::path::{Path, PathBuf};

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::diagnostics::Severity;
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

/// Each layer's key, name, kind and parent key, in tree order.
fn layers(doc: &DesignDocument) -> Vec<(u64, String, String, Option<u64>)> {
    let d = doc.session().doc().unwrap();
    let mut out = Vec::new();
    let mut stack: Vec<kition_design_doc::NodeId> = d.pages.iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        let node = d.node(id).unwrap();
        let kind = serde_json::to_value(&node.kind).unwrap()["kind"].as_str().unwrap().to_owned();
        out.push((id.0, node.name.clone(), kind, node.parent.map(|p| p.0)));
        stack.extend(node.children.iter().rev().copied());
    }
    out
}

fn codes(doc: &DesignDocument) -> Vec<String> {
    doc.check().into_iter().map(|diagnostic| diagnostic.code).collect()
}

/// The codes of the errors the check reports.
fn errors(doc: &DesignDocument) -> Vec<String> {
    doc.check().into_iter().filter(|diagnostic| diagnostic.severity == Severity::Error).map(|diagnostic| diagnostic.code).collect()
}

#[test]
fn eval_case_inputs_are_the_designs_their_cases_describe() {
    for (path, made) in inputs::files().unwrap() {
        let committed = std::fs::read(repo().join("cases").join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(without_ids(&content(&committed)), without_ids(&content(&made)), "cases/{path} is the design examples/inputs.rs makes");
        let doc = DesignDocument::open("Input.kdesign", &committed).unwrap_or_else(|error| panic!("{path}: {error}"));
        let tree = layers(&doc);
        if path.starts_with("design.agent.context/") {
            let box_ = 0x1E_F1E2_0000_0001_u64;
            assert_eq!(
                tree,
                vec![
                    (1, "Home".to_owned(), "page".to_owned(), None),
                    (2, "Card".to_owned(), "frame".to_owned(), Some(1)),
                    (box_, "Box".to_owned(), "rectangle".to_owned(), Some(2)),
                    (box_ + 1, "Pricing".to_owned(), "page".to_owned(), None),
                    (box_ + 2, "Plan".to_owned(), "frame".to_owned(), Some(box_ + 1)),
                    (box_ + 3, "Pro".to_owned(), "text".to_owned(), Some(box_ + 2)),
                ],
                "{path}: the ids its case names"
            );
            assert_eq!((box_, box_ + 1, box_ + 2), (8_710_202_266_222_593, 8_710_202_266_222_594, 8_710_202_266_222_595));
            let d = doc.session().doc().unwrap();
            let size = |id: u64| d.node(kition_design_doc::NodeId(id)).map(|n| (n.width, n.height)).unwrap();
            assert_eq!((size(2), size(box_), size(box_ + 2)), ((400.0, 300.0), (160.0, 100.0), (320.0, 200.0)), "{path}");
            assert_eq!(errors(&doc), Vec::<String>::new(), "{path}");
        } else if path.starts_with("design.agent.recover/") {
            assert_eq!(tree[2].0, 3, "{path}: the case's text is layer 3");
            assert!(tree[2].1.starts_with("Kition Design lays this sentence out"), "{path}: {tree:?}");
            assert!(codes(&doc).iter().any(|code| code == "design.text-overflow"), "{path}");
        } else {
            let names: Vec<&str> = tree.iter().map(|layer| layer.1.as_str()).collect();
            assert_eq!(names, ["Page 1", "Frame 1", "Rectangle", "Ellipse", "Rectangle"], "{path}");
            let keys: Vec<u64> = tree.iter().map(|layer| layer.0).collect();
            assert_eq!(keys, [1, 2, 3, 4, 5], "{path}: the ids its case names");
            assert_eq!(codes(&doc), Vec::<String>::new(), "{path}");
        }
    }
}
