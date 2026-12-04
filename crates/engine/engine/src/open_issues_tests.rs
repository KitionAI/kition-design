//! Opening a native file: an intact one opens without a message (a file holds no image bytes to
//! damage; images are the host's assets).

use kition_design_doc::Document;
use serde_json::json;

use crate::Session;

/// A 1×1 PNG.
const PNG: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60, 0x00, 0x00, 0x02,
    0x00, 0x00, 0x01, 0xe2, 0x21, 0xbc, 0x33, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

fn file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kition-design-open-issues-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = Document::new("Pics");
    kition_design_format::add_image(&mut d, PNG.to_vec()).unwrap();
    let bytes = kition_design_format::save_bytes(&d).unwrap();
    let path = dir.join("pics.kdesign");
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn an_intact_file_opens_without_a_message() {
    let path = file("intact");
    let mut s = Session::new();
    let r = s.execute("file.open", &json!({"path": path.to_string_lossy()})).unwrap();
    assert!(r["repairs"].as_array().is_some_and(Vec::is_empty), "{r}");
    assert!(s.message.is_none());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn file_close_rejects_a_bad_index_instead_of_closing_another_document() {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s.execute("file.new", &json!({})).unwrap();
    let docs = s.docs.len();
    for index in [json!(-1), json!(1.5), json!(99)] {
        let r = s.execute("file.close", &json!({"index": index, "force": true}));
        assert!(r.is_err(), "index {index} must be rejected, got {r:?}");
        assert_eq!(s.docs.len(), docs, "index {index} closed a document");
    }
}
