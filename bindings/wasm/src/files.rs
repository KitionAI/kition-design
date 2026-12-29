//! What the document makes of the design, `file.properties`, `file.render` and `file.export`, and what it reads of
//! other files, `file.import`.

use std::collections::BTreeSet;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kition_design_kdm::{Layer, Page, types};
use kition_design_model::Edit;
use kition_design_model::brought::{self, Brought, NewLayer, missing_fonts};
use kition_design_model::params::{Params, bare, named};
use kition_design_model::read::bounds_of;
use kition_design_scene::export::pdf;
use kition_design_scene::svg::layers_svg;
use kition_design_scene::{Behind, Drawing, Letters, Options, Pictures, page_svg, sheet};
use kition_kit::files::FileParam;
use kition_kit::kdm::{ObjectId, Origin};
use kition_kit::outputs::OutputInfo;
use serde_json::{Value, json};

use crate::pictures::PICTURE_FILES;
use crate::{DesignDocument, invalid};

/// The formats a design is exported to (`kit.json` `exports`).
pub const EXPORTS: &[&str] = &["png", "jpg", "svg", "pdf"];

/// The parameters that name files on disk.
pub const FILES: &[FileParam] = &[
    FileParam::read("file.import", "path", kition_design_import::FILES),
    FileParam::read("image.add", "path", PICTURE_FILES),
    FileParam::read("image.set", "path", PICTURE_FILES),
    FileParam::read("page.compose", "path", PICTURE_FILES),
];

/// Commands that read their files through what the host lends, so an agent may run them headless.
pub const SANDBOXED: &[&str] = &["file.import", "image.add", "image.set", "page.compose"];

/// The longest side of a picture `file.render` answers without `maxSize`.
const MAX_SIDE: u32 = 4_096;

/// A name without what a file system does not take in one.
fn file_name(name: &str) -> String {
    let name: String =
        name.trim().chars().map(|letter| if letter.is_control() || "/\\:*?\"<>|".contains(letter) { '-' } else { letter }).take(120).collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() { "Design".to_owned() } else { name.to_owned() }
}

fn mime(format: &str) -> &'static str {
    match format {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "svg" => "image/svg+xml",
        _ => "application/pdf",
    }
}

/// The pages a range such as `1-3,5` names, by their place from 0, in the order it names them.
fn range(text: &str, count: usize) -> Result<Vec<usize>, String> {
    let wrong = || invalid(format!("`pages` is {text:?}: it is a range such as `1-3,5`, and there are pages 1 to {count}"));
    let number = |text: &str| text.trim().parse::<usize>().ok().filter(|number| (1..=count).contains(number)).ok_or_else(wrong);
    let mut all = Vec::new();
    for part in text.split(',') {
        let (first, last) = match part.split_once('-') {
            Some((first, last)) => (number(first)?, number(last)?),
            None => (number(part)?, number(part)?),
        };
        if first > last {
            return Err(wrong());
        }
        all.extend((first - 1..last).filter(|at| !all.contains(at)).collect::<Vec<_>>());
    }
    Ok(all)
}

/// One file, or one page of a PDF: a page, or layers of one as they lie on it.
struct Part<'a> {
    page: &'a Page,
    layers: Vec<ObjectId>,
    name: String,
}

struct Settings<'a> {
    format: &'a str,
    scale: f64,
    quality: u8,
    behind: Behind<'a>,
}

fn settings(params: &Value) -> Result<Settings<'_>, String> {
    let given = |key: &str| params.get(key).filter(|value| !value.is_null());
    let format = given("format").and_then(Value::as_str).filter(|format| EXPORTS.contains(format));
    let format = format.ok_or_else(|| invalid(format!("`format` is required, one of {}", EXPORTS.join(", "))))?;
    let applies: [(&str, &[&str]); 3] = [("scale", &["png", "jpg"]), ("quality", &["jpg"]), ("background", &["png", "jpg", "svg"])];
    if let Some((key, formats)) = applies.iter().find(|(key, formats)| given(key).is_some() && !formats.contains(&format)) {
        return Err(invalid(format!("`{key}` is for {} files, not for {format}", formats.join(" and "))));
    }
    let number = |key: &str, least: f64, most: f64, usual: f64| match given(key) {
        None => Ok(usual),
        Some(value) => value
            .as_f64()
            .filter(|number| (least..=most).contains(number))
            .ok_or_else(|| invalid(format!("`{key}` is {value}: it is a number from {least} to {most}"))),
    };
    let behind = match given("background") {
        None => Behind::Page,
        Some(Value::String(word)) if word == "transparent" && format != "jpg" => Behind::Nothing,
        Some(Value::String(word)) if word == "transparent" => {
            return Err(invalid("`background` is transparent, which a JPEG cannot be: export a PNG"));
        }
        Some(color) if kition_design_scene::paint::stored_color(color).is_some() => Behind::Color(color),
        Some(other) => return Err(invalid(format!("`background` is {other}: it is a color, `{{\"rgb\": \"#RRGGBB\"}}`, or \"transparent\""))),
    };
    Ok(Settings { format, scale: number("scale", 0.1, 8.0, 1.0)?, quality: number("quality", 1.0, 100.0, 90.0)? as u8, behind })
}

/// The name and the bytes of the file that `path` or `base64` gives.
fn given_file(params: &Value) -> Result<(String, Vec<u8>), String> {
    let text = |key: &str| {
        let given = params.get(key).filter(|value| !value.is_null());
        given.map(|value| value.as_str().ok_or_else(|| invalid(format!("`{key}` must be a string")))).transpose()
    };
    let most = kition_design_import::MOST_BYTES;
    let check = |size: u64| {
        if size > most { Err(invalid(format!("the file has {} MB, and {} MB is the most", size >> 20, most >> 20))) } else { Ok(()) }
    };
    match (text("path")?, text("base64")?) {
        (Some(path), None) => {
            check(kition_kit::host::size(path)?)?;
            // A file the person granted has a handle in place of its path, which says nothing.
            let name = if kition_kit::host::is_handle(path) { "" } else { path.rsplit(['/', '\\']).next().unwrap_or(path) };
            let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            Ok((name.to_owned(), kition_kit::host::read(path)?))
        }
        (None, Some(data)) => {
            check(data.len() as u64 / 4 * 3)?;
            Ok((String::new(), STANDARD.decode(data).map_err(|error| invalid(format!("`base64` cannot be read: {error}")))?))
        }
        _ => Err(invalid("give the file as `path` or as `base64`")),
    }
}

/// The families of the file `file.import` is about to read.
pub(crate) fn fonts_of_the_file(params: &Value) -> Vec<String> {
    given_file(params).map(|(_, bytes)| kition_design_import::want_fonts(&bytes)).unwrap_or_default()
}

impl DesignDocument {
    /// `file.import`: what another file holds, in the design as one step.
    pub(crate) fn import(&mut self, params: &Value, origin: &Origin) -> Result<Value, String> {
        let given = Params::new(params)?;
        let own_name = given.given("name").map(|_| given.title("name")).transpose()?;
        let wanted = given.opt_text("pages")?;
        let (file_name, bytes) = given_file(params)?;
        let name = own_name.map_or(file_name, str::to_owned);
        let name = if name.trim().is_empty() { "Imported".to_owned() } else { name };
        let pages = |count: usize| wanted.map_or_else(|| Ok((0..count).collect()), |wanted| range(wanted, count));
        let mut brought = kition_design_import::read(&name, &bytes, &pages)?;
        let before = self.shelf.clone();
        let done = self.keep_pictures(&mut brought).and_then(|damaged| {
            let (fonts, missing) = (missing_fonts(&brought), brought.missing_images + damaged);
            let (answer, damage) = self.session_edit(origin, |model, tx| brought::import(&mut Edit { model, tx }, Params::new(params)?, brought))?;
            Ok((answer, damage, fonts, missing))
        });
        let (mut answer, damage, fonts, missing) = done.inspect_err(|_| self.shelf = before)?;
        self.changed(&damage);
        if let Some(answer) = answer.as_object_mut() {
            answer.insert("missingFonts".into(), json!(fonts));
            answer.insert("missingImages".into(), json!(missing));
        }
        Ok(answer)
    }

    /// Keeps the files of the pictures in `brought`, which name them then. Answers how many could not be read: those
    /// are left out.
    fn keep_pictures(&mut self, brought: &mut Brought) -> Result<usize, String> {
        fn keep(document: &mut DesignDocument, layers: &mut Vec<NewLayer>, damaged: &mut usize) -> Result<(), String> {
            let mut kept = Vec::with_capacity(layers.len());
            for mut layer in std::mem::take(layers) {
                if let Some(bytes) = layer.picture.take() {
                    let Ok(asset) = document.shelf.keep(&bytes)? else {
                        *damaged += 1;
                        continue;
                    };
                    layer.fields.insert("asset".into(), serde_json::to_value(asset).map_err(invalid)?);
                }
                keep(document, &mut layer.layers, damaged)?;
                kept.push(layer);
            }
            *layers = kept;
            Ok(())
        }
        let mut damaged = 0;
        for page in &mut brought.pages {
            keep(self, &mut page.layers, &mut damaged)?;
        }
        Ok(damaged)
    }

    pub(crate) fn properties(&mut self, params: &Value, origin: &Origin) -> Result<Value, String> {
        if let Some(set) = params.get("set").filter(|set| !set.is_null()) {
            let set = set.as_object().ok_or_else(|| invalid("`set` is { name }"))?;
            if let Some(other) = set.keys().find(|key| *key != "name") {
                return Err(invalid(format!("`set.{other}` is not a property of a design: `set` is {{ name }}")));
            }
            let name = set.get("name").cloned().unwrap_or_default();
            let (_, damage) = self.session_edit(origin, |model, tx| kition_design_model::rename(tx, model, &name))?;
            self.changed(&damage);
        }
        let model = self.model();
        let layers = model.every_layer();
        let families: BTreeSet<&str> = layers.iter().filter_map(|(_, layer)| layer.words.as_ref()).map(|words| words.look.family.as_str()).collect();
        let mut facts = vec![("Name", model.name.clone()), ("Pages", model.pages.len().to_string())];
        let mut sizes: Vec<String> = Vec::new();
        for page in &model.pages {
            let size = format!("{} × {}", page.size.width, page.size.height);
            if !sizes.contains(&size) {
                sizes.push(size);
            }
        }
        facts.push(("Sizes", sizes.join(", ")));
        facts.push(("Layers", layers.len().to_string()));
        facts.push(("Pictures", layers.iter().filter(|(_, layer)| layer.asset.is_some()).count().to_string()));
        if !families.is_empty() {
            facts.push(("Fonts", families.into_iter().collect::<Vec<_>>().join(", ")));
        }
        let facts: Vec<Value> = facts.into_iter().map(|(label, value)| json!({ "label": label, "value": value })).collect();
        Ok(json!({ "facts": facts, "metadata": { "name": model.name } }))
    }

    pub(crate) fn render_view(&self, params: &Value) -> Result<Value, String> {
        let given = |key: &str| params.get(key).filter(|value| !value.is_null());
        let model = self.model();
        let target = match given("target") {
            None => None,
            Some(target) => {
                let target = target.as_object().filter(|target| target.keys().all(|key| key == "objectId"));
                let target = target.ok_or_else(|| invalid("`target` is { objectId }, a page or a layer"))?;
                target
                    .get("objectId")
                    .filter(|id| !id.is_null())
                    .map(|id| id.as_str().ok_or_else(|| invalid("`target.objectId` must be an id, a string")))
                    .transpose()?
            }
        };
        let first = model.pages.first().ok_or("the design has no page")?;
        let (page, bounds) = match target {
            None => (first, [0.0, 0.0, first.size.width, first.size.height]),
            Some(id) => {
                let (page, bounds) =
                    bounds_of(model, &bare(id)).ok_or_else(|| format!("not-found: `target.objectId`: there is no page and no layer {id}"))?;
                let whole = [0.0, 0.0, page.size.width, page.size.height];
                if bare(id) == page.id {
                    (page, whole)
                } else {
                    // A layer with some of what lies around it.
                    let [left, top, right, bottom] = bounds;
                    let more = ((right - left).max(bottom - top) * 0.1).max(16.0);
                    let near = [(left - more).max(0.0), (top - more).max(0.0), (right + more).min(whole[2]), (bottom + more).min(whole[3])];
                    let seen = near[2] - near[0] > 1.0 && near[3] - near[1] > 1.0;
                    (page, if seen { near } else { [left - more, top - more, right + more, bottom + more] })
                }
            }
        };
        let scale = match given("scale") {
            None => 1.0,
            Some(value) => value
                .as_f64()
                .filter(|scale| *scale > 0.0 && *scale <= 8.0)
                .ok_or_else(|| invalid(format!("`scale` is {value}: it is a number above 0, at most 8")))?,
        };
        let most = match given("maxSize") {
            None => MAX_SIDE,
            Some(value) => value
                .as_u64()
                .filter(|most| (16..=u64::from(MAX_SIDE)).contains(most))
                .map(|most| most as u32)
                .ok_or_else(|| invalid(format!("`maxSize` is {value}: it is a whole number from 16 to {MAX_SIDE}")))?,
        };
        let [left, top, right, bottom] = bounds;
        let (wide, high) = (right - left, bottom - top);
        let scale = scale.min(f64::from(most) / wide.max(high));
        let side = |side: f64| ((side * scale).round() as u32).clamp(1, most);
        let (width, height) = (side(wide), side(high));
        let png = Drawing::of(&sheet(page), &self.shelf, Behind::Page)?.png_of(left, top, scale, width, height)?;
        Ok(json!({
            "png": STANDARD.encode(png), "mimeType": "image/png", "width": width, "height": height, "scale": scale,
            "page": named(types::PAGE, &page.id), "x": left, "y": top,
        }))
    }

    /// What `pages`, `ids` and `perObject` name.
    fn parts(&self, params: &Value, format: &str) -> Result<Vec<Part<'_>>, String> {
        let given = |key: &str| params.get(key).filter(|value| !value.is_null());
        let model = self.model();
        let several = model.pages.len() > 1;
        let whole = |page: &'_ Page| if several { format!("{} {}", self.file_name, page.name) } else { self.file_name.clone() };
        let per_object = given("perObject").map(|value| value.as_bool().ok_or_else(|| invalid("`perObject` must be true or false"))).transpose()?;
        if let Some(ids) = given("ids") {
            if given("pages").is_some() {
                return Err(invalid("give `pages` or `ids`, not both"));
            }
            let ids = ids.as_array().filter(|ids| !ids.is_empty()).ok_or_else(|| invalid("`ids` must be a list of ids"))?;
            let mut parts: Vec<Part<'_>> = Vec::new();
            for id in ids {
                let id = bare(id.as_str().ok_or_else(|| invalid("`ids` must be a list of ids"))?);
                if let Some(page) = model.page(&id) {
                    parts.push(Part { page, layers: Vec::new(), name: whole(page) });
                    continue;
                }
                let (page, layer) = model.layer(&id).ok_or_else(|| format!("not-found: there is no page and no layer {}", id.as_str()))?;
                let together = parts.iter_mut().find(|part| part.page.id == page.id && !part.layers.is_empty()).filter(|_| per_object != Some(true));
                match together {
                    Some(part) => part.layers.push(id),
                    None => parts.push(Part { page, layers: vec![id], name: layer.name.clone() }),
                }
            }
            return Ok(parts);
        }
        if per_object.is_some() {
            return Err(invalid("`perObject` goes with `ids`"));
        }
        let pages = match given("pages") {
            Some(pages) => range(pages.as_str().ok_or_else(|| invalid("`pages` is a range such as `1-3,5`, a string"))?, model.pages.len())?,
            None if format == "pdf" => (0..model.pages.len()).collect(),
            None => vec![0],
        };
        Ok(pages.into_iter().filter_map(|at| model.pages.get(at)).map(|page| Part { page, layers: Vec::new(), name: whole(page) }).collect())
    }

    /// Refuses a file with a hole in it where a picture was to be.
    fn check_pictures(&self, part: &Part<'_>) -> Result<(), String> {
        let missing = self.layers_without_picture();
        fn look<'a>(layers: &'a [Layer], chosen: &[ObjectId], inside: bool, seen: &mut Vec<&'a Layer>) {
            for layer in layers.iter().filter(|layer| !layer.hidden || chosen.contains(&layer.id)) {
                let inside = inside || chosen.contains(&layer.id);
                if inside {
                    seen.push(layer);
                }
                look(&layer.layers, chosen, inside, seen);
            }
        }
        let mut seen = Vec::new();
        look(&part.page.layers, &part.layers, part.layers.is_empty(), &mut seen);
        match seen.into_iter().find(|layer| missing.contains(&named(types::LAYER, &layer.id))) {
            None => Ok(()),
            Some(layer) => Err(format!(
                "unavailable: the file of the picture {:?} ({}) is not there: give it again with image.set, or hide the layer",
                layer.name,
                named(types::LAYER, &layer.id)
            )),
        }
    }

    fn drawing(&self, part: &Part<'_>, behind: Behind<'_>) -> Result<Drawing, String> {
        let sheet = sheet(part.page);
        if part.layers.is_empty() {
            return Drawing::of(&sheet, &self.shelf, behind);
        }
        let (svg, size) = layers_svg(&sheet, &part.layers, &self.options(behind)).ok_or("there is nothing to draw")?;
        Drawing::read(&svg, size)
    }

    fn options<'a>(&'a self, behind: Behind<'a>) -> Options<'a> {
        Options { pictures: Pictures::Inline, blobs: &self.shelf, marks: false, behind, letters: Letters::Outlines, hole: false }
    }

    /// The files `params` ask for, each with its name.
    fn exported(&self, params: &Value) -> Result<Vec<(String, Vec<u8>)>, String> {
        let settings = settings(params)?;
        let parts = self.parts(params, settings.format)?;
        parts.iter().try_for_each(|part| self.check_pictures(part))?;
        // Layers alone have nothing behind them, unless a color is given.
        let behind =
            |part: &Part<'_>| if part.layers.is_empty() || matches!(settings.behind, Behind::Color(_)) { settings.behind } else { Behind::Nothing };
        // A PDF has them all as its pages, unless each is to be a file.
        if settings.format == "pdf" && params.get("perObject") != Some(&Value::Bool(true)) {
            let name = match parts.as_slice() {
                [one] => one.name.clone(),
                _ => self.file_name.clone(),
            };
            let drawings = parts.iter().map(|part| self.drawing(part, behind(part))).collect::<Result<Vec<_>, _>>()?;
            return Ok(vec![(file_name(&name), pdf(&drawings)?)]);
        }
        let mut names: BTreeSet<String> = BTreeSet::new();
        let mut files = Vec::with_capacity(parts.len());
        for part in &parts {
            let behind = behind(part);
            let bytes = match settings.format {
                "svg" => {
                    let sheet = sheet(part.page);
                    let svg = if part.layers.is_empty() {
                        page_svg(&sheet, &self.options(behind))
                    } else {
                        layers_svg(&sheet, &part.layers, &self.options(behind)).ok_or("there is nothing to draw")?.0
                    };
                    svg.into_bytes()
                }
                "pdf" => pdf(&[self.drawing(part, behind)?])?,
                "jpg" => self.drawing(part, behind)?.jpeg(settings.scale, settings.quality)?,
                _ => self.drawing(part, behind)?.png(settings.scale)?,
            };
            let own = file_name(&part.name);
            let name = (1..).map(|at| if at == 1 { own.clone() } else { format!("{own} {at}") }).find(|name| !names.contains(name)).unwrap_or(own);
            names.insert(name.clone());
            files.push((name, bytes));
        }
        Ok(files)
    }

    pub(crate) fn export_files(&mut self, params: &Value) -> Result<Value, String> {
        let format = params.get("format").and_then(Value::as_str).unwrap_or_default().to_owned();
        let files = self.exported(params)?;
        // What nobody took of the last export goes.
        self.outputs.clear();
        let name = |name: &str| format!("{name}.{format}");
        if let [(own, bytes)] = files.as_slice() {
            return Ok(json!({ "format": format, "mime": mime(&format), "extension": format, "name": name(own), "base64": STANDARD.encode(bytes) }));
        }
        let outputs: Vec<OutputInfo> = files.into_iter().map(|(own, bytes)| self.outputs.keep(bytes, &name(&own), mime(&format))).collect();
        Ok(json!({ "format": format, "outputs": outputs }))
    }

    /// The design as one file, with the parameters `file.export` takes.
    pub(crate) fn export_one(&self, format: &str, options: &Value) -> Result<Vec<u8>, String> {
        let mut params = options.as_object().cloned().unwrap_or_default();
        params.insert("format".into(), json!(format));
        match <[_; 1]>::try_from(self.exported(&Value::Object(params))?) {
            Ok([(_, bytes)]) => Ok(bytes),
            Err(files) => Err(invalid(format!("this makes {} files: run file.export", files.len()))),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use kition_kit::KitDocument;

    use super::*;

    #[test]
    fn every_file_parameter_is_declared() {
        let problems = kition_kit::files::check(&DesignDocument::create("Design.kdesign", 1, 1).unwrap().commands(), FILES, &[]);
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_range_names_pages_once_and_in_its_order() {
        assert_eq!(range("1-3,5", 5).unwrap(), [0, 1, 2, 4]);
        assert_eq!(range(" 4, 2-4 ", 5).unwrap(), [3, 1, 2]);
        for wrong in ["", "0", "6", "3-1", "a", "1-", "1;2"] {
            assert!(range(wrong, 5).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_file_has_a_name_every_system_takes() {
        assert_eq!(file_name(" 秋季/新品: 50% "), "秋季-新品- 50%");
        assert_eq!(file_name(".."), "Design");
    }
}
