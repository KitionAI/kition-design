//! The KDM bridge ([`crate::kdm`]): commands become transactions, undo works per scope, another
//! session takes the changes in order, and a `.kdesign` carries its KDM state's content.

use super::*;
use kition_design_kdm::kition_kit::kdm::live_port::LiveRequest;
use kition_design_kdm::kition_kit::kdm::{Origin, UndoScope, Version};

fn session() -> Session {
    let mut s = Session::new();
    s.enable_kdm();
    s
}

fn rect(s: &mut Session, x: f64, name: &str) -> NodeId {
    let v = s.execute("shape.rectangle", &json!({ "x": x, "y": 0, "width": 40, "height": 30 })).unwrap();
    let id: NodeId = v["id"].as_u64().map(NodeId).or_else(|| v["ids"][0].as_u64().map(NodeId)).unwrap_or_else(|| s.selection()[0]);
    s.execute("object.rename", &json!({ "ids": [id.0], "name": name })).unwrap();
    id
}

fn view_matches(s: &mut Session) {
    let ds = s.ds().unwrap();
    let kdm = ds.kdm().unwrap();
    let (read, _) = kition_design_kdm::read_document(kdm.kdm_state(), kdm.blobs()).unwrap();
    assert!(kition_design_kdm::same_content(&read, &ds.doc), "the view differs from the KDM state");
}

fn peer(s: &mut Session) -> Session {
    let snapshot = s.snapshot().unwrap();
    // The image bytes are the host's assets: the peer is handed the session's.
    let blobs = kition_design_kdm::blobs_of(&s.ds().unwrap().doc);
    let mut b = Session::empty();
    b.enable_kdm();
    b.open_snapshot(&snapshot, blobs).unwrap();
    b
}

/// `from`'s changes taken into `to`, which has every change before them (one line of changes).
fn relay(from: &mut Session, to: &mut Session) {
    let since = to.version().unwrap();
    let changes = from.export_changes(&since).unwrap();
    to.import_changes(&changes).unwrap();
}

#[test]
fn commands_reach_the_kdm_state_and_undo_follows_it() {
    let mut s = session();
    let before = s.version().unwrap();
    let id = rect(&mut s, 10.0, "One");
    assert_ne!(s.version().unwrap(), before);
    view_matches(&mut s);
    assert!(s.undo().unwrap());
    assert!(s.undo().unwrap());
    assert!(s.doc().unwrap().node(id).is_none());
    view_matches(&mut s);
    assert!(s.redo().unwrap());
    assert!(s.doc().unwrap().node(id).is_some());
    view_matches(&mut s);
}

#[test]
fn the_agents_undo_takes_back_only_its_own_steps() {
    let mut s = session();
    let mine = rect(&mut s, 0.0, "Mine");
    let agent = Origin::agent("agent:test");
    let v = s.execute_as("shape.ellipse", &json!({ "x": 100, "y": 0, "width": 20, "height": 20 }), &agent).unwrap();
    let theirs = s.selection()[0];
    let _ = v;
    // The person edits after the agent.
    s.execute("object.rename", &json!({ "ids": [mine.0], "name": "Mine, renamed" })).unwrap();
    assert_eq!(s.undo_depth_in(UndoScope::Agent).0, 1);

    // The agent's undo removes its ellipse and keeps the person's later rename.
    s.execute("edit.undo", &json!({ "scope": "agent" })).unwrap();
    assert!(s.doc().unwrap().node(theirs).is_none());
    assert_eq!(s.doc().unwrap().node(mine).unwrap().name, "Mine, renamed");
    view_matches(&mut s);

    // The person's undo takes back the rename, not the agent's work.
    s.execute("edit.redo", &json!({ "scope": "agent" })).unwrap();
    assert!(s.doc().unwrap().node(theirs).is_some());
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().node(mine).unwrap().name, "Mine");
    assert!(s.doc().unwrap().node(theirs).is_some(), "the person's undo kept the agent's ellipse");
    view_matches(&mut s);

    // An undo run as the agent is the agent's.
    s.execute_as("edit.undo", &json!({}), &agent).unwrap();
    assert!(s.doc().unwrap().node(theirs).is_none());
    assert!(s.execute("edit.undo", &json!({ "scope": "robot" })).is_err());
}

#[test]
fn two_sessions_on_one_line_keep_each_others_edits() {
    let mut a = session();
    let one = rect(&mut a, 0.0, "One");
    let mut b = peer(&mut a);
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
    let two = rect(&mut a, 200.0, "Two");
    relay(&mut a, &mut b);
    b.execute("object.rename", &json!({ "ids": [one.0], "name": "From B" })).unwrap();
    let three = rect(&mut b, 400.0, "Three");
    relay(&mut b, &mut a);
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
    for s in [&mut a, &mut b] {
        let doc = s.doc().unwrap();
        assert_eq!(doc.node(one).unwrap().name, "From B");
        assert!(doc.node(two).is_some() && doc.node(three).is_some());
        assert_ne!(two, three, "each session makes ids in its own space");
        view_matches(s);
    }
    // B's undo of its rectangle keeps A's.
    assert!(b.undo().unwrap());
    assert!(b.undo().unwrap());
    relay(&mut b, &mut a);
    assert!(a.doc().unwrap().node(three).is_none());
    assert!(a.doc().unwrap().node(two).is_some());
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
}

/// What `from` did since the last change, as the host orders it: change `seq`, taken in by `to`.
fn relay_in_order(seq: u64, from: &mut Session, to: &mut Session) {
    let export = |ticket: &[u8]| from.export_changes(&Version::decode(ticket).unwrap()).map_err(|error| error.to_string());
    let changes = LiveRequest::Export.through(export, str::to_owned).unwrap();
    to.import_live(LiveRequest::Receive(seq, changes.clone(), None)).unwrap();
    from.import_live(LiveRequest::Accept(seq, changes)).unwrap();
}

/// The selected letters stay selected, in the direction they were, when someone else writes right
/// before them, also while an input method composes over them, and in a design that several people
/// have open, where every letter goes to the others at once. A caret alone goes behind what is written at
/// it (regressions/issue-selection-while-typing).
#[test]
fn a_selection_in_the_text_being_typed_holds_to_its_letters() {
    for (live, composing, anchor, caret) in
        [(false, false, 1, 2), (false, true, 2, 1), (true, false, 1, 2), (true, true, 1, 2), (true, true, 2, 1), (true, false, 1, 1)]
    {
        let case = format!("live {live}, composing {composing}, from {anchor} to {caret}");
        let mut a = session();
        a.execute("text.add", &json!({ "text": "ab", "x": 0, "y": 0 })).unwrap();
        let id = a.selection()[0];
        let mut b = peer(&mut a);
        if live {
            for s in [&mut a, &mut b] {
                s.import_live(LiveRequest::Start(1)).unwrap();
            }
        }
        let shown = |s: &Session| s.doc().unwrap().node(id).unwrap().kind.text().unwrap().characters.clone();
        let selected = |s: &Session| s.ds().unwrap().text_edit.as_ref().map(|edit| (edit.anchor, edit.caret));
        textedit::begin(&mut a, id, Some(anchor), false).unwrap();
        textedit::set_caret(&mut a, caret, true).unwrap();
        if composing {
            textedit::preedit(&mut a, "zi", None).unwrap();
        }
        b.execute("node.set", &json!({ "ids": [id.0], "props": { "characters": "aXb" } })).unwrap();
        if live {
            relay_in_order(2, &mut b, &mut a);
        } else {
            relay(&mut b, &mut a);
        }
        assert_eq!((shown(&a).as_str(), selected(&a)), ("aXb", Some((anchor + 1, caret + 1))), "{case}");
        let composed = a.ds().unwrap().text_edit.as_ref().and_then(|edit| edit.preedit.as_ref()).map(|preedit| preedit.text.clone());
        assert_eq!(composed.as_deref(), composing.then_some("zi"), "{case}");
        textedit::insert(&mut a, "Z").unwrap();
        assert_eq!(shown(&a), if anchor == caret { "aXZb" } else { "aXZ" }, "{case}: over what was selected, and nothing else");
        textedit::end(&mut a).unwrap();
        view_matches(&mut a);
    }
}

/// The file of `s`'s document as a host saves it.
/// A size tried on in a gesture that is still held does not put back the words the other person
/// wrote in the text meanwhile (regressions/issue-peer-change-of-typed-text).
#[test]
fn a_gesture_on_a_text_someone_else_writes_in_keeps_both() {
    let mut a = session();
    a.execute("text.add", &json!({ "text": "one", "x": 0, "y": 0 })).unwrap();
    let id = a.selection()[0];
    let before = a.doc().unwrap().node(id).unwrap().kind.text().unwrap().style.font_size;
    let mut b = peer(&mut a);
    a.begin_interaction("Size").unwrap();
    a.execute("text.style", &json!({ "ids": [id.0], "fontSize": 40 })).unwrap();
    b.execute("node.set", &json!({ "ids": [id.0], "props": { "characters": "one more" } })).unwrap();
    relay(&mut b, &mut a);
    let shows = |s: &Session| {
        let node = s.doc().unwrap().node(id).unwrap().clone();
        let text = node.kind.text().unwrap();
        (text.characters.clone(), text.style.font_size, text.runs.len(), kition_design_text::auto_size(&node), node.width)
    };
    let (characters, size, runs, fit, width) = shows(&a);
    assert_eq!((characters.as_str(), size, runs), ("one more", 40.0, 0));
    assert!((fit.unwrap().0 - width).abs() < 1e-6, "the box is that of the text of both");
    a.commit_interaction().unwrap();
    relay(&mut a, &mut b);
    assert_eq!((shows(&b).0.as_str(), shows(&b).1), ("one more", 40.0));
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
    a.undo().unwrap();
    assert_eq!((shows(&a).0.as_str(), shows(&a).1), ("one more", before), "the size alone");
    view_matches(&mut a);
}

fn file_bytes(s: &mut Session) -> Vec<u8> {
    cmd::file::file_bytes(s.ds().unwrap()).unwrap()
}

#[test]
fn a_kdesign_carries_its_kdm_states_content() {
    let mut s = session();
    rect(&mut s, 0.0, "Saved");
    let id = s.doc_id().unwrap();
    let bytes = file_bytes(&mut s);
    s.ds_mut().unwrap().mark_saved();
    let state = s.state_hash().unwrap();

    let mut t = Session::empty();
    t.enable_kdm();
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
    // Opened under its own name (another name renames the document, an import of one change).
    t.execute("file.open", &json!({ "name": "Untitled.kdesign", "data": data })).unwrap();
    assert_eq!(t.doc_id(), Some(id.clone()), "the file's KDM state keeps the document's identity");
    assert_eq!(t.state_hash().unwrap(), state, "the same objects under the same ids");
    view_matches(&mut t);

    // A second save holds the content as it is now, and still no history.
    rect(&mut s, 100.0, "Later");
    let again = file_bytes(&mut s);
    let loaded = kition_design_format::load_with_kdm_state(&again).unwrap();
    let names: Vec<&str> = loaded.kdm_state.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, [kition_design_kdm::file::META, kition_design_kdm::file::CONTENT]);
    assert!(loaded.doc.nodes().any(|n| n.name == "Later"));
    let _ = Version::empty();
}

#[test]
fn the_examples_round_trip_through_a_kdm_state() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("kdesign") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let mut s = Session::empty();
        s.enable_kdm();
        let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
        s.execute("file.open", &json!({ "name": "x.kdesign", "data": data })).unwrap();
        assert!(s.kdm().is_some(), "{} got no KDM state", path.display());
        view_matches(&mut s);
        let mut b = peer(&mut s);
        assert_eq!(s.state_hash().unwrap(), b.state_hash().unwrap(), "{}", path.display());
        assert!(kition_design_kdm::same_content(b.doc().unwrap(), s.doc().unwrap()), "{}: a peer reads another document", path.display());
    }
}

/// The guides of `owner` as `(vertical, offset)`.
fn guides_of(s: &Session, owner: NodeId) -> Vec<(bool, f64)> {
    s.doc().unwrap().node(owner).unwrap().guides().iter().map(|g| (g.vertical, g.offset)).collect()
}

/// Undoing a ruler guide's move through the KDM state puts it back where it was, a page's guide as
/// a frame's (regressions/issue-hand-page-guide-undo: a page guide moved and undone was gone).
#[test]
fn undoing_a_guide_move_through_the_kdm_state_puts_it_back() {
    let mut s = session();
    let f = s.execute("frame.add", &json!({ "x": 0, "y": 0, "width": 400, "height": 300 })).unwrap();
    let f = NodeId(f["id"].as_u64().unwrap());
    let page = s.page().unwrap();
    for frame in [None, Some(f)] {
        let at = |mut p: Value| {
            if let Some(f) = frame {
                p["frame"] = json!(f.0);
            }
            p
        };
        let owner = frame.unwrap_or(page);
        let before = guides_of(&s, owner);
        s.execute("guide.add", &at(json!({ "vertical": true, "offset": 70 }))).unwrap();
        let index = guides_of(&s, owner).len() - 1;
        s.execute("guide.move", &at(json!({ "index": index, "offset": 90 }))).unwrap();
        let mut moved = before.clone();
        moved.push((true, 90.0));
        assert_eq!(guides_of(&s, owner), moved, "{frame:?}: moved");
        view_matches(&mut s);
        s.execute("edit.undo", &json!({})).unwrap();
        let mut added = before.clone();
        added.push((true, 70.0));
        assert_eq!(guides_of(&s, owner), added, "{frame:?}: the undo puts it back at 70");
        view_matches(&mut s);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(guides_of(&s, owner), before, "{frame:?}: the add's undo takes it away");
        s.execute("edit.redo", &json!({})).unwrap();
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(guides_of(&s, owner), moved, "{frame:?}: redone");
        view_matches(&mut s);
    }
    // The file keeps the page's guide on the page, as it keeps the frame's on the frame.
    let (page_guides, frame_guides) = (guides_of(&s, page), guides_of(&s, f));
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, file_bytes(&mut s));
    let mut t = Session::empty();
    t.enable_kdm();
    t.execute("file.open", &json!({ "name": "Untitled.kdesign", "data": data })).unwrap();
    assert_eq!(guides_of(&t, page), page_guides, "the page's guides after a save and an open");
    assert_eq!(guides_of(&t, f), frame_guides, "the frame's guides after a save and an open");
}
