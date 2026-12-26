//! A published library this build cannot read stays in the file: its entries, and the pictures only
//! it names, are written back as they are until the design is published anew, and the person is told
//! (regressions/issue-unreadable-library-kept).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_format::container;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

const FILE: &str = "Kit.kdesign";
const MANIFEST: &str = "library/manifest.json";
const CONTENT: &str = "library/content.json";

type Entries = Vec<(String, Vec<u8>)>;

/// A published package: its component has a picture the design itself no longer uses.
fn published() -> (Vec<u8>, String) {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(3, 3, image::Rgba([200, 20, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let packed = format!("assets/{}", kition_design_format::image_hash(&png));
    let mut doc = kition_design_doc::Document::new("Kit");
    let page = doc.first_page().unwrap();
    let kind = kition_design_doc::NodeKind::Component { description: String::new(), props: Default::default() };
    let tile = doc.create(page, kind, "Tile", 0.0, 0.0, 10.0, 10.0).unwrap();
    let (hash, _, _) = kition_design_format::add_image(&mut doc, png).unwrap();
    doc.get_mut(tile).unwrap().fills = vec![kition_design_doc::color::Paint::image(hash, kition_design_doc::color::ImageScaleMode::Fill)];
    let snapshot = doc.clone();
    doc.images.clear();
    doc.get_mut(tile).unwrap().fills.clear();
    let manifest = kition_design_doc::LibraryManifest {
        id: "kit-1".into(),
        name: "Kit".into(),
        version: 1,
        components: vec![kition_design_doc::LibraryAsset { id: tile, name: "Tile".into(), set: false, version: 1, published: true }],
        ..Default::default()
    };
    doc.published = Some(std::sync::Arc::new(kition_design_doc::PublishedLibrary::new(manifest, std::sync::Arc::new(snapshot))));
    (kition_design_format::save_as(&doc, &[], &[], true).unwrap(), packed)
}

fn entries(file: &[u8]) -> Entries {
    container::read(file).unwrap().extra
}

/// `file` with entry `name` holding `bytes`, or without it.
fn with(file: &[u8], name: &str, bytes: Option<&[u8]>) -> Vec<u8> {
    let mut parts = container::read(file).unwrap();
    parts.extra.retain(|(n, _)| n != name);
    parts.extra.extend(bytes.map(|bytes| (name.to_owned(), bytes.to_vec())));
    container::write(&parts).unwrap()
}

fn library_and_pictures(file: &[u8]) -> Entries {
    let mut kept: Entries = entries(file).into_iter().filter(|(name, _)| name.starts_with("library/") || name.starts_with("assets/")).collect();
    kept.sort();
    kept
}

#[test]
fn a_library_that_does_not_read_is_written_back() {
    let (file, packed) = published();
    assert_eq!(library_and_pictures(&file).len(), 3, "a manifest, a snapshot and its picture ({packed})");
    let wrong_id: &[u8] = br#"{"id": "../../evil", "version": 1}"#;
    let unreadable =
        [with(&file, MANIFEST, Some(wrong_id)), with(&file, MANIFEST, None), with(&file, CONTENT, Some(b"[1, 2]")), with(&file, CONTENT, None)];
    for damaged in unreadable {
        let before = library_and_pictures(&damaged);
        let mut doc = DesignDocument::open(FILE, &damaged).unwrap();
        let frame: Value = doc.inspect().unwrap()["tree"][0]["id"].clone();
        doc.execute("object.rename", json!({ "ids": [frame], "name": "Renamed" })).unwrap();
        let saved = doc.save_file(None).unwrap();
        assert_eq!(library_and_pictures(&saved), before, "what the file held stays");
        assert!(DesignDocument::open(FILE, &saved).unwrap().inspect().is_ok());
    }
}

#[test]
fn publishing_anew_replaces_the_library_that_did_not_read() {
    let (file, _) = published();
    let mut doc = DesignDocument::open(FILE, &with(&file, MANIFEST, Some(b"{nope"))).unwrap();
    doc.execute("library.publish", json!({})).unwrap();
    let saved = doc.save_file(None).unwrap();
    let library: Vec<_> = entries(&saved).into_iter().map(|(name, _)| name).filter(|name| name.starts_with("library/")).collect();
    assert_eq!(library.len(), 2, "one library: {library:?}");
    assert!(kition_design_format::library::read_library(std::io::Cursor::new(&saved)).unwrap().is_some());
}

#[test]
fn the_person_is_told_that_the_library_does_not_read() {
    use kition_kit::tools::{KitTools, ToolRequest};
    let (file, _) = published();
    let mut doc = DesignDocument::open(FILE, &with(&file, MANIFEST, Some(b"{nope"))).unwrap();
    let answer = doc.select_tool("move", 1.0).unwrap();
    let told: Vec<_> =
        answer.requests.iter().filter_map(|request| if let ToolRequest::Status { text } = request { Some(text) } else { None }).collect();
    assert!(told.len() == 1 && told[0].contains("library"), "{told:?}");
}
