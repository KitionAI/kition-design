//! A host's steps through the tools (`origin: "system"`) are in the form `design_commands` lists, as
//! an agent's are, on a closed design and on an open one (agent-interface R16), and the design is
//! summed up by what is in it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::Origin;
use kition_kit::testing::check_host_steps;
use serde_json::{Value, json};

fn design() -> DesignDocument {
    DesignDocument::create("Card.kdesign", 400, 300).unwrap()
}

/// The design's page, as an agent reads it.
fn page(doc: &DesignDocument) -> Value {
    doc.agent_inspect().unwrap()["pages"][0]["id"].clone()
}

/// Runs `step`; `page:…` stands for the design's page, as in the guide.
fn step(doc: &mut DesignDocument, step: &Value, origin: &Origin) -> Result<Value, String> {
    let mut params = step["params"].clone();
    if params["parent"] == "page:…" {
        params["parent"] = page(doc);
    }
    doc.execute_as(step["command"].as_str().unwrap(), params, origin)
}

/// The steps of the guide's `design_run`.
fn guide() -> Value {
    let guide = include_str!("../../../agent/guide.md");
    let run = guide.split("design_run ").nth(1).unwrap();
    serde_json::Deserializer::from_str(run).into_iter::<Value>().next().unwrap().unwrap()["steps"].clone()
}

// regressions/issue-host-steps-refused
#[test]
fn a_hosts_steps_run_as_an_agents_do() {
    let doc = check_host_steps(&guide(), design, step).unwrap();
    assert_eq!(doc.summary(), "1 page, 4 layers");
}

// regressions/issue-host-steps-refused
#[test]
fn a_hosts_comment_names_layers_as_an_agents_does() {
    let steps = json!([
        { "command": "node.add", "as": "box", "params": { "kind": "rectangle", "parent": "page:…", "frame": { "x": 0, "y": 0, "width": 40, "height": 20 } } },
        { "command": "comment.add", "as": "asked", "params": { "anchor": { "ids": ["$box"] }, "body": "Wider?" } },
        { "command": "comment.reply", "params": { "id": "$asked", "body": "Yes." } },
        { "command": "comment.list", "params": {} },
    ]);
    check_host_steps(&steps, design, step).unwrap();
}

// regressions/issue-summary-is-a-size
#[test]
fn a_design_is_summed_up_by_what_is_in_it() {
    // A new design holds the frame of the size it was made with.
    let mut doc = design();
    assert_eq!(doc.summary(), "1 page, 1 layer");
    let rectangle = json!({ "kind": "rectangle", "parent": page(&doc), "frame": { "x": 0, "y": 0, "width": 40, "height": 20 } });
    doc.execute_as("node.add", rectangle.clone(), &Origin::agent("a1")).unwrap();
    assert_eq!(doc.summary(), "1 page, 2 layers");
    doc.execute_as("node.add", rectangle, &Origin::agent("a1")).unwrap();
    assert_eq!(doc.summary(), "1 page, 3 layers");
}
