//! References to assets the host keeps (the kit asset standard; Kit UI protocol section 7k,
//! `asset.put` and `asset.get`): an image's bytes are named `kition-asset:<sha256>` in the replica
//! (`Image.asset`, with its `mime` and pixel `size`), never held in it. The bytes are the host's
//! (the workspace's `.kition/objects/` on the person's machine, the object store on Kition One);
//! the editor reads the ones the design shows through the host and hands them to the engine, which
//! keeps them by hash for this session only (the session's blob store). A change, a `.kdesign`
//! file and a published library carry references, never bytes.

/// The prefix of a reference to an asset the host keeps.
pub const ASSET_REF_PREFIX: &str = "kition-asset:";

/// Whether `hash` is a SHA-256 as the host names assets: 64 lower-case hexadecimal characters.
pub fn is_asset_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The reference that names the asset `hash`: `kition-asset:<hash>`.
pub fn asset_ref(hash: &str) -> String {
    format!("{ASSET_REF_PREFIX}{hash}")
}

/// The hash a reference names, when it names one.
pub fn asset_hash_of(reference: &str) -> Option<&str> {
    reference.strip_prefix(ASSET_REF_PREFIX).filter(|hash| is_asset_hash(hash))
}

/// The MIME type of image bytes, by their first bytes (`application/octet-stream` when unknown).
pub fn image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else if bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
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
}
