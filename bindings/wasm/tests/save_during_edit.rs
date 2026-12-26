//! What a save writes and what counts as saved while the person is in the middle of something: a
//! text being typed, a gesture held, a saved version or a hovered font shown in place of the
//! design. The file, the KDM state and the changes a host relays hold the committed design, and an
//! open edit stays unsaved until it is written (regressions/issue-save-during-edit,
//! regressions/issue-preview-writes-nothing).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use base64::{Engine as _, engine::general_purpose::STANDARD};
use kition_design_kit::DesignDocument;
use kition_kit::kdm::Origin;
use kition_kit::tools::{KitTools, PointerAction, PointerButton, ToolMods, ToolPointer};
use kition_kit::{CallContext, KitDocument};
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

/// The design with `characters` in its text.
fn holding(characters: &str) -> (DesignDocument, Value) {
    let (mut doc, id) = design();
    doc.execute("node.set", json!({ "ids": [id], "props": { "characters": characters } })).unwrap();
    save(&mut doc);
    (doc, id)
}

/// The font size of each letter.
fn sizes(doc: &DesignDocument, id: &Value) -> Vec<f64> {
    let node = kition_design_doc::NodeId(id.as_u64().unwrap());
    let design = doc.session().ds().unwrap().doc.clone();
    let text = design.node(node).unwrap().kind.text().unwrap();
    (0..text.char_count()).map(|i| text.style_at(i).font_size).collect()
}

/// Selects the letters from `anchor` to `caret` of the text being typed in.
fn select(doc: &mut DesignDocument, anchor: usize, caret: usize) {
    doc.execute("text.edit.caret", json!({ "index": anchor })).unwrap();
    doc.execute("text.edit.caret", json!({ "index": caret, "extend": true })).unwrap();
}

/// The two ends of the selection in the text being typed in: where it began, and the text cursor.
fn selected(doc: &DesignDocument) -> (u64, u64) {
    let edit = doc.inspect().unwrap()["textEdit"].clone();
    (edit["anchor"].as_u64().unwrap(), edit["caret"].as_u64().unwrap())
}

/// `to` takes in what `from` did since.
fn send(from: &mut DesignDocument, to: &mut DesignDocument) {
    let since = to.version().unwrap();
    to.import_changes(&from.export_changes(&since).unwrap()).unwrap();
}

/// How many steps `scope` has to undo.
fn steps(doc: &DesignDocument, scope: &str) -> usize {
    doc.query("history", &json!({ "scope": scope })).unwrap()["undo"].as_array().unwrap().len()
}

/// An agent whose commands run as the editor runs them: in the editor state its last one left, with the
/// person's put back after each.
struct Agent {
    origin: Origin,
    state: Option<Value>,
}

impl Agent {
    fn new() -> Self {
        Self { origin: Origin::agent("agent:test"), state: None }
    }

    fn run_on(&mut self, doc: &mut DesignDocument, page: Option<u64>, command: &str, params: Value) -> Result<Value, String> {
        let person = doc.editor_state();
        if let Some(state) = &self.state {
            doc.restore_editor_state(state).unwrap();
        }
        let part = page.map(|page| json!({ "id": format!("page:{page}") }));
        doc.set_context(&CallContext { on: Vec::new(), part, time: None }).unwrap();
        let answer = doc.execute_as(command, params, &self.origin);
        self.state = Some(doc.editor_state());
        doc.restore_editor_state(&person).unwrap();
        answer
    }

    fn run(&mut self, doc: &mut DesignDocument, command: &str, params: Value) -> Result<Value, String> {
        self.run_on(doc, None, command, params)
    }

    /// Moves layer `id` 50 px to the right.
    fn moves(&mut self, doc: &mut DesignDocument, id: &Value) -> Result<Value, String> {
        self.run(doc, "node.transform", json!({ "ids": [format!("shape:{id}")], "dx": 50 }))
    }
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

/// What each of two did to one text is put together edit by edit, whichever of the two types here:
/// a word written over another keeps what is written beside that one, a letter that stands twice is
/// not taken for the other, and a long paste brings back nothing that was deleted
/// (regressions/issue-text-both-replace).
#[test]
fn what_two_did_to_one_text_is_put_together_edit_by_edit() {
    let paste = "x".repeat(1024);
    // The text, what is typed here over the letters `from..to`, the other one's text, and both.
    type Edits<'a> = &'a [(usize, usize, &'a str)];
    let cases: [(&str, Edits, &str, String); 6] = [
        ("abc", &[(0, 3, "X")], "abc!", "X!".into()),
        ("abc", &[(3, 3, "!")], "X", "X!".into()),
        ("abc def", &[(0, 3, "XYZ")], "abc, def", "XYZ, def".into()),
        ("abc def", &[(3, 3, ",")], "XYZ def", "XYZ, def".into()),
        ("abc", &[(0, 0, paste.as_str()), (1027, 1027, "!")], "ac", format!("{paste}ac!")),
        ("aab", &[(0, 1, "")], "ab", "b".into()),
    ];
    for (text, edits, theirs, both) in cases {
        for draft in [false, true] {
            let case = format!("{text:?} is {theirs:?} for the other one, draft {draft}");
            let (mut doc, id) = holding(text);
            let mut other = peer(&mut doc);
            let since = doc.version().unwrap();
            doc.execute("text.edit.begin", json!({ "id": id, "caret": 0 })).unwrap();
            for (from, to, typed) in edits {
                select(&mut doc, *from, *to);
                if typed.is_empty() {
                    doc.execute("text.edit.key", json!({ "key": "Delete" })).unwrap();
                } else {
                    KitTools::text(&mut doc, typed, 1.0).unwrap();
                }
            }
            other.execute("node.set", json!({ "ids": [id], "props": { "characters": theirs } })).unwrap();
            let changes = other.export_changes(&since).unwrap();
            if draft {
                doc.merge_changes(&changes, &Origin::agent("agent:drafter")).unwrap();
            } else {
                doc.import_changes(&changes).unwrap();
            }
            assert_eq!(characters(&doc, &id), both, "{case}");
            doc.execute("text.edit.end", json!({})).unwrap();
            assert_eq!(text_in(&save(&mut doc), &id), both, "{case}: in the file");
            if !draft {
                send(&mut doc, &mut other);
                assert_eq!(characters(&other, &id), both, "{case}: for the other one");
                assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap(), "{case}");
            }
            assert!(doc.undo().unwrap().0);
            assert_eq!(characters(&doc, &id), theirs, "{case}: Undo takes back the typing alone");
        }
    }
}

/// What the person selected in the text stays selected when someone else writes beside it, and the
/// next letter goes over that alone (regressions/issue-selection-while-typing).
#[test]
fn a_letter_typed_over_a_selection_takes_nothing_of_someone_elses() {
    for (anchor, caret) in [(1, 2), (2, 1)] {
        let (mut doc, id) = holding("ab");
        let mut other = peer(&mut doc);
        doc.execute("text.edit.begin", json!({ "id": id, "caret": 2 })).unwrap();
        KitTools::text(&mut doc, "!", 1.0).unwrap();
        select(&mut doc, anchor, caret);
        other.execute("node.set", json!({ "ids": [id], "props": { "characters": "aXb" } })).unwrap();
        send(&mut other, &mut doc);
        assert_eq!((characters(&doc, &id), selected(&doc)), ("aXb!".to_owned(), (anchor as u64 + 1, caret as u64 + 1)));
        KitTools::text(&mut doc, "Z", 1.0).unwrap();
        doc.execute("text.edit.end", json!({})).unwrap();
        assert_eq!(characters(&doc, &id), "aXZ!");
    }
}

/// What an input method composes over selected text is no edit until it is accepted. Given up, the text
/// is there and selected as before, with what someone else wrote meanwhile, and there is nothing to
/// save or to undo (regressions/issue-composition-cancel).
#[test]
fn a_composition_given_up_leaves_the_selected_text() {
    for theirs in [false, true] {
        let (mut doc, id) = holding("one two");
        let mut other = peer(&mut doc);
        let before = steps(&doc, "person");
        doc.execute("text.edit.begin", json!({ "id": id })).unwrap();
        for composed in ["w", "wen"] {
            doc.execute("text.edit.preedit", json!({ "text": composed })).unwrap();
            assert_eq!(characters(&doc, &id), "one two");
        }
        assert!(!doc.dirty());
        if theirs {
            other.execute("node.set", json!({ "ids": [id], "props": { "characters": "one two!" } })).unwrap();
            send(&mut other, &mut doc);
            assert_eq!(doc.query("textSelection", &json!({})).unwrap()["preedit"]["text"], "wen", "the composition goes on");
        }
        doc.execute("text.edit.preedit", json!({ "text": "" })).unwrap();
        assert_eq!(selected(&doc), (0, 7), "what was selected is, and nothing of theirs");
        doc.execute("text.edit.end", json!({})).unwrap();
        assert_eq!(characters(&doc, &id), if theirs { "one two!" } else { "one two" });
        assert_eq!((steps(&doc, "person"), doc.state_json().unwrap()), (before, other.state_json().unwrap()));
        assert_eq!(doc.dirty(), theirs);
        // Accepted, it is written over the selection, as typing is.
        doc.execute("text.edit.begin", json!({ "id": id })).unwrap();
        doc.execute("text.edit.preedit", json!({ "text": "wen" })).unwrap();
        KitTools::text(&mut doc, "\u{6587}", 1.0).unwrap();
        assert_eq!(characters(&doc, &id), "\u{6587}");
    }
}

/// Each letter has the look either of the two gave it, the other person sees the same text, and each
/// of them can take back their own change alone (regressions/issue-text-both-replace).
#[test]
fn the_look_of_each_letter_is_kept_and_each_of_the_two_undoes_their_own() {
    let look = |parts: &[(usize, f64)]| parts.iter().flat_map(|(count, size)| std::iter::repeat_n(*size, *count)).collect::<Vec<f64>>();
    let (mut doc, id) = holding("one two");
    let mut other = peer(&mut doc);
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 7 })).unwrap();
    KitTools::text(&mut doc, " three", 1.0).unwrap();
    doc.execute("text.style", json!({ "id": id, "start": 7, "end": 13, "fontSize": 20 })).unwrap();
    other.execute("text.style", json!({ "id": id, "start": 0, "end": 3, "fontSize": 40 })).unwrap();
    send(&mut other, &mut doc);
    assert_eq!(sizes(&doc, &id), look(&[(3, 40.0), (4, 16.0), (6, 20.0)]));
    KitTools::text(&mut doc, "!", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    send(&mut doc, &mut other);
    for one in [&doc, &other] {
        assert_eq!((characters(one, &id), sizes(one, &id)), ("one two three!".to_owned(), look(&[(3, 40.0), (4, 16.0), (7, 20.0)])));
    }
    assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap());

    assert!(other.undo().unwrap().0);
    assert_eq!((characters(&other, &id), sizes(&other, &id)), ("one two three!".to_owned(), look(&[(7, 16.0), (7, 20.0)])), "the size alone");
    send(&mut other, &mut doc);
    assert!(doc.undo().unwrap().0);
    assert_eq!((characters(&doc, &id), sizes(&doc, &id)), ("one two".to_owned(), look(&[(7, 16.0)])), "the typing alone");
    send(&mut doc, &mut other);
    assert_eq!(doc.state_json().unwrap(), other.state_json().unwrap());
}

/// An agent's change while the person types is a step of its own: what was typed before it is one of the
/// person's, both go to the others at once, the typing goes on at its letter, and each undoes their own
/// (regressions/issue-agent-while-typing).
#[test]
fn an_agents_change_while_a_text_is_typed_is_its_own_step() {
    let (mut doc, id) = design();
    let shape = rect(&mut doc, 40.0);
    let mut other = peer(&mut doc);
    let mut agent = Agent::new();
    let before = steps(&doc, "person");
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    // The second one runs in the editor state the agent's first one left.
    for x in [90.0, 140.0] {
        agent.moves(&mut doc, &shape).unwrap();
        assert_eq!((x_of(&doc, &shape), characters(&doc, &id)), (x, "one two".to_owned()));
        let shown = doc.inspect().unwrap();
        assert_eq!((&shown["textEdit"]["id"], selected(&doc)), (&id, (7, 7)), "the typing goes on");
        assert_eq!(shown["selection"], json!([id]));
    }
    assert_eq!((steps(&doc, "agent"), steps(&doc, "person")), (2, before + 1));
    send(&mut doc, &mut other);
    assert_eq!((x_of(&other, &shape), characters(&other, &id)), (140.0, "one two".to_owned()), "the others have both");
    let during = DesignDocument::open(NAME, &save(&mut doc)).unwrap();
    assert_eq!((x_of(&during, &shape), characters(&during, &id)), (140.0, "one two".to_owned()), "and so has the file");

    KitTools::text(&mut doc, " three", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!((characters(&doc, &id), steps(&doc, "person")), ("one two three".to_owned(), before + 2));
    for left in ["one two", "one"] {
        assert!(doc.undo().unwrap().0);
        assert_eq!((characters(&doc, &id), x_of(&doc, &shape)), (left.to_owned(), 140.0), "the agent's moves stay");
    }
    for back in ["one two", "one two three"] {
        assert!(doc.redo().unwrap().0);
        assert_eq!(characters(&doc, &id), back);
    }
    assert_eq!(agent.run(&mut doc, "edit.undo", json!({})).unwrap()["done"], true);
    assert_eq!((x_of(&doc, &shape), characters(&doc, &id)), (90.0, "one two three".to_owned()), "the agent takes back its own");
}

/// An agent's undo while the person types takes back the agent's step, or nothing when it has none, and
/// the typing goes on (regressions/issue-agent-while-typing).
#[test]
fn an_agents_undo_while_a_text_is_typed_keeps_the_typing() {
    let (mut doc, id) = design();
    let shape = rect(&mut doc, 40.0);
    let mut agent = Agent::new();
    agent.moves(&mut doc, &shape).unwrap();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    for (done, x) in [(true, 40.0), (false, 40.0)] {
        assert_eq!(agent.run(&mut doc, "edit.undo", json!({})).unwrap()["done"], done);
        assert_eq!((x_of(&doc, &shape), characters(&doc, &id), selected(&doc)), (x, "one two".to_owned(), (7, 7)));
    }
    KitTools::text(&mut doc, " three", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(characters(&doc, &id), "one two three");
}

/// An agent that changes the very text the person types in: both are there, and the typing goes on at
/// its letter.
#[test]
fn an_agents_change_of_the_text_being_typed_keeps_both() {
    let (mut doc, id) = design();
    let mut agent = Agent::new();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    let params = json!({ "ids": [format!("shape:{id}")], "props": { "text": "Big one two" } });
    agent.run(&mut doc, "node.set", params).unwrap();
    assert_eq!((characters(&doc, &id), selected(&doc)), ("Big one two".to_owned(), (11, 11)));
    KitTools::text(&mut doc, "!", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!(characters(&doc, &id), "Big one two!");
    // One that takes the text away ends the edit; what was typed is there when the agent takes that back.
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, "ger", 1.0).unwrap();
    agent.run(&mut doc, "edit.delete", json!({ "ids": [format!("shape:{id}")] })).unwrap();
    assert_eq!(doc.inspect().unwrap()["editing"], "none");
    assert!(doc.session().ds().unwrap().interaction.is_none());
    assert_eq!(agent.run(&mut doc, "edit.undo", json!({})).unwrap()["done"], true);
    assert_eq!(characters(&doc, &id), "Bigger one two!");
}

/// An agent at work on another page leaves the person on theirs, typing.
#[test]
fn an_agent_on_another_page_leaves_the_typing_where_it_is() {
    let (mut doc, id) = design();
    let first = doc.inspect().unwrap()["page"].as_u64().unwrap();
    doc.execute("page.add", json!({ "name": "Second" })).unwrap();
    let second = doc.inspect().unwrap()["page"].as_u64().unwrap();
    doc.execute("page.select", json!({ "id": first })).unwrap();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    let mut agent = Agent::new();
    for name in ["A", "B"] {
        let frame = json!({ "x": 0, "y": 0, "width": 10, "height": 10 });
        let params = json!({ "kind": "rectangle", "parent": format!("page:{second}"), "frame": frame, "props": { "name": name } });
        agent.run_on(&mut doc, Some(second), "node.add", params).unwrap();
        assert_eq!(agent.state.as_ref().unwrap()["page"], second, "the agent stays on its page");
        let shown = doc.inspect().unwrap();
        assert_eq!((&shown["page"], &shown["textEdit"]["id"], selected(&doc)), (&json!(first), &id, (7, 7)));
    }
    KitTools::text(&mut doc, "!", 1.0).unwrap();
    doc.execute("text.edit.end", json!({})).unwrap();
    assert_eq!((characters(&doc, &id), steps(&doc, "agent")), ("one two!".to_owned(), 2));
    assert!(doc.undo().unwrap().0 && doc.undo().unwrap().0);
    assert_eq!((characters(&doc, &id), doc.inspect().unwrap()["page"].as_u64()), ("one".to_owned(), Some(first)));
}

/// A text box just made, with nothing typed in it yet, is no step of the person's when an agent
/// changes something: it stays the box being typed in, and is gone when nothing is.
#[test]
fn an_agents_change_beside_a_new_empty_text_leaves_it_to_be_typed_in() {
    for typed in ["New", ""] {
        let (mut doc, _) = design();
        let (before, person) = (layers(&doc), steps(&doc, "person"));
        let page = format!("page:{}", doc.inspect().unwrap()["page"]);
        doc.select_tool("text", 1.0).unwrap();
        for action in [PointerAction::Down, PointerAction::Up] {
            let mods = ToolMods::default();
            let at = ToolPointer { action, x: 1200.0, y: 1200.0, mods, pressure: 1.0, zoom: 1.0, button: PointerButton::default(), clicks: 1 };
            doc.pointer(&at).unwrap();
        }
        let id = doc.inspect().unwrap()["textEdit"]["id"].clone();
        let frame = json!({ "x": 500, "y": 0, "width": 10, "height": 10 });
        let made = Agent::new().run(&mut doc, "node.add", json!({ "kind": "rectangle", "parent": page, "frame": frame })).unwrap();
        assert_ne!(made["id"], json!(format!("shape:{id}")), "an id of its own");
        assert_eq!(doc.inspect().unwrap()["textEdit"]["id"], id, "the box is still typed in");
        assert_eq!((steps(&doc, "person"), steps(&doc, "agent")), (person, 1));
        if !typed.is_empty() {
            KitTools::text(&mut doc, typed, 1.0).unwrap();
        }
        doc.execute("text.edit.end", json!({})).unwrap();
        if typed.is_empty() {
            assert_eq!((layers(&doc), steps(&doc, "person")), (before + 1, person), "nothing of it is left");
            continue;
        }
        assert_eq!((characters(&doc, &id), layers(&doc), steps(&doc, "person")), (typed.to_owned(), before + 2, person + 1));
        assert!(doc.undo().unwrap().0);
        assert_eq!((layers(&doc), steps(&doc, "agent")), (before + 1, 1), "one step, and the agent's rectangle stays");
    }
}

/// While an input method composes, or a layer is dragged on the canvas, an agent's edit is refused as
/// `busy` and changes nothing; it runs once that is done. What the agent reads, it reads
/// (regressions/issue-agent-while-typing).
#[test]
fn an_agents_edit_waits_for_a_composition_and_a_drag() {
    let (mut doc, id) = design();
    let shape = rect(&mut doc, 40.0);
    let mut agent = Agent::new();
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    doc.execute("text.edit.preedit", json!({ "text": "wen" })).unwrap();
    for refused in [agent.moves(&mut doc, &shape), agent.run(&mut doc, "edit.undo", json!({}))] {
        let why = refused.unwrap_err();
        assert!(why.starts_with("busy: "), "{why}");
    }
    agent.run(&mut doc, "file.inspect", json!({})).unwrap();
    assert_eq!(doc.query("textSelection", &json!({})).unwrap()["preedit"]["text"], "wen", "the composition goes on");
    assert_eq!((x_of(&doc, &shape), steps(&doc, "agent")), (40.0, 0));
    KitTools::text(&mut doc, "\u{6587}", 1.0).unwrap();
    agent.moves(&mut doc, &shape).unwrap();
    assert_eq!((x_of(&doc, &shape), characters(&doc, &id)), (90.0, "one\u{6587}".to_owned()));
    doc.execute("text.edit.end", json!({})).unwrap();

    doc.execute("select.set", json!({ "ids": [shape] })).unwrap();
    let (x, y) = doc.area().to_doc(kition_design_geom::Point::new(105.0, 165.0));
    for (action, dx) in [(PointerAction::Down, 0.0), (PointerAction::Drag, 20.0), (PointerAction::Drag, 60.0)] {
        let mods = ToolMods::default();
        let at = ToolPointer { action, x: x + dx, y, mods, pressure: 1.0, zoom: 1.0, button: PointerButton::default(), clicks: 1 };
        doc.pointer(&at).unwrap();
    }
    let dragged = x_of(&doc, &shape);
    assert!(dragged > 100.0, "the drag moves it: {dragged}");
    assert!(agent.moves(&mut doc, &shape).unwrap_err().starts_with("busy: "));
    assert_eq!(x_of(&doc, &shape), dragged, "the drag goes on");
    let mods = ToolMods::default();
    let up = ToolPointer { action: PointerAction::Up, x: x + 60.0, y, mods, pressure: 1.0, zoom: 1.0, button: PointerButton::default(), clicks: 1 };
    doc.pointer(&up).unwrap();
    agent.moves(&mut doc, &shape).unwrap();
    assert_eq!((x_of(&doc, &shape), steps(&doc, "agent")), (dragged + 50.0, 2));
}

/// A version the person goes back to while a text is typed is a step of its own, over what was typed.
#[test]
fn a_version_put_back_while_a_text_is_typed_is_its_own_step() {
    let (mut doc, id) = design();
    let saved = doc.snapshot().unwrap();
    let one = layers(&doc);
    rect(&mut doc, 40.0);
    doc.execute("text.edit.begin", json!({ "id": id, "caret": 3 })).unwrap();
    KitTools::text(&mut doc, " two", 1.0).unwrap();
    doc.restore_state(&saved, &kition_design_engine::kdm::local_person()).unwrap();
    assert_eq!((characters(&doc, &id), layers(&doc)), ("one".to_owned(), one));
    doc.execute("text.edit.end", json!({})).unwrap();
    assert!(doc.undo().unwrap().0);
    assert_eq!((characters(&doc, &id), layers(&doc)), ("one two".to_owned(), one + 1), "the restore alone");
    assert!(doc.undo().unwrap().0);
    assert_eq!((characters(&doc, &id), layers(&doc)), ("one".to_owned(), one + 1), "then the typing");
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
