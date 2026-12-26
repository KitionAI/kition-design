//! A published library inside a `.kdesign` archive.
//!
//! `library/manifest.json` holds the [`LibraryManifest`]; `library/content.json` the snapshot of
//! the published assets as KDM content of its own (the same encoding as the file's content,
//! [`kition_design_kdm::file::snapshot_content`]). Its images are references to the host's
//! assets (`kition-asset:<sha256>`), whose bytes are in the file only when it is a package
//! ([`crate::package_every_file`]). Readers that don't know about
//! libraries ignore these entries; files without them load unchanged.
//!
//! Files using a library read only these entries ([`read_library`]), with size limits on each,
//! so a missing, damaged or oversized library file is an error, never a crash.

use std::collections::BTreeSet;
use std::io::{Read, Seek};
use std::sync::Arc;

use kition_design_doc::{LibraryManifest, NodeKind, PublishedLibrary};
use kition_design_kdm::kition_kit::session::MemoryBlobs;

use crate::{FormatError, MAX_MEMBER, io_err};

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

/// Whether `name` is one of the published library's entries.
pub(crate) fn is_library_entry(name: &str) -> bool {
    name == MANIFEST || name == SNAPSHOT
}

/// The published library's entries: its manifest and its snapshot's content (made once per
/// snapshot, so the same library saves to the same bytes).
pub(crate) fn entries(lib: &PublishedLibrary) -> Result<Vec<(String, Vec<u8>)>, FormatError> {
    let manifest = serde_json::to_vec(&lib.manifest).map_err(io_err)?;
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
    Ok(vec![(MANIFEST.to_owned(), manifest), (SNAPSHOT.to_owned(), content.to_vec())])
}

/// The published library among a file's entries (`None` when the file was never published: it has
/// neither entry of one). `budget` caps the bytes its snapshot may have (beyond the per-part caps).
pub(crate) fn read(entries: &[(String, Vec<u8>)], budget: u64) -> Result<Option<PublishedLibrary>, FormatError> {
    let entry = |name: &str| entries.iter().find(|(n, _)| n == name).map(|(_, bytes)| bytes.as_slice());
    let Some(manifest) = entry(MANIFEST) else {
        return entry(SNAPSHOT).map_or(Ok(None), |_| Err(corrupt(format!("{MANIFEST}: no such entry"))));
    };
    if manifest.len() as u64 > MAX_MANIFEST {
        return Err(corrupt(format!("{MANIFEST} is too large")));
    }
    let mut manifest: LibraryManifest = serde_json::from_slice(manifest).map_err(corrupt)?;
    if !is_valid_library_id(&manifest.id) {
        return Err(corrupt("the library has an invalid id"));
    }
    let content = entry(SNAPSHOT).ok_or_else(|| corrupt(format!("{SNAPSHOT}: no such entry")))?;
    if content.len() as u64 > budget.min(MAX_MEMBER) {
        return Err(corrupt(format!("{SNAPSHOT} is too large")));
    }
    let mut doc = kition_design_kdm::file::read_snapshot_content(content).map_err(corrupt)?;
    // A package carries the bytes of the images its library names too.
    let carried = if doc.images.is_empty() { MemoryBlobs::default() } else { crate::carried(entries) };
    for (hash, image) in doc.images.iter_mut().filter(|(_, image)| image.bytes.is_empty()) {
        if let Some(bytes) = carried.0.get(hash) {
            image.bytes = Arc::new(bytes.to_vec());
        }
    }
    // Keep what the snapshot really holds; clip what people see.
    manifest.components.retain(|a| doc.node(a.id).is_some_and(|n| matches!(n.kind, NodeKind::Component { .. } | NodeKind::ComponentSet { .. })));
    manifest.styles.retain(|s| doc.styles.iter().any(|x| x.id == s.id));
    manifest.collections.retain(|c| doc.variables.collections.iter().any(|x| x.id == c.id));
    manifest.variables.retain(|v| doc.variables.variables.iter().any(|x| x.id == v.id && x.collection == v.collection));
    manifest.name = manifest.name.chars().take(MAX_NAME).collect();
    manifest.description = manifest.description.chars().take(MAX_DESCRIPTION).collect();
    let lib = PublishedLibrary::new(manifest, Arc::new(doc));
    *lib.content.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((lib.doc.clone(), Arc::new(content.to_vec())));
    Ok(Some(lib))
}

/// The assets the library among `entries` names, for one that [`read`] does not take; `None` when
/// that cannot be told: no snapshot, or an entry that is larger than [`read`] takes or is no JSON.
pub(crate) fn named(entries: &[(String, Vec<u8>)]) -> Option<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let mut snapshot = false;
    for (name, bytes) in entries.iter().filter(|(name, _)| is_library_entry(name)) {
        let limit = if name == MANIFEST { MAX_MANIFEST } else { MAX_MEMBER };
        if bytes.len() as u64 > limit || !crate::add_named(bytes, &mut out) {
            return None;
        }
        snapshot |= name == SNAPSHOT;
    }
    snapshot.then_some(out)
}

/// A file's entries as the container reads them; an error when they are not a `.kdesign`.
fn file_entries<R: Read + Seek>(mut r: R, max_bytes: u64) -> Result<Vec<(String, Vec<u8>)>, FormatError> {
    let mut bytes = Vec::new();
    (&mut r).take(max_bytes.saturating_add(1)).read_to_end(&mut bytes).map_err(corrupt)?;
    if bytes.len() as u64 > max_bytes {
        return Err(corrupt("the library file is too large"));
    }
    crate::container::read(&bytes).map(|parts| parts.extra).map_err(corrupt)
}

/// Read the published library of a `.kdesign` file (only its library entries are read): `None`
/// when the file was never published, an error when it isn't a Kition Design archive or is damaged.
pub fn read_library<R: Read + Seek>(r: R) -> Result<Option<PublishedLibrary>, FormatError> {
    read(&file_entries(r, u64::MAX)?, u64::MAX)
}

/// [`read_library`] unpacking at most `max_bytes` (an archive whose snapshot would unpack to more
/// is refused), for libraries from people the reader doesn't trust (a server).
pub fn read_library_within<R: Read + Seek>(r: R, max_bytes: u64) -> Result<Option<PublishedLibrary>, FormatError> {
    read(&file_entries(r, max_bytes)?, max_bytes)
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
