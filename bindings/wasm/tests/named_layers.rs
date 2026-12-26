//! What a command changes is what was named: Replace the match shown and no other, an agent's
//! replace every layer it names on whatever page, an agent's width the width alone, one call of an
//! agent one step (regressions/issue-replace-shown-match, regressions/issue-replace-across-pages,
//! regressions/issue-width-alone).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::{Origin, UndoScope};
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

/// The match found is shown while it is selected: once the person selected something else, or
/// nothing, Replace shows a match first, as it does with none shown.
#[test]
fn replace_after_another_layer_was_selected_shows_one_first() {
    for command in ["select.set", "edit.deselectAll"] {
        let mut doc = design();
        let (one, two) = (text(&mut doc, "Approved", 10.0), text(&mut doc, "Approved", 60.0));
        let plain = doc.execute("shape.rectangle", json!({ "x": 200, "y": 10, "width": 20, "height": 20 })).unwrap()["id"].clone();
        for _ in 0..2 {
            doc.execute("edit.find", json!({ "text": "Approved" })).unwrap();
        }
        assert_eq!(doc.inspect().unwrap()["selection"], json!([two]));
        doc.execute(command, if command == "select.set" { json!({ "ids": [plain] }) } else { json!({}) }).unwrap();
        let replace = json!({ "text": "Approved", "replacement": "Pending" });
        let answer = doc.execute("edit.replace", replace.clone()).unwrap();
        assert_eq!((words(&doc, &one), words(&doc, &two)), ("Approved".into(), "Approved".into()), "{command}: {answer}");
        assert_eq!((&answer["id"], &answer["ids"]), (&one, &json!([])), "the first match is shown: {answer}");
        doc.execute("edit.replace", replace).unwrap();
        assert_eq!((words(&doc, &one), words(&doc, &two)), ("Pending".into(), "Approved".into()));
    }
}

/// In a shared design the lease is planned for the layer the command then changes.
#[test]
fn replace_leases_the_layer_whose_name_it_changes() {
    let mut doc = design();
    let mut frame =
        |y: f64| doc.execute("frame.add", json!({ "x": 0, "y": y, "width": 50, "height": 50, "name": "Approved" })).unwrap()["id"].clone();
    let (one, two) = (frame(400.0), frame(500.0));
    for shown in [&one, &two] {
        assert_eq!(&doc.execute("edit.find", json!({ "text": "Approved" })).unwrap()["id"], shown);
    }
    let params = json!({ "text": "Approved", "replacement": "Pending", "layerNames": true });
    let planned = doc.collaboration_scopes(&json!({ "command": "edit.replace", "params": params })).unwrap();
    assert_eq!(planned, doc.collaboration_scopes(&json!({ "ids": [two] })).unwrap());
    assert_ne!(planned, doc.collaboration_scopes(&json!({ "ids": [one] })).unwrap());
    doc.execute("edit.replace", params).unwrap();
    assert_eq!((node(&doc, &one).name.as_str(), node(&doc, &two).name.as_str()), ("Approved", "Pending"));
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

/// Such a replacement rests on the layers it names and on what is in them, not on the rest of their
/// pages: someone else's change elsewhere is no reason to refuse it.
#[test]
fn an_agents_replace_rests_on_the_layers_it_names() {
    let mut doc = design();
    text(&mut doc, "Draft", 10.0);
    doc.execute("page.add", json!({ "name": "Second" })).unwrap();
    let page = doc.inspect().unwrap()["page"].clone();
    let frame =
        doc.execute("node.add", json!({ "kind": "frame", "parent": page, "x": 500, "y": 0, "width": 200, "height": 200 })).unwrap()["id"].clone();
    let inside = doc.execute("node.add", json!({ "kind": "text", "parent": frame, "x": 0, "y": 0, "text": "Draft" })).unwrap()["id"].clone();
    let beside = doc.execute("node.add", json!({ "kind": "text", "parent": page, "x": 0, "y": 300, "text": "Draft" })).unwrap()["id"].clone();
    let rests_on = |ids: Value| {
        let params = json!({ "ids": ids, "text": "Draft", "replacement": "Final" });
        let under = KitDocument::under(&doc, "edit.replace", &params).unwrap().unwrap();
        let mut held: Vec<String> = under.premises.iter().map(|premise| premise.id.as_str().unwrap().to_owned()).collect();
        held.sort();
        held
    };
    let shape = |id: &Value| format!("shape:{id}");
    let mut named = vec![shape(&frame), shape(&inside)];
    named.sort();
    assert_eq!(rests_on(json!([shape(&frame)])), named);
    assert_eq!(rests_on(json!([shape(&beside)])), [shape(&beside)]);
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

/// A new outline is placed by its own coordinates, also when the box gives one side alone.
#[test]
fn an_agents_outline_with_one_side_is_where_its_coordinates_put_it() {
    let mut doc = design();
    let page = format!("page:{}", doc.inspect().unwrap()["page"]);
    let frame = json!({ "x": 0, "y": 0, "width": 20, "height": 20 });
    let id = agent(&mut doc, "node.add", json!({ "kind": "vector", "parent": page, "frame": frame }))["id"].clone();
    let props = json!({ "d": "M5 5 L15 5 L15 25 Z", "frame": { "x": 10, "y": 20, "width": 20 } });
    agent(&mut doc, "node.set", json!({ "ids": [id], "props": props }));
    let number: u64 = id.as_str().unwrap().strip_prefix("shape:").unwrap().parse().unwrap();
    let now = node(&doc, &json!(number));
    let at = now.transform.translation();
    assert_eq!((at.x, at.y, now.width, now.height), (15.0, 25.0, 20.0, 40.0));
}

/// One call is one step of the agent's, whole or not at all, however many layers it names and
/// however many steps the engine takes for it.
#[test]
fn an_agents_call_is_one_step_or_nothing() {
    let mut doc = design();
    let steps = |doc: &DesignDocument| doc.session().undo_depth_in(UndoScope::Agent).0;
    let id = text(&mut doc, "Some words that wrap", 10.0);
    let target = format!("shape:{id}");
    doc.execute("node.set", json!({ "id": id, "props": { "textAutoResize": "height" } })).unwrap();
    agent(&mut doc, "node.set", json!({ "ids": [target], "props": { "frame": { "x": 100, "y": 50, "rotation": 90 } } }));
    let before = node(&doc, &id);
    // Its height follows its width, and a turned box is then placed again.
    let taken = steps(&doc);
    agent(&mut doc, "node.set", json!({ "ids": [target], "props": { "frame": { "width": 60 } } }));
    assert_eq!((steps(&doc), node(&doc, &id).width), (taken + 1, 60.0));
    agent(&mut doc, "edit.undo", json!({ "scope": "agent" }));
    let back = node(&doc, &id);
    assert_eq!((back.width, back.height, back.transform), (before.width, before.height, before.transform));

    let page = format!("page:{}", doc.inspect().unwrap()["page"]);
    let mut add = |kind: &str| {
        let frame = json!({ "x": 500, "y": 0, "width": 20, "height": 20 });
        agent(&mut doc, "node.add", json!({ "kind": kind, "parent": page, "frame": frame }))["id"].clone()
    };
    let (drawn, plain) = (add("vector"), add("rectangle"));
    let taken = steps(&doc);
    agent(&mut doc, "node.set", json!({ "ids": [drawn, plain], "props": { "name": "Both" } }));
    assert_eq!(steps(&doc), taken + 1);
    // Refused at the second layer, and after the mirror: nothing of the call stays.
    let outline = "M0 0 L10 0 L10 10 Z";
    let state = doc.state_json().unwrap();
    for (ids, props) in
        [(json!([drawn, plain]), json!({ "d": outline })), (json!([drawn]), json!({ "d": outline, "frame": { "flipV": true, "width": 0 } }))]
    {
        doc.execute_as("node.set", json!({ "ids": ids, "props": props }), &Origin::agent("agent:test")).unwrap_err();
        assert_eq!((doc.state_json().unwrap(), steps(&doc)), (state.clone(), taken + 1), "{props}");
    }
}
