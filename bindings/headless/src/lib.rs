//! What `kition-visual` tells its host about a `.kvisual` file.

use std::sync::Arc;

use kition_headless::{EmbeddedKdmState, FileIdentity, Headless, KitInfo};
use kition_kit::kdm::Schema;
use kition_kit_server::{ErrorReason, RpcError};
use kition_visual_kdm::file;
use kition_visual_kit::VisualDocument;

/// The kit's manifest, and the fonts it brings.
pub const MANIFEST: &str = include_str!("../../../kit.json");
pub const RESOURCES: &str = include_str!("../../../resources.lock.json");

/// Where a `.kvisual` file keeps its design's KDM state (`file.identity`, `file.fork`): it is the
/// file's content.
pub struct VisualFiles;

fn unsupported(error: impl std::fmt::Display) -> RpcError {
    RpcError::kit_detail(ErrorReason::UnsupportedFormat, error.to_string())
}

impl EmbeddedKdmState for VisualFiles {
    fn schema(&self) -> Arc<Schema> {
        kition_visual_kdm::schema()
    }

    fn kdm_state(&self, bytes: &[u8]) -> Result<Option<Vec<u8>>, RpcError> {
        file::embedded_kdm_state(bytes).map_err(unsupported)
    }

    fn replace(&self, bytes: &[u8], snapshot: &[u8]) -> Result<Vec<u8>, RpcError> {
        file::replace_kdm_state(bytes, snapshot).map_err(unsupported)
    }
}

/// The kit as `kit.json` declares it, with its fonts.
///
/// # Errors
///
/// When the manifest cannot be read, which a test of this repository rules out.
pub fn info() -> Result<KitInfo, String> {
    kition_visual_kit::fonts_from_package();
    KitInfo::from_manifest(MANIFEST, kition_visual_kit::SANDBOXED, kition_visual_kit::EDITOR_STATE)?.with_resources(RESOURCES)
}

/// The kit, serving designs, their object model and their identity.
pub fn backend(kit: KitInfo) -> Headless<VisualDocument> {
    Headless::with_kdm_state_port(kit).with_file_identity(FileIdentity::Embedded(Arc::new(VisualFiles)))
}
