use super::export::export_fig;
use super::load::{ext, file_stem, write};
use super::open::remember;
use super::*;

/// Thumbnail PNG of the first page's content (a `.fig` export's `thumbnail.png`, the binding's
/// `thumbnail` extra); never part of a `.kdesign`.
pub fn thumbnail(doc: &Document) -> Option<Vec<u8>> {
    let page = doc.first_page()?;
    let b = doc.page_content_bounds(page)?;
    let scale = (400.0 / b.width().max(b.height()).max(1.0)).min(2.0);
    let view = kition_design_render::View {
        origin: (b.x0, b.y0),
        scale,
        width: (b.width() * scale).ceil().max(1.0) as u32,
        height: (b.height() * scale).ceil().max(1.0) as u32,
    };
    let pix = kition_design_render::render_view(doc, page, &view, &Default::default())?;
    kition_design_render::encode_png(&pix).ok()
}

/// The `.kdesign` file for a document: its content, its published library and the entries kept
/// from its file (no history; image bytes only in a package).
pub fn file_bytes(ds: &DocState) -> Result<Vec<u8>> {
    FileSnapshot::of(ds)?.encode()
}

/// [`file_bytes`] for a copy elsewhere: what the document's own file holds, once a save under way is
/// written, stays what that save encoded ([`DocState::mark_saved`]).
pub fn copy_bytes(ds: &DocState) -> Result<Vec<u8>> {
    let own = ds.last_encoded();
    let bytes = file_bytes(ds);
    ds.note_encoded(own);
    bytes
}

/// A document's file as it is at one moment, so the slow part of saving it (the encoding) can run
/// on another thread while editing goes on: [`encode`](Self::encode) there, then
/// [`save`](Self::save) the bytes back on the session's thread.
pub struct FileSnapshot {
    uid: u64,
    path: Option<String>,
    /// The document the file holds, and what it holds of the KDM state.
    encoded: crate::kdm::Encoded,
    /// The document as last saved when the snapshot was taken: another save since makes it stale.
    saved: Arc<Document>,
    /// The document's KDM state entries (`meta.json`, `content.json`), when it has a KDM state.
    kdm_state: Vec<(String, Vec<u8>)>,
    /// The file's entries this build does not know, written back.
    kept: Vec<(String, Vec<u8>)>,
    /// Whether the file carries its images' bytes.
    package: bool,
}

impl FileSnapshot {
    /// The file of `ds` now: the document as committed, which its KDM state holds.
    pub fn of(ds: &DocState) -> Result<Self> {
        let (kdm_state, encoded) = ds.encode_kdm_state()?;
        Ok(Self {
            uid: ds.uid,
            path: ds.path.clone(),
            encoded,
            saved: ds.saved_doc.clone(),
            kdm_state,
            kept: ds.kept_entries.clone(),
            package: ds.package,
        })
    }

    /// The file's bytes.
    pub fn encode(&self) -> Result<Vec<u8>> {
        kition_design_format::save_as(&self.encoded.doc, &self.kdm_state, &self.kept, self.package).map_err(|e| EngineError::Other(e.to_string()))
    }

    /// Write `bytes` (this snapshot's [`encode`](Self::encode)) to the document's file: it is saved
    /// as of the snapshot, and edits since stay unsaved. False (nothing written) when the document
    /// was closed, saved, reverted or given another path since: the bytes are out of date.
    pub fn save(self, s: &mut Session, bytes: &[u8]) -> Result<bool> {
        let Some(ds) = s.docs.iter_mut().find(|d| d.uid == self.uid && d.path == self.path && Arc::ptr_eq(&d.saved_doc, &self.saved)) else {
            return Ok(false);
        };
        let path = self.path.as_deref().ok_or(EngineError::NoDocument)?;
        refuse_overwriting_changes(ds, path)?;
        write(path, bytes)?;
        ds.note_on_disk();
        ds.saved_as(self.encoded);
        ds.revision += 1;
        Ok(true)
    }
}

/// Saving over the tab's own file would lose what another app wrote to it since.
fn refuse_overwriting_changes(ds: &DocState, path: &str) -> Result<()> {
    match (&ds.on_disk, crate::library::stat(path)) {
        (Some(was), Ok(now)) if now != *was => Err(EngineError::Other(format!(
            "{} wasn't saved: the file changed on disk since it was opened or saved here (another app wrote to it), and saving would replace those changes. Revert to saved to load them, or Save as to keep this version as well.",
            file_stem(path)
        ))),
        _ => Ok(()),
    }
}

pub(super) fn color_profile(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.colorProfile";
    let Some(name) = string(p, "profile") else {
        s.request_ui("dialog.colorProfile", json!({}));
        return Ok(json!({"profile": s.doc()?.color_profile.id(), "changed": false}));
    };
    let profile = kition_design_color::ColorProfile::parse(&name).ok_or_else(|| bad(cmd, "profile: srgb or displayP3"))?;
    let convert = bool_opt(p, "convert")?.unwrap_or(true);
    let changed = s.doc()?.color_profile != profile && s.doc_mut()?.set_color_profile(profile, convert);
    Ok(json!({"profile": profile.id(), "changed": changed}))
}

/// Native saves act on the current document; a `.fig` copy exports the version shown, and a
/// pending Save As choice must leave it shown until its destination is known.
pub(crate) fn save_ends_preview(s: &Session, cmd: &str, p: &Value) -> bool {
    let path = string(p, "path").or_else(|| if cmd == "file.save" { s.ds().ok().and_then(|ds| ds.path.clone()) } else { None });
    path.is_some_and(|path| ext(&path) != "fig") || (cmd == "file.saveAs" && wants_data(p))
}

/// `file.saveAs` asked for the file's bytes instead of a path to write (the browser's download).
fn wants_data(p: &Value) -> bool {
    p.get("data").and_then(Value::as_bool) == Some(true)
}

/// Save the file of the active tab, or export
/// the active document as an experimental `.fig` copy without changing its native save state.
/// Without a path the file comes back as base64 `data` for the caller to deliver.
fn save_to(s: &mut Session, path: Option<String>) -> Result<Value> {
    if let Some(path) = path.as_deref().filter(|p| ext(p) == "fig") {
        return export_fig(s, &json!({"path": path}));
    }
    let (origin, bridged) = (s.origin(), s.kdm_enabled());
    let ds = s.ds_mut()?;
    // What is committed is in the KDM state before its content is written (without the bridge there
    // is no KDM state: the file gets a new one).
    if bridged {
        ds.sync_kdm(&origin);
    }
    let mut snapshot = FileSnapshot::of(ds)?;
    let follows_path = ds.path.as_deref().map_or(ds.doc.name == "Untitled", |old| ds.doc.name == file_stem(old));
    let renamed = path.as_deref().filter(|path| follows_path && ds.path.as_deref() != Some(*path)).map(file_stem);
    if let Some(name) = &renamed {
        Arc::make_mut(&mut snapshot.encoded.doc).name.clone_from(name);
    }
    let bytes = snapshot.encode()?;
    let Some(path) = path else {
        // The download can still be refused: the caller marks the file saved once it was delivered.
        let name = format!("{}.kdesign", ds.doc.name);
        return Ok(json!({"name": name, "bytes": bytes.len(), "data": base64::engine::general_purpose::STANDARD.encode(&bytes)}));
    };
    write(&path, &bytes)?;
    if let Some(name) = renamed {
        ds.committed_as(snapshot.encoded.doc.clone(), name);
    }
    ds.path = Some(path.clone());
    ds.note_on_disk();
    ds.saved_as(snapshot.encoded);
    ds.revision += 1;
    remember(s, &path);
    Ok(json!({"path": path, "bytes": bytes.len()}))
}

/// The file of the active tab last encoded was written or delivered.
pub(super) fn mark_saved(s: &mut Session, _: &Value) -> Result<Value> {
    let ds = s.ds_mut()?;
    ds.mark_saved();
    ds.revision += 1;
    Ok(json!({"saved": true}))
}

pub(super) fn save(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(path) = string(p, "path") {
        return save_to(s, Some(path));
    }
    let ds = s.ds()?;
    match ds.path.clone() {
        // Earlier builds wrote native data under a .fig name: never overwrite that file with an export.
        Some(path) if ext(&path) == "fig" => {
            s.request_ui("dialog.saveAs", json!({}));
            Err(EngineError::Disabled("file.save".into(), "the saved path ends in .fig: choose Save as or pass `path`".into()))
        }
        Some(path) => {
            if p.get("overwrite").and_then(Value::as_bool) != Some(true) {
                refuse_overwriting_changes(ds, &path)?;
            }
            save_to(s, Some(path))
        }
        None => {
            s.request_ui("dialog.saveAs", json!({}));
            Err(EngineError::Disabled("file.save".into(), "the file has no path yet: pass `path`".into()))
        }
    }
}

pub(super) fn save_as(s: &mut Session, p: &Value) -> Result<Value> {
    match string(p, "path") {
        Some(mut path) => {
            if ext(&path).is_empty() {
                path.push_str(".kdesign");
            }
            save_to(s, Some(path))
        }
        None if wants_data(p) => save_to(s, None),
        None => {
            s.request_ui("dialog.saveAs", json!({}));
            Err(EngineError::Disabled("file.saveAs".into(), "pass `path`".into()))
        }
    }
}
