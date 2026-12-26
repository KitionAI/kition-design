//! # kition-design-kit
//!
//! The Design engine for Kition's in-page editor, on the Kition SDK (engine contract 1).
//! [`DesignDocument`] implements [`KitDocument`] for a Kition Design design (`.kdesign`, and the files the
//! engine imports from bytes: `.fig`, REST API file `.json`, `.sketch`, `.svg`, and raster
//! images), and [`KitTools`](kition_kit::tools::KitTools) for the engine's own pointer tools, so
//! the host runs the Move, Frame, shape, Pen, Pencil, Text and Comment tools unchanged.
//!
//! **Document pixels.** A Design page is an infinite canvas. The document frame ([`area::Area`]) is
//! the current page's content (its top-level layers' render bounds) with a margin of
//! [`area::MARGIN`] canvas units on every side, out to whole [`area::CHUNK`]s of 1000 × 1000
//! canvas units, at least [`area::MIN_WIDTH`] × [`area::MIN_HEIGHT`]; an empty page is that size
//! at the canvas origin. Document pixel (0, 0) is
//! canvas point (`area.x`, `area.y`) and one document pixel is one canvas unit; `inspect().area`
//! says where the frame is, and the frame moves when the content grows past it. The frame depends
//! on the document only (never on the selection, the view or the tool), so a saved file reopens to
//! the same pixels.
//!
//! The engine draws its canvas chrome in its UI upstream; here selection outlines, handles, the
//! hover outline, the marquee, smart guides, pen and vector edit points and the text caret are
//! engine overlays ([`overlays`]), and what overlays cannot express (frame name labels, the size
//! pill, auto layout padding and gap handles, rulers) is the `chrome` extra ([`chrome`]). The
//! editor's panels read the engine through the `query` extra ([`query`]), with canvas marks the
//! upstream UI computed itself (prototype connections, comment pins, gradient, crop and blur
//! handles) as queries too ([`canvas`]), and pictures only the engine can draw (layer thumbnails,
//! text in its own font, the eyedropper's colour) as extras ([`preview`]).
//!
//! **Gestures and the view** ([`view`]): `beginInteraction(label)`, `commitInteraction()` and
//! `cancelInteraction()` make a continuous edit (a number scrub, a colour drag, a handle drag) one
//! undo step; `setViewport(x, y, width, height, zoom)` tells the engine the editor's view,
//! `setPlatform(mac)` the keyboard's platform (the text keys' motions), and
//! `viewTarget(command, params)` answers where a View menu zoom command takes it.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod acts;
mod addressing;
pub mod agent;
pub mod agent_text;
pub mod area;
pub mod canvas;
pub mod check;
pub mod chrome;
pub mod collab;
mod commands;
mod context;
mod damage;
mod face;
mod files;
mod fonts;
pub mod libraries;
pub mod lists;
mod live;
pub mod overlays;
pub mod panels;
mod params;
pub mod player;
pub mod preview;
pub mod query;
mod render;
mod rests;
mod tools;
pub mod view;
#[cfg(test)]
mod viewer_tests;

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use kition_design_engine::Session;
use kition_design_engine::file_access::{Roots, confined};
use kition_kit::{KitCommand, KitDocument};
use serde_json::{Value, json};

pub use area::Area;

/// Commands whose file parameters the engine reads through lent files (`kition-design`'s SANDBOXED
/// list): none. The engine never reaches the file system here (every call runs confined to no
/// folder at all, [`no_files`]), so a command naming a path fails.
pub const SANDBOXED: &[&str] = &["image.place"];

/// The editor's state in [`KitDocument::inspect`], as JSON Pointers: the current page and what
/// inspect reports of it (its layer tree, its background, the document frame and the area the
/// editor opens on, its content bounds), the selection and its bounds, the tool, the text and
/// vector edit modes, the interaction under way and the hovered layer. It describes the editing
/// session, not the design, so a headless host leaves it out of what an agent reads
/// (`kition_headless::KitInfo::volatile`) and `testing::check_context` does not compare it; every
/// page's own facts are in `/pages`, and `page.inspect` lists any page's layers.
pub const EDITOR_STATE: &[&str] = &[
    "/page",
    "/tree",
    "/background",
    "/area",
    "/initialArea",
    "/contentArea",
    "/selection",
    "/selectionArea",
    "/tool",
    "/editing",
    "/textEdit",
    "/vectorEdit",
    "/interaction",
    "/hover",
    "/contentRevision",
];

/// The native extension.
pub const EXTENSION: &str = "kdesign";

/// One open Kition Design design.
pub struct DesignDocument {
    /// A host-mounted viewer checks Design's own mutation declarations on every command.
    viewer: bool,
    session: Session,
    /// The zoom of the last tool event, for the overlays a command run since needs.
    zoom: f64,
    /// The document frame held while a pointer gesture runs, so the document does not move under
    /// the pointer when the gesture grows the content; the frame follows the content again when
    /// the gesture ends.
    held: Option<Area>,
    /// The editor opened the engine's interaction ([`DesignDocument::begin_interaction`]).
    interaction: bool,
    /// The person's commands since the editor's interaction began, to run again on top of a change
    /// made by someone else meanwhile ([`DesignDocument::aside`]).
    pub(crate) replay: Vec<(String, Value)>,
    /// The editor told the engine its view ([`DesignDocument::set_viewport`]): the view's centre is
    /// the editor's, not the last pointer position.
    viewport: bool,
    /// The prototype player, while one plays ([`player`]).
    pub(crate) player: Option<Box<player::Player>>,
    /// The `kit.design` KDM schema the document's KDM state reads ([`collab`]).
    pub(crate) schema: Arc<kition_kit::kdm::Schema>,
    /// The library files the engine reads: what the editor lent, else the host's lent files
    /// ([`libraries`]).
    pub(crate) libraries: Arc<libraries::LentLibraries>,
    /// The editor states [`KitDocument::editor_state`] answered, for
    /// [`KitDocument::restore_editor_state`] ([`context`]); shared with the design's file read
    /// again and with its planning copies.
    kept: context::Kept,
    /// The tool the editor was last told is chosen (its own choice or a `switchTool`): a command
    /// that changes the tool (`tool.rectangle` from a panel or an agent) is told on the next answer.
    told_tool: kition_design_engine::tools::ToolId,
    /// The hovered layer the editor was last told of (`canvas.hover`, [`crate::tools`]).
    told_hover: Option<kition_design_doc::NodeId>,
    /// The revision whose chrome and selection geometry a gesture's answer last carried
    /// (`canvas.chrome`, `canvas.gesture`); none outside a gesture.
    told_gesture: Option<u64>,
    /// Whether the editor was last told the drag under way pans the view at the canvas's edge
    /// (`drag.autopan`, [`crate::tools`]).
    told_autopan: bool,
    removed_edits: u64,
    /// The design's text was looked through for the fonts it needs since it last changed from
    /// outside ([`DesignDocument::fonts_needed`]).
    fonts_looked: std::cell::Cell<bool>,
    /// The last inspected copy-on-write content and its revision, also for hosts without a KDM state.
    inspected_content: RefCell<(Weak<kition_design_doc::Document>, u64)>,
    /// The area the last tool event changed, for its answer's `damage` ([`damage`]).
    damage: Option<kition_kit::tools::ToolDamage>,
    /// The keyboard's platform the editor reported ([`DesignDocument::set_platform`]): text keys
    /// move by word with Alt on a Mac, with Ctrl elsewhere. A Mac until told.
    platform: kition_design_engine::keymap::Platform,
}

/// Runs `f` with the engine's file access confined to no folder: in a page there is no file system
/// anyway, and the headless kit must never read or write files on an agent's behalf.
pub(crate) fn no_files<R>(f: impl FnOnce() -> R) -> R {
    let none = Roots::new(&[], &[]).ok().map(Arc::new);
    confined(none.as_ref(), f)
}

fn engine_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The KDM state a `.kdesign` file embeds, or `None` for an import: the function headless
/// `DesignFiles` reads a file's identity with.
fn kdm_state_of(file: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let entries = kition_design_format::kdm_state_entries(file).map_err(|error| error.to_string())?;
    kition_design_kdm::file::embedded_kdm_state(&entries).map_err(|error| error.to_string())
}

/// `file` holding the KDM state `snapshot` in place of its own, as headless `DesignFiles` writes it.
fn with_kdm_state(file: &[u8], snapshot: &[u8]) -> Result<Vec<u8>, String> {
    let entries = kition_design_kdm::file::fork_entries(snapshot).map_err(|error| error.to_string())?;
    kition_design_format::replace_kdm_state(file, &entries).map_err(|error| error.to_string())
}

/// The lower-case extension of `name`.
pub(crate) fn extension(name: &str) -> String {
    std::path::Path::new(name).extension().map(|ext| ext.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// The file name without folder and extension.
fn title_of(name: &str) -> String {
    let stem = std::path::Path::new(name).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.trim().is_empty() { "Untitled".to_owned() } else { stem }
}

/// Whether this process serves Kition's agent tools ([`serve_agents`]).
static SERVES_AGENTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says this process is the kit executable for agents (`kition-design`): what it reads out names
/// pages and layers by their ids (`page:<n>`, `shape:<n>`), as its commands take them. The
/// person's editor (this crate in a page) keeps the engine's numbers.
pub fn serve_agents() {
    SERVES_AGENTS.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The extensions [`DesignDocument::open`] reads.
pub const OPENS: &[&str] = &["kdesign", "fig", "json", "sketch", "svg", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];

/// The largest file opened (the engine's own `.fig` and zip readers cap what they inflate).
const MAX_FILE: usize = 1 << 30;

impl DesignDocument {
    /// Refuses a parameter `command` does not take (a typo or a guessed name) before it runs,
    /// naming the one it resembles, instead of running without it (engine rule E7a). The schemas
    /// are the ones the catalogue offers agents, read once.
    pub(crate) fn refuse_unknown(&self, command: &str, params: &Value) -> Result<(), String> {
        static SCHEMAS: std::sync::OnceLock<std::collections::HashMap<String, Value>> = std::sync::OnceLock::new();
        let schemas = SCHEMAS.get_or_init(|| self.catalogue(false).into_iter().filter_map(|command| Some((command.id, command.schema?))).collect());
        schemas.get(command).map_or(Ok(()), |schema| kition_kit::schema::refuse_unknown(command, schema, params))
    }

    /// The document of an opened session, with its KDM state (engine contract 2, [`collab`]).
    fn from_session(mut session: Session) -> Result<Self, String> {
        let schema = kition_design_kdm::schema().map_err(engine_error)?;
        if let Ok(ds) = session.ds_mut() {
            let mut taken: std::collections::HashSet<_> = ds.doc.ids().map(|n| n.0).collect();
            if ds.doc.comments.iter().any(|c| !taken.insert(c.id)) {
                kition_design_kdm::repair_comment_ids(Arc::make_mut(&mut ds.doc));
                ds.saved_as_committed();
            }
        }
        session.enable_kdm();
        let libraries = Arc::new(libraries::LentLibraries::default());
        session.libraries.lend(Some(libraries.clone() as Arc<dyn kition_design_engine::library::LibraryFiles>));
        Ok(Self {
            session,
            viewer: false,
            zoom: 1.0,
            held: None,
            interaction: false,
            replay: Vec::new(),
            viewport: false,
            player: None,
            schema,
            libraries,
            kept: context::Kept::default(),
            told_tool: kition_design_engine::tools::ToolId::Move,
            told_hover: None,
            told_gesture: None,
            told_autopan: false,
            removed_edits: 0,
            fonts_looked: std::cell::Cell::new(false),
            inspected_content: Default::default(),
            damage: None,
            platform: kition_design_engine::keymap::Platform::Mac,
        })
    }

    /// Tells the engine the keyboard's platform (`mac`: macOS, else Windows or Linux), as the page
    /// reports it: the text keys' motions follow it (Alt+Left by word on a Mac, Ctrl+Left
    /// elsewhere). Never changes the document.
    pub fn set_platform(&mut self, mac: bool) {
        self.platform = if mac { kition_design_engine::keymap::Platform::Mac } else { kition_design_engine::keymap::Platform::Other };
    }

    /// The engine session (read access, for tests and hosts).
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Whether what this document reads out goes to an agent: in the kit executable for agents,
    /// or while an agent's command runs.
    pub(crate) fn reads_for_agent(&self) -> bool {
        SERVES_AGENTS.load(std::sync::atomic::Ordering::Relaxed) || self.is_agent()
    }

    /// [`KitDocument::inspect`]'s reads, for an agent (`for_agent`: pages by their ids) or for the
    /// person's editor (the engine's numbers).
    pub(crate) fn inspected(&self, for_agent: bool) -> Result<Value, String> {
        let ds = self.ds()?;
        let doc = &ds.doc;
        let area = self.area();
        let pages: Vec<Value> = doc
            .pages
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                doc.node(*id).map(|page| {
                    if for_agent {
                        json!({ "id": face::ids::typed(doc, *id), "name": page.name, "layers": page.children.len() })
                    } else {
                        json!({ "id": id, "index": index, "name": page.name, "layers": page.children.len() })
                    }
                })
            })
            .collect();
        // A weak reference distinguishes successive allocations even across undo and preview.
        // It observes in-place edits through Arc::make_mut without retaining a document snapshot.
        let mut content = self.inspected_content.borrow_mut();
        let current = Arc::downgrade(doc);
        if !content.0.ptr_eq(&current) {
            content.0 = current;
            content.1 += 1;
        }
        let selection_bounds = doc.bounds_of(&ds.selection).map(|b| area.rect_json(b));
        let first_frame = doc
            .node(ds.page)
            .and_then(|page| page.children.iter().find_map(|c| doc.node(*c).filter(|n| n.kind.is_frame_like() && n.visible).map(|n| n.id)))
            .and_then(|id| doc.world_bounds(id));
        Ok(json!({
            // The person's (engine rule E14a), a pen path's anchors with them.
            "canUndo": self.can_undo(),
            "removedEdits": self.removed_edits,
            "contentRevision": content.1,
            "canRedo": self.can_redo(),
            "name": doc.name,
            "kind": doc.kind.id(),
            "area": area.to_json(),
            "page": ds.page,
            "pages": pages,
            "background": query::page_background(doc, ds.page).to_css_hex(),
            "selection": ds.selection,
            "selectionArea": selection_bounds,
            "layers": doc.nodes().filter(|n| !n.is_page()).count(),
            // The current page's layers as the Layers panel lists them (at most 500).
            "tree": kition_design_engine::inspect::layer_tree(doc, ds.page, 500).0,
            "tool": self.session.tool.tool.id(),
            // A pointer gesture runs (a drag, a resize, a marquee): the editor holds its panels until it ends.
            "gesture": self.session.tool.busy(),
            "editing": if ds.text_edit.is_some() { "text" } else if ds.vector_edit.is_some() { "vector" } else { "none" },
            "textEdit": ds.text_edit.as_ref().map(|te| json!({ "id": te.id, "caret": te.caret, "anchor": te.anchor })),
            "vectorEdit": ds.vector_edit.as_ref().map(|ve| json!({ "id": ve.id, "tool": ve.tool.id() })),
            "initialArea": first_frame.or_else(|| doc.page_content_bounds(ds.page)).map(|b| area.rect_json(b)),
            "colorProfile": doc.color_profile.id(),
            "undo": self.session.undo_labels(1).first(),
            "interaction": self.interaction_label(),
            "hover": ds.hover,
            "contentArea": doc.page_content_bounds(ds.page).map(|b| area.rect_json(b)),
        }))
    }

    pub(crate) fn ds(&self) -> Result<&kition_design_engine::DocState, String> {
        self.session.ds().map_err(engine_error)
    }

    /// The document frame on the current page.
    pub fn area(&self) -> Area {
        self.held.unwrap_or_else(|| self.ds().map_or_else(|_| Area::empty(), |ds| Area::of(&ds.doc, ds.page)))
    }

    /// The document frame on `page`: the current page's ([`DesignDocument::area`]) for the current
    /// page or none, else that page's own (what it is once that page is the current one).
    pub fn area_on(&self, page: Option<kition_design_doc::NodeId>) -> Area {
        match (page, self.ds()) {
            (Some(page), Ok(ds)) if page != ds.page && ds.doc.pages.contains(&page) => Area::of(&ds.doc, page),
            _ => self.area(),
        }
    }

    /// Runs an engine command (file access confined to nothing; a panic in the command is the
    /// engine's `Internal` error and the document is rolled back), with the UI requests it made.
    fn run(&mut self, command: &str, params: &Value) -> Result<Value, String> {
        let session = &mut self.session;
        let result = no_files(|| session.execute(command, params)).map_err(engine_error);
        let requests = std::mem::take(&mut self.session.ui_requests);
        let mut value = result?;
        if !requests.is_empty() {
            let shown: Vec<Value> = requests.into_iter().map(|request| json!({ "kind": request.kind, "data": request.data })).collect();
            match value.as_object_mut() {
                Some(object) => {
                    object.insert("uiRequests".into(), Value::Array(shown));
                }
                None => value = json!({ "result": value, "uiRequests": shown }),
            }
        }
        Ok(value)
    }

    /// `edit.undo` / `edit.redo` in an undo scope (engine contract 2 E14a): `scope` (`person` or
    /// `agent`), else the scope of who runs it ([`collab`]); the agent's undo takes back only the
    /// agent's steps and keeps the person's later work, and the other way round.
    fn history(&mut self, command: &str, params: &Value) -> Result<Value, String> {
        let scope = match params.get("scope") {
            None | Some(Value::Null) => Value::Null,
            Some(Value::String(scope)) if scope == "person" || scope == "agent" => Value::String(scope.clone()),
            Some(other) => return Err(format!("invalid-params: `scope` must be \"person\" or \"agent\", not {other}")),
        };
        let result = self.run(command, &json!({ "scope": scope }))?;
        let done = result.get("undone").or_else(|| result.get("redone")).and_then(Value::as_bool).unwrap_or(false);
        Ok(json!({ "done": done }))
    }
}

/// Why a file does not open.
pub(crate) struct NotOpened {
    pub(crate) why: String,
    /// It is a newer Kition Design's.
    pub(crate) newer: bool,
}

impl From<String> for NotOpened {
    fn from(why: String) -> Self {
        Self { why, newer: false }
    }
}

impl From<NotOpened> for String {
    fn from(error: NotOpened) -> Self {
        error.why
    }
}

/// Opens `name` (`bytes`) in a new session as [`KitDocument::open`] does, the bridge still off and
/// the document clean.
pub(crate) fn open_session(name: &str, bytes: &[u8]) -> Result<Session, NotOpened> {
    let ext = extension(name);
    if !OPENS.contains(&ext.as_str()) {
        return Err(format!("Design opens {} files, not {name:?}", OPENS.iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join(", ")).into());
    }
    if bytes.is_empty() {
        return Err(format!("{name} is empty").into());
    }
    if bytes.len() > MAX_FILE {
        return Err(format!("{name} is larger than {} MiB", MAX_FILE >> 20).into());
    }
    let mut session = Session::empty();
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    no_files(|| session.execute("file.open", &json!({ "name": name, "data": data })))
        .map_err(|error| NotOpened { newer: matches!(error, kition_design_engine::EngineError::NewerFile(_)), why: error.to_string() })?;
    session.ui_requests.clear();
    if session.ds().is_err() {
        return Err(format!("{name} opened no document").into());
    }
    // An import is a new document from the file; the native file is as it was read.
    if let Ok(ds) = session.ds_mut() {
        ds.saved_as_committed();
    }
    Ok(session)
}

impl KitDocument for DesignDocument {
    /// Opens a `.kdesign` design, or imports a `.fig` file, a REST API file `.json`, a `.sketch`
    /// file, an SVG, or a picture: `name`'s extension picks the reader (`.kdesign` also tries the
    /// import formats, as upstream's open does).
    fn open(name: &str, bytes: &[u8]) -> Result<Self, String> {
        Self::from_session(open_session(name, bytes)?)
    }

    /// A new design titled after `name`: one page holding one `width × height` frame at the
    /// canvas origin (upstream's "New design file" with a first frame, so the document has a
    /// size).
    fn create(name: &str, width: u32, height: u32) -> Result<Self, String> {
        let mut session = Session::with_document(kition_design_doc::Document::new(title_of(name)));
        let (w, h) = (f64::from(width.clamp(1, 100_000)), f64::from(height.clamp(1, 100_000)));
        no_files(|| session.execute("frame.add", &json!({ "x": 0, "y": 0, "width": w, "height": h }))).map_err(engine_error)?;
        session.ui_requests.clear();
        session.set_selection(Vec::new());
        if let Ok(ds) = session.ds_mut() {
            ds.history.undo.clear();
            ds.history.redo.clear();
            ds.saved_as_committed();
        }
        session.journal.clear();
        session.last_command = None;
        Self::from_session(session)
    }

    fn width(&self) -> u32 {
        self.area().width
    }

    fn height(&self) -> u32 {
        self.area().height
    }

    fn revision(&self) -> u64 {
        self.ds().map_or(0, |ds| ds.revision)
    }

    fn dirty(&self) -> bool {
        self.ds().is_ok_and(kition_design_engine::DocState::is_dirty)
    }

    fn render(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<Vec<u8>, String> {
        render::render(self, x, y, scale, width, height)
    }

    fn render_area(&self, x0: i32, y0: i32, x1: i32, y1: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
        render::render_area(self, x0, y0, x1, y1, width, height)
    }

    /// Runs `command`. An agent's command that names what it acts on (layers, a parent, a page)
    /// acts on the page it names and leaves the current page, the selection, the view, the edit
    /// modes and the tool as they were, also when it fails; what it made on the current page
    /// becomes the selection, for the run's next step. Only the commands whose work is moving the
    /// editor ([`context::moves_the_editor`]: `select.*`, `page.select`, `page.go`, `view.*`,
    /// `tool.*`, the edit modes) keep their effect. A person's commands run as they always did.
    fn execute(&mut self, command: &str, params: Value) -> Result<Value, String> {
        let params = if params.is_null() { json!({}) } else { params };
        if !params.is_object() {
            return Err("invalid-params: params must be an object".into());
        }
        // Some selection commands change paints. A shared host may classify the whole
        // select namespace as navigation. Refuse before a command reaches the KDM state.
        if self.viewer && !(command == "file.properties" && params.get("set").is_none()) {
            let writes = kition_design_engine::find_command(command).is_some_and(|spec| commands::mutates(&self.session, spec));
            // Besides the writes: starting to type, previews, and reading threads (opening one
            // marks it read: the person's own read state, not in the file, so no write). Marking
            // threads unread stays open: the editor restores the person's kept read state with it.
            let reads_threads = matches!(command, "comment.goto" | "comment.next" | "comment.previous")
                || (command == "comment.markRead" && params.get("read").and_then(Value::as_bool) != Some(false));
            if writes || reads_threads || matches!(command, "text.edit.begin" | "text.edit.preedit" | "text.preview") {
                return Err(format!("{command}: the design is read-only"));
            }
            // A viewer doesn't work inside groups and frames: Select all selects the page's top
            // level, not the siblings of what is selected.
            if command == "edit.selectAll" {
                self.session.set_selection(Vec::new());
            }
        }
        if self.is_agent() || self.listed(command) {
            return self.execute_for_agent(command, &params);
        }
        // The face's own commands: the person's editor names layers by the engine's numbers, as
        // in every other command; they are run as an agent's, by their ids.
        if face::kept::OWN.contains(&command) {
            let params = face::ids::typed_layers(&self.ds()?.doc, &params);
            return face::kept::run(self, command, &params);
        }
        self.refuse_unknown(command, &params)?;
        if agent::owns(command) {
            return agent::run(self, command, &params);
        }
        self.run_offered(command, params)
    }

    /// The editor's state besides the design (the current page, the selection, the view, the
    /// text and vector edit modes, the tool), kept by the document and answered as
    /// `{snapshot, page, selection}` ([`context`]).
    fn editor_state(&self) -> Value {
        self.take_editor_state()
    }

    /// Puts back what [`KitDocument::editor_state`] answered; no edit. A page or layer the run
    /// deleted is dropped. A state taken on the design this one replaces or copies (its file read
    /// again, a planning copy) is refused unless every active page, target and mode resolves here
    /// (`deleted active target 12`).
    fn restore_editor_state(&mut self, saved: &Value) -> Result<(), String> {
        self.put_back(saved)
    }

    /// The design's file read again (`self`) takes the editor states kept by the design it
    /// replaces, so the host can restore the previous editor state here and every active target
    /// is checked against the file as it is now.
    fn carry_kdm_state_objects(&mut self, previous: &Self) -> Result<(), String> {
        self.viewer |= previous.viewer;
        self.share_kept(previous);
        Ok(())
    }

    /// Takes in another program's save of this clean design: the editor state must resolve on
    /// `fresh` (else the reason, nothing changed), then only the file's difference is written,
    /// as one `import` transaction outside both undo histories, which stay
    /// (`Session::reconcile_reread`).
    fn reconcile_reread(&mut self, fresh: &Self) -> Result<bool, String> {
        self.state_resolves_on(fresh)?;
        self.session.reconcile_reread(fresh.ds()?).map_err(engine_error)?;
        self.share_kept(fresh);
        Ok(true)
    }

    /// A copy for planning a guarded run: the same pages, layers and their ids, the same KDM state
    /// identities and blobs, the editor state, clipboard, preferences and lent libraries; its own
    /// KDM state, an empty undo history, no player and no file access.
    fn fork_for_premises(&self) -> Result<Self, String> {
        let kdm = self.session.kdm().ok_or("premise planning needs the design's KDM state")?;
        let snapshot = kdm.snapshot().map_err(engine_error)?;
        let blobs = kdm.blobs().clone();
        let mut copy = rests::scratch(self)?;
        copy.session.attach_kdm_state(&snapshot, blobs).map_err(engine_error)?;
        copy.session.enable_kdm();
        if let Ok(ds) = copy.session.ds_mut() {
            ds.history.undo.clear();
            ds.history.redo.clear();
        }
        copy.share_kept(self);
        Ok(copy)
    }

    /// Sets the page a call acts on (`part`: `{pageId}` or `{page}`) and the layers it acts on
    /// there (`on`), as [`context`] describes; refuses what the design lacks and `time`. No edit.
    fn set_context(&mut self, context: &kition_kit::CallContext) -> Result<(), String> {
        self.set_call_context(context)
    }

    /// The design as JSON (cheap: it runs after every change): history, the document frame, the
    /// current page, the pages, the selection and the area it covers (`selectionArea`) in document pixels, the tool and the
    /// editing modes, the area the editor opens on, the hovered layer (`hover`: id or null, shared
    /// by the canvas and the layers panel, see [`DesignDocument::set_hover`]) and the page's content
    /// (`contentArea`: the area the top-level layers cover in document pixels, null on an empty page).
    fn inspect(&self) -> Result<Value, String> {
        self.inspected(self.reads_for_agent())
    }

    /// What is in the design: its pages and layers, `empty` with no layer.
    fn summary(&self) -> String {
        let Ok(ds) = self.ds() else { return "empty".to_owned() };
        let count = |n: usize, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
        match ds.doc.nodes().filter(|node| !node.is_page()).count() {
            0 => "empty".to_owned(),
            layers => format!("{}, {}", count(ds.doc.pages.len(), "page"), count(layers, "layer")),
        }
    }

    /// The design as an agent reads it through the person's open editor (`ai/inspect`): what the
    /// headless kit answers its agent ([`serve_agents`]), pages by their ids (`page:<n>`) and
    /// without the editor's state (`kit.json` `engine.editorState`: the current page, the selection, the
    /// view), whatever this page's own switch says. The editor's own reads stay
    /// [`KitDocument::inspect`].
    fn agent_inspect(&self) -> Result<Value, String> {
        let mut read = self.inspected(true)?;
        if let Value::Object(map) = &mut read {
            for key in face::editor_state() {
                map.remove(key.trim_start_matches('/'));
            }
            // The person's last undo step's label, as the headless kit leaves it out too.
            map.remove("undo");
        }
        Ok(read)
    }

    /// The engine's commands with the upstream menus' titles, paths and shortcuts, as the person's
    /// editor runs them ([`DesignDocument::editor_commands`]); in the kit executable for agents
    /// ([`serve_agents`]), the agent's ([`KitDocument::agent_commands`]). Board-only commands
    /// (`board.*`, the board tools) stay listed for board files and are disabled on designs
    /// ([`commands`]).
    fn commands(&self) -> Vec<KitCommand> {
        self.catalogue(self.reads_for_agent())
    }

    /// The commands an agent is offered, in the kit executable and through the person's open
    /// editor (`ai/commands`) alike: each command an agent runs in its one form ([`face::kept`]).
    fn agent_commands(&self) -> Vec<KitCommand> {
        self.catalogue(true)
    }

    fn disabled_commands(&self) -> Vec<String> {
        commands::disabled(&self.session)
    }

    /// What an agent's write rests on ([`rests`]), its objects named by their tool ids
    /// (`shape:<n>`, `page:<n>`), as the object model names them.
    fn under(&self, command: &str, params: &Value) -> Result<Option<kition_kit::Under>, String> {
        let doc = self.ds()?.doc.clone();
        let given = face::hooks::engine_numbers(params);
        let order = face::kept::neighbour_order(&doc, command, &given);
        let (command, params) = face::kept::plan(&doc, command, &given);
        let mut under = rests::under(self, &command, &params)?;
        if let Some(order) = order {
            under.get_or_insert_with(kition_kit::Under::default).orders.push(order);
        }
        Ok(under.map(|under| face::hooks::tool_under(&doc, under)))
    }

    fn covered(&self, command: &str, params: &Value, objects: &[kition_kit::CoveredAsk]) -> Result<Option<kition_kit::CoveredAt>, String> {
        let doc = self.ds()?.doc.clone();
        let (command, params) = face::kept::plan(&doc, command, &face::hooks::engine_numbers(params));
        let objects = face::hooks::engine_asks(objects);
        Ok(rests::resolve::covered(self, &command, &params, &objects)?.map(|at| face::hooks::tool_covered(&doc, at)))
    }

    fn derived(&self, ids: &[Value], names: &[String]) -> Result<Vec<kition_kit::DerivedValues>, String> {
        let doc = self.ds()?.doc.clone();
        let numbers: Vec<Value> = ids.iter().map(face::ids::engine_value).collect();
        Ok(rests::resolve::derived(self, &numbers, names)?
            .into_iter()
            .map(|mut values| {
                values.id = face::ids::tool_value(&doc, &values.id);
                for (name, value) in values.values.iter_mut() {
                    face::ids::typed_derived(&doc, name, value);
                }
                values
            })
            .collect())
    }

    fn carried(&self, ids: &[Value], changes: &[Value]) -> Result<Vec<kition_kit::Carried>, String> {
        let doc = self.ds()?.doc.clone();
        let numbers: Vec<Value> = ids.iter().map(face::ids::engine_value).collect();
        // The changes name their objects by their tool ids too.
        let changes: Vec<Value> = changes
            .iter()
            .map(|change| {
                let mut change = change.clone();
                if let Some(id) = change.get("id").map(face::ids::engine_value) {
                    change["id"] = id;
                }
                change
            })
            .collect();
        Ok(rests::resolve::carried(self, &numbers, &changes)?
            .into_iter()
            .map(|mut carried| {
                carried.id = face::ids::tool_value(&doc, &carried.id);
                carried
            })
            .collect())
    }

    /// The design as `.kdesign` bytes: its content (the KDM state's `content.json`: no version, no
    /// history, kition-sdk data model 7.4) and the images it uses. Other extensions are exports
    /// (`file.export`), not saves.
    fn save(&self, name: Option<&str>) -> Result<Vec<u8>, String> {
        if let Some(name) = name {
            let ext = extension(name);
            if !ext.is_empty() && ext != EXTENSION {
                return Err(format!("saving as .{ext} is an export (file.export); save the design as .{EXTENSION}"));
            }
        }
        let ds = self.ds()?;
        kition_design_engine::cmd::file::file_bytes(ds).map_err(engine_error)
    }

    /// A `.kdesign` as a new document (`KitTemplates 1.0` TI1): its KDM state copied under a new
    /// id with no history, through the functions the headless executable's `file.identity` and
    /// `file.fork` use (`DesignFiles`), so a page forks as headless does. An import holds no KDM
    /// state and comes back as it was.
    fn fork_file(bytes: &[u8], _format: &str) -> Result<Vec<u8>, String> {
        let schema = kition_design_kdm::schema().map_err(|error| format!("the kit.design schema: {error}"))?;
        kition_kit::session::fork_embedded(bytes, schema, kdm_state_of, with_kdm_state)
    }

    /// A design made from a template (`KitTemplates 1.0` TI5): a `.kdesign` keeps its comment
    /// threads in its KDM state, so they are left out unless the caller keeps them. The file has
    /// no template format, no times, no revision and no properties: everything else stays.
    fn instantiate_format(
        bytes: &[u8],
        format: &str,
        params: &kition_kit::template::InstantiateFormatParams,
    ) -> Result<kition_kit::template::InstantiatedFormat, kition_kit::template::TemplateError> {
        let schema =
            kition_design_kdm::schema().map_err(|error| kition_kit::template::TemplateError::invalid(format!("the kit.design schema: {error}")))?;
        kition_kit::session::instantiate_embedded(bytes, format, params, schema, kdm_state_of, with_kdm_state)
    }

    fn exports() -> Vec<&'static str> {
        let mut formats = kition_design_engine::cmd::file::EXPORT_FORMATS.to_vec();
        formats.push("mp4");
        formats
    }

    fn package_resources(&self) -> Vec<String> {
        kition_kit::resources::paths(kition_kit::resources::FONTS, self.fonts_needed())
    }

    fn package_resources_to_open(name: &str, bytes: &[u8]) -> Vec<String> {
        kition_kit::resources::paths(kition_kit::resources::FONTS, fonts::to_open(name, bytes))
    }

    fn add_package_resource(path: &str, bytes: Vec<u8>) -> bool {
        kition_kit::resources::file_of(kition_kit::resources::FONTS, path).is_some_and(|file| kition_design_text::package::add(file, bytes) > 0)
    }

    /// Only the kit's fonts: a command measures its text, so it waits for them.
    fn command_fonts(&self, command: &str, params: &Value) -> Vec<kition_kit::fonts::FontUse> {
        Self::want_command_fonts(command, params).into_iter().map(kition_kit::fonts::FontUse::family).collect()
    }

    fn export(&self, format: &str, options: &Value) -> Result<Vec<u8>, String> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        if !Self::exports().contains(&format) {
            return Err(format!("unsupported export format {format}"));
        }
        let mut params = if options.is_null() { json!({}) } else { options.clone() };
        let fields = params.as_object_mut().ok_or("export options must be an object")?;
        fields.insert("format".into(), json!(format));
        self.refuse_unknown("file.export", &params)?;
        if format == "mp4" {
            return self.prototype_movie(&params);
        }
        player::reject_timing(&params)?;
        let answer = query::read(self, "file.export", &params)?;
        let data = answer.get("data").and_then(Value::as_str).ok_or("export requires a single file")?;
        STANDARD.decode(data).map_err(|e| e.to_string())
    }

    fn mark_saved(&mut self) {
        if let Ok(ds) = self.session.ds_mut() {
            ds.mark_saved();
        }
    }

    /// What is wrong with the design, errors first, every code in [`check::CATALOGUE`] ([`check`]);
    /// in the kit executable for agents as an agent reads it.
    fn check(&self) -> Vec<kition_kit::diagnostics::Diagnostic> {
        if self.reads_for_agent() { self.agent_check() } else { self.found() }
    }

    /// The check as an agent reads it: every `fix` a step `design_run` takes ([`face::fixes`]).
    fn agent_check(&self) -> Vec<kition_kit::diagnostics::Diagnostic> {
        self.ds().map(|ds| face::fixes::for_agent(&ds.doc, self.found())).unwrap_or_default()
    }
}

impl DesignDocument {
    /// What the check finds, its fixes as the person's editor runs them.
    fn found(&self) -> Vec<kition_kit::diagnostics::Diagnostic> {
        let unreadable = libraries::unreadable(self);
        self.ds().map(|ds| check::check_libraries(&ds.doc, &unreadable)).unwrap_or_default()
    }
}

impl DesignDocument {
    /// The person's catalogue: every command as the engine and the person's editor take it, with
    /// its parameters' schema ([`KitDocument::agent_commands`] is the agent's).
    #[must_use]
    pub fn editor_commands(&self) -> Vec<KitCommand> {
        self.catalogue(false)
    }

    /// Whether an agent runs `command`: one of the kept commands ([`face::kept`]) or of the ones
    /// shared with the person as they are ([`face::PASSED`]). Every other command is refused to
    /// an agent (the allow-list `execute_for_agent` applies).
    #[must_use]
    pub fn offered_to_agents(command: &str) -> bool {
        face::kept::kept(command).is_some() || face::PASSED.contains(&command)
    }

    /// The kit's commands: the engine's with the upstream menus' titles, paths and shortcuts, and
    /// the binding's own. With `face`, the commands an agent runs are listed as an agent writes
    /// them ([`face::kept`]); without, as the engine and the person's editor take them. Board-only
    /// commands (`board.*`, the board tools) stay listed for board files and are disabled on
    /// designs ([`commands`]).
    pub(crate) fn catalogue(&self, face: bool) -> Vec<KitCommand> {
        let mut commands: Vec<kition_kit::KitCommand> = {
            let mut list = commands::list(&self.session);
            list.extend(agent::commands(self.session.ds().is_ok()));
            list
        };
        agent_text::apply(&mut commands);
        if face {
            face::kept::catalogue(&mut commands, self.session.ds().is_ok());
        }
        for command in &mut commands {
            if face && face::kept::kept(&command.id).is_some() {
                addressing::declare(command);
                continue;
            }
            if face && let Some(schema) = face::comment_schema(&command.id) {
                command.schema = Some(Value::Object(schema));
                // The person's falls on the selected layer; an agent says where the thread is.
                if command.id == "comment.add" {
                    command.description = "Adds a comment thread with a body at `anchor` and answers its id.".to_owned();
                }
                command.reads = acts::reads_any(&command.id);
                command.targets = acts::targets_any(&command.id);
                addressing::declare(command);
                continue;
            }
            if let Some(schema) = command.schema.as_mut() {
                params::complete(&command.id, schema);
            }
            command.reads = acts::reads_any(&command.id);
            command.targets = acts::targets_any(&command.id);
            addressing::declare(command);
            if command.id == "library.place" {
                command.places = &["component", "x", "y"];
            } else if matches!(command.id.as_str(), "instance.swapAt" | "instance.place" | "library.swapAt" | "tool.place") {
                command.places = &["x", "y"];
                if command.id == "tool.place" {
                    command.places = &["tool", "x", "y"];
                }
            } else if command.id.starts_with("proto.") || command.id.starts_with("variable.") {
                command.places = &["expression", "condition", "expr", "action", "actions", "interaction", "blocks", "value", "values"];
            } else if command.id == "node.set" {
                // The pinned SDK reads place keys at the top level; nested paths are not followed.
                command.places = &["props"];
            } else if command.id == "style.renameFolder" {
                command.places = &["folder"];
            }
            if matches!(command.id.as_str(), "node.add" | "node.reparent" | "node.reorder" | "page.move") {
                command.places = &["index"];
            }
        }
        kition_kit::files::declare(&mut commands, files::FILES);
        commands
    }

    /// An agent's command ([`face`]), or a host's step through the tools: its ids turned into the
    /// engine's numbers, run on the page it names with the editor's state put back afterwards ([`DesignDocument::bracketed`]), and its
    /// answer's layers and pages named by their ids.
    fn execute_for_agent(&mut self, command: &str, params: &Value) -> Result<Value, String> {
        face::refuse_editor_only(command, params)?;
        if face::kept::kept(command).is_some() {
            return face::kept::run(self, command, params);
        }
        if !face::PASSED.contains(&command) {
            return Err(format!("unknown-command: {command} is not a command of this kit; design_commands lists them"));
        }
        self.refuse_unknown(command, params)?;
        let before = self.ds()?.doc.clone();
        let params = face::engine_params(&before, command, params)?;
        let answer = if agent::owns(command) {
            agent::run(self, command, &params)
        } else if !context::moves_the_editor(command) && context::names_target(&params) {
            let named = params.clone();
            self.bracketed(&named, |doc| doc.run_offered(command, params))
        } else {
            self.run_offered(command, params)
        }?;
        let after = self.ds().map(|ds| ds.doc.clone()).unwrap_or_else(|_| before.clone());
        Ok(face::agent_answer(&after, Some(&before), command, answer))
    }

    /// Runs an offered command (not one of the binding's own, [`agent`]).
    pub(crate) fn run_offered(&mut self, command: &str, params: Value) -> Result<Value, String> {
        if !commands::offered(command) {
            return Err(format!("unknown command {command}"));
        }
        if command == "command.batch" {
            agent::screen_batch(&params)?;
        }
        if command == "file.export" {
            if params.get("format").and_then(Value::as_str).is_some_and(|format| format.trim().eq_ignore_ascii_case("mp4")) {
                use base64::{Engine as _, engine::general_purpose::STANDARD};
                let bytes = self.prototype_movie(&params)?;
                return Ok(json!({"format":"mp4", "data":STANDARD.encode(bytes)}));
            }
            player::reject_timing(&params)?;
        }
        let result = match command {
            "edit.undo" | "edit.redo" => {
                self.end_open_interaction();
                self.history(command, &params)
            }
            _ => self.run(command, &params),
        };
        if self.interaction && result.is_ok() && self.replay.len() < view::MAX_REPLAY {
            self.replay.push((command.to_owned(), params));
        }
        if !self.session.tool.busy() {
            self.held = None;
        }
        result
    }
}

kition_kit::export_kit_document!(DesignDocument as "DesignDocument");
kition_kit::export_comment_members!(__kition_kit_export::WebDocument as "DesignDocument");
kition_kit::export_kit_tools!(DesignDocument as "DesignDocument");

/// Has this process draw with Inter and the files its host brings, as a page does, and never with the
/// machine's fonts: what the headless program does before it serves.
pub use kition_design_text::package::fonts_from_package;

impl DesignDocument {
    /// The design's file as a host saves it ([`KitDocument::save`]), for code that holds the
    /// document itself (tests, fixture builders).
    pub fn save_file(&mut self, name: Option<&str>) -> Result<Vec<u8>, String> {
        self.save(name)
    }

    /// The design as a `.kdesign` for another place: the document and its saved state stay as they
    /// are.
    pub fn copy_file(&self) -> Result<Vec<u8>, String> {
        kition_design_engine::cmd::file::copy_bytes(self.ds()?).map_err(engine_error)
    }

    /// `query(name, params)`: the editor's panels' answers ([`query`]).
    pub fn query(&self, name: &str, params: &Value) -> Result<Value, String> {
        query::query(self, name, params)
    }

    /// `chrome(zoom)`: the canvas chrome in document pixels ([`chrome`]). It also tells the engine
    /// where the frame labels are, so presses on them select their frames.
    pub fn chrome(&mut self, zoom: f64) -> Value {
        let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
        let (value, labels) = chrome::chrome(self, zoom);
        self.session.tool.labels = labels;
        value
    }

    /// One layer exported as `format` (`png`, `jpg`, `webp`, `svg`, `pdf`) at `scale`: the file
    /// bytes, as the Export section's button makes them. Never changes the document.
    pub fn export_node(&self, id: &str, format: &str, scale: f64) -> Result<Vec<u8>, String> {
        query::export_node(self, id, format, scale)
    }

    /// One layer exported with an export setting's options ([`query::export_node_with`]).
    pub fn export_node_with(&self, id: &str, params: &Value) -> Result<Vec<u8>, String> {
        query::export_node_with(self, id, params)
    }

    /// A brush's outline along a short line as SVG path data, as the brush menu's rows draw it
    /// ([`panels::stroke_preview_outline`]).
    pub fn stroke_preview_outline(&self, params: &Value) -> Result<String, String> {
        panels::stroke_preview_outline(params)
    }

    /// A PNG thumbnail of the first page (a picture for a host; never part of a `.kdesign`).
    pub fn thumbnail(&self) -> Result<Vec<u8>, String> {
        let ds = self.ds()?;
        kition_design_engine::cmd::file::thumbnail(&ds.doc).ok_or_else(|| "the first page is empty".to_owned())
    }

    /// Layer `id` as a PNG fitting a `size` × `size` square ([`preview::node_thumbnail`]).
    pub fn node_thumbnail(&self, id: &str, size: f64) -> Result<Vec<u8>, String> {
        preview::node_thumbnail(self, id, size)
    }

    /// Text in its own font as a PNG ([`preview::text_preview`]).
    pub fn text_preview(&self, params: &Value) -> Result<Vec<u8>, String> {
        preview::text_preview(self, params)
    }

    /// The colour the canvas shows at a document pixel ([`preview::sample_pixel`]).
    pub fn sample_pixel(&self, x: f64, y: f64, zoom: f64) -> Result<String, String> {
        preview::sample_pixel(self, x, y, zoom)
    }
}

/// Design's own additions to the exported class, for its editor.
#[cfg(target_arch = "wasm32")]
pub mod web {
    use kition_kit::wasm_bindgen::prelude::*;

    use crate::__kition_kit_export::WebDocument;

    fn error(message: String) -> JsError {
        JsError::new(&message)
    }

    #[wasm_bindgen(js_class = "DesignDocument", wasm_bindgen = kition_kit::wasm_bindgen)]
    impl WebDocument {
        /// The answer of panel query `name` (see `query.rs`) as JSON; `params` is a JSON object
        /// (an empty string is `{}`).
        pub fn query(&self, name: &str, params: &str) -> Result<String, JsError> {
            let params = kition_kit::parse_params(params).map_err(error)?;
            self.0.query(name, &params).map(|value| value.to_string()).map_err(error)
        }

        /// The canvas chrome at `zoom` (screen pixels per document pixel) as JSON (see
        /// `chrome.rs`).
        pub fn chrome(&mut self, zoom: f64) -> String {
            self.0.chrome(zoom).to_string()
        }

        /// Layer `id` exported as `format` at `scale`: the file's bytes.
        #[wasm_bindgen(js_name = exportNode)]
        pub fn export_node(&self, id: &str, format: &str, scale: f64) -> Result<Vec<u8>, JsError> {
            self.0.export_node(id, format, scale).map_err(error)
        }

        /// Layer `id` exported with an export setting's options; `params` is a JSON object
        /// `{ index?, setting?, format?, scale? }` (see `query.rs` `export_node_with`).
        #[wasm_bindgen(js_name = exportNodeWith)]
        pub fn export_node_with(&self, id: &str, params: &str) -> Result<Vec<u8>, JsError> {
            let params = kition_kit::parse_params(params).map_err(error)?;
            self.0.export_node_with(id, &params).map_err(error)
        }

        /// A brush's outline along a short line as SVG path data in CSS pixels; `params` is a
        /// JSON object `{ preset, width?, height? }` (see `panels.rs`).
        #[wasm_bindgen(js_name = strokePreviewOutline)]
        pub fn stroke_preview_outline(&self, params: &str) -> Result<String, JsError> {
            let params = kition_kit::parse_params(params).map_err(error)?;
            self.0.stroke_preview_outline(&params).map_err(error)
        }

        /// Outlines layer `id` on the canvas as the hover does (null or an empty string clears
        /// it); `inspect().hover` reads it back. Never moves the revision. `true` when it changed.
        #[wasm_bindgen(js_name = setHover)]
        pub fn set_hover(&mut self, id: Option<String>) -> Result<bool, JsError> {
            self.0.set_hover(id.as_deref()).map_err(error)
        }

        /// The pointer left the canvas with no button held: the hover's outline and measurements
        /// go (kit-editor calls it on the canvas's `pointerleave`). Answers like the other tool
        /// events.
        #[wasm_bindgen(js_name = pointerLeft)]
        pub fn pointer_left(&mut self, zoom: f64) -> Result<String, JsError> {
            let response = self.0.pointer_left(zoom);
            serde_json::to_string(&response).map_err(|problem| error(problem.to_string()))
        }

        /// Turns Dev Mode's tool state on or off (measure on hover, no handles, no editing of
        /// text or vectors); `true` when it changed.
        #[wasm_bindgen(js_name = setDevMode)]
        pub fn set_dev_mode(&mut self, on: bool) -> Result<bool, JsError> {
            self.0.set_dev_mode(on).map_err(error)
        }

        /// Lends the library file `path` (as the document names it, `query('library.files')`)
        /// that the editor read with the host: its `bytes`, or `null` when it can't be read.
        /// Never an edit; `true` when what the path reads changed (see `libraries.rs`).
        #[wasm_bindgen(js_name = nativeFile)]
        /// The design as a `.kdesign` file, for Save as Kition design of an imported file (`.fig`,
        /// `.sketch`): the native bytes; the document and its saved state stay as they are.
        pub fn native_file(&mut self) -> Result<Vec<u8>, JsError> {
            self.0.copy_file().map_err(error)
        }

        #[wasm_bindgen(js_name = lendLibrary)]
        pub fn lend_library(&mut self, path: &str, bytes: Option<Vec<u8>>) -> Result<bool, JsError> {
            self.0.lend_library(path, bytes.as_deref()).map_err(error)
        }

        /// Component (or set) `id` of enabled library `library` drawn to fit a `size` × `size`
        /// square, as a PNG (the Assets panel's library tiles).
        #[wasm_bindgen(js_name = libraryThumbnail)]
        pub fn library_thumbnail(&self, library: &str, id: &str, size: f64) -> Result<Vec<u8>, JsError> {
            self.0.library_thumbnail(library, id, size).map_err(error)
        }

        /// A PNG thumbnail of the first page.
        pub fn thumbnail(&self) -> Result<Vec<u8>, JsError> {
            self.0.thumbnail().map_err(error)
        }

        /// Starts an interaction named `label`: the edits until `commitInteraction` are one undo
        /// step. `true` when this call opened it, `false` when one was open already (see `view.rs`).
        #[wasm_bindgen(js_name = beginInteraction)]
        pub fn begin_interaction(&mut self, label: &str) -> Result<bool, JsError> {
            self.0.begin_interaction(label).map_err(error)
        }

        /// Ends the editor's interaction as one undo step: `true` when it recorded one.
        #[wasm_bindgen(js_name = commitInteraction)]
        pub fn commit_interaction(&mut self) -> Result<bool, JsError> {
            self.0.commit_interaction().map_err(error)
        }

        /// Abandons the editor's interaction, restoring the document: `true` when there was one.
        #[wasm_bindgen(js_name = cancelInteraction)]
        pub fn cancel_interaction(&mut self) -> Result<bool, JsError> {
            self.0.cancel_interaction().map_err(error)
        }

        /// Tells the engine the keyboard's platform (`mac`: macOS), for the text keys' motions.
        #[wasm_bindgen(js_name = setPlatform)]
        pub fn set_platform(&mut self, mac: bool) {
            self.0.set_platform(mac);
        }

        /// Install the viewer command guard when this document opens.
        #[wasm_bindgen(js_name = enterViewer)]
        pub fn enter_viewer(&mut self) {
            self.0.viewer = true;
        }

        /// Tells the engine the editor's view: document pixel (`x`, `y`) at the viewport's
        /// top-left, `width` × `height` screen pixels, `zoom`.
        #[wasm_bindgen(js_name = setViewport)]
        pub fn set_viewport(&mut self, x: f64, y: f64, width: f64, height: f64, zoom: f64) {
            self.0.set_viewport(x, y, width, height, zoom);
        }

        /// Where View menu command `command` takes the view, as JSON (see `view.rs`); `params` is
        /// a JSON object (an empty string is `{}`).
        #[wasm_bindgen(js_name = viewTarget)]
        pub fn view_target(&self, command: &str, params: &str) -> Result<String, JsError> {
            let params = kition_kit::parse_params(params).map_err(error)?;
            self.0.view_target(command, &params).map(|value| value.to_string()).map_err(error)
        }

        /// Layer `id` as a PNG fitting a `size` × `size` square.
        #[wasm_bindgen(js_name = nodeThumbnail)]
        pub fn node_thumbnail(&self, id: &str, size: f64) -> Result<Vec<u8>, JsError> {
            self.0.node_thumbnail(id, size).map_err(error)
        }

        /// Text in its own font as a PNG; `params` is a JSON object (see `preview.rs`).
        #[wasm_bindgen(js_name = textPreview)]
        pub fn text_preview(&self, params: &str) -> Result<Vec<u8>, JsError> {
            let params = kition_kit::parse_params(params).map_err(error)?;
            self.0.text_preview(&params).map_err(error)
        }

        /// The colour the canvas shows at document pixel (`x`, `y`) at `zoom`: `#rrggbb`.
        #[wasm_bindgen(js_name = samplePixel)]
        pub fn sample_pixel(&self, x: f64, y: f64, zoom: f64) -> Result<String, JsError> {
            self.0.sample_pixel(x, y, zoom).map_err(error)
        }
    }
}
