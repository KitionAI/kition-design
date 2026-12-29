//! The files of a design's pictures. The design names them by their hash; the bytes are here: from the
//! design's own file, from a command, or handed over by the page, which has them from its host. What is
//! held of them is no part of the design's state, so none of this is an edit or a step to undo.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kition_design_kdm::file::{Assets, MAX_FILE, MAX_FILES};
use kition_design_kdm::{Layer, Size, types};
use kition_design_model::params::named;
use kition_design_scene::{Drawing, Picture};
use kition_kit::kdm::asset::{AssetRef, asset_hash_of, asset_ref, sha256_hex};
use kition_kit::session::BlobSource;
use serde_json::{Value, json};

use crate::{DesignDocument, invalid};

/// The files a picture is read from.
pub const PICTURE_FILES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];

/// The most pixels a picture has: it is decoded whole to be drawn.
const MOST_PIXELS: f64 = 120_000_000.0;

#[derive(Clone)]
struct File {
    bytes: Arc<[u8]>,
    /// Whether the design's file carries it: it came from there or with a command. One that a host keeps
    /// is not in there, and only such a one can be asked for again.
    carried: bool,
}

/// The files that are held, by the SHA-256 of their bytes. An undo may bring a deleted picture back, so
/// its file stays until the design is closed; a save writes only those the design names.
#[derive(Clone, Default)]
pub(crate) struct Shelf {
    files: BTreeMap<String, File>,
}

impl BlobSource for Shelf {
    fn get(&self, hash: &str) -> Option<Arc<[u8]>> {
        self.files.get(hash).map(|file| file.bytes.clone())
    }
}

impl Shelf {
    /// The files that came with the design's file, however large they are.
    pub(crate) fn of(assets: Assets) -> Self {
        let file = |bytes: Arc<Vec<u8>>| File { bytes: Arc::from(bytes.as_slice()), carried: true };
        Self { files: assets.into_iter().map(|(hash, bytes)| (hash, file(bytes))).collect() }
    }

    /// Puts a file there; once the design's file carries it, it stays so. Answers whether it is new here.
    fn put(&mut self, hash: &str, bytes: &[u8], carried: bool) -> bool {
        let is_new = !self.files.contains_key(hash);
        self.files.entry(hash.to_owned()).or_insert_with(|| File { bytes: Arc::from(bytes), carried }).carried |= carried;
        is_new
    }

    pub(crate) fn forget(&mut self, asset: &AssetRef) {
        if let Some(hash) = asset.hash() {
            self.files.remove(hash);
        }
    }

    /// The files the design's file is to carry.
    pub(crate) fn carried(&self) -> Assets {
        self.files.iter().filter(|(_, file)| file.carried).map(|(hash, file)| (hash.clone(), Arc::new(file.bytes.to_vec()))).collect()
    }

    /// The design was read again from its file, whose shelf is `fresh`: takes in what that file carries.
    pub(crate) fn read_again(&mut self, fresh: &Self) {
        for (hash, file) in fresh.files.iter().filter(|(_, file)| file.carried) {
            self.files.entry(hash.clone()).or_insert_with(|| file.clone()).carried = true;
        }
    }

    fn check_room(&self, hash: &str, size: u64) -> Result<(), String> {
        if size > MAX_FILE {
            return Err(invalid(format!("the picture has {} MB, and {} MB is the most: save it smaller", size >> 20, MAX_FILE >> 20)));
        }
        let held: u64 = self.files.iter().filter(|(own, _)| *own != hash).map(|(_, file)| file.bytes.len() as u64).sum();
        if held + size > MAX_FILES {
            return Err(invalid(format!("the pictures of the design would have more than {} MB together", MAX_FILES >> 20)));
        }
        Ok(())
    }
}

/// A picture a command puts in the design.
pub(crate) struct Taken {
    pub asset: AssetRef,
    /// As it is seen, in pixels.
    pub size: Size,
    /// It was not held before.
    pub is_new: bool,
}

/// Reads what is in a picture file, and makes sure that it can be drawn: a file that only starts like a
/// picture is refused here, not found out in the export.
fn read(bytes: &[u8]) -> Result<Picture, String> {
    let kinds = || "unsupported-format: the file is no picture this kit reads: PNG, JPEG, WebP or GIF".to_owned();
    let picture = Picture::read(bytes).ok_or_else(kinds)?;
    if f64::from(picture.width) * f64::from(picture.height) > MOST_PIXELS {
        return Err(invalid(format!("the picture has {} × {} pixels, more than 120 million: save it smaller", picture.width, picture.height)));
    }
    if !Drawing::draws(bytes, picture.mime) {
        return Err(
            "unsupported-format: the picture is damaged, or of a kind that is not read, such as a JPEG in CMYK: save it again as PNG".to_owned()
        );
    }
    Ok(picture)
}

impl DesignDocument {
    /// The picture that `path`, `data` or `asset` names; none when a command gives none of them.
    pub(crate) fn take_picture(&mut self, params: &Value) -> Result<Option<Taken>, String> {
        let given = |key: &str| params.get(key).filter(|value| !value.is_null());
        let text = |key: &str| given(key).map(|value| value.as_str().ok_or_else(|| invalid(format!("`{key}` must be a string")))).transpose();
        if given("mimeType").is_some() && given("data").is_none() {
            return Err(invalid("`mimeType` goes with `data`"));
        }
        let (name, bytes, carried) = match (text("path")?, text("data")?, given("asset")) {
            (None, None, None) => return Ok(None),
            (Some(path), None, None) => {
                self.shelf.check_room("", kition_kit::host::size(path)?)?;
                let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
                (Some(name), kition_kit::host::read(path)?, true)
            }
            (None, Some(data), None) => (None, STANDARD.decode(data).map_err(|error| invalid(format!("`data` is not base64: {error}")))?, true),
            (None, None, Some(asset)) => return self.held(asset).map(Some),
            _ => return Err(invalid("give the picture as one of `path`, `data` and `asset`")),
        };
        let picture = read(&bytes)?;
        let mut asset = AssetRef::of_bytes(&bytes, picture.mime);
        if let Some(name) = name {
            asset = asset.with_name(&name);
        }
        let hash = asset.hash().unwrap_or_default().to_owned();
        self.shelf.check_room(&hash, bytes.len() as u64)?;
        let is_new = self.shelf.put(&hash, &bytes, carried);
        Ok(Some(Taken { asset, size: picture.size(), is_new }))
    }

    /// Keeps the file of a picture another file held; the inner error says why it cannot be drawn.
    pub(crate) fn keep_picture(&mut self, bytes: &[u8]) -> Result<Result<AssetRef, String>, String> {
        let picture = match read(bytes) {
            Ok(picture) => picture,
            Err(error) => return Ok(Err(error)),
        };
        let asset = AssetRef::of_bytes(bytes, picture.mime);
        let hash = asset.hash().unwrap_or_default().to_owned();
        self.shelf.check_room(&hash, bytes.len() as u64)?;
        self.shelf.put(&hash, bytes, true);
        Ok(Ok(asset))
    }

    /// A picture the host keeps, by its reference; the page has handed its bytes over before.
    fn held(&self, asset: &Value) -> Result<Taken, String> {
        const KNOWN: [&str; 4] = ["asset", "mime", "name", "size"];
        if let Some(other) = asset.as_object().and_then(|asset| asset.keys().find(|key| !KNOWN.contains(&key.as_str()))) {
            return Err(invalid(format!("`asset.{other}` is not known here: {} are", KNOWN.join(", "))));
        }
        let wrong = || invalid("`asset` is what the host answered for the file it keeps: { asset: \"kition-asset:…\", mime, name?, size? }");
        let asset: AssetRef = serde_json::from_value(asset.clone()).ok().filter(AssetRef::is_valid).ok_or_else(wrong)?;
        let bytes = asset.hash().and_then(|hash| self.shelf.get(hash));
        let bytes = bytes.ok_or("unavailable: the bytes of `asset` are not here yet: give the file as `path` or as `data`")?;
        let picture = read(&bytes)?;
        let asset = asset.with_size(bytes.len() as u64);
        Ok(Taken { asset, size: picture.size(), is_new: false })
    }

    /// The pictures the design names, each once.
    fn assets(&self) -> Vec<&AssetRef> {
        let mut seen = BTreeSet::new();
        let all = self.model().every_layer().into_iter().filter_map(|(_, layer)| layer.asset.as_ref());
        all.filter(|asset| seen.insert(asset.asset.as_str())).collect()
    }

    fn is_here(&self, asset: &AssetRef) -> bool {
        asset.hash().is_some_and(|hash| self.shelf.files.contains_key(hash))
    }

    /// The layers whose picture is not here.
    pub(crate) fn layers_without_picture(&self) -> Vec<String> {
        let lacks = |layer: &Layer| layer.asset.as_ref().is_some_and(|asset| !self.is_here(asset));
        self.model().every_layer().into_iter().filter(|(_, layer)| lacks(layer)).map(|(_, layer)| named(types::LAYER, &layer.id)).collect()
    }

    /// The files of the design's pictures that are here: `[{ref, mime, name?}]`, for a page to have its
    /// host keep them.
    pub fn held_assets(&self) -> Value {
        let told = |asset: &AssetRef| {
            let mut told = json!({ "ref": asset.asset, "mime": asset.mime });
            if let (Some(name), Some(told)) = (&asset.name, told.as_object_mut()) {
                told.insert("name".into(), json!(name));
            }
            told
        };
        self.assets().into_iter().filter(|asset| self.is_here(asset)).map(told).collect()
    }

    /// The bytes of a file, by its reference; empty when it is not here.
    pub fn asset_bytes(&self, reference: &str) -> Vec<u8> {
        asset_hash_of(reference).and_then(|hash| self.shelf.get(hash)).map(|bytes| bytes.to_vec()).unwrap_or_default()
    }

    /// The references of the files the design's pictures name and that are not here.
    pub fn missing_assets(&self) -> Value {
        self.assets().into_iter().filter(|asset| !self.is_here(asset)).map(|asset| json!(asset.asset)).collect()
    }

    /// Takes the bytes of a file the host keeps, whether or not the design names it yet. Refused when they
    /// are not the bytes the reference names, or are no picture.
    pub fn give_asset(&mut self, reference: &str, bytes: &[u8]) -> Result<(), String> {
        let hash = asset_hash_of(reference)
            .ok_or_else(|| invalid(format!("{reference:?} names no file the host keeps, which is `kition-asset:` and 64 digits and letters")))?;
        let own = sha256_hex(bytes);
        if own != hash {
            return Err(invalid(format!("the bytes are not those of {reference}: they are those of {}", asset_ref(&own))));
        }
        let is_named = self.assets().iter().any(|asset| asset.hash() == Some(hash));
        if !is_named {
            self.shelf.check_room(hash, bytes.len() as u64)?;
            read(bytes)?;
        }
        if self.shelf.put(hash, bytes, false) {
            // The same design looks different now.
            *self.shown.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
        Ok(())
    }
}
