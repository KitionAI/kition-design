//! Kition's collaboration members (engine contract 2; `docs/features/kdm.md`): the design as a KDM
//! KDM state.
//!
//! The engine keeps its own `Session` (the command bridge to each document's KDM state,
//! `kition_design_engine::kdm`), not a `kition_kit::session::KitSession`, so
//! `kition_kit::export_kit_session!` does not apply; these members are added by hand with the JS
//! names and shapes of kition-sdk's `session::web`, as Kition Vector and Design do, so Kition's
//! host code is the same for every kit. The wasm bindings are in [`web`].
//!
//! A `.kdesign` file carries its KDM state's content (`meta.json` and `content.json`: the state alone,
//! no history); the history is the KDM state the host stores (`snapshot`), never the file. The members below still answer `kdm_state/*` so a host can relay changes
//! between people editing the same design. A change carries no image bytes: an image is a reference
//! to the host's asset (`kition-asset:<sha256>`, the kit asset standard). The editor keeps the
//! design's images in the host's asset store ([`DesignDocument::assets`],
//! [`DesignDocument::asset_bytes`]) and hands the engine the bytes it lacks
//! ([`DesignDocument::wanted_assets`], [`DesignDocument::add_asset`]), so the blob bundles of the
//! SDK's contract (`blobs`, `blobsSince`, `addBlobs`, encoded `(64-char ASCII-hex sha256, u64 LE
//! length, bytes) * N`) are empty there. No host keeps attachments for the headless kit
//! (`kition_design_format::package_every_file`): its bundles hold the images the design names, so
//! an agent's draft keeps its pictures. Every engine takes a bundle, and refuses one whose bytes do
//! not hash to their name.
//!
//! `contractVersion()` stays 1, as kition-sdk's export macro answers it: Kition and
//! `@kition/sdk/editor` refuse a newer number, and recognise contract 2 by the manifest and these
//! members (platform `kits/engine.md`).

use std::sync::Arc;

use kition_design_engine::Session;
use kition_design_kdm::kition_kit::kdm::{Origin, UndoScope, Version};
use kition_design_kdm::kition_kit::session::{Damage, MemoryBlobs};
use kition_kit::KitDocument;
use serde_json::{Value, json};

use crate::{DesignDocument, engine_error};

fn decode_version(bytes: &[u8]) -> Result<Version, String> {
    if bytes.is_empty() { Ok(Version::empty()) } else { Version::decode(bytes).map_err(engine_error) }
}

impl DesignDocument {
    /// Opens a file with the KDM state a host stored for it (the Kit UI protocol's `kdm_state`
    /// capability: the document's history). A `.kdesign` of the same document is taken into the
    /// stored KDM state (`kition_kit::session::take_file`): nothing when the KDM state holds the file's
    /// state; otherwise its state, as one change keyed by object id, so the stored line of changes
    /// continues. A `.kdesign` of another document opens with its
    /// own content. Any other file opens on the stored KDM state, with the file recorded on top as
    /// one `import` transaction when the KDM state does not hold it; a stored KDM state that does not
    /// open is ignored and the file opens as [`KitDocument::open`] opens it; a damaged file gives
    /// way to the stored KDM state, one a newer Kition Design wrote is refused. Empty `bytes` mean
    /// there is no file yet, only the KDM state (a sync room's snapshot): the design is the KDM
    /// state's alone, and a KDM state that does not open is an error. The `.kdesign` file wins in
    /// the comments too: [`Self::open_with_kdm_state_keeping`] keeps the stored ones when the file
    /// is unchanged since.
    pub fn open_with_kdm_state(name: &str, bytes: &[u8], snapshot: &[u8], blobs: &[u8]) -> Result<Self, String> {
        Self::open_stored(name, bytes, snapshot, blobs, None)
    }

    /// [`Self::open_with_kdm_state`], with `file_unchanged` (the frame's `fileUnchanged`, the fifth
    /// argument of `openWithKdmState`): the file is as it was when the KDM state was stored, so the
    /// KDM state's comment threads and comments are the document's and stay
    /// (`kition_kit::session::take_file_keeping_comments`). A commenter's live there alone, since
    /// a read-only document's file is never written (Kit UI protocol UI-R7). A file changed since
    /// wins whole, its comments with it, and one that does not open is refused: the stored KDM
    /// state is not what that file holds, and the next save would write it over the file.
    pub fn open_with_kdm_state_keeping(name: &str, bytes: &[u8], snapshot: &[u8], blobs: &[u8], file_unchanged: bool) -> Result<Self, String> {
        Self::open_stored(name, bytes, snapshot, blobs, Some(file_unchanged))
    }

    /// Both openings; `file_unchanged` is `None` when the host did not say.
    pub(crate) fn open_stored(name: &str, bytes: &[u8], snapshot: &[u8], blobs: &[u8], file_unchanged: Option<bool>) -> Result<Self, String> {
        let keeps_comments = file_unchanged == Some(true);
        let blobs = blobs_from(blobs);
        if bytes.is_empty() {
            let mut session = Session::empty();
            session.open_snapshot(snapshot, blobs?).map_err(engine_error)?;
            return Self::from_session(session);
        }
        if snapshot.is_empty() {
            return Self::open(name, bytes);
        }
        let mut session = match crate::open_session(name, bytes) {
            Ok(session) => session,
            Err(error) if file_unchanged == Some(false) || error.newer => return Err(error.why),
            // The damaged file gives way to the KDM state stored of it.
            Err(error) => {
                let mut session = Session::empty();
                return match blobs.and_then(|blobs| session.open_snapshot(snapshot, blobs).map_err(engine_error)) {
                    Ok(_) => Self::from_session(session),
                    Err(_) => Err(error.why),
                };
            }
        };
        if session.ds().is_ok_and(kition_design_engine::DocState::has_file_kdm_state) {
            let doc = Self::from_session(session)?;
            if doc.session.ds().is_ok_and(kition_design_engine::DocState::on_file_kdm_state) {
                let stored = kition_design_kdm::schema().ok().and_then(|schema| {
                    kition_design_kdm::kition_kit::kdm::KdmState::load(schema, snapshot, kition_design_kdm::kition_kit::kdm::ActorId::random()).ok()
                });
                let file = doc.session.kdm().map(kition_design_kdm::DesignSession::kdm_state);
                let (Some(mut stored), Some(file)) = (stored, file) else { return Ok(doc) };
                if stored.doc_id() != file.doc_id() {
                    // Another document's file: its own content.
                    return Ok(doc);
                }
                if keeps_comments {
                    kition_design_kdm::kition_kit::session::take_file_keeping_comments(&mut stored, file)
                } else {
                    kition_design_kdm::kition_kit::session::take_file(&mut stored, file)
                }
                .map_err(|error| format!("damaged: {error}"))?;
                let merged = stored.snapshot().map_err(engine_error)?;
                let mut session = crate::open_session(name, bytes)?;
                if keeps_comments {
                    // The KDM state holds the file's content and the comments the file lacks.
                    session.adopt_kdm_state(&merged, blobs?).map_err(engine_error)?;
                } else {
                    session.attach_kdm_state(&merged, blobs?).map_err(engine_error)?;
                }
                return Self::from_session(session);
            }
            // The file's KDM state entries do not open: the stored KDM state is the design's.
            session = crate::open_session(name, bytes)?;
        }
        let attached = (|| -> Result<Self, String> {
            session.attach_kdm_state(snapshot, blobs?).map_err(engine_error)?;
            Self::from_session(session)
        })();
        attached.or_else(|_| Self::open(name, bytes))
    }

    /// Whether the design has its KDM state (it always does once open, unless the KDM state refused
    /// it: [`DesignDocument::kdm_resets`]).
    pub fn has_kdm_state(&self) -> bool {
        self.session.kdm().is_some()
    }

    /// The KDM state's own document id (stable across saves, the same on every KDM state of the
    /// design), for the Kit UI protocol's `kdm_state/info`.
    pub fn doc_id(&self) -> Option<String> {
        self.session.doc_id()
    }

    pub fn version(&mut self) -> Result<Vec<u8>, String> {
        Ok(self.session.version().map_err(engine_error)?.encode())
    }

    /// The changes since `since` (empty bytes: every change).
    pub fn export_changes(&mut self, since: &[u8]) -> Result<Vec<u8>, String> {
        let since = decode_version(since)?;
        self.session.export_changes(&since).map_err(engine_error)
    }

    /// Imports a peer's (or stored) changes; add their blobs first with
    /// [`DesignDocument::add_blobs`]. Only the KDM state's repair follows: no auto layout, text fit or
    /// instance propagation runs because of someone else's edit (`docs/features/kdm.md` section 4.1).
    /// An interaction the editor holds open stays open across it, one step of the person's
    /// ([`DesignDocument::aside`]).
    pub fn import_changes(&mut self, bytes: &[u8]) -> Result<Damage, String> {
        use kition_kit::kdm::live_port::LiveRequest;
        if let Some(request) = LiveRequest::from_import(bytes) {
            if matches!(request, LiveRequest::Receive(..)) {
                let before = self.session.editor_state();
                let changed = self.aside(|doc| doc.session.import_live(request).map_err(engine_error))?;
                if let (Some(before), Some(after)) = (before, self.session.editor_state()) {
                    let target = before.text_edit.as_ref().map(|e| e.id).or_else(|| before.vector_edit.as_ref().map(|e| e.id));
                    if target.is_some_and(|id| self.ds().is_ok_and(|ds| !ds.doc.contains(id))) {
                        self.removed_edits += 1;
                    }
                    self.kept.after_receive(&before, after);
                }
                self.fonts_looked.set(false);
                return Ok(if changed { Damage::Full } else { Damage::None });
            }
            self.session.import_live(request).map_err(engine_error)?;
            self.fonts_looked.set(false);
            return Ok(Damage::None);
        }
        self.aside(|doc| doc.session.import_changes(bytes).map_err(engine_error))?;
        self.fonts_looked.set(false);
        Ok(Damage::Full)
    }

    pub fn snapshot(&mut self) -> Result<Vec<u8>, String> {
        self.session.snapshot().map_err(engine_error)
    }

    /// Undoes the person's last step. `done` is `false`, not an error, when there is nothing to
    /// undo, or nothing left of what it would take back (someone else deleted it since).
    pub fn undo(&mut self) -> Result<(bool, Damage), String> {
        self.step(true)
    }

    pub fn redo(&mut self) -> Result<(bool, Damage), String> {
        self.step(false)
    }

    fn step(&mut self, undo: bool) -> Result<(bool, Damage), String> {
        if !(if undo { self.can_undo() } else { self.can_redo() }) {
            return Ok((false, Damage::None));
        }
        let answer = self.execute(if undo { "edit.undo" } else { "edit.redo" }, json!({ "scope": "person" }))?;
        Ok((answer["done"] == true, Damage::Full))
    }

    /// Whether the person has a step to undo (the agent's steps are not theirs to undo here), or an
    /// anchor of the pen's open path.
    pub fn can_undo(&self) -> bool {
        self.session.undo_depth_in(UndoScope::Person).0 > 0 || self.session.pen_history().0
    }

    pub fn can_redo(&self) -> bool {
        self.session.undo_depth_in(UndoScope::Person).1 > 0 || self.session.pen_history().1
    }

    /// Runs a command as `origin` (a person, an agent): the KDM state records it as theirs, and it
    /// undoes in their scope (an agent's `edit.undo` takes back only the agent's steps). Contract
    /// 1's [`KitDocument::execute`] is this with the local person.
    ///
    /// Someone else's command (any origin but the local person) while the editor holds an
    /// interaction open, or the person types in a text, runs beside it as its own step
    /// ([`DesignDocument::aside`], [`DesignDocument::apart`]): it never ends what the person does nor
    /// joins it.
    pub fn execute_as(&mut self, command: &str, params: Value, origin: &Origin) -> Result<Value, String> {
        let run = |doc: &mut Self| {
            let previous = doc.session.set_origin(Some(origin.clone()));
            let result = KitDocument::execute(doc, command, params);
            doc.session.set_origin(previous);
            result
        };
        if *origin == kition_design_engine::kdm::local_person() {
            run(self)
        } else if self.writes(command) {
            self.apart(run)
        } else {
            self.aside(run)
        }
    }

    /// Whether running `command` changes the design. What only moves the editor does not, nor do the
    /// commands of the text and vector edit modes, which are part of the edit that is open.
    fn writes(&self, command: &str) -> bool {
        if crate::context::moves_the_editor(command) || crate::agent::owns(command) {
            return false;
        }
        crate::face::kept::kept(command).map_or_else(
            || kition_design_engine::find_command(command).is_some_and(|spec| crate::commands::mutates(&self.session, spec)),
            |kept| kept.mutates,
        )
    }

    /// Restores a saved version (`snapshot`: a KDM snapshot or this document's content, as a
    /// host's checkpoint keeps it; the Kit UI protocol's `kdm_state/restore`, as `kition-sdk`'s
    /// `export_kit_session!` answers `restoreState`) through the kit's own `version.restore`, so a
    /// restore behaves one way however it is started: the design takes the content the version
    /// holds, and the file name, what the file published and the comments stay. One undo step of
    /// `origin`'s scope; nothing changes when the design already holds that. Add the snapshot's
    /// blobs first. Another document's snapshot is refused.
    pub fn restore_state(&mut self, snapshot: &[u8], origin: &Origin) -> Result<Damage, String> {
        let params = json!({ "snapshot": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, snapshot) });
        let changed = self.apart(|doc| {
            let before = doc.session.version().map_err(engine_error)?;
            let previous = doc.session.set_origin(Some(origin.clone()));
            let result = doc.run("version.restore", &params);
            doc.session.set_origin(previous);
            result?;
            Ok(doc.session.version().map_err(engine_error)? != before)
        })?;
        Ok(if changed { Damage::Full } else { Damage::None })
    }

    /// Takes a draft's changes (from a KDM state forked from this one) in as one undo step of the
    /// person (`mergeChanges`, as `export_kit_session!` answers it; M12a: the person accepts the
    /// draft, also one an agent made, `origin`): the engine's design follows, and the person's one
    /// Undo takes the whole draft back. Add the draft's blobs first. Answers `{"damage",
    /// "summary", "scope"}`, `scope` the undo scope the merge's step went to (`"person"`, `null`
    /// for no step), `summary` what the merge and the repair after it changed (`StateDiff`, read
    /// only at the objects they wrote, `KdmState::diff_since`). A refused merge changes nothing and
    /// fails with the KDM's message.
    pub fn merge_changes(&mut self, bytes: &[u8], origin: &Origin) -> Result<Value, String> {
        let (wrote, since, scope) = self.aside(|doc| doc.session.merge_draft(bytes, origin).map_err(engine_error))?;
        self.fonts_looked.set(false);
        let kdm = self.session.kdm().ok_or("the design left its KDM state")?;
        let summary = kdm.kdm_state().diff_since(&since).map_err(engine_error)?;
        let damage = if wrote { Damage::Full } else { Damage::None };
        Ok(json!({ "damage": damage, "summary": summary.to_json(), "scope": scope.map(UndoScope::as_str) }))
    }

    /// What merging a draft's changes would change in the design now, as `StateDiff` JSON, read
    /// only at the objects the merge and its repair would write (`DesignSession::compare_changes`,
    /// `KdmState::compare_changes_repaired`), so the preview is what accepting the draft gives;
    /// nothing changes. Refuses what [`DesignDocument::merge_changes`] refuses.
    pub fn compare_changes(&self, bytes: &[u8]) -> Result<Value, String> {
        let kdm = self.session.kdm().ok_or("the design has no KDM state, so no draft of it")?;
        Ok(kdm.compare_changes(bytes).map_err(engine_error)?.to_json())
    }

    /// What changed since the version `since` (empty bytes: since the KDM state began), a receipt as
    /// `export_kit_session!`'s `changesSince` answers it: `{"changes": StateDiff}`, or
    /// `{"changes": null, "unavailable": "<why>"}` when the KDM state's log does not hold `since`
    /// (or there is no KDM state), never an empty change set in its place.
    pub fn changes_since(&self, since: &[u8]) -> Value {
        let Some(kdm) = self.session.kdm() else { return json!({ "changes": null, "unavailable": "the design has no KDM state" }) };
        let kdm_state = kdm.kdm_state();
        let since = if since.is_empty() { Ok(Version::empty()) } else { Version::decode(since) };
        match since.and_then(|since| kdm_state.changes_since(&since)) {
            Ok(changes) => json!({ "changes": changes.to_recorded_json(kdm_state.schema()) }),
            Err(error) => json!({ "changes": null, "unavailable": error.to_string() }),
        }
    }

    /// An agent's reply (JSON text) with every object id it holds as a value or a key named as
    /// the tool interface names it (its tool id, KitObjectModel OM9); unchanged without a KDM state,
    /// when the schema declares no tool ids or when it names no object. Only the objects the
    /// reply names are read (`ToolIds::show_reply`), never the whole document's tool ids: the
    /// editor sends every `ai/inspect`, `document/check` and `ai/run` reply through it.
    pub fn model_reply(&self, value: &str) -> Result<String, String> {
        let value: Value = serde_json::from_str(value).map_err(|error| format!("the reply is not JSON: {error}"))?;
        let Some(kdm) = self.session.kdm() else { return Ok(value.to_string()) };
        Ok(kition_kit::kdm::tool_ids::ToolIds::show_reply(kdm.kdm_state(), &value).to_string())
    }

    /// `model/describe` (`KitObjectModel 1.0`) as JSON, through the change exchange `kition-design`
    /// serves it with headless. A failure's message is the error's JSON (`{"code", "index",
    /// "message"}`).
    pub fn model_describe(&mut self) -> Result<Value, String> {
        kition_kit::session::model::Exchange::new().describe(self).map_err(|failure| failure.to_json().to_string())
    }

    /// `model/batch`: the request and the answer as JSON, one undo step; a failure's message is
    /// the error's JSON (`{"code", "index", "message"}`).
    pub fn model_batch(&mut self, request: &str) -> Result<Value, String> {
        let request: Value = serde_json::from_str(request)
            .map_err(|failure| json!({ "code": "invalid-op", "index": null, "message": format!("the batch is not JSON: {failure}") }).to_string())?;
        kition_kit::session::model::Exchange::new().batch(self, &request, false).map_err(|failure| failure.to_json().to_string())
    }

    /// The blobs another KDM state of this design needs: the images the design names in the
    /// headless kit; an empty bundle where a host keeps them, and every KDM state reads the bytes
    /// by hash from it ([`DesignDocument::add_asset`]).
    pub fn blobs(&mut self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        if kition_design_format::packages_every_file() {
            for asset in self.session.assets().map_err(engine_error)? {
                let Some(hash) = asset.hash() else { continue };
                let Some(bytes) = self.session.asset_bytes(hash).map_err(engine_error)? else { continue };
                out.extend_from_slice(hash.as_bytes());
                out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
                out.extend_from_slice(&bytes);
            }
        }
        Ok(out)
    }

    /// Takes the blobs that came with a headless KDM state's changes. Bytes that do not hash to
    /// their name are refused.
    pub fn add_blobs(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.session.add_blobs(&blobs_from(bytes)?).map(|_| ()).map_err(engine_error)
    }

    /// The blobs for the changes since `since`: [`DesignDocument::blobs`], whatever `since` holds
    /// of them.
    pub fn blobs_since(&mut self, since: &[u8]) -> Result<Vec<u8>, String> {
        decode_version(since)?;
        self.blobs()
    }

    /// Every image the design names as its asset reference, `[{"asset", "mime"}]` (M30), sorted by reference
    /// (`kition-asset:<sha256>`). The editor keeps each in the host's asset store (`asset.put`, with
    /// [`DesignDocument::asset_bytes`]), so other KDM states and later sessions read it from there.
    pub fn assets(&mut self) -> Result<Value, String> {
        let assets = self.session.assets().map_err(engine_error)?;
        Ok(Value::Array(assets.into_iter().map(|asset| json!(asset)).collect()))
    }

    /// The bytes of the image `reference` names, when the engine holds them (empty otherwise).
    pub fn asset_bytes(&mut self, reference: &str) -> Vec<u8> {
        let Some(hash) = kition_design_kdm::asset::asset_hash_of(reference) else { return Vec::new() };
        self.session.asset_bytes(hash).ok().flatten().map(|bytes| bytes.to_vec()).unwrap_or_default()
    }

    /// The references of the images the design names whose bytes the engine was not given (a
    /// collaborator's image, a design opened from its file): the editor reads them from the host's
    /// asset store and hands them over ([`DesignDocument::add_asset`]).
    pub fn wanted_assets(&mut self) -> Vec<String> {
        self.session.missing_assets().unwrap_or_default().iter().map(|hash| kition_design_kdm::asset::asset_ref(hash)).collect()
    }

    /// Gives the engine the bytes of the image `reference` names, read from the host's asset
    /// store; not an edit. Answers whether the design now shows them. Bytes that do not hash to
    /// the reference are refused.
    pub fn add_asset(&mut self, reference: &str, bytes: &[u8]) -> Result<bool, String> {
        let hash = kition_design_kdm::asset::asset_hash_of(reference)
            .ok_or_else(|| format!("invalid-params: {reference:?} is not a kition-asset:<sha256> reference"))?
            .to_owned();
        if kition_design_format::image_hash(bytes) != hash {
            return Err(format!("invalid-params: the bytes do not hash to {hash}"));
        }
        let mut blobs = MemoryBlobs::default();
        blobs.0.insert(hash, Arc::from(bytes));
        self.session.add_blobs(&blobs).map_err(engine_error)
    }

    /// How many times the design left its KDM state because it refused a write or an undo; the
    /// next edit makes a fresh KDM state, which collaborators must resync. Hosts watch this.
    pub fn kdm_resets(&self) -> u32 {
        u32::try_from(self.session.kdm_resets()).unwrap_or(u32::MAX)
    }

    /// The schema version the KDM state reads (`kit.json` `model.schemaVersion`).
    pub fn schema_version(&self) -> u32 {
        self.schema.schema_version
    }

    /// The newest schema version any of the KDM state's changes was written under (rule M5a).
    pub fn author_schema_version(&self) -> Option<u32> {
        self.session.kdm().and_then(|kdm| kdm.kdm_state().author_schema_version())
    }

    /// The canonical state (`KdmState::state_json`), for tests and the convergence suite.
    pub fn state_json(&mut self) -> Result<Value, String> {
        self.session.state_json().map_err(engine_error)
    }
}

/// The images of a blob bundle ([`DesignDocument::blobs`]); a truncated or malformed one, or one
/// whose bytes do not hash to their name, is refused.
fn blobs_from(bundle: &[u8]) -> Result<MemoryBlobs, String> {
    let truncated = || "invalid-params: a truncated blob bundle".to_owned();
    let mut blobs = MemoryBlobs::default();
    let mut rest = bundle;
    while !rest.is_empty() {
        let (hash, after) = rest.split_at_checked(64).ok_or_else(truncated)?;
        let (length, after) = after.split_first_chunk::<8>().ok_or_else(truncated)?;
        let length = usize::try_from(u64::from_le_bytes(*length)).map_err(|_| truncated())?;
        let (bytes, after) = after.split_at_checked(length).ok_or_else(truncated)?;
        let named = kition_design_format::image_hash(bytes);
        if named.as_bytes() != hash {
            return Err("invalid-params: a blob bundle whose bytes do not hash to their name".into());
        }
        blobs.0.insert(named, Arc::from(bytes));
        rest = after;
    }
    Ok(blobs)
}

/// The object model (`KitObjectModel 1.0`, namespace `Design`) over the document's change exchange:
/// `kition-design` serves `model.describe` and `model.batch` headless through
/// `kition_kit::session::model::Exchange`.
impl kition_kit::session::model::KdmStatePort for DesignDocument {
    fn model_schema(&self) -> Arc<kition_kit::kdm::Schema> {
        self.schema.clone()
    }

    fn model_export(&mut self, since: &[u8]) -> Result<Vec<u8>, String> {
        self.export_changes(since)
    }

    fn model_import(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.import_changes(bytes).map(|_| ())
    }

    fn model_add_blobs(&mut self, blobs: &[u8]) -> Result<(), String> {
        self.add_blobs(blobs)
    }

    fn model_blobs_since(&mut self, since: &[u8]) -> Result<Vec<u8>, String> {
        self.blobs_since(since)
    }

    fn model_command(&mut self, command: &str, params: Value, origin: &Origin) -> Result<Value, String> {
        self.execute_as(command, params, origin)
    }

    fn model_commands(&self) -> Vec<kition_kit::KitCommand> {
        self.agent_commands()
    }

    /// A shared design with no file yet (a server's headless kit opening a sync room): the
    /// KDM state alone, failing rather than falling back to an empty design.
    fn model_open_kdm_state(name: &str, snapshot: &[u8], blobs: &[u8]) -> Result<Self, String> {
        Self::open_with_kdm_state(name, &[], snapshot, blobs)
    }
}

/// The wasm-bindgen members of the JavaScript class (`DesignDocument`).
/// The comments with ids of their own, as `comment.list {}` gives them, and what a `mirror`
/// comments part gives back to them (`kition_kit::comments::reconcile_own`): a Design message's id
/// is its own number, a token the part keeps as it is.
impl kition_kit::comments::OwnComments for DesignDocument {
    fn comment_list(&self) -> kition_kit::session::Result<Value> {
        self.session
            .doc()
            .map(kition_design_engine::cmd::comment::own_comments)
            .map_err(|error| kition_kit::session::KitError::new(error.to_string()))
    }

    fn restore_comments(&mut self, restorations: &[kition_kit::comments::Restoration]) -> kition_kit::session::Result<()> {
        self.session.restore_comments(restorations).map_err(|error| kition_kit::session::KitError::new(error.to_string()))
    }
}

/// The comment members (`reconcileComments`, `setCommentRole`, `setCommentName`), exported by
/// `kition_kit::export_comment_members!` beside `export_kit_document!`.
impl kition_kit::comments::CommentMembers for DesignDocument {
    /// Gives the comments the user ids the comments part the host stored holds (Kit UI protocol
    /// UI-R8): a design file holds its comments, so its part is a mirror. Answers the damage.
    fn reconcile_comments(&mut self, part: &kition_kit::kdm::comments_part::KitionComments) -> Result<Value, String> {
        let changed = kition_kit::comments::reconcile_own(self, part)?;
        Ok(serde_json::to_value(if changed { Damage::Full } else { Damage::None }).unwrap_or(Value::Null))
    }

    /// What the person the editor serves may do with comments (KitCommon CM-C12).
    fn set_comment_role(&mut self, role: kition_kit::comments::Role) {
        self.session.comment_role = role;
    }

    /// The display name of the person the editor serves: a message whose author is only that name
    /// is theirs (KitCommon CM-C12, `kition_kit::comments::is_own`).
    fn set_comment_name(&mut self, name: &str) {
        self.session.comment_name = (!name.trim().is_empty()).then(|| name.to_owned());
    }
}

#[cfg(target_arch = "wasm32")]
pub mod web {
    use kition_kit::wasm_bindgen::prelude::*;
    use serde_json::json;

    use crate::__kition_kit_export::WebDocument;

    fn error(message: String) -> JsError {
        JsError::new(&message)
    }

    /// An origin in the KDM's commit form, the JSON array `[kind, principal, label]`.
    fn origin_of(origin: &str) -> Result<kition_kit::kdm::Origin, JsError> {
        kition_kit::kdm::Origin::decode(origin).ok_or_else(|| error(format!("origin is not [kind, principal, label]: {origin}")))
    }

    #[wasm_bindgen(js_class = "DesignDocument", wasm_bindgen = kition_kit::wasm_bindgen)]
    impl WebDocument {
        #[wasm_bindgen(js_name = collaborationScopes)]
        pub fn collaboration_scopes(&self, request: &str) -> Result<String, JsError> {
            let target = kition_kit::parse_params(request).map_err(error)?;
            self.0.collaboration_scopes(&target).map(|v| json!(v).to_string()).map_err(error)
        }

        #[wasm_bindgen(js_name = collaborationPresence)]
        pub fn collaboration_presence(&self) -> String {
            self.0.collaboration_presence().to_string()
        }

        #[wasm_bindgen(js_name = collaborationPlaces)]
        pub fn collaboration_places(&self, request: &str) -> Result<String, JsError> {
            let targets: Vec<serde_json::Value> = serde_json::from_str(request).map_err(|e| error(e.to_string()))?;
            let places: Vec<_> = targets.iter().map(|target| self.0.collaboration_places(target)).collect();
            Ok(json!(places).to_string())
        }

        pub fn version(&mut self) -> Result<Vec<u8>, JsError> {
            self.0.version().map_err(error)
        }

        #[wasm_bindgen(js_name = exportChanges)]
        pub fn export_changes(&mut self, since: &[u8]) -> Result<Vec<u8>, JsError> {
            self.0.export_changes(since).map_err(error)
        }

        #[wasm_bindgen(js_name = importChanges)]
        pub fn import_changes(&mut self, bytes: &[u8]) -> Result<String, JsError> {
            self.0.import_changes(bytes).map(|damage| serde_json::to_string(&damage).unwrap_or_else(|_| "null".to_owned())).map_err(error)
        }

        pub fn snapshot(&mut self) -> Result<Vec<u8>, JsError> {
            self.0.snapshot().map_err(error)
        }

        pub fn undo(&mut self) -> Result<String, JsError> {
            self.0.undo().map(|(done, damage)| json!({ "done": done, "damage": damage }).to_string()).map_err(error)
        }

        pub fn redo(&mut self) -> Result<String, JsError> {
            self.0.redo().map(|(done, damage)| json!({ "done": done, "damage": damage }).to_string()).map_err(error)
        }

        #[wasm_bindgen(js_name = canUndo)]
        pub fn can_undo(&self) -> bool {
            self.0.can_undo()
        }

        #[wasm_bindgen(js_name = canRedo)]
        pub fn can_redo(&self) -> bool {
            self.0.can_redo()
        }

        /// `origin` is the KDM's commit form, the JSON array `[kind, principal, label]`; `published`
        /// says the parameters are in the form the kit's tools list (a host's step from the tools).
        #[wasm_bindgen(js_name = executeAs)]
        pub fn execute_as(&mut self, command: &str, params: &str, origin: &str, published: Option<bool>) -> Result<String, JsError> {
            let params = kition_kit::parse_params(params).map_err(error)?;
            let origin = kition_kit::kdm::Origin::decode(origin).ok_or_else(|| error(format!("origin is not [kind, principal, label]: {origin}")))?;
            kition_kit::dispatch::in_page(origin.kind, published.unwrap_or(false), || self.0.execute_as(command, params, &origin))
                .map(|value| value.to_string())
                .map_err(error)
        }

        /// `origin` is the KDM's commit form, the JSON array `[kind, principal, label]`; answers the
        /// damage JSON (Kit UI protocol `kdm_state/restore`).
        #[wasm_bindgen(js_name = restoreState)]
        pub fn restore_state(&mut self, snapshot: &[u8], origin: &str) -> Result<String, JsError> {
            let origin = origin_of(origin)?;
            self.0.restore_state(snapshot, &origin).map(|damage| serde_json::to_string(&damage).unwrap_or_else(|_| "null".to_owned())).map_err(error)
        }

        /// A draft's changes taken in as one undo step, recorded with `origin` (`[kind, principal,
        /// label]`): `{"damage", "summary"}`. A refusal fails with the KDM's message.
        #[wasm_bindgen(js_name = mergeChanges)]
        pub fn merge_changes(&mut self, changes: &[u8], origin: &str) -> Result<String, JsError> {
            let origin = origin_of(origin)?;
            self.0.merge_changes(changes, &origin).map(|answer| answer.to_string()).map_err(error)
        }

        /// What merging a draft's changes would change now, as `StateDiff` JSON; changes nothing.
        #[wasm_bindgen(js_name = compareChanges)]
        pub fn compare_changes(&self, changes: &[u8]) -> Result<String, JsError> {
            self.0.compare_changes(changes).map(|answer| answer.to_string()).map_err(error)
        }

        /// What changed since the version `since` (a receipt): `{"changes": StateDiff}`, or
        /// `{"changes": null, "unavailable"}` when the KDM state's log does not hold it.
        #[wasm_bindgen(js_name = changesSince)]
        pub fn changes_since(&self, since: &[u8]) -> String {
            self.0.changes_since(since).to_string()
        }

        /// An agent's reply (JSON text) with its object ids named as the tool interface names them.
        #[wasm_bindgen(js_name = modelReply)]
        pub fn model_reply(&self, value: &str) -> Result<String, JsError> {
            self.0.model_reply(value).map_err(error)
        }

        /// `model/describe` (the object model) as JSON text.
        #[wasm_bindgen(js_name = modelDescribe)]
        pub fn model_describe(&mut self) -> Result<String, JsError> {
            self.0.model_describe().map(|answer| answer.to_string()).map_err(error)
        }

        /// `model/batch`: the request and the answer as JSON text, one undo step.
        #[wasm_bindgen(js_name = modelBatch)]
        pub fn model_batch(&mut self, request: &str) -> Result<String, JsError> {
            self.0.model_batch(request).map(|answer| answer.to_string()).map_err(error)
        }

        pub fn blobs(&mut self) -> Result<Vec<u8>, JsError> {
            self.0.blobs().map_err(error)
        }

        #[wasm_bindgen(js_name = addBlobs)]
        pub fn add_blobs(&mut self, bytes: &[u8]) -> Result<(), JsError> {
            self.0.add_blobs(bytes).map_err(error)
        }

        #[wasm_bindgen(js_name = blobsSince)]
        pub fn blobs_since(&mut self, since: &[u8]) -> Result<Vec<u8>, JsError> {
            self.0.blobs_since(since).map_err(error)
        }

        /// Every image the design names, as JSON asset references `[{"asset", "mime", "size"?}]`: the editor keeps each in the
        /// host's asset store.
        pub fn assets(&mut self) -> Result<String, JsError> {
            self.0.assets().map(|v| v.to_string()).map_err(error)
        }

        /// The bytes of the image `reference` names, when the engine holds them (else empty).
        #[wasm_bindgen(js_name = assetBytes)]
        pub fn asset_bytes(&mut self, reference: &str) -> Vec<u8> {
            self.0.asset_bytes(reference)
        }

        /// The references of the images the design names whose bytes the engine was not given, as
        /// JSON: the editor reads them from the host's asset store.
        #[wasm_bindgen(js_name = wantedAssets)]
        pub fn wanted_assets(&mut self) -> String {
            json!(self.0.wanted_assets()).to_string()
        }

        /// Gives the engine an image's bytes read from the host's asset store; not an edit. Answers
        /// whether what the design shows changed.
        #[wasm_bindgen(js_name = addAsset)]
        pub fn add_asset(&mut self, reference: &str, bytes: &[u8]) -> Result<bool, JsError> {
            self.0.add_asset(reference, bytes).map_err(error)
        }

        #[wasm_bindgen(js_name = kdmResets)]
        pub fn kdm_resets(&self) -> u32 {
            self.0.kdm_resets()
        }

        #[wasm_bindgen(js_name = schemaVersion)]
        pub fn schema_version(&self) -> u32 {
            self.0.schema_version()
        }

        #[wasm_bindgen(js_name = authorSchemaVersion)]
        pub fn author_schema_version(&self) -> Option<u32> {
            self.0.author_schema_version()
        }

        /// The canonical state as JSON text (the convergence suite's WebAssembly parity check).
        #[wasm_bindgen(js_name = stateJson)]
        pub fn state_json(&mut self) -> Result<String, JsError> {
            self.0.state_json().map(|state| state.to_string()).map_err(error)
        }

        /// `fileUnchanged`: the file is as it was when the KDM state was stored, so the KDM state's
        /// comments (a commenter's among them) stay.
        #[wasm_bindgen(js_name = openWithKdmState)]
        pub fn open_with_kdm_state(
            name: &str,
            bytes: &[u8],
            snapshot: &[u8],
            blobs: &[u8],
            file_unchanged: Option<bool>,
        ) -> Result<WebDocument, JsError> {
            crate::DesignDocument::open_stored(name, bytes, snapshot, blobs, file_unchanged).map(Self).map_err(error)
        }

        #[wasm_bindgen(getter, js_name = hasKdmState)]
        pub fn has_kdm_state(&self) -> bool {
            self.0.has_kdm_state()
        }

        #[wasm_bindgen(getter, js_name = docId)]
        pub fn doc_id(&self) -> Option<String> {
            self.0.doc_id()
        }
    }
}
