//! What a command changes is what was named: Replace the match shown and no other, an agent's
//! replace every layer it names on whatever page, an agent's width the width alone
//! (regressions/issue-replace-shown-match, regressions/issue-replace-across-pages,
//! regressions/issue-width-alone).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::Origin;
use serde_json::{Value, json};

fn design() -> DesignDocument {
    DesignDocument::create("Design.kdesign", 400, 300).unwrap()
}

fn text(doc: &mut DesignDocument, words: &str, y: f64) -> Value {
    doc.execute("text.add", json!({ "text": words, "x": 10, "y": y })).unwrap()["id"].clone()
}

fn words(doc: &DesignDocument, id: &Value) -> String {
    doc.query("node", &json!({ "id": id })).unwrap()["characters"].as_str().unwrap().to_owned()
}

fn node(doc: &DesignDocument, id: &Value) -> kition_design_doc::Node {
    doc.session().ds().unwrap().doc.node(kition_design_doc::NodeId(id.as_u64().unwrap())).unwrap().clone()
}

fn agent(doc: &mut DesignDocument, command: &str, params: Value) -> Value {
    doc.execute_as(command, params, &Origin::agent("agent:test")).unwrap()
}

/// The bar finds layer names too and replaces words alone (its default), so the two commands
/// search apart: what Replace changes is still the match the person looks at.
#[test]
fn replace_changes_the_match_shown() {
    let mut doc = design();
    let (one, two) = (text(&mut doc, "Approved", 10.0), text(&mut doc, "Approved", 60.0));
    let find = json!({ "text": "Approved" });
    doc.execute("edit.find", find.clone()).unwrap();
    assert_eq!(doc.execute("edit.find", find.clone()).unwrap()["id"], two, "the second match is shown");
    let answer = doc.execute("edit.replace", json!({ "text": "Approved", "replacement": "Pending" })).unwrap();
    assert_eq!((words(&doc, &one), words(&doc, &two)), ("Approved".into(), "Pending".into()), "{answer}");
    assert_eq!(answer["id"], one, "the next match is shown: {answer}");
    // Replace again goes on from there.
    doc.execute("edit.replace", json!({ "text": "Approved", "replacement": "Pending" })).unwrap();
    assert_eq!(words(&doc, &one), "Pending");
}

#[test]
fn replace_leaves_a_match_it_does_not_replace_and_goes_on() {
    let mut doc = design();
    let frame = doc.execute("frame.add", json!({ "x": 0, "y": 400, "width": 50, "height": 50, "name": "Approved" })).unwrap()["id"].clone();
    let after = text(&mut doc, "Approved", 500.0);
    let shown = doc.execute("edit.find", json!({ "text": "Approved" })).unwrap();
    let shown = if shown["id"] == frame { shown } else { doc.execute("edit.find", json!({ "text": "Approved" })).unwrap() };
    assert_eq!(shown["id"], frame, "a layer's name is a match");
    let answer = doc.execute("edit.replace", json!({ "text": "Approved", "replacement": "Pending" })).unwrap();
    assert_eq!((node(&doc, &frame).name.as_str(), words(&doc, &after).as_str()), ("Approved", "Approved"), "{answer}");
    assert_eq!((&answer["id"], &answer["ids"]), (&after, &json!([])), "the next match is shown: {answer}");
}

#[test]
fn replace_with_no_match_shown_shows_one_first() {
    let mut doc = design();
    let one = text(&mut doc, "Approved", 10.0);
    let replace = json!({ "text": "Approved", "replacement": "Pending" });
    let answer = doc.execute("edit.replace", replace.clone()).unwrap();
    assert_eq!((words(&doc, &one).as_str(), &answer["id"]), ("Approved", &one), "{answer}");
    doc.execute("edit.replace", replace).unwrap();
    assert_eq!(words(&doc, &one), "Pending");
}

#[test]
fn an_agent_replaces_in_the_layers_it_names_on_every_page() {
    let mut doc = design();
    let first = doc.inspect().unwrap()["page"].clone();
    doc.execute("page.add", json!({ "name": "Second" })).unwrap();
    let pages = doc.inspect().unwrap()["pages"].as_array().unwrap().iter().map(|page| page["id"].clone()).collect::<Vec<_>>();
    let mut frames = Vec::new();
    let mut texts = Vec::new();
    for page in &pages {
        let frame =
            doc.execute("node.add", json!({ "kind": "frame", "parent": page, "x": 500, "y": 0, "width": 200, "height": 200 })).unwrap()["id"].clone();
        texts.push(doc.execute("node.add", json!({ "kind": "text", "parent": frame, "x": 0, "y": 0, "text": "Draft" })).unwrap()["id"].clone());
        frames.push(json!(format!("shape:{frame}")));
    }
    doc.execute("page.select", json!({ "id": first })).unwrap();
    let answer = agent(&mut doc, "edit.replace", json!({ "ids": frames, "text": "Draft", "replacement": "Final" }));
    let now: Vec<String> = texts.iter().map(|id| words(&doc, id)).collect();
    assert_eq!((now, answer["count"].clone()), (vec!["Final".to_owned(), "Final".to_owned()], json!(2)));
    assert_eq!(doc.inspect().unwrap()["page"], first, "the person's page stays");
}

#[test]
fn an_agents_width_alone_leaves_the_height_automatic() {
    let mut doc = design();
    let id = text(&mut doc, "Some words that wrap", 10.0);
    doc.execute("node.set", json!({ "id": id, "props": { "textAutoResize": "height" } })).unwrap();
    agent(&mut doc, "node.set", json!({ "ids": [format!("shape:{id}")], "props": { "frame": { "width": 60 } } }));
    let now = node(&doc, &id);
    let kition_design_doc::NodeKind::Text(kind) = &now.kind else { panic!("a text") };
    assert_eq!((now.width, kind.auto_resize), (60.0, kition_design_doc::TextAutoResize::Height));
    // More words make it taller, as before the width was set.
    doc.execute("node.set", json!({ "id": id, "props": { "characters": "Some words that wrap, and a good many more of them after those" } }))
        .unwrap();
    assert!(node(&doc, &id).height > now.height);
}

/// A box is turned about its centre: the place given is the unturned box's, also when the height
/// follows from the width.
#[test]
fn an_agents_width_alone_keeps_a_turned_text_in_place() {
    let mut doc = design();
    let id = text(&mut doc, "Some words that wrap", 10.0);
    let target = format!("shape:{id}");
    doc.execute("node.set", json!({ "id": id, "props": { "textAutoResize": "height" } })).unwrap();
    agent(&mut doc, "node.set", json!({ "ids": [target], "props": { "frame": { "x": 100, "y": 50, "rotation": 90 } } }));
    let answer = agent(&mut doc, "node.set", json!({ "ids": [target], "props": { "frame": { "x": 120, "width": 60 } } }));
    let now = node(&doc, &id);
    let centre = now.transform * kition_design_geom::Point::new(now.width / 2.0, now.height / 2.0);
    let (x, y) = (centre.x - now.width / 2.0, centre.y - now.height / 2.0);
    assert!((x - 120.0).abs() < 0.01 && (y - 50.0).abs() < 0.01, "at {x}, {y}: {answer}");
}
