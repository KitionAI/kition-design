//! What a save writes and what counts as saved while the person is in the middle of something: a
//! text being typed, a gesture held, a saved version or a hovered font shown in place of the
//! design. The file, the KDM state and the changes a host relays hold the committed design, and an
//! open edit stays unsaved until it is written (regressions/issue-save-during-edit,
//! regressions/issue-preview-writes-nothing).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use base64::{Engine as _, engine::general_purpose::STANDARD};
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::Origin;
use kition_kit::tools::{KitTools, PointerAction, PointerButton, ToolMods, ToolPointer};
use serde_json::{Value, json};

const NAME: &str = "Design.kdesign";

/// A saved design with a text "one" in its frame, and the text's id.
fn design() -> (DesignDocument, Value) {
    let mut doc = DesignDocument::create(NAME, 400, 300).unwrap();
    doc.execute("text.add", json!({ "text": "one", "x": 40, "y": 40, "props": { "fontSize": 16 } })).unwrap();
    let id = doc.inspect().unwrap()["selection"][0].clone();
    save(&mut doc);
    (doc, id)
}

/// Saves as the editor does: the file's bytes, then the mark that they were written.
fn save(doc: &mut DesignDocument) -> Vec<u8> {
    let bytes = doc.save_file(None).unwrap();
    doc.mark_saved();
    bytes
}

fn characters(doc: &DesignDocument, id: &Value) -> String {
    doc.query("node", &json!({ "id": id })).unwrap()["characters"].as_str().unwrap().to_owned()
}

fn size(doc: &DesignDocument, id: &Value) -> f64 {
    let id = kition_design_doc::NodeId(id.as_u64().unwrap());
    match &doc.session().ds().unwrap().doc.node(id).unwrap().kind {
        kition_design_doc::NodeKind::Text(text) => text.style.font_size,
        other => panic!("{other:?}"),
    }
}

fn name_of(doc: &DesignDocument, id: &Value) -> String {
    doc.session().ds().unwrap().doc.node(kition_design_doc::NodeId(id.as_u64().unwrap())).unwrap().name.clone()
}

/// The text in `file`.
fn text_in(file: &[u8], id: &Value) -> String {
    characters(&DesignDocument::open(NAME, file).unwrap(), id)
}

fn layers(doc: &DesignDocument) -> u64 {
    doc.inspect().unwrap()["layers"].as_u64().unwrap()
}

fn rect(doc: &mut DesignDocument, x: f64) -> Value {
    doc.execute("shape.rectangle", json!({ "x": x, "y": 150, "width": 30, "height": 30 })).unwrap();
    doc.inspect().unwrap()["selection"][0].clone()
}

fn x_of(doc: &DesignDocument, id: &Value) -> f64 {
    let ds = doc.session().ds().unwrap();
    ds.doc.world_bounds(kition_design_doc::NodeId(id.as_u64().unwrap())).unwrap().x0
}

fn peer(doc: &mut DesignDocument) -> DesignDocument {
    DesignDocument::open_with_kdm_state(NAME, &[], &doc.snapshot().unwrap(), &[]).unwrap()
}

fn png(level: u8) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([level, 0, 0, 255]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// Autosave takes the file while the text is still being typed: the typing is not in that file, so
/// the design stays unsaved until a save after the edit writes it.
#[test]
fn text_typed_before_a_save_is_in_the_next_one() {
    let (mut doc, id) = design();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    assert!(doc.dirty());
    let during = save(&mut doc);
    assert_eq!(text_in(&during, &id), "one", "the file holds the design as committed");
    assert!(doc.dirty(), "the typing is not in the file");
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(characters(&doc, &id), "one two");
    assert!(doc.dirty(), "ending the edit does not make it saved");
    let after = save(&mut doc);
    assert_eq!(text_in(&after, &id), "one two");
    assert!(!doc.dirty());
}

/// The same with a gesture held still: released without another move, it is still unsaved; given
/// up, the design is the one in the file.
#[test]
fn a_gesture_held_during_a_save_is_unsaved_until_it_is_written() {
    for cancel in [false, true] {
        let (mut doc, _) = design();
        let shape = rect(&mut doc, 40.0);
        save(&mut doc);
        assert!(doc.begin_interaction("Scrub").unwrap());
        doc.execute("node.set", json!({ "ids": [shape], "props": { "x": 90.0 } })).unwrap();
        let during = save(&mut doc);
        assert_eq!(x_of(&DesignDocument::open(NAME, &during).unwrap(), &shape), 40.0);
        assert!(doc.dirty());
        if cancel {
            assert!(doc.cancel_interaction().unwrap());
            assert!(!doc.dirty(), "the design is as the file holds it");
            continue;
        }
        assert!(doc.commit_interaction().unwrap());
        assert!(doc.dirty());
        let after = save(&mut doc);
        assert_eq!(x_of(&DesignDocument::open(NAME, &after).unwrap(), &shape), 90.0);
        assert!(!doc.dirty());
    }
}

/// What a host marks as written is the file it was given: an edit finished while the file was being
/// written is not in it, and stays unsaved until the next save.
#[test]
fn what_is_done_while_the_host_writes_the_file_is_unsaved() {
    let (mut doc, id) = design();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    let given = doc.save_file(None).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    doc.mark_saved();
    assert_eq!(text_in(&given, &id), "one");
    assert!(doc.dirty(), "the typing is not in the file the host wrote");
    let after = save(&mut doc);
    assert_eq!(text_in(&after, &id), "one two");
    assert!(!doc.dirty());
    // A whole edit made meanwhile, and the same file reported twice.
    let shape = rect(&mut doc, 40.0);
    let given = doc.save_file(None).unwrap();
    doc.execute("node.set", json!({ "ids": [shape], "props": { "x": 90.0 } })).unwrap();
    doc.mark_saved();
    assert!(doc.dirty());
    doc.mark_saved();
    assert!(doc.dirty(), "the same file again holds no more than it did");
    assert_eq!(x_of(&DesignDocument::open(NAME, &given).unwrap(), &shape), 40.0);
    save(&mut doc);
    assert!(!doc.dirty());
}

/// A copy made for another place (Save as Kition design) is no save of the document.
#[test]
fn a_copy_made_while_the_host_writes_the_file_counts_for_nothing() {
    let (mut doc, _) = design();
    let shape = rect(&mut doc, 40.0);
    doc.save_file(None).unwrap();
    doc.execute("node.set", json!({ "ids": [shape], "props": { "x": 90.0 } })).unwrap();
    let copy = doc.copy_file().unwrap();
    assert_eq!(x_of(&DesignDocument::open(NAME, &copy).unwrap(), &shape), 90.0);
    doc.mark_saved();
    assert!(doc.dirty(), "the file the host wrote was made before the change");
}

/// An edit that is open but changed nothing leaves a saved design saved.
#[test]
fn an_edit_that_changed_nothing_is_saved() {
    let (mut doc, id) = design();
    doc.execute("text.edit.begin", json!({ "id": id })).unwrap();
    save(&mut doc);
    assert!(!doc.dirty());
    doc.execute("text.edit.end", json!({})).unwrap();
    assert!(!doc.dirty());
}

/// A picture's bytes that arrive from the host while a text is typed are no edit: the typing
/// stays, and stays unsaved.
#[test]
fn a_picture_arriving_during_an_edit_keeps_the_typing() {
    let (mut doc, id) = design();
    let picture = png(200);
    doc.execute("file.placeImage", json!({ "data": STANDARD.encode(&picture), "x": 10, "y": 10 })).unwrap();
    let file = save(&mut doc);
    let mut doc = DesignDocument::open(NAME, &file).unwrap();
    let wanted = doc.wanted_assets();
    assert_eq!(wanted.len(), 1);
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    assert!(doc.add_asset(&wanted[0], &picture).unwrap());
    assert!(doc.wanted_assets().is_empty());
    assert_eq!(characters(&doc, &id), "one two");
    KitTools::text(&mut doc, " three", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(characters(&doc, &id), "one two three");
    assert!(doc.dirty());
    assert_eq!(text_in(&save(&mut doc), &id), "one two three");
    // Nothing typed yet: the design is as saved once the bytes are in.
    let mut doc = DesignDocument::open(NAME, &file).unwrap();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    assert!(doc.add_asset(&wanted[0], &picture).unwrap());
    assert!(!doc.dirty());
    doc.execute("text.edit.end", json!({})).unwrap();
    assert!(!doc.dirty());
}

/// The same while a new text is typed, made by the Text tool in this very edit: the text stays
/// selected and the typing goes on.
#[test]
fn a_picture_arriving_while_a_new_text_is_typed_keeps_the_text() {
    let (mut doc, _) = design();
    let picture = png(120);
    doc.execute("file.placeImage", json!({ "data": STANDARD.encode(&picture), "x": 10, "y": 10 })).unwrap();
    let file = save(&mut doc);
    let mut doc = DesignDocument::open(NAME, &file).unwrap();
    let wanted = doc.wanted_assets();
    let before = layers(&doc);
    doc.select_tool("text", 1.0).unwrap();
    for action in [PointerAction::Down, PointerAction::Up] {
        let mods = ToolMods::default();
        let at = ToolPointer { action, x: 1200.0, y: 1200.0, mods, pressure: 1.0, zoom: 1.0, button: PointerButton::default(), clicks: 1 };
        doc.pointer(&at).unwrap();
    }
    KitTools::text(&mut doc, "New", 1.0).unwrap();
    let id = doc.inspect().unwrap()["selection"][0].clone();
    assert_eq!(characters(&doc, &id), "New");
    assert!(doc.add_asset(&wanted[0], &picture).unwrap());
    assert_eq!(doc.inspect().unwrap()["selection"], json!([id]));
    KitTools::text(&mut doc, " text", 1.0).unwrap();
    assert_eq!(characters(&doc, &id), "New text");
    doc.execute("text.edit.end", json!({})).unwrap();
    assert!(doc.wanted_assets().is_empty());
    let reopened = DesignDocument::open(NAME, &save(&mut doc)).unwrap();
    assert_eq!((characters(&reopened, &id), layers(&reopened)), ("New text".to_owned(), before + 1));
    assert!(doc.undo().unwrap().0);
    assert_eq!(layers(&doc), before, "one step of the person's");
}

/// The bytes of a picture that arrive between a save and its mark are no edit either.
#[test]
fn a_picture_arriving_while_the_file_is_written_leaves_it_saved() {
    let (mut doc, _) = design();
    let picture = png(60);
    doc.execute("file.placeImage", json!({ "data": STANDARD.encode(&picture), "x": 10, "y": 10 })).unwrap();
    let mut doc = DesignDocument::open(NAME, &save(&mut doc)).unwrap();
    let wanted = doc.wanted_assets();
    rect(&mut doc, 40.0);
    doc.save_file(None).unwrap();
    assert!(doc.add_asset(&wanted[0], &picture).unwrap());
    assert!(doc.dirty());
    doc.mark_saved();
    assert!(!doc.dirty());
}

/// Someone else's change that comes while a text is typed goes in beside the typing, with a font
/// size hovered or not, taken from a peer or from a draft: both are there after the edit, and in
/// the file.
#[test]
fn a_change_of_someone_else_during_an_edit_keeps_both() {
    for (hover, draft) in [(false, false), (true, false), (false, true), (true, true)] {
        let (mut doc, id) = design();
        let mut other = peer(&mut doc);
        let since = doc.version().unwrap();
        let before = layers(&doc);
        doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
        KitTools::text(&mut doc, " two", 1.0).unwrap();
        if hover {
            doc.execute("text.preview", json!({ "command": "text.style", "params": { "ids": [id], "fontSize": 40 } })).unwrap();
        }
        let theirs = rect(&mut other, 200.0);
        let changes = other.export_changes(&since).unwrap();
        if draft {
            doc.merge_changes(&changes, &Origin::agent("agent:drafter")).unwrap();
        } else {
            doc.import_changes(&changes).unwrap();
        }
        assert_eq!(characters(&doc, &id), "one two");
        assert_eq!(x_of(&doc, &theirs), 200.0);
        doc.execute("text.endPreview", json!({})).unwrap();
        KitTools::text(&mut doc, " three", 1.0).unwrap();
        doc.execute("text.edit.end", json!({})).unwrap();
        assert_eq!((characters(&doc, &id), size(&doc, &id), layers(&doc)), ("one two three".to_owned(), 16.0, before + 1));
        assert!(doc.dirty());
        let reopened = DesignDocument::open(NAME, &save(&mut doc)).unwrap();
        assert_eq!((characters(&reopened, &id), x_of(&reopened, &theirs)), ("one two three".to_owned(), 200.0));
        assert!(doc.undo().unwrap().0);
        assert_eq!((characters(&doc, &id), layers(&doc)), ("one".to_owned(), before + 1), "the typing alone is one step");
    }
}

/// The text being typed is deleted by someone else: the edit ends, and the design is theirs.
#[test]
fn a_text_deleted_while_it_is_typed_ends_the_edit() {
    let (mut doc, id) = design();
    let mut other = peer(&mut doc);
    let since = doc.version().unwrap();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    other.execute("edit.delete", json!({ "ids": [id] })).unwrap();
    doc.import_changes(&other.export_changes(&since).unwrap()).unwrap();
    assert!(doc.session().ds().unwrap().text_edit.is_none());
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(layers(&doc), layers(&other));
    assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap());
}

/// Changes the design had already (a host sends some twice) are no change: a saved design stays
/// saved, and a text being typed is left alone.
#[test]
fn an_import_of_nothing_new_leaves_everything() {
    let (mut doc, id) = design();
    let changes = doc.export_changes(&[]).unwrap();
    doc.import_changes(&changes).unwrap();
    assert!(!doc.dirty());
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    let revision = doc.revision();
    doc.import_changes(&changes).unwrap();
    assert_eq!((doc.revision(), characters(&doc, &id)), (revision, "one two".to_owned()));
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(text_in(&save(&mut doc), &id), "one two");
}

/// Looking at a saved version changes nothing: not the KDM state, not what a host relays, not the
/// file a save writes, not the undo history.
#[test]
fn a_saved_version_shown_is_neither_saved_nor_relayed() {
    let (mut doc, _) = design();
    let old = STANDARD.encode(doc.snapshot().unwrap());
    let one = layers(&doc);
    rect(&mut doc, 200.0);
    let file = save(&mut doc);
    let (version, state) = (doc.version().unwrap(), doc.state_json().unwrap());
    doc.execute("version.preview", json!({ "snapshot": old, "id": "checkpoint-1", "name": "One" })).unwrap();
    assert_eq!(layers(&doc), one, "the canvas shows the version");
    assert_eq!(doc.version().unwrap(), version, "looking writes nothing");
    assert_eq!(doc.state_json().unwrap(), state);
    assert!(!doc.dirty());
    assert_eq!(doc.save_file(None).unwrap(), file, "a save writes the design itself");
    doc.mark_saved();
    assert!(!doc.dirty(), "and the design is what was saved, not the version shown");
    doc.execute("version.exitPreview", json!({})).unwrap();
    assert_eq!(layers(&doc), one + 1);
    assert!(!doc.dirty());
    assert_eq!(doc.version().unwrap(), version, "leaving writes nothing either");
    assert!(doc.undo().unwrap().0);
    assert_eq!(layers(&doc), one, "one undo takes back the rectangle alone");
    assert!(doc.dirty());
}

/// Another person's change that arrives while a saved version is shown goes into the design
/// itself, and is still there when the person goes back.
#[test]
fn a_peers_change_while_a_version_is_shown_stays() {
    let (mut doc, _) = design();
    let old = STANDARD.encode(doc.snapshot().unwrap());
    let one = layers(&doc);
    rect(&mut doc, 200.0);
    let mut other = peer(&mut doc);
    let since = doc.version().unwrap();
    doc.execute("version.preview", json!({ "snapshot": old })).unwrap();
    rect(&mut other, 300.0);
    doc.import_changes(&other.export_changes(&since).unwrap()).unwrap();
    assert_eq!(layers(&doc), one, "the canvas still shows the version");
    doc.execute("version.exitPreview", json!({})).unwrap();
    assert_eq!(layers(&doc), one + 2, "the design has both rectangles");
    assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap());
}

/// The page the person was on is deleted by someone else while a saved version is shown: they come
/// back to the first page.
#[test]
fn a_page_deleted_while_a_version_is_shown_is_left() {
    let (mut doc, _) = design();
    let old = STANDARD.encode(doc.snapshot().unwrap());
    let first = doc.session().ds().unwrap().page;
    doc.execute("page.add", json!({ "name": "Second" })).unwrap();
    let second = doc.session().ds().unwrap().page;
    assert_ne!(second, first);
    let mut other = peer(&mut doc);
    let since = doc.version().unwrap();
    doc.execute("version.preview", json!({ "snapshot": old })).unwrap();
    other.execute("page.delete", json!({ "id": second.0 })).unwrap();
    doc.import_changes(&other.export_changes(&since).unwrap()).unwrap();
    doc.execute("version.exitPreview", json!({})).unwrap();
    assert_eq!(doc.session().ds().unwrap().page, first);
    assert_eq!(doc.session().ds().unwrap().doc.pages, [first]);
}

/// A saved version shows its pictures though the design no longer uses them: their bytes are asked
/// for while it is shown, and stay out of the design.
#[test]
fn a_version_shown_asks_for_its_own_pictures() {
    let (mut doc, _) = design();
    let picture = png(90);
    doc.execute("file.placeImage", json!({ "data": STANDARD.encode(&picture), "x": 10, "y": 10 })).unwrap();
    let old = STANDARD.encode(doc.snapshot().unwrap());
    doc.execute("edit.delete", json!({})).unwrap();
    let file = save(&mut doc);
    let snapshot = doc.snapshot().unwrap();
    let mut doc = DesignDocument::open_with_kdm_state(NAME, &file, &snapshot, &[]).unwrap();
    assert!(doc.wanted_assets().is_empty(), "the design itself uses no picture");
    doc.execute("version.preview", json!({ "snapshot": old })).unwrap();
    let wanted = doc.wanted_assets();
    assert_eq!(wanted, [format!("kition-asset:{}", kition_design_format::image_hash(&picture))]);
    let (w, h) = (doc.width(), doc.height());
    let blank = doc.render(0.0, 0.0, 1.0, w, h).unwrap();
    assert!(doc.add_asset(&wanted[0], &picture).unwrap(), "what is shown changes");
    assert!(doc.wanted_assets().is_empty());
    assert_ne!(doc.render(0.0, 0.0, 1.0, w, h).unwrap(), blank, "the version shows its picture");
    doc.execute("version.exitPreview", json!({})).unwrap();
    assert_eq!(doc.assets().unwrap(), json!([]));
    assert!(!doc.dirty());
}

/// Hovering a font or a size in a picker is a look, not an edit.
#[test]
fn a_hovered_text_style_is_neither_saved_nor_relayed() {
    let (mut doc, id) = design();
    let file = save(&mut doc);
    let version = doc.version().unwrap();
    let hover = json!({ "command": "text.style", "params": { "ids": [id], "fontSize": 40 } });
    doc.execute("text.preview", hover.clone()).unwrap();
    assert_eq!(size(&doc, &id), 40.0, "the canvas shows it");
    assert_eq!(doc.version().unwrap(), version);
    assert_eq!(doc.save_file(None).unwrap(), file);
    doc.mark_saved();
    doc.execute("text.endPreview", json!({})).unwrap();
    assert_eq!(size(&doc, &id), 16.0);
    assert!(!doc.dirty());
    assert_eq!(doc.version().unwrap(), version);
    // While a text is edited, neither what is typed nor the hovered size is in the file yet.
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    doc.execute("text.preview", hover).unwrap();
    assert_eq!(doc.save_file(None).unwrap(), file);
    doc.mark_saved();
    doc.execute("text.endPreview", json!({})).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert!(doc.dirty());
    let after = save(&mut doc);
    let reopened = DesignDocument::open(NAME, &after).unwrap();
    assert_eq!((characters(&reopened, &id), size(&reopened, &id)), ("one two".to_owned(), 16.0));
}

/// What is typed while a font or a size is hovered is typed into the text, not into the look.
#[test]
fn typing_while_a_text_style_is_hovered_is_kept() {
    let (mut doc, id) = design();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    doc.execute("text.preview", json!({ "command": "text.style", "params": { "ids": [id], "fontSize": 40 } })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    doc.execute("text.endPreview", json!({})).unwrap();
    assert_eq!((characters(&doc, &id), size(&doc, &id)), ("one two".to_owned(), 16.0));
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(text_in(&save(&mut doc), &id), "one two");
}

/// Someone else changes the very text the person is typing in, from a peer or from a draft: the
/// words and the look each of the two gave it are there, after the edit and in the file, the typing
/// goes on at its letter, and the person's undo takes back the typing alone
/// (regressions/issue-peer-change-of-typed-text).
#[test]
fn a_change_of_the_text_being_typed_keeps_both() {
    for draft in [false, true] {
        let (mut doc, id) = design();
        let mut other = peer(&mut doc);
        let since = doc.version().unwrap();
        doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
        KitTools::text(&mut doc, " two", 1.0).unwrap();
        other.execute("node.set", json!({ "ids": [id], "props": { "characters": "Big one" } })).unwrap();
        other.execute("text.style", json!({ "id": id, "fontSize": 40 })).unwrap();
        let changes = other.export_changes(&since).unwrap();
        if draft {
            doc.merge_changes(&changes, &Origin::agent("agent:drafter")).unwrap();
        } else {
            doc.import_changes(&changes).unwrap();
        }
        assert_eq!((characters(&doc, &id), size(&doc, &id)), ("Big one two".to_owned(), 40.0));
        KitTools::text(&mut doc, " three", 1.0).unwrap();
        doc.execute("text.edit.end", json!({})).unwrap();
        assert_eq!((characters(&doc, &id), size(&doc, &id)), ("Big one two three".to_owned(), 40.0));
        let reopened = DesignDocument::open(NAME, &save(&mut doc)).unwrap();
        assert_eq!((characters(&reopened, &id), size(&reopened, &id)), ("Big one two three".to_owned(), 40.0));
        assert_eq!(name_of(&reopened, &id), "Big one two three", "the name its characters give it");
        assert!(doc.undo().unwrap().0);
        assert_eq!((characters(&doc, &id), size(&doc, &id)), ("Big one".to_owned(), 40.0), "the typing alone");
    }
}

/// A name someone else gives the layer while its text is typed stays its name.
#[test]
fn a_name_given_to_the_text_being_typed_stays() {
    let (mut doc, id) = design();
    let mut other = peer(&mut doc);
    let since = doc.version().unwrap();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    other.execute("object.rename", json!({ "ids": [id], "name": "Headline" })).unwrap();
    doc.import_changes(&other.export_changes(&since).unwrap()).unwrap();
    KitTools::text(&mut doc, " three", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!((characters(&doc, &id), name_of(&doc, &id)), ("one two three".to_owned(), "Headline".to_owned()));
}

/// What undo and redo bring back is saved when it is what the file holds, and unsaved when it is
/// not (regressions/issue-undo-to-saved).
#[test]
fn going_back_to_what_the_file_holds_is_saved() {
    // A layer moved, a layer added, a text typed.
    for edit in 0..3 {
        let (mut doc, id) = design();
        let shape = rect(&mut doc, 40.0);
        save(&mut doc);
        match edit {
            0 => drop(doc.execute("node.set", json!({ "ids": [shape], "props": { "x": 90.0 } })).unwrap()),
            1 => drop(rect(&mut doc, 90.0)),
            _ => {
                doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
                KitTools::text(&mut doc, " two", 1.0).unwrap();
                doc.execute("text.edit.end", json!({})).unwrap();
            }
        }
        assert!(doc.dirty(), "edit {edit}");
        assert!(doc.undo().unwrap().0);
        assert!(!doc.dirty(), "edit {edit}: the design is as the file holds it");
        assert!(doc.redo().unwrap().0);
        assert!(doc.dirty(), "edit {edit}: the edit is not in the file");
        // Saved with it, the design without it is the one that is not in the file.
        save(&mut doc);
        assert!(doc.undo().unwrap().0);
        assert!(doc.dirty(), "edit {edit}: the file holds the edit");
        assert!(doc.redo().unwrap().0);
        assert!(!doc.dirty(), "edit {edit}: the design is as the file holds it again");
    }
}
