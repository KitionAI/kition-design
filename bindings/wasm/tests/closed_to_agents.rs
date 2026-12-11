//! Every command and parameter `kit.json` keeps for the person (`agent.editorOnly`) is refused to
//! an agent, and the refusal names the way an agent does it, the entry's text (agent-interface
//! standard section 4, "closed commands"); the design is as it was.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::Origin;
use serde_json::{Map, Value, json};

/// The agent's check is an allow-list (agent-interface standard section 4): every command of the
/// person's catalogue is in exactly one of the agent's set (the kept commands and the shared ones,
/// `DesignDocument::offered_to_agents`) or `agent.editorOnly`, and the agent's catalogue
/// (`commands`) lists every command of the agent's set.
#[test]
fn every_command_is_the_agents_or_the_persons_exactly_once() {
    let manifest: Value = serde_json::from_str(include_str!("../../../kit.json")).unwrap();
    let closed = manifest["agent"]["editorOnly"].as_object().unwrap();
    let doc = DesignDocument::create("Closed.kdesign", 400, 300).unwrap();
    let listed: std::collections::BTreeSet<String> = doc.commands().into_iter().map(|c| c.id).collect();
    let persons: std::collections::BTreeSet<String> = doc.editor_commands().into_iter().map(|c| c.id).collect();
    let mut wrong = Vec::new();
    for id in &persons {
        match (DesignDocument::offered_to_agents(id), closed.contains_key(id)) {
            (true, true) => wrong.push(format!("{id}: offered to agents and in agent.editorOnly")),
            (false, false) => wrong.push(format!("{id}: neither offered to agents nor in agent.editorOnly")),
            (true, false) if !listed.contains(id) => wrong.push(format!("{id}: offered to agents but not in design_commands")),
            _ => {}
        }
    }
    wrong.extend(
        closed.keys().filter(|entry| !entry.contains('#') && !persons.contains(*entry)).map(|id| format!("{id}: in agent.editorOnly but no command")),
    );
    assert!(wrong.is_empty(), "{} commands:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_closed_command_and_parameter_is_refused_naming_the_kept_way() {
    let manifest: Value = serde_json::from_str(include_str!("../../../kit.json")).unwrap();
    let closed = manifest["agent"]["editorOnly"].as_object().unwrap();
    assert!(!closed.is_empty());
    let mut doc = DesignDocument::create("Closed.kdesign", 400, 300).unwrap();
    let agent = Origin::agent("agent:test");
    let revision = doc.revision();
    let mut wrong = Vec::new();
    for (entry, kept) in closed {
        let kept = kept.as_str().unwrap();
        let (command, params) = match entry.split_once('#') {
            Some((command, param)) => (command, Value::Object(Map::from_iter([(param.to_owned(), json!(1))]))),
            None => (entry.as_str(), json!({})),
        };
        match doc.execute_as(command, params, &agent) {
            Ok(answer) => wrong.push(format!("{entry}: ran, answering {answer}")),
            Err(error) if !error.contains(kept) => wrong.push(format!("{entry}: {error:?} does not name {kept:?}")),
            Err(_) => {}
        }
    }
    assert!(wrong.is_empty(), "{} entries:\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(doc.revision(), revision, "a refused call leaves the design as it was");
}
