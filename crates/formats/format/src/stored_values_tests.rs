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
        mentions: serde_json::Value::Null,
    };
    d.comments.push(Comment {
        id: 1,
        page,
        x: 10.0,
        y: 20.0,
        anchor: Some(auto),
        quote: String::new(),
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
    // A layer's key is its tool id: `page:<n>` for a page, `shape:<n>` for any other layer.
    objects(content, "Node")
        .into_iter()
        .find(|o| o["key"] == json!(format!("shape:{}", id.0)) || o["key"] == json!(format!("page:{}", id.0)))
        .unwrap()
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
            "mode": "vertical", "wrap": false, "gap": 8, "crossGap": 10, "padding": {"top": 16, "right": 16, "bottom": 16, "left": 16}, "mainAlign": "min",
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
                "letterSpacing": { "kind": "ratio", "ratio": 0 }, "decoration": "none", "case": "original" }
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
            "opacity": 1, "blend": "normal" }),
        "{}",
        first["paint"]
    );
    let image = objects(&content, "Image").into_iter().find(|i| i["key"] == json!(made.hash)).unwrap();
    assert_eq!(
        image,
        &json!({ "$type": "Image", "key": made.hash, "pixelWidth": 3, "pixelHeight": 2,
            "asset": { "asset": format!("kition-asset:{}", made.hash), "mime": "image/png", "size": png().len() } }),
        "{image}"
    );
    assert!(kition_design_kdm::kition_kit::kdm::asset::is_asset_ref_value(&image["asset"]));
    let button = node(&content, made.button);
    let clicks = &button["prototype"]["interactions"][0];
    assert_eq!(
        clicks,
        &json!({ "trigger": { "kind": "onClick" }, "actions": [{ "kind": "navigate", "dest": made.other.0 }],
            "transition": { "kind": "dissolve" }, "duration": 300, "easing": { "kind": "easeOut" } }),
        "{clicks}"
    );
    let accent = objects(&content, "Variable").into_iter().find(|v| v["key"] == "accent").unwrap();
    let mut accent = accent.clone();
    accent.as_object_mut().unwrap().remove("$type");
    assert_eq!(
        accent,
        json!({ "key": "accent", "name": "accent", "collection": "theme", "resolvedType": "color", "values": {
            "light": { "kind": "color", "color": { "rgb": "#000000" } },
            "dark": { "kind": "color", "color": { "rgb": "#FFFFFF" } } } }),
        "{accent}"
    );
}

/// Every value a design stores beyond [`every_kind`]'s: rich text (every character mark, a list
/// paragraph, the box settings, text on a path), a board's objects, timer, vote and ballots, the
/// document's settings, handoff (status, annotations, code links, dev resources, measurements and
/// a ready-for-dev snapshot), every layer value (masks, grids, guides, exports, constraints,
/// corners, a grid auto layout, a stroke with sides, caps, dashes, a width profile and a brush,
/// bindings, overrides, plugin data), a vector's point settings, a page's flows and device, every
/// component property, styles and variables with their bindings and settings, a comment's
/// reactions, and library links, copies and the library store.
fn every_stored_value() -> (Document, Made) {
    use kition_design_doc::color::ColorProfile;
    use kition_design_doc::proto::{DeviceRotation, Flow, Overflow, PrototypeSettings, ScrollPosition};

    let (mut d, made) = every_kind();
    let page = d.first_page().unwrap();
    d.kind = FileKind::Board;
    d.color_profile = ColorProfile::DisplayP3;
    d.document_colors = vec![Color::BLACK, Color::new(0.2, 0.4, 0.6, 0.5)];
    d.image_presets = vec![ImagePreset { name: "Soft".into(), filters: ImageFilters { exposure: 0.1, ..ImageFilters::default() } }];
    d.annotation_categories = Some(AnnotationCategory::defaults());

    // Rich text: every character mark, a numbered paragraph, the box settings.
    let rich = d.create(page, NodeKind::Text(TextData::new("Rich text\nsecond")), "Rich", 0.0, 3000.0, 200.0, 40.0).unwrap();
    if let NodeKind::Text(t) = &mut d.get_mut(rich).unwrap().kind {
        t.restyle(0, 4, |s| {
            s.font_style = "Bold".into();
            s.line_height = LineHeight::Percent(150.0);
            s.letter_spacing = LetterSpacing::Pixels(1.5);
            s.decoration = TextDecoration::Underline;
            s.case = TextCase::Upper;
            s.fills = Some(vec![Paint::solid(Color::WHITE)]);
            s.link = Some("https://kition.ai".into());
            s.variations.insert("wght".into(), 550.0);
            s.style_id = Some("type".into());
        });
        t.restyle(5, 9, |s| {
            s.set_look(|l| {
                l.style = DecorationStyle::Wavy;
                l.thickness = LineHeight::Pixels(2.0);
                l.offset = LineHeight::Percent(10.0);
                l.skip_ink = false;
                l.color = Some(Color::BLACK);
            });
        });
        t.set_para_lists(10, 10, |p| {
            p.list = ListStyle::Numbered;
            p.indent = 1;
            p.start_offset = 2;
        });
        t.auto_resize = TextAutoResize::Height;
        t.align_h = TextAlignH::Center;
        t.align_v = TextAlignV::Center;
        t.paragraph_spacing = 4.0;
        t.paragraph_indent = 8.0;
        t.list_spacing = 2.0;
        t.hanging_punctuation = true;
        t.hanging_list = true;
        t.leading_trim = LeadingTrim::CapHeight;
        t.max_lines = 3;
        t.features.insert("liga".into(), false);
    }
    let curved = d.create(page, NodeKind::Text(TextData::new("On a path")), "Curved", 300.0, 3000.0, 200.0, 40.0).unwrap();
    if let NodeKind::Text(t) = &mut d.get_mut(curved).unwrap().kind {
        t.path = Some(Box::new(TextPath { d: "M0 0 L100 0".into(), start: 0.2, flip: true }));
    }

    // A board: every kind of object, a running timer, a vote and a ballot.
    let board = |d: &mut Document, name: &str, x: f64, item: BoardItem| {
        let id = d.create(page, NodeKind::Frame, name, x, 4000.0, 100.0, 100.0).unwrap();
        d.get_mut(id).unwrap().board = Some(item);
        id
    };
    let sticky = board(&mut d, "Sticky", 0.0, BoardItem::Sticky { author: "ada".into() });
    let shape = board(&mut d, "Shape", 200.0, BoardItem::Shape { shape: BoardShape::SpeechBubble });
    let connector = board(
        &mut d,
        "Connector",
        400.0,
        BoardItem::Connector(Connector {
            from: End::Node { node: sticky, side: Side::Right },
            to: End::Point { x: 10.0, y: 20.0 },
            routing: Routing::Elbow,
        }),
    );
    board(&mut d, "Label", 600.0, BoardItem::Label { connector });
    board(&mut d, "Stamp", 800.0, BoardItem::Stamp { stamp: Stamp::PlusOne, author: "ada".into() });
    board(&mut d, "Ink", 1000.0, BoardItem::Ink);
    board(&mut d, "Table", 1200.0, BoardItem::Table);
    d.timer = Some(BoardTimer::Running { ends: 1_796_528_387_123 });
    d.vote = Some(Vote { per_person: 3, scope: VoteScope::Only { ids: vec![sticky, shape] }, ended: false, by: "ada".into() });
    d.votes.insert("ada".into(), vec![sticky]);

    // Every layer value, on the card.
    let n = d.get_mut(made.auto).unwrap();
    n.locked = true;
    n.opacity = 0.5;
    n.blend = BlendMode::Multiply;
    n.clip = true;
    n.grids = vec![LayoutGrid::default(), LayoutGrid { kind: GridKind::Columns, count: 4, align: GridAlign::Center, ..LayoutGrid::default() }];
    n.guides = vec![Guide { vertical: true, offset: 12.0 }];
    n.exports = vec![
        ExportSetting { size: ExportSize::Scale { value: 2.0 }, ..ExportSetting::default() },
        ExportSetting {
            size: ExportSize::Height { value: 300.0 },
            format: ExportFormat::Pdf,
            print: PrintSettings { bleed: 9.0, crop_marks: true, bleed_marks: true, cmyk: true },
            contents_only: false,
            include_bounding_box: true,
            svg_outline_text: false,
            svg_id_attribute: true,
            svg_simplify_stroke: false,
            vd_compat: VdCompat::Exact,
            ..ExportSetting::default()
        },
    ];
    n.constrain_proportions = true;
    n.plugin_data.insert("note".into(), "kept".into());
    n.corners = Corners { radii: [1.0, 2.0, 3.0, 4.0], smoothing: 0.6 };
    n.constraints = Constraints { horizontal: HConstraint::Scale, vertical: VConstraint::TopBottom };
    n.layout = Some(AutoLayout {
        mode: LayoutMode::Grid,
        wrap: true,
        main_align: MainAlign::SpaceEvenly,
        cross_align: CrossAlign::Baseline,
        content_align: ContentAlign::SpaceBetween,
        column_tracks: vec![GridTrack { sizing: Sizing::Fixed, value: 100.0 }, GridTrack { sizing: Sizing::Fill, value: 1.0 }],
        row_tracks: vec![GridTrack { sizing: Sizing::Hug, value: 0.0 }],
        reverse_z: true,
        ..AutoLayout::default()
    });
    n.stroke = StrokeProps {
        weight: 2.0,
        align: StrokeAlign::Outside,
        sides: Some([1.0, 2.0, 3.0, 4.0]),
        cap_start: StrokeCap::TriangleArrow,
        cap_end: StrokeCap::CircleFilled,
        join: StrokeJoin::Round,
        dashes: vec![4.0, 2.0],
        width_profile: Some(WidthProfile { points: vec![WidthPoint::new(0.0, 1.0), WidthPoint { t: 1.0, scale: 0.5, bias: 0.25 }] }),
        brush: Some(Brush { preset: "pencil".into(), seed: 7, ..Brush::default() }),
        ..StrokeProps::default()
    };
    n.strokes = vec![Paint::solid(Color::BLACK)];
    n.styles = StyleRefs { fill: Some("fill".into()), effect: Some("shadow".into()), grid: Some("grid".into()), ..StyleRefs::default() };
    n.bound.insert("fills/0/color".into(), "accent".into());
    n.bound.insert("cornerRadius".into(), "count".into());
    n.var_modes.insert("theme".into(), "dark".into());
    n.overflow = Overflow::Vertical;
    n.dev_status = DevStatus::ReadyForDev;
    n.dev_changed = true;
    n.dev_note = "Padding changed".into();
    n.annotations = vec![Annotation { label: "Check".into(), properties: vec!["width".into()], category: Some("development".into()) }];
    n.code_links = vec![CodeLink { language: "react".into(), import_path: "@acme/ui".into(), name: "Card".into(), template: "<Card />".into() }];
    n.dev_resources = vec![DevResource { url: "https://kition.ai/docs".into(), name: "Docs".into() }];
    n.measurements = vec![Measurement { to: Some(made.other), side: None }, Measurement { to: None, side: Some(Side::Left) }];
    let snapshot = d.snapshot_subtree(made.auto).unwrap();
    d.dev_snapshots.insert(made.auto, Arc::new(snapshot));
    let n = d.get_mut(made.text).unwrap();
    n.child_layout = ChildLayout {
        sizing_v: Sizing::Hug,
        absolute: true,
        max_w: Some(300.0),
        min_h: Some(10.0),
        max_h: Some(90.0),
        grid_column: Some(1),
        grid_row: Some(0),
        grid_column_span: 2,
        grid_row_span: 1,
        grid_align_h: Some(CellAlign::Center),
        grid_align_v: Some(CellAlign::Max),
        ..ChildLayout::default()
    };
    n.scroll_position = ScrollPosition::Sticky;
    n.overrides.insert("characters".into());
    n.prop_refs.insert("characters".into(), "Label".into());
    n.visible = false;

    // Paints and effects with every member: an image turned and cropped, a pattern, bindings.
    let n = d.get_mut(made.pictured).unwrap();
    if let Some(PaintKind::Image(image)) = n.fills.first_mut().map(|p| &mut p.kind) {
        image.rotation = 1;
        image.crop = Some([1.0, 0.0, 0.0, 1.0, 0.1, 0.2]);
        image.scale_mode = ImageScaleMode::Tile;
        image.scale = 0.5;
    }
    n.fills.push(Paint {
        kind: PaintKind::Pattern(PatternPaint {
            source: made.auto.0,
            tile: color::PatternTile::HorizontalHex,
            scale: 2.0,
            spacing: (4.0, 8.0),
            align: color::PatternAlign::Center,
        }),
        ..Paint::solid(Color::BLACK)
    });
    for effect in &mut n.effects {
        match &mut effect.kind {
            EffectKind::Noise(noise) => noise.size_y = Some(2.0),
            EffectKind::Texture(texture) => texture.size_y = Some(3.0),
            _ => {}
        }
    }
    n.bound.insert("effects/0/radius".into(), "count".into());
    n.bound.insert("fills/1/stops/1/color".into(), "accent".into());
    n.is_mask = true;
    n.mask_type = MaskType::Luminance;

    // A vector's point settings, a boolean operand's own operation, a hidden section's contents.
    let vector = d.nodes().find(|n| n.name == "Vector").map(|n| n.id).unwrap();
    if let NodeKind::Vector { network } = &mut d.get_mut(vector).unwrap().kind
        && let Some(v) = network.vertices.first_mut()
    {
        v.radius = 2.0;
        v.mirror = Some(HandleMirroring::AngleAndLength);
        v.cap = Some(StrokeCap::Round);
        v.join = Some(StrokeJoin::Bevel);
    }
    let operand = d.nodes().find(|n| n.name == "A").map(|n| n.id).unwrap();
    d.get_mut(operand).unwrap().bool_op = Some(BoolOp::Exclude);
    let section = d.nodes().find(|n| n.name == "Section").map(|n| n.id).unwrap();
    d.get_mut(section).unwrap().kind = NodeKind::Section { contents_hidden: true };

    // The page's flows, device and guides.
    if let NodeKind::Page { flows, prototype, guides, .. } = &mut d.get_mut(page).unwrap().kind {
        flows.push(Flow { name: "Start".into(), start: made.other, description: "The first screen".into() });
        *prototype = PrototypeSettings {
            device: "Custom".into(),
            rotation: DeviceRotation::Landscape,
            finish: "Black".into(),
            custom_size: [390.0, 844.0],
            responsive: true,
            ..PrototypeSettings::default()
        };
        guides.push(Guide { vertical: false, offset: 40.0 });
    }

    // Every component property, an exposed nested instance.
    let primary = d.nodes().find(|n| n.name == "State=Primary").map(|n| n.id).unwrap();
    if let NodeKind::Component { props, .. } = &mut d.get_mut(primary).unwrap().kind {
        props.insert("Icon swap".into(), PropDef::InstanceSwap { default: primary, preferred: vec![primary] });
        props.insert("Size".into(), PropDef::Variant { options: vec!["Small".into(), "Large".into()], default: "Small".into() });
        props.insert("Content".into(), PropDef::Slot { preferred: vec![primary] });
    }
    d.get_mut(made.button).unwrap().exposed = true;

    // Styles and variables with their bindings and settings, an extended collection.
    d.styles[0].description = "The brand's fill".into();
    d.styles[0].bound.insert("fills/0/color".into(), "accent".into());
    let accent = &mut d.variables.variables[0];
    accent.description = "The accent".into();
    accent.scopes = Some(vec!["ALL_FILLS".into()]);
    accent.hidden_from_publishing = true;
    accent.code_syntax.insert("WEB".into(), "var(--accent)".into());
    let mut extended = d.variables.collections[0].clone();
    extended.id = "theme-ext".into();
    extended.name = "Theme extended".into();
    extended.extends = Some("theme".into());
    d.variables.collections.push(extended);
    let mut inherited = d.variables.variables[0].clone();
    inherited.id = "accent-ext".into();
    inherited.name = "accent-ext".into();
    inherited.collection = "theme-ext".into();
    inherited.extends = Some("accent".into());
    inherited.overrides.insert("dark".into());
    d.variables.variables.push(inherited);

    // A comment's reactions and an edited reply.
    let comment = &mut d.comments[0];
    comment.first.reactions = vec![Reaction { emoji: "+1".into(), users: vec!["ada".into(), "bo".into()] }];
    comment.replies[0].edited = 1_700_000_100;
    comment.resolved = true;

    // A library: its link, the copies' records and the store with a component copy.
    let store = d.ensure_library_store();
    let copy = d.create(store, NodeKind::Component { description: String::new(), props: BTreeMap::new() }, "Chip", 0.0, 0.0, 80.0, 24.0).unwrap();
    let libraries = Arc::make_mut(&mut d.libraries);
    libraries.enabled = vec![LibraryLink { id: "ui-kit".into(), name: "UI kit".into(), path: "libraries/UI kit.kdesign".into(), version: 2 }];
    libraries.components = vec![ImportedComponent {
        library: "ui-kit".into(),
        key: NodeId(5),
        root: copy,
        version: 2,
        ids: BTreeMap::from([(NodeId(5), copy)]),
        merged: BTreeMap::from([(NodeId(77), copy)]),
    }];
    libraries.styles = vec![ImportedRecord { library: "ui-kit".into(), key: "S:1".into(), local: "fill".into(), version: 1 }];
    libraries.collections = vec![ImportedRecord { library: "ui-kit".into(), key: "C:1".into(), local: "theme".into(), version: 1 }];
    libraries.variables = vec![ImportedRecord { library: "ui-kit".into(), key: "V:1".into(), local: "count".into(), version: 1 }];
    (d, made)
}

/// The content of `bytes` (a `.kdesign`'s `content.json` or `library/content.json`) loaded as a
/// KDM state, as a file opens it before any repair.
fn kdm_state_of(bytes: &[u8]) -> kition_design_kdm::kition_kit::kdm::KdmState {
    use kition_design_kdm::kition_kit::kdm::{ActorId, KdmState};
    KdmState::load(kition_design_kdm::schema().unwrap(), bytes, ActorId::random()).unwrap()
}

/// What the conformance check reports of `kdm_state`, and whether it is clean: the schema describes
/// every value (a comment thread's `anchor` too: the shared `kdm.CommentAnchor`,
/// `kition_kdm::comment::COMMENT_THREAD_TYPE_DESCRIBED_JSON`), every type it names resolves, and
/// the content holds what it describes (`KitModel` M31).
fn conforms(kdm_state: &kition_design_kdm::kition_kit::kdm::KdmState) -> (bool, String) {
    let report = kition_design_kdm::kition_kit::kdm::testing::conformance(kdm_state).unwrap();
    let clean = report.undescribed.is_empty() && report.unresolved.is_empty() && report.violations.is_empty();
    (clean, report.to_string())
}

/// The schema describes every value a design stores (`KitModel` M31), and a design using every
/// feature conforms to it: its `content.json` and its published library's `library/content.json`,
/// and the same design after an edit in a session (written by `write_changes`).
#[test]
fn a_design_using_every_feature_conforms_to_the_schema() {
    use kition_design_kdm::kition_kit::kdm::Origin;
    let (d, made) = every_stored_value();
    let parts = container::read(&save_bytes(&d).unwrap()).unwrap();
    let (clean, report) = conforms(&kdm_state_of(&parts.content));
    assert!(clean, "{report}");
    let library = &parts.extra.iter().find(|(name, _)| name == "library/content.json").unwrap().1;
    let (clean, report) = conforms(&kdm_state_of(library));
    assert!(clean, "library/content.json:\n{report}");

    let mut session = kition_design_kdm::DesignSession::create(&Arc::new(d.clone()), &Origin::system("create")).unwrap();
    let mut edited = (**session.document()).clone();
    let rich = edited.nodes().find(|n| n.name == "Rich").map(|n| n.id).unwrap();
    if let NodeKind::Text(t) = &mut edited.get_mut(rich).unwrap().kind {
        t.restyle(2, 7, |s| s.font_size = 30.0);
    }
    let n = edited.get_mut(made.pictured).unwrap();
    n.fills.swap(0, 1);
    n.strokes.clear();
    session.record(&Origin::person("person:test"), &Arc::new(edited)).unwrap();
    let (clean, report) = conforms(session.kdm_state());
    assert!(clean, "after an edit:\n{report}");
}

/// A running board timer's end is stored as a date, ISO 8601 UTC with milliseconds (`KitModel`
/// M29), and reads back as the same instant.
#[test]
fn a_running_timer_stores_its_end_as_a_date() {
    let (d, _) = every_stored_value();
    let bytes = save_bytes(&d).unwrap();
    let parts = container::read(&bytes).unwrap();
    let content: Value = serde_json::from_slice(&parts.content).unwrap();
    let design = objects(&content, "Design")[0];
    assert_eq!(design["settings"]["timer"], json!({ "kind": "running", "ends": "2026-12-06T03:39:47.123Z" }), "{}", design["settings"]);
    let (back, _) = crate::load_bytes(&bytes).unwrap();
    assert_eq!(back.timer, Some(BoardTimer::Running { ends: 1_796_528_387_123 }));
}

/// An image paint's rotation is stored in degrees (`KitModel` M29).
#[test]
fn an_image_paint_stores_its_rotation_in_degrees() {
    let (d, made) = every_stored_value();
    let parts = container::read(&save_bytes(&d).unwrap()).unwrap();
    let content: Value = serde_json::from_slice(&parts.content).unwrap();
    let picture = node(&content, made.pictured);
    let first = &content["objects"][picture["fills"][0].as_str().unwrap()];
    assert_eq!(first["paint"]["rotation"], json!(90), "{}", first["paint"]);
}

/// Every committed `.kdesign` (the conformance files, the examples, the editor's sample and its
/// library, the browser tests' fixtures and the agent cases' inputs) conforms to the schema, its
/// published library too.
#[test]
fn every_committed_design_conforms_to_the_schema() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut files = Vec::new();
    let mut folders: Vec<std::path::PathBuf> =
        ["conformance", "cases", "examples", "web/public/sample", "web/tests/fixtures"].iter().map(|f| root.join(f)).collect();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ext| ext == "kdesign") {
                files.push(path);
            }
        }
    }
    assert!(files.len() >= 36, "the committed designs: {files:?}");
    for file in files {
        let parts = container::read(&std::fs::read(&file).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let (clean, report) = conforms(&kdm_state_of(&parts.content));
        assert!(clean, "{}:\n{report}", file.display());
        if let Some((_, library)) = parts.extra.iter().find(|(name, _)| name == "library/content.json") {
            let (clean, report) = conforms(&kdm_state_of(library));
            assert!(clean, "{} library/content.json:\n{report}", file.display());
        }
    }
}
