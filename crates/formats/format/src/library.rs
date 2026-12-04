//! A published library inside a `.kdesign` archive.
//!
//! `library/manifest.json` holds the [`LibraryManifest`]; `library/content.json` the snapshot of
//! the published assets as KDM content of its own (the same encoding as the file's content,
//! [`kition_design_kdm::file::snapshot_content`]). Its images are references to the host's
//! assets (`kition-asset:<sha256>`): no image bytes are in the file. Readers that don't know about
//! libraries ignore these entries; files without them load unchanged.
//!
//! Files using a library read only these entries ([`read_library`]), with size limits on each,
//! so a missing, damaged or oversized library file is an error, never a crash.

use std::io::{Read, Seek, Write};
use std::sync::Arc;

use kition_design_doc::{LibraryManifest, NodeKind, PublishedLibrary};

use crate::{FormatError, MAX_MEMBER, content_options, io_err, json_options, put, read_member};

const MANIFEST: &str = "library/manifest.json";
const SNAPSHOT: &str = "library/content.json";
/// Largest manifest read.
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
/// Longest library id and name kept.
const MAX_ID: usize = 64;
const MAX_NAME: usize = 200;
const MAX_DESCRIPTION: usize = 2000;

fn corrupt(e: impl std::fmt::Display) -> FormatError {
    FormatError::Corrupt(e.to_string())
}

/// Whether `id` can be a library id: 1–64 ASCII letters, digits, `-` and `_`.
pub fn is_valid_library_id(id: &str) -> bool {
    (1..=MAX_ID).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Write the published library's entries: its manifest and its snapshot's content (made once per
/// snapshot, so the same library saves to the same bytes).
pub(crate) fn write<W: Write + Seek>(z: &mut zip::ZipWriter<W>, lib: &PublishedLibrary) -> Result<(), FormatError> {
    put(z, MANIFEST, json_options(), &serde_json::to_vec(&lib.manifest).map_err(io_err)?)?;
    let mut kept = lib.content.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let content = match kept.as_ref() {
        // Made of this snapshot (the same one, or one equal to it): the same bytes again.
        Some((doc, content)) if Arc::ptr_eq(doc, &lib.doc) || **doc == *lib.doc => content.clone(),
        _ => {
            let made = Arc::new(kition_design_kdm::file::snapshot_content(&lib.doc).map_err(io_err)?);
            *kept = Some((lib.doc.clone(), made.clone()));
            made
        }
    };
    put(z, SNAPSHOT, content_options(), &content)
}

/// The published library in an archive (`None` when the file was never published). `budget` caps
/// the bytes its snapshot unpacks to (beyond the per-part caps).
pub(crate) fn read<R: Read + Seek>(z: &mut zip::ZipArchive<R>, budget: u64) -> Result<Option<PublishedLibrary>, FormatError> {
    if z.index_for_name(MANIFEST).is_none() {
        return Ok(None);
    }
    let mut manifest: LibraryManifest = serde_json::from_slice(&read_member(z, MANIFEST, MAX_MANIFEST)?).map_err(corrupt)?;
    if !is_valid_library_id(&manifest.id) {
        return Err(corrupt("the library has an invalid id"));
    }
    let content = read_member(z, SNAPSHOT, budget.min(MAX_MEMBER))?;
    let doc = kition_design_kdm::file::read_snapshot_content(&content).map_err(corrupt)?;
    // Keep what the snapshot really holds; clip what people see.
    manifest.components.retain(|a| doc.node(a.id).is_some_and(|n| matches!(n.kind, NodeKind::Component { .. } | NodeKind::ComponentSet { .. })));
    manifest.styles.retain(|s| doc.styles.iter().any(|x| x.id == s.id));
    manifest.collections.retain(|c| doc.variables.collections.iter().any(|x| x.id == c.id));
    manifest.variables.retain(|v| doc.variables.variables.iter().any(|x| x.id == v.id && x.collection == v.collection));
    manifest.name = manifest.name.chars().take(MAX_NAME).collect();
    manifest.description = manifest.description.chars().take(MAX_DESCRIPTION).collect();
    let lib = PublishedLibrary::new(manifest, Arc::new(doc));
    *lib.content.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((lib.doc.clone(), Arc::new(content)));
    Ok(Some(lib))
}

/// Read the published library of a `.kdesign` file (only its library entries are read): `None`
/// when the file was never published, an error when it isn't a Kition Design archive or is damaged.
pub fn read_library<R: Read + Seek>(r: R) -> Result<Option<PublishedLibrary>, FormatError> {
    let mut z = zip::ZipArchive::new(r).map_err(corrupt)?;
    read(&mut z, u64::MAX)
}

/// [`read_library`] unpacking at most `max_bytes` (an archive whose snapshot would unpack to more
/// is refused), for libraries from people the reader doesn't trust (a server).
pub fn read_library_within<R: Read + Seek>(r: R, max_bytes: u64) -> Result<Option<PublishedLibrary>, FormatError> {
    let mut z = zip::ZipArchive::new(r).map_err(corrupt)?;
    read(&mut z, max_bytes)
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
