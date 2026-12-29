//! `frame.*`, `shape.*`, `text.*`, `image.*`, `code.*` and `layer.*`: what lies on a page.

use kition_design_kdm::validate::larger;
use kition_design_kdm::view::Sizing;
use kition_design_kdm::{Kind, Layer, MAX_DEPTH, MAX_LAYERS, Page, Point, Size, types};
use kition_design_scene::{Placed, Spot, sheet};
use kition_kit::kdm::ObjectId;
use kition_kit::kdm::asset::AssetRef;
use serde_json::{Value, json};

use crate::Edit;
use crate::fit::{Wish, fitted};
use crate::params::{Params, Result, invalid, missing, not_found, typed};
use crate::values::{COMMON, Frame, frame, own, reference, writes};

/// What a layer is put in: a page, or a frame or a group on one.
pub struct Holder {
    pub id: ObjectId,
    /// It places its layers itself.
    pub lays_out: bool,
    pub size: Size,
    /// How deep a layer in it lies: 1 on a page.
    pub depth: usize,
}

fn depth_of(layers: &[Layer], id: &ObjectId) -> Option<usize> {
    layers.iter().find_map(|layer| if layer.id == *id { Some(1) } else { depth_of(&layer.layers, id).map(|depth| depth + 1) })
}

/// How many layers lie in each other in `layers`, at most.
fn levels(layers: &[Layer]) -> usize {
    layers.iter().map(|layer| 1 + levels(&layer.layers)).max().unwrap_or(0)
}

/// Refuses to put a layer into itself, or so that one of those in it would lie too deep. `done`: what is done with it.
pub(crate) fn takes(holder: &Holder, layer: &Layer, done: &str) -> Result<()> {
    if layer.find(&holder.id).is_some() {
        return Err(invalid(format!("layer:{} cannot be {done} into itself", layer.id.as_str())));
    }
    not_too_deep(holder.depth, layer)
}

/// Refuses to have a layer lie `depth` deep when one of those in it would lie deeper than layers do.
pub(crate) fn not_too_deep(depth: usize, layer: &Layer) -> Result<()> {
    let deepest = depth + levels(&layer.layers);
    if deepest > MAX_DEPTH {
        return Err(invalid(format!("a layer would lie {deepest} deep: {MAX_DEPTH} is the most")));
    }
    Ok(())
}

impl<'a> Edit<'a, '_> {
    pub(crate) fn holder(&self, id: &ObjectId) -> Result<Holder> {
        if let Some(page) = self.model.page(id) {
            return Ok(Holder { id: id.clone(), lays_out: false, size: page.size, depth: 1 });
        }
        let (page, layer) = self.model.layer(id).ok_or_else(|| not_found(format!("there is no page and no layer {}", id.as_str())))?;
        if !layer.kind.holds_layers() {
            return Err(invalid(format!(
                "layer:{} is of the kind {}: layers lie on a page, in a frame or in a group",
                id.as_str(),
                layer.kind.word()
            )));
        }
        let size = placed(page, id).map_or(layer.size, |(placed, _)| placed.size);
        let depth = depth_of(&page.layers, id).unwrap_or(1) + 1;
        Ok(Holder { id: id.clone(), lays_out: layer.layout.is_some(), size, depth })
    }

    pub(crate) fn layer(&self, id: &ObjectId) -> Result<(&'a Page, &'a Layer)> {
        self.model.layer(id).ok_or_else(|| missing(types::LAYER, id))
    }

    /// Refuses more layers than a design has.
    pub(crate) fn room(&self, more: usize) -> Result<()> {
        let held = self.tx.objects_of_type(types::LAYER).len();
        if held + more > MAX_LAYERS {
            return Err(invalid(format!("the design has {held} layers and would have more than {MAX_LAYERS}")));
        }
        Ok(())
    }

    /// Refuses a reference to a color or a text style there is not.
    fn check_references(&self, writes: &[(&'static str, Value)]) -> Result<()> {
        let check = |name: &str, value: &Value| -> Result<()> {
            let Some(id) = reference(value) else { return Ok(()) };
            let (ty, known) = if name == "textStyle" {
                (types::TEXT_STYLE, self.model.text_styles.iter().any(|style| style.id == id))
            } else {
                (types::SWATCH, self.model.swatches.iter().any(|swatch| swatch.id == id))
            };
            if known || self.tx.exists(&id) { Ok(()) } else { Err(missing(ty, &id)) }
        };
        for (name, value) in writes {
            match *name {
                "fillSwatch" | "strokeSwatch" | "colorSwatch" | "textStyle" => check(name, value)?,
                "ranges" => {
                    for range in value.as_array().into_iter().flatten() {
                        range.get("colorSwatch").map_or(Ok(()), |id| check("colorSwatch", id))?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// A layer of a page with its place, computed.
pub fn placed(page: &Page, id: &ObjectId) -> Option<(PlacedAt, Spot)> {
    let sheet = sheet(page);
    let every = sheet.every();
    every.into_iter().find(|(placed, _)| placed.layer.id == *id).map(|(placed, spot)| (PlacedAt::of(placed), spot))
}

/// Where a layer lies in what holds it, and how large it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedAt {
    pub position: Point,
    pub size: Size,
}

impl PlacedAt {
    pub fn of(placed: &Placed<'_>) -> Self {
        Self { position: placed.position, size: placed.size }
    }
}

/// Whether `sizing` says how large a layer is in this direction.
fn names_side(given: &Params<'_>, direction: &str) -> bool {
    given.given("sizing").and_then(|sizing| sizing.get(direction)).is_some_and(|side| !side.is_null())
}

/// How large a layer is in a direction, as `sizing` says it.
fn way(sizing: Sizing) -> &'static str {
    match sizing {
        Sizing::Fixed => "fixed",
        Sizing::Hug => "hug",
        Sizing::Fill => "fill",
    }
}

fn names(kind: Kind) -> Vec<&'static str> {
    COMMON.iter().chain(own(kind)).copied().collect()
}

/// A layer as it is made: its fields, its name when none is given, and its box.
struct Made {
    kind: Kind,
    name: String,
    size: [Option<f64>; 2],
    more: Vec<(&'static str, Value)>,
}

/// Puts a new layer in the page, the frame or the group `parent` names, at `index` or in front.
fn add(edit: &mut Edit<'_, '_>, given: Params<'_>, made: Made) -> Result<Value> {
    let parent = given.id("parent")?;
    let holder = edit.holder(&parent)?;
    if holder.depth > MAX_DEPTH {
        return Err(invalid(format!("a layer would lie {} deep: {MAX_DEPTH} is the most", holder.depth)));
    }
    edit.room(1)?;
    let text = given.opt_text("text")?.map_or(0, |text| text.replace("\r\n", "\n").chars().count());
    let mut fields = writes(&given, &names(made.kind), text)?;
    fields.retain(|(_, value)| !value.is_null());
    edit.check_references(&fields)?;
    let frame = frame(&given)?;
    if holder.lays_out && (frame.x.is_some() || frame.y.is_some()) {
        return Err(places_itself(&parent, "leave `frame.x` and `frame.y` out"));
    }
    let given_sizing = fields.iter().find(|(name, _)| *name == "sizing").map(|(_, value)| value.clone());
    let mut sizing = given_sizing.unwrap_or_else(|| json!({ "horizontal": "fixed", "vertical": "fixed" }));
    let measured =
        made.kind == Kind::Text || made.kind == Kind::Frame && fields.iter().any(|(name, _)| *name == "layout") || made.kind == Kind::Group;
    let mut side = |side: &str, direction: &str, known: Option<f64>| -> Result<f64> {
        if let Some(known) = known {
            return Ok(known);
        }
        let way = sizing.get(direction).and_then(Value::as_str).unwrap_or("fixed").to_owned();
        match way.as_str() {
            // Its own words or layers say how large it is.
            "fixed" if measured && !names_side(&given, direction) => {
                if let Some(sizing) = sizing.as_object_mut() {
                    sizing.insert(direction.to_owned(), json!("hug"));
                }
            }
            "hug" if measured => {}
            "fill" if holder.lays_out => {}
            _ => {
                return Err(invalid(format!(
                    "`frame.{side}` is required: a {} has a size of its own, or fills a frame that lays out its layers (`sizing`)",
                    made.kind.word()
                )));
            }
        }
        Ok(0.0)
    };
    let [width, height] = made.size;
    let (width, height) = (side("width", "horizontal", frame.width.or(width))?, side("height", "vertical", frame.height.or(height))?);
    let name = match given.given("name") {
        Some(_) => given.title("name")?.to_owned(),
        None => made.name,
    };
    let mut value = json!({
        "kind": made.kind.word(),
        "name": name,
        "position": { "x": frame.x.unwrap_or(0.0), "y": frame.y.unwrap_or(0.0) },
        "size": { "width": width, "height": height },
    });
    if let Some(object) = value.as_object_mut() {
        object.extend(fields.into_iter().chain(made.more).map(|(name, value)| (name.to_owned(), value)));
        if sizing != json!({ "horizontal": "fixed", "vertical": "fixed" }) {
            object.insert("sizing".into(), sizing);
        }
    }
    let count = edit.tx.list_items(&holder.id, "layers")?.len();
    let at = given.whole("index", 0, count as i64)?.map_or(count, |at| at as usize);
    let id = edit.add(&holder.id, "layers", types::LAYER, value, Some(at))?;
    Ok(json!({ "id": typed(types::LAYER, &id) }))
}

fn places_itself(id: &ObjectId, instead: &str) -> kition_kit::session::KitError {
    invalid(format!(
        "layer:{} lays out its layers itself (`layout`): {instead}, set its gap, padding or align with frame.set, or its layers' order with layer.move",
        id.as_str()
    ))
}

pub fn add_frame(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    add(edit, given, Made { kind: Kind::Frame, name: "Frame".into(), size: [None; 2], more: Vec::new() })
}

pub fn add_shape(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let preset = given.given("geometry").and_then(|geometry| geometry.get("preset")).and_then(Value::as_str);
    let name = match preset {
        None | Some("rect" | "roundRect") => "Rectangle".to_owned(),
        Some("ellipse") => "Ellipse".to_owned(),
        Some("line") => "Line".to_owned(),
        Some(_) => "Shape".to_owned(),
    };
    add(edit, given, Made { kind: Kind::Shape, name, size: [None; 2], more: Vec::new() })
}

pub fn add_text(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let text = given.text("text")?;
    let line: String = text.lines().find(|line| !line.trim().is_empty()).unwrap_or("Text").trim().chars().take(40).collect();
    add(edit, given, Made { kind: Kind::Text, name: line, size: [None; 2], more: Vec::new() })
}

pub fn add_code(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    check_code(&given)?;
    given.require("text", given.given("text"))?;
    let frame = frame(&given)?;
    add(edit, given, Made { kind: Kind::Code, name: "QR code".into(), size: [frame.height, frame.width], more: Vec::new() })
}

fn check_code(given: &Params<'_>) -> Result<()> {
    match given.opt_text("text")? {
        Some("") => Err(given.wrong("text", "is empty: a QR code says something")),
        Some(text) if !kition_design_scene::svg::fits_code(text) => Err(given.wrong("text", "is more than a QR code holds")),
        _ => Ok(()),
    }
}

/// `image.add`, with the picture the document has read: `natural` is its size.
pub fn add_image(edit: &mut Edit<'_, '_>, given: Params<'_>, asset: &AssetRef, natural: Size) -> Result<Value> {
    let holder = edit.holder(&given.id("parent")?)?;
    let frame = frame(&given)?;
    // In its own proportions, not larger than what it lies in.
    let ratio = natural.width / natural.height.max(1.0);
    let size = match (frame.width, frame.height) {
        (Some(width), None) => [width, width / ratio],
        (None, Some(height)) => [height * ratio, height],
        _ => {
            let shrink = (holder.size.width / natural.width).min(holder.size.height / natural.height);
            let shrink = if shrink > 0.0 { shrink.min(1.0) } else { 1.0 };
            [natural.width * shrink, natural.height * shrink]
        }
    };
    let name = asset.name.as_deref().and_then(|name| name.rsplit_once('.').map(|(stem, _)| stem.trim().to_owned())).filter(|name| !name.is_empty());
    let more = vec![("asset", serde_json::to_value(asset).map_err(invalid)?)];
    add(edit, given, Made { kind: Kind::Image, name: name.unwrap_or_else(|| "Picture".into()), size: size.map(Some), more })
}

/// `frame.set`, `shape.set`, `text.set`, `image.set` and `code.set`, and `layer.set` for what every kind has.
pub fn set(edit: &mut Edit<'_, '_>, given: Params<'_>, kind: Option<Kind>, asset: Option<&AssetRef>) -> Result<Value> {
    let ids = if kind.is_some() { vec![given.id("id")?] } else { given.ids("ids")? };
    let answers = !given.names().any(|name| !["id", "ids"].contains(&name)) && asset.is_none();
    if answers {
        return Err(invalid("nothing to set: name what should be otherwise"));
    }
    let frame = frame(&given)?;
    for id in &ids {
        let (page, layer) = edit.layer(id)?;
        if let Some(kind) = kind.filter(|kind| *kind != layer.kind) {
            let right = layer.kind.word();
            return Err(invalid(format!("layer:{} is of the kind {right}, not {}: use {right}.set", id.as_str(), kind.word())));
        }
        if layer.kind == Kind::Code {
            check_code(&given)?;
        }
        let words = || layer.words.as_ref().map_or(0, |words| words.text.chars().count());
        let count = given.opt_text("text")?.map_or_else(words, |text| text.replace("\r\n", "\n").chars().count());
        let names = kind.map_or_else(|| COMMON.to_vec(), names);
        let mut fields = writes(&given, &names, count)?;
        edit.check_references(&fields)?;
        // A side `sizing` does not name stays as it is.
        if let Some((_, Value::Object(sizing))) = fields.iter_mut().find(|(name, _)| *name == "sizing") {
            for (direction, held) in ["horizontal", "vertical"].into_iter().zip(layer.sizing) {
                if !names_side(&given, direction) {
                    sizing.insert(direction.to_owned(), json!(way(held)));
                }
            }
        }
        if given.names().any(|name| name == "sourceScale") && layer.source.is_none() {
            return Err(given.wrong("sourceScale", "is for a layer of a page that is another size of a page (page.adapt)"));
        }
        // Other words: the parts that looked otherwise go, unless they are given anew.
        if fields.iter().any(|(name, value)| *name == "text" && !value.is_null())
            && given.given("ranges").is_none()
            && layer.words.as_ref().is_some_and(|words| !words.ranges.is_empty())
        {
            fields.push(("ranges", json!([])));
        }
        if let Some(asset) = asset {
            fields.push(("asset", serde_json::to_value(asset).map_err(invalid)?));
        }
        if kind == Some(Kind::Text) && given.flag("fit")?.unwrap_or_default() {
            let is_laid = edit.model.holder_of(id).and_then(|holder| edit.model.layer(holder)).is_some_and(|(_, holder)| holder.layout.is_some());
            fit(&mut fields, page, layer, frame.width, is_laid);
        }
        fields.extend(boxed(edit, page, layer, frame, &fields)?);
        for (field, value) in fields {
            // Only a layer that follows another can say that it has no parts of its own.
            let value = if field == "ranges" && value == json!([]) && layer.source.is_none() { Value::Null } else { value };
            edit.put(id, field, value)?;
        }
    }
    Ok(json!({}))
}

/// Puts the words and their size among `fields` as the layer has room for them.
fn fit(fields: &mut Vec<(&'static str, Value)>, page: &Page, layer: &Layer, width: Option<f64>, is_laid: bool) {
    let given = |name: &str| fields.iter().find(|(held, value)| *held == name && !value.is_null()).map(|(_, value)| value);
    let text = given("text").and_then(Value::as_str).map(str::to_owned);
    let is_plain = |ranges: &Value| ranges.as_array().is_none_or(Vec::is_empty);
    let wish = Wish {
        breaks: given("ranges").is_none_or(is_plain) && (text.is_some() || layer.words.as_ref().is_none_or(|words| words.ranges.is_empty())),
        text,
        size: given("fontSize").and_then(Value::as_f64),
        family: given("fontFamily").and_then(Value::as_str).map(str::to_owned),
        weight: given("fontWeight").and_then(Value::as_u64).and_then(|weight| u16::try_from(weight).ok()),
        width,
        is_laid,
    };
    let Some((text, size)) = fitted(page, layer, wish) else { return };
    let held = layer.words.as_ref();
    for (name, value, is_new) in [
        ("text", json!(text), held.is_none_or(|words| words.text != text)),
        ("fontSize", json!(size), held.is_none_or(|words| (words.look.size - size).abs() > 1e-6)),
    ] {
        match fields.iter_mut().find(|(held, _)| *held == name) {
            Some(field) => field.1 = value,
            None if is_new => fields.push((name, value)),
            None => {}
        }
    }
}

/// The fields of the box that `frame` writes: a side that is given is one the layer has of its own from now on.
fn boxed(edit: &Edit<'_, '_>, page: &Page, layer: &Layer, frame: Frame, fields: &[(&'static str, Value)]) -> Result<Vec<(&'static str, Value)>> {
    if frame == Frame::default() {
        return Ok(Vec::new());
    }
    let holder = edit.model.holder_of(&layer.id).and_then(|holder| edit.model.layer(holder)).filter(|(_, holder)| holder.layout.is_some());
    if let Some((_, holder)) = holder.filter(|_| frame.x.is_some() || frame.y.is_some()) {
        return Err(places_itself(&holder.id, "`frame.x` and `frame.y` cannot be set"));
    }
    if layer.kind == Kind::Group && (frame.width.is_some() || frame.height.is_some()) {
        return Err(invalid(format!("layer:{} is a group, as large as what is in it: use layer.resize", layer.id.as_str())));
    }
    let at = placed(page, &layer.id).map_or(PlacedAt { position: layer.position, size: layer.size }, |(at, _)| at);
    let mut all = Vec::new();
    if frame.x.is_some() || frame.y.is_some() {
        all.push(("position", json!({ "x": frame.x.unwrap_or(layer.position.x), "y": frame.y.unwrap_or(layer.position.y) })));
    }
    if frame.width.is_some() || frame.height.is_some() {
        all.push(("size", json!({ "width": frame.width.unwrap_or(at.size.width), "height": frame.height.unwrap_or(at.size.height) })));
        if !fields.iter().any(|(name, _)| *name == "sizing") && layer.sizing != [Sizing::Fixed; 2] {
            let side = |given: Option<f64>, held: Sizing| if given.is_some() { "fixed" } else { way(held) };
            let [width, height] = layer.sizing;
            all.push(("sizing", json!({ "horizontal": side(frame.width, width), "vertical": side(frame.height, height) })));
        }
    }
    Ok(all)
}

pub fn rename(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    edit.layer(&id)?;
    edit.put(&id, "name", json!(given.title("name")?))?;
    Ok(json!({}))
}

/// `layer.move`: into another holder, to another place in the order, or both. On the page it stays where it is.
pub fn move_layer(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let ids = given.ids("ids")?;
    let parent = given.opt_id("parent")?;
    let to = match (&parent, ids.first()) {
        (Some(parent), _) => parent.clone(),
        (None, Some(first)) => {
            edit.layer(first)?;
            edit.model.holder_of(first).cloned().ok_or_else(|| missing(types::LAYER, first))?
        }
        (None, None) => return Err(invalid("`ids` names no layer")),
    };
    let holder = edit.holder(&to)?;
    let page = edit.model.page_of(&to).ok_or_else(|| missing(types::PAGE, &to))?.id.clone();
    let mut moved = Vec::new();
    for id in &ids {
        let (from, layer) = edit.layer(id)?;
        if from.id != page {
            return Err(invalid(format!(
                "layer:{} is on another page: copy it there with edit.duplicate and its `parent`, then delete it",
                id.as_str()
            )));
        }
        if parent.is_none() && edit.model.holder_of(id) != Some(&to) {
            return Err(invalid(format!(
                "layer:{} lies in something else than layer:{}: give `parent`",
                id.as_str(),
                ids.first().map_or("", |id| id.as_str())
            )));
        }
        takes(&holder, layer, "moved")?;
        if ids.iter().any(|other| other != id && edit.model.layer(other).is_some_and(|(_, other)| other.find(id).is_some())) {
            continue;
        }
        moved.push(id.clone());
    }
    let places: Vec<Option<(Point, f64)>> = moved.iter().map(|id| place_in(edit, id, &to)).collect();
    for id in &moved {
        keep_size(edit, id, &to)?;
    }
    for id in &moved {
        edit.unlist(id)?;
    }
    let count = edit.tx.list_items(&to, "layers")?.len();
    let at = given.whole("index", 0, (count + moved.len()) as i64)?.map_or(count, |at| (at as usize).min(count));
    for (step, (id, place)) in moved.iter().zip(places).enumerate() {
        edit.tx.list_insert(&to, "layers", at + step, id)?;
        if let Some((position, rotation)) = place {
            edit.put(id, "position", json!({ "x": position.x, "y": position.y }))?;
            edit.put(id, "rotation", if rotation == 0.0 { Value::Null } else { json!(rotation) })?;
        }
    }
    Ok(json!({}))
}

/// A layer that fills the row or the column it leaves has its size there as its own, unless `to` lays it out too.
pub(crate) fn keep_size(edit: &mut Edit<'_, '_>, id: &ObjectId, to: &ObjectId) -> Result<()> {
    for (field, value) in size_in(edit, id, to) {
        edit.put(id, field, value)?;
    }
    Ok(())
}

/// What a layer, or a copy of it, writes to be as large in `to` as it is where it lies now.
pub(crate) fn size_in(edit: &Edit<'_, '_>, id: &ObjectId, to: &ObjectId) -> Vec<(&'static str, Value)> {
    if edit.model.layer(to).is_some_and(|(_, holder)| holder.layout.is_some()) {
        return Vec::new();
    }
    let filling = edit.model.layer(id).filter(|(_, layer)| layer.sizing.contains(&Sizing::Fill));
    let there = filling.and_then(|(page, layer)| Some((layer, placed(page, id)?.0.size)));
    there.map(|(layer, there)| its_own(layer, there, 1.0).into()).unwrap_or_default()
}

/// The size of a layer that fills what it lies in and is `there` large now, `scale` times as large and as its own.
fn its_own(layer: &Layer, there: Size, scale: f64) -> [(&'static str, Value); 2] {
    let [width, height] = layer.sizing;
    let side = |held: Sizing, there: f64, own: f64| scale * if held == Sizing::Fill { there } else { own };
    let own = |held: Sizing| way(if held == Sizing::Fill { Sizing::Fixed } else { held });
    let size = json!({ "width": side(width, there.width, layer.size.width), "height": side(height, there.height, layer.size.height) });
    [("size", size), ("sizing", json!({ "horizontal": own(width), "vertical": own(height) }))]
}

/// Where a layer has to lie in `to`, and how it is turned there, to stay where it is on the page; none when it is
/// there already, or `to` places it.
fn place_in(edit: &Edit<'_, '_>, id: &ObjectId, to: &ObjectId) -> Option<(Point, f64)> {
    if edit.model.holder_of(id) == Some(to) {
        return None;
    }
    let (page, _) = edit.model.layer(id)?;
    let (at, spot) = placed(page, id)?;
    let around = match edit.model.layer(to) {
        Some((_, holder)) if holder.layout.is_some() => return None,
        Some(_) => placed(page, to)?.1,
        None => Spot::default(),
    };
    Some(local(at.size, spot, around))
}

/// The place in `around` of a layer of `size` that lies at `spot` on the page.
pub(crate) fn local(size: Size, spot: Spot, around: Spot) -> (Point, f64) {
    let middle = spot.point(size.width / 2.0, size.height / 2.0);
    let inner = around.inverse(middle.x - around.x, middle.y - around.y);
    let rotation = (spot.rotation - around.rotation).rem_euclid(360.0);
    (Point { x: inner.x - size.width / 2.0, y: inner.y - size.height / 2.0 }, rotation)
}

/// `layer.resize`: a layer and all in it larger or smaller, words and lines with it.
pub fn resize(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    let (page, layer) = edit.layer(&id)?;
    let (at, _) = placed(page, &id).ok_or_else(|| missing(types::LAYER, &id))?;
    let [width, height] = [given.number("width", 0.01, crate::MAX_DISTANCE)?, given.number("height", 0.01, crate::MAX_DISTANCE)?];
    let scale = match (width, height) {
        (Some(width), None) => width / at.size.width.max(1e-6),
        (None, Some(height)) => height / at.size.height.max(1e-6),
        _ => return Err(invalid("give one of `width` and `height`: the other follows in proportion; frame.set, shape.set and the like stretch")),
    };
    let mut all: Vec<(&Layer, bool)> = Vec::new();
    layer.each(&mut |layer| all.push((layer, false)));
    if let Some(first) = all.first_mut() {
        first.1 = true;
    }
    let mut writes: Vec<(ObjectId, &'static str, Value)> = Vec::new();
    for (layer, top) in all {
        scaled(layer, scale, top, &mut |field, value| writes.push((layer.id.clone(), field, value)));
    }
    // What gives it its size is as large as before.
    if layer.sizing.contains(&Sizing::Fill) {
        writes.extend(its_own(layer, at.size, scale).map(|(field, value)| (id.clone(), field, value)));
    }
    for (id, field, value) in writes {
        edit.put(&id, field, value)?;
    }
    Ok(json!({}))
}

/// What a layer writes to be `scale` times as large; `top`: its place stays.
pub(crate) fn scaled(layer: &Layer, scale: f64, top: bool, write: &mut dyn FnMut(&'static str, Value)) {
    let by = |value: f64| json!(value * scale);
    if !top {
        write("position", json!({ "x": by(layer.position.x), "y": by(layer.position.y) }));
    }
    write("size", json!({ "width": by(layer.size.width), "height": by(layer.size.height) }));
    for field in ["fontSize", "ranges", "corners", "stroke", "effects", "layout"] {
        if let Some(own) = layer.own.get(field) {
            write(field, larger(field, own.clone(), scale));
        }
    }
    if layer.source.is_some() {
        // What it follows is larger by one number.
        write("sourceScale", by(layer.own.get("sourceScale").and_then(Value::as_f64).unwrap_or(1.0)));
    } else if let Some(words) = layer.words.as_ref().filter(|_| !layer.own.contains_key("fontSize")) {
        write("fontSize", by(words.look.size));
    }
}
