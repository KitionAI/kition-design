//! The command bridge to each document's Kition KDM state (engine contract 2; Kition's
//! `docs/features/kdm.md` section 4), the design of Kition Vector's.
//!
//! A document's KDM state ([`DesignSession`]) is its shared source of truth; [`DocState::doc`] is the
//! engine's own view of it. Commands, tools and keys run exactly as before on the in-memory
//! [`Document`]; at the end of every top-level call ([`Session::execute`], a committed
//! interaction, a group, and the tool events the binding forwards through
//! [`Session::sync_kdm`]) the bridge writes what the committed document changed since the
//! KDM state last saw it ([`Link::synced`]) as one transaction per history step pushed since,
//! found by their serials ([`HistoryEntry::serial`]). A change that pushed no step belongs to the
//! step on top when it is of the same undo scope, and is a `system` transaction otherwise.
//!
//! **Undo scopes** (KitModel 1.1 M12a, engine contract 2 E14a): every step remembers its scope
//! (the person's, or an agent's: [`Session::execute_as`] with an agent origin) and how many KDM state
//! steps it took ([`HistoryEntry::steps`]). Undo in a scope takes back the newest step of that
//! scope wherever it is in the history: the KDM state steps back that many transactions in that
//! scope and the document becomes the KDM state's result, which keeps the other scope's and other
//! KDM states' later changes; the engine's own snapshot is the document when the step was the newest
//! of all and the KDM state holds exactly it (no one else's change came in).
//!
//! **No derived edit after a merge**: an import, an undo or a redo shows the KDM state's state as
//! it is; auto layout, text fit, group fit and instance propagation run only in local commands.
//!
//! The bridge is off until [`Session::enable_kdm`] (the bindings turn it on), so the engine's own
//! tests run on its snapshot history alone. A KDM state that refuses a write or an undo is left
//! ([`Session::kdm_resets`]): the document keeps working on its own history and the next edit makes
//! a fresh KDM state.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use kition_design_collab::{Change, KdmState, Mode, Prop, diff};
use kition_design_kdm::DesignSession;
use kition_design_kdm::file::{self, Entries, FileBase};
use kition_design_kdm::kition_kit::kdm::{ActorId, Origin, OriginKind, UndoScope, Version};
use kition_design_kdm::kition_kit::session::{MemoryBlobs, TextEdit as Edit};
use kition_design_kdm::text::{Rejoined, Splices, canonical, rejoin};

use super::*;

/// The design as last encoded for a file: what is saved once the host wrote that file.
#[derive(Clone, Debug)]
pub(crate) struct Encoded {
    pub(crate) doc: Arc<Document>,
    /// What the file then holds of the KDM state (`None` without one).
    pub(crate) base: Option<FileBase>,
}

/// The origin of the local person's commands (when nothing else was set with
/// [`Session::execute_as`]).
pub fn local_person() -> Origin {
    Origin::person("person:local")
}

/// The scope an origin's undo steps join (a `system` or `import` origin's edits are the person's
/// when they push a history step at all).
pub fn scope_of(origin: &Origin) -> UndoScope {
    UndoScope::of(origin.kind).unwrap_or(UndoScope::Person)
}

fn kdm_error(error: impl std::fmt::Display) -> EngineError {
    EngineError::Other(format!("document KDM state: {error}"))
}

fn no_kdm_state() -> EngineError {
    EngineError::Other("the document has no KDM state and none could be made".into())
}

/// The id space a session gets: from the KDM state's random actor id, in `1..2^21 - 1` (every id
/// stays below 2^53), avoiding the spaces `doc` already uses.
fn client_for(doc: &Document, actor: ActorId) -> u32 {
    const SPACES: u64 = (1 << 21) - 2;
    let used: HashSet<u32> = doc.ids().map(|id| kition_design_doc::ids::space_of(id.0)).collect();
    let mut client = u32::try_from(actor.get() % SPACES + 1).unwrap_or(1);
    for _ in 0..SPACES {
        if !used.contains(&client) {
            break;
        }
        client = if u64::from(client) >= SPACES { 1 } else { client + 1 };
    }
    client
}

/// Gives the images `doc` only names the bytes `found` has for them. Answers whether it had any.
fn fill_images(doc: &mut Arc<Document>, found: impl Fn(&str) -> Option<Arc<Vec<u8>>>) -> bool {
    let missing = doc.images.iter().filter(|(_, image)| image.bytes.is_empty());
    let late: Vec<_> = missing.filter_map(|(hash, _)| Some((hash.clone(), found(hash).filter(|bytes| !bytes.is_empty())?))).collect();
    if late.is_empty() {
        return false;
    }
    let doc = Arc::make_mut(doc);
    for (hash, bytes) in late {
        if let Some(image) = doc.images.get_mut(&hash) {
            image.bytes = bytes;
        }
    }
    true
}

/// A text edit set aside while someone else's change is made ([`Session::pause_typing`]).
#[derive(Debug)]
pub struct PausedTyping {
    uid: u64,
    label: String,
    page: NodeId,
    /// The selection its undo gives back.
    selection: Vec<NodeId>,
    typing: TextEdit,
    /// What was typed and is no step yet, the document it was typed into and the one it made.
    edit: Vec<Change>,
    base: Arc<Document>,
    before: Arc<Document>,
    /// The KDM state's version when it was set aside.
    since: Option<Version>,
}

/// One document's bridge state.
#[derive(Debug)]
pub struct Link {
    /// The KDM state; `None` until the bridge makes it, and again after a reset.
    pub(crate) kdm: Option<DesignSession>,
    /// The committed document as last written to (or read from) the KDM state.
    pub(crate) synced: Arc<Document>,
    pub(crate) resets: u64,
    /// [`History::pushed`] when the bridge last looked.
    pub(crate) mark: u64,
    /// Every step to undo (serial and KDM state steps) as the bridge last left them, to find the
    /// steps a command dropped from the history. Not those to redo: a new edit clears them, and the
    /// KDM state its own with them.
    pub(crate) last: Vec<(u64, u32)>,
    /// This session's id space ([`Document::set_client_id`]); 0 before the KDM state is made.
    pub(crate) client: u32,
    /// The KDM state entries the document's file holds, until the KDM state is made from them.
    pub(crate) file: Option<Entries>,
    /// What the file holds of the KDM state (the last open or completed save).
    pub(crate) base: Option<FileBase>,
    /// What the last [`DocState::encode_kdm_state`] produced: what [`DocState::mark_saved`] marks saved.
    pub(crate) encoded: Arc<Mutex<Option<Encoded>>>,
    /// The document the KDM state last refused to hold: no retry until it changes.
    pub(crate) refused: Option<Arc<Document>>,
    /// The session's id high-water mark: no id below it in its space is handed out again, though
    /// an undo, a redo or a merge puts back a document whose counter is older (an id handed out
    /// twice would name two objects).
    pub(crate) floor: u64,
}

impl Link {
    pub(crate) fn new(doc: &Arc<Document>) -> Self {
        Self {
            kdm: None,
            synced: doc.clone(),
            resets: 0,
            mark: 0,
            last: Vec::new(),
            client: 0,
            file: None,
            base: None,
            encoded: Arc::default(),
            refused: None,
            floor: 0,
        }
    }
}

/// A clone holds no KDM state (a KDM state has one owner): it makes a fresh one.
impl Clone for Link {
    fn clone(&self) -> Self {
        Self::new(&self.synced)
    }
}

/// The texts of `doc` that both an open edit and someone else changed. A text layer's characters,
/// styles and settings are one property of a layer, so `edit` done again over their design put the
/// edit's text in place of theirs: each such text holds what both changed instead, and so do its
/// name and its overrides. `base` is the design the edit began on, `edited` with the edit, `theirs`
/// what came, with what was done to its texts' characters (`came`). `typed` is the text being typed
/// in and what was done to its characters. Answers those texts.
fn rejoin_texts(
    doc: &mut Document,
    (base, edited, theirs): (&Document, &Document, &Document),
    edit: &[Change],
    typed: Option<(NodeId, &Splices)>,
    came: &HashMap<NodeId, Vec<Edit>>,
) -> Vec<(NodeId, Rejoined)> {
    let mut out: Vec<(NodeId, Rejoined)> = Vec::new();
    for change in edit {
        let Change::Set { id, prop: Prop::Kind, .. } = change else { continue };
        let (Some(was), Some(mine), Some(other)) = (base.node(*id), edited.node(*id), theirs.node(*id)) else { continue };
        let (Some(text), Some(my_text), Some(their_text)) = (was.kind.text(), mine.kind.text(), other.kind.text()) else { continue };
        if was.name == other.name && canonical(text) == canonical(their_text) {
            continue;
        }
        let mine_done = typed.filter(|(layer, _)| layer == id).map(|(_, splices)| splices);
        let theirs_done = came.get(id).and_then(|edits| Splices::of_edits(text, their_text, edits));
        let both = match rejoin(text, (my_text, mine_done), (their_text, theirs_done.as_ref())) {
            Ok(both) => both,
            Err(error) => {
                log::warn!("a text two people changed is left as edited here: {error}");
                continue;
            }
        };
        if out.is_empty() {
            // Only what is put together here is settled again.
            doc.take_dirty();
        }
        let Ok(node) = doc.get_mut(*id) else { continue };
        if let Some(name) = textedit::name_of_both(was, mine, other, &both.text) {
            node.name = name;
        }
        node.overrides.extend(other.overrides.difference(&was.overrides).cloned());
        if let Some(text) = node.kind.text_mut() {
            *text = both.text.clone();
        }
        out.push((*id, both));
    }
    if !out.is_empty() {
        crate::normalize(doc, theirs);
    }
    out
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Keeps the newest steps of `scope` in `stack` that take no more than `depth` KDM state steps.
fn keep_steps(stack: &mut Vec<HistoryEntry>, scope: UndoScope, depth: usize) {
    let mut left = Some(depth);
    let mut gone: HashSet<u64> = HashSet::new();
    for step in stack.iter().rev().filter(|e| e.scope == scope) {
        left = left.and_then(|left| left.checked_sub(step.steps as usize));
        if left.is_none() {
            gone.insert(step.serial);
        }
    }
    if !gone.is_empty() {
        stack.retain(|e| !gone.contains(&e.serial));
    }
}

/// Takes `steps` KDM state steps of `scope` that are gone off the top of `stack`, and the history
/// steps that held them with them.
fn let_go(stack: &mut Vec<HistoryEntry>, scope: UndoScope, mut steps: u32) {
    while steps > 0
        && let Some(at) = stack.iter().rposition(|e| e.scope == scope && e.steps > 0)
        && let Some(entry) = stack.get_mut(at)
    {
        let gone = steps.min(entry.steps);
        steps -= gone;
        entry.steps -= gone;
        if entry.steps == 0 {
            stack.remove(at);
        }
    }
}

impl DocState {
    /// The document's KDM state, if it has one.
    pub fn kdm(&self) -> Option<&DesignSession> {
        self.link.kdm.as_ref()
    }

    /// How many times the document left its KDM state.
    pub fn kdm_resets(&self) -> u64 {
        self.link.resets
    }

    /// Whether the document's file held KDM state entries the KDM state is not made from yet.
    pub fn has_file_kdm_state(&self) -> bool {
        self.link.file.is_some()
    }

    /// Whether the KDM state is the one the document's file holds (made from its entries, or saved
    /// into it since).
    pub fn on_file_kdm_state(&self) -> bool {
        self.link.kdm.is_some() && self.link.base.is_some()
    }

    /// Opens the document with the KDM state entries its file holds (made into the KDM state when
    /// the bridge first looks).
    pub fn with_kdm_state(mut self, entries: Entries) -> Self {
        self.link.file = (!entries.is_empty()).then_some(entries);
        self
    }

    /// Gives the document this session's id space (the saved document stays saved).
    fn apply_client(&mut self) {
        let (client, floor) = (self.link.client, self.link.floor);
        let doc = self.document_itself();
        if client == 0 || (doc.client_id() == client && doc.next_id().0 >= floor) {
            return;
        }
        // What a file holds is shared already; any other document is changed in place.
        let (was, edited) = (self.is_in_file(doc).then(|| doc.clone()), self.edit_open());
        let doc = Arc::make_mut(self.document_itself_mut());
        doc.set_client_id(client);
        if let Some(below) = floor.checked_sub(1) {
            doc.reserve_ids(NodeId(below));
        }
        let doc = self.document_itself().clone();
        if let Some(was) = was {
            self.file_follows(&was, &doc);
        }
        if !edited {
            if let Some(it) = &mut self.interaction {
                it.doc = doc.clone();
            }
            self.link.synced = doc;
        }
    }

    /// The KDM state's view as the document: with what the file keeps for itself (the published
    /// library) and the editing person's own current page from `local`.
    fn view_of(kdm: &DesignSession, local: &Document) -> Arc<Document> {
        let mut d = (**kdm.document()).clone();
        d.published = local.published.clone();
        d.current_page = local.current_page;
        Arc::new(d)
    }

    /// Remembers how far the session's id counter went ([`Link::floor`]).
    fn note_floor(&mut self) {
        let doc = self.document_itself();
        if self.link.client != 0 && doc.client_id() == self.link.client {
            self.link.floor = self.link.floor.max(doc.next_id().0);
        }
    }

    /// Makes the KDM state if there is none: from the file's KDM state entries (its content; the
    /// document as read from it is recorded on top as one `import` transaction, which writes
    /// nothing when the KDM state holds it), else a new one holding the document. Answers whether
    /// there is one.
    pub(crate) fn ensure_kdm(&mut self) -> bool {
        if self.link.kdm.is_some() {
            return true;
        }
        let current = self.committed();
        if self.link.refused.as_ref().is_some_and(|r| Arc::ptr_eq(r, &current)) {
            return false;
        }
        let from_file = self.link.file.take().and_then(|entries| match file::open(&entries, kition_design_kdm::blobs_of(&current)) {
            Ok((mut kdm, base)) => {
                let import = Origin::new(OriginKind::Import, "file").with_label("file");
                match kdm.record(&import, &current) {
                    Ok(_) => Some((kdm, Some(base))),
                    Err(error) => {
                        log::warn!("the file's KDM state can't take its document: {error}");
                        None
                    }
                }
            }
            Err(error) => {
                log::warn!("the file's KDM state doesn't open: {error}");
                None
            }
        });
        let made = from_file.or_else(|| match DesignSession::create(&current, &Origin::system("create")) {
            Ok(kdm) => Some((kdm, None)),
            Err(error) => {
                log::warn!("the document can't be held in a KDM state: {error}");
                None
            }
        });
        let Some((kdm, base)) = made else {
            self.link.refused = Some(current);
            return false;
        };
        self.link.client = client_for(&current, kdm.kdm_state().actor());
        self.link.kdm = Some(kdm);
        self.link.base = base;
        self.link.synced = current;
        self.link.refused = None;
        self.mark();
        self.apply_client();
        let current = self.committed();
        let edit_open = self.edit_open();
        if let Some(kdm) = self.link.kdm.as_mut().filter(|_| !edit_open) {
            kdm.adopt_equal(&current);
        }
        true
    }

    /// The KDM state steps of the history steps the bridge accounted that are gone from the history
    /// from the top (newer than the oldest one still there): they go to the step now on top.
    fn dropped_steps(&self) -> u32 {
        let present: HashSet<u64> = self.history.undo.iter().chain(&self.history.redo).map(|e| e.serial).collect();
        let Some(oldest) = self.link.last.iter().map(|(serial, _)| *serial).filter(|s| present.contains(s)).min() else { return 0 };
        self.link
            .last
            .iter()
            .filter(|(serial, _)| !present.contains(serial) && *serial > oldest)
            .map(|(_, steps)| *steps)
            .fold(0, u32::saturating_add)
    }

    /// Lets go of the steps the KDM state can't take back or give again: it keeps the newest steps of
    /// each scope only, fewer than the history's own limit, and none after an import that ends its
    /// histories. Undoing or redoing one of the others would change nothing.
    fn drop_unreachable(&mut self) {
        let Some(kdm) = self.link.kdm.as_ref() else { return };
        for scope in [UndoScope::Person, UndoScope::Agent] {
            let (undo, redo) = (kdm.kdm_state().undo_depth(scope), kdm.kdm_state().redo_depth(scope));
            keep_steps(&mut self.history.undo, scope, undo);
            keep_steps(&mut self.history.redo, scope, redo);
        }
    }

    /// Remembers the history as the bridge leaves it.
    fn mark(&mut self) {
        self.drop_unreachable();
        self.link.mark = self.history.pushed;
        self.link.last = self.history.undo.iter().map(|e| (e.serial, e.steps)).collect();
    }

    /// Writes what the document committed since the KDM state last saw it: one transaction per
    /// history step pushed since the last look.
    pub(crate) fn sync_kdm(&mut self, origin: &Origin) {
        if !self.ensure_kdm() {
            return;
        }
        self.note_floor();
        let current = self.committed();
        let dropped = self.dropped_steps();
        let pushed = self.history.pushed_since(self.link.mark);
        if pushed.is_empty() && dropped == 0 && Arc::ptr_eq(&self.link.synced, &current) {
            self.mark();
            return;
        }
        let scope = scope_of(origin);
        if pushed.is_empty() {
            let mut steps = dropped;
            if !Arc::ptr_eq(&self.link.synced, &current) {
                // Part of the step on top when it is this scope's and no redo of it waits (a redo
                // of the scope would be lost if this became a new step of it); else no step.
                let top = self.history.undo.last().is_some_and(|e| e.scope == scope) && !self.history.redo.iter().any(|e| e.scope == scope);
                let origin = if top { origin.clone() } else { Origin::system("view") };
                steps = steps.saturating_add(self.record_kdm(&origin, &current).unwrap_or(0));
            }
            if steps > 0
                && let Some(top) = self.history.undo.last_mut()
            {
                top.steps = top.steps.saturating_add(steps);
            }
        } else {
            if dropped > 0
                && let Some(e) = pushed.start.checked_sub(1).and_then(|i| self.history.undo.get_mut(i))
            {
                e.steps = e.steps.saturating_add(dropped);
            }
            for i in pushed {
                // What changed before this step (a direct write between commands) is no part of
                // it: it goes first, to the step under it when that is this scope's.
                if let Some(before) = self.history.undo.get(i).map(|e| e.doc.clone())
                    && !Arc::ptr_eq(&self.link.synced, &before)
                {
                    let below = i.checked_sub(1).filter(|j| self.history.undo.get(*j).is_some_and(|e| e.scope == scope));
                    let origin = if below.is_some() { origin.clone() } else { Origin::system("view") };
                    let Some(steps) = self.record_kdm(&origin, &before) else { break };
                    if steps > 0
                        && let Some(e) = below.and_then(|j| self.history.undo.get_mut(j))
                    {
                        e.steps = e.steps.saturating_add(steps);
                    }
                }
                let after = self.history.undo.get(i + 1).map(|e| e.doc.clone()).unwrap_or_else(|| current.clone());
                let mut steps = 0;
                if !Arc::ptr_eq(&self.link.synced, &after) {
                    match self.record_kdm(origin, &after) {
                        Some(n) => steps = n,
                        None => break,
                    }
                }
                if let Some(e) = self.history.undo.get_mut(i) {
                    e.steps = steps;
                }
            }
        }
        self.mark();
    }

    /// Writes `after` on top of the KDM state and answers the undo steps that took; `None` when the
    /// KDM state refused and was left.
    fn record_kdm(&mut self, origin: &Origin, after: &Arc<Document>) -> Option<u32> {
        let kdm = self.link.kdm.as_mut()?;
        match kdm.record(origin, after) {
            Ok(steps) => {
                self.link.synced = after.clone();
                Some(steps)
            }
            Err(error) => {
                log::warn!("the document KDM state refused an edit: {error}");
                self.detach_kdm();
                None
            }
        }
    }

    /// Leaves the KDM state: every step's KDM state steps were the dropped KDM state's.
    pub(crate) fn detach_kdm(&mut self) {
        self.link.kdm = None;
        self.link.base = None;
        self.link.resets = self.link.resets.saturating_add(1);
        self.link.synced = self.committed();
        for e in self.history.undo.iter_mut().chain(self.history.redo.iter_mut()) {
            e.steps = 0;
        }
        self.mark();
    }

    /// Undoes (`undo`) or redoes the newest step of `scope`, wherever it is in the history (without a
    /// KDM state only when it is the newest of all): the KDM state steps too and its result is the
    /// document, or the step's own snapshot when the step was the newest of all and the KDM state
    /// holds just that.
    ///
    /// The history lets go of the steps the KDM state took off its stack, no others, and the step now
    /// on the other side holds those it took back. The KDM state passes over a step with nothing left
    /// to change (what it changed was deleted since) and may go on to the one under it: that is then
    /// the step undone, unless a part of this one was already. Answers whether there was anything to
    /// change; when not, the document is as it was.
    pub(crate) fn step_history(&mut self, undo: bool, scope: UndoScope) -> bool {
        let history = &mut self.history;
        let (from, to) = if undo { (&mut history.undo, &mut history.redo) } else { (&mut history.redo, &mut history.undo) };
        let Some(at) = from.iter().rposition(|e| e.scope == scope) else { return false };
        let mut top = at + 1 == from.len();
        if !top && self.link.kdm.is_none() {
            return false;
        }
        let mut entry = from.remove(at);
        let (mut taken, mut refused) = (0u32, false);
        if let Some(kdm) = self.link.kdm.as_mut() {
            let mut left = entry.steps;
            while left > 0 {
                let Ok(step) = kdm.step_in(scope, undo) else {
                    refused = true;
                    break;
                };
                let (passed, took) = (count(step.passed.len()), step.taken.is_some());
                if passed == 0 && !took {
                    break;
                }
                let own = passed.min(left);
                left -= own;
                let_go(from, scope, passed - own);
                if !took {
                    continue;
                }
                if left > 0 {
                    left -= 1;
                    taken += 1;
                    continue;
                }
                let under = from.iter().rposition(|e| e.scope == scope && e.steps > 0).filter(|_| taken == 0);
                if let Some(at) = under {
                    entry = from.remove(at);
                    top = at == from.len();
                    let mut i = 0usize;
                    from.retain(|e| {
                        i += 1;
                        i <= at || e.scope != scope
                    });
                    left = entry.steps.saturating_sub(1);
                    taken = 1;
                    continue;
                }
                // The step under is not this one's: back where it was.
                let Ok(back) = kdm.step_in(scope, !undo) else {
                    refused = true;
                    break;
                };
                let passed = count(back.passed.len());
                if passed > 0 {
                    // It had nothing to put back, so it is gone, and with it any this call passed
                    // over next. The one it took instead stays taken.
                    let_go(from, scope, 1);
                    let mine = (passed - 1).min(taken);
                    taken -= mine;
                    let_go(to, scope, passed - 1 - mine);
                    refused = back.taken.is_some() && kdm.step_in(scope, undo).is_err();
                }
                break;
            }
            if entry.steps > 0 && taken == 0 && !refused {
                self.mark();
                return false;
            }
        }
        to.push(HistoryEntry {
            label: entry.label,
            doc: self.doc.clone(),
            selection: std::mem::replace(&mut self.selection, entry.selection),
            page: self.page,
            scope,
            steps: taken,
            serial: entry.serial,
        });
        if top {
            self.doc = entry.doc.clone();
        }
        if refused {
            log::warn!("the document KDM state refused an undo or redo");
            self.detach_kdm();
        } else {
            if let Some(kdm) = self.link.kdm.as_mut() {
                self.doc = if top && kdm.adopt_equal(&entry.doc) { entry.doc } else { Self::view_of(kdm, &self.doc) };
            }
            self.apply_client();
            self.link.synced = self.doc.clone();
            self.mark();
        }
        if self.doc.pages.contains(&entry.page) {
            self.page = entry.page;
        }
        true
    }

    /// What an open gesture or text edit changed of the committed document so far.
    pub(crate) fn open_edit(&self) -> Result<Vec<Change>> {
        match &self.interaction {
            Some(it) if self.edit_open() => {
                let edit = diff(&KdmState::new((*it.doc).clone()), self.document_itself());
                Ok(edit.map_err(|e| EngineError::Other(e.to_string()))?.changes)
            }
            _ => Ok(Vec::new()),
        }
    }

    /// After an import: the document follows the KDM state. An open edit ([`Self::open_edit`],
    /// taken before the import, at version `since`) goes on over it, and the selection lets go of
    /// what is gone. A live text preview ends (it was of the document before); a saved version shown
    /// stays, and the person comes back to the new document. The history lets go of the steps the
    /// import took from the KDM state's.
    pub(crate) fn follow_kdm(&mut self, edit: &[Change], since: Option<&Version>) {
        self.note_floor();
        if let Some(base) = self.text_preview.take() {
            self.doc = base;
        }
        let Some(kdm) = self.link.kdm.as_ref() else { return };
        let before = self.document_itself().clone();
        let base = self.committed();
        let view = Self::view_of(kdm, &before);
        self.link.synced = view.clone();
        if let Some(it) = &mut self.interaction {
            it.doc = view.clone();
        }
        *self.document_itself_mut() = view;
        self.apply_client();
        if self.preview.is_none() {
            self.resume_edit(&base, &before, edit, since);
            self.keep_page();
            self.clean_selection();
        }
        self.mark();
        self.revision += 1;
    }

    /// The open edit goes on over the document that came: `edit` is done again (what is no longer
    /// possible is left out), a text both changed holds what both wrote ([`rejoin_texts`]), and the
    /// text cursor and the selection stay at their letters. `before` is the document as edited until
    /// now, `base` as it was when the edit began, `since` the KDM state's version then. Editing a text
    /// that is gone ends, with nothing of it left behind.
    fn resume_edit(&mut self, base: &Document, before: &Document, edit: &[Change], since: Option<&Version>) {
        let mut shown = self.doc.clone();
        let mut texts = Vec::new();
        let open = !edit.is_empty() || self.text_edit.is_some();
        let came = since.filter(|_| open).zip(self.link.kdm.as_ref()).map(|(since, kdm)| kdm.text_edits(since)).unwrap_or_default();
        if !edit.is_empty() {
            let mut scene = KdmState::new((*shown).clone());
            if let Err(error) = scene.apply(edit, Mode::Lenient) {
                log::warn!("an open edit was not done again whole: {error}");
            }
            let mut doc = scene.document().clone();
            // The scene holds what is synced; the published library is the file's.
            doc.published.clone_from(&shown.published);
            let typed = self.text_edit.as_ref().map(|typing| (typing.id, &typing.splices));
            texts = rejoin_texts(&mut doc, (base, before, &shown), edit, typed, &came);
            shown = Arc::new(doc);
        }
        if let Some(typing) = self.text_edit.as_mut() {
            if !shown.contains(typing.id) {
                self.interaction = None;
                return;
            }
            if let Some((_, both)) = texts.iter().find(|(id, _)| *id == typing.id) {
                (typing.anchor, typing.caret) = both.selection(typing.anchor, typing.caret);
                typing.splices = both.splices.clone();
            } else if let Some((was, now)) = before.node(typing.id).and_then(|n| n.kind.text()).zip(shown.node(typing.id).and_then(|n| n.kind.text()))
                && was.characters != now.characters
            {
                let splices = came.get(&typing.id).and_then(|edits| Splices::of_edits(was, now, edits));
                let splices = splices.unwrap_or_else(|| Splices::between(&was.characters, &now.characters));
                (typing.anchor, typing.caret) = splices.selection(typing.anchor, typing.caret);
                typing.splices = Splices::new(now.char_count());
            }
        }
        self.doc = shown;
    }

    /// The KDM state holds the bytes of images the document only names: the documents of this tab
    /// that name them get them, the committed one and the one edited apart, so an open edit goes
    /// on as it was. No content changes: a saved document stays saved.
    fn take_image_bytes(&mut self) {
        let Some(held) = self.link.kdm.as_ref().map(|kdm| kdm.document().clone()) else { return };
        let found = |hash: &str| held.images.get(hash).map(|image| image.bytes.clone());
        let (was, edited) = (self.committed(), self.edit_open());
        let mut filled = was.clone();
        if fill_images(&mut filled, found) {
            self.file_follows(&was, &filled);
            self.link.synced = filled.clone();
            if !edited {
                *self.document_itself_mut() = filled.clone();
            }
            if let Some(it) = &mut self.interaction {
                it.doc = filled;
            }
        }
        if edited {
            fill_images(self.document_itself_mut(), found);
        }
        if self.text_preview.is_some() {
            fill_images(&mut self.doc, found);
        }
        self.revision += 1;
    }

    /// The KDM state entries a save writes into the file, the KDM state's content (none without a
    /// KDM state), and what is saved once that file is written ([`DocState::mark_saved`]).
    pub(crate) fn encode_kdm_state(&self) -> Result<(Entries, Encoded)> {
        let (entries, base) = match self.link.kdm.as_ref() {
            Some(kdm) => {
                let saved = file::save(kdm).map_err(kdm_error)?;
                (saved.entries, Some(saved.base))
            }
            None => (Vec::new(), None),
        };
        let encoded = Encoded { doc: self.committed(), base };
        self.note_encoded(Some(encoded.clone()));
        Ok((entries, encoded))
    }

    /// What the last file encoded holds.
    pub(crate) fn last_encoded(&self) -> Option<Encoded> {
        self.link.encoded.lock().ok().and_then(|last| last.clone())
    }

    /// Remembers what the last file encoded holds.
    pub(crate) fn note_encoded(&self, encoded: Option<Encoded>) {
        if let Ok(mut last) = self.link.encoded.lock() {
            *last = encoded;
        }
    }

    /// Whether `doc` is what a file holds: the saved document, or the one last encoded.
    pub(crate) fn is_in_file(&self, doc: &Arc<Document>) -> bool {
        Arc::ptr_eq(&self.saved_doc, doc)
            || self.link.encoded.lock().is_ok_and(|last| last.as_ref().is_some_and(|encoded| Arc::ptr_eq(&encoded.doc, doc)))
    }

    /// `now` has the content `was` had: where `was` is what a file holds, `now` is.
    pub(crate) fn file_follows(&mut self, was: &Arc<Document>, now: &Arc<Document>) {
        if Arc::ptr_eq(&self.saved_doc, was) {
            self.saved_doc = now.clone();
        }
        if let Ok(mut last) = self.link.encoded.lock()
            && let Some(encoded) = last.as_mut()
            && Arc::ptr_eq(&encoded.doc, was)
        {
            encoded.doc = now.clone();
        }
    }
}

impl Session {
    /// Turns the bridge on: every open document (and every one opened later) gets a KDM state.
    pub fn enable_kdm(&mut self) {
        self.kdm_on = true;
        self.sync_all_kdm();
    }

    pub fn kdm_enabled(&self) -> bool {
        self.kdm_on
    }

    /// Who the running (or next) command acts for: the origin of [`Session::execute_as`], or the
    /// local person.
    pub fn origin(&self) -> Origin {
        self.origin.clone().unwrap_or_else(local_person)
    }

    /// The undo scope of [`Session::origin`].
    pub fn undo_scope(&self) -> UndoScope {
        scope_of(&self.origin())
    }

    /// Sets who the following commands act for (`None`: the local person); answers the previous
    /// setting, to put back.
    pub fn set_origin(&mut self, origin: Option<Origin>) -> Option<Origin> {
        std::mem::replace(&mut self.origin, origin)
    }

    /// [`Session::execute`] as `origin` (a person, an agent): the KDM state records the edit as
    /// theirs, and it undoes in their scope.
    pub fn execute_as(&mut self, id: &str, params: &Value, origin: &Origin) -> Result<Value> {
        let previous = self.set_origin(Some(origin.clone()));
        let r = self.execute(id, params);
        self.set_origin(previous);
        r
    }

    /// Sets the text being typed in aside, so that someone else's change made now is a step of its own:
    /// what was typed so far becomes a step of the person's. A text box with nothing in it yet and a
    /// widget's field make no step, and are done again over the change. `None` when no text is being
    /// edited; [`Session::resume_typing`] goes on with it.
    pub fn pause_typing(&mut self) -> Result<Option<PausedTyping>> {
        textpreview::end(self);
        let ds = self.ds()?;
        let (Some(it), Some(typing)) = (&ds.interaction, &ds.text_edit) else { return Ok(None) };
        let text = ds.doc.node(typing.id).and_then(|n| n.kind.text());
        let unfinished = (typing.created && text.is_none_or(|t| t.characters.trim().is_empty())) || widgets::field_of(&ds.doc, typing.id).is_some();
        let mut paused = PausedTyping {
            uid: ds.uid,
            label: it.label.clone(),
            page: it.page,
            selection: if unfinished { it.selection.clone() } else { vec![typing.id] },
            typing: typing.clone(),
            edit: if unfinished { ds.open_edit()? } else { Vec::new() },
            base: ds.committed(),
            before: ds.document_itself().clone(),
            since: None,
        };
        if unfinished {
            // A text box put aside keeps its id: nothing made meanwhile gets it.
            self.ds_mut()?.note_floor();
            self.cancel_interaction()?;
            self.sync_all_kdm();
        } else {
            paused.typing.created = false;
            paused.typing.splices = Splices::new(text.map_or(0, kition_design_doc::TextData::char_count));
            self.commit_interaction()?;
        }
        let ds = self.ds_mut()?;
        ds.text_edit = None;
        ds.apply_client();
        if !unfinished {
            paused.base = ds.committed();
            paused.before = paused.base.clone();
        }
        paused.since = ds.kdm().map(DesignSession::version);
        Ok(Some(paused))
    }

    /// Goes on with the text edit `paused` over what was changed meanwhile, on the page it is on: its
    /// text cursor and selection stay at their letters, and an input method's context goes on. The
    /// edit has ended when its layer is gone, or the design can't be edited now.
    pub fn resume_typing(&mut self, paused: PausedTyping) {
        let PausedTyping { uid, label, page, selection, typing, edit, base, before, since } = paused;
        let Some(ds) = self.ds_mut().ok().filter(|ds| ds.uid == uid) else { return };
        if ds.doc.pages.contains(&page) {
            ds.page = page;
        }
        ds.selection = selection;
        ds.clean_selection();
        if self.begin_interaction(&label).is_err() {
            return;
        }
        let Ok(ds) = self.ds_mut() else { return };
        ds.selection = vec![typing.id];
        ds.text_edit = Some(typing);
        ds.resume_edit(&base, &before, &edit, since.as_ref());
        ds.clean_selection();
        ds.revision += 1;
    }

    /// Writes every document's changes to its KDM state (what a top-level call does at its end);
    /// the binding calls it after tool events.
    pub fn sync_kdm(&mut self) {
        self.sync_all_kdm();
    }

    pub(crate) fn sync_all_kdm(&mut self) {
        if !self.kdm_on || self.kdm_depth > 0 {
            return;
        }
        let origin = self.origin();
        let live: Vec<u64> = self.docs.iter().map(|ds| ds.uid).filter(|uid| self.live_doc(*uid)).collect();
        for ds in self.docs.iter_mut().filter(|ds| !live.contains(&ds.uid)) {
            ds.sync_kdm(&origin);
        }
    }

    /// The active document's KDM state, if it has one (never makes one).
    pub fn kdm(&self) -> Option<&DesignSession> {
        self.ds().ok()?.kdm()
    }

    /// How many times the active document left its KDM state.
    pub fn kdm_resets(&self) -> u64 {
        self.ds().map_or(0, DocState::kdm_resets)
    }

    /// The active document's KDM identity, `None` before it has a KDM state.
    pub fn doc_id(&self) -> Option<String> {
        Some(self.kdm()?.doc_id().to_string())
    }

    fn active_kdm(&mut self) -> Result<&mut DesignSession> {
        let origin = self.origin();
        let ds = self.ds_mut()?;
        ds.sync_kdm(&origin);
        ds.link.kdm.as_mut().ok_or_else(no_kdm_state)
    }

    pub fn version(&mut self) -> Result<Version> {
        Ok(self.active_kdm()?.version())
    }

    pub fn snapshot(&mut self) -> Result<Vec<u8>> {
        self.active_kdm()?.snapshot().map_err(kdm_error)
    }

    /// SHA-256 of the active document's replicated state: equal on KDM states that converged.
    pub fn state_hash(&mut self) -> Result<String> {
        self.active_kdm()?.state_hash().map_err(kdm_error)
    }

    /// The canonical state (`KdmState::state_json`).
    pub fn state_json(&mut self) -> Result<Value> {
        self.active_kdm()?.kdm_state().state_json().map_err(kdm_error)
    }

    /// The active document's changes since `since` (`Version::empty()` for all of them).
    pub fn export_changes(&mut self, since: &Version) -> Result<Vec<u8>> {
        self.active_kdm()?.export_changes(since).map_err(kdm_error)
    }

    /// The images the active design names, as asset references: the host's assets
    /// ([`DesignSession::assets`]).
    pub fn assets(&mut self) -> Result<Vec<kition_design_kdm::asset::AssetRef>> {
        Ok(self.active_kdm()?.assets())
    }

    /// The bytes of the image `hash`, when the session holds them.
    pub fn asset_bytes(&mut self, hash: &str) -> Result<Option<Arc<[u8]>>> {
        Ok(self.active_kdm()?.asset_bytes(hash))
    }

    /// The images the active design names whose bytes the session does not hold, and those of a
    /// saved version shown in its place.
    pub fn missing_assets(&mut self) -> Result<Vec<String>> {
        let mut missing = self.active_kdm()?.missing_assets();
        let ds = self.ds()?;
        if ds.preview.is_some() {
            missing.extend(ds.doc.images.iter().filter(|(_, image)| image.bytes.is_empty()).map(|(hash, _)| hash.clone()));
            missing.sort();
            missing.dedup();
        }
        Ok(missing)
    }

    /// Adds image bytes by hash (the host's assets, as the editor reads them; not an edit).
    /// Answers whether what is shown changed: the design, or a saved version in its place.
    pub fn add_blobs(&mut self, blobs: &MemoryBlobs) -> Result<bool> {
        let filled = self.active_kdm()?.add_blobs(blobs).map_err(kdm_error)?;
        let ds = self.ds_mut()?;
        if filled {
            ds.take_image_bytes();
        }
        let shown = ds.preview.is_some() && fill_images(&mut ds.doc, |hash| blobs.0.get(hash).map(|bytes| Arc::new(bytes.to_vec())));
        if shown {
            ds.revision += 1;
        }
        Ok(filled || shown)
    }

    /// Imports a collaborator's (or stored) changes into the active document's KDM state. Local
    /// edits not written yet are written first; the document and its selection follow the
    /// KDM state, an open edit over it; one whose view could not be loaded leaves it (a reset).
    /// Changes the KDM state had already leave everything as it is.
    pub fn import_changes(&mut self, bytes: &[u8]) -> Result<()> {
        let edit = self.ds()?.open_edit()?;
        let kdm = self.active_kdm()?;
        let before = kdm.version();
        let result = kdm.import_changes(bytes);
        let changed = kdm.version() != before;
        let follow = changed && (result.is_ok() || kdm.view_loaded());
        let ds = self.ds_mut()?;
        if follow {
            ds.follow_kdm(&edit, Some(&before));
        } else if changed {
            ds.detach_kdm();
        }
        result.map_err(kdm_error)
    }

    /// An ordered acknowledgement changes the history cursor only. On receive the open edit goes on
    /// over the new committed scene before the canvas shows it.
    pub fn import_live(&mut self, request: kition_design_kdm::kition_kit::kdm::live_port::LiveRequest) -> Result<bool> {
        use kition_design_kdm::kition_kit::kdm::live_port::LiveRequest;
        let start = matches!(request, LiveRequest::Start(_)) && !self.kdm().is_some_and(DesignSession::ordered);
        let edit = if matches!(request, LiveRequest::Receive(..)) { self.ds()?.open_edit()? } else { Vec::new() };
        let kdm = self.active_kdm()?;
        let before = kdm.version();
        let changed = kdm.import_live(request).map_err(kdm_error)?;
        let ds = self.ds_mut()?;
        if start {
            ds.history.undo.clear();
            ds.history.redo.clear();
        }
        ds.mark();
        if changed {
            ds.follow_kdm(&edit, Some(&before));
        }
        Ok(changed)
    }

    /// Takes a draft's changes into the active document's KDM state (`mergeChanges`,
    /// `KdmState::merge_changes`) as one undo step of the **person** (KitModel M12a: the person
    /// accepts the draft, also one an agent made, and the KDM state records it in the person's
    /// scope whatever `origin` names; none for a `system` or `import` origin): local edits not
    /// written yet are written first, the document follows the KDM state as after an import, and
    /// the person's one Undo takes the whole draft back. Answers whether it changed the KDM state,
    /// the KDM state's version just before the merge (what `KdmState::diff_since` reads the
    /// merge's summary from) and the undo scope the merge's step went to (`DraftMerge::scope`:
    /// the person's, `None` for no step). A refused merge changes nothing.
    pub fn merge_draft(&mut self, bytes: &[u8], origin: &Origin) -> Result<(bool, Version, Option<UndoScope>)> {
        const LABEL: &str = "Merge draft";
        let uid = self.ds()?.uid;
        if let Some(why) = self.live_read_only(uid) {
            return Err(EngineError::Disabled(LABEL.into(), why.into()));
        }
        let own = self.origin();
        let ds = self.ds_mut()?;
        if ds.preview.is_some() {
            return Err(EngineError::Disabled(LABEL.into(), PREVIEW_READ_ONLY.into()));
        }
        ds.sync_kdm(&own);
        let edit = ds.open_edit()?;
        let (doc, selection, page) = (ds.committed(), ds.selection.clone(), ds.page);
        let kdm = ds.link.kdm.as_mut().ok_or_else(no_kdm_state)?;
        let before = kdm.version();
        let (scope, result) = match kdm.merge_changes(bytes, origin) {
            Ok((scope, repaired)) => (scope, repaired),
            Err(error) => (None, Err(error)),
        };
        let changed = kdm.version() != before;
        if !changed {
            result.map_err(kdm_error)?;
            return Ok((false, before, None));
        }
        if result.is_err() && !kdm.view_loaded() {
            ds.detach_kdm();
            return result.map_err(kdm_error).map(|()| (true, before, scope));
        }
        ds.follow_kdm(&edit, Some(&before));
        // The KDM state records a merge in the person's scope (M12a), whoever made the draft: the
        // engine's history takes the step where the KDM state put it.
        if let Some(scope) = scope {
            ds.push_undo(LABEL, doc, selection, page, scope);
            if let Some(top) = ds.history.undo.last_mut() {
                top.steps = 1;
            }
        }
        ds.mark();
        result.map_err(kdm_error).map(|()| (true, before, scope))
    }

    /// Gives the active document's comments back what a `mirror` comments part restores
    /// (`kition_kit::comments::reconcile_own`): each named message's author's user id and its
    /// mentioned people's ids, by the id `comment.list` gives it, as one `system` change labelled
    /// `comments`, outside both undo scopes. A document that was clean stays clean. Errs, changing
    /// nothing, without a KDM state, when a restoration names no message, or while a gesture or a
    /// preview is open.
    pub fn restore_comments(&mut self, restorations: &[kition_design_kdm::kition_kit::comments::Restoration]) -> Result<()> {
        if restorations.is_empty() {
            return Ok(());
        }
        let origin = self.origin();
        let ds = self.ds_mut()?;
        if ds.interaction.is_some() || ds.text_preview.is_some() || ds.preview.is_some() {
            return Err(EngineError::Other("comments are not restored while a gesture or a preview is open".into()));
        }
        ds.sync_kdm(&origin);
        let kdm = ds.link.kdm.as_mut().ok_or_else(no_kdm_state)?;
        let mut after = (**kdm.document()).clone();
        for restored in restorations {
            let message = after
                .comments
                .iter_mut()
                .find_map(|c| {
                    let index = c.messages().enumerate().position(|(i, m)| m.id != 0 && crate::cmd::comment::comment_id(m, i) == restored.id)?;
                    c.message_mut(index)
                })
                .ok_or_else(|| EngineError::Other(format!("no comment {:?}", restored.id)))?;
            if let Some(author) = &restored.author {
                message.author.clone_from(author);
            }
            if let Some(mentions) = &restored.mentions {
                message.mentions = serde_json::to_value(mentions).map_err(|error| EngineError::Other(error.to_string()))?;
            }
        }
        kdm.record(&Origin::system("comments"), &Arc::new(after)).map_err(kdm_error)?;
        let was = ds.doc.clone();
        ds.follow_kdm(&[], None);
        let now = ds.committed();
        ds.file_follows(&was, &now);
        Ok(())
    }

    /// Takes in what another program saved to the active document's file while the document was
    /// clean (kition-sdk `KitDocument::reconcile_reread`); `fresh` is that file read again. Only
    /// what it holds differently is written, as one `import` transaction: that is outside both
    /// undo scopes, so the person's and agents' undo steps stay and each still undoes only its
    /// own change. Layers keep their ids, so the selection and the edit modes stay. The parts of
    /// the file outside the KDM state (the published library) are the file's. The document ends
    /// clean. Errs, changing nothing, without a KDM state, or while a gesture, a text preview or a
    /// version preview is open.
    pub fn reconcile_reread(&mut self, fresh: &DocState) -> Result<()> {
        let origin = self.origin();
        let ds = self.ds_mut()?;
        if ds.interaction.is_some() || ds.text_preview.is_some() || ds.preview.is_some() {
            return Err(EngineError::Other("the file changed while a gesture or a preview was open: open the file again".into()));
        }
        ds.sync_kdm(&origin);
        let kdm = ds.link.kdm.as_mut().ok_or_else(no_kdm_state)?;
        kdm.record(&Origin::new(OriginKind::Import, "file reread").with_label("file"), &fresh.doc).map_err(kdm_error)?;
        // The published library is kept in the file, not in the KDM state; `follow_kdm` takes it
        // from the document, so the document takes the file's first.
        let same = match (&ds.doc.published, &fresh.doc.published) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            Arc::make_mut(&mut ds.doc).published.clone_from(&fresh.doc.published);
        }
        ds.follow_kdm(&[], None);
        ds.take_file_parts(fresh);
        ds.saved_as_committed();
        Ok(())
    }

    /// Opens another KDM state's snapshot (with the blobs it references) as a new document, a
    /// KDM state of the same KDM document under a fresh actor, and makes it active: clean, with an
    /// empty history.
    pub fn open_snapshot(&mut self, snapshot: &[u8], blobs: MemoryBlobs) -> Result<usize> {
        let kdm = DesignSession::open(snapshot, &[], blobs).map_err(kdm_error)?;
        let mut ds = DocState::new((**kdm.document()).clone(), None);
        ds.link.client = client_for(&ds.doc, kdm.kdm_state().actor());
        ds.link.kdm = Some(kdm);
        ds.apply_client();
        ds.link.synced = ds.doc.clone();
        ds.saved_as_committed();
        self.docs.push(ds);
        self.active = self.docs.len() - 1;
        Ok(self.active)
    }

    /// Puts the active document on another KDM state of it (a host's stored KDM state, or a sync
    /// room's): the KDM state's own identity, with the document recorded on top as one `import`
    /// transaction when the KDM state does not hold it. The document stays as it is and clean.
    pub fn attach_kdm_state(&mut self, snapshot: &[u8], blobs: MemoryBlobs) -> Result<()> {
        let ds = self.ds_mut()?;
        let current = ds.committed();
        let mut all = blobs;
        all.0.extend(kition_design_kdm::blobs_of(&current).0);
        let mut kdm = DesignSession::open(snapshot, &[], all).map_err(kdm_error)?;
        if !kdm.adopt_equal(&current) {
            kdm.record(&Origin::new(OriginKind::Import, "file").with_label("file"), &current).map_err(kdm_error)?;
        }
        ds.link.client = client_for(&current, kdm.kdm_state().actor());
        ds.link.kdm = Some(kdm);
        ds.link.file = None;
        ds.link.base = None;
        ds.link.synced = current;
        ds.mark();
        ds.apply_client();
        Ok(())
    }

    /// Puts the active document on another KDM state of it and takes the KDM state's content as the
    /// document, clean: a host's stored KDM state that holds the file's content and what the file
    /// never got (a commenter's comments, since a read-only document's file is never written).
    /// [`Session::attach_kdm_state`] instead keeps the document as it is, so the file wins.
    pub fn adopt_kdm_state(&mut self, snapshot: &[u8], blobs: MemoryBlobs) -> Result<()> {
        let ds = self.ds_mut()?;
        let current = ds.committed();
        let mut all = blobs;
        all.0.extend(kition_design_kdm::blobs_of(&current).0);
        let kdm = DesignSession::open(snapshot, &[], all).map_err(kdm_error)?;
        ds.link.client = client_for(kdm.document(), kdm.kdm_state().actor());
        ds.link.kdm = Some(kdm);
        ds.link.file = None;
        ds.link.base = None;
        ds.follow_kdm(&[], None);
        ds.mark();
        ds.saved_as_committed();
        Ok(())
    }
}
