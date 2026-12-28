//! The kit as an agent uses it: Kition's tools, the real `kition-visual` process, files in a folder.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::PathBuf;
use std::time::Duration;

use kition_kit::KitDocument;
use kition_kit_host::{HeadlessKit, LaunchOptions};
use kition_kits::tools::{self, CallOptions};
use kition_kits::{KitDefinition, KitManager};
use kition_visual_kit::VisualDocument;
use serde_json::{Value, json};

struct Folder {
    dir: tempfile::TempDir,
    kits: KitManager,
}

impl Folder {
    fn new() -> Folder {
        let dir = tempfile::tempdir().unwrap();
        let definition = KitDefinition::from_manifest_text(kition_visual::MANIFEST).unwrap();
        let program = PathBuf::from(env!("CARGO_BIN_EXE_kition-visual"));
        let kits = KitManager::new(Some(dir.path().to_path_buf()), vec![(definition, Some(program))]);
        Folder { dir, kits }
    }

    async fn call(&self, tool: &str, input: Value) -> Result<Value, Value> {
        match tools::call_as(&self.kits, tool, &input, CallOptions::default(), "agent-test").await {
            Some(Ok(answer)) => Ok(answer.output),
            Some(Err(error)) => Err(error.structured()),
            None => panic!("there is no {tool}"),
        }
    }

    async fn ok(&self, tool: &str, input: Value) -> Value {
        self.call(tool, input).await.unwrap_or_else(|error| panic!("{tool}: {error}"))
    }

    /// Runs steps on `path` and answers what each said.
    async fn run(&self, path: &str, steps: Value) -> Vec<Value> {
        let ran = self.ok("visual_run", json!({ "path": path, "steps": steps })).await;
        ran["completed"].as_array().unwrap_or_else(|| panic!("{ran}")).iter().map(|step| step["result"].clone()).collect()
    }

    fn read(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.dir.path().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    fn design(&self, name: &str) -> VisualDocument {
        VisualDocument::open(name, &self.read(name)).unwrap()
    }
}

/// How large a PNG file is, in pixels.
fn pixels(png: &[u8]) -> (u32, u32) {
    let at = |from: usize| u32::from_be_bytes(png[from..from + 4].try_into().unwrap());
    assert!(png.starts_with(b"\x89PNG"), "no PNG");
    (at(16), at(20))
}

fn poster() -> Value {
    json!([
        { "command": "swatch.add", "params": { "name": "Red", "color": { "rgb": "#C8102E" } }, "as": "red" },
        { "command": "text.add", "params": { "parent": "page:page", "text": "Autumn market", "fontFamily": "Inter", "fontWeight": 700, "fontSize": 110, "colorSwatch": "$red", "frame": { "x": 80, "y": 90, "width": 920 } }, "as": "title" },
        { "command": "frame.add", "params": { "parent": "page:page", "name": "Facts", "frame": { "x": 80, "y": 1040, "width": 920 }, "layout": { "direction": "vertical", "gap": 16 } }, "as": "facts" },
        { "command": "text.add", "params": { "parent": "$facts", "text": "Saturday, 10 to 18", "fontFamily": "Inter", "fontSize": 44 }, "as": "date" }
    ])
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_makes_a_poster_and_its_files() {
    let folder = Folder::new();
    folder.ok("visual_create", json!({ "path": "Market.kvisual", "size": { "width": 1080, "height": 1440 } })).await;
    let made = folder.run("Market.kvisual", poster()).await;
    // A text says how large it came out: nothing is to be guessed.
    assert_eq!((made[1]["frame"]["x"].as_f64(), made[1]["frame"]["width"].as_f64()), (Some(80.0), Some(920.0)), "{made:?}");
    assert!(made[1]["frame"]["height"].as_f64().unwrap() > 110.0, "{made:?}");

    let read = folder.ok("visual_inspect", json!({ "path": "Market.kvisual" })).await["details"].clone();
    let layers = read["pages"][0]["layers"].as_array().unwrap();
    assert_eq!(layers.iter().map(|layer| layer["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Autumn market", "Facts"], "{read}");
    assert_eq!((&layers[1]["layers"][0]["text"], &read["swatches"][0]["name"]), (&json!("Saturday, 10 to 18"), &json!("Red")), "{read}");

    let drawn = folder.ok("visual_inspect", json!({ "path": "Market.kvisual", "preview": true, "target": { "objectId": layers[0]["id"] } })).await;
    assert!(drawn.to_string().contains("png"), "{drawn}");

    folder.ok("visual_export", json!({ "path": "Market.kvisual", "to": "Market.png" })).await;
    folder.ok("visual_export", json!({ "path": "Market.kvisual", "to": "Large.png", "options": { "scale": 2 } })).await;
    assert_eq!((pixels(&folder.read("Market.png")), pixels(&folder.read("Large.png"))), ((1080, 1440), (2160, 2880)));
    for (name, start) in [("Market.jpg", &b"\xff\xd8\xff"[..]), ("Market.pdf", b"%PDF-"), ("Market.svg", b"<svg")] {
        folder.ok("visual_export", json!({ "path": "Market.kvisual", "to": name })).await;
        assert!(folder.read(name).starts_with(start), "{name}");
    }
    folder.kits.shutdown().await;
}

/// Every page as a picture of its own.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_makes_other_sizes_that_follow_the_first() {
    let folder = Folder::new();
    folder.ok("visual_create", json!({ "path": "Market.kvisual", "size": { "width": 1080, "height": 1440 } })).await;
    let mut steps = poster();
    let more = json!([
        { "command": "page.adapt", "params": { "id": "page:page", "width": 1080, "height": 1080, "name": "Square" }, "as": "square" },
        { "command": "page.adapt", "params": { "id": "page:page", "width": 1200, "height": 630, "name": "Link" } },
        { "command": "text.set", "params": { "id": "$title", "text": "Winter market" } }
    ]);
    steps.as_array_mut().unwrap().extend(more.as_array().unwrap().clone());
    let ran = folder.run("Market.kvisual", steps).await;
    assert_eq!((&ran[4]["needsReview"], &ran[5]["needsReview"]), (&json!(false), &json!(true)), "{ran:?}");
    let design = folder.design("Market.kvisual");
    let words: Vec<&str> =
        design.model().every_layer().into_iter().filter_map(|(_, layer)| layer.words.as_ref()).map(|words| words.text.as_str()).collect();
    assert_eq!(words.iter().filter(|text| **text == "Winter market").count(), 3, "{words:?}");

    let written = folder.ok("visual_export", json!({ "path": "Market.kvisual", "to": "All.png", "options": { "pages": "1-3" } })).await;
    let mut sizes: Vec<(u32, u32)> = written["files"]
        .as_array()
        .unwrap_or_else(|| panic!("{written}"))
        .iter()
        .map(|file| pixels(&folder.read(file["path"].as_str().unwrap())))
        .collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [(1080, 1080), (1080, 1440), (1200, 630)], "{written}");
    folder.kits.shutdown().await;
}

/// A picture beside the design goes into it: its file carries it, so it is seen wherever that goes, and
/// without it the check says so.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_brings_in_a_picture() {
    let folder = Folder::new();
    folder.ok("visual_create", json!({ "path": "Photo.kvisual", "size": { "width": 1200, "height": 900 } })).await;
    folder.run("Photo.kvisual", json!([{ "command": "page.set", "params": { "id": "page:page", "fill": { "color": { "rgb": "#7AA2C4" } } } }])).await;
    folder.ok("visual_export", json!({ "path": "Photo.kvisual", "to": "Photo.png" })).await;

    folder.ok("visual_create", json!({ "path": "Card.kvisual", "size": { "width": 1000, "height": 1000 } })).await;
    let steps =
        json!([{ "command": "image.add", "params": { "parent": "page:page", "path": "Photo.png", "frame": { "x": 100, "y": 100, "width": 800 } } }]);
    let ran = folder.run("Card.kvisual", steps).await;
    assert_eq!(ran[0]["frame"], json!({ "x": 100.0, "y": 100.0, "width": 800.0, "height": 600.0 }), "its own proportions");

    // Elsewhere, without the file it came from.
    std::fs::remove_file(folder.dir.path().join("Photo.png")).unwrap();
    std::fs::rename(folder.dir.path().join("Card.kvisual"), folder.dir.path().join("Moved.kvisual")).unwrap();
    folder.ok("visual_export", json!({ "path": "Moved.kvisual", "to": "Moved.png" })).await;
    let missing = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/check-missing-image.kvisual");
    std::fs::copy(missing, folder.dir.path().join("Missing.kvisual")).unwrap();
    let found = folder.ok("visual_check", json!({ "path": "Missing.kvisual" })).await["diagnostics"].clone();
    assert_eq!((&found[0]["code"], &found[0]["severity"]), (&json!("visual.missing-image"), &json!("error")), "{found}");
    let refused = folder.call("visual_export", json!({ "path": "Missing.kvisual", "to": "Missing.png" })).await.unwrap_err();
    assert!(refused.to_string().contains("image.set"), "{refused}");
    folder.kits.shutdown().await;
}

/// What the check finds, the agent runs the fix of, and looks at by the target it was given.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_checks_a_design_and_mends_it() {
    let folder = Folder::new();
    let broken = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/check-text-overflow.kvisual");
    std::fs::copy(broken, folder.dir.path().join("Market.kvisual")).unwrap();
    let found = folder.ok("visual_check", json!({ "path": "Market.kvisual" })).await["diagnostics"].clone();
    assert_eq!((found.as_array().map(Vec::len), &found[0]["code"]), (Some(1), &json!("visual.text-overflow")), "{found}");
    folder.ok("visual_inspect", json!({ "path": "Market.kvisual", "preview": true, "target": found[0]["target"] })).await;
    folder.ok("visual_run", json!({ "path": "Market.kvisual", "steps": [found[0]["fix"]] })).await;
    assert_eq!(folder.ok("visual_check", json!({ "path": "Market.kvisual" })).await["diagnostics"], json!([]));
    folder.kits.shutdown().await;
}

/// Each step of a run is a command that is undone by itself.
#[tokio::test(flavor = "multi_thread")]
async fn an_undo_takes_back_one_command_of_a_run() {
    let folder = Folder::new();
    folder.ok("visual_create", json!({ "path": "Market.kvisual" })).await;
    let rename = |name: &str| json!({ "command": "page.rename", "params": { "id": "page:page", "name": name } });
    let now = || folder.design("Market.kvisual").model().pages[0].name.clone();
    let before = now();
    folder.run("Market.kvisual", json!([rename("One"), rename("Two")])).await;
    assert_eq!(now(), "Two");
    for name in ["One".to_owned(), before] {
        folder.run("Market.kvisual", json!([{ "command": "edit.undo" }])).await;
        assert_eq!(now(), name);
    }
    folder.kits.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_fails_leaves_the_file_as_it_was() {
    let folder = Folder::new();
    folder.ok("visual_create", json!({ "path": "Market.kvisual" })).await;
    let before = folder.read("Market.kvisual");
    let steps = json!([
        { "command": "page.rename", "params": { "id": "page:page", "name": "Poster" } },
        { "command": "text.add", "params": { "parent": "layer:none", "text": "Nowhere" } }
    ]);
    let error = folder.call("visual_run", json!({ "path": "Market.kvisual", "steps": steps })).await.unwrap_err();
    assert!(error.to_string().contains("none"), "{error}");
    assert!(folder.read("Market.kvisual") == before);
    folder.kits.shutdown().await;
}

/// A `.kvisual` file carries its document's identity; a fork is another document with the same design.
#[tokio::test]
async fn a_design_tells_its_identity_and_forks_into_another() {
    const LIMIT: Duration = Duration::from_secs(30);
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let mut design = VisualDocument::create("Market.kvisual", 300, 200).unwrap();
    design.execute("page.rename", json!({ "id": "page:page", "name": "Poster" })).unwrap();
    std::fs::write(root.join("Market.kvisual"), design.save(None).unwrap()).unwrap();
    let mut options = LaunchOptions::new(env!("CARGO_BIN_EXE_kition-visual"));
    options.workspace = Some(root.clone());
    let kit = HeadlessKit::launch(options).await.unwrap();
    assert_eq!(kit.identity("Market.kvisual", LIMIT).await.unwrap().doc_id, Some(design.doc_id()));
    let fork = kit.fork("Market.kvisual", "Copy.kvisual", LIMIT).await.unwrap().doc_id.unwrap();
    assert_ne!(fork, design.doc_id());
    let copy = VisualDocument::open("Copy.kvisual", &std::fs::read(root.join("Copy.kvisual")).unwrap()).unwrap();
    assert_eq!((copy.doc_id(), copy.model().pages.clone()), (fork, design.model().pages.clone()));
    std::fs::write(root.join("Text.kvisual"), b"words").unwrap();
    assert_eq!(kit.identity("Text.kvisual", LIMIT).await.unwrap_err().reason(), Some("unsupported_format"));
    kit.shutdown(Duration::from_secs(5)).await;
}
