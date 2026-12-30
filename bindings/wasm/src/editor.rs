//! What the page's editor asks of a design beside the commands: each layer of a page as SVG, with where it
//! lies, so that it draws only what changed, and the files of its pictures.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};

use kition_design_kdm::types;
use kition_design_model::compose;
use kition_design_model::params::{bare, named};
use kition_design_scene::svg::{only_lays_out, page_parts, words_top};
use kition_design_scene::{Behind, Letters, Options, Pictures, sheet};
use serde_json::{Map, Value, json};

use crate::DesignDocument;

fn print(svg: &str) -> String {
    let mut hasher = DefaultHasher::new();
    svg.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

impl DesignDocument {
    /// A page for the editor to show: `{size, background, order, layers, frames, plain}`. `layers` has the SVG of each
    /// layer on the page, by its id, whose print is not the one in `known` (`{id: print}`), as `{print, svg}`;
    /// `order` is all of them from back to front, and `frames` where every layer lies on the page, those in
    /// frames and groups too: `{id: [a, b, c, d, x, y, width, height]}`, a matrix and a size. `plain` names the
    /// rows and columns of which nothing is seen but the layers in them.
    pub fn page_view(&self, page: &str, known: &Value) -> Result<Value, String> {
        let page = self.model().page(&bare(page)).ok_or_else(|| format!("not-found: there is no page {page}"))?;
        let sheet = sheet(page);
        let options =
            Options { pictures: Pictures::Named, blobs: &self.shelf, marks: true, behind: Behind::Page, letters: Letters::Outlines, hole: false };
        let (background, parts) = page_parts(&sheet, &options);
        let (mut layers, mut order) = (Map::new(), Vec::new());
        for (id, svg) in parts {
            let (id, print) = (named(types::LAYER, &kition_kit::kdm::ObjectId::from_string(&id)), print(&svg));
            if known.get(&id).and_then(Value::as_str) != Some(print.as_str()) {
                layers.insert(id.clone(), json!({ "print": print, "svg": svg }));
            }
            order.push(id);
        }
        let (mut frames, mut plain) = (Map::new(), Vec::new());
        for (placed, spot) in sheet.every() {
            let place = json!([spot.cos, spot.sin, -spot.sin, spot.cos, spot.x, spot.y, placed.size.width, placed.size.height]);
            let id = named(types::LAYER, &placed.layer.id);
            if only_lays_out(placed.layer) {
                plain.push(id.clone());
            }
            frames.insert(id, place);
        }
        let size = json!({ "width": page.size.width, "height": page.size.height });
        Ok(json!({ "size": size, "background": background, "order": order, "layers": layers, "frames": frames, "plain": plain }))
    }

    /// What a page is made of, for the editor to offer other designs for it; `wanted`: with these texts, by the ids of
    /// their layers ([`compose::told`]).
    pub fn page_made(&self, page: &str, wanted: &Value) -> Result<Value, String> {
        let page = self.model().page(&bare(page)).ok_or_else(|| format!("not-found: there is no page {page}"))?;
        Ok(compose::told(self.model(), &self.left, page, wanted.as_object().unwrap_or(&Map::new())))
    }

    /// Where the letters of a text lie in its box, for a caret and a selection: `{top, lines: [{start, end, left,
    /// top, height, stops}]}`, characters counted from 0 and `stops` from the left of the words.
    pub fn text_lines(&self, id: &str) -> Result<Value, String> {
        let id = bare(id);
        let (page, _) = self.model().layer(&id).ok_or_else(|| format!("not-found: there is no layer {}", id.as_str()))?;
        let sheet = sheet(page);
        let every = sheet.every();
        let placed = every.iter().map(|(placed, _)| *placed).find(|placed| placed.layer.id == id);
        let (Some(placed), Some(laid)) = (placed, placed.and_then(|placed| placed.words.as_ref())) else {
            return Err(crate::invalid(format!("layer:{} is no text", id.as_str())));
        };
        let line = |line: &kition_design_text::Line| json!({ "start": line.start, "end": line.end, "left": line.left, "top": line.top, "height": line.height, "width": line.width, "stops": line.stops });
        Ok(json!({ "top": words_top(placed), "lines": laid.lines.iter().map(line).collect::<Vec<_>>() }))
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
        #[wasm_bindgen(js_name = pageView)]
        pub fn page_view(&self, page: &str, known: &str) -> Result<String, JsError> {
            let known = serde_json::from_str(known).unwrap_or_default();
            self.0.page_view(page, &known).map(|view| view.to_string()).map_err(error)
        }

        #[wasm_bindgen(js_name = pageMade)]
        pub fn page_made(&self, page: &str, wanted: &str) -> Result<String, JsError> {
            let wanted = serde_json::from_str(wanted).unwrap_or_default();
            self.0.page_made(page, &wanted).map(|made| made.to_string()).map_err(error)
        }

        #[wasm_bindgen(js_name = textLines)]
        pub fn text_lines(&self, id: &str) -> Result<String, JsError> {
            self.0.text_lines(id).map(|lines| lines.to_string()).map_err(error)
        }

        #[wasm_bindgen(js_name = heldAssets)]
        pub fn held_assets(&self) -> String {
            self.0.held_assets().to_string()
        }

        #[wasm_bindgen(js_name = assetBytes)]
        pub fn asset_bytes(&self, reference: &str) -> Vec<u8> {
            self.0.asset_bytes(reference)
        }

        #[wasm_bindgen(js_name = missingAssets)]
        pub fn missing_assets(&self) -> String {
            self.0.missing_assets().to_string()
        }

        #[wasm_bindgen(js_name = giveAsset)]
        pub fn give_asset(&mut self, reference: &str, bytes: &[u8]) -> Result<(), JsError> {
            DesignDocument::give_asset(&mut self.0, reference, bytes).map_err(error)
        }
    }
}
