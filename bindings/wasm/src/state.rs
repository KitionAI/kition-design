//! What a host keeps of a design besides its file (engine contract 2): its KDM state, the changes
//! exchanged with other copies of it, and the object model over them. Every bundle of blobs is empty:
//! the state names the files of a design's pictures, and each copy has them from its own host.

use std::sync::Arc;

use kition_design_kdm::file::{self, Assets};
use kition_design_kdm::schema;
use kition_kit::kdm::{ActorId, KdmState, Origin, Schema};
use kition_kit::session::model::KdmStatePort;
use kition_kit::session::{KitSessionDocument, take_file};
use kition_kit::{KitCommand, KitDocument};
use serde_json::Value;

use crate::pictures::Shelf;
use crate::{Base, DesignDocument, Format};

fn check_no_blobs(blobs: &[u8]) -> Result<(), String> {
    if blobs.is_empty() { Ok(()) } else { Err("a design's changes carry no blobs; the bundle must be empty".into()) }
}

impl DesignDocument {
    pub fn doc_id(&self) -> String {
        self.session.kdm_state().doc_id().to_string()
    }

    /// Opens a design with the KDM state the host stored for it. Without `bytes` that state alone;
    /// with the file of the same design, what the file holds is taken into the state. A state that
    /// does not open, or is another design's, gives way to the file. An SVG says of itself what it holds,
    /// and the state what it does not ([`kition_design_import::native::take`]).
    pub fn open_with_kdm_state(name: &str, bytes: &[u8], snapshot: &[u8], blobs: &[u8]) -> Result<Self, String> {
        let format = Format::of(name)?;
        check_no_blobs(blobs)?;
        let stored = KdmState::load(schema(), snapshot, ActorId::random());
        if format == Format::Svg {
            return match stored {
                Ok(stored) => Self::open_svg(name, bytes, Some(stored)),
                Err(error) if bytes.is_empty() => Err(format!("the stored KDM state does not open: {error}")),
                Err(_) => Self::open_svg(name, bytes, None),
            };
        }
        let (mut kdm_state, base, assets) = if bytes.is_empty() {
            (stored.map_err(|error| format!("the stored KDM state does not open: {error}"))?, None, Assets::new())
        } else {
            let opened = file::open_file(bytes, ActorId::random())?;
            match stored {
                Ok(mut kdm_state) if kdm_state.doc_id() == opened.kdm_state.doc_id() => {
                    take_file(&mut kdm_state, &opened.kdm_state).map_err(|error| format!("damaged: {error}"))?;
                    (kdm_state, Some(opened.base), opened.assets)
                }
                _ => (opened.kdm_state, Some(opened.base), opened.assets),
            }
        };
        file::repair_once(&mut kdm_state)?;
        kdm_state.take_changed();
        Self::attach(name, kdm_state, Base::Design(base), Shelf::of(assets))
    }

    pub fn add_blobs(&mut self, bundle: &[u8]) -> Result<bool, String> {
        check_no_blobs(bundle).map(|()| false)
    }
}

impl KdmStatePort for DesignDocument {
    fn model_schema(&self) -> Arc<Schema> {
        schema()
    }

    fn model_export(&mut self, since: &[u8]) -> Result<Vec<u8>, String> {
        kition_kit::session::__export_changes(self, since)
    }

    fn model_import(&mut self, bytes: &[u8]) -> Result<(), String> {
        KitSessionDocument::import_changes(self, bytes).map(|_| ())
    }

    fn model_command(&mut self, command: &str, params: Value, origin: &Origin) -> Result<Value, String> {
        self.execute_as(command, params, origin)
    }

    fn model_commands(&self) -> Vec<KitCommand> {
        self.commands()
    }

    fn model_open_kdm_state(name: &str, snapshot: &[u8], blobs: &[u8]) -> Result<Self, String> {
        Self::open_with_kdm_state(name, &[], snapshot, blobs)
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use kition_kit::wasm_bindgen::prelude::*;

    use crate::__kition_kit_export::WebDocument;
    use crate::DesignDocument;

    fn error(message: String) -> JsError {
        JsError::new(&message)
    }

    #[wasm_bindgen(js_class = "DesignDocument", wasm_bindgen = kition_kit::wasm_bindgen)]
    impl WebDocument {
        /// `fileUnchanged` says that the file is as it was when the KDM state was stored; a design's
        /// state holds nothing its file does not, so it makes no difference.
        #[wasm_bindgen(js_name = openWithKdmState)]
        pub fn open_with_kdm_state(
            name: &str,
            bytes: &[u8],
            snapshot: &[u8],
            blobs: &[u8],
            file_unchanged: Option<bool>,
        ) -> Result<WebDocument, JsError> {
            let _ = file_unchanged;
            DesignDocument::open_with_kdm_state(name, bytes, snapshot, blobs).map(WebDocument).map_err(error)
        }

        #[wasm_bindgen(getter, js_name = hasKdmState)]
        pub fn has_kdm_state(&self) -> bool {
            true
        }

        #[wasm_bindgen(getter, js_name = docId)]
        pub fn doc_id(&self) -> String {
            self.0.doc_id()
        }

        pub fn blobs(&self) -> Vec<u8> {
            Vec::new()
        }

        #[wasm_bindgen(js_name = blobsSince)]
        pub fn blobs_since(&self, _since: &[u8]) -> Vec<u8> {
            Vec::new()
        }

        #[wasm_bindgen(js_name = addBlobs)]
        pub fn add_blobs(&mut self, bytes: &[u8]) -> Result<bool, JsError> {
            self.0.add_blobs(bytes).map_err(error)
        }
    }
}
