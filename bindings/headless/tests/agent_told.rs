//! What an agent is told is so, through the kits' MCP server's tools on the `kition-design`
//! executable:
//!
//! - A refused command names what the agent runs instead, in words that read after "use", and only
//!   commands it is offered.
//! - A parameter a command requires is not described as having a default.
//! - A run whose second step fails puts the design back and says no more: the editor state taken
//!   before the run is put back on the design opened again.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use kition_kits::tools::{self, CallOptions, KitToolError, KitToolOutput};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Value, json};

const MANIFEST: &str = include_str!("../../../kit.json");

/// A folder with `Shop.kdesign`, the conformance design, served by the tools.
struct Workspace {
    kits: KitManager,
    dir: PathBuf,
}

impl Workspace {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kition-design-told-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = std::fs::canonicalize(dir).unwrap();
        std::fs::write(dir.join("Shop.kdesign"), include_bytes!("../../../conformance/basic.kdesign")).unwrap();
        let kit = KitDefinition::from_manifest_text(MANIFEST).unwrap();
        let kits = KitManager::new(Some(dir.clone()), vec![(kit, Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
        Self { kits, dir }
    }

    async fn call(&self, tool: &str, input: &Value) -> Result<KitToolOutput, KitToolError> {
        tools::call_as(&self.kits, tool, input, CallOptions::default(), "agent-told").await.unwrap_or_else(|| panic!("{tool} is no tool"))
    }

    async fn done(&self, tool: &str, input: Value) -> KitToolOutput {
        self.call(tool, &input).await.unwrap_or_else(|error| panic!("{tool} {input}: {}", error.structured()))
    }

    /// The message a call is refused with.
    async fn refused(&self, tool: &str, input: Value) -> String {
        match self.call(tool, &input).await {
            Ok(ran) => panic!("{tool} {input} ran: {}", ran.output),
            Err(refused) => refused.message,
        }
    }

    /// The commands the tools list.
    async fn offered(&self) -> BTreeSet<String> {
        let listed = self.done("design_commands", json!({ "path": "Shop.kdesign" })).await.output;
        listed["commands"].as_array().unwrap().iter().map(|command| command["id"].as_str().unwrap().to_owned()).collect()
    }

    /// `command` as the tools list it, in detail.
    async fn listed(&self, command: &str) -> Value {
        let found = self.done("design_commands", json!({ "path": "Shop.kdesign", "query": command, "detail": true })).await.output;
        found["commands"].as_array().unwrap().iter().find(|listed| listed["id"] == command).unwrap_or_else(|| panic!("{command} is offered")).clone()
    }

    async fn close(self) {
        self.kits.shutdown().await;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The command ids a text names (`layer.add`, `table.*`), not a stored field (`kind.props`), a type
/// (`kdm.Color`) nor a sentence's end.
fn named(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '*'))
        .map(|word| word.trim_end_matches('.'))
        .filter(|word| {
            word.split_once('.').is_some_and(|(space, name)| {
                space.starts_with(|c: char| c.is_ascii_lowercase()) && !name.is_empty() && !["kind", "kdm"].contains(&space)
            })
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_names_what_an_agent_runs_in_words_that_read_after_use() {
    let ws = Workspace::new("refusals");
    let offered = ws.offered().await;
    let runs = |command: &str| {
        command.strip_suffix(".*").map_or_else(|| offered.contains(command), |space| offered.iter().any(|id| id.starts_with(&format!("{space}."))))
    };
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let mut wrong = Vec::new();
    for (key, text) in manifest["agent"]["editorOnly"].as_object().unwrap().iter().filter_map(|(key, text)| Some((key, text.as_str()?))) {
        // "use {text}": a thing to use, or "nothing: <why>"; never a sentence of its own.
        let first = text.split([' ', ':']).next().unwrap();
        if ["give", "leave", "name", "write", "an"].contains(&first) || (first == "nothing" && !text.starts_with("nothing: ")) {
            wrong.push(format!("{key}: \"use {text}\" is no phrase"));
        }
        for command in named(text).into_iter().filter(|command| !runs(command)) {
            wrong.push(format!("{key}: names {command}, which an agent is not offered"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let refused = ws.refused("design_run", json!({ "path": "Shop.kdesign", "steps": [{ "command": "select.add", "params": {} }] })).await;
    assert!(refused.contains("use the layers' ids in the command itself"), "{refused}");
    ws.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_required_parameter_is_not_described_as_left_out() {
    let ws = Workspace::new("required");
    let add = ws.listed("comment.add").await;
    assert!(add["params"]["required"].as_array().unwrap().contains(&json!("anchor")), "{add}");
    let told = add["description"].as_str().unwrap();
    assert!(told.contains("`anchor`") && !told.contains("default") && !told.contains("selected"), "{told}");
    ws.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_run_puts_the_design_and_its_editor_state_back_without_a_word() {
    let ws = Workspace::new("rollback");
    let before = std::fs::read(ws.dir.join("Shop.kdesign")).unwrap();
    let seen = ws.done("design_inspect", json!({ "path": "Shop.kdesign" })).await.output;
    let page = seen["details"]["pages"][0]["id"].clone();
    assert!(page.is_string(), "{seen}");
    let steps = |last: &Value| {
        json!({ "path": "Shop.kdesign", "steps": [
            { "command": "page.rename", "params": { "id": page, "name": "Start" } },
            { "command": "page.rename", "params": { "id": last, "name": "Start again" } }
        ] })
    };
    for _ in 0..2 {
        let refused = ws.refused("design_run", steps(&json!("page:99999"))).await;
        assert!(refused.contains("rolled back"), "{refused}");
        for said in ["could not be put back", "editor state", "is no longer kept"] {
            assert!(!refused.contains(said), "`{said}`: {refused}");
        }
    }
    assert_eq!(std::fs::read(ws.dir.join("Shop.kdesign")).unwrap(), before, "nothing was saved");
    ws.done("design_run", steps(&page)).await;
    ws.close().await;
}
