//! The native `.kdesign` format.
//!
//! A zip archive ([`container`]: a stored `mimetype` first, then `meta.json` naming the document and
//! `content.json`) holding the document's **content** (kition-sdk data model 7.3, rule M16b): its
//! `kit.design` KDM state's content (kition-sdk data model 7.4; [`kition_design_kdm::file`]). Entries
//! this build does not know are kept and written back. No image bytes: an image is a reference to
//! the host's asset (`kition-asset:<sha256>`, the kit asset standard). Only a **package** carries
//! them too, one `assets/<sha256>` entry for each image the content or the library names (kit-assets
//! standard K3, K4): what a process writes that no host keeps attachments for
//! ([`package_every_file`]: the headless kit), and what a file opened from one saves as. A copy counts
//! only while its bytes hash to its name. No history: no change log, no saved versions (the
//! host's history store keeps checkpoints), no branches (a copy of the file is a new document),
//! and no thumbnail (a host draws its own). A published file also holds its library (see
//! [`library`]). Reading is lenient: a damaged library is skipped and reported; a file without its
//! content is damaged.
//!
//! [`rest`] imports the public REST API file JSON; [`fig`] imports `.fig` files (best effort).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod container;
pub mod fig;
pub mod library;
pub mod rest;
pub mod sketch;
pub mod thumbnail;

pub use library::{is_valid_library_id, read_library, read_library_within};

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kition_design_doc::{Document, ImageData};
use kition_design_kdm::kition_kit::session::MemoryBlobs;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use sha2::Digest;

pub const EXTENSION: &str = "kdesign";
pub const FORMAT: &str = "kdesign";
pub const VERSION: u32 = 1;
/// Largest archive member we read (guards against zip bombs).
const MAX_MEMBER: u64 = 512 * 1024 * 1024;
/// Deflate level of JSON members (see [`json_options`]).
const JSON_LEVEL: i64 = 3;

/// Where a package carries the images' bytes: `assets/<sha256>`.
const PACKED: &str = "assets/";

static EVERY_FILE_A_PACKAGE: AtomicBool = AtomicBool::new(false);

/// Whether every `.kdesign` this process writes is a package, for a process that no host keeps
/// attachments for (the headless kit).
pub fn package_every_file(on: bool) {
    EVERY_FILE_A_PACKAGE.store(on, Ordering::Relaxed);
}

/// Whether this process keeps the images' bytes itself ([`package_every_file`]).
pub fn packages_every_file() -> bool {
    EVERY_FILE_A_PACKAGE.load(Ordering::Relaxed)
}

#[derive(Debug)]
pub enum FormatError {
    Io(String),
    Corrupt(String),
    Newer(u32),
    /// The container reads, its content is a newer Kition Design's: why it does not.
    NewerContent(String),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Io(e) => write!(f, "{e}"),
            FormatError::Corrupt(e) => write!(f, "not a valid Kition Design file: {e}"),
            FormatError::Newer(v) => write!(f, "this file was saved by a newer Kition Design (format version {v})"),
            FormatError::NewerContent(e) => write!(f, "this file was saved by a newer Kition Design ({e})"),
        }
    }
}

impl std::error::Error for FormatError {}

/// `s` cut to at most `max` chars.
pub fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// A file as read: the document, the repairs made and its KDM state entries.
#[derive(Debug)]
pub struct Loaded {
    pub doc: Document,
    pub issues: Vec<String>,
    /// The file's KDM state entries (`meta.json`, `content.json`): the content the document was read
    /// from, which the engine's bridge opens as the document's KDM state.
    pub kdm_state: Vec<(String, Vec<u8>)>,
    /// The file's entries this build does not know, by name, written back as they are; and those of
    /// a published library that does not read, with its pictures.
    pub extra: Vec<(String, Vec<u8>)>,
    /// Whether the file is a package (it carries its images' bytes), as it is then saved again.
    pub package: bool,
}

impl From<Document> for Loaded {
    fn from(doc: Document) -> Self {
        Self { doc, issues: Vec::new(), kdm_state: Vec::new(), extra: Vec::new(), package: false }
    }
}

/// Content hash used as an image's key.
pub fn image_hash(bytes: &[u8]) -> String {
    let d = sha2::Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Register encoded image bytes with the document; returns the hash and pixel size.
pub fn add_image(doc: &mut Document, bytes: Vec<u8>) -> Result<(String, u32, u32), FormatError> {
    use kition_media_playback::{Container, VideoClock};
    let bytes = Arc::new(bytes);
    let (w, h) = if matches!(Container::sniff(&bytes), Container::Mp4 | Container::Matroska) {
        if bytes.len() > 64 << 20 {
            return Err(FormatError::Corrupt("video fill exceeds 64 MiB".into()));
        }
        let mut video = VideoClock::open(bytes.clone()).map_err(|e| FormatError::Corrupt(e.to_string()))?;
        let frame = video.at(0.).map_err(|e| FormatError::Corrupt(e.to_string()))?;
        (frame.width, frame.height)
    } else {
        image::ImageReader::new(std::io::Cursor::new(bytes.as_slice()))
            .with_guessed_format()
            .map_err(|e| FormatError::Corrupt(e.to_string()))?
            .into_dimensions()
            .map_err(|e| FormatError::Corrupt(format!("unsupported image: {e}")))?
    };
    let hash = image_hash(&bytes);
    doc.images.insert(hash.clone(), ImageData { bytes, pixel_width: w, pixel_height: h });
    Ok((hash, w, h))
}

/// `document.json`: the format header, the image index and the document's own fields, written
/// straight from the document (no intermediate JSON tree).
#[derive(Serialize)]
struct DocumentJson<'a> {
    format: &'static str,
    version: u32,
    #[serde(rename = "imageIndex", serialize_with = "image_index")]
    images: &'a BTreeMap<String, ImageData>,
    #[serde(flatten)]
    doc: &'a Document,
}

impl<'a> DocumentJson<'a> {
    fn new(doc: &'a Document) -> Self {
        Self { format: FORMAT, version: VERSION, images: &doc.images, doc }
    }
}

/// The `imageIndex`: `[{hash, pixelWidth, pixelHeight}]` for every image the document holds.
fn image_index<S: Serializer>(images: &&BTreeMap<String, ImageData>, s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Entry<'a> {
        hash: &'a str,
        pixel_width: u32,
        pixel_height: u32,
    }
    s.collect_seq(images.iter().map(|(hash, i)| Entry { hash, pixel_width: i.pixel_width, pixel_height: i.pixel_height }))
}

/// A serializer adapter that writes `0` in place of every NaN or infinite float. JSON has no such
/// numbers (`serde_json` writes `null`, which the reader rejects), so one bad value must not stop
/// Save, autosave or recovery copies of the whole document. Everything else passes through.
struct Finite<S>(S);

/// Serializes a value through a [`Finite`] adapter around the serializer it is written with.
struct FiniteValue<'a, T: ?Sized>(&'a T);

impl<T: ?Sized + Serialize> Serialize for FiniteValue<'_, T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(Finite(s))
    }
}

macro_rules! finite_pass {
    ($($name:ident($ty:ty)),* $(,)?) => {
        $(fn $name(self, v: $ty) -> Result<S::Ok, S::Error> { self.0.$name(v) })*
    };
}

impl<S: Serializer> Serializer for Finite<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    type SerializeSeq = Finite<S::SerializeSeq>;
    type SerializeTuple = Finite<S::SerializeTuple>;
    type SerializeTupleStruct = Finite<S::SerializeTupleStruct>;
    type SerializeTupleVariant = Finite<S::SerializeTupleVariant>;
    type SerializeMap = Finite<S::SerializeMap>;
    type SerializeStruct = Finite<S::SerializeStruct>;
    type SerializeStructVariant = Finite<S::SerializeStructVariant>;

    finite_pass!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i64(i64),
        serialize_u8(u8),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_i128(i128),
        serialize_u128(u128),
        serialize_char(char),
        serialize_str(&str),
        serialize_bytes(&[u8])
    );

    fn serialize_f32(self, v: f32) -> Result<S::Ok, S::Error> {
        self.0.serialize_f32(if v.is_finite() { v } else { 0.0 })
    }
    fn serialize_f64(self, v: f64) -> Result<S::Ok, S::Error> {
        self.0.serialize_f64(if v.is_finite() { v } else { 0.0 })
    }
    fn serialize_none(self) -> Result<S::Ok, S::Error> {
        self.0.serialize_none()
    }
    fn serialize_some<T: ?Sized + Serialize>(self, v: &T) -> Result<S::Ok, S::Error> {
        self.0.serialize_some(&FiniteValue(v))
    }
    fn serialize_unit(self) -> Result<S::Ok, S::Error> {
        self.0.serialize_unit()
    }
    fn serialize_unit_struct(self, name: &'static str) -> Result<S::Ok, S::Error> {
        self.0.serialize_unit_struct(name)
    }
    fn serialize_unit_variant(self, name: &'static str, idx: u32, variant: &'static str) -> Result<S::Ok, S::Error> {
        self.0.serialize_unit_variant(name, idx, variant)
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, name: &'static str, v: &T) -> Result<S::Ok, S::Error> {
        self.0.serialize_newtype_struct(name, &FiniteValue(v))
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(self, name: &'static str, idx: u32, variant: &'static str, v: &T) -> Result<S::Ok, S::Error> {
        self.0.serialize_newtype_variant(name, idx, variant, &FiniteValue(v))
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, S::Error> {
        self.0.serialize_seq(len).map(Finite)
    }
    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, S::Error> {
        self.0.serialize_tuple(len).map(Finite)
    }
    fn serialize_tuple_struct(self, name: &'static str, len: usize) -> Result<Self::SerializeTupleStruct, S::Error> {
        self.0.serialize_tuple_struct(name, len).map(Finite)
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        idx: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, S::Error> {
        self.0.serialize_tuple_variant(name, idx, variant, len).map(Finite)
    }
    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, S::Error> {
        self.0.serialize_map(len).map(Finite)
    }
    fn serialize_struct(self, name: &'static str, len: usize) -> Result<Self::SerializeStruct, S::Error> {
        self.0.serialize_struct(name, len).map(Finite)
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        idx: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, S::Error> {
        self.0.serialize_struct_variant(name, idx, variant, len).map(Finite)
    }
    fn is_human_readable(&self) -> bool {
        self.0.is_human_readable()
    }
}

macro_rules! finite_elements {
    ($($trait:ident::$method:ident),* $(,)?) => {
        $(impl<S: serde::ser::$trait> serde::ser::$trait for Finite<S> {
            type Ok = S::Ok;
            type Error = S::Error;
            fn $method<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), S::Error> {
                self.0.$method(&FiniteValue(v))
            }
            fn end(self) -> Result<S::Ok, S::Error> {
                self.0.end()
            }
        })*
    };
}

finite_elements!(
    SerializeSeq::serialize_element,
    SerializeTuple::serialize_element,
    SerializeTupleStruct::serialize_field,
    SerializeTupleVariant::serialize_field
);

impl<S: serde::ser::SerializeMap> serde::ser::SerializeMap for Finite<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    fn serialize_key<T: ?Sized + Serialize>(&mut self, k: &T) -> Result<(), S::Error> {
        self.0.serialize_key(&FiniteValue(k))
    }
    fn serialize_value<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), S::Error> {
        self.0.serialize_value(&FiniteValue(v))
    }
    fn end(self) -> Result<S::Ok, S::Error> {
        self.0.end()
    }
}

impl<S: serde::ser::SerializeStruct> serde::ser::SerializeStruct for Finite<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, v: &T) -> Result<(), S::Error> {
        self.0.serialize_field(key, &FiniteValue(v))
    }
    fn skip_field(&mut self, key: &'static str) -> Result<(), S::Error> {
        self.0.skip_field(key)
    }
    fn end(self) -> Result<S::Ok, S::Error> {
        self.0.end()
    }
}

impl<S: serde::ser::SerializeStructVariant> serde::ser::SerializeStructVariant for Finite<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, v: &T) -> Result<(), S::Error> {
        self.0.serialize_field(key, &FiniteValue(v))
    }
    fn skip_field(&mut self, key: &'static str) -> Result<(), S::Error> {
        self.0.skip_field(key)
    }
    fn end(self) -> Result<S::Ok, S::Error> {
        self.0.end()
    }
}

/// Serialize the document (without images) to the JSON value stored in `document.json`.
/// NaN and infinite numbers are written as `0`.
pub fn to_json(doc: &Document) -> Result<Value, FormatError> {
    DocumentJson::new(doc).serialize(Finite(serde_json::value::Serializer)).map_err(io_err)
}

/// Write the document (without images) as `document.json` content to `w`.
/// NaN and infinite numbers are written as `0`.
pub fn write_json(doc: &Document, w: impl Write) -> Result<(), FormatError> {
    DocumentJson::new(doc).serialize(Finite(&mut serde_json::Serializer::new(w))).map_err(io_err)
}

/// Parse `document.json` content.
pub fn from_json(text: &str) -> Result<(Document, Vec<String>), FormatError> {
    parse_json(text).map(|(doc, issues, _)| (doc, issues))
}

/// The image hashes a `document.json` lists in its `imageIndex` (`None` without one).
type ImageIndex = Option<BTreeSet<String>>;

/// The header of a `document.json` (its format version and image index), read in a pass that
/// skips over everything else without building it.
#[derive(Default)]
struct Header {
    version: Option<u64>,
    images: ImageIndex,
}

impl<'de> Deserialize<'de> for Header {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct HeaderVisitor;
        impl<'de> Visitor<'de> for HeaderVisitor {
            type Value = Header;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a Kition Design document object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Header, A::Error> {
                let mut h = Header::default();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "version" => h.version = map.next_value::<Value>()?.as_u64(),
                        "imageIndex" => {
                            h.images = map
                                .next_value::<Value>()?
                                .as_array()
                                .map(|a| a.iter().filter_map(|i| i.get("hash").and_then(Value::as_str).map(str::to_string)).collect());
                        }
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(h)
            }
        }
        d.deserialize_map(HeaderVisitor)
    }
}

/// Parse `document.json` content; also returns its [`ImageIndex`]. The header is checked first
/// (a newer file is refused before its document is read), then the document is deserialized
/// straight from the text.
fn parse_json(text: &str) -> Result<(Document, Vec<String>, ImageIndex), FormatError> {
    let corrupt = |e: serde_json::Error| FormatError::Corrupt(e.to_string());
    let header: Header = serde_json::from_str(text).map_err(corrupt)?;
    if let Some(ver) = header.version
        && ver > u64::from(VERSION)
    {
        return Err(FormatError::Newer(u32::try_from(ver).unwrap_or(u32::MAX)));
    }
    let mut doc: Document = serde_json::from_str(text).map_err(corrupt)?;
    let issues = doc.validate();
    if !issues.is_empty() {
        doc.repair();
    }
    Ok((doc, issues, header.images))
}

pub(crate) fn io_err(e: impl std::fmt::Display) -> FormatError {
    FormatError::Io(e.to_string())
}

/// Add one member to the archive.
pub(crate) fn put<W: Write + Seek>(
    z: &mut zip::ZipWriter<W>,
    name: &str,
    opts: zip::write::SimpleFileOptions,
    bytes: &[u8],
) -> Result<(), FormatError> {
    z.start_file(name, opts).map_err(io_err)?;
    z.write_all(bytes).map_err(io_err)
}

/// `files` (name, bytes; a `/` in a name makes a folder) as one zip archive: several exports
/// delivered as a single download.
pub fn zip_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Result<Vec<u8>, FormatError> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (name, bytes) in files {
            put(&mut z, name, zip::write::SimpleFileOptions::default(), bytes)?;
        }
        z.finish().map_err(io_err)?;
    }
    Ok(buf.into_inner())
}

/// How JSON members are compressed. Document JSON is very repetitive: a fast level compresses it
/// nearly as well as the default one (about 15% larger) in half the time.
pub(crate) fn json_options() -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).compression_level(Some(JSON_LEVEL))
}

/// Write a `.kdesign` archive to bytes: `doc`'s content in a new KDM state (a new document id; the
/// engine saves its own KDM state's content with [`save_bytes_with_kdm_state`]).
pub fn save_bytes(doc: &Document) -> Result<Vec<u8>, FormatError> {
    save_bytes_with_kdm_state(doc, &[])
}

/// The content entries of `doc` when no KDM state holds it: a new KDM state of it. Numbers
/// that are not finite are written as 0, as `document.json` used to write them.
fn content_of(doc: &Document) -> Result<Vec<(String, Vec<u8>)>, FormatError> {
    let mut json = Vec::new();
    write_json(doc, &mut json)?;
    let (mut clean, _) = from_json(std::str::from_utf8(&json).map_err(io_err)?)?;
    clean.images.clone_from(&doc.images);
    clean.published.clone_from(&doc.published);
    kition_design_kdm::file::content_entries(&Arc::new(clean)).map_err(io_err)
}

/// A `.kdesign` holding `kdm_state` (the entries of the document's KDM state,
/// `kition_design_kdm::file::save`) as its content; with none, `doc`'s content in a new KDM state;
/// and `doc`'s published library. No image bytes but in a package.
pub fn save_bytes_with_kdm_state(doc: &Document, kdm_state: &[(String, Vec<u8>)]) -> Result<Vec<u8>, FormatError> {
    save_with_entries(doc, kdm_state, &[])
}

/// [`save_bytes_with_kdm_state`] writing back `kept` too: the entries a file had that this build
/// does not know ([`Loaded::extra`]), byte for byte.
pub fn save_with_entries(doc: &Document, kdm_state: &[(String, Vec<u8>)], kept: &[(String, Vec<u8>)]) -> Result<Vec<u8>, FormatError> {
    save_as(doc, kdm_state, kept, false)
}

/// [`save_with_entries`], as a package when `package` says so or this process packages every file
/// ([`package_every_file`]): with the bytes `doc` holds of the images the file names. A published
/// library among `kept` (one that did not read) stays with its pictures until `doc` publishes one.
pub fn save_as(doc: &Document, kdm_state: &[(String, Vec<u8>)], kept: &[(String, Vec<u8>)], package: bool) -> Result<Vec<u8>, FormatError> {
    let made;
    let kdm_state = if kdm_state.is_empty() {
        made = content_of(doc)?;
        &made[..]
    } else {
        kdm_state
    };
    let entry = |name: &str| kdm_state.iter().find(|(n, _)| n == name).map(|(_, bytes)| bytes);
    let meta = entry(kition_design_kdm::file::META).ok_or_else(|| FormatError::Io("no meta.json to write".into()))?;
    let meta: container::Meta = serde_json::from_slice(meta).map_err(io_err)?;
    let content = entry(kition_design_kdm::file::CONTENT).ok_or_else(|| FormatError::Io("no content.json to write".into()))?.clone();
    let mut extra = match &doc.published {
        Some(lib) => library::entries(lib)?,
        None => Vec::new(),
    };
    let publishes = doc.published.is_some();
    extra.extend(kept.iter().filter(|(name, _)| !(publishes && library::is_library_entry(name)) && packed_hash(name).is_none()).cloned());
    if package || packages_every_file() {
        let named = named_assets(&content, &extra);
        extra.extend(packed(doc, named));
        for entry in kept.iter().filter(|(name, _)| !publishes && packed_hash(name).is_some()) {
            if !extra.iter().any(|(name, _)| *name == entry.0) {
                extra.push(entry.clone());
            }
        }
    }
    container::write(&container::Container { meta, content, extra }).map_err(|e| FormatError::Io(e.to_string()))
}

/// The hash a package's entry `name` (`assets/<sha256>`) says its bytes have.
fn packed_hash(name: &str) -> Option<&str> {
    name.strip_prefix(PACKED).filter(|hash| kition_design_kdm::asset::is_asset_hash(hash))
}

/// The hashes of the assets a file names: in its content and in its published library's.
fn named_assets(content: &[u8], extra: &[(String, Vec<u8>)]) -> BTreeSet<String> {
    let library = extra.iter().filter(|(name, _)| library::is_library_entry(name)).map(|(_, bytes)| bytes.as_slice());
    let mut out = BTreeSet::new();
    for json in std::iter::once(content).chain(library) {
        add_named(json, &mut out);
    }
    out
}

/// Adds the hashes of the assets `json` names to `out`; whether it read to its end.
fn add_named(json: &[u8], out: &mut BTreeSet<String>) -> bool {
    let mut reader = serde_json::Deserializer::from_slice(json);
    AssetNames(out).deserialize(&mut reader).is_ok() && reader.end().is_ok()
}

/// Takes the asset hashes among a JSON value's strings as it reads them, and keeps nothing else of
/// it: a value of any size costs no memory.
struct AssetNames<'a>(&'a mut BTreeSet<String>);

impl<'de> DeserializeSeed<'de> for AssetNames<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, reader: D) -> Result<(), D::Error> {
        reader.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for AssetNames<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<(), E> {
        self.0.extend(kition_design_kdm::asset::asset_hash_of(text).map(str::to_owned));
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        while items.next_element_seed(AssetNames(self.0))?.is_some() {}
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<(), A::Error> {
        while members.next_key::<IgnoredAny>()?.is_some() {
            members.next_value_seed(AssetNames(self.0))?;
        }
        Ok(())
    }
}

/// A package's entries of the images `named` whose bytes `doc` or the library it published holds.
fn packed(doc: &Document, named: BTreeSet<String>) -> Vec<(String, Vec<u8>)> {
    let library = doc.published.iter().flat_map(|library| &library.doc.images);
    let mut held: BTreeMap<String, &Arc<Vec<u8>>> = BTreeMap::new();
    for (key, image) in doc.images.iter().chain(library).filter(|(_, image)| !image.bytes.is_empty()) {
        // An image's key is its bytes' hash wherever this kit made it.
        let hash = if named.contains(key) { key.clone() } else { image_hash(&image.bytes) };
        held.entry(hash).or_insert(&image.bytes);
    }
    named.into_iter().filter_map(|hash| held.get(&hash).map(|bytes| (format!("{PACKED}{hash}"), bytes.to_vec()))).collect()
}

/// The images' bytes a package's entries carry, by hash: a copy whose bytes do not hash to its name
/// is a copy of nothing.
pub(crate) fn carried(entries: &[(String, Vec<u8>)]) -> MemoryBlobs {
    let copy = |(name, bytes): &(String, Vec<u8>)| {
        let hash = packed_hash(name).filter(|hash| image_hash(bytes) == *hash)?;
        Some((hash.to_owned(), Arc::from(bytes.as_slice())))
    };
    MemoryBlobs(entries.iter().filter_map(copy).collect())
}

/// The file `loaded` (as read) holding its document as it is now (`loaded.doc`, edited by
/// another program): the same document, its KDM state taking the edit as one `import` transaction
/// ([`kition_design_kdm::file::rewrite`]).
pub fn save_edited(loaded: &Loaded) -> Result<Vec<u8>, FormatError> {
    if loaded.kdm_state.is_empty() {
        return save_bytes(&loaded.doc);
    }
    let entries = kition_design_kdm::file::rewrite(&loaded.kdm_state, &Arc::new(loaded.doc.clone())).map_err(io_err)?;
    save_as(&loaded.doc, &entries, &loaded.extra, loaded.package)
}

/// Read a `.kdesign` archive from bytes. Returns the document and any repairs made.
pub fn load_bytes(bytes: &[u8]) -> Result<(Document, Vec<String>), FormatError> {
    load_with_kdm_state(bytes).map(|l| (l.doc, l.issues))
}

/// Read archive member `name`, refusing members larger than `limit` bytes.
pub(crate) fn read_member<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>, FormatError> {
    let f = z.by_name(name).map_err(|e| FormatError::Corrupt(format!("{name}: {e}")))?;
    let too_large = || FormatError::Corrupt(format!("{name} is too large"));
    if f.size() > limit {
        return Err(too_large());
    }
    let mut data = Vec::new();
    f.take(limit.saturating_add(1)).read_to_end(&mut data).map_err(|e| FormatError::Corrupt(format!("{name}: {e}")))?;
    if data.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(data)
}

/// The error a container answers, as a format error: `not-a-design`, `damaged`, or a newer
/// format.
fn container_error(e: container::ContainerError) -> FormatError {
    match e {
        container::ContainerError::TooNew { version, .. } => FormatError::Newer(version),
        other => FormatError::Corrupt(other.to_string()),
    }
}

/// Read a `.kdesign` archive with its KDM state entries. Its images read with their size, and with
/// their bytes from a package; else the bytes are the host's assets, which the editor hands over. Entries this build does
/// not know are kept ([`Loaded::extra`]).
pub fn load_with_kdm_state(bytes: &[u8]) -> Result<Loaded, FormatError> {
    let parts = container::read(bytes).map_err(container_error)?;
    let mut issues = Vec::new();
    let kdm_state = vec![
        (kition_design_kdm::file::META.to_owned(), serde_json::to_vec_pretty(&parts.meta).map_err(io_err)?),
        (kition_design_kdm::file::CONTENT.to_owned(), parts.content),
    ];
    let package = parts.extra.iter().any(|(name, _)| packed_hash(name).is_some());
    let mut doc = kition_design_kdm::file::read_content(&kdm_state, carried(&parts.extra)).map_err(|e| content_error(&e))?;
    // New ids continue after the highest one the document holds.
    doc.set_client_id(0);
    // A library that does not read is left out of the design and stays in the file, with the
    // pictures that may be its own: all but those the design alone names, and all of them when it
    // cannot be told what the library names.
    let mut library_kept = false;
    let mut of_design_alone = BTreeSet::new();
    match library::read(&parts.extra, u64::MAX) {
        Ok(lib) => doc.published = lib.map(Arc::new),
        Err(e) => {
            issues.push(format!("the published library cannot be read, and stays in the file as it is until you publish again: {e}"));
            library_kept = true;
            if package && let Some(of_library) = library::named(&parts.extra) {
                for (_, json) in &kdm_state {
                    add_named(json, &mut of_design_alone);
                }
                of_design_alone.retain(|hash| !of_library.contains(hash));
            }
        }
    }
    let stays = |name: &str| match packed_hash(name) {
        Some(hash) => library_kept && !of_design_alone.contains(hash),
        None => library_kept || !library::is_library_entry(name),
    };
    let extra = parts.extra.into_iter().filter(|(name, _)| stays(name)).collect();
    Ok(Loaded { doc, issues, kdm_state, extra, package })
}

/// A content that does not open, as a format error.
fn content_error(e: &impl std::fmt::Display) -> FormatError {
    let m = e.to_string();
    if m.starts_with("newer-version") || m.contains("newer Kition Design") { FormatError::NewerContent(m) } else { FormatError::Corrupt(m) }
}

/// The KDM state entries (`meta.json`, `content.json`) of a `.kdesign` file, read without the
/// document (`file.identity`): none for bytes that do not start like a `.kdesign` (a file the
/// engine imports). A damaged `.kdesign` is an error, never an empty KDM state.
pub fn kdm_state_entries(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, FormatError> {
    if !container::is_container(bytes) {
        return Ok(Vec::new());
    }
    match container::read(bytes) {
        Ok(parts) => Ok(vec![
            (kition_design_kdm::file::META.to_owned(), serde_json::to_vec_pretty(&parts.meta).map_err(io_err)?),
            (kition_design_kdm::file::CONTENT.to_owned(), parts.content),
        ]),
        Err(e) => Err(container_error(e)),
    }
}

/// `bytes` (a `.kdesign` file) as the file of a new document (`file.fork`): `kdm_state` (the new
/// document's `meta.json` and `content.json`) in place of the file's. Every other entry (the
/// published library, entries this build does not know) is kept as it is; of a package's images,
/// those the new file names.
pub fn replace_kdm_state(bytes: &[u8], kdm_state: &[(String, Vec<u8>)]) -> Result<Vec<u8>, FormatError> {
    let mut parts = container::read(bytes).map_err(container_error)?;
    let entry = |name: &str| kdm_state.iter().find(|(n, _)| n == name).map(|(_, bytes)| bytes);
    let meta = entry(kition_design_kdm::file::META).ok_or_else(|| FormatError::Io("no meta.json to write".into()))?;
    parts.meta = serde_json::from_slice(meta).map_err(io_err)?;
    parts.content = entry(kition_design_kdm::file::CONTENT).ok_or_else(|| FormatError::Io("no content.json to write".into()))?.clone();
    let named = named_assets(&parts.content, &parts.extra);
    parts.extra.retain(|(name, _)| packed_hash(name).is_none_or(|hash| named.contains(hash)));
    container::write(&parts).map_err(|e| FormatError::Io(e.to_string()))
}

/// Save atomically: write a staging file next to `path`, then rename over it.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_file(doc: &Document, path: &std::path::Path) -> Result<(), FormatError> {
    let bytes = save_bytes(doc)?;
    write_file_atomic(path, &bytes).map_err(|e| FormatError::Io(format!("{}: {e}", path.display())))
}

/// Write `bytes` to `path` through a staging file and one atomic rename, so a reader of `path`
/// sees either the previous file or the complete new one, never a partial write. The staging file
/// is a uniquely named sibling (`<path>.tmp-kition-design-<process id>-<counter>`) created exclusively
/// (`create_new`) and written through its own handle: a file or symlink that already exists at a
/// staging name is never truncated or followed, and separate writers (also of separate processes)
/// never share a staging file. On failure only the staging file this call created is removed, and
/// `path` is replaced only on success. The rename replaces an existing destination on every
/// platform (`std::fs::rename` uses `MoveFileEx` with `MOVEFILE_REPLACE_EXISTING` on Windows).
/// (No `sync_all` yet: nothing around here promises durability across a power cut.)
#[cfg(not(target_arch = "wasm32"))]
pub fn write_file_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static STAGING: AtomicU64 = AtomicU64::new(0);
    // Three tries at a fresh name: the counter is unique within this process, so only a leftover
    // of a dead process that now shares our process id can collide, and the next counter won't.
    for _ in 0..3 {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(".tmp-kition-design-{}-{}", std::process::id(), STAGING.fetch_add(1, Relaxed)));
        let tmp = std::path::PathBuf::from(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(e);
                }
                return match std::fs::rename(&tmp, path) {
                    Ok(()) => Ok(()),
                    // Leave nothing behind when the file can't take its place.
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no free staging name next to the file"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_file(path: &std::path::Path) -> Result<(Document, Vec<String>), FormatError> {
    let bytes = std::fs::read(path).map_err(|e| FormatError::Io(format!("{}: {e}", path.display())))?;
    load_bytes(&bytes)
}

#[cfg(test)]
mod asset_tests;
#[cfg(test)]
mod large_tests;
#[cfg(test)]
mod staging_tests;
#[cfg(test)]
mod thumbnail_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use kition_design_doc::NodeKind;
    use serde_json::json;

    fn png() -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 255]));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn roundtrip_with_images() {
        let mut d = Document::new("My file");
        let p = d.first_page().unwrap();
        let r = d.create(p, NodeKind::Rectangle, "R", 1.0, 2.0, 3.0, 4.0).unwrap();
        let (hash, w, h) = add_image(&mut d, png()).unwrap();
        assert_eq!((w, h), (3, 2));
        // The file lists the images the design uses (an unused one is not kept).
        d.get_mut(r).unwrap().fills = vec![kition_design_doc::color::Paint::image(hash.clone(), kition_design_doc::color::ImageScaleMode::Fill)];
        let bytes = save_bytes(&d).unwrap();
        let (back, issues) = load_bytes(&bytes).unwrap();
        assert!(issues.is_empty());
        assert_eq!(back.name, "My file");
        assert_eq!(back.node_count(), d.node_count());
        assert!(back.images.contains_key(&hash));
        // The file is the content: no image bytes, no `document.json`, no history.
        let z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let mut names: Vec<&str> = z.file_names().collect();
        names.sort_unstable();
        assert_eq!(names, [kition_design_kdm::file::CONTENT, kition_design_kdm::file::META, "mimetype"]);
        // A bare document JSON is not a `.kdesign`.
        let json = serde_json::to_vec(&to_json(&d).unwrap()).unwrap();
        assert!(load_bytes(&json).is_err());
    }

    /// A `.kdesign` container of `entries` after its stored `mimetype`.
    fn container_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            put(&mut z, "mimetype", stored, container::MIME.as_bytes()).unwrap();
            for (name, bytes) in entries {
                put(&mut z, name, zip::write::SimpleFileOptions::default(), bytes).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn a_file_without_its_content_is_damaged() {
        let bytes = save_bytes(&Document::new("x")).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let meta = read_member(&mut z, kition_design_kdm::file::META, u64::MAX).unwrap();
        let only_meta = container_of(&[(kition_design_kdm::file::META, meta.as_slice())]);
        assert!(matches!(load_bytes(&only_meta), Err(FormatError::Corrupt(m)) if m.contains("content")));
        // A content of a newer format is refused with what to do.
        let mut newer: Value = serde_json::from_slice(&meta).unwrap();
        newer["formatVersion"] = json!(99);
        let newer = serde_json::to_vec(&newer).unwrap();
        let content = read_member(&mut z, kition_design_kdm::file::CONTENT, u64::MAX).unwrap();
        let file = container_of(&[(kition_design_kdm::file::META, newer.as_slice()), (kition_design_kdm::file::CONTENT, content.as_slice())]);
        assert!(matches!(load_bytes(&file), Err(e) if e.to_string().contains("newer")));
    }

    /// The file is the stored `mimetype` first, `meta.json` and `content.json`; an entry this
    /// build does not know is written back byte for byte; the old layout is refused as damaged.
    #[test]
    fn the_container_keeps_unknown_entries_and_refuses_the_old_layout() {
        let bytes = save_bytes(&Document::new("x")).unwrap();
        assert!(container::is_container(&bytes));
        let mut parts = container::read(&bytes).unwrap();
        parts.extra.push(("later/notes.json".into(), b"{\"kept\":true}".to_vec()));
        let with_extra = container::write(&parts).unwrap();
        let loaded = load_with_kdm_state(&with_extra).unwrap();
        assert_eq!(loaded.extra, [("later/notes.json".to_owned(), b"{\"kept\":true}".to_vec())]);
        let again = save_with_entries(&loaded.doc, &loaded.kdm_state, &loaded.extra).unwrap();
        assert_eq!(container::read(&again).unwrap().extra, loaded.extra, "written back");
        assert_eq!(again, with_extra, "the same file again");
        let old = zip_files([("kdm/meta.json", b"{}".as_slice()), ("kdm/content.json", b"{}".as_slice())]).unwrap();
        assert!(matches!(load_bytes(&old), Err(FormatError::Corrupt(m)) if m.starts_with("damaged")));
        assert!(
            matches!(load_bytes(&zip_files([("a.txt", b"x".as_slice())]).unwrap()), Err(FormatError::Corrupt(m)) if m.starts_with("not-a-design"))
        );
    }

    #[test]
    fn non_finite_numbers_are_saved_as_zero() {
        let mut d = Document::new("NaN");
        let p = d.first_page().unwrap();
        let r = d.create(p, NodeKind::Rectangle, "R", 1.0, 2.0, 3.0, 4.0).unwrap();
        assert!(save_bytes(&d).is_ok());
        d.get_mut(r).unwrap().width = f64::NAN;
        d.get_mut(r).unwrap().opacity = f32::INFINITY;
        // Saving never fails; non-finite numbers are written as 0 and the file reopens.
        let bytes = save_bytes(&d).unwrap();
        let (back, _) = load_bytes(&bytes).unwrap();
        assert_eq!(back.node_count(), d.node_count());
        let n = back.get(r).unwrap();
        assert_eq!(n.width, 0.0);
        assert_eq!(n.opacity, 0.0);
        assert_eq!(n.height, 4.0);
        let mut out = Vec::new();
        write_json(&d, &mut out).unwrap();
        let (back, _) = from_json(std::str::from_utf8(&out).unwrap()).unwrap();
        let n = back.get(r).unwrap();
        assert_eq!(n.width, 0.0);
        assert_eq!(n.opacity, 0.0);
        assert_eq!(n.height, 4.0);
        let v = to_json(&d).unwrap();
        let (back, _) = from_json(&v.to_string()).unwrap();
        let n = back.get(r).unwrap();
        assert_eq!(n.width, 0.0);
        assert_eq!(n.opacity, 0.0);
        assert_eq!(n.height, 4.0);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(load_bytes(b"not a zip").is_err());
        assert!(load_bytes(b"{\"nope\":1}").is_err());
        assert!(matches!(from_json("{\"version\":999}"), Err(FormatError::Newer(999))));
        assert!(add_image(&mut Document::new("x"), b"zzz".to_vec()).is_err());
    }
}

#[cfg(test)]
#[path = "stored_values_tests.rs"]
mod stored_values_tests;
