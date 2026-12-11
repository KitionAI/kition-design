//! The start section of the agent guide (`agent/guide.md`, between its `agent-start` markers) is
//! what a model reads first (agent-interface standard R12): it stays within 3,500 characters, and
//! its `design_run` example runs as written through the kits' MCP server's tools on the
//! `kition-design` executable, on a design `design_create` made, with the page id
//! `design_inspect` lists where the example writes `"page:…"`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kits::tools::{self, CallOptions};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Value, json};

const GUIDE: &str = include_str!("../../../agent/guide.md");

fn kit() -> &'static KitDefinition {
    KitDefinition::from_manifest_text(include_str!("../../../kit.json")).unwrap()
}

/// The start section, trimmed.
fn start() -> &'static str {
    let from = GUIDE.find("<!-- agent-start -->").unwrap() + "<!-- agent-start -->".len();
    let to = GUIDE.find("<!-- /agent-start -->").unwrap();
    GUIDE[from..to].trim()
}

/// The start section's `design_run` example, as written.
fn example() -> String {
    let block = start().split("```json").nth(1).and_then(|rest| rest.split("```").next()).unwrap();
    block.trim().strip_prefix("design_run").unwrap().trim().to_owned()
}

async fn call(kits: &KitManager, tool: &str, input: &Value) -> Value {
    match tools::call_as(kits, tool, input, CallOptions::default(), "agent").await {
        Some(Ok(output)) => output.output,
        Some(Err(error)) => panic!("{tool} {input}: {}", error.structured()),
        None => panic!("{tool} is no tool"),
    }
}

#[test]
fn the_start_section_stays_within_its_budget() {
    let length = start().chars().count();
    assert!(length <= 3_500, "the start section is {length} characters");
    assert!(example().contains("\"page:…\""), "the example takes its page from design_inspect, not a number it assumes");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_sections_example_runs_as_written() {
    let workspace = tempfile::tempdir().unwrap();
    let kits = KitManager::new(Some(workspace.path().to_path_buf()), vec![(kit(), Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
    let written: Value = serde_json::from_str(&example()).unwrap_or_else(|e| panic!("the example is JSON: {e}"));
    let path = written["path"].as_str().unwrap().to_owned();
    call(&kits, "design_create", &json!({ "path": path })).await;
    let listed = call(&kits, "design_inspect", &json!({ "path": path })).await;
    let page = listed["details"]["pages"][0]["id"].as_str().unwrap_or_else(|| panic!("a page id: {listed}")).to_owned();
    assert!(page.starts_with("page:"), "{listed}");
    // The example as written, with the page design_inspect listed.
    let input: Value = serde_json::from_str(&example().replace("\"page:…\"", &format!("\"{page}\""))).unwrap();
    let ran = call(&kits, "design_run", &input).await;
    assert!(ran.get("error").is_none(), "{ran}");
    kits.shutdown().await;
    let doc = DesignDocument::open(&path, &std::fs::read(workspace.path().join(&path)).unwrap()).unwrap();
    let design = doc.session().doc().unwrap();
    let card = design.nodes().find(|node| node.name == "Card").unwrap_or_else(|| panic!("a layer Card: {ran}"));
    assert_eq!(card.children.len(), 2, "the title and the bar are in the card: {ran}");
    let title = design.node(card.children[0]).unwrap();
    let text = title.kind.text().unwrap_or_else(|| panic!("the title is a text: {ran}"));
    assert_eq!((text.characters.trim_end(), text.style.font_size), ("Weekly report", 24.0), "{ran}");
}
