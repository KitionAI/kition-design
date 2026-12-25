//! Chinese, Japanese, Korean and Arabic text an agent sets comes out as itself (regressions/
//! issue-headless-cjk-text): the `kition-design` executable draws it with the files the kit brings, as
//! the editor does (`bindings/headless/build.rs` puts them beside it). Through the kits' MCP server's
//! tools on the executable, as an agent calls them. Needs the kition-resources checkout.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::PathBuf;

use kition_kits::tools::{self, CallOptions};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Value, json};

/// Simplified Chinese the Japanese fonts lack, then traditional Chinese, Japanese, Korean and Arabic.
const TEXT: [&str; 9] = ["们", "发", "门", "體", "図", "あ", "안", "녕", "م"];
/// Characters no font has: each is the same missing-glyph box.
const NOTHING: [&str; 2] = ["\u{F8F0}", "\u{F8F1}"];

fn pixels(picture: &[u8]) -> Vec<u8> {
    image::load_from_memory(picture).unwrap().into_rgba8().into_raw()
}

struct Desk {
    kits: KitManager,
    dir: tempfile::TempDir,
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let kit = KitDefinition::from_manifest_text(include_str!("../../../kit.json")).unwrap();
        let kits = KitManager::new(Some(dir.path().to_path_buf()), vec![(kit, Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
        Self { kits, dir }
    }

    async fn ok(&self, tool: &str, input: Value) -> Value {
        match tools::call_as(&self.kits, tool, &input, CallOptions::default(), "agent-cjk").await {
            Some(Ok(output)) => output.output,
            Some(Err(error)) => panic!("{tool} {input}: {}", error.structured()),
            None => panic!("{tool} is no tool"),
        }
    }

    /// The pixels of a new design's exported picture: a white card, the same for each, that says
    /// `text`.
    async fn drawn(&self, text: &str) -> Vec<u8> {
        let name = text.chars().map(|c| format!("{:x}", u32::from(c))).collect::<String>();
        let (file, picture) = (format!("{name}.kdesign"), format!("{name}.png"));
        self.ok("design_create", json!({ "path": file })).await;
        let page = self.ok("design_inspect", json!({ "path": file })).await["details"]["pages"][0]["id"].clone();
        let steps = json!([
            { "command": "node.add", "as": "card", "params": {
                "kind": "frame", "parent": page, "frame": { "x": 0, "y": 0, "width": 320, "height": 320 },
                "props": { "fills": [{ "kind": "solid", "color": { "rgb": "#FFFFFF" } }] } } },
            { "command": "node.add", "as": "text", "params": {
                "kind": "text", "parent": "$card", "frame": { "x": 40, "y": 40 }, "props": { "text": text } } },
            { "command": "text.style", "params": { "id": "$text", "fontSize": 160 } },
        ]);
        self.ok("design_run", json!({ "path": file, "steps": steps })).await;
        self.ok("design_export", json!({ "path": file, "to": picture })).await;
        pixels(&std::fs::read(self.dir.path().join(picture)).unwrap())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_draws_chinese_japanese_korean_and_arabic_text() {
    let desk = Desk::new();
    let [nothing, other] = [desk.drawn(NOTHING[0]).await, desk.drawn(NOTHING[1]).await];
    assert!(nothing == other, "the control: one box for what no font has");

    let mut seen = vec![nothing];
    for text in TEXT {
        let picture = desk.drawn(text).await;
        assert!(!seen.contains(&picture), "{text} is drawn as itself, not as the box or another character");
        seen.push(picture);
    }
    desk.kits.shutdown().await;
}
