//! What `kition-design` tells its host about its files.

use std::sync::Arc;

use kition_design_kdm::file;
use kition_design_kit::DesignDocument;
use kition_headless::{EmbeddedKdmState, FileIdentity, Headless, KitInfo};
use kition_kit::kdm::Schema;
use kition_kit_server::{ErrorReason, RpcError};

/// The kit's manifest, and the fonts it brings.
pub const MANIFEST: &str = include_str!("../../../kit.json");
pub const RESOURCES: &str = include_str!("../../../resources.lock.json");

/// Where a `.kdesign` file keeps its design's KDM state (`file.identity`, `file.fork`): it is the
/// file's content. An SVG holds none.
pub struct DesignFiles;

fn unsupported(error: impl std::fmt::Display) -> RpcError {
    RpcError::kit_detail(ErrorReason::UnsupportedFormat, error.to_string())
}

impl EmbeddedKdmState for DesignFiles {
    fn schema(&self) -> Arc<Schema> {
        kition_design_kdm::schema()
    }

    fn kdm_state(&self, bytes: &[u8]) -> Result<Option<Vec<u8>>, RpcError> {
        if kition_design_kit::is_svg(bytes) {
            return Ok(None);
        }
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
    kition_design_kit::fonts_from_package();
    KitInfo::from_manifest(MANIFEST, kition_design_kit::SANDBOXED, kition_design_kit::EDITOR_STATE)?.with_resources(RESOURCES)
}

/// The kit, serving designs, their object model and their identity.
pub fn backend(kit: KitInfo) -> Headless<DesignDocument> {
    Headless::with_kdm_state_port(kit).with_file_identity(FileIdentity::Embedded(Arc::new(DesignFiles)))
}
