//! The `.kdesign` container: a ZIP whose entries are, in this order,
//!
//! | Entry | Compression | Content |
//! | --- | --- | --- |
//! | `mimetype` | STORE, first, no extra field | the ASCII bytes `application/vnd.kition.design+zip` |
//! | `meta.json` | DEFLATE | [`Meta`] |
//! | `content.json` | DEFLATE (level 6) | the document's content: the KDM content encoding (kition-sdk data model 7.4), its state and nothing else |
//!
//! A published file also holds its library (`library/manifest.json`, `library/content.json`,
//! [`crate::library`]). The file holds no image bytes: an image is a reference to an asset the host
//! keeps (`kition-asset:<sha256>`, the kit asset standard), and a copy sent to someone else is
//! packed with its assets by the host. The file holds no history (kition-sdk data model 7.3, rule M16b): no change log, no deleted
//! content, no person's or agent's origin. The history lives in the host's history store.
//! Any other entry with a safe name is kept byte for byte and written back ([`Container::extra`]).
//! This module knows bytes only: what `content.json` holds is the KDM's business
//! (`kition_design_kdm::file` opens it).
//!
//! The reader refuses, opening nothing and never panicking: a missing or wrong `mimetype` first
//! entry ([`ContainerError::NotADesign`]); a file of the old layout (`kdm/` entries, `images/`
//! entries holding image bytes), a missing `meta.json` or `content.json`, an entry name
//! with `..`, `\`, a leading `/` or a drive letter, duplicate
//! names, encrypted entries, ZIP64, more than [`MAX_ENTRIES`] entries, an entry over
//! [`MAX_ENTRY_BYTES`] or a whole archive over [`MAX_TOTAL_BYTES`] uncompressed, a `meta.json`
//! deflated more than [`MAX_META_RATIO`]:1 ([`ContainerError::Damaged`]). A newer `formatVersion` is [`ContainerError::TooNew`].
//!
//! Copied from Kition Board's `.kboard` container (`crates/formats/kboard`), which implements the
//! same layout under its own MIME. They are meant to become one parameterised container in
//! kition-sdk.

use std::collections::HashSet;
use std::io::{Cursor, Read, Write};

/// The `.kdesign` file's MIME (its stored `mimetype` entry).
pub const MIME: &str = "application/vnd.kition.design+zip";
/// `meta.json`'s `format`.
pub const FORMAT: &str = kition_design_kdm::file::FORMAT;
/// The container version this build writes and reads.
pub const FORMAT_VERSION: u32 = 1;
/// More entries than this and the file is refused.
pub const MAX_ENTRIES: usize = 100_000;
/// The largest uncompressed entry.
pub const MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
/// The largest uncompressed archive.
pub const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// The largest deflate ratio `meta.json` may have.
pub const MAX_META_RATIO: u64 = 100;

const CONTENT: &str = kition_design_kdm::file::CONTENT;
/// The DEFLATE level of `content.json`: fixed, so the same content is the same bytes for one build.
const CONTENT_LEVEL: i64 = 6;
const META: &str = kition_design_kdm::file::META;

/// Why bytes are not a readable `.kdesign` file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContainerError {
    /// Not a Kition Design file at all (no `mimetype` first entry naming the design MIME).
    #[error("not-a-design: {0}")]
    NotADesign(String),
    /// A Kition Design file that is broken, breaks a limit, or has the old layout.
    #[error("damaged: {0}")]
    Damaged(String),
    /// Written by a newer Kition Board.
    #[error("newer-version: the design is from a newer Kition Design (format {0}); please update")]
    TooNew(u32),
}

pub use kition_design_kdm::file::Meta;

/// The parts of a `.kdesign` file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Container {
    pub meta: Meta,
    /// `content.json`: the KDM content (`Replica::content_snapshot`).
    pub content: Vec<u8>,
    /// Entries this build does not know, by name, kept byte for byte.
    pub extra: Vec<(String, Vec<u8>)>,
}

/// Whether `bytes` start like a `.kdesign` container: a ZIP whose first local entry is a stored
/// `mimetype` holding the design MIME (the ODF/EPUB check, without unzipping).
pub fn is_container(bytes: &[u8]) -> bool {
    first_entry_is_mimetype(bytes).is_ok()
}

fn first_entry_is_mimetype(bytes: &[u8]) -> Result<(), String> {
    let at = |range: std::ops::Range<usize>| bytes.get(range).ok_or_else(|| "too short".to_owned());
    if at(0..4)? != b"PK\x03\x04" {
        return Err("not a ZIP archive".into());
    }
    let u16_at = |i: usize| -> Result<u16, String> {
        at(i..i + 2).map(|b| u16::from_le_bytes([b.first().copied().unwrap_or(0), b.get(1).copied().unwrap_or(0)]))
    };
    let u32_at = |i: usize| -> Result<u32, String> {
        at(i..i + 4).map(|b| {
            let byte = |n: usize| b.get(n).copied().unwrap_or(0);
            u32::from_le_bytes([byte(0), byte(1), byte(2), byte(3)])
        })
    };
    if u16_at(8)? != 0 {
        return Err("the mimetype entry is compressed".into());
    }
    let (name_len, extra_len) = (usize::from(u16_at(26)?), usize::from(u16_at(28)?));
    if at(30..30 + name_len)? != b"mimetype" {
        return Err("the first entry is not mimetype".into());
    }
    if extra_len != 0 {
        return Err("the mimetype entry has an extra field".into());
    }
    let size = usize::try_from(u32_at(18)?).map_err(|_| "size".to_owned())?;
    let start = 30 + name_len;
    if at(start..start.saturating_add(size))? != MIME.as_bytes() {
        return Err("the mimetype is not a design's".into());
    }
    Ok(())
}

/// Whether `name` is a safe entry name: relative, no `..` component, no backslash, no drive.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.split('/').any(|part| part == ".." || part == ".")
        && name.as_bytes().get(1).is_none_or(|b| *b != b':')
        && !name.contains('\0')
}

fn damaged(message: impl Into<String>) -> ContainerError {
    ContainerError::Damaged(message.into())
}

/// Whether `name` is an entry of the old layout (the replica under `kdm/`, image bytes under
/// `images/` or `library/images/`, the library snapshot as `library/document.json`): a file that
/// has one is damaged, never read as another layout's.
fn old_layout(name: &str) -> bool {
    name.starts_with("kdm/") || name.starts_with("images/") || name.starts_with("library/images/") || name == "library/document.json"
}

/// Reads a `.kdesign` file's parts. Never writes, never panics on bad input.
pub fn read(bytes: &[u8]) -> Result<Container, ContainerError> {
    if let Err(why) = first_entry_is_mimetype(bytes) {
        // A ZIP of the old layout is a design file all the same: damaged, not another format.
        let old = zip::ZipArchive::new(Cursor::new(bytes)).is_ok_and(|zip| zip.file_names().any(old_layout));
        return Err(if old { damaged("the file has the old layout (kdm/ entries); it is not read") } else { ContainerError::NotADesign(why) });
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| damaged(error.to_string()))?;
    if zip.len() > MAX_ENTRIES {
        return Err(damaged(format!("{} entries (at most {MAX_ENTRIES})", zip.len())));
    }
    if zip.zip64_comment().is_some() {
        return Err(damaged("ZIP64 archives are not read"));
    }
    let mut names = HashSet::new();
    let mut total = 0u64;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(zip.len());
    for index in 0..zip.len() {
        let file = zip.by_index_raw(index).map_err(|error| damaged(error.to_string()))?;
        let name = file.name().to_owned();
        if !safe_name(&name) {
            return Err(damaged(format!("unsafe entry name {name:?}")));
        }
        if old_layout(&name) {
            return Err(damaged(format!("{name} is an entry of the old layout; it is not read")));
        }
        if !names.insert(name.clone()) {
            return Err(damaged(format!("{name} appears twice")));
        }
        if file.encrypted() {
            return Err(damaged(format!("{name} is encrypted")));
        }
        let size = file.size();
        if size > MAX_ENTRY_BYTES || file.compressed_size() > MAX_ENTRY_BYTES || size > u64::from(u32::MAX) {
            return Err(damaged(format!("{name} is too large")));
        }
        total = total.saturating_add(size);
        if total > MAX_TOTAL_BYTES {
            return Err(damaged("the archive is too large"));
        }
        if name == META && file.compressed_size() > 0 && size / file.compressed_size().max(1) > MAX_META_RATIO {
            return Err(damaged("meta.json is compressed too much"));
        }
        if file.is_dir() {
            continue;
        }
        drop(file);
        let mut file = zip.by_index(index).map_err(|error| damaged(format!("{name}: {error}")))?;
        let mut data = Vec::with_capacity(usize::try_from(size).unwrap_or(0).min(1 << 24));
        // `take` guards against a header that lies about the size.
        (&mut file).take(MAX_ENTRY_BYTES + 1).read_to_end(&mut data).map_err(|error| damaged(format!("{name}: {error}")))?;
        if data.len() as u64 != size {
            return Err(damaged(format!("{name}: the size does not match its header")));
        }
        entries.push((name, data));
    }
    let mut meta_bytes = None;
    let mut content = None;
    let mut extra = Vec::new();
    for (name, data) in entries {
        if name == "mimetype" {
            continue;
        }
        if name == META {
            meta_bytes = Some(data);
        } else if name == CONTENT {
            content = Some(data);
        } else {
            extra.push((name, data));
        }
    }
    let meta_bytes = meta_bytes.ok_or_else(|| damaged("no meta.json"))?;
    let raw: serde_json::Value = serde_json::from_slice(&meta_bytes).map_err(|error| damaged(format!("meta.json: {error}")))?;
    if raw.get("format").and_then(serde_json::Value::as_str) != Some(FORMAT) {
        return Err(ContainerError::NotADesign(format!("meta.json does not name {FORMAT}")));
    }
    if let Some(version) = raw.get("formatVersion").and_then(serde_json::Value::as_u64)
        && version > u64::from(FORMAT_VERSION)
    {
        return Err(ContainerError::TooNew(u32::try_from(version).unwrap_or(u32::MAX)));
    }
    let meta: Meta = serde_json::from_value(raw).map_err(|error| damaged(format!("meta.json: {error}")))?;
    let content = content.ok_or_else(|| damaged("no content.json"))?;
    Ok(Container { meta, content, extra })
}

/// Writes a `.kdesign` file: the entries in the order of the module docs, the others after them in
/// their order (the published library's, then those this build does not know).
/// `meta.format` and `meta.formatVersion` are set here. The same parts give the same bytes (no
/// entry carries a time).
pub fn write(container: &Container) -> Result<Vec<u8>, ContainerError> {
    let io = |error: std::io::Error| damaged(error.to_string());
    let zip_io = |error: zip::result::ZipError| damaged(error.to_string());
    let mut meta = container.meta.clone();
    meta.format = FORMAT.to_owned();
    meta.format_version = FORMAT_VERSION;
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut out);
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflate = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("mimetype", stored).map_err(zip_io)?;
        zip.write_all(MIME.as_bytes()).map_err(io)?;
        zip.start_file(META, deflate).map_err(zip_io)?;
        let json = serde_json::to_vec_pretty(&meta).map_err(|error| damaged(error.to_string()))?;
        zip.write_all(&json).map_err(io)?;
        zip.start_file(CONTENT, deflate.compression_level(Some(CONTENT_LEVEL))).map_err(zip_io)?;
        zip.write_all(&container.content).map_err(io)?;
        let known = |name: &str| name == "mimetype" || name == META || name == CONTENT;
        for (name, bytes) in &container.extra {
            if !safe_name(name) || known(name) || old_layout(name) {
                continue;
            }
            zip.start_file(name.as_str(), deflate).map_err(zip_io)?;
            zip.write_all(bytes).map_err(io)?;
        }
        zip.finish().map_err(zip_io)?;
    }
    Ok(out.into_inner())
}

#[cfg(test)]
#[path = "container_tests.rs"]
mod tests;
