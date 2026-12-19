//! The KDM state inside a `.kdesign` file (`docs/features/kdm.md` section 3): the document's
//! **content**, not its history (kition-sdk data model 7.3, rule M16b).
//!
//! | Entry | Content |
//! | --- | --- |
//! | `meta.json` | [`Meta`]: what identifies the content |
//! | `content.json` | the KDM state's content (`KdmState::content_snapshot`, kition-sdk data model 7.4): its state, no version, no history |
//!
//! No image bytes: an image is a reference to the host's asset (`Image.asset`,
//! [`crate::asset`]), whose bytes the editor reads from the host. A file opens as the same document (same docId, same object ids) and is repaired once; a save writes
//! the content again, the same bytes while the state is unchanged. The history lives in the
//! host's history store (the live KDM state's `snapshot()`), never in the file.

use std::sync::Arc;

use kition_design_doc::Document;
use kition_kit::kdm::{ActorId, KDM_VERSION, KdmError, KdmState, Origin, OriginKind, Version, comment};
use kition_kit::session::{KitError, MemoryBlobs};

use crate::{DesignSession, KIT, Result, kit_err};

/// `meta.json`: what identifies the content, nothing else (no title, writer, time or counter);
/// kition-sdk's `kition-container` (`KitModel` M26).
pub use kition_container::{CONTENT, FORMAT_VERSION, META, Meta};

/// `meta.json`'s `format`.
pub const FORMAT: &str = "kition.design";

/// What a document's file holds of its KDM state: a save of this version writes the same bytes.
#[derive(Clone, Debug)]
pub struct FileBase {
    /// The KDM state version the file's content was read or written at.
    version: Version,
    doc_id: String,
}

impl FileBase {
    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn doc_id(&self) -> &str {
        &self.doc_id
    }
}

/// The KDM state entries of a file, as `(name, bytes)` pairs.
pub type Entries = Vec<(String, Vec<u8>)>;

/// A save: the entries and what the file then holds.
#[derive(Clone, Debug)]
pub struct Saved {
    pub entries: Entries,
    pub base: FileBase,
}

fn damaged(why: impl std::fmt::Display) -> KitError {
    KitError::new(format!("damaged: {why}"))
}

fn meta_of(kdm_state: &KdmState) -> Meta {
    Meta {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        kit: KIT.into(),
        kdm: KDM_VERSION,
        schema_version: kdm_state.schema().schema_version,
        doc_id: kdm_state.doc_id().to_string(),
    }
}

fn entries_of(meta: &Meta, content: Vec<u8>) -> Result<Entries> {
    Ok(vec![(META.into(), serde_json::to_vec_pretty(meta).map_err(kit_err)?), (CONTENT.into(), content)])
}

/// A file's KDM state entries read: `meta.json` and the content. Errs when either is missing or
/// `meta.json` is not a content file this build reads.
fn read_entries(entries: &[(String, Vec<u8>)]) -> Result<(Meta, Vec<u8>)> {
    let entry = |name: &str| entries.iter().find(|(n, _)| n == name).map(|(_, b)| b);
    let meta: Meta = serde_json::from_slice(entry(META).ok_or_else(|| damaged("no meta.json"))?).map_err(damaged)?;
    if meta.format != FORMAT {
        return Err(damaged(format!("meta.json is a {:?}, not a {FORMAT}", meta.format)));
    }
    if meta.format_version > FORMAT_VERSION {
        return Err(KitError::new(format!("the file's content is from a newer Kition Design (format {}); please update", meta.format_version)));
    }
    let content = entry(CONTENT).ok_or_else(|| damaged("no content.json"))?.clone();
    Ok((meta, content))
}

/// Loads `content` as a KDM state of `actor`, checked against the docId `meta` names.
fn load(meta: &Meta, content: &[u8], actor: ActorId) -> Result<KdmState> {
    let kdm_state = KdmState::load(crate::schema()?, content, actor).map_err(|error| match error {
        KdmError::NewerSchema { .. } => KitError::new(format!("newer-version: {error}")),
        other => damaged(other),
    })?;
    let doc_id = kdm_state.doc_id().to_string();
    if meta.doc_id != doc_id {
        return Err(damaged(format!("meta.json names document {}, the content {doc_id}", meta.doc_id)));
    }
    Ok(kdm_state)
}

/// Opens a file's KDM state entries as a KDM state of a fresh actor, with `blobs` (the file's
/// images): the document the file holds, with its docId and object ids, on a new line of changes.
/// Repaired once. Errs, opening nothing, when an entry is missing or the content does
/// not load.
pub fn open(entries: &[(String, Vec<u8>)], blobs: MemoryBlobs) -> Result<(DesignSession, FileBase)> {
    let (meta, content) = read_entries(entries)?;
    // Checks the docId before the session is made.
    load(&meta, &content, ActorId::random())?;
    let session = DesignSession::open(&content, &[], blobs)?;
    let base = FileBase { version: session.version(), doc_id: session.doc_id().to_string() };
    Ok((session, base))
}

/// The document a file's KDM state entries hold, as the engine reads it (`.kdesign` opening).
pub fn read_content(entries: &[(String, Vec<u8>)], blobs: MemoryBlobs) -> Result<Document> {
    let (session, _) = open(entries, blobs)?;
    Ok((**session.document()).clone())
}

/// The KDM state entries `session` saves: its content (the same bytes for the same state), and what
/// the file then holds.
pub fn save(session: &DesignSession) -> Result<Saved> {
    let kdm_state = session.kdm_state();
    let meta = meta_of(kdm_state);
    let doc_id = meta.doc_id.clone();
    let entries = entries_of(&meta, kdm_state.content_snapshot().map_err(kit_err)?)?;
    Ok(Saved { entries, base: FileBase { version: kdm_state.version(), doc_id } })
}

/// `doc` as KDM content of a KDM state of its own (a published library's snapshot,
/// `library/content.json`): its state, no history; its images are asset references.
pub fn snapshot_content(doc: &Arc<Document>) -> Result<Vec<u8>> {
    let session = DesignSession::create(doc, &Origin::system("create"))?;
    session.kdm_state().content_snapshot().map_err(kit_err)
}

/// The document KDM content holds ([`snapshot_content`]), read and repaired once. Image bytes are
/// the host's: the images read with their size and no bytes.
pub fn read_snapshot_content(content: &[u8]) -> Result<Document> {
    let session = DesignSession::open(content, &[], MemoryBlobs::default()).map_err(damaged)?;
    Ok((**session.document()).clone())
}

/// The KDM state entries of a document no session holds (a file written without the bridge): a new
/// KDM state of `doc`, under a new docId.
pub fn content_entries(doc: &Arc<Document>) -> Result<Entries> {
    let session = DesignSession::create(doc, &Origin::system("create"))?;
    Ok(save(&session)?.entries)
}

/// The KDM state entries of the same document as `entries` (a file's) whose content is now `doc`:
/// another program's edit of the design, written as one `import` transaction of the file's
/// KDM state, so the file keeps its document id and object ids.
pub fn rewrite(entries: &[(String, Vec<u8>)], doc: &Arc<Document>) -> Result<Entries> {
    let (mut session, _) = open(entries, crate::blobs_of(doc))?;
    session.record(&Origin::new(OriginKind::Import, "file").with_label("file"), doc)?;
    Ok(save(&session)?.entries)
}

/// The KDM state a file's `meta.json` and `content.json` hold, as one KDM snapshot (`file.identity`, KitModel
/// M7a): its content, checked against `meta.json`'s docId, or `None` when the file has no KDM state
/// entries (an import). Errs, as [`open`] does, when the entries are damaged or of a newer format;
/// never repairs, never writes.
pub fn embedded_kdm_state(entries: &[(String, Vec<u8>)]) -> Result<Option<Vec<u8>>> {
    if entries.is_empty() {
        return Ok(None);
    }
    let (meta, content) = read_entries(entries)?;
    load(&meta, &content, ActorId::random())?;
    Ok(Some(content))
}

/// The KDM state entries of a file that holds the document `snapshot` (`file.fork`, KitModel
/// M7a): `meta.json` with the snapshot's docId and its content, so no earlier identity or history
/// is left.
pub fn fork_entries(snapshot: &[u8]) -> Result<Entries> {
    let kdm_state = KdmState::load(crate::schema()?, snapshot, ActorId::random()).map_err(damaged)?;
    let meta = meta_of(&kdm_state);
    let content = kdm_state.content_snapshot().map_err(kit_err)?;
    entries_of(&meta, content)
}

/// A file's KDM state entries without its comment threads (`KitTemplates 1.0` TI5: a design made
/// from a template holds none of the template author's comments unless the caller keeps them):
/// the same document id and every other object, or `None` when the entries hold no KDM state or
/// no thread (the file then stays as it is).
pub fn without_comments(entries: &[(String, Vec<u8>)]) -> Result<Option<Entries>> {
    let Some(content) = embedded_kdm_state(entries)? else { return Ok(None) };
    let mut kdm_state = KdmState::load(crate::schema()?, &content, ActorId::random()).map_err(damaged)?;
    let threads = kdm_state.objects_of_type(comment::COMMENT_THREAD_TYPE);
    if threads.is_empty() {
        return Ok(None);
    }
    kdm_state
        .transact(&Origin::system("template.instantiate"), |tx| threads.iter().try_for_each(|thread| comment::delete_thread(tx, thread)))
        .map_err(kit_err)?;
    let meta = meta_of(&kdm_state);
    entries_of(&meta, kdm_state.content_snapshot().map_err(kit_err)?).map(Some)
}
