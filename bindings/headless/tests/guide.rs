//! The guide an agent reads first (`agent/guide.md`): its start stays short, and every example in it
//! runs as written, from a folder without designs.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::PathBuf;

use kition_kits::tools::{self, CallOptions};
use kition_kits::{KitDefinition, KitManager};
use serde_json::Value;

const GUIDE: &str = include_str!("../../../agent/guide.md");

/// What the start of a guide may take, in characters.
const START: usize = 3_500;

/// The calls of each `json` block: a tool's name, then its input, which may go over several lines.
fn examples() -> Vec<Vec<(String, Value)>> {
    let blocks = GUIDE.split("```json\n").skip(1).map(|rest| rest.split("```").next().unwrap());
    blocks
        .map(|block| {
            let mut calls = Vec::new();
            let mut rest = block.trim();
            while !rest.is_empty() {
                let (tool, input) = rest.split_once(' ').unwrap();
                let mut values = serde_json::Deserializer::from_str(input).into_iter::<Value>();
                let value = values.next().unwrap().unwrap_or_else(|error| panic!("{tool}: {error}"));
                calls.push((tool.to_owned(), value));
                rest = input[values.byte_offset()..].trim();
            }
            calls
        })
        .collect()
}

#[test]
fn the_start_of_the_guide_is_short() {
    let start = GUIDE.split_once("<!-- agent-start -->").unwrap().1.split_once("<!-- /agent-start -->").unwrap().0;
    let characters = start.trim().chars().count();
    assert!(characters <= START, "{characters} characters");
}

#[tokio::test(flavor = "multi_thread")]
async fn every_example_in_the_guide_runs_as_written() {
    let blocks = examples();
    assert_eq!(blocks.len(), 2);
    for calls in blocks {
        let dir = tempfile::tempdir().unwrap();
        let definition = KitDefinition::from_manifest_text(kition_visual::MANIFEST).unwrap();
        let program = PathBuf::from(env!("CARGO_BIN_EXE_kition-visual"));
        let kits = KitManager::new(Some(dir.path().to_path_buf()), vec![(definition, Some(program))]);
        for (tool, input) in calls {
            let answer = tools::call_as(&kits, &tool, &input, CallOptions::default(), "guide").await.unwrap_or_else(|| panic!("there is no {tool}"));
            let answer = answer.unwrap_or_else(|error| panic!("{tool}: {}", error.structured())).output;
            if tool == "visual_check" {
                assert_eq!(answer["diagnostics"], serde_json::json!([]), "{input}: {answer}");
            }
            if let Some(steps) = input["steps"].as_array() {
                assert_eq!(answer["completed"].as_array().map(Vec::len), Some(steps.len()), "{answer}");
            }
        }
        kits.shutdown().await;
    }
}
