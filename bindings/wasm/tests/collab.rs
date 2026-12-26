//! Engine contract 2: the design as a KDM state (`docs/features/kdm.md`), through `DesignDocument`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::{Origin, UndoScope};
use kition_kit::session::model::{Exchange, ModelErrorCode};
use kition_kit::tools::{KitTools, PointerAction, PointerButton, ToolMods, ToolPointer};
use serde_json::{Value, json};

fn fixture() -> Vec<u8> {
    let mut doc = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
    doc.execute("shape.rectangle", json!({ "x": 40, "y": 40, "width": 120, "height": 80 })).unwrap();
    doc.save_file(None).unwrap()
}

fn layers(doc: &DesignDocument) -> u64 {
    doc.inspect().unwrap()["layers"].as_u64().unwrap()
}

fn rect(doc: &mut DesignDocument, x: f64) {
    doc.execute("shape.rectangle", json!({ "x": x, "y": 150, "width": 30, "height": 30 })).unwrap();
}

/// The agent's 20 px ellipse at (200, 150) on the first page, made the one way an agent makes a
/// layer (`node.add`).
fn agent_ellipse(doc: &mut DesignDocument, agent: &Origin) {
    let page = format!("page:{}", doc.inspect().unwrap()["pages"][0]["id"]);
    let params = json!({ "kind": "ellipse", "parent": page, "frame": { "x": 200, "y": 150, "width": 20, "height": 20 } });
    doc.execute_as("node.add", params, agent).unwrap();
}

#[test]
fn a_design_has_its_kdm_state_from_the_start() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    assert!(doc.has_kdm_state());
    assert!(doc.doc_id().is_some());
    let version = doc.version().unwrap();
    assert_eq!(doc.version().unwrap(), version, "asking makes no change");
    assert!(!doc.dirty(), "opening writes nothing the file lacks");
    rect(&mut doc, 200.0);
    assert_ne!(doc.version().unwrap(), version);
}

#[test]
fn the_kdesign_keeps_the_documents_identity() {
    let mut a = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let id = a.doc_id().unwrap();
    rect(&mut a, 200.0);
    let bytes = a.save_file(None).unwrap();
    a.mark_saved();
    let mut b = DesignDocument::open("Design.kdesign", &bytes).unwrap();
    assert_eq!(b.doc_id(), Some(id.clone()));
    // The same objects under the same ids (the file holds no version: it opens on a new line).
    assert_eq!(b.state_json().unwrap(), a.state_json().unwrap());
    assert!(!b.dirty());
    // A host's stored KDM state does not override the file's own.
    let other = DesignDocument::create("Other.kdesign", 100, 100).unwrap().snapshot_of();
    let c = DesignDocument::open_with_kdm_state("Design.kdesign", &bytes, &other, &[]).unwrap();
    assert_eq!(c.doc_id(), Some(id));
}

trait SnapshotOf {
    fn snapshot_of(self) -> Vec<u8>;
}

impl SnapshotOf for DesignDocument {
    fn snapshot_of(mut self) -> Vec<u8> {
        self.snapshot().unwrap()
    }
}

#[test]
fn a_kdm_state_opens_without_a_file_and_takes_changes_in_order() {
    let mut a = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    rect(&mut a, 200.0);
    let changes = a.export_changes(&[]).unwrap();
    let mut b = DesignDocument::open_with_kdm_state("Shared.kdesign", &[], &changes, &a.blobs().unwrap()).unwrap();
    assert_eq!(b.doc_id(), a.doc_id());
    assert_eq!(b.state_json().unwrap(), a.state_json().unwrap());
    assert!(DesignDocument::open("Shared.kdesign", &b.save_file(None).unwrap()).is_ok());
    assert!(DesignDocument::open_with_kdm_state("Shared.kdesign", &[], b"not a KDM state", &[]).is_err());

    // Edits on both sides, one after the other, each taken by the other side.
    rect(&mut a, 260.0);
    let vb = b.version().unwrap();
    let to_b = a.export_changes(&vb).unwrap();
    b.add_blobs(&a.blobs_since(&vb).unwrap()).unwrap();
    b.import_changes(&to_b).unwrap();
    b.execute("shape.ellipse", json!({ "x": 320, "y": 150, "width": 30, "height": 30 })).unwrap();
    let va = a.version().unwrap();
    let to_a = b.export_changes(&va).unwrap();
    a.import_changes(&to_a).unwrap();
    assert_eq!(a.state_json().unwrap(), b.state_json().unwrap());
    assert_eq!(layers(&a), layers(&b));
    let size = |d: &DesignDocument| (d.width(), d.height());
    assert_eq!(a.render(0.0, 0.0, 1.0, size(&a).0, size(&a).1).unwrap(), b.render(0.0, 0.0, 1.0, size(&b).0, size(&b).1).unwrap());
}

#[test]
fn a_stored_kdm_state_that_does_not_open_never_stops_the_file() {
    let bytes = fixture();
    for (snapshot, blobs) in [(&b"not a snapshot"[..], &[][..]), (&[][..], &[1u8, 2, 3][..])] {
        let doc = DesignDocument::open_with_kdm_state("Design.kdesign", &bytes, snapshot, blobs).unwrap();
        assert!(doc.has_kdm_state());
    }
    assert!(DesignDocument::open_with_kdm_state("Design.kdesign", b"not a design", b"not a snapshot", &[]).is_err());
}

#[test]
fn undo_and_redo_are_the_persons() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    assert!(!doc.can_undo());
    let before = layers(&doc);
    agent_ellipse(&mut doc, &Origin::agent("agent:test"));
    assert!(!doc.can_undo(), "the agent's step is not the person's to undo");
    assert!(!doc.undo().unwrap().0);
    rect(&mut doc, 300.0);
    assert!(doc.can_undo());
    assert!(doc.undo().unwrap().0);
    assert_eq!(layers(&doc), before + 1, "the person's undo kept the agent's ellipse");
    assert!(doc.redo().unwrap().0);
    // The agent's own undo, run as the agent, takes back its ellipse and keeps the rectangle.
    doc.execute_as("edit.undo", json!({}), &Origin::agent("agent:test")).unwrap();
    assert_eq!(layers(&doc), before + 1);
    assert!(doc.can_undo(), "the person's rectangle is still theirs to undo");
}

/// What the editor offers Undo and Redo by (`inspect()`'s `canUndo` and `canRedo`, engine rules E6 and
/// E14a): the person's own steps, and the anchors of a path the pen is drawing, which Undo takes back
/// one at a time before the path is a step.
#[test]
fn undo_is_offered_for_the_persons_steps_and_for_the_anchors_of_a_path_being_drawn() {
    let offered = |doc: &DesignDocument| {
        let shown = doc.inspect().unwrap();
        (shown["canUndo"].as_bool().unwrap(), shown["canRedo"].as_bool().unwrap())
    };
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let agent = Origin::agent("agent:test");
    agent_ellipse(&mut doc, &agent);
    assert_eq!(offered(&doc), (false, false), "the agent's step is not the person's");
    assert_eq!(doc.agent_inspect().unwrap()["canUndo"], false, "an agent reads the person's too");
    doc.execute_as("edit.undo", json!({}), &agent).unwrap();
    assert_eq!(offered(&doc), (false, false), "nor is what the agent took back");

    doc.select_tool("pen", 1.0).unwrap();
    for action in [PointerAction::Down, PointerAction::Up] {
        let at = ToolPointer {
            action,
            x: 1300.0,
            y: 1100.0,
            mods: ToolMods::default(),
            pressure: 1.0,
            zoom: 1.0,
            button: PointerButton::default(),
            clicks: 1,
        };
        doc.pointer(&at).unwrap();
    }
    assert_eq!(offered(&doc), (true, false), "an anchor is drawn, the history is empty");
    for (action, x) in [(PointerAction::Down, 1350.0), (PointerAction::Up, 1350.0)] {
        let at =
            ToolPointer { action, x, y: 1150.0, mods: ToolMods::default(), pressure: 1.0, zoom: 1.0, button: PointerButton::default(), clicks: 1 };
        doc.pointer(&at).unwrap();
    }
    assert!(doc.undo().unwrap().0);
    assert_eq!(offered(&doc), (true, true), "one anchor left, one to put back");
    assert!(doc.redo().unwrap().0);
    assert_eq!(offered(&doc), (true, false));
    assert!(doc.undo().unwrap().0 && doc.undo().unwrap().0);
    assert_eq!(offered(&doc), (false, false), "the path is gone with its last anchor");
}

#[test]
fn one_agent_undo_removes_the_text_layer_and_its_properties() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let before = layers(&doc);
    let agent = Origin::agent("agent:test");
    let page = format!("page:{}", doc.inspect().unwrap()["pages"][0]["id"]);
    rect(&mut doc, 300.0);
    let params = json!({
        "kind": "text", "parent": page, "frame": { "x": 500, "y": 100 },
        "props": { "name": "Agent note", "text": "Agent note" }
    });
    doc.execute_as("node.add", params, &agent).unwrap();
    assert_eq!(layers(&doc), before + 2);
    assert!(doc.undo().unwrap().0);
    assert_eq!(layers(&doc), before + 1);
    assert!(doc.inspect().unwrap()["tree"].as_array().unwrap().iter().any(|node| node["name"] == "Agent note"));
    doc.execute_as("edit.undo", json!({ "scope": "agent" }), &agent).unwrap();
    assert_eq!(layers(&doc), before);
    doc.execute_as("edit.redo", json!({ "scope": "agent" }), &agent).unwrap();
    assert_eq!(layers(&doc), before + 1);
    assert!(doc.inspect().unwrap()["tree"].as_array().unwrap().iter().any(|node| node["name"] == "Agent note"));
}

#[test]
fn rejected_node_properties_leave_no_layer_or_undo_step() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let before = layers(&doc);
    let version = doc.version().unwrap();
    let page = format!("page:{}", doc.inspect().unwrap()["pages"][0]["id"]);
    let params = json!({ "kind": "text", "parent": page, "frame": { "x": 10, "y": 20 }, "props": { "misspelled": true } });
    assert!(doc.execute_as("node.add", params, &Origin::agent("agent:test")).is_err());
    assert_eq!(layers(&doc), before);
    assert_eq!(doc.version().unwrap(), version);
    assert_eq!(doc.query("history", &json!({ "scope": "agent" })).unwrap()["undo"], json!([]));
}

/// After an undo and a new edit, each Undo takes back one edit and each Redo gives one again: the
/// step the new edit cleared is no part of an older one (regressions/issue-undo-after-new-edit).
#[test]
fn undo_after_a_new_edit_takes_back_one_edit_at_a_time() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let rect = the_rect(&doc);
    let start = x_of(&doc, &rect);
    for moved in [1.0, 2.0, 3.0] {
        set_x(&mut doc, &rect, start + moved);
    }
    assert!(doc.undo().unwrap().0);
    set_x(&mut doc, &rect, start + 9.0);
    for moved in [2.0, 1.0, 0.0] {
        assert!(doc.undo().unwrap().0);
        assert_eq!(x_of(&doc, &rect), start + moved);
    }
    assert!(!doc.can_undo());
    for moved in [1.0, 2.0, 9.0] {
        assert!(doc.redo().unwrap().0);
        assert_eq!(x_of(&doc, &rect), start + moved);
    }
    assert!(!doc.can_redo());
}

/// The KDM state keeps fewer steps than the engine's history: Undo is offered for those it can take
/// back and no longer, and an agent's older step is still the agent's to take back
/// (regressions/issue-undo-depth).
#[test]
fn undo_is_offered_as_long_as_it_changes_something() {
    const MOVES: u32 = 130;
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let agent = Origin::agent("agent:test");
    agent_ellipse(&mut doc, &agent);
    let shape = doc.session().doc().unwrap().nodes().find(|n| matches!(n.kind, kition_design_doc::NodeKind::Rectangle)).unwrap().id;
    let x = |doc: &DesignDocument| doc.session().doc().unwrap().world_bounds(shape).unwrap().x0;
    let start = x(&doc);
    for step in 1..=MOVES {
        doc.execute("node.set", json!({ "ids": [shape.0], "props": { "x": start + f64::from(step) } })).unwrap();
    }
    let end = start + f64::from(MOVES);
    assert_eq!(x(&doc), end);
    let mut undone = 0;
    while undone < MOVES && doc.can_undo() {
        undone += 1;
        assert!(doc.undo().unwrap().0);
        assert_eq!(x(&doc), end - f64::from(undone), "undo {undone} takes a move back");
    }
    assert_eq!((undone, x(&doc)), (100, start + 30.0), "the newest hundred moves, and the rest stay");
    assert!(!doc.undo().unwrap().0, "nothing is left");
    assert_eq!(x(&doc), start + 30.0);
    for back in 1..=undone {
        assert!(doc.redo().unwrap().0);
        assert_eq!(x(&doc), start + 30.0 + f64::from(back), "redo {back} gives a move again");
    }
    assert_eq!(x(&doc), end);
    assert!(!doc.can_redo());
    let before = layers(&doc);
    doc.execute_as("edit.undo", json!({ "scope": "agent" }), &agent).unwrap();
    assert_eq!((layers(&doc), x(&doc)), (before - 1, end));
}

/// One command of an agent's is one step to undo, whatever the engine does for it: a page added
/// before another, and layers moved, turned, scaled and mirrored at once
/// (regressions/issue-agent-one-step).
#[test]
fn a_command_of_an_agents_is_one_undo_step() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let agent = Origin::agent("agent:test");
    let pages = |doc: &DesignDocument| -> Vec<Value> {
        doc.inspect().unwrap()["pages"].as_array().unwrap().iter().map(|page| page["name"].clone()).collect()
    };
    let steps = |doc: &DesignDocument| doc.query("history", &json!({ "scope": "agent" })).unwrap()["undo"].as_array().unwrap().len();
    let undo = |doc: &mut DesignDocument, command: &str| doc.execute_as(command, json!({ "scope": "agent" }), &agent).unwrap();

    let old = pages(&doc);
    let first = format!("page:{}", doc.inspect().unwrap()["pages"][0]["id"]);
    doc.execute_as("page.add", json!({ "name": "Cover", "before": first }), &agent).unwrap();
    let new = [&[json!("Cover")][..], &old].concat();
    assert_eq!((pages(&doc), steps(&doc)), (new.clone(), 1));
    undo(&mut doc, "edit.undo");
    assert_eq!((pages(&doc), steps(&doc)), (old, 0));
    undo(&mut doc, "edit.redo");
    assert_eq!((pages(&doc), steps(&doc)), (new, 1));

    let layer = doc.session().doc().unwrap().nodes().find(|n| matches!(n.kind, kition_design_doc::NodeKind::Rectangle)).unwrap().id;
    let placed = |doc: &DesignDocument| doc.session().doc().unwrap().world_transform(layer).as_coeffs();
    let before = placed(&doc);
    let params = json!({ "ids": [format!("shape:{}", layer.0)], "dx": 30, "rotate": 30, "scale": 2, "flip": "vertical" });
    doc.execute_as("node.transform", params, &agent).unwrap();
    let after = placed(&doc);
    // Turned by 30 degrees clockwise and then mirrored top to bottom, twice the size, about a centre 30 to
    // the right.
    let (sin, cos) = 30f64.to_radians().sin_cos();
    let (width, height, centre) = (240.0, 160.0, (130.0, 80.0));
    let [a, b, c, d] = [cos, -sin, -sin, -cos];
    let expected = [a, b, c, d, centre.0 - (a * width + c * height) / 2.0, centre.1 - (b * width + d * height) / 2.0];
    assert!(after.iter().zip(expected).all(|(is, should)| (is - should).abs() < 1e-6), "{after:?}, not {expected:?}");
    let size = |doc: &DesignDocument| doc.session().doc().unwrap().node(layer).map(|node| (node.width, node.height)).unwrap();
    assert_eq!((size(&doc), steps(&doc)), ((width, height), 2));
    undo(&mut doc, "edit.undo");
    assert_eq!((placed(&doc), steps(&doc)), (before, 1));
    assert_eq!(size(&doc), (120.0, 80.0));
    undo(&mut doc, "edit.redo");
    assert_eq!((placed(&doc), steps(&doc)), (after, 2));
    assert_eq!(size(&doc), (width, height));
}

/// The same design as someone else has it open.
fn peer(doc: &mut DesignDocument) -> DesignDocument {
    DesignDocument::open_with_kdm_state("Design.kdesign", &[], &doc.snapshot().unwrap(), &doc.blobs().unwrap()).unwrap()
}

/// `to` takes in what `from` did since.
fn send(from: &mut DesignDocument, to: &mut DesignDocument) {
    let since = to.version().unwrap();
    to.import_changes(&from.export_changes(&since).unwrap()).unwrap();
}

/// The person's steps to undo and to redo.
fn history(doc: &DesignDocument) -> (usize, usize) {
    let history = doc.query("history", &json!({})).unwrap();
    (history["undo"].as_array().unwrap().len(), history["redo"].as_array().unwrap().len())
}

/// A saved design with rectangles at 10, 60 and 110, and someone else with it open.
fn three_rects() -> (DesignDocument, DesignDocument, [Value; 3]) {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let ids = [10.0, 60.0, 110.0].map(|x| new_id(&doc.execute("shape.rectangle", json!({ "x": x, "y": 150, "width": 30, "height": 30 })).unwrap()));
    let mut doc = DesignDocument::open("Design.kdesign", &doc.save_file(None).unwrap()).unwrap();
    let other = peer(&mut doc);
    (doc, other, ids)
}

/// A step whose layer someone else deleted has nothing left to take back: one Undo passes over it and
/// takes back the one under it, and the history holds what the KDM state holds from then on, so
/// that every further Undo and Redo is one step (regressions/issue-undo-of-a-gone-step).
#[test]
fn undo_passes_over_a_step_whose_layer_is_gone() {
    let (mut doc, mut other, [a, b, c]) = three_rects();
    for (id, x) in [(&a, 15.0), (&b, 65.0), (&c, 115.0)] {
        set_x(&mut doc, id, x);
    }
    assert_eq!(history(&doc), (3, 0));
    send(&mut doc, &mut other);
    other.execute("edit.delete", json!({ "ids": [c] })).unwrap();
    send(&mut other, &mut doc);
    assert!(!view(&doc).contains(node_id(&c)));

    let at = |doc: &DesignDocument| (x_of(doc, &a), x_of(doc, &b));
    assert_eq!((history(&doc), at(&doc)), ((3, 0), (15.0, 65.0)));
    for (step, held, places) in
        [("undo", (1, 1), (15.0, 60.0)), ("undo", (0, 2), (10.0, 60.0)), ("redo", (1, 1), (15.0, 60.0)), ("redo", (2, 0), (15.0, 65.0))]
    {
        let done = if step == "undo" { doc.undo() } else { doc.redo() };
        assert!(done.unwrap().0);
        assert_eq!((history(&doc), at(&doc)), (held, places), "{step}");
        assert_eq!((doc.can_undo(), doc.can_redo()), (held.0 > 0, held.1 > 0), "{step}");
    }
    assert!(!view(&doc).contains(node_id(&c)), "the deleted layer stays deleted");
    send(&mut doc, &mut other);
    assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap());
}

/// Of a step that moved two layers one is deleted by someone else: Undo takes the other one's move back
/// and stops there (regressions/issue-undo-of-a-gone-step).
#[test]
fn undo_of_a_step_partly_gone_leaves_the_one_under_it() {
    let (mut doc, mut other, [a, b, c]) = three_rects();
    set_x(&mut doc, &a, 15.0);
    doc.execute("transform.move", json!({ "ids": [b, c], "dx": 5, "dy": 0 })).unwrap();
    assert_eq!(history(&doc), (2, 0));
    send(&mut doc, &mut other);
    other.execute("edit.delete", json!({ "ids": [c] })).unwrap();
    send(&mut other, &mut doc);
    assert!(doc.undo().unwrap().0);
    assert_eq!((x_of(&doc, &a), x_of(&doc, &b), history(&doc)), (15.0, 60.0, (1, 1)));
    assert!(doc.redo().unwrap().0);
    assert_eq!((x_of(&doc, &a), x_of(&doc, &b), history(&doc)), (15.0, 65.0, (2, 0)));
    send(&mut doc, &mut other);
    assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap());
}

/// When nothing is left of any step, Undo says so, changes nothing and offers no Redo
/// (regressions/issue-undo-of-a-gone-step).
#[test]
fn undo_with_nothing_left_to_change_undoes_nothing() {
    let (mut doc, mut other, [a, ..]) = three_rects();
    set_x(&mut doc, &a, 15.0);
    send(&mut doc, &mut other);
    other.execute("edit.delete", json!({ "ids": [a] })).unwrap();
    send(&mut other, &mut doc);
    assert!(doc.can_undo());
    let (state, version) = (doc.state_json().unwrap(), doc.version().unwrap());
    assert!(!doc.undo().unwrap().0, "nothing was undone");
    assert_eq!((doc.state_json().unwrap(), doc.version().unwrap()), (state, version));
    assert_eq!((history(&doc), doc.can_undo(), doc.can_redo()), ((0, 0), false, false));
}

/// A whole newer state taken in ends the KDM state's histories: neither Undo nor Redo is offered for
/// steps nothing holds any more, and both begin again (regressions/issue-undo-of-a-gone-step).
#[test]
fn a_snapshot_taken_in_leaves_no_step_to_undo_or_redo() {
    let (mut doc, mut other, [a, b, _]) = three_rects();
    set_x(&mut doc, &a, 15.0);
    set_x(&mut doc, &a, 20.0);
    assert!(doc.undo().unwrap().0);
    assert_eq!((history(&doc), doc.can_undo(), doc.can_redo()), ((1, 1), true, true));
    send(&mut doc, &mut other);
    set_x(&mut other, &b, 90.0);
    doc.import_changes(&other.snapshot().unwrap()).unwrap();
    assert_eq!((x_of(&doc, &a), x_of(&doc, &b)), (15.0, 90.0));
    assert_eq!((history(&doc), doc.can_undo(), doc.can_redo()), ((0, 0), false, false));
    assert!(!doc.undo().unwrap().0 && !doc.redo().unwrap().0);

    set_x(&mut doc, &a, 30.0);
    assert!(doc.undo().unwrap().0);
    assert_eq!((x_of(&doc, &a), history(&doc)), (15.0, (0, 1)));
    assert!(doc.redo().unwrap().0);
    assert_eq!((x_of(&doc, &a), history(&doc)), (30.0, (1, 0)));
}

/// An interaction that changed something says so when it ends, also when the history already holds as
/// many steps as it keeps; one that changed nothing does not (regressions/issue-step-at-the-limit).
#[test]
fn an_interaction_is_a_step_with_a_full_history_too() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let rect = the_rect(&doc);
    for step in 1..=120 {
        set_x(&mut doc, &rect, 40.0 + f64::from(step));
    }
    assert!(doc.begin_interaction("Scrub").unwrap());
    set_x(&mut doc, &rect, 300.0);
    assert!(doc.commit_interaction().unwrap(), "a step was made");
    assert!(doc.begin_interaction("Scrub").unwrap());
    assert!(!doc.commit_interaction().unwrap(), "nothing changed");
    assert!(doc.undo().unwrap().0);
    assert_eq!(x_of(&doc, &rect), 160.0);
}

/// Changes carry no blobs: the bundles are empty, and a bundle with bytes is refused.
#[test]
fn the_blob_bundles_are_empty_and_bytes_are_refused() {
    let mut a = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    rect(&mut a, 200.0);
    assert!(a.blobs().unwrap().is_empty());
    assert!(a.blobs_since(&[]).unwrap().is_empty());
    assert!(a.add_blobs(&[]).is_ok());
    assert!(a.add_blobs(&[1, 2, 3]).is_err());
    assert!(DesignDocument::open_with_kdm_state("Design.kdesign", &[], &a.export_changes(&[]).unwrap(), &[1]).is_err());
}

/// An image is a reference to the host's asset: its change carries the reference, never the
/// bytes; the other KDM state asks for the bytes (`wantedAssets`) and is handed them (`addAsset`),
/// and the saved file holds no image bytes either.
#[test]
fn images_travel_as_asset_references() {
    let mut a = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let mut b = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &a.snapshot().unwrap(), &[]).unwrap();
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png);
    let hash = kition_design_format::image_hash(&png);
    let reference = format!("kition-asset:{hash}");
    let since = b.version().unwrap();
    a.execute("file.placeImage", json!({ "data": data, "x": 10, "y": 10 })).unwrap();
    assert_eq!(a.assets().unwrap(), json!([{ "asset": reference, "mime": "image/png", "size": png.len() }]));
    assert_eq!(a.asset_bytes(&reference), png, "the engine that placed it holds its bytes for the host");
    let changes = a.export_changes(&since).unwrap();
    assert!(String::from_utf8_lossy(&changes).contains(&reference), "the change names the asset");
    assert!(!changes.windows(png.len()).any(|w| w == png.as_slice()) && !String::from_utf8_lossy(&changes).contains(&data), "and carries no bytes");
    b.import_changes(&changes).unwrap();
    assert_eq!(a.state_json().unwrap(), b.state_json().unwrap());
    assert_eq!(b.wanted_assets(), std::slice::from_ref(&reference), "the other KDM state asks the host for the bytes");
    assert!(b.add_asset(&reference, b"not the image").is_err(), "bytes that do not hash to the reference are refused");
    assert!(b.add_asset(&reference, &png).unwrap(), "the design shows the image once its bytes arrive");
    assert!(b.wanted_assets().is_empty());
    let size = |d: &DesignDocument| (d.width(), d.height());
    assert_eq!(a.render(0.0, 0.0, 1.0, size(&a).0, size(&a).1).unwrap(), b.render(0.0, 0.0, 1.0, size(&b).0, size(&b).1).unwrap());
    let saved = b.save_file(None).unwrap();
    assert!(!saved.windows(16).any(|w| w == &png[png.len() - 16..]), "the file holds no image bytes");
    let mut reopened = DesignDocument::open("Design.kdesign", &saved).unwrap();
    assert_eq!(reopened.wanted_assets(), [reference], "a reopened design asks the host for its images");
}

#[test]
fn serves_the_object_model_over_its_change_exchange() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let mut exchange = Exchange::new();
    let described = exchange.describe(&mut doc).unwrap();
    assert_eq!(described["capability"], "KitObjectModel 1.0");
    assert_eq!(described["kit"], "kit.design");
    assert!(described["commands"].as_array().unwrap().iter().any(|c| c["id"] == "shape.rectangle"));

    let command = json!({ "ops": [{ "op": "command", "id": "shape.ellipse", "params": { "x": 10, "y": 10, "width": 20, "height": 20 } }] });
    assert_eq!(exchange.batch(&mut doc, &command, true).unwrap_err().code, ModelErrorCode::ReadOnly);
    let before = doc.version().unwrap();
    exchange.batch(&mut doc, &command, false).unwrap();
    assert_ne!(doc.version().unwrap(), before, "the command ran in the engine");

    let load = |exchange: &mut Exchange, doc: &mut DesignDocument, target: &str, field: &str| -> Value {
        let answer = exchange.batch(doc, &json!({ "ops": [], "load": [{ "target": target, "fields": [field] }] }), false).unwrap();
        answer["loaded"][0]["fields"][field].clone()
    };
    let nodes = load(&mut exchange, &mut doc, "root", "nodes");
    let page = nodes[0]["object"].as_str().unwrap().to_owned();
    let rename = json!({ "ops": [{ "op": "set", "target": page, "field": "name", "value": "Renamed by a script" }] });
    exchange.batch(&mut doc, &rename, false).unwrap();
    assert_eq!(doc.inspect().unwrap()["pages"][0]["name"], "Renamed by a script");
}

/// The `history` query and `inspect().undo` list one undo scope's steps (the person's
/// by default), as undo takes them; `scope: "agent"` lists the agent's.
#[test]
fn history_lists_one_scopes_steps() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let agent = Origin::agent("agent:test");
    rect(&mut doc, 200.0);
    agent_ellipse(&mut doc, &agent);
    let person = doc.query("history", &json!({})).unwrap();
    assert_eq!(person["undo"], json!(["Rectangle"]), "{person}");
    assert_eq!(doc.inspect().unwrap()["undo"], "Rectangle", "the person's next undo");
    let agents = doc.query("history", &json!({ "scope": "agent" })).unwrap();
    assert_eq!(agents["undo"], json!(["Ellipse"]), "{agents}");
    doc.execute_as("edit.undo", json!({}), &agent).unwrap();
    assert_eq!(doc.query("history", &json!({})).unwrap()["redo"], json!([]), "the agent's undone step is not the person's redo");
    assert_eq!(doc.query("history", &json!({ "scope": "agent" })).unwrap()["redo"], json!(["Ellipse"]));
    assert!(doc.query("history", &json!({ "scope": "everyone" })).unwrap_err().starts_with("invalid-params:"));
}

/// A minimal `.sketch` zip (one empty page) with `extra` entries beside it.
fn sketch(extra: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
    let o = zip::write::SimpleFileOptions::default();
    let entries: [(&str, Vec<u8>); 3] = [
        (
            "document.json",
            json!({ "_class": "document", "pages": [{ "_class": "MSJSONFileReference", "_ref": "pages/p1" }] }).to_string().into_bytes(),
        ),
        ("meta.json", json!({ "app": "com.bohemiancoding.sketch3", "appVersion": "70", "version": 125 }).to_string().into_bytes()),
        ("pages/p1.json", json!({ "_class": "page", "do_objectID": "p1", "name": "Page", "layers": [] }).to_string().into_bytes()),
    ];
    for (name, bytes) in entries.iter().map(|(n, b)| (*n, b.as_slice())).chain(extra.iter().copied()) {
        z.start_file(name, o).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
    out
}

/// Review #25b: only a design whose file really holds its KDM state opens with it; an import that
/// merely has a `content.json` (a forged `.sketch`) opens on the host's stored KDM state.
#[test]
fn only_a_files_own_kdm_state_overrides_the_stored_one() {
    let mut stored = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let (id, snapshot, blobs) = (stored.doc_id().unwrap(), stored.snapshot().unwrap(), stored.blobs().unwrap());
    let plain = sketch(&[]);
    let forged = sketch(&[("content.json", b"{\"kdm\":1,\"kit\":\"kit.design\"}")]);
    for bytes in [&plain, &forged] {
        let doc = DesignDocument::open_with_kdm_state("Shared.sketch", bytes, &snapshot, &blobs).unwrap();
        assert_eq!(doc.doc_id(), Some(id.clone()), "the stored KDM state is the design's");
    }
    // A .kdesign with KDM state entries that do not open falls back to the stored KDM state too.
    let mut damaged = Vec::new();
    {
        use std::io::{Read, Write};
        let mut source = zip::ZipArchive::new(std::io::Cursor::new(fixture())).unwrap();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut damaged));
        for i in 0..source.len() {
            let mut entry = source.by_index(i).unwrap();
            let name = entry.name().to_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let method = if name == "mimetype" { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default().compression_method(method)).unwrap();
            z.write_all(if name == "meta.json" { b"not json" } else { &bytes }).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = DesignDocument::open_with_kdm_state("Design.kdesign", &damaged, &snapshot, &blobs).unwrap();
    assert_eq!(doc.doc_id(), Some(id), "a damaged file KDM state gives way to the stored one");
}

/// The fixture's rectangle and where its left edge is on the canvas.
fn the_rect(doc: &DesignDocument) -> Value {
    let ds = doc.session().ds().unwrap();
    let id = ds.doc.nodes().find(|n| matches!(n.kind, kition_design_doc::NodeKind::Rectangle)).unwrap().id;
    json!(id)
}

fn x_of(doc: &DesignDocument, id: &Value) -> f64 {
    let ds = doc.session().ds().unwrap();
    ds.doc.world_bounds(node_id(id)).unwrap().x0
}

fn set_x(doc: &mut DesignDocument, id: &Value, x: f64) {
    doc.execute("node.set", json!({ "ids": [id], "props": { "x": x } })).unwrap();
}

/// An agent's `edit.undo` while the person scrubs takes back the agent's own step and
/// leaves the person's interaction open, with what it changed so far.
#[test]
fn an_agents_undo_leaves_the_persons_interaction_alone() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let agent = Origin::agent("agent:test");
    let rect = the_rect(&doc);
    let before = layers(&doc);
    agent_ellipse(&mut doc, &agent);
    assert!(doc.begin_interaction("Scrub").unwrap());
    set_x(&mut doc, &rect, 50.0);
    doc.execute_as("edit.undo", json!({}), &agent).unwrap();
    assert_eq!(layers(&doc), before, "the agent's ellipse is undone");
    assert_eq!(x_of(&doc, &rect), 50.0, "the person's scrub so far stays");
    assert_eq!(doc.inspect().unwrap()["interaction"], "Scrub", "and stays open");
    assert!(!doc.can_undo(), "nothing of the person's was recorded yet");
    set_x(&mut doc, &rect, 60.0);
    assert!(doc.commit_interaction().unwrap());
    assert_eq!(doc.query("history", &json!({})).unwrap()["undo"], json!(["Scrub"]));
    assert!(doc.undo().unwrap().0);
    assert_eq!(x_of(&doc, &rect), 40.0, "one step takes the whole scrub back");
    assert_eq!(layers(&doc), before);
}

/// An agent's edit while the person scrubs is its own step: it survives the person's
/// cancel, and the person's commit records only the person's changes.
#[test]
fn an_agents_edit_during_the_persons_interaction_is_its_own_step() {
    let agent = Origin::agent("agent:test");
    for cancel in [false, true] {
        let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
        let rect = the_rect(&doc);
        let before = layers(&doc);
        assert!(doc.begin_interaction("Scrub").unwrap());
        set_x(&mut doc, &rect, 50.0);
        agent_ellipse(&mut doc, &agent);
        assert_eq!(x_of(&doc, &rect), 50.0, "the scrub so far stays on screen");
        assert_eq!(doc.inspect().unwrap()["interaction"], "Scrub");
        set_x(&mut doc, &rect, 60.0);
        if cancel {
            assert!(doc.cancel_interaction().unwrap());
            assert_eq!(x_of(&doc, &rect), 40.0, "cancel puts back the person's start");
            assert_eq!(layers(&doc), before + 1, "and keeps the agent's ellipse");
            assert!(!doc.can_undo());
            continue;
        }
        assert!(doc.commit_interaction().unwrap());
        assert_eq!(doc.query("history", &json!({})).unwrap()["undo"], json!(["Scrub"]));
        assert_eq!(doc.query("history", &json!({ "scope": "agent" })).unwrap()["undo"], json!(["Ellipse"]));
        assert!(doc.undo().unwrap().0);
        assert_eq!(x_of(&doc, &rect), 40.0, "the person's undo takes back the scrub");
        assert_eq!(layers(&doc), before + 1, "and keeps the agent's ellipse");
        assert!(doc.redo().unwrap().0);
        doc.execute_as("edit.undo", json!({}), &agent).unwrap();
        assert_eq!(layers(&doc), before, "the agent's undo takes back its ellipse");
        assert_eq!(x_of(&doc, &rect), 60.0, "and keeps the scrub");
    }
}

/// A collaborator's change arriving while the person scrubs keeps the scrub one
/// interaction: one undo step, which cancel and undo take back whole, keeping the peer's change.
#[test]
fn a_peers_change_during_an_interaction_keeps_it_one_step() {
    for cancel in [false, true] {
        let mut a = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
        let mut b = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &a.snapshot().unwrap(), &a.blobs().unwrap()).unwrap();
        let target = the_rect(&a);
        let before = layers(&a);
        let since = a.version().unwrap();
        assert!(a.begin_interaction("Scrub").unwrap());
        set_x(&mut a, &target, 50.0);
        rect(&mut b, 300.0);
        let changes = b.export_changes(&since).unwrap();
        a.add_blobs(&b.blobs().unwrap()).unwrap();
        a.import_changes(&changes).unwrap();
        assert_eq!(layers(&a), before + 1, "the peer's rectangle arrived");
        assert_eq!(x_of(&a, &target), 50.0, "the scrub so far stays on screen");
        assert_eq!(a.inspect().unwrap()["interaction"], "Scrub", "the interaction is still open");
        assert!(!a.can_undo(), "nothing was recorded yet");
        set_x(&mut a, &target, 60.0);
        if cancel {
            assert!(a.cancel_interaction().unwrap());
            assert_eq!(x_of(&a, &target), 40.0);
            assert_eq!(layers(&a), before + 1, "cancel keeps the peer's change");
            assert!(!a.can_undo());
            continue;
        }
        assert!(a.commit_interaction().unwrap(), "the commit records the step");
        assert_eq!(a.query("history", &json!({})).unwrap()["undo"], json!(["Scrub"]), "one step");
        assert!(a.undo().unwrap().0);
        assert_eq!(x_of(&a, &target), 40.0);
        assert_eq!(layers(&a), before + 1, "undo keeps the peer's change");
    }
}

/// Review #25a: `edit.undo` inside a batch while an interaction is open abandons the
/// interaction (its snapshot comes back) before it undoes, so nothing of it hides in another step.
#[test]
fn an_undo_in_a_batch_abandons_the_open_interaction() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let rect = the_rect(&doc);
    set_x(&mut doc, &rect, 10.0);
    assert!(doc.begin_interaction("Scrub").unwrap());
    set_x(&mut doc, &rect, 50.0);
    doc.execute("command.batch", json!({ "commands": [{ "command": "edit.undo" }] })).unwrap();
    assert_eq!(x_of(&doc, &rect), 40.0, "the scrub is abandoned and the step before it undone");
    assert!(!doc.commit_interaction().unwrap(), "the interaction is gone");
    assert!(doc.undo().unwrap().0);
    assert_eq!(x_of(&doc, &rect), 10.0, "undoing the batch brings back the step, not the abandoned scrub");
}

/// `kdm_state/restore` (`restoreState`): a host's checkpoint snapshot written over the design as one
/// step of the person, which undo takes back; another document's snapshot is refused.
#[test]
fn a_checkpoints_snapshot_restores_as_one_undo_step() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let saved = doc.snapshot().unwrap();
    let before = layers(&doc);
    rect(&mut doc, 200.0);
    rect(&mut doc, 260.0);
    assert_eq!(layers(&doc), before + 2);
    let person = kition_design_engine::kdm::local_person();
    doc.restore_state(&saved, &person).unwrap();
    assert_eq!(layers(&doc), before, "the design the checkpoint holds");
    assert!(doc.undo().unwrap().0);
    assert_eq!(layers(&doc), before + 2, "one undo step takes the restore back");
    let other = DesignDocument::create("Other.kdesign", 100, 100).unwrap().snapshot_of();
    assert!(doc.restore_state(&other, &person).is_err(), "another document's snapshot");
    assert_eq!(layers(&doc), before + 2);
}

/// The design part of a canonical state: everything but the file name (`settings.name`) and the
/// comments, which a restore keeps.
fn design_part(state: &Value) -> Value {
    let mut state = state.clone();
    let objects = state["objects"].as_object_mut().unwrap();
    objects.retain(|_, object| object["$type"] != "CommentThread" && object["$type"] != "Comment");
    let root = objects.values_mut().find(|object| object["$type"] == "Design").unwrap().as_object_mut().unwrap();
    root.remove("comments");
    if let Some(settings) = root.get_mut("settings").and_then(Value::as_object_mut) {
        settings.remove("name");
    }
    state
}

/// The layer a command answered (`id`, else the first of `ids`).
fn new_id(answer: &Value) -> Value {
    answer.get("id").or_else(|| answer.get("ids").and_then(|ids| ids.get(0))).cloned().unwrap_or_else(|| panic!("no id in {answer}"))
}

fn node_id(id: &Value) -> kition_design_doc::NodeId {
    kition_design_engine::params::id_of(id).unwrap_or_else(|| panic!("not a layer id: {id}"))
}

fn view(doc: &DesignDocument) -> std::sync::Arc<kition_design_doc::Document> {
    doc.session().ds().unwrap().doc.clone()
}

/// A restore behaves one way however it is started: through the host (`restoreState`) as through
/// the kit's own "Restore this version" (`version.restore`), the design takes what the saved
/// version holds and the file name, what the file published and the comments stay (a comment on
/// a layer the version does not have stays where it was). It is one undo step: Undo gives back
/// the exact state and view before it, Redo the restored state. Restoring what the design already
/// holds changes nothing.
#[test]
fn a_restore_through_the_host_keeps_the_name_the_publication_and_the_comments() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let card = the_rect(&doc);
    doc.execute("component.add", json!({ "ids": [card] })).unwrap();
    doc.execute("file.rename", json!({ "name": "Shop" })).unwrap();
    let saved = doc.snapshot().unwrap();
    let then = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &saved, &doc.blobs().unwrap()).unwrap().state_json().unwrap();

    let added = doc.execute("shape.rectangle", json!({ "x": 200, "y": 150, "width": 30, "height": 30 })).unwrap();
    let added = new_id(&added);
    let thread = doc
        .execute(
            "comment.add",
            json!({ "anchor": { "ids": [added], "point": { "x": 10, "y": 10 } }, "body": "Is this box needed?", "author": "Sam" }),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    doc.execute("comment.reply", json!({ "id": thread, "body": "Yes", "author": "Ada" })).unwrap();
    doc.execute("file.rename", json!({ "name": "Shop v2" })).unwrap();
    doc.execute("library.publish", json!({})).unwrap();
    let published = view(&doc).published.clone();
    assert!(published.is_some());
    let (before, before_view) = (doc.state_json().unwrap(), view(&doc));

    let person = kition_design_engine::kdm::local_person();
    let damage = doc.restore_state(&saved, &person).unwrap();
    assert_ne!(serde_json::to_value(&damage).unwrap()["kind"], json!("none"), "{damage:?}");
    let d = view(&doc);
    assert!(!d.contains(node_id(&added)), "the design the version holds");
    assert_eq!(d.name, "Shop v2", "the file keeps its current name");
    assert_eq!(d.published, published, "what the file published stays");
    let comment = d.comment(thread).unwrap();
    assert_eq!((comment.first.text.as_str(), comment.replies.len(), comment.anchor), ("Is this box needed?", 1, None), "the comments stay");
    let restored = doc.state_json().unwrap();
    assert_eq!(design_part(&restored), design_part(&then), "everything else is what the version holds");

    assert!(doc.undo().unwrap().0);
    assert_eq!(doc.state_json().unwrap(), before, "one Undo gives back the exact state before");
    assert!(kition_design_kdm::same_content(&view(&doc), &before_view), "and the engine's own design");
    assert!(doc.redo().unwrap().0);
    assert_eq!(doc.state_json().unwrap(), restored, "Redo gives back the restored state");

    let steps = doc.query("history", &json!({})).unwrap();
    let damage = doc.restore_state(&saved, &person).unwrap();
    assert_eq!(serde_json::to_value(&damage).unwrap()["kind"], json!("none"), "the design already holds it");
    assert_eq!(doc.state_json().unwrap(), restored);
    assert_eq!(doc.query("history", &json!({})).unwrap(), steps, "no undo step");
}

/// `mergeChanges`: a draft (a KDM state of the design's taken from its snapshot) merges in as one
/// step of the person's Undo: the engine's design follows, an edit made here meanwhile stays, the
/// summary names what the merge did, and a refused merge changes nothing.
#[test]
fn a_draft_merges_in_as_one_undo_step_and_the_design_follows() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let base = doc.version().unwrap();
    let mut draft = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &doc.snapshot().unwrap(), &doc.blobs().unwrap()).unwrap();
    draft.execute("shape.ellipse", json!({ "x": 300, "y": 150, "width": 30, "height": 30 })).unwrap();
    let changes = draft.export_changes(&base).unwrap();
    doc.execute("file.rename", json!({ "name": "Meanwhile" })).unwrap();
    let before = layers(&doc);
    let person = kition_design_engine::kdm::local_person();
    let answer = doc.merge_changes(&changes, &person).unwrap();
    assert_ne!(answer["damage"], json!("none"), "{answer}");
    assert!(answer["summary"].is_object(), "{answer}");
    assert_eq!(layers(&doc), before + 1, "the engine's design follows the merge");
    assert_eq!(doc.session().ds().unwrap().doc.name, "Meanwhile", "the edit made here stays");
    assert!(doc.dirty());
    assert!(doc.undo().unwrap().0);
    assert_eq!(layers(&doc), before, "one undo takes the whole draft back");
    assert_eq!(doc.session().ds().unwrap().doc.name, "Meanwhile");
    assert!(doc.redo().unwrap().0);
    assert_eq!(layers(&doc), before + 1, "and redo brings it back");
    let at = doc.version().unwrap();
    assert!(doc.merge_changes(b"not changes", &person).is_err());
    assert_eq!(doc.version().unwrap(), at, "a refused merge changes nothing");
}

/// M12a: a draft an agent made (the host passes the agent's origin, kit-editor `draft/merge`)
/// merges in as one undo step of the person who accepts it, while the person added a rectangle
/// meanwhile (both sides added to the same layer tree: both are there). The KDM state and the
/// engine record it in the person's scope; the agent's Undo does not take it back; the person's
/// one Undo gives back the exact state and view before the merge, and Redo the merged ones.
#[test]
fn an_agents_draft_merges_as_one_undo_step_of_the_person_and_undoes_exactly() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let base = doc.version().unwrap();
    let mut draft = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &doc.snapshot().unwrap(), &doc.blobs().unwrap()).unwrap();
    let ellipse = new_id(&draft.execute("shape.ellipse", json!({ "x": 300, "y": 150, "width": 30, "height": 30 })).unwrap());
    let changes = draft.export_changes(&base).unwrap();
    let meanwhile = new_id(&doc.execute("shape.rectangle", json!({ "x": 200, "y": 150, "width": 30, "height": 30 })).unwrap());
    let (before, before_view) = (doc.state_json().unwrap(), view(&doc));
    let count = layers(&doc);

    let agent = Origin::agent("agent:drafter");
    let answer = doc.merge_changes(&changes, &agent).unwrap();
    assert_eq!(answer["damage"]["kind"], json!("full"), "{answer}");
    assert_eq!(layers(&doc), count + 1, "{answer}");
    for id in [&ellipse, &meanwhile] {
        assert!(view(&doc).contains(node_id(id)), "both sides' layers are there: {id}");
    }
    let (merged, merged_view) = (doc.state_json().unwrap(), view(&doc));
    let history = doc.query("history", &json!({})).unwrap();
    assert!(history["undo"].as_array().unwrap().contains(&json!("Merge draft")), "the person's step: {history}");
    assert_eq!(doc.query("history", &json!({ "scope": "agent" })).unwrap()["undo"], json!([]), "not the agent's");
    let kdm = doc.session().kdm().unwrap();
    assert!(kdm.can_undo_in(UndoScope::Person) && !kdm.can_undo_in(UndoScope::Agent), "the KDM state's history agrees");

    let _ = doc.execute_as("edit.undo", json!({}), &agent);
    assert_eq!(doc.state_json().unwrap(), merged, "the agent's Undo does not take the person's merge back");
    assert!(doc.undo().unwrap().0);
    assert_eq!(doc.state_json().unwrap(), before, "one Undo gives back the exact state before the merge");
    assert!(kition_design_kdm::same_content(&view(&doc), &before_view), "and the engine's own design");
    assert!(doc.redo().unwrap().0);
    assert_eq!(doc.state_json().unwrap(), merged, "Redo gives back the merged state");
    assert!(kition_design_kdm::same_content(&view(&doc), &merged_view));
}

/// A merge that changes nothing records nothing (kition-sdk data model 6.6 D9): the
/// person deletes a rectangle while an agent's draft deletes the same one (D7, D8: the same
/// change), so the merge, with the repair inside it, leaves the design as it was. It answers no
/// scope and no damage; the state, the version, the person's undo depth and the history's labels
/// stay; the person's next Undo is named by the deletion and takes it back exactly. (No draft of
/// the design is taken back whole by the repair alone: a draft that places into a layer, a thread
/// or a list the person deleted collides (D7, D8), and V9, V11 and V12 keep one of two copies by
/// object id, which changes the design when the person's sorts later.)
#[test]
fn a_merge_that_changes_nothing_records_no_step() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    rect(&mut doc, 200.0);
    let start = doc.state_json().unwrap();
    let base = doc.version().unwrap();
    let mut draft = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &doc.snapshot().unwrap(), &doc.blobs().unwrap()).unwrap();
    let card = the_rect(&draft);
    let agent = Origin::agent("agent:drafter");
    draft.execute_as("edit.delete", json!({ "ids": [format!("shape:{card}")] }), &agent).unwrap();
    let changes = draft.export_changes(&base).unwrap();

    doc.execute("edit.delete", json!({ "ids": [the_rect(&doc)] })).unwrap();
    let (deleted, deleted_view, version) = (doc.state_json().unwrap(), view(&doc), doc.version().unwrap());
    let history = doc.query("history", &json!({})).unwrap();
    let deletion = doc.inspect().unwrap()["undo"].clone();
    assert!(deletion.is_string() && deletion != json!("Merge draft"), "{deletion}");
    let depth = doc.session().kdm().unwrap().kdm_state().undo_depth(UndoScope::Person);

    let answer = doc.merge_changes(&changes, &agent).unwrap();
    assert_eq!(answer["scope"], Value::Null, "no step was recorded: {answer}");
    assert_eq!(answer["damage"]["kind"], json!("none"), "{answer}");
    assert_eq!(doc.state_json().unwrap(), deleted, "the merge changes nothing");
    assert!(kition_design_kdm::same_content(&view(&doc), &deleted_view), "nor the engine's own design");
    assert_eq!(doc.version().unwrap(), version, "no change is logged");
    assert_eq!(doc.session().kdm().unwrap().kdm_state().undo_depth(UndoScope::Person), depth, "the KDM state records no step");
    assert_eq!(doc.query("history", &json!({})).unwrap(), history, "nor does the engine's history");
    assert_eq!(doc.inspect().unwrap()["undo"], deletion, "the next undo is named by the deletion");

    assert!(doc.undo().unwrap().0);
    assert_eq!(doc.state_json().unwrap(), start, "the person's Undo takes back their deletion exactly");
    assert!(doc.redo().unwrap().0);
    assert_eq!(doc.state_json().unwrap(), deleted, "Redo deletes the rectangle again");
}

/// `compareChanges`: what a draft's merge would change, named before it runs; nothing changes.
#[test]
fn comparing_a_draft_changes_nothing_and_names_what_the_merge_does() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let base = doc.version().unwrap();
    let mut draft = DesignDocument::open_with_kdm_state("Design.kdesign", &[], &doc.snapshot().unwrap(), &doc.blobs().unwrap()).unwrap();
    draft.execute("shape.ellipse", json!({ "x": 300, "y": 150, "width": 30, "height": 30 })).unwrap();
    let changes = draft.export_changes(&base).unwrap();
    let state = doc.state_json().unwrap();
    let preview = doc.compare_changes(&changes).unwrap();
    assert_eq!(doc.version().unwrap(), base, "comparing changes nothing");
    assert_eq!(doc.state_json().unwrap(), state);
    let person = kition_design_engine::kdm::local_person();
    let merged = doc.merge_changes(&changes, &person).unwrap();
    assert_eq!(merged["summary"], preview, "the comparison named what the merge did: {merged}");
    assert!(doc.compare_changes(b"not changes").is_err());
}

/// `changesSince`: a receipt names what changed since a version, or why it cannot.
#[test]
fn changes_since_answers_a_receipt_or_why_not() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let since = doc.version().unwrap();
    rect(&mut doc, 200.0);
    let receipt = doc.changes_since(&since);
    assert!(receipt["changes"].is_object(), "{receipt}");
    let now = doc.version().unwrap();
    assert_ne!(receipt["changes"], doc.changes_since(&now)["changes"], "the edit is in the receipt: {receipt}");
    let other = DesignDocument::open("Design.kdesign", &fixture()).unwrap().version().unwrap();
    let refused = doc.changes_since(&other);
    assert!(refused["changes"].is_null() && refused["unavailable"].is_string(), "{refused}");
}

/// `modelReply`: an agent's reply names objects by their tool ids; text that holds an id stays.
#[test]
fn a_reply_names_objects_by_their_tool_ids() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let state = doc.state_json().unwrap();
    let node = state["objects"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, object)| object["$type"] == "Node")
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| panic!("a layer object: {state}"));
    let shown: Value =
        serde_json::from_str(&doc.model_reply(&json!({ "target": node, "note": format!("about {node}") }).to_string()).unwrap()).unwrap();
    assert_ne!(shown["target"], json!(node), "the layer is named by its tool id: {shown}");
    assert!(shown["target"].is_string() || shown["target"].is_number(), "{shown}");
    assert_eq!(shown["note"], json!(format!("about {node}")), "text that holds an id stays");
    assert!(doc.model_reply("not json").is_err());
}

/// `modelReply` reads only what a reply names: in a design of many layers, a reply naming one
/// gives the same tool id as the whole document's table, and a reply naming none comes back as
/// it is.
#[test]
fn a_reply_naming_one_layer_of_many_gives_its_tool_id() {
    let mut doc = DesignDocument::create("Many.kdesign", 4000, 400).unwrap();
    for i in 0..120 {
        rect(&mut doc, f64::from(i) * 32.0);
    }
    let state = doc.state_json().unwrap();
    let nodes: Vec<String> =
        state["objects"].as_object().unwrap().iter().filter(|(_, object)| object["$type"] == "Node").map(|(id, _)| id.clone()).collect();
    assert!(nodes.len() > 120, "{}", nodes.len());
    let one = nodes[nodes.len() / 2].clone();
    let reply = json!({ "target": one, "list": [one] });
    let shown: Value = serde_json::from_str(&doc.model_reply(&reply.to_string()).unwrap()).unwrap();
    let full = kition_kit::kdm::tool_ids::ToolIds::of_kdm_state(doc.session().kdm().unwrap().kdm_state());
    assert_eq!(shown, full.show_json(&reply), "the same ids as the whole document's table");
    assert_ne!(shown["target"], json!(one), "{shown}");
    let none = json!({ "note": "no layer named here", "count": 3, "rows": [{ "name": "Rectangle" }] });
    let back: Value = serde_json::from_str(&doc.model_reply(&none.to_string()).unwrap()).unwrap();
    assert_eq!(back, none, "a reply naming no object comes back as it is");
}

/// `modelDescribe` and `modelBatch` as the editor's worker calls them: the object model, and a
/// batch that runs in the engine; a batch that is not JSON is refused with the error's JSON.
#[test]
fn the_object_model_members_describe_and_run_a_batch() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let described = doc.model_describe().unwrap();
    assert_eq!(described["capability"], "KitObjectModel 1.0");
    assert_eq!(described["kit"], "kit.design");
    let before = layers(&doc);
    let request = json!({ "ops": [{ "op": "command", "id": "shape.ellipse", "params": { "x": 10, "y": 10, "width": 20, "height": 20 } }] });
    doc.model_batch(&request.to_string()).unwrap();
    assert_eq!(layers(&doc), before + 1, "the batch ran in the engine");
    let refused = doc.model_batch("not json").unwrap_err();
    assert!(refused.contains("invalid-op"), "{refused}");
}

/// A commenter's thread lives in the stored KDM state alone (a read-only document's file is never
/// written, Kit UI protocol UI-R7): opened again with the `.kdesign` unchanged since
/// (`fileUnchanged`), the KDM state's threads stay and the design opens clean; with a file changed
/// since, the file wins, its comments with it.
#[test]
fn a_commenters_thread_in_the_stored_kdm_state_stays_while_the_file_is_unchanged() {
    let mut doc = DesignDocument::open("Design.kdesign", &fixture()).unwrap();
    let card = the_rect(&doc);
    let thread = |doc: &mut DesignDocument, body: &str| {
        doc.execute("comment.add", json!({ "anchor": { "ids": [card], "point": { "x": 10, "y": 10 } }, "body": body })).unwrap()["id"]
            .as_u64()
            .unwrap()
    };
    let ours = thread(&mut doc, "In the file");
    let bytes = doc.save_file(None).unwrap();
    let mut commenter = DesignDocument::open("Design.kdesign", &bytes).unwrap();
    let theirs = thread(&mut commenter, "Can it wait?");
    let snapshot = commenter.snapshot().unwrap();
    let text = |doc: &DesignDocument, id: u64| view(doc).comment(id).map(|comment| comment.first.text.clone());

    let kept = DesignDocument::open_with_kdm_state_keeping("Design.kdesign", &bytes, &snapshot, &[], true).unwrap();
    assert_eq!(text(&kept, ours).as_deref(), Some("In the file"));
    assert_eq!(text(&kept, theirs).as_deref(), Some("Can it wait?"));
    assert!(!kept.dirty(), "the file is unchanged: nothing to save");

    let file_wins = DesignDocument::open_with_kdm_state_keeping("Design.kdesign", &bytes, &snapshot, &[], false).unwrap();
    assert_eq!(text(&file_wins, ours).as_deref(), Some("In the file"));
    assert_eq!(text(&file_wins, theirs), None);
}
