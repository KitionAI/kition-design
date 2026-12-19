//! `template.instantiate` (`KitTemplates 1.0`) on the Design kit, checked by the SDK's template
//! conformance check (`kition_headless::template_ready`) against the backend the executable serves:
//! a `.kdesign` embeds its KDM state, so a design made from a template is a new document (TI1)
//! with none of the template author's comment threads unless the caller keeps them (TI5), and a
//! template package carries the pictures the design places (TI3). The page's fork
//! (`DesignDocument::fork_file`, the engine's static `forkFile`) runs the same code as headless.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::sync::Arc;

use base64::Engine as _;
use kition_design::DesignFiles;
use kition_design_kit::DesignDocument;
use kition_headless::template_ready::{self, Template, TemplateProbe};
use kition_headless::{FileIdentity, Headless, KitInfo};
use kition_kit::KitDocument;
use kition_kit::template::{InstantiateFormatParams, TemplateComments};
use kition_package::Object;
use serde_json::{Value, json};

const MANIFEST: &str = include_str!("../../../kit.json");

/// A 2 x 2 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFElEQVR4nGP8z8DwnwEJMDGgAQBVBgICyX5rtAAAAABJRU5ErkJggg==";

fn run(doc: &mut DesignDocument, command: &str, params: Value) -> Value {
    doc.execute(command, params.clone()).unwrap_or_else(|e| panic!("{command} {params}: {e}"))
}

fn backend() -> Headless<DesignDocument> {
    let info = KitInfo::from_manifest(MANIFEST, kition_design_kit::SANDBOXED, kition_design_kit::EDITOR_STATE).unwrap();
    Headless::<DesignDocument>::with_kdm_state_port(info).with_file_identity(FileIdentity::Embedded(Arc::new(DesignFiles::new().unwrap())))
}

/// A design's comments are the `Comment` objects of its KDM state; a `.kdesign` keeps no past.
struct DesignProbe(DesignFiles);

impl TemplateProbe for DesignProbe {
    fn comments(&self, file: &[u8], _format: &str) -> Result<usize, String> {
        template_ready::kdm_comments(&self.0, file)
    }
}

fn comments(file: &[u8]) -> usize {
    DesignProbe(DesignFiles::new().unwrap()).comments(file, "design").unwrap()
}

/// A card with a rectangle and one comment thread at a point of the canvas.
fn reviewed() -> Vec<u8> {
    let mut doc = DesignDocument::create("Card.kdesign", 800, 600).unwrap();
    let frame = doc.inspect().unwrap()["tree"][0]["id"].as_u64().unwrap();
    run(&mut doc, "node.add", json!({ "kind": "rectangle", "parent": frame, "name": "Title", "x": 20, "y": 20, "width": 40, "height": 40 }));
    run(
        &mut doc,
        "comment.add",
        json!({ "anchor": { "ids": [], "point": { "x": 30, "y": 30 } }, "body": "The client's name goes here", "author": "Ada" }),
    );
    doc.save(None).unwrap()
}

/// A banner with a placed picture: the file refers to its bytes by their hash.
fn banner() -> (Vec<u8>, String, Vec<u8>) {
    let mut doc = DesignDocument::create("Banner.kdesign", 800, 600).unwrap();
    let frame = doc.inspect().unwrap()["tree"][0]["id"].as_u64().unwrap();
    let logo =
        run(&mut doc, "node.add", json!({ "kind": "rectangle", "parent": frame, "name": "Logo", "x": 20, "y": 20, "width": 40, "height": 40 }))["id"]
            .clone();
    run(&mut doc, "image.place", json!({ "data": PNG, "target": logo }));
    let bytes = doc.save(None).unwrap();
    let picture = base64::engine::general_purpose::STANDARD.decode(PNG).unwrap();
    let hash = kition_kit::kdm::asset::sha256_hex(&picture);
    let mut referred = BTreeSet::new();
    kition_package::scan_document(&bytes, &mut referred);
    assert_eq!(referred, BTreeSet::from([hash.clone()]), "the design refers to the picture by its hash");
    (bytes, hash, picture)
}

#[test]
fn designs_instantiate_from_templates_by_the_rules() {
    let (banner, hash, picture) = banner();
    let templates = [
        Template::new("card.kdesign", reviewed()).comments(1),
        Template::new("banner.kdesign", banner).objects([(hash, Object { bytes: picture, mime: "image/png".into() })]),
    ];
    if let Err(failures) = template_ready::check(MANIFEST, &templates, &DesignProbe(DesignFiles::new().unwrap()), backend) {
        panic!("{failures:#?}");
    }
}

#[test]
fn the_page_forks_and_instantiates_as_headless_does() {
    let template = reviewed();
    let identity = FileIdentity::Embedded(Arc::new(DesignFiles::new().unwrap()));
    let id = |file: &[u8]| identity.identity(file).unwrap().map(|id| id.to_string());
    let forked = DesignDocument::fork_file(&template, "design").unwrap();
    assert!(id(&forked).is_some() && id(&forked) != id(&template), "the page's fork is a new document");
    assert_eq!(comments(&forked), 1, "a fork keeps the comments; instantiating decides");

    let params = |comments| InstantiateFormatParams { comments, now: "2026-12-19T09:30:00Z".into(), ..InstantiateFormatParams::default() };
    let dropped = DesignDocument::instantiate_format(&forked, "design", &params(TemplateComments::Drop)).unwrap();
    assert_eq!((dropped.format.as_str(), dropped.lossy.len()), ("design", 0));
    assert_eq!(comments(&dropped.bytes), 0);
    assert_eq!(id(&dropped.bytes), id(&forked), "leaving the comments out keeps the document");
    DesignDocument::open("New.kdesign", &dropped.bytes).unwrap();
    let kept = DesignDocument::instantiate_format(&forked, "design", &params(TemplateComments::Keep)).unwrap();
    assert_eq!(kept.bytes, forked, "with keep the design is the fork");
}
