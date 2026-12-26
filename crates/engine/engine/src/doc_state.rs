use super::view_state::ViewState;
use super::*;

/// One undo step.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub label: String,
    pub doc: Arc<Document>,
    pub selection: Vec<NodeId>,
    pub page: NodeId,
    /// Whose step it is: the person's, or an agent's ([`Session::execute_as`]); undo and redo work
    /// in one scope at a time (KitModel M12a).
    pub scope: UndoScope,
    /// How many of the document's KDM state undo steps this step took ([`crate::kdm`]): 0 for
    /// a step the KDM state never saw.
    pub steps: u32,
    /// Which push made it ([`History::pushed`] then): the KDM bridge finds the steps a command
    /// pushed, and those it dropped, by it.
    pub serial: u64,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    pub undo: Vec<HistoryEntry>,
    pub redo: Vec<HistoryEntry>,
    pub limit: usize,
    /// How many steps were ever pushed (only grows): each push's serial.
    pub pushed: u64,
}

impl History {
    /// The undo stack's indexes of the steps pushed since [`History::pushed`] was `mark` that are
    /// still there (on top, in order).
    pub(crate) fn pushed_since(&self, mark: u64) -> std::ops::Range<usize> {
        let new = self.undo.iter().rev().take_while(|e| e.serial > mark).count();
        self.undo.len() - new..self.undo.len()
    }
}

/// An in-progress gesture: the document before it started, so previews re-apply from scratch.
#[derive(Clone, Debug)]
pub struct Interaction {
    pub label: String,
    pub doc: Arc<Document>,
    pub selection: Vec<NodeId>,
    pub page: NodeId,
}

/// The text being edited on the canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextEdit {
    pub id: NodeId,
    /// Caret position and selection anchor (char indices).
    pub caret: usize,
    pub anchor: usize,
    /// The node was created by this edit (deleted if left empty).
    pub created: bool,
    /// Identity of this editing session (`textedit::begin` assigns a fresh one).
    ///
    /// The IME owner is `(document uid, node)`, which stays the same through ordinary edits
    /// and caret moves; this token changes only when editing is started again, so an IME
    /// context is never silently inherited by a replaced target that reuses the same node.
    ///
    /// It is deliberately not serialized: current consumers only inspect a live session. A
    /// serialized `TextEdit` restored from data would get zero here, so it must not be restored
    /// into a live editor without minting (or otherwise invalidating) a new session.
    #[serde(default, skip_serializing)]
    pub editing_session: u64,
    /// An IME composition in progress, shown inline at the caret; the document gets it on commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preedit: Option<Preedit>,
    /// What was typed and deleted so far, edit by edit: what someone else changes of the text
    /// meanwhile is put together with it ([`crate::kdm`]).
    #[serde(skip)]
    pub splices: kition_design_kdm::text::Splices,
}

/// IME composition text (not yet in the document) and the IME's cursor inside it (chars).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preedit {
    pub text: String,
    pub cursor: usize,
}

/// Per-document editing state.
#[derive(Clone, Debug)]
pub struct DocState {
    pub doc: Arc<Document>,
    pub selection: Vec<NodeId>,
    pub page: NodeId,
    pub history: History,
    pub(crate) saved_doc: Arc<Document>,
    pub path: Option<String>,
    pub revision: u64,
    pub view: ViewState,
    pub interaction: Option<Interaction>,
    pub text_edit: Option<TextEdit>,
    /// Hovered node (canvas hover outline).
    pub hover: Option<NodeId>,
    /// Vector edit mode: the vector being edited, its selected points and the edit tool.
    pub vector_edit: Option<vectoredit::VectorEdit>,
    pub uid: u64,
    /// A saved version (the content at one of the host's checkpoints) shown in place of the
    /// document (read-only). The versions themselves are the host's, never the engine's.
    pub preview: Option<VersionPreview>,
    /// The document under a live text preview (a hovered font family or style, text style or
    /// font instance, a dragged axis slider): `doc` shows the preview until [`textpreview::end`] puts this back.
    pub text_preview: Option<Arc<Document>>,
    /// Dev Mode focus view: the frame or section shown alone on the canvas (see [`Self::focused`]).
    pub focus: Option<NodeId>,
    /// The ruler guide clicked last: its page or frame and index (see [`Self::selected_guide`]).
    pub guide: Option<(NodeId, usize)>,
    /// The selection's rotation origin, when moved or shown (see [`rotation_origin`]; not saved).
    pub(crate) rotation_origin: Option<rotation_origin::RotationOrigin>,
    /// The View toggles the preferences keep were applied ([`Session::apply_view_prefs`]).
    pub(crate) view_from_prefs: bool,
    /// The last duplicate while its copies are the selection: Duplicate repeats its offset (see
    /// [`cmd::edit::Duplicated`]; not saved).
    pub(crate) last_duplicate: Option<cmd::edit::Duplicated>,
    /// The entries the tab's `.kdesign` had that this build does not know, written back as they
    /// were by every save.
    pub(crate) kept_entries: Vec<(String, Vec<u8>)>,
    /// Whether the tab's `.kdesign` is a package (it carries its images' bytes), as every save of
    /// it then is.
    pub(crate) package: bool,
    /// The file on disk as this tab last read or wrote it: a save refuses to replace what another
    /// app wrote to it since.
    pub(crate) on_disk: Option<library::Stamp>,
    /// The document's KDM state, once the bridge is on ([`crate::kdm`]).
    pub(crate) link: crate::kdm::Link,
}

/// A saved version shown on the canvas in place of the document: read-only until it's restored or
/// the preview ends, which puts the document back as it was.
#[derive(Clone, Debug)]
pub struct VersionPreview {
    /// The host's checkpoint id.
    pub id: String,
    pub name: String,
    /// When the version was saved (milliseconds since the Unix epoch, as the host keeps it).
    pub time: u64,
    /// The KDM state version it shows (base64, as the host names it).
    pub version: String,
    pub(crate) doc: Arc<Document>,
    pub(crate) selection: Vec<NodeId>,
    pub(crate) page: NodeId,
}

/// Why edits are refused while a version is shown.
pub const PREVIEW_READ_ONLY: &str = "you're viewing an earlier version: restore it or go back to the current version to edit";

/// Commands that first end a version preview: they act on the document itself. Saving does so
/// only with a native destination; export copies and pending format choices keep the preview.
pub(crate) const ENDS_PREVIEW: &[&str] =
    &["file.save", "file.saveAs", "file.markSaved", "file.close", "file.revert", "file.duplicate", "version.restore"];

static NEXT_UID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl DocState {
    /// The sources and copies of the last duplicate, whose offset a repeated `edit.duplicate`
    /// without `dx`/`dy` reads.
    pub fn last_duplicate(&self) -> Option<(&[NodeId], &[NodeId])> {
        self.last_duplicate.as_ref().map(|d| (d.sources.as_slice(), d.copies.as_slice()))
    }

    pub fn new(mut doc: Document, path: Option<String>) -> Self {
        if doc.pages.is_empty() {
            doc.repair();
        }
        cmd::styles::apply_paint_bindings_on_load(&mut doc);
        // Initial import settlement belongs to the saved baseline, not the user's first edit.
        let page = doc.current_page.filter(|p| doc.pages.contains(p)).or_else(|| doc.first_page()).unwrap_or(NodeId(0));
        let doc = Arc::new(doc);
        let mut st = Self {
            link: crate::kdm::Link::new(&doc),
            saved_doc: doc.clone(),
            doc,
            selection: Vec::new(),
            page,
            history: History { limit: 1000, ..Default::default() },
            path,
            revision: 1,
            view: ViewState::default(),
            interaction: None,
            text_edit: None,
            hover: None,
            vector_edit: None,
            uid: NEXT_UID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            preview: None,
            text_preview: None,
            focus: None,
            guide: None,
            rotation_origin: None,
            view_from_prefs: false,
            last_duplicate: None,
            kept_entries: Vec::new(),
            package: false,
            on_disk: None,
        };
        st.zoom_to_fit();
        st
    }

    /// Keeps the entries the file had that this build does not know, to write them back, and
    /// whether it is a package.
    pub fn with_kept_entries(mut self, entries: Vec<(String, Vec<u8>)>, package: bool) -> Self {
        self.kept_entries = entries;
        self.package = package;
        self
    }

    /// The tab's file now holds what this tab read or wrote.
    pub(crate) fn note_on_disk(&mut self) {
        self.on_disk = self.path.as_deref().and_then(|p| library::stat(p).ok());
    }

    /// The selected ruler guide (its owner and index): it counts while no layer is selected and it
    /// is still there on this page.
    pub fn selected_guide(&self) -> Option<(NodeId, usize)> {
        let (owner, i) = self.guide.filter(|_| self.selection.is_empty())?;
        let on_page = owner == self.page || self.doc.top_level_frame(owner).is_some_and(|f| self.doc.ancestors(f).contains(&self.page));
        (on_page && guides::keeps_guides(&self.doc, owner) && self.doc.node(owner).is_some_and(|n| i < n.guides().len())).then_some((owner, i))
    }

    /// The document itself, not a version or live text preview shown in its place.
    pub fn document_itself(&self) -> &Arc<Document> {
        self.preview.as_ref().map(|p| &p.doc).or(self.text_preview.as_ref()).unwrap_or(&self.doc)
    }

    /// [`Self::document_itself`], to change in place.
    pub(crate) fn document_itself_mut(&mut self) -> &mut Arc<Document> {
        if let Some(p) = &mut self.preview {
            return &mut p.doc;
        }
        self.text_preview.as_mut().unwrap_or(&mut self.doc)
    }

    /// The document as committed: what the KDM state and the file hold. An open gesture or text
    /// edit is not in it yet (its base is), nor is a version or text preview.
    pub(crate) fn committed(&self) -> Arc<Document> {
        self.interaction.as_ref().map_or_else(|| self.document_itself().clone(), |it| it.doc.clone())
    }

    /// The committed document is `written` now, the same one called `name`: an open edit goes on
    /// over it, called the same.
    pub(crate) fn committed_as(&mut self, written: Arc<Document>, name: String) {
        if self.edit_open() {
            Arc::make_mut(self.document_itself_mut()).name = name;
        } else {
            *self.document_itself_mut() = written.clone();
        }
        if let Some(it) = &mut self.interaction {
            it.doc = written;
        }
    }

    /// Whether a gesture or text edit is open that changed the document.
    pub(crate) fn edit_open(&self) -> bool {
        self.interaction.as_ref().is_some_and(|it| !Arc::ptr_eq(&it.doc, self.document_itself()))
    }

    /// Takes the parts of the file that are not the KDM state's from `fresh`, the same file read
    /// again: the entries kept from it, whether it is a package, and the file stamp.
    pub(crate) fn take_file_parts(&mut self, fresh: &Self) {
        self.kept_entries.clone_from(&fresh.kept_entries);
        self.package = fresh.package;
        self.on_disk.clone_from(&fresh.on_disk);
    }

    /// Push a snapshot undo step: the document was `before` (shown with `selection` on `page`).
    pub(crate) fn push_undo(&mut self, label: &str, before: Arc<Document>, selection: Vec<NodeId>, page: NodeId, scope: UndoScope) {
        self.history.pushed = self.history.pushed.saturating_add(1);
        let serial = self.history.pushed;
        self.history.undo.push(HistoryEntry { label: label.to_string(), doc: before, selection, page, scope, steps: 0, serial });
        if self.history.undo.len() > self.history.limit.max(1) {
            self.history.undo.remove(0);
        }
        // A new step drops the redo steps of its own scope only (another scope's stay).
        self.history.redo.retain(|e| e.scope != scope);
    }

    pub fn is_dirty(&self) -> bool {
        !Arc::ptr_eq(self.document_itself(), &self.saved_doc)
    }

    /// Show saved version `doc` (checkpoint `id`, named `name`, at KDM state version `version`) in
    /// place of the document (or switch to it from another preview).
    pub fn start_preview(&mut self, id: &str, name: &str, time: u64, version: &str, doc: Arc<Document>) {
        self.end_preview();
        self.preview = Some(VersionPreview {
            id: id.to_string(),
            name: name.to_string(),
            time,
            version: version.to_string(),
            doc: std::mem::replace(&mut self.doc, doc),
            selection: std::mem::take(&mut self.selection),
            page: self.page,
        });
        self.page = Some(self.page)
            .filter(|pg| self.doc.pages.contains(pg))
            .or_else(|| self.doc.current_page.filter(|pg| self.doc.pages.contains(pg)))
            .or_else(|| self.doc.first_page())
            .unwrap_or(self.page);
        self.text_edit = None;
        self.vector_edit = None;
        self.interaction = None;
        self.revision += 1;
    }

    /// End a version preview, putting the document, selection and page back. False when none.
    pub fn end_preview(&mut self) -> bool {
        let Some(p) = self.preview.take() else { return false };
        self.doc = p.doc;
        self.selection = p.selection;
        self.page = p.page;
        self.text_edit = None;
        self.vector_edit = None;
        self.interaction = None;
        self.keep_page();
        self.clean_selection();
        self.revision += 1;
        true
    }

    /// Shown as having unsaved changes until it is saved (a document recovered after a crash).
    pub fn unsaved(mut self) -> Self {
        self.saved_doc = Arc::new(Document::new(self.doc.name.clone()));
        self
    }

    /// The first page when the document lost the page shown (a collaborator deleted it).
    pub(crate) fn keep_page(&mut self) {
        if !self.doc.pages.contains(&self.page)
            && let Some(first) = self.doc.first_page()
        {
            self.page = first;
        }
    }

    /// The host wrote the file last encoded ([`cmd::file::FileSnapshot::of`]): the document that
    /// file holds is saved, and what was edited since it was encoded is not. A document never
    /// encoded is saved as committed.
    pub fn mark_saved(&mut self) {
        match self.last_encoded() {
            Some(encoded) => self.saved_as(encoded),
            None => self.saved_doc = self.committed(),
        }
    }

    /// The document's file holds `encoded`.
    pub(crate) fn saved_as(&mut self, encoded: crate::kdm::Encoded) {
        self.saved_doc = encoded.doc.clone();
        if encoded.base.is_some() {
            self.link.base.clone_from(&encoded.base);
        }
        self.note_encoded(Some(encoded));
    }

    /// The document as committed is what it was read from, or is new: no file encoded before
    /// counts for it any more, and an open edit stays unsaved.
    pub fn saved_as_committed(&mut self) {
        self.note_encoded(None);
        self.saved_doc = self.committed();
    }

    pub fn doc_mut(&mut self) -> &mut Document {
        Arc::make_mut(&mut self.doc)
    }

    /// Fit the current page's content (or centre on the origin when empty).
    pub fn zoom_to_fit(&mut self) {
        match self.doc.page_content_bounds(self.page) {
            Some(b) => self.view.fit(b, 1.0),
            None => {
                self.view.zoom = 1.0;
                self.view.cx = self.view.vw / 2.0 - 100.0;
                self.view.cy = self.view.vh / 2.0 - 100.0;
            }
        }
    }

    /// The layer the focus view shows, while it exists on the current page.
    pub fn focused(&self) -> Option<NodeId> {
        self.focus.filter(|f| self.doc.page_of(*f) == Some(self.page))
    }

    /// Drop selected ids that no longer exist or aren't on the current page.
    pub fn clean_selection(&mut self) {
        let doc = self.doc.clone();
        let page = self.page;
        self.selection.retain(|id| doc.contains(*id) && doc.page_of(*id) == Some(page) && *id != page);
        let mut seen = BTreeSet::new();
        self.selection.retain(|id| seen.insert(*id));
        if let Some(te) = &self.text_edit
            && !doc.contains(te.id)
        {
            self.text_edit = None;
        }
        // Vector edit mode ends when its layer is gone (or no longer a vector, e.g. undone).
        if self.vector_edit.as_mut().is_some_and(|ve| doc.page_of(ve.id) != Some(page) || !ve.clamp_doc(&doc)) {
            self.vector_edit = None;
        }
        // A moved rotation origin lasts as long as its selection.
        if self.rotation_origin.as_ref().is_some_and(|o| o.ids != self.selection) {
            self.rotation_origin = None;
        }
        // So does the last duplicate (undo reuses ids: a new layer could take a copy's).
        if self.last_duplicate.as_ref().is_some_and(|d| !d.is_selection(&self.selection)) {
            self.last_duplicate = None;
        }
    }
}
