//! The design as Rust values, read from the KDM state. What a layer of a page of another size leaves
//! out is taken from the layer it came from, and a brand color or a text style from what it names, so
//! whoever draws, lays out or checks a design reads finished values.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use kition_kit::kdm::asset::AssetRef;
use kition_kit::kdm::{KdmState, ObjectId};
use serde_json::{Map, Value, json};

use crate::validate::larger;
use crate::{MAX_DEPTH, root_id};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Frame,
    Group,
    Shape,
    Text,
    Image,
    Code,
}

impl Kind {
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "frame" => Self::Frame,
            "group" => Self::Group,
            "shape" => Self::Shape,
            "text" => Self::Text,
            "image" => Self::Image,
            "code" => Self::Code,
            _ => return None,
        })
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::Group => "group",
            Self::Shape => "shape",
            Self::Text => "text",
            Self::Image => "image",
            Self::Code => "code",
        }
    }

    /// Whether layers lie in it.
    pub const fn holds_layers(self) -> bool {
        matches!(self, Self::Frame | Self::Group)
    }
}

/// How words look: a layer's, or those of a part of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub family: String,
    pub weight: u16,
    pub size: f64,
    /// `kdm.Color`.
    pub color: Value,
    /// Added after each letter, in font sizes.
    pub letter_spacing: f64,
}

/// A part of a text that looks otherwise: characters `start..end`.
#[derive(Clone, Debug, PartialEq)]
pub struct Range {
    pub start: usize,
    pub end: usize,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub text: String,
    pub look: Look,
    pub ranges: Vec<Range>,
    pub align: String,
    pub vertical_align: String,
    pub line_spacing: f64,
}

/// A layer, with everything it leaves out filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: ObjectId,
    pub kind: Kind,
    pub name: String,
    pub position: Point,
    pub size: Size,
    pub rotation: f64,
    pub opacity: f64,
    pub blend: String,
    pub hidden: bool,
    pub locked: bool,
    /// `office.Fill`, a brand color in its place already taken.
    pub fill: Option<Value>,
    pub stroke: Option<Value>,
    pub effects: Option<Value>,
    /// Top left, top right, bottom right, bottom left.
    pub corners: [f64; 4],
    pub geometry: Option<Value>,
    pub words: Option<Words>,
    pub asset: Option<AssetRef>,
    pub crop: Option<Value>,
    pub focus: Point,
    /// What a code says; empty for any other layer.
    pub content: String,
    pub layout: Option<Layout>,
    /// What its width and its height follow.
    pub sizing: [Sizing; 2],
    pub clip: bool,
    pub ignored: BTreeSet<String>,
    pub source: Option<ObjectId>,
    /// The fields it holds itself, as they are stored; what is not here is a default or its source's.
    pub own: Map<String, Value>,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sizing {
    #[default]
    Fixed,
    Hug,
    Fill,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Start,
    Center,
    End,
    /// Along the direction: the room left goes between the layers.
    SpaceBetween,
    /// Across a row: the first lines of the words are on one line.
    Baseline,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub vertical: bool,
    pub gap: f64,
    /// Left, top, right, bottom.
    pub padding: [f64; 4],
    pub align: Place,
    pub distribute: Place,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: ObjectId,
    pub name: String,
    pub size: Size,
    pub fill: Option<Value>,
    pub source: Option<ObjectId>,
    pub own: Map<String, Value>,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    pub id: ObjectId,
    pub name: String,
    pub color: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub id: ObjectId,
    pub name: String,
    /// What it sets, as stored.
    pub own: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Design {
    pub name: String,
    pub pages: Vec<Page>,
    pub swatches: Vec<Swatch>,
    pub text_styles: Vec<TextStyle>,
}

/// The view of a design.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesignModel {
    design: Design,
}

impl std::ops::Deref for DesignModel {
    type Target = Design;
    fn deref(&self) -> &Design {
        &self.design
    }
}

/// The font of words that name none, and its size.
pub const DEFAULT_FAMILY: &str = "Noto Sans SC";
pub const DEFAULT_SIZE: f64 = 32.0;
pub const DEFAULT_LINE_SPACING: f64 = 1.3;

/// Every field of a layer that may be left out, or is its place.
pub const LAYER_FIELDS: [&str; 37] = [
    "name",
    "position",
    "size",
    "rotation",
    "opacity",
    "blendMode",
    "hidden",
    "locked",
    "fill",
    "fillSwatch",
    "stroke",
    "strokeSwatch",
    "effects",
    "corners",
    "geometry",
    "text",
    "textStyle",
    "fontFamily",
    "fontWeight",
    "fontSize",
    "color",
    "colorSwatch",
    "align",
    "verticalAlign",
    "lineSpacing",
    "letterSpacing",
    "ranges",
    "sourceScale",
    "asset",
    "crop",
    "focus",
    "layout",
    "sizing",
    "clip",
    "ignoredChecks",
    "source",
    "kind",
];

/// Fields that are one choice: a layer that sets one of a pair leaves its source's other out.
const PAIRS: [(&str, &str); 2] = [("fill", "fillSwatch"), ("color", "colorSwatch")];

/// What a layer never takes from the one it came from: each size has its own.
const NEVER_FOLLOWED: [&str; 5] = ["hidden", "locked", "sourceScale", "source", "ignoredChecks"];

fn number(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|number| number.is_finite())
}

fn member(value: Option<&Value>, name: &str) -> f64 {
    number(value.and_then(|value| value.get(name))).unwrap_or(0.0)
}

fn word(value: Option<&Value>) -> Option<String> {
    value?.as_str().map(str::to_owned)
}

fn stored(state: &KdmState, id: &ObjectId, names: &[&str]) -> Map<String, Value> {
    let read = |name: &&str| Some(((*name).to_owned(), state.get(id, name).ok().filter(|value| !value.is_null())?));
    names.iter().filter_map(read).collect()
}

struct Reader<'a> {
    state: &'a KdmState,
    swatches: BTreeMap<String, Value>,
    styles: BTreeMap<String, Map<String, Value>>,
    /// The stored fields of every layer that was read, for the layers that came from it.
    held: HashMap<ObjectId, Map<String, Value>>,
}

impl Reader<'_> {
    fn fields(&mut self, id: &ObjectId) -> Map<String, Value> {
        self.held.entry(id.clone()).or_insert_with(|| stored(self.state, id, &LAYER_FIELDS)).clone()
    }

    /// The color a reference names; none when it names nothing.
    fn swatch(&self, value: Option<&Value>) -> Option<Value> {
        self.swatches.get(value?.as_str()?).cloned()
    }

    fn fill(&self, fields: &Map<String, Value>) -> Option<Value> {
        self.swatch(fields.get("fillSwatch")).map(|color| json!({ "color": color })).or_else(|| fields.get("fill").cloned())
    }

    /// `own` with what it leaves out from the layer it came from, as much larger as it says.
    fn followed(&mut self, own: &Map<String, Value>) -> Map<String, Value> {
        let Some(source) = own.get("source").and_then(Value::as_str).map(ObjectId::from_string).filter(|id| self.state.exists(id)) else {
            return own.clone();
        };
        let mut all = self.fields(&source);
        all.retain(|name, _| !NEVER_FOLLOWED.contains(&name.as_str()));
        for (one, other) in PAIRS {
            if own.contains_key(one) || own.contains_key(other) {
                all.remove(one);
                all.remove(other);
            }
        }
        // The size of a text that has none of its own is that of its style, or the default.
        let style = all.get("textStyle").and_then(Value::as_str).and_then(|id| self.styles.get(id));
        let size = || style.and_then(|style| style.get("fontSize")).cloned().unwrap_or(json!(DEFAULT_SIZE));
        let is_text = all.get("kind").and_then(Value::as_str) == Some("text");
        if is_text && !all.contains_key("fontSize") && !own.contains_key("textStyle") {
            let size = size();
            all.insert("fontSize".into(), size);
        }
        let scale = number(own.get("sourceScale")).unwrap_or(1.0);
        let mut all: Map<String, Value> = all.into_iter().map(|(name, value)| (name.clone(), larger(&name, value, scale))).collect();
        all.extend(own.clone());
        all
    }

    fn look(&self, fields: &Map<String, Value>, base: Option<&Look>) -> Look {
        let color = self.swatch(fields.get("colorSwatch")).or_else(|| fields.get("color").cloned());
        Look {
            family: word(fields.get("fontFamily")).or_else(|| base.map(|base| base.family.clone())).unwrap_or_else(|| DEFAULT_FAMILY.to_owned()),
            weight: number(fields.get("fontWeight")).map(|weight| weight as u16).or(base.map(|base| base.weight)).unwrap_or(400),
            size: number(fields.get("fontSize")).or(base.map(|base| base.size)).unwrap_or(DEFAULT_SIZE),
            color: color.or_else(|| base.map(|base| base.color.clone())).unwrap_or_else(|| json!({ "rgb": "#000000" })),
            letter_spacing: number(fields.get("letterSpacing")).or(base.map(|base| base.letter_spacing)).unwrap_or(0.0),
        }
    }

    fn words(&self, fields: &Map<String, Value>) -> Words {
        let style = fields.get("textStyle").and_then(Value::as_str).and_then(|id| self.styles.get(id));
        let mut all = style.cloned().unwrap_or_default();
        if fields.contains_key("color") || fields.contains_key("colorSwatch") {
            all.remove("color");
            all.remove("colorSwatch");
        }
        all.extend(fields.clone());
        let look = self.look(&all, None);
        let text = word(all.get("text")).unwrap_or_default();
        let count = text.chars().count();
        let ranges = all.get("ranges").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let range = |range: &Value| {
            let at = |name: &str| range.get(name).and_then(Value::as_u64).map(|at| (at as usize).min(count));
            let (start, end) = (at("start")?, at("end")?);
            (start < end).then(|| Range { start, end, look: self.look(range.as_object().unwrap_or(&Map::new()), Some(&look)) })
        };
        Words {
            ranges: ranges.iter().filter_map(range).collect(),
            align: word(all.get("align")).unwrap_or_else(|| "left".to_owned()),
            vertical_align: word(all.get("verticalAlign")).unwrap_or_else(|| "top".to_owned()),
            line_spacing: number(all.get("lineSpacing")).unwrap_or(DEFAULT_LINE_SPACING),
            look,
            text,
        }
    }

    fn layers(&mut self, holder: &ObjectId, depth: usize) -> Vec<Layer> {
        if depth > MAX_DEPTH {
            return Vec::new();
        }
        let ids = self.state.list(holder, "layers").unwrap_or_default();
        ids.into_iter().filter(|id| self.state.exists(id)).filter_map(|id| self.layer(id, depth)).collect()
    }

    fn layer(&mut self, id: ObjectId, depth: usize) -> Option<Layer> {
        let own = self.fields(&id);
        let kind = Kind::parse(own.get("kind")?.as_str()?)?;
        let all = self.followed(&own);
        let layers = if kind.holds_layers() { self.layers(&id, depth + 1) } else { Vec::new() };
        let mut stroke = all.get("stroke").cloned();
        if let (Some(Value::Object(stroke)), Some(color)) = (&mut stroke, self.swatch(all.get("strokeSwatch"))) {
            stroke.remove("fill");
            stroke.remove("none");
            stroke.insert("color".into(), color);
        }
        let corners = all.get("corners");
        let flag = |name: &str| all.get(name).and_then(Value::as_bool).unwrap_or(false);
        Some(Layer {
            kind,
            name: word(all.get("name")).unwrap_or_default(),
            position: Point { x: member(all.get("position"), "x"), y: member(all.get("position"), "y") },
            size: Size { width: member(all.get("size"), "width"), height: member(all.get("size"), "height") },
            rotation: number(all.get("rotation")).unwrap_or(0.0),
            opacity: number(all.get("opacity")).unwrap_or(1.0),
            blend: word(all.get("blendMode")).unwrap_or_else(|| "normal".to_owned()),
            hidden: flag("hidden"),
            locked: flag("locked"),
            fill: self.fill(&all),
            stroke,
            effects: all.get("effects").cloned(),
            corners: ["topLeft", "topRight", "bottomRight", "bottomLeft"].map(|corner| member(corners, corner).max(0.0)),
            geometry: all.get("geometry").cloned(),
            words: (kind == Kind::Text).then(|| self.words(&all)),
            asset: all.get("asset").and_then(|asset| serde_json::from_value(asset.clone()).ok()),
            crop: all.get("crop").cloned(),
            focus: all.get("focus").map_or(Point { x: 0.5, y: 0.5 }, |focus| Point { x: member(Some(focus), "x"), y: member(Some(focus), "y") }),
            content: word(all.get("text").filter(|_| kind == Kind::Code)).unwrap_or_default(),
            layout: all.get("layout").map(layout),
            sizing: ["horizontal", "vertical"].map(|side| sizing(all.get("sizing").and_then(|sizing| sizing.get(side)))),
            clip: flag("clip"),
            ignored: all.get("ignoredChecks").and_then(Value::as_array).into_iter().flatten().filter_map(|code| word(Some(code))).collect(),
            source: own.get("source").and_then(Value::as_str).map(ObjectId::from_string),
            own,
            layers,
            id,
        })
    }
}

fn sizing(value: Option<&Value>) -> Sizing {
    match value.and_then(Value::as_str) {
        Some("hug") => Sizing::Hug,
        Some("fill") => Sizing::Fill,
        _ => Sizing::Fixed,
    }
}

fn layout(value: &Value) -> Layout {
    let place = |name: &str| match value.get(name).and_then(Value::as_str) {
        Some("center") => Place::Center,
        Some("end") => Place::End,
        Some("spaceBetween") => Place::SpaceBetween,
        Some("baseline") => Place::Baseline,
        _ => Place::Start,
    };
    Layout {
        vertical: value.get("direction").and_then(Value::as_str) == Some("vertical"),
        gap: member(Some(value), "gap").max(0.0),
        padding: ["left", "top", "right", "bottom"].map(|side| member(value.get("padding"), side).max(0.0)),
        align: place("align"),
        distribute: place("distribute"),
    }
}

impl DesignModel {
    pub fn read(state: &KdmState) -> Self {
        let root = root_id();
        let objects = |field: &str| -> Vec<ObjectId> {
            let ids = state.list(&root, field).unwrap_or_default();
            ids.into_iter().filter(|id| state.exists(id)).collect()
        };
        let text = |id: &ObjectId| state.get(id, "name").ok().and_then(|name| word(Some(&name))).unwrap_or_default();
        let swatch = |id: ObjectId| Swatch { name: text(&id), color: state.get(&id, "color").unwrap_or(Value::Null), id };
        let swatches: Vec<Swatch> = objects("swatches").into_iter().map(swatch).collect();
        let style_fields = ["fontFamily", "fontWeight", "fontSize", "color", "colorSwatch", "lineSpacing", "letterSpacing"];
        let style = |id: ObjectId| TextStyle { name: text(&id), own: stored(state, &id, &style_fields), id };
        let text_styles: Vec<TextStyle> = objects("textStyles").into_iter().map(style).collect();
        let mut reader = Reader {
            state,
            swatches: swatches.iter().map(|swatch| (swatch.id.as_str().to_owned(), swatch.color.clone())).collect(),
            styles: text_styles.iter().map(|style| (style.id.as_str().to_owned(), style.own.clone())).collect(),
            held: HashMap::new(),
        };
        let pages = objects("pages").into_iter().map(|id| {
            let own = stored(state, &id, &["name", "size", "fill", "fillSwatch", "source"]);
            let source = own.get("source").and_then(Value::as_str).map(ObjectId::from_string);
            let mut all = own.clone();
            if !own.contains_key("fill")
                && !own.contains_key("fillSwatch")
                && let Some(source) = &source
            {
                all.extend(stored(state, source, &["fill", "fillSwatch"]));
            }
            Page {
                name: word(own.get("name")).unwrap_or_default(),
                size: Size { width: member(own.get("size"), "width"), height: member(own.get("size"), "height") },
                fill: reader.fill(&all),
                layers: reader.layers(&id, 1),
                source,
                own,
                id,
            }
        });
        let pages = pages.collect();
        Self { design: Design { name: text(&root), pages, swatches, text_styles } }
    }
}

impl Design {
    pub fn page(&self, id: &ObjectId) -> Option<&Page> {
        self.pages.iter().find(|page| page.id == *id)
    }

    /// A layer wherever it is, with its page.
    pub fn layer(&self, id: &ObjectId) -> Option<(&Page, &Layer)> {
        self.pages.iter().find_map(|page| page.layers.iter().find_map(|layer| layer.find(id)).map(|layer| (page, layer)))
    }

    /// The pages that are other sizes of `page`.
    pub fn sizes_of<'a>(&'a self, page: &'a ObjectId) -> impl Iterator<Item = &'a Page> {
        self.pages.iter().filter(move |other| other.source.as_ref() == Some(page))
    }

    /// Every layer with its page, each after the one that holds it.
    pub fn every_layer(&self) -> Vec<(&Page, &Layer)> {
        let mut all = Vec::new();
        for page in &self.pages {
            for layer in &page.layers {
                layer.each(&mut |layer| all.push((page, layer)));
            }
        }
        all
    }
}

impl Layer {
    pub fn find(&self, id: &ObjectId) -> Option<&Layer> {
        if self.id == *id { Some(self) } else { self.layers.iter().find_map(|layer| layer.find(id)) }
    }

    /// `see` with this layer and every one in it.
    pub fn each<'a>(&'a self, see: &mut dyn FnMut(&'a Layer)) {
        see(self);
        for layer in &self.layers {
            layer.each(see);
        }
    }
}

impl Design {
    /// The page, the frame or the group a layer lies in.
    pub fn holder_of(&self, id: &ObjectId) -> Option<&ObjectId> {
        fn within<'a>(holder: &'a ObjectId, layers: &'a [Layer], id: &ObjectId) -> Option<&'a ObjectId> {
            if layers.iter().any(|layer| layer.id == *id) {
                return Some(holder);
            }
            layers.iter().find_map(|layer| within(&layer.id, &layer.layers, id))
        }
        self.pages.iter().find_map(|page| within(&page.id, &page.layers, id))
    }

    /// The page `id` is, or lies on.
    pub fn page_of(&self, id: &ObjectId) -> Option<&Page> {
        self.page(id).or_else(|| self.layer(id).map(|(page, _)| page))
    }
}
