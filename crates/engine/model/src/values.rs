//! The values a command writes: a look, a box, a layout. What is not one of these is refused with the form that is right.

use kition_design_kdm::view::LAYER_FIELDS;
use kition_design_kdm::{Kind, MAX_DISTANCE, Size};
use kition_kit::kdm::color::Color;
use kition_office_core::display::shown_rgb;
use kition_office_core::preset;
use kition_office_core::stored::{Effects, Fill, Geom, Line};
use serde_json::{Map, Value, json};

use crate::params::{Params, Result, bare};

/// The blend modes, as they are stored.
pub const BLEND_MODES: [&str; 16] = [
    "normal",
    "darken",
    "multiply",
    "colorBurn",
    "lighten",
    "screen",
    "colorDodge",
    "overlay",
    "softLight",
    "hardLight",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];
pub const ALIGNS: [&str; 4] = ["left", "center", "right", "justify"];
pub const VERTICAL_ALIGNS: [&str; 3] = ["top", "center", "bottom"];
pub const DIRECTIONS: [&str; 2] = ["horizontal", "vertical"];
pub const LAYOUT_ALIGNS: [&str; 4] = ["start", "center", "end", "baseline"];
pub const DISTRIBUTES: [&str; 4] = ["start", "center", "end", "spaceBetween"];
pub const SIZINGS: [&str; 3] = ["fixed", "hug", "fill"];

/// The parameters every kind of layer takes.
pub const COMMON: [&str; 14] = [
    "frame",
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
    "sizing",
    "ignoredChecks",
    "sourceScale",
];

/// The parameters of a text that are about its letters; a text style has them too, all but the last.
pub const LETTERS: [&str; 8] = ["fontFamily", "fontWeight", "fontSize", "color", "colorSwatch", "lineSpacing", "letterSpacing", "ranges"];

/// The parameters only a kind of layer has.
pub fn own(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Frame => &["corners", "layout", "clip"],
        Kind::Group => &[],
        Kind::Shape => &["corners", "geometry"],
        Kind::Text => &[
            "corners",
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
        ],
        Kind::Image => &["corners", "geometry", "crop", "focus"],
        Kind::Code => &["corners", "text"],
    }
}

/// A color there is a value for here.
pub fn color(given: &Params<'_>, key: &str) -> Result<Option<Value>> {
    let Some(value) = given.given(key) else { return Ok(None) };
    let read: Option<Color> = serde_json::from_value(value.clone()).ok();
    let read = read.filter(|color| shown_rgb(color, &|_| None).is_some());
    let read = read.and_then(|color| serde_json::to_value(color).ok());
    read.map(Some).ok_or_else(|| given.wrong(key, format!("is {value}: a color is {{\"rgb\": \"#RRGGBB\", \"alpha\": 1}}")))
}

/// The members of the values every kit writes in the same form, at any depth. A color tells its own.
const IN_FILL: [&str; 15] = [
    "color",
    "gradient",
    "none",
    "stops",
    "position",
    "angle",
    "path",
    "focus",
    "scaled",
    "tileRect",
    "rotateWithShape",
    "left",
    "top",
    "right",
    "bottom",
];
const IN_STROKE: [&str; 15] =
    ["width", "fill", "dash", "space", "cap", "join", "miterLimit", "compound", "penAlign", "head", "tail", "kind", "length", "background", "group"];
const IN_EFFECTS: [&str; 15] = [
    "shadow",
    "innerShadow",
    "glow",
    "softEdge",
    "color",
    "blur",
    "distance",
    "angle",
    "size",
    "align",
    "rotateWithShape",
    "scaleX",
    "scaleY",
    "skewX",
    "skewY",
];
const IN_GEOMETRY: [&str; 10] = ["preset", "adjust", "paths", "source", "d", "width", "height", "filled", "stroked", "shade"];

/// The first member of `value` that is none of `names`: reading the value would pass over it.
fn other<'a>(value: &'a Value, names: &[&[&str]]) -> Option<&'a str> {
    match value {
        Value::Object(members) => members.iter().find_map(|(name, inner)| {
            if !names.iter().any(|names| names.contains(&name.as_str())) {
                return Some(name.as_str());
            }
            // A color refuses what it does not know, and the guides of a shape have names of their own.
            if ["color", "adjust"].contains(&name.as_str()) { None } else { other(inner, names) }
        }),
        Value::Array(items) => items.iter().find_map(|item| other(item, names)),
        _ => None,
    }
}

/// Refuses a member that is none of `names`.
fn only(given: &Params<'_>, key: &str, names: &[&[&str]]) -> Result<()> {
    match given.given(key).and_then(|value| other(value, names)) {
        Some(name) => Err(given.wrong(key, format!("has a member `{name}`, which is not known there"))),
        None => Ok(()),
    }
}

fn shows(fill: &Fill) -> bool {
    let known = |color: &Color| shown_rgb(color, &|_| None).is_some();
    match fill {
        Fill::None => true,
        Fill::Solid(color) => known(color),
        Fill::Gradient(gradient) => gradient.stops.len() >= 2 && gradient.stops.iter().all(|stop| known(&stop.color)),
        Fill::Picture(_) | Fill::Pattern(_) | Fill::Group | Fill::Background => false,
    }
}

pub fn fill(given: &Params<'_>, key: &str) -> Result<Option<Value>> {
    let Some(value) = given.given(key) else { return Ok(None) };
    only(given, key, &[&IN_FILL])?;
    let read: Option<Fill> = serde_json::from_value(value.clone()).ok();
    let read = read.filter(shows).and_then(|fill| serde_json::to_value(fill).ok());
    read.map(Some).ok_or_else(|| {
        given.wrong(
            key,
            format!(
                "is {value}: it is {{\"color\": {{\"rgb\": \"#RRGGBB\"}}}}, {{\"gradient\": {{\"angle\": 90, \"stops\": [{{\"position\": 0, \"color\": {{\"rgb\": \"#RRGGBB\"}}}}, …]}}}} or {{\"none\": true}}; a picture is a layer of its own (image.add)"
            ),
        )
    })
}

fn stroke(given: &Params<'_>, key: &str) -> Result<Option<Value>> {
    let Some(value) = given.given(key) else { return Ok(None) };
    only(given, key, &[&IN_STROKE, &IN_FILL])?;
    let read: Option<Line> = serde_json::from_value(value.clone()).ok();
    let right = |line: &Line| line.fill.as_ref().is_none_or(shows) && line.width.is_none_or(|width| (0.0..=2_000.0).contains(&width));
    let read = read.filter(right).and_then(|line| serde_json::to_value(line).ok());
    read.map(Some).ok_or_else(|| {
        given.wrong(key, format!("is {value}: it is {{\"color\": {{\"rgb\": \"#RRGGBB\"}}, \"width\": 2}}, a width from 0 to 2000 points"))
    })
}

fn effects(given: &Params<'_>, key: &str) -> Result<Option<Value>> {
    let Some(value) = given.given(key) else { return Ok(None) };
    only(given, key, &[&IN_EFFECTS])?;
    let known = |effects: &Map<String, Value>| effects.keys().all(|name| ["shadow", "innerShadow", "glow", "softEdge"].contains(&name.as_str()));
    let read: Option<Effects> = value.as_object().filter(|effects| known(effects)).and_then(|_| serde_json::from_value(value.clone()).ok());
    let read = read.and_then(|effects| serde_json::to_value(effects).ok());
    read.map(Some).ok_or_else(|| {
        given.wrong(key, format!("is {value}: it has shadow, innerShadow, glow or softEdge; a shadow is {{\"color\": {{\"rgb\": \"#000000\", \"alpha\": 0.3}}, \"blur\": 20, \"distance\": 8, \"angle\": 90}}"))
    })
}

fn geometry(given: &Params<'_>, key: &str) -> Result<Option<Value>> {
    let Some(value) = given.given(key) else { return Ok(None) };
    only(given, key, &[&IN_GEOMETRY])?;
    let read: Option<Geom> = serde_json::from_value(value.clone()).ok();
    let known = |geometry: &Geom| match geometry {
        Geom::Preset { preset, .. } => preset::info(preset).is_some(),
        Geom::Custom { paths, .. } => kition_design_scene::svg::custom(paths, Size { width: 1.0, height: 1.0 }).is_some(),
    };
    let read = read.filter(known).and_then(|geometry| serde_json::to_value(geometry).ok());
    read.map(Some).ok_or_else(|| {
        given.wrong(
            key,
            format!(
                "is {value}: it is {{\"preset\": \"ellipse\"}} with a name such as rect, roundRect, ellipse, triangle, diamond, hexagon, star5, heart, rightArrow, wedgeRoundRectCallout or line, or {{\"paths\": [{{\"width\": 100, \"height\": 100, \"d\": \"M0 0L100 100\", \"filled\": true, \"stroked\": true}}]}}"
            ),
        )
    })
}

/// The members of an object, each a number in `range`; `all`: none may be left out.
fn numbers<const N: usize>(given: &Params<'_>, key: &'static str, names: [&'static str; N], range: (f64, f64), all: bool) -> Result<Option<Value>> {
    let Some(value) = given.given(key) else { return Ok(None) };
    let form = || {
        let members: Vec<String> = names.iter().map(|name| format!("\"{name}\": …")).collect();
        given.wrong(key, format!("is {value}: it is {{{}}}, numbers from {} to {}", members.join(", "), range.0, range.1))
    };
    let object = value.as_object().filter(|object| object.keys().all(|name| names.contains(&name.as_str()))).ok_or_else(form)?;
    let mut read = Map::new();
    for name in names {
        match object.get(name) {
            None if !all => {}
            member => {
                let number = member.and_then(Value::as_f64).filter(|number| (range.0..=range.1).contains(number)).ok_or_else(form)?;
                read.insert(name.to_owned(), json!(number));
            }
        }
    }
    Ok(Some(Value::Object(read)))
}

pub fn sizing(given: &Params<'_>) -> Result<Option<Value>> {
    let Some(sizing) = given.object("sizing")? else { return Ok(None) };
    sizing.only(&["horizontal", "vertical"])?;
    let side = |side: &str| -> Result<&str> { Ok(sizing.word(side, &SIZINGS)?.unwrap_or("fixed")) };
    Ok(Some(json!({ "horizontal": side("horizontal")?, "vertical": side("vertical")? })))
}

fn layout(given: &Params<'_>) -> Result<Option<Value>> {
    let Some(layout) = given.object("layout")? else { return Ok(None) };
    layout.only(&["direction", "gap", "padding", "align", "distribute"])?;
    let direction = layout.require("direction", layout.word("direction", &DIRECTIONS)?)?;
    let align = layout.word("align", &LAYOUT_ALIGNS)?;
    if align == Some("baseline") && direction == "vertical" {
        return Err(layout.wrong("align", "is baseline, which is for a horizontal layout: a vertical one takes start, center or end"));
    }
    let members = [
        ("direction", Some(json!(direction))),
        ("gap", layout.number("gap", 0.0, 10_000.0)?.map(Value::from)),
        ("padding", numbers(&layout, "padding", ["left", "top", "right", "bottom"], (0.0, 10_000.0), false)?),
        ("align", align.map(Value::from)),
        ("distribute", layout.word("distribute", &DISTRIBUTES)?.map(Value::from)),
    ];
    Ok(Some(members.into_iter().filter_map(|(name, value)| Some((name.to_owned(), value?))).collect()))
}

/// Parts of a text that look otherwise; `count` is how many characters the text has.
fn ranges(given: &Params<'_>, count: usize) -> Result<Option<Value>> {
    let Some(value) = given.given("ranges") else { return Ok(None) };
    let list = value.as_array().ok_or_else(|| given.wrong("ranges", "must be a list of objects"))?;
    let (mut read, mut from) = (Vec::with_capacity(list.len()), 0);
    for item in list {
        let range = Params::new(item).map_err(|_| given.wrong("ranges", "must be a list of objects"))?;
        range.only(&["start", "end", "fontFamily", "fontWeight", "fontSize", "color", "colorSwatch", "letterSpacing"])?;
        let at = |key: &str| -> Result<usize> { Ok(range.require(key, range.whole(key, 0, count as i64)?)? as usize) };
        let (start, end) = (at("start")?, at("end")?);
        if start >= end || start < from {
            return Err(given.wrong(
                "ranges",
                format!(
                    "has a part from {start} to {end}: parts are in order, do not overlap and end after they start; the text has {count} characters"
                ),
            ));
        }
        from = end;
        let mut members = Map::from_iter([("start".to_owned(), json!(start)), ("end".to_owned(), json!(end))]);
        for name in ["fontFamily", "fontWeight", "fontSize", "color", "colorSwatch", "letterSpacing"] {
            if let Some(value) = read_one(&range, name, 0)? {
                members.insert(name.to_owned(), value);
            }
        }
        read.push(Value::Object(members));
    }
    Ok(Some(Value::Array(read)))
}

/// The value of one parameter as it is stored; none when it is not given. A reference is not looked up here.
fn read_one(given: &Params<'_>, key: &'static str, count: usize) -> Result<Option<Value>> {
    let number = |least: f64, most: f64| Ok(given.number(key, least, most)?.map(Value::from));
    let word = |words: &[&'static str]| Ok(given.word(key, words)?.map(Value::from));
    match key {
        "rotation" => number(-360_000.0, 360_000.0).map(|turn| turn.and_then(|turn| turn.as_f64()).map(|turn| json!(turn.rem_euclid(360.0)))),
        "opacity" => number(0.0, 1.0),
        "blendMode" => word(&BLEND_MODES),
        "hidden" | "locked" | "clip" => Ok(given.flag(key)?.map(Value::from)),
        "fill" => fill(given, key),
        "stroke" => stroke(given, key),
        "effects" => effects(given, key),
        "color" => color(given, key),
        "geometry" => geometry(given, key),
        "layout" => layout(given),
        "sizing" => sizing(given),
        "corners" => numbers(given, key, ["topLeft", "topRight", "bottomRight", "bottomLeft"], (0.0, MAX_DISTANCE), true),
        "focus" => numbers(given, key, ["x", "y"], (0.0, 1.0), true),
        "crop" => {
            let crop = numbers(given, key, ["left", "top", "right", "bottom"], (0.0, 0.99), false)?;
            let cut = |one: &str, other: &str| [one, other].iter().filter_map(|side| crop.as_ref()?.get(side)?.as_f64()).sum::<f64>();
            if cut("left", "right") >= 1.0 || cut("top", "bottom") >= 1.0 {
                return Err(given.wrong(key, "cuts the whole picture off: left and right together, and top and bottom, are below 1"));
            }
            Ok(crop)
        }
        "fillSwatch" | "strokeSwatch" | "colorSwatch" | "textStyle" => Ok(given.opt_id(key)?.map(|id| json!(id.as_str()))),
        "text" => {
            let text = given.opt_text(key)?;
            if text.is_some_and(|text| text.chars().count() > MAX_TEXT) {
                return Err(given.wrong(key, format!("is longer than {MAX_TEXT} characters")));
            }
            Ok(text.map(|text| json!(text.replace("\r\n", "\n"))))
        }
        "fontFamily" => Ok(given.given(key).map(|_| given.title(key)).transpose()?.map(Value::from)),
        "fontWeight" => Ok(given.whole(key, 100, 900)?.map(Value::from)),
        "fontSize" => number(1.0, 5_000.0),
        "lineSpacing" => number(0.5, 5.0),
        "letterSpacing" => number(-0.5, 2.0),
        "sourceScale" => number(0.001, 1_000.0),
        "align" => word(&ALIGNS),
        "verticalAlign" => word(&VERTICAL_ALIGNS),
        "ranges" => ranges(given, count),
        "ignoredChecks" => {
            let codes = given.given(key).map(|value| value.as_array().filter(|codes| codes.iter().all(Value::is_string)));
            codes
                .map(|codes| codes.map(|codes| json!(codes)).ok_or_else(|| given.wrong(key, "must be a list of the codes of design_check")))
                .transpose()
        }
        _ => Err(given.wrong(key, "is not known here")),
    }
}

/// The most characters a text has.
pub const MAX_TEXT: usize = 20_000;

/// Fields that are one choice: writing one takes the other away.
const PAIRS: [(&str, &str); 2] = [("fill", "fillSwatch"), ("color", "colorSwatch")];

/// What `given` writes of `names`, `null` for what it takes away. `count`: how many characters the text has.
pub fn writes(given: &Params<'_>, names: &[&'static str], count: usize) -> Result<Vec<(&'static str, Value)>> {
    let mut all: Vec<(&'static str, Value)> = Vec::new();
    for name in names.iter().copied().filter(|name| *name != "frame") {
        if given.cleared(name) {
            all.push((name, Value::Null));
        } else if let Some(value) = read_one(given, name, count)? {
            all.push((name, value));
        }
    }
    for (one, other) in PAIRS {
        let has = |name: &str| all.iter().any(|(held, value)| *held == name && !value.is_null());
        match (has(one), has(other)) {
            (true, true) => return Err(given.wrong(other, format!("and `{one}` are both given: a layer has one of them"))),
            (true, false) if names.contains(&other) && !given.cleared(other) => all.push((other, Value::Null)),
            (false, true) if names.contains(&one) && !given.cleared(one) => all.push((one, Value::Null)),
            _ => {}
        }
    }
    debug_assert!(all.iter().all(|(name, _)| LAYER_FIELDS.contains(name)));
    Ok(all)
}

/// A box as it is given: any of its four numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

pub fn frame(given: &Params<'_>) -> Result<Frame> {
    let Some(frame) = given.object("frame")? else { return Ok(Frame::default()) };
    frame.only(&["x", "y", "width", "height"])?;
    Ok(Frame {
        x: frame.number("x", -MAX_DISTANCE, MAX_DISTANCE)?,
        y: frame.number("y", -MAX_DISTANCE, MAX_DISTANCE)?,
        width: frame.number("width", 0.0, MAX_DISTANCE)?,
        height: frame.number("height", 0.0, MAX_DISTANCE)?,
    })
}

/// The id a reference names, as it is stored, read as an id.
pub fn reference(value: &Value) -> Option<kition_kit::kdm::ObjectId> {
    value.as_str().map(bare)
}
