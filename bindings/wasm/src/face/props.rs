//! `node.set`'s members for an agent: one name and one value form for each, the names and forms
//! design_query reads in the layer's stored fields (`frame` aside: its stored form is a matrix,
//! which an agent never writes; it writes the box below, as design_inspect lists it). Every value
//! is checked against the kit's schema of the stored field before the engine sees it, and a
//! second name or a second value form is refused, naming the one way.

use std::sync::OnceLock;

use kition_design_doc::{Document, NodeId};
use serde_json::{Map, Value, json};

use super::ids;

/// The layer's members `node.set` takes, in the order the guide lists them.
pub(crate) const MEMBERS: &[&str] = &[
    "name",
    "hidden",
    "locked",
    "opacity",
    "frame",
    "fills",
    "strokes",
    "stroke",
    "effects",
    "corners",
    "layout",
    "childLayout",
    "constraints",
    "kind",
    "props",
    "text",
    "d",
];

/// Second names `node.set` once took, each with the one member that sets the same thing.
const SECOND_NAMES: &[(&str, &str)] = &[
    ("x", "frame.x"),
    ("y", "frame.y"),
    ("width", "frame.width"),
    ("height", "frame.height"),
    ("w", "frame.width"),
    ("h", "frame.height"),
    ("rotation", "frame.rotation"),
    ("fill", "fills, a list of paints: [{\"kind\": \"solid\", \"color\": {\"rgb\": \"#RRGGBB\"}}]"),
    ("strokeWeight", "stroke.weight"),
    ("strokeAlign", "stroke.align"),
    ("strokeSides", "stroke.sides [top, right, bottom, left]"),
    ("strokeTopWeight", "stroke.sides[0]"),
    ("strokeRightWeight", "stroke.sides[1]"),
    ("strokeBottomWeight", "stroke.sides[2]"),
    ("strokeLeftWeight", "stroke.sides[3]"),
    ("strokeCap", "stroke.capStart and stroke.capEnd"),
    ("startCap", "stroke.capStart"),
    ("endCap", "stroke.capEnd"),
    ("strokeJoin", "stroke.join"),
    ("miterLimit", "stroke.miterLimit"),
    ("miterAngle", "stroke.miterLimit (a ratio of the weight)"),
    ("dashes", "stroke.dashes"),
    ("widthProfile", "stroke.widthProfile"),
    ("brush", "stroke.brush"),
    ("strokeBrush", "stroke.brush"),
    ("cornerRadius", "corners {radii: [topLeft, topRight, bottomRight, bottomLeft]}, or one number for all four"),
    ("topLeftRadius", "corners.radii[0]"),
    ("topRightRadius", "corners.radii[1]"),
    ("bottomRightRadius", "corners.radii[2]"),
    ("bottomLeftRadius", "corners.radii[3]"),
    ("cornerSmoothing", "corners.smoothing"),
    ("blend", "props.blend"),
    ("blendMode", "props.blend"),
    ("clip", "props.clip"),
    ("clipsContent", "props.clip"),
    ("isMask", "props.isMask"),
    ("maskType", "props.maskType"),
    ("grids", "props.grids"),
    ("layoutGrids", "props.grids"),
    ("exports", "props.exports"),
    ("exportSettings", "props.exports"),
    ("constrainProportions", "props.constrainProportions"),
    ("pluginData", "props.pluginData"),
    ("booleanOperation", "bool.combine {ids, operation} on the operands, or props.boolOp on one operand"),
    ("operandOperation", "props.boolOp"),
    ("layoutMode", "layout.mode"),
    ("wrap", "layout.wrap"),
    ("gap", "layout.gap"),
    ("itemSpacing", "layout.gap"),
    ("columnGap", "layout.gap"),
    ("crossGap", "layout.crossGap"),
    ("counterAxisSpacing", "layout.crossGap"),
    ("rowGap", "layout.crossGap"),
    ("padding", "layout.padding [top, right, bottom, left]"),
    ("paddingTop", "layout.padding[0]"),
    ("paddingRight", "layout.padding[1]"),
    ("paddingBottom", "layout.padding[2]"),
    ("paddingLeft", "layout.padding[3]"),
    ("paddingHorizontal", "layout.padding[1] and layout.padding[3]"),
    ("paddingVertical", "layout.padding[0] and layout.padding[2]"),
    ("mainAlign", "layout.mainAlign"),
    ("primaryAxisAlignItems", "layout.mainAlign"),
    ("crossAlign", "layout.crossAlign"),
    ("counterAxisAlignItems", "layout.crossAlign"),
    ("contentAlign", "layout.contentAlign"),
    ("counterAxisAlignContent", "layout.contentAlign"),
    ("gridColumns", "layout.gridColumns"),
    ("gridRows", "layout.gridRows"),
    ("columnTracks", "layout.columnTracks"),
    ("gridColumnTracks", "layout.columnTracks"),
    ("rowTracks", "layout.rowTracks"),
    ("gridRowTracks", "layout.rowTracks"),
    ("strokesIncluded", "layout.strokesIncluded"),
    ("reverseZ", "layout.reverseZ"),
    ("sizingH", "childLayout.sizingH"),
    ("layoutSizingHorizontal", "childLayout.sizingH"),
    ("sizingV", "childLayout.sizingV"),
    ("layoutSizingVertical", "childLayout.sizingV"),
    ("absolute", "childLayout.absolute"),
    ("ignoreAutoLayout", "childLayout.absolute"),
    ("minWidth", "childLayout.minWidth"),
    ("maxWidth", "childLayout.maxWidth"),
    ("minHeight", "childLayout.minHeight"),
    ("maxHeight", "childLayout.maxHeight"),
    ("gridColumn", "childLayout.gridColumn"),
    ("gridColumnAnchorIndex", "childLayout.gridColumn"),
    ("gridRow", "childLayout.gridRow"),
    ("gridRowAnchorIndex", "childLayout.gridRow"),
    ("gridColumnSpan", "childLayout.gridColumnSpan"),
    ("gridRowSpan", "childLayout.gridRowSpan"),
    ("gridAlignH", "childLayout.gridAlignH"),
    ("gridChildHorizontalAlign", "childLayout.gridAlignH"),
    ("gridAlignV", "childLayout.gridAlignV"),
    ("gridChildVerticalAlign", "childLayout.gridAlignV"),
    ("characters", "text"),
    ("path", "d (SVG path data)"),
    ("pointCount", "kind.count"),
    ("innerRadius", "kind.innerRatio"),
    ("ratio", "kind.innerRatio"),
    ("arcStart", "kind.start"),
    ("arcSweep", "kind.sweep"),
    ("arcInner", "kind.inner"),
    ("textAlign", "kind.align"),
    ("textAlignVertical", "kind.verticalAlign"),
    ("textAutoResize", "kind.autoResize"),
    ("paragraphSpacing", "kind.paragraphSpacing"),
    ("paragraphIndent", "kind.paragraphIndent"),
    ("listSpacing", "kind.listSpacing"),
    ("hangingPunctuation", "kind.hangingPunctuation"),
    ("hangingList", "kind.hangingList"),
    ("leadingTrim", "kind.leadingTrim"),
    ("maxLines", "kind.maxLines"),
    ("features", "kind.features"),
    ("textFeatures", "kind.features"),
    ("fontFeatures", "kind.features"),
    ("openTypeFeatures", "kind.features"),
    ("description", "kind.description"),
    ("sectionContentsHidden", "kind.contentsHidden"),
];

/// Text style members, which `text.style` writes (a range, or the whole text without one).
const TEXT_STYLE: &[&str] = &[
    "fontFamily",
    "fontStyle",
    "fontWeight",
    "fontSize",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationOffset",
    "textDecorationSkipInk",
    "textDecorationColor",
    "textCase",
    "hyperlink",
    "textFills",
    "fontVariations",
    "variationSettings",
    "listStyle",
    "indentation",
];

/// The kit's schema of its stored fields (`model/schema.json`), read once.
fn schema() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| serde_json::from_str(include_str!("../../../../crates/kdm/kdm-model/model/schema.json")).unwrap_or(Value::Null))
}

/// The stored definition `name` (`AutoLayout`, `BlendMode`).
fn definition(name: &str) -> Option<&'static Value> {
    schema().get("definitions").and_then(|d| d.get(name))
}

/// Checks `value` (at `at`) against the stored form `spec` (a definition, or a member's spec):
/// the members it lists and no other, the words it allows and no other. Shared types (`kdm.Color`)
/// are checked by the engine.
fn check(value: &Value, spec: &Value, at: &str) -> Result<(), String> {
    if let Some(name) = spec.get("type").and_then(Value::as_str) {
        return match definition(name) {
            Some(def) => check(value, def, at),
            None => Ok(()),
        };
    }
    if let Some(words) = spec.get("values").and_then(Value::as_array) {
        return if words.contains(value) {
            Ok(())
        } else {
            Err(format!("`{at}` is {value}: it is one of {}", words.iter().map(Value::to_string).collect::<Vec<_>>().join(", ")))
        };
    }
    if let Some(kind) = spec.get("kind").and_then(Value::as_str) {
        let fits = match kind {
            "number" => value.as_f64().is_some_and(f64::is_finite),
            "integer" => value.as_i64().is_some(),
            "boolean" => value.is_boolean(),
            "string" => value.is_string(),
            _ => true,
        };
        return if fits { Ok(()) } else { Err(format!("`{at}` is {value}: it is a {kind}")) };
    }
    if let Some(items) = spec.get("items") {
        let list = value.as_array().ok_or_else(|| format!("`{at}` is {value}: it is a list"))?;
        return list.iter().enumerate().try_for_each(|(i, item)| check(item, items, &format!("{at}[{i}]")));
    }
    if let Some(tuple) = spec.get("tuple").and_then(Value::as_array) {
        let list =
            value.as_array().filter(|l| l.len() == tuple.len()).ok_or_else(|| format!("`{at}` is {value}: it is a list of {}", tuple.len()))?;
        return list.iter().zip(tuple).enumerate().try_for_each(|(i, (item, spec))| check(item, spec, &format!("{at}[{i}]")));
    }
    let members = spec.get("members").and_then(Value::as_object);
    if let Some(tag) = spec.get("tag").and_then(Value::as_str) {
        let object = value.as_object().ok_or_else(|| format!("`{at}` is {value}: it is an object with `{tag}`"))?;
        let variants = spec.get("variants").and_then(Value::as_object).ok_or_else(|| format!("`{at}`: no variants"))?;
        let word = object.get(tag).and_then(Value::as_str).ok_or_else(|| {
            format!(
                "`{at}` has no `{tag}`: it is one of {}",
                variants.keys().map(|k| format!("{{\"{tag}\": \"{k}\", …}}")).collect::<Vec<_>>().join(", ")
            )
        })?;
        let variant = variants.get(word).ok_or_else(|| {
            format!("`{at}.{tag}` is {word:?}: it is one of {}", variants.keys().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(", "))
        })?;
        let mut allowed: Map<String, Value> = members.cloned().unwrap_or_default();
        if let Some(own) = variant.get("members").and_then(Value::as_object) {
            allowed.extend(own.clone());
        }
        return check_members(object, &allowed, at, Some(tag));
    }
    if let Some(members) = members {
        let object = value
            .as_object()
            .ok_or_else(|| format!("`{at}` is {value}: it is an object {{{}}}", members.keys().cloned().collect::<Vec<_>>().join(", ")))?;
        return check_members(object, members, at, None);
    }
    Ok(())
}

fn check_members(object: &Map<String, Value>, members: &Map<String, Value>, at: &str, tag: Option<&str>) -> Result<(), String> {
    for (key, value) in object {
        if Some(key.as_str()) == tag {
            continue;
        }
        if key == "*" {
            continue;
        }
        let spec = members.get(key).or_else(|| members.get("*")).ok_or_else(|| {
            format!("`{at}` has `{key}`, which it does not take: it takes {}", members.keys().cloned().collect::<Vec<_>>().join(", "))
        })?;
        if value.is_null() && spec.get("optional").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        check(value, spec, &format!("{at}.{key}"))?;
    }
    Ok(())
}

/// The members of a stored definition, for the groups `node.set` writes member by member.
fn members_of(name: &str) -> Map<String, Value> {
    definition(name).and_then(|d| d.get("members")).and_then(Value::as_object).cloned().unwrap_or_default()
}

/// The four sides, in the order of the stored `[top, right, bottom, left]`.
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
/// Four corners by name.
const CORNERS: [&str; 4] = ["topLeft", "topRight", "bottomRight", "bottomLeft"];

fn number(value: &Value, at: &str) -> Result<f64, String> {
    value.as_f64().filter(|v| v.is_finite()).ok_or_else(|| format!("`{at}` is {value}: it is a number"))
}

/// `[top, right, bottom, left]` as `(side, number)` pairs.
fn sides(value: &Value, at: &str) -> Result<Vec<(&'static str, f64)>, String> {
    let wrong = || format!("`{at}` is {value}: it is `[top, right, bottom, left]` in px, as design_query reads it");
    let items = value.as_array().filter(|items| items.len() == SIDES.len()).ok_or_else(wrong)?;
    SIDES.iter().zip(items).enumerate().map(|(i, (side, v))| number(v, &format!("{at}[{i}]")).map(|n| (*side, n))).collect()
}

/// What a `node.set` from an agent asks of one layer: the engine's `props`, and the frame when it
/// gives one (the box, written after the other members).
pub(crate) struct EngineSet {
    pub props: Map<String, Value>,
    pub frame: Option<Frame>,
    pub text: Option<String>,
}

/// A layer's box in its parent's space: the unturned box, turned clockwise about its centre,
/// mirrored about its centre (decision D2).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub rotation: Option<f64>,
    pub flip_h: Option<bool>,
    pub flip_v: Option<bool>,
}

/// The members of `frame`.
pub(crate) const FRAME: [&str; 7] = ["x", "y", "width", "height", "rotation", "flipH", "flipV"];

pub(crate) fn frame_of(value: &Value, at: &str) -> Result<Frame, String> {
    let object = value.as_object().ok_or_else(|| {
        format!("`{at}` is {value}: it is {{x, y, width, height, rotation?, flipH?, flipV?}} in px and degrees, in the parent's space")
    })?;
    if let Some(other) = object.keys().find(|k| !FRAME.contains(&k.as_str())) {
        return Err(format!("`{at}` has `{other}`: a frame is {{x, y, width, height, rotation?, flipH?, flipV?}}"));
    }
    let num = |key: &str| object.get(key).map(|v| number(v, &format!("{at}.{key}"))).transpose();
    let flag = |key: &str| object.get(key).map(|v| v.as_bool().ok_or_else(|| format!("`{at}.{key}` is {v}: it is true or false"))).transpose();
    let frame = Frame {
        x: num("x")?,
        y: num("y")?,
        width: num("width")?,
        height: num("height")?,
        rotation: num("rotation")?,
        flip_h: flag("flipH")?,
        flip_v: flag("flipV")?,
    };
    for (key, side) in [("width", frame.width), ("height", frame.height)] {
        if side.is_some_and(|s| s < 0.0) {
            return Err(format!("`{at}.{key}` is negative: a size is 0 or more px; mirror with flipH or flipV"));
        }
    }
    Ok(frame)
}

/// The members of `kind` a layer of each kind takes: `(kind, member, engine key)`.
const KIND_MEMBERS: &[(&str, &str, &str)] = &[
    ("polygon", "count", "pointCount"),
    ("star", "count", "pointCount"),
    ("star", "innerRatio", "innerRadius"),
    ("ellipse", "start", "arcStart"),
    ("ellipse", "sweep", "arcSweep"),
    ("ellipse", "inner", "arcInner"),
    ("text", "align", "textAlign"),
    ("text", "verticalAlign", "textAlignVertical"),
    ("text", "autoResize", "textAutoResize"),
    ("text", "paragraphSpacing", "paragraphSpacing"),
    ("text", "paragraphIndent", "paragraphIndent"),
    ("text", "listSpacing", "listSpacing"),
    ("text", "hangingPunctuation", "hangingPunctuation"),
    ("text", "hangingList", "hangingList"),
    ("text", "leadingTrim", "leadingTrim"),
    ("text", "maxLines", "maxLines"),
    ("text", "features", "features"),
    ("section", "contentsHidden", "sectionContentsHidden"),
    ("component", "description", "description"),
    ("componentSet", "description", "description"),
    ("instance", "props", "componentProperties"),
];

/// The members of `layout` and their engine keys (`padding` aside).
const LAYOUT: &[(&str, &str)] = &[
    ("mode", "layout"),
    ("wrap", "wrap"),
    ("gap", "gap"),
    ("crossGap", "crossGap"),
    ("mainAlign", "mainAlign"),
    ("crossAlign", "crossAlign"),
    ("contentAlign", "contentAlign"),
    ("gridColumns", "gridColumns"),
    ("gridRows", "gridRows"),
    ("columnTracks", "columnTracks"),
    ("rowTracks", "rowTracks"),
    ("strokesIncluded", "strokesIncluded"),
    ("reverseZ", "reverseZ"),
];

/// The members of `childLayout` and their engine keys.
const CHILD_LAYOUT: &[(&str, &str)] = &[
    ("sizingH", "sizingH"),
    ("sizingV", "sizingV"),
    ("absolute", "absolute"),
    ("minWidth", "minWidth"),
    ("maxWidth", "maxWidth"),
    ("minHeight", "minHeight"),
    ("maxHeight", "maxHeight"),
    ("gridColumn", "gridColumn"),
    ("gridRow", "gridRow"),
    ("gridColumnSpan", "gridColumnSpan"),
    ("gridRowSpan", "gridRowSpan"),
    ("gridAlignH", "gridAlignH"),
    ("gridAlignV", "gridAlignV"),
];

/// The members of `stroke` and their engine keys (`sides` aside).
const STROKE: &[(&str, &str)] = &[
    ("weight", "strokeWeight"),
    ("align", "strokeAlign"),
    ("capStart", "startCap"),
    ("capEnd", "endCap"),
    ("join", "strokeJoin"),
    ("miterLimit", "miterLimit"),
    ("dashes", "dashes"),
    ("widthProfile", "widthProfile"),
    ("brush", "brush"),
];

/// The members of `props` (the stored register of the layer's other values) and their engine keys.
const PROPS: &[(&str, &str)] = &[
    ("blend", "blend"),
    ("clip", "clip"),
    ("isMask", "isMask"),
    ("maskType", "maskType"),
    ("grids", "grids"),
    ("exports", "exports"),
    ("boolOp", "operandOperation"),
    ("constrainProportions", "constrainProportions"),
    ("pluginData", "pluginData"),
];

/// A list of paints in the engine's form: a pattern's `source`, the layer's id (`shape:<n>`) as
/// design_query reads it, as the layer's number.
fn engine_paints(doc: &Document, value: &Value, at: &str) -> Result<Value, String> {
    let mut value = value.clone();
    for (index, paint) in value.as_array_mut().into_iter().flatten().enumerate() {
        if paint.get("kind").and_then(Value::as_str) == Some("pattern")
            && let Some(source) = paint.get("source").cloned()
        {
            paint["source"] = Value::from(ids::engine_id(doc, &source, &format!("{at}[{index}].source"), ids::Names::Layer).map_err(refuse)?.0);
        }
    }
    Ok(value)
}

/// `props` with each pattern's `source` a premise plan reads as the layer's number (its
/// parameters' ids are the engine's numbers there) as the layer's id again, as an agent wrote it.
pub(crate) fn typed_sources(doc: &Document, props: &Map<String, Value>) -> Map<String, Value> {
    let mut props = props.clone();
    for key in ["fills", "strokes"] {
        for paint in props.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
            if paint.get("kind").and_then(Value::as_str) == Some("pattern")
                && let Some(n) = paint.get("source").and_then(Value::as_u64)
            {
                paint["source"] = ids::typed_value(doc, NodeId(n));
            }
        }
    }
    props
}

/// Whether two values are the same, a number by its value (`24` and `24.0`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

/// A layer's `kind` as design_query reads it (its stored register).
fn stored_kind(node: &kition_design_doc::Node) -> Map<String, Value> {
    let mut node = node.clone();
    if let kition_design_doc::NodeKind::Text(text) = &mut node.kind {
        *text = kition_design_kdm::text::canonical(text);
    }
    kition_design_kdm::fields::node_fields(&node, None)
        .ok()
        .and_then(|fields| fields.into_iter().find(|(field, _)| *field == "kind"))
        .and_then(|(_, kind)| kind.as_object().cloned())
        .unwrap_or_default()
}

/// A refusal of `node.set`'s `props`, naming the one way.
fn refuse(message: String) -> String {
    format!("invalid-params: node.set: {message}")
}

/// The engine's `props` for an agent's `node.set` `props` on layer `id` of `doc`.
pub(crate) fn engine_set(doc: &Document, id: NodeId, given: &Map<String, Value>) -> Result<EngineSet, String> {
    let node = doc.node(id).ok_or_else(|| format!("not-found: no layer {}", ids::typed(doc, id)))?;
    let mut out = Map::new();
    let mut frame = None;
    let mut text = None;
    for (key, value) in given {
        let at = format!("props.{key}");
        match key.as_str() {
            "name" => {
                value.as_str().ok_or_else(|| refuse(format!("`{at}` is {value}: it is a string")))?;
                out.insert("name".into(), value.clone());
            }
            "hidden" | "locked" => {
                value.as_bool().ok_or_else(|| refuse(format!("`{at}` is {value}: it is true or false")))?;
                out.insert(key.clone(), value.clone());
            }
            "opacity" => {
                let o = number(value, &at).map_err(refuse)?;
                if !(0.0..=1.0).contains(&o) {
                    return Err(refuse(format!("`{at}` is {o}: an opacity is 0 to 1 (0.5 is half)")));
                }
                out.insert("opacity".into(), value.clone());
            }
            "frame" => frame = Some(frame_of(value, &at).map_err(refuse)?),
            "fills" | "strokes" => {
                let spec = json!({ "items": { "type": "PaintValue" } });
                check(value, &spec, &at).map_err(|e| refuse(format!("{e}; a paint is written as design_query reads a fill's `paint`: {{\"kind\": \"solid\", \"color\": {{\"rgb\": \"#1F6F54\"}}}}, {{\"kind\": \"gradient\", \"shape\": \"linear\", \"stops\": [{{\"position\": 0, \"color\": …}}, …]}}")))?;
                out.insert(key.clone(), engine_paints(doc, value, &at)?);
            }
            "effects" => {
                check(value, &json!({ "items": { "type": "EffectValue" } }), &at).map_err(refuse)?;
                out.insert("effects".into(), value.clone());
            }
            "stroke" => {
                let object = value.as_object().ok_or_else(|| {
                    refuse(format!(
                        "`{at}` is {value}: it is {{weight, align, sides, capStart, capEnd, join, miterLimit, dashes, widthProfile, brush}}"
                    ))
                })?;
                let members = members_of("StrokeProps");
                for (member, v) in object {
                    let at = format!("{at}.{member}");
                    if member == "sides" {
                        for (side, n) in sides(v, &at).map_err(refuse)? {
                            out.insert(format!("stroke{}Weight", capital(side)), json!(n));
                        }
                        continue;
                    }
                    let (_, engine) = STROKE.iter().find(|(m, _)| m == member).ok_or_else(|| {
                        refuse(format!("`{at}` is no member of a stroke: it takes weight, align, sides, capStart, capEnd, join, miterLimit, dashes, widthProfile, brush"))
                    })?;
                    if let Some(spec) = members.get(member.as_str()) {
                        check(v, spec, &at).map_err(refuse)?;
                    }
                    out.insert((*engine).to_owned(), v.clone());
                }
            }
            "corners" => match value {
                Value::Number(_) => {
                    let r = number(value, &at).map_err(refuse)?;
                    out.insert("cornerRadius".into(), json!(r));
                }
                Value::Object(object) => {
                    for (member, v) in object {
                        let at = format!("{at}.{member}");
                        match member.as_str() {
                            "smoothing" => {
                                out.insert("cornerSmoothing".into(), json!(number(v, &at).map_err(refuse)?));
                            }
                            "radii" => {
                                let radii = v
                                    .as_array()
                                    .filter(|radii| radii.len() == CORNERS.len())
                                    .ok_or_else(|| refuse(format!("`{at}` is {v}: it is `[topLeft, topRight, bottomRight, bottomLeft]` in px")))?;
                                for (i, (corner, r)) in CORNERS.iter().zip(radii).enumerate() {
                                    out.insert(format!("{corner}Radius"), json!(number(r, &format!("{at}[{i}]")).map_err(refuse)?));
                                }
                            }
                            _ => {
                                return Err(refuse(format!(
                                    "`{at}` is no member of corners: they are {{radii: [topLeft, topRight, bottomRight, bottomLeft], smoothing?}}, as design_query reads them"
                                )));
                            }
                        }
                    }
                }
                _ => {
                    return Err(refuse(format!(
                        "`{at}` is {value}: it is {{radii: [topLeft, topRight, bottomRight, bottomLeft], smoothing?}} in px, or one number for all four"
                    )));
                }
            },
            "layout" => {
                if value.is_null() {
                    out.insert("layout".into(), Value::Null);
                    continue;
                }
                let object = value
                    .as_object()
                    .ok_or_else(|| refuse(format!("`{at}` is {value}: it is an auto layout {{mode, gap, padding, …}}, or null for none")))?;
                let members = members_of("AutoLayout");
                for (member, v) in object {
                    let at = format!("{at}.{member}");
                    if member == "padding" {
                        for (side, n) in sides(v, &at).map_err(refuse)? {
                            out.insert(format!("padding{}", capital(side)), json!(n));
                        }
                        continue;
                    }
                    let (_, engine) = LAYOUT.iter().find(|(m, _)| m == member).ok_or_else(|| {
                        refuse(format!("`{at}` is no member of an auto layout: it takes mode, wrap, gap, crossGap, padding, mainAlign, crossAlign, contentAlign, gridColumns, gridRows, columnTracks, rowTracks, strokesIncluded, reverseZ"))
                    })?;
                    if let Some(spec) = members.get(member.as_str()) {
                        check(v, spec, &at).map_err(refuse)?;
                    }
                    out.insert((*engine).to_owned(), v.clone());
                }
            }
            "childLayout" | "constraints" | "kind" | "props" => {
                let object = value.as_object().ok_or_else(|| refuse(format!("`{at}` is {value}: it is an object of its members")))?;
                let (definition, table): (&str, Vec<(&str, &str)>) = match key.as_str() {
                    "childLayout" => ("ChildLayout", CHILD_LAYOUT.to_vec()),
                    "constraints" => ("Constraints", vec![("horizontal", "horizontal"), ("vertical", "vertical")]),
                    "props" => ("NodeProps", PROPS.to_vec()),
                    _ => {
                        let word = node.kind.word();
                        if let Some(tag) = object.get("kind")
                            && tag.as_str() != Some(word)
                        {
                            return Err(refuse(format!(
                                "`{at}.kind` is {tag}, and the layer is a {word}: a layer's kind stays; leave `kind.kind` out"
                            )));
                        }
                        ("", KIND_MEMBERS.iter().filter(|(k, _, _)| *k == word).map(|(_, m, e)| (*m, *e)).collect())
                    }
                };
                let members = members_of(definition);
                let mut constraints = Map::new();
                for (member, v) in object {
                    if key == "kind" && member == "kind" {
                        continue;
                    }
                    let at = format!("{at}.{member}");
                    // A member of the kind no write sets (a text's base `style`), written as
                    // design_query reads it, changes nothing.
                    if key == "kind"
                        && table.iter().all(|(m, _)| m != member)
                        && stored_kind(node).get(member.as_str()).is_some_and(|now| same(now, v))
                    {
                        continue;
                    }
                    let Some((_, engine)) = table.iter().find(|(m, _)| m == member) else {
                        if key == "kind" && member == "style" && node.kind.text().is_some() {
                            return Err(refuse(format!(
                                "`{at}` is the text's style, which text.style sets: text.style {{id, fontSize, fontStyle, …}}"
                            )));
                        }
                        let takes = table.iter().map(|(m, _)| *m).collect::<Vec<_>>().join(", ");
                        return Err(refuse(if takes.is_empty() {
                            format!("`{at}`: a {} layer's kind has no member to set", node.kind.word())
                        } else {
                            format!("`{at}` is no member here: it takes {takes}")
                        }));
                    };
                    if let Some(spec) = members.get(member.as_str()) {
                        check(v, spec, &at).map_err(refuse)?;
                    }
                    if key == "constraints" {
                        constraints.insert(member.clone(), v.clone());
                    } else {
                        out.insert((*engine).to_owned(), v.clone());
                    }
                }
                if key == "constraints" {
                    let mut whole = serde_json::to_value(node.constraints).unwrap_or_else(|_| json!({}));
                    if let Value::Object(now) = &mut whole {
                        now.extend(constraints);
                    }
                    out.insert("constraints".into(), whole);
                }
            }
            "text" => {
                let words = value.as_str().ok_or_else(|| refuse(format!("`{at}` is {value}: it is the text's characters, a string")))?;
                if node.kind.text().is_none() {
                    return Err(refuse(format!("`{at}`: {} is a {}, not a text layer", ids::typed(doc, id), node.kind.word())));
                }
                text = Some(words.to_owned());
            }
            "d" => {
                value.as_str().ok_or_else(|| refuse(format!("`{at}` is {value}: it is SVG path data, \"M0 0 L10 0 Z\"")))?;
                out.insert("path".into(), value.clone());
            }
            other => {
                if let Some((_, one)) = SECOND_NAMES.iter().find(|(name, _)| *name == other) {
                    return Err(refuse(format!("`{other}` is not a member of node.set: use {one}")));
                }
                if TEXT_STYLE.contains(&other) {
                    return Err(refuse(format!("`{other}` is a text style: text.style {{id, {other}}} sets it (with start and end, for a range)")));
                }
                return Err(refuse(format!("`{other}` is not a member of node.set: it takes {}", MEMBERS.join(", "))));
            }
        }
    }
    Ok(EngineSet { props: out, frame, text })
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// `text.style`'s members: the mark names design_query reads in a text layer's `text`, each with
/// the engine's name and the stored form it is checked against.
const MARKS: &[(&str, &str, &str)] = &[
    ("fontFamily", "fontFamily", "string"),
    ("fontStyle", "fontStyle", "string"),
    ("fontSize", "fontSize", "number"),
    ("lineHeight", "lineHeight", "LineHeight"),
    ("letterSpacing", "letterSpacing", "LetterSpacing"),
    ("decoration", "textDecoration", "decoration"),
    ("case", "textCase", "case"),
    ("fills", "textFills", "fills"),
    ("link", "hyperlink", "string"),
    ("variations", "fontVariations", "variations"),
];

/// The members of `decorationLook` and their engine names.
const LOOK: &[(&str, &str)] = &[
    ("style", "textDecorationStyle"),
    ("thickness", "textDecorationThickness"),
    ("offset", "textDecorationOffset"),
    ("skipInk", "textDecorationSkipInk"),
    ("color", "textDecorationColor"),
];

/// `text.style`'s style members as the engine's, each checked against its stored form.
pub(crate) fn text_marks(given: &Map<String, Value>) -> Result<Vec<(String, Value)>, String> {
    let text_spec = schema().pointer("/types/Node/fields/text/marks").cloned().unwrap_or(Value::Null);
    let mut out = Vec::new();
    for (key, value) in given {
        if matches!(key.as_str(), "id" | "start" | "end") {
            continue;
        }
        let refuse = |e: String| format!("invalid-params: text.style: {e}");
        if key == "decorationLook" {
            let object = value
                .as_object()
                .ok_or_else(|| refuse(format!("`decorationLook` is {value}: it is {{style?, thickness?, offset?, skipInk?, color?}}")))?;
            let members = members_of("DecorationLook");
            for (member, v) in object {
                let (_, engine) = LOOK
                    .iter()
                    .find(|(m, _)| m == member)
                    .ok_or_else(|| refuse(format!("`decorationLook.{member}`: it takes style, thickness, offset, skipInk, color")))?;
                if let Some(spec) = members.get(member.as_str()) {
                    check(v, spec, &format!("decorationLook.{member}")).map_err(refuse)?;
                }
                let v = if matches!(member.as_str(), "thickness" | "offset") { line_height_engine(v) } else { v.clone() };
                out.push(((*engine).to_owned(), v));
            }
            continue;
        }
        let Some((_, engine, form)) = MARKS.iter().find(|(m, _, _)| m == key) else {
            if let Some((_, one)) = SECOND_NAMES.iter().find(|(name, _)| name == key) {
                return Err(refuse(format!("`{key}` is a layer's member: node.set {{ids, props: {{{one}}}}}")));
            }
            let second = [
                ("textDecoration", "decoration"),
                ("textCase", "case"),
                ("textFills", "fills"),
                ("hyperlink", "link"),
                ("fontVariations", "variations"),
                ("variationSettings", "variations"),
                ("fontWeight", "fontStyle (the style's name: \"Bold\", \"Semi Bold Italic\")"),
                ("textDecorationStyle", "decorationLook.style"),
                ("textDecorationColor", "decorationLook.color"),
            ];
            if let Some((_, one)) = second.iter().find(|(name, _)| name == key) {
                return Err(refuse(format!("`{key}` is not a member of text.style: use {one}")));
            }
            return Err(refuse(format!(
                "`{key}` is not a member of text.style: it takes {}",
                MARKS.iter().map(|(m, _, _)| *m).chain(["decorationLook"]).collect::<Vec<_>>().join(", ")
            )));
        };
        match *form {
            "string" => {
                value.as_str().ok_or_else(|| refuse(format!("`{key}` is {value}: it is a string")))?;
            }
            "number" => {
                value
                    .as_f64()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| refuse(format!("`{key}` is {value}: it is a number of px above 0")))?;
            }
            "fills" => check(value, &json!({ "items": { "type": "PaintValue" } }), key).map_err(refuse)?,
            definition_or_mark => {
                let spec =
                    text_spec.get(definition_or_mark).cloned().or_else(|| self::definition(definition_or_mark).cloned()).unwrap_or(Value::Null);
                check(value, &spec, key).map_err(refuse)?;
            }
        }
        let value = if matches!(key.as_str(), "lineHeight" | "letterSpacing") { line_height_engine(value) } else { value.clone() };
        out.push(((*engine).to_owned(), value));
    }
    Ok(out)
}

/// A stored line height or letter spacing (`{kind: auto|pixels|ratio, …}`) as the engine takes it:
/// the same object.
fn line_height_engine(value: &Value) -> Value {
    value.clone()
}
