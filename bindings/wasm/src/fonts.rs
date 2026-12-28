//! The fonts a design is set in that the engine has not got: those installed where the host runs, which it
//! lends (engine contract E9b), and the files the kit brings (E9c).

use std::collections::BTreeSet;

use kition_fontbook::Family;
use kition_kit::fonts::{FontFamilyEntry, FontFile, FontUse};
use kition_visual_kdm::view::{DEFAULT_FAMILY, Look};
use kition_visual_kdm::{DesignModel, Layer};
use kition_visual_scene::sheets;
use kition_visual_text::fonts::{book, want};
use serde_json::Value;

/// Headless, the host reads the kit's fonts from beside the program; in a page, the editor fetches them.
/// Either way they are asked for with `package_resources`, so there is nothing to do but to know them.
pub fn fonts_from_package() {
    book();
}

pub(crate) fn font_use(family: &str, weight: Option<u16>) -> FontUse {
    FontUse { font_family: family.to_owned(), weight, italic: Some(false) }
}

fn looks(layer: &Layer) -> impl Iterator<Item = &Look> {
    let words = layer.words.as_ref();
    words.into_iter().flat_map(|words| std::iter::once(&words.look).chain(words.ranges.iter().map(|range| &range.look)))
}

/// The families the words of the design name.
pub(crate) fn font_families(model: &DesignModel) -> Vec<FontUse> {
    let layers = model.every_layer();
    let all: BTreeSet<(String, u16)> = layers.iter().flat_map(|(_, layer)| looks(layer)).map(|look| (look.family.clone(), look.weight)).collect();
    all.into_iter().map(|(family, weight)| font_use(&family, Some(weight))).collect()
}

/// The fonts of the words a command writes, which its answer already depends on: how large the text comes
/// out. Those of the kit's own package are named by [`package_fonts`] then.
pub(crate) fn command_fonts(model: &DesignModel, params: &Value) -> Vec<FontUse> {
    let mut uses = Vec::new();
    needed_by(model, params, &mut uses);
    uses
}

fn needed_by(model: &DesignModel, params: &Value, uses: &mut Vec<FontUse>) {
    match params {
        Value::Object(fields) => {
            let given = |name: &str| fields.get(name).and_then(Value::as_str).filter(|value| !value.is_empty());
            let style = given("textStyle").map(kition_visual_model::params::bare);
            let style = style.and_then(|id| model.text_styles.iter().find(|style| style.id == id)).map(|style| &style.own);
            let of_style = |name: &str| style.and_then(|style| style.get(name));
            let family = given("fontFamily").or_else(|| of_style("fontFamily")?.as_str());
            let weight = fields.get("fontWeight").or_else(|| of_style("fontWeight")).and_then(Value::as_u64);
            let weight = weight.and_then(|weight| u16::try_from(weight).ok()).unwrap_or(400);
            if let Some(family) = family {
                uses.push(font_use(family, Some(weight)));
            }
            if let Some(text) = given("text") {
                // With a family the host has, no stand-in for it is read.
                let shipped = family.filter(|family| book().has(family) || !book().can_lend(family));
                want(text, shipped.unwrap_or(DEFAULT_FAMILY), weight);
            }
            fields.values().filter(|value| value.is_object() || value.is_array()).for_each(|value| needed_by(model, value, uses));
        }
        Value::Array(values) => values.iter().for_each(|value| needed_by(model, value, uses)),
        _ => {}
    }
}

pub(crate) fn add_fonts(files: Vec<FontFile>) -> usize {
    book().lend(files.into_iter().map(|file| (file.bytes, file.indices)).collect())
}

pub(crate) fn set_font_families(families: &[FontFamilyEntry]) {
    book().set_lendable(families.iter().map(|entry| Family { name: entry.font_family.clone(), local_names: entry.local_names.clone() }).collect());
}

/// The fonts the kit brings that the design needs and the engine has not got: laying it out finds them.
pub(crate) fn package_fonts(model: &DesignModel) -> Vec<&'static str> {
    sheets(model);
    book().wanted()
}

pub(crate) fn add_package_font(file: &str, bytes: Vec<u8>) -> usize {
    book().unpack(file, bytes)
}
