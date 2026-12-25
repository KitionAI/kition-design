//! The fonts that are files of the kit's package in a page (Kition platform E9c,
//! [`kition_design_text::package`]): which of them the design's text needs, asked for before
//! anything is measured with them. A text that sizes itself keeps its measured box in the file, so
//! a command's text, and a file whose reader measures text, are looked through first. Natively every
//! font is compiled in, and all of this answers nothing.

use std::borrow::Cow;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use kition_design_doc::{Document, NodeKind, VariableValue};
use kition_design_text::package;
use serde_json::Value;

use crate::DesignDocument;

/// Every text the design stores: its text layers (the copies of library components too) with the
/// families they name, and the strings its variables hold.
fn texts(doc: &Document) -> impl Iterator<Item = &str> {
    let layers = doc.nodes().filter_map(|node| if let NodeKind::Text(text) = &node.kind { Some(text) } else { None });
    let layers = layers.flat_map(|text| {
        let families = text.runs.iter().map(|run| run.style.font_family.as_str()).chain([text.style.font_family.as_str()]);
        families.chain([text.characters.as_str()])
    });
    let strings = doc.variables.variables.iter().flat_map(|variable| variable.values.values());
    layers.chain(strings.filter_map(|value| if let VariableValue::String(text) = value { Some(text.as_str()) } else { None }))
}

/// Every string in a command's parameters.
fn strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(fields) => fields.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

/// Whether `command` brings in text that its parameters do not show: layers of a library file or of
/// another app's clipboard, an earlier version of the design, what a plugin's or a widget's program
/// writes.
fn brings_hidden_text(command: &str, params: &Value) -> bool {
    match command {
        "edit.pasteDesignLayers" | "version.restore" | "version.preview" | "plugin.run" | "plugin.event" | "plugin.wasm" => true,
        "library.place" | "library.import" | "library.importVariable" | "library.setVariableMode" => true,
        "library.swap" | "library.swapAt" | "library.acceptUpdates" => true,
        "edit.paste" | "edit.pasteReplace" | "edit.pasteOver" => {
            params.get("html").and_then(Value::as_str).is_some_and(|html| html.contains(kition_design_engine::cmd::edit::CLIP_OPEN))
        }
        _ => command.starts_with("widget.") && command != "widget.list",
    }
}

/// Asks for what reading the file `name` measures its text with: an SVG's text is placed by its
/// width; a `.fig`, `.sketch` or REST file has instances laid out again, and its text is not
/// looked through before that. A design keeps the boxes in the file, and a picture has no text.
/// Answers the families that have not come.
fn want_for_file(name: &str, bytes: &[u8]) -> Vec<&'static str> {
    match crate::extension(name).as_str() {
        "svg" if !bytes.starts_with(&[0x1f, 0x8b]) => package::want_for([svg_text(bytes).as_ref()]),
        "svg" | "fig" | "sketch" | "json" => package::want_all(),
        _ => Vec::new(),
    }
}

/// An SVG's source with its numeric character references (`&#20013;`, `&#x4e2d;`) as characters.
fn svg_text(bytes: &[u8]) -> Cow<'_, str> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("&#") {
        return text;
    }
    let referred = text.split("&#").skip(1).filter_map(|rest| {
        let number = rest.split(';').next()?;
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        char::from_u32(code)
    });
    let referred: String = referred.collect();
    Cow::Owned(text.into_owned() + &referred)
}

/// The files opening `name` needs before it is read ([`kition_kit::KitDocument::package_resources_to_open`]).
pub(crate) fn to_open(name: &str, bytes: &[u8]) -> Vec<String> {
    want_for_file(name, bytes);
    package::wanted()
}

impl DesignDocument {
    /// The files the design's text needs and the engine has not got: all of its text is looked
    /// through once it is open and after a change from outside, so a command that measures a text
    /// again finds its font there; what a command brings in was asked for before it ran.
    pub(crate) fn fonts_needed(&self) -> Vec<String> {
        if package::awaits()
            && !self.fonts_looked.replace(true)
            && let Ok(ds) = self.ds()
        {
            package::want_for(texts(&ds.doc));
        }
        package::wanted()
    }

    /// Asks for the files the text of `command` needs, before it runs and measures it; answers their
    /// families, so the page has the command wait for them.
    pub(crate) fn want_command_fonts(command: &str, params: &Value) -> Vec<&'static str> {
        if !package::awaits() {
            return Vec::new();
        }
        if brings_hidden_text(command, params) {
            return package::want_all();
        }
        let given = |key: &str| params.get(key).and_then(Value::as_str);
        if matches!(command, "file.open" | "file.import") {
            let data = given("data").unwrap_or_default();
            let data = data.split_once(',').map_or(data, |(_, data)| data);
            return want_for_file(given("name").unwrap_or_default(), &STANDARD.decode(data.trim()).unwrap_or_default());
        }
        let mut found = Vec::new();
        strings(params, &mut found);
        let mut families = package::want_for(found);
        if command == "command.batch" {
            for step in params.get("commands").and_then(Value::as_array).into_iter().flatten() {
                if let (Some(command), Some(params)) = (step.get("command").and_then(Value::as_str), step.get("params")) {
                    families.extend(Self::want_command_fonts(command, params));
                }
            }
            families.sort_unstable();
            families.dedup();
        }
        families
    }
}
