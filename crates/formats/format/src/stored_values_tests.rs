//! What a design stores follows the stored-value rules (kition-sdk `KitModel` M28, M30): in the
//! `content.json` (and the published library's `library/content.json` and `library/manifest.json`)
//! of a design holding every node kind, every paint and effect kind, a component set with variants
//! and an instance, styles, variables of every type, prototype interactions with every trigger,
//! transition, easing shape and action, a comment thread and a published library, no value at any
//! depth is `null`, no member name is snake_case or PascalCase, no word is PascalCase, kebab-case
//! or snake_case, a value that is one of several shapes names its shape by `kind` (never `type`,
//! `state`, `by` or `unit`), and an image names its bytes by the shared asset reference. A few
//! values are written exactly as the file holds them.
//!
//! Allowed, and why: the keys of maps whose keys are data, not member names (a component's
//! property names, which people type, such as `Title`; variable and collection ids and mode ids,
//! which `.fig` imports keep as `VariableCollectionId:1/mode1`; node ids; the `settings` map's
//! `votes/<voter>` keys); strings that are data (names, characters, font family and style names,
//! descriptions, ids, the asset's MIME type, CSS-like device names).

use std::collections::BTreeMap;
use std::sync::Arc;

use kition_design_doc::color::{
    BlendMode, Color, ColorStop, Gradient, GradientKind, ImageFilters, ImagePaint, ImageScaleMode, Paint, PaintKind, PatternPaint,
};
use kition_design_doc::proto::{Action, Easing, Expr, ExprOp, Interaction, Transition, Trigger};
use kition_design_doc::*;
use serde_json::{Value, json};

use crate::{add_image, container, save_bytes};

/// A 3 × 2 PNG.
fn png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(3, 2, image::Rgba([10, 200, 30, 255]));
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn interaction(trigger: Trigger, actions: Vec<Action>, transition: Transition, easing: Easing) -> Interaction {
    Interaction { trigger, actions, transition, duration_ms: 300, easing, delay_ms: 0 }
}

/// Ids of the nodes the exact-value checks look at.
struct Made {
    auto: NodeId,
    text: NodeId,
    pictured: NodeId,
    button: NodeId,
    other: NodeId,
    hash: String,
}

/// A design with every node kind, paint, effect, component, style, variable, interaction and a
/// comment, published as a library.
fn every_kind() -> (Document, Made) {
    let mut d = Document::new("Every kind");
    let page = d.first_page().unwrap();
    let auto = d.create(page, NodeKind::Frame, "Card", 0.0, 0.0, 200.0, 100.0).unwrap();
    d.get_mut(auto).unwrap().layout = Some(AutoLayout { mode: LayoutMode::Vertical, gap: 8.0, padding: [16.0; 4], ..AutoLayout::default() });
    let text = d.create(auto, NodeKind::Text(TextData::new("Hello")), "Title", 0.0, 0.0, 120.0, 20.0).unwrap();
    d.get_mut(text).unwrap().child_layout = ChildLayout { sizing_h: Sizing::Fill, min_w: Some(40.0), ..ChildLayout::default() };
    d.create(page, NodeKind::Group, "Group", 0.0, 300.0, 10.0, 10.0).unwrap();
    d.create(page, NodeKind::Section { contents_hidden: false }, "Section", 0.0, 400.0, 300.0, 300.0).unwrap();
    d.create(page, NodeKind::Rectangle, "Rectangle", 300.0, 0.0, 50.0, 50.0).unwrap();
    d.create(page, NodeKind::Ellipse { start: 0.0, sweep: std::f64::consts::PI, inner: 0.5 }, "Arc", 400.0, 0.0, 50.0, 50.0).unwrap();
    d.create(page, NodeKind::Polygon { count: 5 }, "Polygon", 500.0, 0.0, 50.0, 50.0).unwrap();
    d.create(page, NodeKind::Star { count: 5, inner_ratio: 0.4 }, "Star", 600.0, 0.0, 50.0, 50.0).unwrap();
    d.create(page, NodeKind::Line, "Line", 700.0, 0.0, 50.0, 0.0).unwrap();
    let path = kition_design_doc::geom::BezPath::from_svg("M0 0 L10 0 L10 10 Z").unwrap();
    d.create(page, NodeKind::Vector { network: VectorNetwork::from_path(&path) }, "Vector", 800.0, 0.0, 10.0, 10.0).unwrap();
    let boolean = d.create(page, NodeKind::BooleanOp { op: BoolOp::Subtract }, "Boolean", 900.0, 0.0, 50.0, 50.0).unwrap();
    d.create(boolean, NodeKind::Rectangle, "A", 0.0, 0.0, 50.0, 50.0).unwrap();
    d.create(page, NodeKind::Slice, "Slice", 1000.0, 0.0, 50.0, 50.0).unwrap();

    // Paints: solid, gradient, image, pattern.
    let (hash, _, _) = add_image(&mut d, png()).unwrap();
    let pictured = d.create(page, NodeKind::Rectangle, "Picture", 0.0, 800.0, 30.0, 20.0).unwrap();
    let gradient = Gradient {
        kind: GradientKind::Radial,
        stops: vec![ColorStop { position: 0.0, color: Color::BLACK }, ColorStop { position: 1.0, color: Color::WHITE }],
        from: (0.5, 0.5),
        to: (1.0, 0.5),
        width: (0.5, 1.0),
    };
    let mut image = Paint::image(hash.clone(), ImageScaleMode::Crop);
    if let PaintKind::Image(ImagePaint { filters, .. }) = &mut image.kind {
        *filters = ImageFilters { contrast: 0.25, ..ImageFilters::default() };
    }
    let n = d.get_mut(pictured).unwrap();
    n.fills = vec![image, Paint { kind: PaintKind::Gradient(gradient), opacity: 0.5, visible: true, blend: BlendMode::Multiply, color_alpha: 1.0 }];
    n.strokes = vec![Paint::solid(Color::BLACK), Paint { kind: PaintKind::Pattern(PatternPaint::new(auto.0)), ..Paint::solid(Color::BLACK) }];
    n.stroke.width_profile = Some(WidthProfile::default());
    n.effects = [
        EffectKind::DropShadow(Shadow::default()),
        EffectKind::InnerShadow(Shadow::default()),
        EffectKind::LayerBlur(Blur { blur_type: BlurType::Progressive, ..Blur::default() }),
        EffectKind::BackgroundBlur(Blur::default()),
        EffectKind::Noise(Noise::default()),
        EffectKind::Texture(Texture::default()),
        EffectKind::Glass(Glass::default()),
    ]
    .into_iter()
    .map(|kind| Effect { kind, visible: true })
    .collect();
    n.exports = vec![ExportSetting { size: ExportSize::Width { value: 64.0 }, ..ExportSetting::default() }];

    // A component set with two variants, an instance of one, and component properties.
    let set = d.create(page, NodeKind::ComponentSet { description: String::new() }, "Button", 0.0, 1000.0, 300.0, 100.0).unwrap();
    let mut props = BTreeMap::new();
    props.insert("Label".to_owned(), PropDef::Text { default: "OK".into() });
    props.insert("Icon".to_owned(), PropDef::Boolean { default: true });
    let primary =
        d.create(set, NodeKind::Component { description: "Primary".into(), props: props.clone() }, "State=Primary", 0.0, 0.0, 100.0, 40.0).unwrap();
    d.create(set, NodeKind::Component { description: String::new(), props }, "State=Secondary", 150.0, 0.0, 100.0, 40.0).unwrap();
    let button = d
        .create(
            page,
            NodeKind::Instance { component: primary, props: BTreeMap::from([("Label".to_owned(), json!("Go"))]) },
            "Go",
            400.0,
            1000.0,
            100.0,
            40.0,
        )
        .unwrap();

    // Variables of every type, one an alias, in a collection with two modes.
    let collection = Collection {
        id: "theme".into(),
        name: "Theme".into(),
        modes: vec![Mode { id: "light".into(), name: "Light".into() }, Mode { id: "dark".into(), name: "Dark".into() }],
        extends: None,
    };
    let variable = |id: &str, kind: VariableType, light: VariableValue, dark: VariableValue| Variable {
        id: id.into(),
        name: id.into(),
        collection: "theme".into(),
        kind,
        values: BTreeMap::from([("light".to_owned(), light), ("dark".to_owned(), dark)]),
        description: String::new(),
        scopes: None,
        hidden_from_publishing: false,
        extends: None,
        overrides: Default::default(),
        code_syntax: Default::default(),
    };
    d.variables.collections.push(collection);
    d.variables.variables = vec![
        variable("accent", VariableType::Color, VariableValue::Color(Color::BLACK), VariableValue::Color(Color::WHITE)),
        variable("count", VariableType::Number, VariableValue::Number(1.0), VariableValue::Number(2.0)),
        variable("title", VariableType::String, VariableValue::String("Hi".into()), VariableValue::String("Yo".into())),
        variable("on", VariableType::Boolean, VariableValue::Boolean(true), VariableValue::Boolean(false)),
        variable("brand", VariableType::Color, VariableValue::Alias("accent".into()), VariableValue::Alias("accent".into())),
    ];

    // Styles of every kind.
    let style = |id: &str, kind: StyleKind| Style { id: id.into(), name: id.into(), description: String::new(), kind, bound: BTreeMap::new() };
    d.styles = vec![
        style("fill", StyleKind::Paint { paints: vec![Paint::solid(Color::BLACK)] }),
        style("type", StyleKind::Text { style: TextStyle::default() }),
        style("shadow", StyleKind::Effect { effects: vec![Effect { kind: EffectKind::DropShadow(Shadow::default()), visible: true }] }),
        style("grid", StyleKind::Grid { grids: vec![LayoutGrid::default()] }),
    ];

    // Interactions: every trigger, transition, easing shape and action.
    let other = d.create(page, NodeKind::Frame, "Next", 0.0, 2000.0, 100.0, 100.0).unwrap();
    let expr = Expr::Op { op: ExprOp::Add, args: vec![Expr::Value(VariableValue::Alias("count".into())), Expr::Value(VariableValue::Number(1.0))] };
    let triggers = [
        Trigger::OnClick,
        Trigger::OnHover,
        Trigger::OnPress,
        Trigger::OnDrag,
        Trigger::MouseEnter,
        Trigger::MouseLeave,
        Trigger::MouseDown,
        Trigger::MouseUp,
        Trigger::AfterDelay { ms: 800 },
        Trigger::KeyPress { key: "Space".into() },
    ];
    let transitions = [
        Transition::Instant,
        Transition::Dissolve,
        Transition::SmartAnimate,
        Transition::MoveIn { direction: proto::Direction::Left },
        Transition::MoveOut { direction: proto::Direction::Right },
        Transition::Push { direction: proto::Direction::Top },
        Transition::SlideIn { direction: proto::Direction::Bottom },
        Transition::SlideOut { direction: proto::Direction::Left },
    ];
    let easings = [
        Easing::EaseOut,
        Easing::CustomBezier { x1: 0.4, y1: 0.0, x2: 0.2, y2: 1.0 },
        Easing::CustomSpring { mass: 1.0, stiffness: 100.0, damping: 15.0 },
    ];
    let actions = vec![
        Action::Navigate { dest: other, preserve_scroll: true },
        Action::Back,
        Action::ScrollTo { dest: other, offset: [0.0, 10.0] },
        Action::OpenOverlay {
            dest: other,
            position: proto::OverlayPosition::Manual,
            close_on_outside: false,
            background: Some(Color::BLACK),
            offset: Some([4.0, 4.0]),
            anchor: proto::OverlayAnchor::TriggerInside,
        },
        Action::SwapOverlay { dest: other },
        Action::CloseOverlay,
        Action::OpenUrl { url: "https://kition.ai".into() },
        Action::ChangeTo { dest: other },
        Action::SetVariable { variable: "count".into(), value: json!(2), expr: Some(expr.clone()) },
        // Computed only: its value is not set and left out.
        Action::SetVariable {
            variable: "count".into(),
            value: Value::Null,
            expr: Some(Expr::InMode { variable: "count".into(), mode: "dark".into() }),
        },
        Action::SetVariableMode { collection: "theme".into(), mode: "dark".into() },
        Action::Conditional {
            blocks: vec![proto::ConditionalBlock { condition: Some(Expr::Mode { collection: "theme".into() }), actions: vec![Action::Back] }],
        },
    ];
    let mut all: Vec<Interaction> = triggers
        .into_iter()
        .zip(transitions.into_iter().cycle())
        .zip(easings.into_iter().cycle())
        .map(|((trigger, transition), easing)| interaction(trigger, actions.clone(), transition, easing))
        .collect();
    all[0] = interaction(Trigger::OnClick, vec![Action::Navigate { dest: other, preserve_scroll: false }], Transition::Dissolve, Easing::EaseOut);
    d.get_mut(button).unwrap().interactions = all;

    // A comment thread with a reply.
    let message = |id: u64, text: &str| Message {
        id,
        author: "ada".into(),
        name: "Ada".into(),
        text: text.into(),
        created: 1_700_000_000,
        edited: 0,
        reactions: Vec::new(),
    };
    d.comments.push(Comment {
        id: 1,
        page,
        x: 10.0,
        y: 20.0,
        anchor: Some(auto),
        first: message(1, "Check this"),
        resolved: false,
        replies: vec![message(2, "Done")],
        read_by: None,
    });

    // Published as a library.
    let manifest = LibraryManifest {
        id: "ui-kit".into(),
        name: "UI kit".into(),
        version: 1,
        description: String::new(),
        time: 0,
        components: vec![LibraryAsset { id: set, name: "Button".into(), set: true, version: 1, published: true }],
        styles: vec![LibraryStyle { id: "fill".into(), name: "fill".into(), kind: "paint".into(), version: 1, published: true }],
        collections: vec![LibraryCollection { id: "theme".into(), name: "Theme".into(), version: 1, published: true }],
        variables: vec![LibraryVariable {
            id: "accent".into(),
            name: "accent".into(),
            collection: "theme".into(),
            kind: "color".into(),
            version: 1,
            published: true,
        }],
    };
    d.published = Some(Arc::new(PublishedLibrary::new(manifest, Arc::new(d.clone()))));
    (d, Made { auto, text, pictured, button, other, hash })
}

/// Words that are data, not words of a fixed set: names people type and ids.
const DATA_MEMBERS: &[&str] = &[
    "name",
    "characters",
    "insert",
    "description",
    "fontFamily",
    "fontStyle",
    "author",
    "body",
    "key",
    "id",
    "url",
    "label",
    "mime",
    "asset",
    "device",
    "docId",
    "kit",
    "emoji",
    "text",
    "default",
    "options",
    "variable",
    "collection",
    "mode",
    "string",
    "suffix",
    "preset",
];

/// Every place below `value` that breaks M28, by path. `data` is set below a member whose value
/// is data (a map keyed by names or ids), so its keys are not member names.
fn breaks(value: &Value, path: &str, data_keys: bool, out: &mut Vec<String>) {
    match value {
        Value::Null => out.push(format!("{path}: null")),
        Value::Array(items) => items.iter().enumerate().for_each(|(index, item)| breaks(item, &format!("{path}[{index}]"), false, out)),
        Value::Object(members) => {
            for (key, member) in members {
                let at = format!("{path}.{key}");
                if !data_keys && !key.starts_with('$') {
                    if key.contains('_') || key.starts_with(|c: char| c.is_ascii_uppercase()) || key.contains('-') {
                        out.push(format!("{at}: member name is not lower camel case"));
                    }
                    if matches!(key.as_str(), "type" | "state" | "by" | "unit") && member.is_string() {
                        out.push(format!("{at}: a shape is named by `kind`"));
                    }
                }
                // A string directly in a map keyed by data is data too (an instance's text and
                // variant values, a variable id a field is bound to), except in the settings.
                let data_value = data_keys && !path.ends_with(".settings");
                if !DATA_MEMBERS.contains(&key.as_str())
                    && !data_value
                    && !key.starts_with('$')
                    && let Some(word) = member.as_str()
                    && !word.contains(' ')
                    && !word.starts_with("kition-asset:")
                    && !word.starts_with('#')
                    && !word.chars().any(|c| c.is_ascii_digit())
                    && (word.starts_with(|c: char| c.is_ascii_uppercase()) || word.contains('_') || word.contains('-'))
                {
                    out.push(format!("{at}: word {word:?} is not lower camel case"));
                }
                // Maps keyed by data: a component's properties, an instance's values, variables'
                // values by mode, mode overrides by collection, bindings by field, the settings.
                let keyed_by_data = matches!(key.as_str(), "props" if path.ends_with(".kind"))
                    || matches!(
                        key.as_str(),
                        "values"
                            | "varModes"
                            | "bound"
                            | "settings"
                            | "variations"
                            | "features"
                            | "codeSyntax"
                            | "pluginData"
                            | "propRefs"
                            | "objects"
                    );
                breaks(member, &at, keyed_by_data, out);
            }
        }
        _ => {}
    }
}

/// The JSON a `.kdesign` entry holds.
fn entry(parts: &container::Container, name: &str) -> Value {
    let bytes = if name == kition_design_kdm::file::CONTENT { &parts.content } else { &parts.extra.iter().find(|(n, _)| n == name).unwrap().1 };
    serde_json::from_slice(bytes).unwrap()
}

/// The objects of a content, by `$type`.
fn objects<'a>(content: &'a Value, ty: &str) -> Vec<&'a Value> {
    content["objects"].as_object().unwrap().values().filter(|o| o["$type"] == ty).collect()
}

fn node(content: &Value, id: NodeId) -> &Value {
    objects(content, "Node").into_iter().find(|o| o["key"] == json!(id.0)).unwrap()
}

#[test]
fn every_stored_value_has_the_value_form() {
    let (d, _) = every_kind();
    let parts = container::read(&save_bytes(&d).unwrap()).unwrap();
    let mut out = Vec::new();
    for name in [kition_design_kdm::file::CONTENT, "library/content.json", "library/manifest.json"] {
        let value = entry(&parts, name);
        if name.ends_with("content.json") {
            for (id, object) in value["objects"].as_object().unwrap() {
                breaks(object, &format!("{name}:{id}"), false, &mut out);
            }
        } else {
            breaks(&value, name, false, &mut out);
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
    // Every node kind, paint kind and effect kind was written.
    let content = entry(&parts, kition_design_kdm::file::CONTENT);
    let kinds: std::collections::BTreeSet<String> =
        objects(&content, "Node").iter().filter_map(|n| n["kind"]["kind"].as_str().map(str::to_owned)).collect();
    for kind in [
        "page",
        "frame",
        "group",
        "section",
        "rectangle",
        "ellipse",
        "polygon",
        "star",
        "line",
        "vector",
        "text",
        "booleanOp",
        "component",
        "componentSet",
        "instance",
        "slice",
    ] {
        assert!(kinds.contains(kind), "no {kind} node in {kinds:?}");
    }
    let paints: std::collections::BTreeSet<String> =
        objects(&content, "Paint").iter().filter_map(|p| p["paint"]["kind"].as_str().map(str::to_owned)).collect();
    assert_eq!(paints, ["gradient", "image", "pattern", "solid"].map(str::to_owned).into_iter().collect());
    let effects: std::collections::BTreeSet<String> =
        objects(&content, "Effect").iter().filter_map(|e| e["effect"]["kind"].as_str().map(str::to_owned)).collect();
    assert_eq!(
        effects,
        ["backgroundBlur", "dropShadow", "glass", "innerShadow", "layerBlur", "noise", "texture"].map(str::to_owned).into_iter().collect()
    );
}

/// A frame with auto layout, a text node, an image paint with its image, a prototype interaction
/// and a variable, as the file holds them (a whole number is written as an integer, content
/// encoding rule C6).
#[test]
fn values_are_written_as_the_format_says() {
    let (d, made) = every_kind();
    let parts = container::read(&save_bytes(&d).unwrap()).unwrap();
    let content = entry(&parts, kition_design_kdm::file::CONTENT);
    let frame = node(&content, made.auto);
    assert_eq!(frame["kind"], json!({ "kind": "frame" }));
    assert_eq!(
        frame["layout"],
        json!({
            "mode": "vertical", "wrap": false, "gap": 8, "crossGap": 10, "padding": [16, 16, 16, 16], "mainAlign": "min",
            "crossAlign": "min", "contentAlign": "auto", "gridColumns": 2, "gridRows": 2, "columnTracks": [], "rowTracks": [],
            "strokesIncluded": true, "reverseZ": false
        }),
        "{}",
        frame["layout"]
    );
    let text = node(&content, made.text);
    assert_eq!(
        text["kind"],
        json!({
            "kind": "text",
            "style": { "fontFamily": TextStyle::default().font_family, "fontStyle": "Regular", "fontSize": 12, "lineHeight": { "kind": "auto" },
                "letterSpacing": { "kind": "percent", "percent": 0 }, "decoration": "none", "case": "original" }
        }),
        "{}",
        text["kind"]
    );
    assert_eq!(text["childLayout"]["sizingH"], "fill", "{}", text["childLayout"]);
    assert_eq!(text["childLayout"]["minW"], 40.0, "{}", text["childLayout"]);
    assert!(text["childLayout"].get("maxW").is_none(), "an unset member is left out: {}", text["childLayout"]);
    let picture = node(&content, made.pictured);
    let first = &content["objects"][picture["fills"][0].as_str().unwrap()];
    assert_eq!(
        first["paint"],
        json!({ "kind": "image", "image": made.hash, "scaleMode": "crop", "scale": 1, "rotation": 0, "filters": {
            "exposure": 0, "contrast": 0.25, "saturation": 0, "temperature": 0, "tint": 0, "highlights": 0, "shadows": 0 },
            "opacity": 1, "visible": true, "blend": "normal" }),
        "{}",
        first["paint"]
    );
    let image = objects(&content, "Image").into_iter().find(|i| i["key"] == json!(made.hash)).unwrap();
    assert_eq!(
        image,
        &json!({ "$type": "Image", "key": made.hash, "width": 3, "height": 2,
            "asset": { "asset": format!("kition-asset:{}", made.hash), "mime": "image/png", "size": png().len() } }),
        "{image}"
    );
    assert!(kition_design_kdm::kition_kit::kdm::asset::is_asset_ref_value(&image["asset"]));
    let button = node(&content, made.button);
    let clicks = &button["prototype"]["interactions"][0];
    assert_eq!(
        clicks,
        &json!({ "trigger": { "kind": "onClick" }, "actions": [{ "kind": "navigate", "dest": made.other.0 }],
            "transition": { "kind": "dissolve" }, "durationMs": 300, "easing": { "kind": "easeOut" } }),
        "{clicks}"
    );
    let accent = objects(&content, "Variable").into_iter().find(|v| v["key"] == "accent").unwrap();
    let mut accent = accent.clone();
    accent.as_object_mut().unwrap().remove("$type");
    assert_eq!(
        accent,
        json!({ "key": "accent", "name": "accent", "collection": "theme", "resolvedType": "color", "values": {
            "light": { "kind": "color", "color": { "r": 0, "g": 0, "b": 0, "a": 1 } },
            "dark": { "kind": "color", "color": { "r": 1, "g": 1, "b": 1, "a": 1 } } } }),
        "{accent}"
    );
}
