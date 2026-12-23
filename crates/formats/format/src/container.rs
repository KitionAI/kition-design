//! The `.kdesign` file: the Kition document file of kition-sdk's `KitModel` (M25 to M27), read and
//! written by kition-sdk's `kition-container` for the design's format ([`DESIGN`]). A ZIP whose
//! entries are, in this order,
//!
//! | Entry | Compression | Content |
//! | --- | --- | --- |
//! | `mimetype` | STORE, first, no extra field | the ASCII bytes `application/vnd.kition.design+zip` |
//! | `meta.json` | DEFLATE | [`Meta`] (`format` `kition.design`, `formatVersion`, `kit` `kit.design`, `kdm`, `schemaVersion`, `docId`) |
//! | `content.json` | DEFLATE (level 6) | the document's content: the KDM content encoding, its state and nothing else |
//!
//! A published file also holds its library, two entries this kit gives meaning to
//! (`library/manifest.json`, `library/content.json`, [`crate::library`]; the format section of
//! `docs/architecture.md`). The file holds no image bytes: an image is an asset reference
//! (`kition-asset:<sha256>`, `KitModel` M30) to bytes the host keeps, and a copy sent to someone
//! else is packed with its assets by the host; a package carries them as `assets/<sha256>` entries
//! ([`crate::package_every_file`]). The file holds no history (rule M16b): no change
//! log, no deleted content, no person's or agent's origin. Any other entry with a safe name is kept
//! byte for byte and written back ([`Container::extra`]). This module knows bytes only: what
//! `content.json` holds is the KDM's business (`kition_design_kdm::file` opens it).
//!
//! The reader refuses, opening nothing and never panicking, what `kition-container` refuses
//! (`not-a-design`: no stored `mimetype` first entry naming the design's media type, or a
//! `meta.json` naming another format; `damaged`: a missing part, an unsafe or duplicate entry
//! name, encryption, ZIP64, a limit broken; `newer-version`: a newer `formatVersion`) and, on top
//! of it, a file of the earlier layout (`damaged`: `kdm/` entries, image bytes under `images/` or
//! `library/images/`, the library as `library/document.json`, also in a ZIP without the
//! `mimetype` entry); the writer leaves such an entry out.

use std::io::Cursor;

pub use kition_container::{Container, ContainerError, FORMAT_VERSION, Format, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_META_RATIO, MAX_TOTAL_BYTES, Meta};

/// The `.kdesign` file's media type (its stored `mimetype` entry).
pub const MIME: &str = "application/vnd.kition.design+zip";
/// `meta.json`'s `format`.
pub const FORMAT: &str = kition_design_kdm::file::FORMAT;

/// Kition Design's file format.
pub const DESIGN: Format = Format {
    media_type: MIME,
    name: FORMAT,
    kit: kition_design_kdm::KIT,
    product: "Kition Design",
    not_ours: "not-a-design",
    too_new: "newer-version",
};

fn damaged(message: impl Into<String>) -> ContainerError {
    ContainerError::Damaged(message.into())
}

/// Whether `name` is an entry of the earlier layout (the KDM state under `kdm/`, image bytes under
/// `images/` or `library/images/`, the library snapshot as `library/document.json`): a file that
/// has one is damaged, never read as another layout's.
fn old_layout(name: &str) -> bool {
    name.starts_with("kdm/") || name.starts_with("images/") || name.starts_with("library/images/") || name == "library/document.json"
}

/// Whether `bytes` start like a `.kdesign` file: a ZIP whose first local entry is a stored
/// `mimetype` holding the design's media type (the ODF/EPUB check, without unzipping).
pub fn is_container(bytes: &[u8]) -> bool {
    DESIGN.is_container(bytes)
}

/// Reads a `.kdesign` file's parts. Never writes, never panics on bad input.
pub fn read(bytes: &[u8]) -> Result<Container, ContainerError> {
    if !DESIGN.is_container(bytes) {
        // A ZIP of the earlier layout is a design file all the same: damaged, not another format.
        let old = zip::ZipArchive::new(Cursor::new(bytes)).is_ok_and(|zip| zip.file_names().any(old_layout));
        if old {
            return Err(damaged("the file has the old layout (kdm/ entries); it is not read"));
        }
    }
    let container = DESIGN.read(bytes)?;
    if let Some((name, _)) = container.extra.iter().find(|(name, _)| old_layout(name)) {
        return Err(damaged(format!("{name} is an entry of the old layout; it is not read")));
    }
    Ok(container)
}

/// Writes a `.kdesign` file: the entries in the order of the module docs, the others after them in
/// their order (the published library's, then those this build does not know; an entry of the
/// earlier layout left out). `meta.format`, `meta.formatVersion` and `meta.kit` are set here. The
/// same parts give the same bytes (no entry carries a time).
pub fn write(container: &Container) -> Result<Vec<u8>, ContainerError> {
    if container.extra.iter().any(|(name, _)| old_layout(name)) {
        let extra = container.extra.iter().filter(|(name, _)| !old_layout(name)).cloned().collect();
        return DESIGN.write(&Container { extra, ..container.clone() });
    }
    DESIGN.write(container)
}

#[cfg(test)]
#[path = "container_tests.rs"]
mod tests;
