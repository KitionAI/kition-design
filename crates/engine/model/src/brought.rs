//! `file.import`: what another file holds, as layers that are put in the design in one go.

use std::collections::BTreeSet;

use kition_design_kdm::validate::larger;
use kition_design_kdm::view::LAYER_FIELDS;
use kition_design_kdm::{Kind, MAX_DEPTH, MAX_SIDE, MIN_SIDE, Point, Size, page_fields, root_id, types};
use kition_kit::kdm::ObjectId;
use serde_json::{Map, Value, json};

use crate::Edit;
use crate::params::{Params, Result, invalid, typed};
use crate::values::frame;

/// The element of a file a layer came from, for a file that is written back in its own format.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    /// The element that is this layer and nothing else; several layers may be of one.
    pub unit: usize,
    /// The one outline the layer is, whose fill and stroke are the layer's.
    pub leaf: Option<usize>,
    /// The layers in this one have elements of their own in it. Without it the element is one with them.
    pub holds: bool,
    /// How opaque the element itself says it is; none when that is said within it.
    pub opacity: Option<f64>,
    /// An element around it has a part in its look.
    pub is_wrapped: bool,
    /// The elements that hide it.
    pub hidden: Vec<usize>,
}

/// A layer another file has.
#[derive(Clone, Debug, PartialEq)]
pub struct NewLayer {
    pub kind: Kind,
    pub name: String,
    /// In what holds it.
    pub position: Point,
    pub size: Size,
    /// Its other fields, as they are stored.
    pub fields: Map<String, Value>,
    /// The file of a picture, until it is kept.
    pub picture: Option<Vec<u8>>,
    /// The kit has nothing like it, so it came as a picture of what it looks like.
    pub is_drawn: bool,
    pub layers: Vec<NewLayer>,
    /// Set when the file is opened itself, not imported.
    pub origin: Option<Origin>,
    /// The id it gets; a new one without it.
    pub id: Option<ObjectId>,
}

impl NewLayer {
    pub fn new(kind: Kind, name: &str, position: Point, size: Size) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            position,
            size,
            fields: Map::new(),
            picture: None,
            is_drawn: false,
            layers: Vec::new(),
            origin: None,
            id: None,
        }
    }

    #[must_use]
    pub fn with(mut self, field: &'static str, value: Value) -> Self {
        debug_assert!(LAYER_FIELDS.contains(&field));
        self.fields.insert(field.to_owned(), value);
        self
    }

    /// `see` with this layer and every one in it.
    pub fn each<'a>(&'a self, see: &mut dyn FnMut(&'a NewLayer)) {
        see(self);
        self.layers.iter().for_each(|layer| layer.each(see));
    }

    pub fn count(&self) -> usize {
        1 + self.layers.iter().map(Self::count).sum::<usize>()
    }

    fn depth(&self) -> usize {
        1 + self.layers.iter().map(Self::depth).max().unwrap_or(0)
    }

    /// The same, `scale` times as large.
    pub fn scaled(&mut self, scale: f64) {
        self.position = Point { x: self.position.x * scale, y: self.position.y * scale };
        self.size = Size { width: self.size.width * scale, height: self.size.height * scale };
        for (name, value) in &mut self.fields {
            *value = larger(name, value.take(), scale);
        }
        self.layers.iter_mut().for_each(|layer| layer.scaled(scale));
    }
}

/// A page another file has.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPage {
    pub name: String,
    pub size: Size,
    /// What is behind its layers, as it is stored; white without it.
    pub fill: Option<Value>,
    pub layers: Vec<NewLayer>,
}

/// What a file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brought {
    pub pages: Vec<NewPage>,
    /// Pictures it names and does not hold.
    pub missing_images: usize,
}

impl Brought {
    pub fn each<'a>(&'a self, see: &mut dyn FnMut(&'a NewLayer)) {
        self.pages.iter().flat_map(|page| &page.layers).for_each(|layer| layer.each(see));
    }
}

/// Shortens a name to what the design takes.
fn title(name: &str) -> String {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    if name.is_empty() { "Layer".to_owned() } else { name }
}

impl Edit<'_, '_> {
    /// Puts a layer and all in it in `holder`; notes those that came as a picture.
    fn put_new(&mut self, layer: &NewLayer, holder: &ObjectId, at: usize, drawn: &mut Vec<Value>) -> Result<ObjectId> {
        let round = |value: f64| (value * 1_000.0).round() / 1_000.0;
        let mut fields = layer.fields.clone();
        fields.insert("kind".into(), json!(layer.kind.word()));
        fields.insert("name".into(), json!(title(&layer.name)));
        fields.insert("position".into(), json!({ "x": round(layer.position.x), "y": round(layer.position.y) }));
        fields.insert("size".into(), json!({ "width": round(layer.size.width.max(0.0)), "height": round(layer.size.height.max(0.0)) }));
        let id = match &layer.id {
            Some(id) => {
                self.tx.create_with_id(types::LAYER, id, fields)?;
                self.tx.list_insert(holder, "layers", at, id)?;
                id.clone()
            }
            None => self.add(holder, "layers", types::LAYER, Value::Object(fields), Some(at))?,
        };
        if layer.is_drawn {
            drawn.push(typed(types::LAYER, &id));
        }
        for (at, inner) in layer.layers.iter().enumerate() {
            self.put_new(inner, &id, at, drawn)?;
        }
        Ok(id)
    }
}

/// The layers of a page as one: the only one there is, or a group. What went over the page's edge was cut off there,
/// so then it is a frame that cuts.
fn as_one(page: NewPage) -> Option<NewLayer> {
    let NewPage { name, size, mut layers, .. } = page;
    if layers.len() <= 1 {
        return layers.pop();
    }
    let over = |layer: &NewLayer| {
        let (at, own) = (layer.position, layer.size);
        at.x < -0.5 || at.y < -0.5 || at.x + own.width > size.width + 0.5 || at.y + own.height > size.height + 0.5
    };
    if layers.iter().any(over) {
        let frame = NewLayer::new(Kind::Frame, &name, Point::default(), size).with("clip", json!(true));
        return Some(NewLayer { layers, ..frame });
    }
    Some(group(&name, layers))
}

/// What filled the page lies behind its layers, as a box of its own.
fn with_background(mut page: NewPage) -> NewPage {
    if let Some(fill) = page.fill.take() {
        page.layers.insert(0, NewLayer::new(Kind::Shape, "Background", Point::default(), page.size).with("fill", fill));
    }
    page
}

/// Layers in a group as large as they are together.
pub fn group(name: &str, mut layers: Vec<NewLayer>) -> NewLayer {
    let least = |of: fn(&Point) -> f64| layers.iter().map(|layer| of(&layer.position)).fold(f64::INFINITY, f64::min);
    let (x, y) = (least(|at| at.x), least(|at| at.y));
    let at = if x.is_finite() && y.is_finite() { Point { x, y } } else { Point::default() };
    for layer in &mut layers {
        layer.position = Point { x: layer.position.x - at.x, y: layer.position.y - at.y };
    }
    NewLayer { layers, ..NewLayer::new(Kind::Group, name, at, Size::default()) }
}

/// Fills the one page of an empty design with what a file holds, which is as large as the page.
pub fn fill(edit: &mut Edit<'_, '_>, page: &ObjectId, held: &NewPage) -> Result<()> {
    if let Some(fill) = &held.fill {
        edit.tx.set(page, "fill", fill.clone())?;
    }
    held.layers.iter().enumerate().try_for_each(|(at, layer)| edit.put_new(layer, page, at, &mut Vec::new()).map(drop))
}

/// Puts what a file holds in the design: as pages of its own, or in what `parent` names.
pub fn import(edit: &mut Edit<'_, '_>, given: Params<'_>, brought: Brought) -> Result<Value> {
    let mut drawn = Vec::new();
    let count = brought.pages.iter().flat_map(|page| &page.layers).map(NewLayer::count).sum::<usize>();
    let place = frame(&given)?;
    let Some(parent) = given.opt_id("parent")? else {
        if given.given("frame").is_some() {
            return Err(invalid("`frame` goes with `parent`: without it the file becomes pages of its own"));
        }
        edit.room(count)?;
        let held = edit.tx.list_items(&root_id(), "pages")?.len();
        let first = given.whole("index", 0, held as i64)?.map_or(held, |at| at as usize);
        let mut pages = Vec::new();
        for (step, mut page) in brought.pages.into_iter().enumerate() {
            edit.room_for_another(step)?;
            // A page has its limits; what is on it keeps its proportions.
            let scale = (MAX_SIDE / page.size.width.max(page.size.height)).min(1.0);
            if scale < 1.0 {
                page.layers.iter_mut().for_each(|layer| layer.scaled(scale));
            }
            let side = |side: f64| ((side * scale * 1e3).round() / 1e3).clamp(MIN_SIDE, MAX_SIDE);
            let mut fields = page_fields(&title(&page.name), side(page.size.width), side(page.size.height));
            if let Some(fill) = page.fill {
                fields.insert("fill".into(), fill);
            }
            let id = edit.add(&root_id(), "pages", types::PAGE, Value::Object(fields), Some(first + step))?;
            for (at, layer) in page.layers.iter().enumerate() {
                edit.put_new(layer, &id, at, &mut drawn)?;
            }
            pages.push(typed(types::PAGE, &id));
        }
        return Ok(json!({ "pages": pages, "ids": [], "drawnAsPictures": drawn }));
    };
    let holder = edit.holder(&parent)?;
    if brought.pages.len() > 1 {
        return Err(invalid(format!(
            "the file has {} pages, and one goes into a page, a frame or a group: name it with `pages`, or leave `parent` out",
            brought.pages.len()
        )));
    }
    if holder.lays_out && (place.x.is_some() || place.y.is_some()) {
        return Err(invalid("`parent` lays out its layers itself (`layout`): leave `frame.x` and `frame.y` out"));
    }
    edit.room(count + 2)?;
    let page = brought
        .pages
        .into_iter()
        .next()
        .map(with_background)
        .filter(|page| !page.layers.is_empty())
        .ok_or_else(|| invalid("there is nothing to see in the file"))?;
    let size = page.size;
    let scale = match (place.width, place.height) {
        (Some(width), Some(height)) => (width / size.width).min(height / size.height),
        (Some(width), None) => width / size.width,
        (None, Some(height)) => height / size.height,
        // As large as it is, but no larger than what it lies in.
        (None, None) => {
            let fits = (holder.size.width / size.width).min(holder.size.height / size.height);
            if fits > 0.0 { fits.min(1.0) } else { 1.0 }
        }
    };
    let mut layer = as_one(page).ok_or_else(|| invalid("there is nothing to see in the file"))?;
    if holder.depth + layer.depth() - 1 > MAX_DEPTH {
        return Err(invalid(format!("a layer would lie more than {MAX_DEPTH} deep")));
    }
    if !(scale.is_finite() && scale > 0.0) {
        return Err(given.wrong("frame", "leaves no room: `width` and `height` are above 0"));
    }
    if scale != 1.0 {
        layer.scaled(scale);
    }
    layer.position = if holder.lays_out {
        Point::default()
    } else {
        Point { x: layer.position.x + place.x.unwrap_or(0.0), y: layer.position.y + place.y.unwrap_or(0.0) }
    };
    let held = edit.tx.list_items(&holder.id, "layers")?.len();
    let at = given.whole("index", 0, held as i64)?.map_or(held, |at| at as usize);
    let id = edit.put_new(&layer, &holder.id, at, &mut drawn)?;
    Ok(json!({ "pages": [], "ids": [typed(types::LAYER, &id)], "drawnAsPictures": drawn }))
}

/// The families the words of the file are set in that no font here has.
pub fn missing_fonts(brought: &Brought) -> Vec<String> {
    let mut families = BTreeSet::new();
    let book = kition_design_text::fonts::book();
    brought.each(&mut |layer| {
        let parts = layer.fields.get("ranges").and_then(Value::as_array).into_iter().flatten().filter_map(|range| range.get("fontFamily"));
        for family in layer.fields.get("fontFamily").into_iter().chain(parts).filter_map(Value::as_str) {
            let is_ours = kition_design_text::fonts::PACKAGE.iter().any(|font| font.is_named(family));
            if !is_ours && !book.has(family) && !book.can_lend(family) {
                families.insert(family.to_owned());
            }
        }
    });
    families.into_iter().collect()
}
