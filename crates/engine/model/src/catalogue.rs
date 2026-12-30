//! The command table: what each command does, its parameters and what it answers. Lengths are points of the
//! page, a point being a pixel of a picture exported at its own size; turns are degrees, clockwise.

use kition_design_kdm::{Kind, MAX_DISTANCE, MAX_SIDE, MIN_SIDE, types};
use kition_kit::KitCommand;
use serde_json::{Map, Value, json};

use crate::arrange::{HORIZONTAL, VERTICAL};
use crate::values::{ALIGNS, BLEND_MODES, DIRECTIONS, DISTRIBUTES, LAYOUT_ALIGNS, SIZINGS, VERTICAL_ALIGNS};

/// The most commands one `edit.steps` runs.
pub const MAX_STEPS: usize = 1_000;

/// The commands the open document runs itself, not [`crate::run`] or [`crate::read`]: its undo, what it makes files
/// and pictures of, what it reads of other files, and where a search stands. None of them is one of `edit.steps`. It
/// also reads the picture of `image.add`, and of an `image.set` that names one, which [`crate::layers`] then puts in
/// the design, and runs what [`crate::compose`] answers for `page.compose` and `page.recolor`.
pub const OF_THE_DOCUMENT: [&str; 8] =
    ["edit.undo", "edit.redo", "edit.steps", "edit.find", "file.properties", "file.render", "file.import", "file.export"];

fn node(ty: &str, description: &str) -> Value {
    json!({ "type": ty, "description": description })
}

fn text(description: &str) -> Value {
    node("string", description)
}

/// A text whose name could be taken for a file's: it holds bytes, or names something for the host.
fn not_a_file(node: Value) -> Value {
    with(node, &[("notFile", json!(true))])
}

fn flag(description: &str) -> Value {
    node("boolean", description)
}

fn with(mut node: Value, members: &[(&str, Value)]) -> Value {
    if let Some(object) = node.as_object_mut() {
        object.extend(members.iter().map(|(name, value)| ((*name).to_owned(), value.clone())));
    }
    node
}

fn need(node: Value) -> Value {
    with(node, &[("required", json!(true))])
}

fn number(least: f64, most: f64, description: &str) -> Value {
    with(node("number", description), &[("minimum", json!(least)), ("maximum", json!(most))])
}

fn whole(least: i64, most: i64, description: &str) -> Value {
    with(node("integer", description), &[("minimum", json!(least)), ("maximum", json!(most))])
}

fn choice(words: &[&str], description: &str) -> Value {
    with(text(description), &[("enum", json!(words))])
}

fn ids(description: &str) -> Value {
    with(node("array", description), &[("items", json!({ "type": "string" }))])
}

fn object(properties: Value) -> Value {
    json!({ "type": "object", "additionalProperties": false, "properties": properties })
}

fn described(node: Value, description: &str) -> Value {
    with(node, &[("description", json!(description))])
}

fn list(description: &str, properties: Value) -> Value {
    with(node("array", description), &[("items", object(properties))])
}

/// Said of a parameter with members of its own that `null` takes away.
const OR_NULL: &str = "; `null` takes it away";

/// A value, or `null` to take it away. One with members of its own says so in words: hosts take `null` for
/// every parameter that is not required, and name the member that is wrong only where there is no choice.
fn or_null(value: Value) -> Value {
    let closed = |node: &Value| node.get("properties").is_some();
    let description = value.get("description").cloned().unwrap_or_default();
    if closed(&value) || value.get("items").is_some_and(closed) {
        let said = format!("{}{OR_NULL}", description.as_str().unwrap_or_default());
        return described(value, &said);
    }
    json!({ "description": description, "oneOf": [value, { "type": "null" }] })
}

/// A value every kit writes in the same form.
fn shared(ty: &str, description: &str) -> Value {
    json!({ "type": "object", "description": description, "additionalProperties": true, "x-khp-type": ty })
}

fn color(description: &str) -> Value {
    shared("kdm.Color", description)
}

fn change(id: &str, title: &str, description: &str, schema: Value) -> KitCommand {
    KitCommand {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        schema: Some(schema),
        mutates: true,
        enabled: true,
        ..KitCommand::default()
    }
}

fn read(id: &str, title: &str, description: &str, schema: Value, output: Value) -> KitCommand {
    KitCommand { mutates: false, output_schema: Some(object(output)), ..change(id, title, description, schema) }
}

fn answers(command: KitCommand, output: Value) -> KitCommand {
    KitCommand { output_schema: Some(object(output)), ..command }
}

type Types = &'static [(&'static str, &'static [&'static str])];

/// The command acts on the objects `parameter` names.
fn on(command: KitCommand, parameter: &'static str, of: Types) -> KitCommand {
    KitCommand { targets: Some(parameter), object_types: of, ..command }
}

/// The parameters `objects` name objects the command does not act on: where a new one goes, what it takes.
fn naming(command: KitCommand, objects: &'static [&'static str], of: Types) -> KitCommand {
    KitCommand { objects, object_types: of, ..command }
}

fn menu(command: KitCommand, menu: &str, shortcut: Option<&str>) -> KitCommand {
    KitCommand { menu: Some(vec![menu.to_owned()]), shortcut: shortcut.map(str::to_owned), ..command }
}

/// What holds layers, and what a look names.
const HOLDER: &[&str] = &[types::PAGE, types::LAYER];
const LAYER: Types = &[("id", &[types::LAYER])];
const LAYERS: Types = &[("ids", &[types::LAYER])];
const PAGE: Types = &[("id", &[types::PAGE])];
const SWATCH: Types = &[("id", &[types::SWATCH])];
const STYLE: Types = &[("id", &[types::TEXT_STYLE])];
const PUT_IN: Types = &[
    ("parent", HOLDER),
    ("fillSwatch", &[types::SWATCH]),
    ("strokeSwatch", &[types::SWATCH]),
    ("colorSwatch", &[types::SWATCH]),
    ("textStyle", &[types::TEXT_STYLE]),
];
const SET_ON: Types = &[
    ("id", &[types::LAYER]),
    ("ids", &[types::LAYER]),
    ("fillSwatch", &[types::SWATCH]),
    ("strokeSwatch", &[types::SWATCH]),
    ("colorSwatch", &[types::SWATCH]),
    ("textStyle", &[types::TEXT_STYLE]),
];

/// Joins the members of two objects.
fn joined(one: Value, other: Value) -> Value {
    match (one, other) {
        (Value::Object(mut one), Value::Object(other)) => {
            one.extend(other);
            Value::Object(one)
        }
        (one, _) => one,
    }
}

fn frame(description: &str) -> Value {
    let side = |least: f64, description: &str| with(number(least, MAX_DISTANCE, description), &[("unit", json!("pt"))]);
    described(
        object(json!({
            "x": side(-MAX_DISTANCE, "Its left edge, from that of what it lies in"),
            "y": side(-MAX_DISTANCE, "Its top edge, from that of what it lies in"),
            "width": side(0.0, "How wide it is"),
            "height": side(0.0, "How high it is"),
        })),
        description,
    )
}

/// What every kind of layer takes.
fn common(new: bool) -> Value {
    let mut all = json!({
        "rotation": with(number(-360_000.0, 360_000.0, "How far it is turned about its middle, clockwise"), &[("unit", json!("deg"))]),
        "opacity": number(0.0, 1.0, "How much it covers: 0 is not seen, 1 covers fully (1)"),
        "blendMode": choice(&BLEND_MODES, "How its colors mix with those behind it (normal)"),
        "hidden": flag("Kept but not drawn"),
        "locked": flag("Not to be moved by hand in the editor; commands still change it"),
        "fill": or_null(shared("office.Fill", "What it is filled with: `{color}`, `{gradient: {angle, stops: [{position, color}]}}` or `{none: true}`")),
        "fillSwatch": or_null(text("The brand color it is filled with (`swatch:…`), instead of `fill`: it changes with that color")),
        "stroke": or_null(shared("office.Stroke", "The line around it: `{color, width}`, and `dash` for a broken one; `penAlign: \"inside\"` keeps it within the edge")),
        "strokeSwatch": or_null(text("The brand color of its line (`swatch:…`); how wide the line is comes from `stroke`")),
        "effects": or_null(shared("office.Effects", "`{shadow: {color, blur, distance, angle}}`, `innerShadow`, `glow: {color, size}` or `softEdge`")),
        "sizing": described(
            object(json!({
                "horizontal": choice(&SIZINGS, "`hug`: as wide as what is in it; `fill`: all the room a frame with a layout has"),
                "vertical": choice(&SIZINGS, "The same for how high it is"),
            })),
            if new {
                "Whether each side is that of `frame` (`fixed`) or follows from what is in it or around it. A side of a text, or of a frame with a layout, that neither this nor `frame` says is as large as what is in it"
            } else {
                "Whether each side is that of `frame` (`fixed`) or follows from what is in it or around it; a side left out stays as it is"
            },
        ),
        "ignoredChecks": ids("Codes of the check that are meant to be so on this layer, such as `design.outside-page`"),
    });
    if !new && let Some(all) = all.as_object_mut() {
        all.insert(
            "sourceScale".into(),
            number(
                0.001,
                1_000.0,
                "On a page made by page.adapt: how many times as large its letters, lines, corners and gaps are as those of the layer it follows",
            ),
        );
    }
    all
}

fn corners() -> Value {
    let radius = |of: &str| need(with(number(0.0, MAX_DISTANCE, of), &[("unit", json!("pt"))]));
    or_null(described(
        object(json!({
            "topLeft": radius("Top left"), "topRight": radius("Top right"),
            "bottomRight": radius("Bottom right"), "bottomLeft": radius("Bottom left"),
        })),
        "How round its corners are, a radius each",
    ))
}

/// How letters look.
fn letters() -> Value {
    json!({
        "fontFamily": or_null(text("The font, by a name of font.list")),
        "fontWeight": or_null(whole(100, 900, "How heavy the letters are: 400 regular, 700 bold")),
        "fontSize": or_null(with(number(1.0, 5_000.0, "How large the letters are"), &[("unit", json!("pt"))])),
        "color": or_null(color("The color of the letters, `{rgb: \"#RRGGBB\"}`")),
        "colorSwatch": or_null(text("The brand color of the letters (`swatch:…`), instead of `color`")),
        "letterSpacing": or_null(number(-0.5, 2.0, "Added after each letter, in parts of the font size (0)")),
    })
}

fn line_spacing() -> Value {
    or_null(number(0.5, 5.0, "From line to line, in parts of the font size (1.3)"))
}

/// What only one kind of layer has.
fn own(kind: Kind) -> Value {
    match kind {
        Kind::Group => json!({}),
        Kind::Frame => json!({
            "corners": corners(),
            "clip": flag("Whether what goes over its edge is cut off"),
            "layout": or_null(described(
                object(json!({
                    "direction": need(choice(&DIRECTIONS, "Beside each other, or below each other")),
                    "gap": with(number(0.0, 10_000.0, "The room between two layers (0)"), &[("unit", json!("pt"))]),
                    "padding": described(
                        object(json!({
                            "left": number(0.0, 10_000.0, "Left"), "top": number(0.0, 10_000.0, "Top"),
                            "right": number(0.0, 10_000.0, "Right"), "bottom": number(0.0, 10_000.0, "Bottom"),
                        })),
                        "The room between its edges and its layers",
                    ),
                    "align": choice(&LAYOUT_ALIGNS, "Where they lie across the direction (start); `baseline` puts words on one line, horizontal only"),
                    "distribute": choice(&DISTRIBUTES, "Where they lie along it when there is room left (start)"),
                })),
                "Puts its layers in a row or a column, in their order; they then have no `x` and `y` of their own. Without it they lie where their `frame` says",
            )),
        }),
        Kind::Shape => json!({ "geometry": geometry("Its outline (a rectangle without it)"), "corners": corners() }),
        Kind::Text => joined(
            letters(),
            json!({
                "text": text("The words; `\\n` starts a new line"),
                "textStyle": or_null(text("The text style it takes what is not given here from (`textStyle:…`)")),
                "align": or_null(choice(&ALIGNS, "Where the lines lie from side to side (left)")),
                "verticalAlign": or_null(choice(&VERTICAL_ALIGNS, "Where the words lie in a box that is higher than they are (top)")),
                "lineSpacing": line_spacing(),
                "ranges": or_null(list(
                    "Parts of the words that look otherwise, in order; other words without `ranges` clear them",
                    joined(
                        letters_of_a_part(),
                        json!({
                            "start": need(whole(0, 20_000, "Its first character, counted from 0")),
                            "end": need(whole(1, 20_000, "The character after its last")),
                        }),
                    ),
                )),
                "corners": corners(),
            }),
        ),
        Kind::Image => json!({
            "geometry": geometry("The outline it is seen through, such as an ellipse (its box without it)"),
            "corners": corners(),
            "crop": or_null(described(
                object(json!({
                    "left": number(0.0, 0.99, "Left"), "top": number(0.0, 0.99, "Top"),
                    "right": number(0.0, 0.99, "Right"), "bottom": number(0.0, 0.99, "Bottom"),
                })),
                "What is cut off each side of the picture, in parts of it",
            )),
            "focus": or_null(described(
                object(json!({
                    "x": need(number(0.0, 1.0, "From left, 0, to right, 1")),
                    "y": need(number(0.0, 1.0, "From top, 0, to bottom, 1")),
                })),
                "What stays in sight where the box has other proportions than the picture, which always covers it (the middle)",
            )),
        }),
        Kind::Code => json!({ "text": text("What the QR code says, usually a link that starts with `https://`"), "corners": corners() }),
    }
}

/// [`letters`] for a part of a text, which leaves out what is as in the rest.
fn letters_of_a_part() -> Value {
    json!({
        "fontFamily": text("The font"),
        "fontWeight": whole(100, 900, "How heavy the letters are"),
        "fontSize": with(number(1.0, 5_000.0, "How large the letters are"), &[("unit", json!("pt"))]),
        "color": color("The color of the letters"),
        "colorSwatch": text("The brand color of the letters (`swatch:…`)"),
        "letterSpacing": number(-0.5, 2.0, "Added after each letter, in parts of the font size"),
    })
}

fn geometry(description: &str) -> Value {
    let description = format!(
        "{description}: `{{preset}}` with a name such as rect, roundRect, ellipse, triangle, diamond, star5, heart, rightArrow or line, or `{{paths: [{{width, height, d}}]}}`"
    );
    or_null(shared("office.Geometry", &description))
}

/// What a picture is read from.
fn picture() -> Value {
    json!({
        "path": text("The picture file to read: PNG, JPEG, WebP or GIF"),
        "data": not_a_file(text("The file's bytes, base64, instead of `path`")),
        "mimeType": text("The media type of `data`, such as `image/png`"),
        "asset": shared("kdm.AssetRef", "A picture the host keeps, as it named it, instead of `path`"),
    })
}

fn layer_command(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Frame => ("Frame", "a frame: a box that holds layers, has a look of its own and may lay them out"),
        Kind::Group => ("Group", "a group"),
        Kind::Shape => ("Shape", "a shape: a rectangle, an ellipse, a line, an arrow or an outline of its own"),
        Kind::Text => ("Text", "a text"),
        Kind::Image => ("Image", "a picture from a file"),
        Kind::Code => ("QR code", "a QR code"),
    }
}

fn add(kind: Kind) -> KitCommand {
    let (title, what) = layer_command(kind);
    let more = match kind {
        Kind::Text => {
            " Without `frame.width` it is one line as wide as its words; with it, lines break there. Without `frame.height` it is as high as its lines."
        }
        Kind::Image => {
            " It covers its box and is cut, never stretched. Without `frame.width` and `frame.height` it has the picture's own proportions, no larger than what it lies in."
        }
        Kind::Frame => " One with a `layout` may leave out `frame.width` or `frame.height`: it is then as large as its layers.",
        Kind::Shape => " Its `frame.width` and `frame.height` are required.",
        Kind::Code => {
            " It has dark squares on white with the white edge readers need; one side of `frame` is enough. Export the page and scan it before it is printed."
        }
        Kind::Group => "",
    };
    let mut own = own(kind);
    if let Some(text) = own.get_mut("text") {
        *text = need(text.clone());
    }
    if kind == Kind::Image {
        own = joined(picture(), own);
    }
    let place = json!({
        "parent": need(text("What it goes in: a page, a frame or a group (`page:…`, `layer:…`)")),
        "index": whole(0, 20_000, "Its place in the order from back to front, counted from 0; in front of the others without it"),
        "name": text("What it is called in the list of layers"),
        "frame": frame("Its box in what it goes in"),
    });
    let answer =
        json!({ "id": need(text("The layer (`layer:…`)")), "frame": need(frame("Where it lies in what it is in, and how large it came out")) });
    let command = change(
        &format!("{}.add", kind.word()),
        title,
        &format!("Adds {what}, in front of the layers its page, frame or group has.{more}"),
        joined(place, joined(own, common(true))),
    );
    naming(menu(answers(command, answer), "Insert", None), &["parent", "fillSwatch", "strokeSwatch", "colorSwatch", "textStyle"], PUT_IN)
}

fn set(kind: Kind) -> KitCommand {
    let (title, _) = layer_command(kind);
    let word = kind.word();
    let more = match kind {
        Kind::Text => "Changes the words of a text and how they look.",
        Kind::Image => "Changes how a picture is cut and framed, or puts another file in its place, with `path`, `data` or `asset`.",
        Kind::Frame => "Changes a frame: its look, its box, or how it lays out its layers.",
        Kind::Shape => "Changes the outline, the look or the box of a shape.",
        Kind::Code => "Changes what a QR code says, or how it looks.",
        Kind::Group => "Changes a group.",
    };
    let mut own = own(kind);
    if kind == Kind::Image {
        own = joined(picture(), own);
    }
    let mut mine = json!({
        "id": need(text(&format!("The layer, of the kind {word} (`layer:…`)"))),
        "frame": frame("Its box: any of the four, the others stay. A side that is given is `fixed` from then on"),
    });
    if kind == Kind::Text {
        let fit = flag(
            "Whether a heading is kept in the room it has, with other words or larger letters: lines end between words, and the letters get smaller where the longest line would be too wide",
        );
        mine = joined(mine, json!({ "fit": fit }));
    }
    let command = change(
        &format!("{word}.set"),
        &format!("{title} settings"),
        &format!("{more} What is left out stays as it is; `null` takes it away."),
        joined(mine, joined(own, common(false))),
    );
    on(answers(command, json!({ "frame": need(frame("Where the layer lies now, and how large it is")) })), "id", SET_ON)
}

fn scope() -> Value {
    choice(&["person", "agent"], "Whose last step: the person's or the agent's")
}

fn history(can_undo: bool, can_redo: bool) -> Vec<KitCommand> {
    let undo = change(
        "edit.undo",
        "Undo",
        "Takes back the last step of one scope, the person's or the agent's: the caller's own unless `scope` says. Later steps of the other stay.",
        json!({ "scope": scope() }),
    );
    let redo = change(
        "edit.redo",
        "Redo",
        "Makes the step again that was last taken back in one scope, the caller's own unless `scope` says.",
        json!({ "scope": scope() }),
    );
    vec![
        KitCommand { enabled: can_undo, ..menu(undo, "Edit", Some("Cmd+Z")) },
        KitCommand { enabled: can_redo, ..menu(redo, "Edit", Some("Cmd+Shift+Z")) },
        answers(
            change(
                "edit.steps",
                "Several steps",
                "Runs several commands as one step to undo: all of them, or none when one is refused.",
                json!({
                    "steps": need(list(
                        "The commands in their order, at most 1000; `$n` where a parameter names an object stands for the `id` that step n answered, counted from 0",
                        json!({
                            "command": need(text("A command that changes the design")),
                            "params": json!({ "type": "object", "description": "Its parameters", "additionalProperties": true }),
                        }),
                    )),
                }),
            ),
            json!({ "results": need(with(node("array", "What each command answered"), &[("items", json!({ "type": "object", "additionalProperties": true }))])) }),
        ),
    ]
}

fn objects() -> Vec<KitCommand> {
    const ANY: Types = &[("ids", &[types::PAGE, types::LAYER, types::SWATCH, types::TEXT_STYLE])];
    const COPIED: Types = &[("ids", &[types::PAGE, types::LAYER]), ("parent", HOLDER)];
    let delete = change(
        "edit.delete",
        "Delete",
        "Deletes pages, layers, brand colors or text styles, with what is in them. A frame that is as large as its layers, such as a button around its words, goes with the last of them. Layers that followed a deleted one on pages of other sizes stay and keep their look. A color or a style that is still used is refused, and what uses it is named.",
        json!({ "ids": need(ids("What to delete, of any kind")) }),
    );
    let duplicate = change(
        "edit.duplicate",
        "Duplicate",
        "Copies layers, each in front of its original, or pages, each behind its original. `parent` puts the copies of layers in another page, frame or group.",
        json!({
            "ids": need(ids("The layers or the pages to copy")),
            "parent": text("Where the copies of layers go, when it is elsewhere (`page:…`, `layer:…`)"),
            "offset": described(
                object(json!({
                    "x": need(number(-MAX_DISTANCE, MAX_DISTANCE, "To the right")),
                    "y": need(number(-MAX_DISTANCE, MAX_DISTANCE, "Down")),
                })),
                "How far from its original each copy lies",
            ),
        }),
    );
    let duplicate = KitCommand {
        objects: &["parent"],
        ..on(answers(duplicate, json!({ "ids": need(ids("The copies, in the order of `ids`")) })), "ids", COPIED)
    };
    vec![menu(on(delete, "ids", ANY), "Edit", Some("Delete")), menu(duplicate, "Edit", Some("Cmd+D"))]
}

fn files() -> Vec<KitCommand> {
    const DRAWN: Types = &[("target.objectId", &[types::PAGE, types::LAYER])];
    const EXPORTED: Types = &[("ids", &[types::PAGE, types::LAYER])];
    let name = || need(text("The design's name, 1 to 200 characters"));
    let properties = answers(
        change(
            "file.properties",
            "Properties…",
            "Answers facts about the design (its pages and their sizes, how many layers, pictures and fonts) and its name; with `set` gives it another name.",
            json!({ "set": described(object(json!({ "name": name() })), "What to change") }),
        ),
        json!({
            "facts": need(list("The facts, to be shown one below another", json!({ "label": need(text("What it is")), "value": need(text("Its value, as text")) }))),
            "metadata": need(described(object(json!({ "name": name() })), "What `set` changes")),
        }),
    );
    let render = naming(
        read(
            "file.render",
            "Picture",
            "Draws a page, or one layer of it with what lies around it, as a PNG to look at. The first page without `target`.",
            json!({
                "target": described(object(json!({ "objectId": text("A page or a layer (`page:…`, `layer:…`), as `target` of a check names it") })), "What to draw"),
                "scale": number(0.0, 8.0, "Pixels for each point, above 0 (1)"),
                "maxSize": whole(16, 4_096, "The longest side in pixels; the scale is brought down to fit"),
            }),
            json!({
                "png": need(text("The picture, base64")),
                "mimeType": need(text("`image/png`")),
                "width": need(node("integer", "In pixels")),
                "height": need(node("integer", "In pixels")),
                "scale": need(node("number", "How many pixels a point has")),
                "page": need(text("The page it is of (`page:…`)")),
                "x": need(node("number", "Where on the page its left edge is")),
                "y": need(node("number", "Where on the page its top edge is")),
            }),
        ),
        &["target.objectId"],
        DRAWN,
    );
    let export = naming(
        read(
            "file.export",
            "Export…",
            "Answers pages, or chosen layers, as files: PNG or JPEG pictures, SVG with words as outlines, or one PDF with a page for each. Refused while a picture of theirs is missing.",
            json!({
                "format": need(choice(&["png", "jpg", "svg", "pdf"], "The kind of file")),
                "pages": text("Which pages, counted from 1: `1-3,5`. Without it a PDF has all of them, and another format is of the first"),
                "ids": ids("Pages or layers to export, instead of `pages`; layers of one page come as one picture, as they lie together"),
                "perObject": flag("One file for each of `ids`; without it a PDF has them as its pages"),
                "scale": with(number(0.1, 8.0, "Pixels for each point: 2 is twice as fine (1). A picture has at most 65,535 on a side. Formats: png, jpg."), &[("default", json!(1))]),
                "quality": with(whole(1, 100, "How little is lost: 100 is best and largest (90). Formats: jpg."), &[("default", json!(90))]),
                "background": json!({
                    "description": "What is behind the layers instead of what fills the page: a color, or `transparent` for nothing. Formats: png, jpg, svg.",
                    "oneOf": [color("A color, `{rgb: \"#RRGGBB\"}`"), choice(&["transparent"], "Nothing (not in a JPEG)")],
                }),
            }),
            json!({
                "format": need(text("The kind of file")),
                "mime": text("Its media type, when it is one file"),
                "extension": text("Its extension, without the dot"),
                "name": text("A name for the file"),
                "base64": text("The file's bytes, base64, when it is one file"),
                "outputs": list("The files, for the host to take, when there are several", json!({
                    "id": need(not_a_file(text("Names the file for the host"))),
                    "suggestedName": need(text("A name for the file")),
                    "mime": need(text("Its media type")),
                    "size": need(node("integer", "How many bytes it is")),
                })),
            }),
        ),
        &["ids"],
        EXPORTED,
    );
    vec![menu(properties, "File", None), menu(import(), "File", None), render, menu(export, "File", Some("Cmd+Shift+E"))]
}

fn import() -> KitCommand {
    const PUT_IN: Types = &[("parent", HOLDER)];
    let import = change(
        "file.import",
        "Import…",
        "Brings in what another file holds. Shapes, words and pictures of an SVG become layers that can be changed; what a design has nothing like, such as a mask or a filter, becomes a picture of it. Each page of a PDF, or of an AI file saved with its PDF, becomes a picture, as a picture file does. The file becomes pages of its own; with `parent` it goes in there as one layer.",
        json!({
            "path": text("The file to read: SVG, PDF, AI, PNG, JPEG, WebP or GIF"),
            "base64": not_a_file(text("The file's bytes instead of `path`")),
            "name": text("What the new pages, or the layer, are called; the file's name without it"),
            "pages": text("Which pages of a PDF, counted from 1: `1-3,5`. All of them without it"),
            "parent": text("Where it goes instead of pages of its own: a page, a frame or a group (`page:…`, `layer:…`). A file, or one page of it"),
            "frame": frame("With `parent`: where it goes and how large it is, in its own proportions. As large as it is without a size, but no larger than what it goes in"),
            "index": whole(0, 20_000, "Its place among the pages, or with `parent` in the order from back to front, counted from 0; the last without it"),
        }),
    );
    let output = json!({
        "pages": need(ids("The new pages")),
        "ids": need(ids("With `parent`: the new layer, which holds the others")),
        "drawnAsPictures": need(ids("Layers that are a picture of something a design has nothing like, or of a page")),
        "missingFonts": need(ids("Fonts the file names that are not here: another stands in for each")),
        "missingImages": need(node("integer", "How many pictures it names and does not hold: they are left out")),
    });
    naming(answers(import, output), &["parent"], PUT_IN)
}

/// How wide or high a page is.
fn page_side(description: &str) -> Value {
    with(number(MIN_SIDE, MAX_SIDE, description), &[("unit", json!("pt"))])
}

fn pages() -> Vec<KitCommand> {
    const FILLED: Types = &[("fillSwatch", &[types::SWATCH])];
    const SET: Types = &[("id", &[types::PAGE]), ("fillSwatch", &[types::SWATCH])];
    let page = || need(text("The page (`page:…`)"));
    let fill = || {
        json!({
            "fill": or_null(shared("office.Fill", "What is behind its layers: `{color}`, `{gradient}` or `{none: true}` (white)")),
            "fillSwatch": or_null(text("The brand color behind its layers (`swatch:…`), instead of `fill`")),
        })
    };
    let insert = change(
        "page.insert",
        "New page",
        "Adds an empty white page. Common sizes: 1080 × 1440 for a post in portrait, 1080 × 1080 square, 1080 × 1920 for a story, 1200 × 630 for a link, 900 × 383 for an article's cover.",
        joined(
            json!({
                "width": need(page_side("How wide it is")),
                "height": need(page_side("How high it is")),
                "name": text("What it is called"),
                "index": whole(0, 500, "Its place among the pages, counted from 0; the last without it"),
            }),
            fill(),
        ),
    );
    let adapt = change(
        "page.adapt",
        "Another size",
        "Makes the same design on a new page of another size, its layers put where they go there. The new page follows the first: a word or a color changed there changes here too, except what was set here. `needsReview` says that it should be looked at: draw it and move what is not right.",
        json!({
            "id": need(text("The page it is made of (`page:…`)")),
            "width": need(page_side("How wide the new one is")),
            "height": need(page_side("How high the new one is")),
            "name": text("What the new page is called"),
            "ids": ids("The layers of the first page that go along (`layer:…`), with what is in them; the others are hidden there and leave no room. All when left out"),
        }),
    );
    let new = || json!({ "id": need(text("The page (`page:…`)")) });
    let adapted = joined(new(), json!({ "needsReview": need(flag("Whether the arrangement should be looked at")) }));
    vec![
        menu(naming(answers(insert, new()), &["fillSwatch"], FILLED), "Insert", None),
        on(
            change(
                "page.set",
                "Page settings",
                "Changes what is behind the layers of a page, or its size; the layers stay where they are. page.adapt arranges them for another size.",
                joined(
                    json!({ "id": page(), "width": page_side("How wide it is, with `height`"), "height": page_side("How high it is, with `width`") }),
                    fill(),
                ),
            ),
            "id",
            SET,
        ),
        on(
            change(
                "page.rename",
                "Rename page",
                "Gives a page another name, which its exported file has too.",
                json!({ "id": page(), "name": need(text("Its name, 1 to 200 characters")) }),
            ),
            "id",
            PAGE,
        ),
        on(
            change(
                "page.move",
                "Move page",
                "Puts a page in another place among the pages.",
                json!({ "id": page(), "index": need(whole(0, 500, "Its new place, counted from 0")) }),
            ),
            "id",
            PAGE,
        ),
        menu(on(answers(adapt, adapted), "id", PAGE), "Page", None),
    ]
}

/// Whole pages from words, an arrangement and a look.
fn composing() -> Vec<KitCommand> {
    use crate::compose::{LANGUAGES, arrangements, kinds, looks, marks};
    let about = || need(text("What it is good for"));
    let list_of = json!({
        "arrangements": need(list("The arrangements", json!({
            "id": need(text("Its name, for `arrangement`")),
            "kinds": need(ids("What it is made for")),
            "about": about(),
            "details": whole(0, 6, "With `kind`: how many `details` it has room for on a page of the usual size. The `figure` and the `brand` take one each where they have no place of their own"),
            "needs": text("What it cannot do without: a `picture`, a `figure`, `details`; or one `sentence` as the title"),
            "pictured": flag("Whether it shows a picture when it is given one"),
            "marked": flag("Whether it shows a mark, which it then needs"),
        }))),
        "looks": need(list("The looks", json!({ "id": need(text("Its name, for `look`")), "about": need(text("Its colors and letters, and what they suit")) }))),
        "marks": list("The marks, for logos", json!({ "id": need(text("Its name, for `mark`")), "about": about() })),
    });
    let colors = |description: &str| {
        let members = json!({
            "paper": need(color("Behind everything")),
            "ink": need(color("Small words")),
            "main": need(color("The title and large areas")),
            "accent": need(color("Small things that catch the eye")),
            "soft": color("Quiet areas; one between `paper` and `main` without it"),
        });
        described(object(members), description)
    };
    let words = described(
        object(json!({
            "title": need(text("What is read first: at most 12 Chinese characters or 5 words. `\\n` only where a break reads well")),
            "kicker": text("A small line over the title: what it is, or for whom"),
            "subtitle": text("One short sentence"),
            "details": ids("Up to 6 facts, each a line: a date, a place, a point"),
            "action": text("What to do, 2 to 5 words, as a button"),
            "figure": text("A price or a number that is the message, such as `50%`"),
            "brand": text("Who it is from"),
        })),
        "What the page says. Without it the page's own words, and its picture, are arranged another way: in its place when it was made here, else on a new page",
    );
    let language = || choice(&LANGUAGES, "The language layers and brand colors are named in (that of the title)");
    let page = |description: &str| need(text(description));
    let compose = change(
        "page.compose",
        "Compose page",
        "Makes a finished page of words: the arrangement sizes and places them, the look gives colors and letters. It goes on a page that is empty, or still as it was made here, and pages of other sizes that follow it are made again. A page that was worked on stays as it is, and the design goes on a new page after it. Without `words` a page that was made here is arranged another way in its place, and what was added to it stays. Here means since the design was opened: a page that came with its file is one that was worked on. What it makes are layers and brand colors like any others.",
        joined(
            json!({
                "id": page("The page (`page:…`), of any size"),
                "width": page_side("How wide the page of the design is, with `height`; as wide as the page is without it"),
                "height": page_side("How high the page of the design is, with `width`; as high as the page is without it"),
                "arrangement": need(choice(&arrangements(), "How the words are put; arrangement.list says what each is good for")),
                "look": choice(&looks(), "Its colors and letters; those of the design without it"),
                "colors": colors("Colors of your own in place of the look's; they are made readable on each other"),
                "words": words,
                "mark": choice(&marks(), "The figure of a logo; an arrangement that is `marked` needs one"),
                "recolor": flag("Whether the brand colors change to those given, on every page. Without it they stay when another page has them"),
                "language": language(),
            }),
            picture(),
        ),
    );
    let made = json!({
        "id": need(text("The page the design is on (`page:…`): the one that was named, or a new one after it when that has work of its own")),
        "ids": need(ids("The new layers that lie on the page, from back to front")),
        "leftOut": ids("The members of `words` the arrangement has no room for: take another, or say it shorter"),
        "kept": ids("What was not made here and stays as it is: layers that lie in front of the new ones, or behind all, and pages of other sizes that were worked on and follow no more"),
    });
    let recolor = change(
        "page.recolor",
        "Recolor page",
        "Gives a page the colors of a look, readable on each other; its words and layers stay. Where the design has the brand colors of page.compose, every page that uses them changes. Give `look` or `colors`.",
        json!({
            "id": page("The page (`page:…`)"),
            "look": choice(&looks(), "The look whose colors it takes; the letters stay"),
            "colors": colors("Colors of your own"),
            "language": language(),
        }),
    );
    vec![
        read(
            "arrangement.list",
            "Arrangements and looks",
            "Answers how page.compose can arrange words, the looks it can give them and the marks a logo can have, each with what it is good for.",
            json!({ "kind": choice(&kinds(), "Only the arrangements for this") }),
            list_of,
        ),
        on(answers(compose, made), "id", PAGE),
        on(recolor, "id", PAGE),
    ]
}

fn layers() -> Vec<KitCommand> {
    const MOVED: Types = &[("ids", &[types::LAYER]), ("parent", HOLDER)];
    let kinds = [Kind::Frame, Kind::Shape, Kind::Text, Kind::Image, Kind::Code];
    let mut all: Vec<KitCommand> = kinds.into_iter().flat_map(|kind| [add(kind), set(kind)]).collect();
    let several = json!({ "ids": need(ids("The layers, of any kind (`layer:…`)")), "frame": frame("The box of each of them: any of the four, the others stay") });
    let layer_set = change(
        "layer.set",
        "Layer settings",
        "Changes what every kind of layer has, on one or several: place, size, look, whether they are shown. What only a text or a picture has is set with text.set, image.set and the like.",
        joined(several, common(false)),
    );
    let moved = change(
        "layer.move",
        "Move layer",
        "Puts layers in another frame, group or page part, or in another place in the order from back to front. They stay where they are on the page, unless a frame lays them out.",
        json!({
            "ids": need(ids("The layers, all on one page; they keep the order given here")),
            "parent": text("What they go in (`page:…`, `layer:…`); what holds the first of them without it"),
            "index": whole(0, 20_000, "The place of the first in the order from back to front, counted from 0; in front of all others without it"),
        }),
    );
    let resize = change(
        "layer.resize",
        "Scale layer",
        "Makes a layer and all in it larger or smaller in proportion, letters, lines and gaps with it; its top left corner stays. The set commands change a side alone.",
        json!({
            "id": need(text("The layer (`layer:…`)")),
            "width": number(0.01, MAX_DISTANCE, "How wide it is to be; or give `height`"),
            "height": number(0.01, MAX_DISTANCE, "How high it is to be; or give `width`"),
        }),
    );
    all.extend([
        on(layer_set, "ids", SET_ON),
        on(
            change(
                "layer.rename",
                "Rename layer",
                "Gives a layer another name in the list of layers.",
                json!({ "id": need(text("The layer (`layer:…`)")), "name": need(text("Its name, 1 to 200 characters")) }),
            ),
            "id",
            LAYER,
        ),
        KitCommand { objects: &["parent"], ..on(moved, "ids", MOVED) },
        on(answers(resize, json!({ "frame": need(frame("Where the layer lies now, and how large it is")) })), "id", LAYER),
    ]);
    all
}

fn arranging() -> Vec<KitCommand> {
    let beside = || need(ids("The layers, in the same page, frame or group (`layer:…`)"));
    let group = change(
        "arrange.group",
        "Group",
        "Puts layers in a group, which moves and turns as one; they stay where they are.",
        json!({ "ids": beside(), "name": text("What the group is called") }),
    );
    let ungroup = change(
        "arrange.ungroup",
        "Ungroup",
        "Takes groups or frames apart: their layers stay where they are, and the look of a frame goes.",
        json!({ "ids": need(ids("The groups or frames (`layer:…`)")) }),
    );
    let stack = |id: &str, title: &str, description: &str, shortcut: &str| {
        menu(on(change(id, title, description, json!({ "ids": beside() })), "ids", LAYERS), "Arrange", Some(shortcut))
    };
    let align = change(
        "arrange.align",
        "Align",
        "Puts layers in line with each other, by the box around all of them; a single one in line with its page.",
        json!({
            "ids": need(ids("The layers, all on one page (`layer:…`)")),
            "horizontal": choice(&HORIZONTAL, "Which edges, or the middles, are put in line from side to side"),
            "vertical": choice(&VERTICAL, "Which edges, or the middles, are put in line up and down"),
        }),
    );
    let distribute = change(
        "arrange.distribute",
        "Distribute",
        "Puts the same room between three or more layers; the outer two stay.",
        json!({ "ids": need(ids("The layers, all on one page (`layer:…`)")), "axis": need(choice(&["horizontal", "vertical"], "Beside each other, or below each other")) }),
    );
    vec![
        menu(on(answers(group, json!({ "id": need(text("The group (`layer:…`)")) })), "ids", LAYERS), "Arrange", Some("Cmd+G")),
        menu(on(answers(ungroup, json!({ "ids": need(ids("The layers that were in them")) })), "ids", LAYERS), "Arrange", Some("Cmd+Shift+G")),
        menu(on(align, "ids", LAYERS), "Arrange", None),
        menu(on(distribute, "ids", LAYERS), "Arrange", None),
        stack("arrange.bringToFront", "Bring to front", "Puts layers in front of all others they lie with.", "Cmd+Shift+]"),
        stack("arrange.bringForward", "Bring forward", "Puts layers one place nearer to the front.", "Cmd+]"),
        stack("arrange.sendBackward", "Send backward", "Puts layers one place nearer to the back.", "Cmd+["),
        stack("arrange.sendToBack", "Send to back", "Puts layers behind all others they lie with.", "Cmd+Shift+["),
    ]
}

fn brand() -> Vec<KitCommand> {
    const COLORED: Types = &[("colorSwatch", &[types::SWATCH])];
    const SET: Types = &[("id", &[types::TEXT_STYLE]), ("colorSwatch", &[types::SWATCH])];
    let name = || need(text("Its name, 1 to 200 characters"));
    let used = || json!({ "used": need(ids("The pages, layers and text styles that changed with it")) });
    let looks = || joined(letters(), json!({ "lineSpacing": line_spacing() }));
    let swatch = change(
        "swatch.add",
        "New brand color",
        "Adds a color of the brand. What names it, with `fillSwatch`, `strokeSwatch` or `colorSwatch`, changes when it does.",
        json!({ "name": name(), "color": need(color("The color, `{rgb: \"#RRGGBB\"}`")) }),
    );
    let style = change(
        "style.add",
        "New text style",
        "Adds a text style of the brand, such as a heading. A text that names it as `textStyle` takes from it what it does not say itself.",
        joined(json!({ "name": name() }), looks()),
    );
    vec![
        answers(swatch, json!({ "id": need(text("The color (`swatch:…`)")) })),
        on(
            answers(
                change(
                    "swatch.set",
                    "Change brand color",
                    "Gives a brand color another value, everywhere it is used.",
                    json!({ "id": need(text("The color (`swatch:…`)")), "color": need(color("Its new value, `{rgb: \"#RRGGBB\"}`")) }),
                ),
                used(),
            ),
            "id",
            SWATCH,
        ),
        on(
            change(
                "swatch.rename",
                "Rename brand color",
                "Gives a brand color another name.",
                json!({ "id": need(text("The color (`swatch:…`)")), "name": name() }),
            ),
            "id",
            SWATCH,
        ),
        naming(answers(style, json!({ "id": need(text("The text style (`textStyle:…`)")) })), &["colorSwatch"], COLORED),
        on(
            answers(
                change(
                    "style.set",
                    "Change text style",
                    "Changes a text style, and with it every text that takes it. What is left out stays; `null` takes it away.",
                    joined(json!({ "id": need(text("The text style (`textStyle:…`)")) }), looks()),
                ),
                used(),
            ),
            "id",
            SET,
        ),
        on(
            change(
                "style.rename",
                "Rename text style",
                "Gives a text style another name.",
                json!({ "id": need(text("The text style (`textStyle:…`)")), "name": name() }),
            ),
            "id",
            STYLE,
        ),
    ]
}

/// The fields of a layer as they are read: each in the form the set commands take it, but never `null`.
fn told_of_a_layer() -> Value {
    let kinds = [Kind::Frame, Kind::Group, Kind::Shape, Kind::Text, Kind::Image, Kind::Code];
    let taken = kinds.into_iter().map(own).fold(common(false), joined);
    let more = json!({
        "text": text("The words of a text, or what a QR code says"),
        "asset": shared("kdm.AssetRef", "The file of a picture"),
        "source": text("The layer it follows, on a page made by page.adapt (`layer:…`)"),
    });
    let mut told = Map::new();
    for (name, node) in joined(taken, more).as_object_mut().into_iter().flatten() {
        let value = node.get("oneOf").and_then(|either| either.get(0)).cloned().unwrap_or_else(|| node.take());
        let said = value.get("description").and_then(Value::as_str).unwrap_or_default().trim_end_matches(OR_NULL).to_owned();
        told.insert(name.clone(), described(value, &said));
    }
    Value::Object(told)
}

fn reads() -> Vec<KitCommand> {
    let any = |description: &str| json!({ "type": "object", "description": description, "additionalProperties": true });
    let many = |description: &str| need(with(node("array", description), &[("items", json!({ "type": "object", "additionalProperties": true }))]));
    let layer = told_of_a_layer();
    let told = json!({
        "id": need(text("The layer")),
        "kind": need(text("frame, group, shape, text, image or code")),
        "name": need(text("Its name")),
        "page": need(text("The page it is on")),
        "parent": need(text("What it lies in")),
        "frame": need(frame("Its box in what it lies in, as it came out")),
        "bounds": need(frame("The box around it on the page, turned as it is")),
        "drawn": need(any("What it is drawn with, brand, text style and source filled in; for a text also `lines` and `textHeight`")),
        "inherited": ids("The fields it takes from the layer it follows (`source`)"),
        "layers": need(ids("The layers in it, from back to front")),
    });
    vec![
        read(
            "file.inspect",
            "Structure",
            "Answers the whole design: its pages with their layers from back to front, each with its kind, name and box and the first 200 characters of its words, and the brand's colors and text styles.",
            json!({}),
            json!({
                "name": need(text("The design's name")),
                "pages": many("Each with `id`, `name`, `size`, what is behind its `layers`, and `source`, the page it is another size of"),
                "swatches": many("The brand's colors: `id`, `name`, `color`"),
                "textStyles": many("The brand's text styles: `id`, `name` and what each sets"),
                "missingImages": ids("Layers whose picture file is not there (`layer:…`)"),
            }),
        ),
        on(
            read(
                "layer.get",
                "Read layer",
                "Answers all that one layer says of itself, as the set commands take it and without what it does not say, and what it is drawn with when its brand, its text style and the layer it follows are taken in.",
                json!({ "id": need(text("The layer (`layer:…`)")) }),
                joined(told, layer),
            ),
            "id",
            LAYER,
        ),
        read(
            "font.list",
            "Fonts",
            "Answers the fonts words can be set in, by name, with their weights and whether they have Chinese characters.",
            json!({ "query": text("Only those with this in their name") }),
            json!({
                "fonts": need(list("The fonts, those that are always there first", json!({
                    "fontFamily": need(text("The name `fontFamily` takes")),
                    "weights": list("The weights it is drawn in; others are made from the nearest", json!({ "from": need(node("integer", "The lightest")), "to": need(node("integer", "The heaviest")) })),
                    "chinese": flag("Whether it has Chinese characters"),
                    "names": ids("Its names in other languages"),
                }))),
                "more": need(node("integer", "How many more there are: ask with `query`")),
            }),
        ),
    ]
}

/// Finding words, and putting others there.
fn finding() -> Vec<KitCommand> {
    let query = || {
        json!({
            "text": need(text("What to look for")),
            "matchCase": flag("Capital and small letters are not the same"),
            "wholeWord": flag("Only where no letter comes directly before or after it"),
        })
    };
    let found = || {
        json!({
            "count": need(node("integer", "How many matches there are")),
            "current": need(node("integer", "Which of them this is, counted from 1; 0 when there is none")),
            "id": text("The text it is in (`layer:…`)"),
            "start": node("integer", "The first character of it there, counted from 0"),
            "end": node("integer", "The character after it"),
        })
    };
    let find = read(
        "edit.find",
        "Find…",
        "Finds words in the texts of all pages: the next match with each call. A text that follows one of another page is not counted, since it changes with that.",
        joined(query(), json!({ "backward": flag("The match before instead of the next") })),
        found(),
    );
    let replace = change(
        "edit.replace",
        "Replace…",
        "Puts other words where some are found, and goes on to the next match; with `all` on every page in one step. The new words look like those they replace.",
        joined(
            query(),
            json!({ "replacement": need(text("What to put there; empty takes the words away")), "all": flag("Every match on all pages") }),
        ),
    );
    let replaced = joined(found(), json!({ "replaced": need(node("integer", "How many were replaced")) }));
    vec![menu(find, "Edit", Some("Cmd+F")), menu(answers(replace, replaced), "Edit", Some("Cmd+Alt+F"))]
}

/// Every command, in the order menus and lists have them.
pub fn commands(can_undo: bool, can_redo: bool) -> Vec<KitCommand> {
    [reads(), files(), history(can_undo, can_redo), finding(), objects(), pages(), composing(), layers(), arranging(), brand()].concat()
}
