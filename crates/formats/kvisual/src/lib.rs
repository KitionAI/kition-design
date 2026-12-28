//! The `.kvisual` file: the Kition document file of `KitModel` M25 to M27, read and written by
//! kition-sdk's `kition-container` for this kit's format ([`VISUAL`]). A ZIP whose entries are, in
//! this order,
//!
//! | Entry | Compression | Content |
//! | --- | --- | --- |
//! | `mimetype` | STORE, first, no extra field | the ASCII bytes `application/vnd.kition.visual+zip` |
//! | `meta.json` | DEFLATE | [`Meta`] |
//! | `content.json` | DEFLATE | the design: the KDM content encoding, its state and nothing else |
//!
//! The file holds no history, and no picture that is computed from the layers. A design with pictures
//! may carry their files as entries `assets/<sha256>`, which the kit reads and writes among
//! [`Container::extra`]. Any other entry with a safe name is kept byte for byte and written back.
//!
//! The reader refuses, opening nothing and never panicking, by name: `not-visual`, `damaged` and
//! `newer-version`.

pub use kition_container::{Container, ContainerError, Format, MAX_ENTRY_BYTES, MAX_TOTAL_BYTES, Meta};

/// The file's media type (its stored `mimetype` entry).
pub const MIME: &str = "application/vnd.kition.visual+zip";

/// Kition Visual's file format.
pub const VISUAL: Format =
    Format { media_type: MIME, name: "kition.visual", kit: "kit.visual", product: "Kition Visual", not_ours: "not-visual", too_new: "newer-version" };

/// Reads a `.kvisual` file's parts. Never writes, never panics on bad input.
pub fn read(bytes: &[u8]) -> Result<Container, ContainerError> {
    VISUAL.read(bytes)
}

/// Writes a `.kvisual` file. The same parts give the same bytes (no entry carries a time).
pub fn write(container: &Container) -> Result<Vec<u8>, ContainerError> {
    VISUAL.write(container)
}
