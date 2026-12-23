//! References to assets the host keeps (the kit asset standard; Kit UI protocol section 7k,
//! `asset.put` and `asset.get`): an image's bytes are named by kition-kdm's shared asset reference
//! (`KitModel` M30, [`AssetRef`]: `{"asset":"kition-asset:<sha256>","mime":…,"size":<bytes>}`) in
//! the `Image` object's `asset` field, beside its `pixelWidth` and `pixelHeight`, never held in the
//! KDM state. The bytes are the host's (the workspace's `.kition/objects/` on the person's machine,
//! the object store on Kition One); the editor reads the ones the design shows through the host
//! and hands them to the engine, which keeps them by hash for this session only (the session's
//! blob store). A change, a `.kdesign` file and a published library carry references; only a package
//! (`kition_design_format::package_every_file`) carries the bytes beside them.

pub use kition_kit::kdm::asset::{AssetRef, asset_hash_of, asset_ref, is_asset_hash};

/// The MIME type of image bytes whose type is not known (an image read without its bytes).
pub const UNKNOWN_MIME: &str = "application/octet-stream";

/// The MIME type of image bytes, by their first bytes ([`UNKNOWN_MIME`] when unknown).
pub fn image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        "video/webm"
    } else if bytes.get(4..8) == Some(b"ftyp") {
        if bytes.get(8..12) == Some(b"qt  ") { "video/quicktime" } else { "video/mp4" }
    } else if bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        "image/svg+xml"
    } else {
        UNKNOWN_MIME
    }
}

/// The asset reference of an image: of its bytes when the engine holds them (their SHA-256, the
/// MIME type their first bytes show, their size); else, when the image's key is a SHA-256 (the key
/// the engine gives an image of known bytes), the reference to that asset with an unknown type;
/// else none.
pub fn image_asset(key: &str, bytes: &[u8]) -> Option<AssetRef> {
    if !bytes.is_empty() {
        return Some(AssetRef::of_bytes(bytes, image_mime(bytes)));
    }
    is_asset_hash(key).then(|| AssetRef::new(key, UNKNOWN_MIME))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn references_name_a_lower_case_sha256() {
        assert_eq!(asset_hash_of(&asset_ref(HASH)), Some(HASH));
        assert_eq!(asset_hash_of("kition-asset:abc"), None);
        assert_eq!(asset_hash_of(&format!("kition-asset:{}", HASH.to_uppercase())), None);
        assert_eq!(asset_hash_of(HASH), None, "a bare hash is not a reference");
    }

    #[test]
    fn an_image_names_its_bytes_by_the_shared_reference() {
        let png = b"\x89PNG\r\n";
        let asset = image_asset("any-key", png).unwrap();
        assert_eq!(asset.mime, "image/png");
        assert_eq!(asset.size, Some(png.len() as u64));
        assert!(kition_kit::kdm::asset::is_asset_ref_value(&serde_json::to_value(&asset).unwrap()));
        assert_eq!(image_asset(HASH, &[]), Some(AssetRef::new(HASH, UNKNOWN_MIME)));
        assert_eq!(image_asset("not-a-hash", &[]), None);
    }
}
