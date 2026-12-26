//! [`DesignSession`]: one document's KDM state, its view and its blobs, for the engine's command
//! bridge (`docs/features/kdm.md` section 4).
//!
//! It is `kition_kit::session::KitSession`'s flow on concrete parts, as Kition Vector's and
//! Design's sessions are: transactions with an origin, the KDM state's undo in scopes, the change
//! exchange, the repair after an import, an undo or a redo (and inside a merge's step), and the
//! view patched from the KDM state. Edits are diff-bridged: the engine changes its own [`Document`] and
//! [`DesignSession::record`] writes what changed as one transaction, then adopts it as the view.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use kition_design_doc::{Document, NodeId};
use kition_kit::kdm::{ActorId, DocId, KdmError, KdmState, ObjectId, Origin, OriginKind, Tx, UndoOutcome, UndoScope, Version};
use kition_kit::session::{BlobSource, KitError, MemoryBlobs, TextEdit};
use serde_json::Value;

use crate::ids::Ids;
use crate::read::{Reuse, read_document, read_with};
use crate::{Result, kit_err, schema, validate, write_changes, write_document};

/// What a recording would write ([`DesignSession::planned_writes`]).
#[derive(Clone, Debug, Default)]
pub struct Planned {
    /// The existing objects written (changed or deleted) and their types.
    pub objects: Vec<(ObjectId, String)>,
    /// The `Design.settings` keys set or deleted.
    pub settings: Vec<String>,
}

/// One open document as a KDM state and the engine's view of it.
pub struct DesignSession {
    kdm_state: KdmState,
    ordered: bool,
    view: Arc<Document>,
    ids: Ids,
    /// The image bytes this session holds, by hash: the host's assets, handed over by the editor
    /// or brought by an import. Never in the KDM state, a change or a file.
    blobs: MemoryBlobs,
}

impl std::fmt::Debug for DesignSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesignSession").field("doc", &self.kdm_state.doc_id()).field("actor", &self.kdm_state.actor()).finish_non_exhaustive()
    }
}

/// Whether a transaction of `origin` is an undo step: a person's, an agent's or an extension's,
/// never an import's or the system's.
pub fn undoable(origin: &Origin) -> bool {
    !matches!(origin.kind, OriginKind::System | OriginKind::Import)
}

/// [`KdmState::transact`] with a kit error kept aside (the KDM's closure fails with a [`KdmError`]).
fn transact(kdm_state: &mut KdmState, origin: &Origin, f: impl FnOnce(&mut Tx<'_>) -> Result<bool>) -> Result<bool> {
    let mut kit_error = None;
    let result = kdm_state.transact(origin, |tx| {
        f(tx).map_err(|error| match error {
            KitError::Kdm(error) => error,
            other => {
                let message = other.to_string();
                kit_error = Some(other);
                KdmError::Engine(message)
            }
        })
    });
    match (result, kit_error) {
        (_, Some(error)) => Err(error),
        (result, None) => result.map_err(kit_err),
    }
}

/// The repair (rules V1 to V13) in a `system` transaction labelled `repair`, written only when
/// there is something to repair: after an open, an import, an undo or a redo.
fn repair(kdm_state: &mut KdmState) -> Result<()> {
    let everything = BTreeSet::new();
    transact(kdm_state, &Origin::system("repair"), |tx| validate(tx, &everything)).map(|_| ())
}

/// The repair as a merge runs it inside its transaction (`KdmState::merge_changes_repaired`,
/// `compare_changes_repaired`, `merged_state_repaired`): its writes are part of the merge's one
/// step, so one undo gives back the exact state before the merge and one redo the repaired one.
fn in_merge(tx: &mut Tx<'_>, _changed: &BTreeSet<ObjectId>) -> std::result::Result<(), KdmError> {
    crate::validate::repair(tx).map(drop)
}

/// The image bytes `doc` holds, by hash (images whose bytes have not arrived are left out).
pub fn blobs_of(doc: &Document) -> MemoryBlobs {
    MemoryBlobs(
        doc.images.iter().filter(|(_, img)| !img.bytes.is_empty()).map(|(hash, img)| (hash.clone(), Arc::from(img.bytes.as_slice()))).collect(),
    )
}

impl DesignSession {
    /// A new KDM state holding `document`, written in one creating transaction of `origin` (a
    /// `system` or `import` one: never an undo step). The view is `document` itself.
    pub fn create(document: &Arc<Document>, origin: &Origin) -> Result<Self> {
        let mut blobs = MemoryBlobs::default();
        let mut ids = Ids::default();
        let (mut kdm_state, ()) =
            KdmState::create_with(schema()?, DocId::new(), ActorId::random(), origin, |tx| write_document(tx, document, &mut ids, &mut blobs))
                .map_err(kit_err)?;
        kdm_state.take_changed();
        Ok(Self { kdm_state, ordered: false, view: document.clone(), ids, blobs })
    }

    /// Opens a snapshot (or a full change export) and the changes logged after it, in order, as
    /// a new KDM state of a fresh actor; `blobs` holds what they reference. The state is repaired
    /// once, so a file a merge left inconsistent opens consistent.
    pub fn open(snapshot: &[u8], changes: &[Vec<u8>], blobs: MemoryBlobs) -> Result<Self> {
        let mut kdm_state = KdmState::load(schema()?, snapshot, ActorId::random()).map_err(kit_err)?;
        for change in changes {
            kdm_state.import_changes(change).map_err(kit_err)?;
        }
        repair(&mut kdm_state)?;
        kdm_state.take_changed();
        let (doc, ids) = read_document(&kdm_state, &blobs).map_err(kit_err)?;
        Ok(Self { kdm_state, ordered: false, view: Arc::new(doc), ids, blobs })
    }

    /// The document a saved version holds (Kit UI protocol 7m: the host's checkpoint carries its
    /// own `snapshot`), read from those bytes (a KDM snapshot or a file's content) with this
    /// session's blobs. Refuses bytes that are not this document's (another docId) or do not load.
    /// Never changes this session.
    pub fn document_at(&self, snapshot: &[u8]) -> Result<Document> {
        let mut kdm_state = KdmState::load(schema()?, snapshot, ActorId::random()).map_err(kit_err)?;
        if kdm_state.doc_id() != self.kdm_state.doc_id() {
            return Err(KitError::new(format!(
                "not-this-document: the version is of document {}, not {}",
                kdm_state.doc_id(),
                self.kdm_state.doc_id()
            )));
        }
        repair(&mut kdm_state)?;
        let (doc, _) = read_document(&kdm_state, &self.blobs).map_err(kit_err)?;
        Ok(doc)
    }

    /// The view: the document as of the last record, undo, redo or import.
    pub fn document(&self) -> &Arc<Document> {
        &self.view
    }

    pub fn ids(&self) -> &Ids {
        &self.ids
    }

    /// Writes what differs between the view and `after` as one transaction of `origin`, then makes
    /// `after` the view. Answers how many undo steps that made: 1, or 0 when nothing replicated
    /// changed or `origin` is not an undoable one. On failure nothing is written and the view is
    /// unchanged.
    pub fn record(&mut self, origin: &Origin, after: &Arc<Document>) -> Result<u32> {
        let mut ids = self.ids.clone();
        let before = self.kdm_state.version();
        let (view, blobs) = (&self.view, &mut self.blobs);
        let result = transact(&mut self.kdm_state, origin, |tx| write_changes(tx, view, after, &mut ids, blobs).map_err(KitError::Kdm));
        self.kdm_state.take_changed();
        result?;
        self.view = after.clone();
        self.ids = ids;
        let wrote = self.kdm_state.version() != before;
        Ok(u32::from(wrote && undoable(origin)))
    }

    /// What recording `after` would write, without writing it: the existing objects the
    /// transaction would change or delete, with their types, and the `Design.settings` keys it
    /// would set or delete. The live session's leases are planned from it (`bindings/wasm`
    /// `live.rs`): every object and every setting a command writes is a scope. The diff is the one
    /// [`DesignSession::record`] writes, made on a draft of the KDM state that is then dropped;
    /// objects the transaction creates are left out (no one else can hold them).
    pub fn planned_writes(&self, after: &Document) -> Result<Planned> {
        let mut draft = self.kdm_state.fork(ActorId::random()).map_err(kit_err)?;
        let mut ids = self.ids.clone();
        let mut sink = MemoryBlobs::default();
        let view = &self.view;
        transact(&mut draft, &Origin::system("plan"), |tx| write_changes(tx, view, after, &mut ids, &mut sink).map_err(KitError::Kdm))?;
        let mut objects = Vec::new();
        for id in draft.take_changed() {
            if let Ok(ty) = self.kdm_state.object_type(&id) {
                objects.push((id, ty));
            }
        }
        let old = crate::write::settings(view).map_err(kit_err)?;
        let new = crate::write::settings(after).map_err(kit_err)?;
        let mut settings: Vec<String> = new.iter().filter(|(k, v)| old.get(*k) != Some(*v)).map(|(k, _)| k.clone()).collect();
        settings.extend(old.keys().filter(|k| !new.contains_key(*k)).cloned());
        Ok(Planned { objects, settings })
    }

    /// Makes `document` the view when it holds exactly the view's content (the engine's own undo
    /// snapshot of what the KDM state now holds), keeping its `Arc`s. Answers whether it did.
    pub fn adopt_equal(&mut self, document: &Arc<Document>) -> bool {
        if Arc::ptr_eq(document, &self.view) {
            return true;
        }
        if !crate::same_content(&self.view, document) {
            return false;
        }
        self.view = document.clone();
        true
    }

    /// Whether the KDM state holds `document`'s content (written to a scratch KDM state and read back,
    /// so both go through the same form).
    pub fn holds(&self, document: &Arc<Document>) -> Result<bool> {
        let scratch = Self::create(document, &Origin::system("compare"))?;
        let (theirs, _) = read_document(&scratch.kdm_state, &scratch.blobs).map_err(kit_err)?;
        let (mine, _) = read_document(&self.kdm_state, &self.blobs).map_err(kit_err)?;
        Ok(crate::same_content(&theirs, &mine))
    }

    /// Undoes this KDM state's last step of `scope` (never an import or a repair), repairs the result
    /// and patches the view. Answers whether there was one.
    pub fn undo_in(&mut self, scope: UndoScope) -> Result<bool> {
        Ok(self.step_in(scope, true)?.is_done())
    }

    pub fn redo_in(&mut self, scope: UndoScope) -> Result<bool> {
        Ok(self.step_in(scope, false)?.is_done())
    }

    /// Undoes (`undo`) or redoes this KDM state's last step of `scope`, repairs the result and patches
    /// the view. Answers which steps the KDM state took off its stack ([`UndoOutcome`]: the steps it
    /// passed over, their objects gone since, and the one it took back), so a history kept beside
    /// it stays in step.
    pub fn step_in(&mut self, scope: UndoScope, undo: bool) -> Result<UndoOutcome> {
        let can = if undo { self.kdm_state.can_undo_in(scope) } else { self.kdm_state.can_redo_in(scope) };
        if !can {
            return Ok(UndoOutcome::default());
        }
        let outcome = if undo { self.kdm_state.undo_in(scope) } else { self.kdm_state.redo_in(scope) }.map_err(kit_err)?;
        self.settle()?;
        Ok(outcome)
    }

    /// Takes a draft's changes (made on a fork of this KDM state) in as one transaction of `origin`
    /// with the repair of the merged state in it (`KdmState::merge_changes_repaired`): one undo step
    /// of the person (KitModel M12a, also for an agent's `origin`) unless `origin` is a `system` or
    /// `import` one, and that one step's undo gives back the exact state before the merge. Patches
    /// the view as an import does; add the draft's blobs first ([`DesignSession::add_blobs`]). A
    /// refused merge (also one whose repair fails) changes nothing (the outer error). Answers the
    /// undo scope the merge's step was recorded in (`DraftMerge::scope`, `None` for no step) and
    /// whether the view read the merged state: a merge whose view failed is still taken in.
    pub fn merge_changes(&mut self, bytes: &[u8], origin: &Origin) -> Result<(Option<UndoScope>, Result<()>)> {
        let merged = self.kdm_state.merge_changes_repaired(bytes, origin, in_merge).map_err(kit_err)?;
        let changed = self.kdm_state.take_changed();
        let read = if changed.is_empty() { Ok(()) } else { self.refresh(&changed) };
        Ok((merged.scope, read))
    }

    /// What merging a draft's changes would change in the design now, the repair included as
    /// [`DesignSession::merge_changes`] runs it (`KdmState::compare_changes_repaired`), so a draft's
    /// preview is what accepting it gives. Nothing changes; refuses what the merge refuses.
    pub fn compare_changes(&self, bytes: &[u8]) -> Result<kition_kit::kdm::diff::StateDiff> {
        self.kdm_state.compare_changes_repaired(bytes, in_merge).map_err(kit_err)
    }

    /// The canonical state merging a draft's changes would give, the repair included
    /// (`KdmState::merged_state_repaired`, see [`DesignSession::compare_changes`]); nothing changes.
    pub fn merged_state(&self, bytes: &[u8]) -> Result<serde_json::Value> {
        self.kdm_state.merged_state_repaired(bytes, in_merge).map_err(kit_err)
    }

    pub fn can_undo_in(&self, scope: UndoScope) -> bool {
        self.kdm_state.can_undo_in(scope)
    }

    pub fn can_redo_in(&self, scope: UndoScope) -> bool {
        self.kdm_state.can_redo_in(scope)
    }

    /// Imports remote or stored changes (their blobs added first, [`DesignSession::add_blobs`]),
    /// repairs the merged state and patches the view. Only the repair runs: no derived edit (auto
    /// layout, text fit, instance propagation) follows a merge (`docs/features/kdm.md` section 4.1).
    pub fn import_changes(&mut self, bytes: &[u8]) -> Result<()> {
        self.kdm_state.import_changes(bytes).map_err(kit_err)?;
        self.settle()
    }

    /// Apply the SDK's routed ordered operation and refresh only a changed view.
    pub fn import_live(&mut self, request: kition_kit::kdm::live_port::LiveRequest) -> Result<bool> {
        request.apply(&mut self.kdm_state, in_merge).map_err(kit_err)?;
        self.ordered = true;
        let changed = self.kdm_state.take_changed();
        if changed.is_empty() {
            return Ok(false);
        }
        self.refresh(&changed)?;
        Ok(true)
    }

    pub fn ordered(&self) -> bool {
        self.ordered
    }

    /// Whether the KDM state's state reads as a document.
    pub fn view_loaded(&self) -> bool {
        read_document(&self.kdm_state, &self.blobs).is_ok()
    }

    /// The images the design names, as their asset references (each `Image` object's `asset`, M30)
    /// sorted by reference. The editor keeps each in the host's asset store.
    pub fn assets(&self) -> Vec<crate::asset::AssetRef> {
        let mut out: Vec<crate::asset::AssetRef> = self
            .ids
            .images
            .values()
            .filter_map(|object| serde_json::from_value::<crate::asset::AssetRef>(self.kdm_state.get(object, "asset").ok()?).ok())
            .filter(crate::asset::AssetRef::is_valid)
            .collect();
        out.sort_by(|a, b| a.asset.cmp(&b.asset));
        out.dedup_by(|a, b| a.asset == b.asset);
        out
    }

    /// The bytes of the image `hash`, when the session holds them.
    pub fn asset_bytes(&self, hash: &str) -> Option<Arc<[u8]>> {
        self.blobs.0.get(hash).cloned().or_else(|| self.view.images.get(hash).filter(|i| !i.bytes.is_empty()).map(|i| Arc::from(i.bytes.as_slice())))
    }

    /// The images the design names whose bytes the session does not hold (a collaborator's, or
    /// a design opened from its file): the editor reads them from the host's asset store and hands
    /// them over ([`DesignSession::add_blobs`]).
    pub fn missing_assets(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .ids
            .images
            .keys()
            .filter(|hash| self.view.images.get(*hash).is_none_or(|i| i.bytes.is_empty()) && !self.blobs.0.contains_key(*hash))
            .cloned()
            .collect();
        out.sort();
        out
    }

    pub fn export_changes(&self, since: &Version) -> Result<Vec<u8>> {
        self.kdm_state.export_changes(since).map_err(kit_err)
    }

    /// What the changes since `since` did to the characters of the texts' fields, layer by layer, one
    /// after the other as this KDM state took them in ([`crate::text::Splices::of_edits`]). A layer
    /// is left out when its text was not edited, and all are when the changes are not kept one by one
    /// that far back.
    pub fn text_edits(&self, since: &Version) -> HashMap<NodeId, Vec<TextEdit>> {
        let mut out: HashMap<NodeId, Vec<TextEdit>> = HashMap::new();
        let changes = self.export_changes(since).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let Some(changes) = changes.as_ref().and_then(|value| value.get("changes")?.as_array()) else { return out };
        for op in changes.iter().filter_map(|change| change.get("ops")?.as_array()).flatten() {
            let number = |key: &str| op.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok());
            let insert = match op.get("op").and_then(Value::as_str) {
                Some("textInsert") => op.get("text").and_then(Value::as_str).unwrap_or_default().to_owned(),
                Some("textDelete") => String::new(),
                _ => continue,
            };
            let layer = op.get("id").and_then(Value::as_str).and_then(|id| self.ids.node_of(&ObjectId::from_string(id)));
            let (Some(layer), Some(index), Some("text")) = (layer, number("index"), op.get("field").and_then(Value::as_str)) else { continue };
            out.entry(layer).or_default().push(TextEdit { index, delete: number("count").unwrap_or(0), insert });
        }
        out
    }

    pub fn version(&self) -> Version {
        self.kdm_state.version()
    }

    pub fn snapshot(&self) -> Result<Vec<u8>> {
        self.kdm_state.snapshot().map_err(kit_err)
    }

    /// SHA-256 of the replicated state: equal on KDM states that converged.
    pub fn state_hash(&self) -> Result<String> {
        self.kdm_state.state_hash().map_err(kit_err)
    }

    pub fn doc_id(&self) -> DocId {
        self.kdm_state.doc_id()
    }

    pub fn kdm_state(&self) -> &KdmState {
        &self.kdm_state
    }

    /// Every blob the store holds.
    pub fn blobs(&self) -> &MemoryBlobs {
        &self.blobs
    }

    /// Adds image bytes by hash (the host's assets, as the editor reads them). Answers whether the
    /// view changed: images the design names whose bytes were missing are read again. Not an edit:
    /// nothing is written to the KDM state.
    pub fn add_blobs(&mut self, blobs: &MemoryBlobs) -> Result<bool> {
        let mut added = Vec::new();
        for (hash, bytes) in &blobs.0 {
            if !self.blobs.0.contains_key(hash) {
                self.blobs.0.insert(hash.clone(), bytes.clone());
                added.push(hash.clone());
            }
        }
        let late = self.missing_images(&added);
        if !late {
            return Ok(false);
        }
        let changed: BTreeSet<ObjectId> = self.kdm_state.objects_of_type("Image").into_iter().collect();
        self.refresh(&changed)?;
        Ok(true)
    }

    /// Whether an image the KDM state lists is missing from the view and now has its bytes.
    fn missing_images(&self, added: &[String]) -> bool {
        self.kdm_state.list(&crate::root_id(), "images").unwrap_or_default().iter().any(|o| {
            self.kdm_state
                .get(o, "key")
                .ok()
                .and_then(|k| k.as_str().map(str::to_owned))
                .is_some_and(|k| self.view.images.get(&k).is_none_or(|i| i.bytes.is_empty()) && added.contains(&k))
        })
    }

    /// Repairs what an import, undo or redo left, then patches the view with both.
    fn settle(&mut self) -> Result<()> {
        let mut changed = self.kdm_state.take_changed();
        if changed.is_empty() {
            return Ok(());
        }
        let repaired = repair(&mut self.kdm_state);
        changed.extend(self.kdm_state.take_changed());
        self.refresh(&changed)?;
        repaired
    }

    fn refresh(&mut self, changed: &BTreeSet<ObjectId>) -> Result<()> {
        let blobs: &dyn BlobSource = &self.blobs;
        let (doc, ids) = read_with(&self.kdm_state, blobs, Some(Reuse { view: &self.view, ids: &self.ids, changed })).map_err(kit_err)?;
        self.view = Arc::new(doc);
        self.ids = ids;
        Ok(())
    }
}
