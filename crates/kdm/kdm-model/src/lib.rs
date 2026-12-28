//! The Visual kit's document on the Kit Data Model: schema `kit.visual` 1 (`model/schema.json`).
//!
//! A design is one `Visual` object (fixed id [`root_id`]) with pages, and the colors and text styles of
//! a brand. A page holds layers from back to front; a frame or a group holds layers of its own. A page
//! can be another size of another page (`source`): each of its layers then names the layer it came from,
//! and every field it leaves out is as it is there.
//!
//! - [`view`]: the design as Rust values ([`Design`]), with what is left out filled in.
//! - [`validate`]: the rules every design keeps, and the repair of one that does not.
//! - [`file`]: the `.kvisual` file as the document's content.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use kition_kit::kdm::{ActorId, DocId, KdmError, KdmState, ObjectId, Origin, Schema, Tx};
use kition_kit::session::{BlobSink, BlobSource, Damage, KitModel, Result};
use serde_json::{Map, Value, json};

pub mod file;
pub mod validate;
pub mod view;

pub use view::{Design, DesignModel, Kind, Layer, Page, Point, Size, Swatch, TextStyle};

/// The kit id the schema names.
pub const KIT: &str = "kit.visual";

/// The names of the schema's types.
pub mod types {
    pub const VISUAL: &str = "Visual";
    pub const PAGE: &str = "Page";
    pub const LAYER: &str = "Layer";
    pub const SWATCH: &str = "Swatch";
    pub const TEXT_STYLE: &str = "TextStyle";
}

/// The smallest and the largest side of a page, and the largest a layer or a distance is, in points.
pub const MIN_SIDE: f64 = 1.0;
pub const MAX_SIDE: f64 = 20_000.0;
pub const MAX_DISTANCE: f64 = 200_000.0;
/// How deep layers lie in each other, how many a design has, and how many pages.
pub const MAX_DEPTH: usize = 32;
pub const MAX_LAYERS: usize = 20_000;
pub const MAX_PAGES: usize = 500;

const SCHEMA: &str = include_str!("../model/schema.json");

/// The `Visual` object's id: one per document, so every reader finds it without an index.
pub fn root_id() -> ObjectId {
    ObjectId::from_string("visual")
}

/// The id of the page a new design has, and of the one repair adds to a design without any.
pub fn first_page_id() -> ObjectId {
    ObjectId::from_string("page")
}

/// The kit's schema.
pub fn schema() -> Arc<Schema> {
    static PARSED: OnceLock<Arc<Schema>> = OnceLock::new();
    PARSED
        .get_or_init(|| {
            #[allow(clippy::expect_used)]
            Arc::new(Schema::parse(SCHEMA).expect("model/schema.json is a fixed, tested file"))
        })
        .clone()
}

/// The schema file's text, as the package ships it.
pub fn schema_json() -> &'static str {
    SCHEMA
}

/// The members of a JSON object, for [`Tx::create`].
pub fn fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

/// What a page is made with: white, and nothing on it.
pub fn page_fields(name: &str, width: f64, height: f64) -> Map<String, Value> {
    fields(json!({ "name": name, "size": { "width": width, "height": height }, "fill": { "color": { "rgb": "#FFFFFF" } } }))
}

/// A new design called `name` with one empty page, written in the creating commit (not an undo step).
pub fn create_kdm_state(name: &str, width: f64, height: f64, actor: ActorId, origin: &Origin) -> Result<KdmState> {
    let side = |side: f64| if side.is_finite() { side.clamp(MIN_SIDE, MAX_SIDE) } else { 1080.0 };
    let (kdm_state, ()) = KdmState::create_with(schema(), DocId::new(), actor, origin, |tx| {
        tx.create_with_id(types::VISUAL, &root_id(), fields(json!({ "name": name })))?;
        tx.create_with_id(types::PAGE, &first_page_id(), page_fields("Page 1", side(width), side(height)))?;
        tx.list_insert(&root_id(), "pages", 0, &first_page_id())
    })?;
    Ok(kdm_state)
}

impl KitModel for DesignModel {
    fn schema() -> Arc<Schema> {
        schema()
    }

    fn load(kdm_state: &KdmState, _blobs: &dyn BlobSource) -> Result<Self> {
        Ok(Self::read(kdm_state))
    }

    /// A page of another size follows its source, so a change anywhere may show on several pages: the
    /// view is small and is read as a whole.
    fn apply(&mut self, kdm_state: &KdmState, changed: &BTreeSet<ObjectId>, _blobs: &dyn BlobSource) -> Result<Damage> {
        if changed.is_empty() {
            return Ok(Damage::None);
        }
        *self = Self::read(kdm_state);
        Ok(Damage::Full)
    }

    fn validate(tx: &mut Tx<'_>, _changed: &BTreeSet<ObjectId>) -> Result<bool> {
        validate::repair(tx)
    }

    /// Opens a `.kvisual` file: the KDM state, repaired once. The pictures it carries go to `blobs`.
    fn import(_name: &str, bytes: &[u8], blobs: &mut dyn BlobSink, actor: ActorId) -> Result<KdmState> {
        let opened = file::open_file(bytes, actor)?;
        for bytes in opened.assets.values() {
            blobs.put(bytes, "application/octet-stream");
        }
        Ok(opened.kdm_state)
    }

    /// The file with the pictures of its layers that `blobs` holds.
    fn export(&self, kdm_state: &KdmState, _name: &str, blobs: &dyn BlobSource) -> Result<Vec<u8>> {
        let held = |hash: String| blobs.get(&hash).map(|bytes| (hash, Arc::new(bytes.to_vec())));
        let assets = file::named_assets(kdm_state)?.into_iter().filter_map(held).collect();
        file::save_package(kdm_state, None, &assets).map(|saved| saved.bytes)
    }
}

/// Runs `work` on the transaction and keeps what it refused.
pub(crate) fn engine_error(error: impl std::fmt::Display) -> KdmError {
    KdmError::Engine(error.to_string())
}
