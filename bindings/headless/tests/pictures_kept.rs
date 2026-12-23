//! A picture an agent placed is there the next time the design is opened (kit-assets standard K3,
//! K4): no host keeps attachments for the `kition-design` executable, so the `.kdesign` it writes
//! carries the bytes of the images its content names (`assets/<sha256>`). Through the kits' MCP
//! server's tools on the executable, as an agent calls them; each `Desk` is a server of its own.
//! An agent's draft travels with its pictures too.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::asset::sha256_hex;
use kition_kits::tools::{self, CallOptions, Guard};
use kition_kits::{KitDefinition, KitManager, drafts};
use serde_json::{Value, json};

const FILE: &str = "Poster.kdesign";
const PICTURE: &str = "photo.png";

/// A folder of the test's own, removed when it ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kition-design-pictures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PICTURE), picture()).unwrap();
        Self(std::fs::canonicalize(dir).unwrap())
    }

    fn file(&self) -> Vec<u8> {
        std::fs::read(self.0.join(FILE)).unwrap()
    }

    /// The hashes of the images the design's file carries, each entry's bytes hashing to its name.
    fn carried(&self) -> Vec<String> {
        let file = kition_design_format::container::read(&self.file()).unwrap();
        let of = |(name, bytes): &(String, Vec<u8>)| {
            let hash = name.strip_prefix("assets/")?;
            assert_eq!(sha256_hex(bytes), hash, "{name}");
            Some(hash.to_owned())
        };
        file.extra.iter().filter_map(of).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn picture() -> Vec<u8> {
    let picture = image::RgbaImage::from_fn(240, 240, |x, y| image::Rgba([x as u8, y as u8, 97, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// One `kition mcp` server on a folder, with a kit process of its own.
struct Desk(KitManager);

impl Desk {
    fn open(folder: &Path) -> Self {
        let kit = KitDefinition::from_manifest_text(include_str!("../../../kit.json")).unwrap();
        let kits = KitManager::new(Some(folder.to_path_buf()), vec![(kit, Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
        Self(kits.with_headless_drafts())
    }

    /// The desks of a test share one process, and with it what the tools remember of the file: to
    /// the second one the first one's edits are someone else's, so its writes are not held for them.
    async fn ok(&self, tool: &str, input: Value) -> Value {
        let options = CallOptions { guard: Guard::Off, ..CallOptions::default() };
        match tools::call_as(&self.0, tool, &input, options, "agent-pictures").await {
            Some(Ok(output)) => output.output,
            Some(Err(error)) => panic!("{tool} {input}: {}", error.structured()),
            None => panic!("{tool} is no tool"),
        }
    }

    async fn run(&self, draft: bool, command: &str, params: Value) -> Value {
        let ran = self.ok("design_run", json!({ "path": FILE, "draft": draft, "steps": [{ "command": command, "params": params }] })).await;
        ran["completed"][0]["result"].clone()
    }

    /// The design's page, by its id.
    async fn page(&self) -> Value {
        self.ok("design_inspect", json!({ "path": FILE })).await["details"]["pages"][0]["id"].clone()
    }

    async fn drawn(&self, folder: &Folder, to: &str) -> Vec<u8> {
        self.ok("design_export", json!({ "path": FILE, "to": to })).await;
        std::fs::read(folder.0.join(to)).unwrap()
    }

    async fn codes(&self) -> Vec<String> {
        let found = self.ok("design_check", json!({ "path": FILE })).await;
        found["diagnostics"].as_array().unwrap().iter().map(|one| one["code"].as_str().unwrap().to_owned()).collect()
    }

    async fn close(self) {
        self.0.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_placed_picture_is_there_when_the_design_opens_again() {
    let folder = Folder::new("kept");
    let hash = sha256_hex(&picture());

    let desk = Desk::open(&folder.0);
    desk.ok("design_create", json!({ "path": FILE })).await;
    let card = json!({ "kind": "rectangle", "parent": desk.page().await, "frame": { "x": 0, "y": 0, "width": 320, "height": 320 } });
    desk.run(false, "node.add", card).await;
    let empty = desk.drawn(&folder, "empty.png").await;
    let placed = desk
        .run(
            false,
            "image.place",
            json!({ "path": PICTURE, "parent": desk.page().await, "frame": { "x": 40, "y": 40, "width": 240, "height": 240 } }),
        )
        .await;
    let before = desk.drawn(&folder, "before.png").await;
    assert_ne!(before, empty, "the control: the picture is drawn");
    desk.close().await;
    // The picture is the design's now, not the workspace's file.
    std::fs::remove_file(folder.0.join(PICTURE)).unwrap();
    assert_eq!(folder.carried(), [hash], "the file carries the picture");

    // In the person's editor, where the host keeps the pictures, the file stays the same package.
    let file = folder.file();
    assert!(DesignDocument::open(FILE, &file).unwrap().save(None).unwrap() == file);

    let desk = Desk::open(&folder.0);
    assert!(desk.drawn(&folder, "after.png").await == before, "the same design after a restart");
    assert!(!desk.codes().await.contains(&"design.missing-image".to_owned()));
    // Off the design, it leaves the file.
    desk.run(false, "edit.delete", json!({ "ids": [placed["id"]] })).await;
    desk.close().await;
    assert_eq!(folder.carried(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_keeps_its_pictures_until_another_server_merges_it() {
    let folder = Folder::new("draft");
    let desk = Desk::open(&folder.0);
    desk.ok("design_create", json!({ "path": FILE })).await;
    let page = desk.page().await;
    let photo = json!({ "path": PICTURE, "parent": page, "frame": { "x": 40, "y": 40, "width": 240, "height": 240 } });
    let placed = desk.run(false, "image.place", photo).await;
    let before = desk.drawn(&folder, "before.png").await;
    let file = folder.file();
    desk.run(true, "node.set", json!({ "ids": [placed["id"]], "props": { "name": "Photo" } })).await;
    desk.close().await;
    assert!(folder.file() == file, "a draft leaves the file as it is");

    let desk = Desk::open(&folder.0);
    let merged = drafts::merge(&desk.0, FILE, false, None).await.unwrap_or_else(|error| panic!("merge: {}", error.message));
    assert_eq!(merged["merged"], true, "{merged}");
    assert!(!desk.codes().await.contains(&"design.missing-image".to_owned()));
    assert!(desk.drawn(&folder, "after.png").await == before, "the same design after the merge");
    desk.close().await;
    assert!(folder.file() != file, "the draft's name is in the file");
    assert_eq!(folder.carried(), [sha256_hex(&picture())]);
}
