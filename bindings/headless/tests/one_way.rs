//! One way per thing: what an agent is offered is exactly what the kit takes, through Kition's tools and
//! the real `kition-design` process.
//!
//! - T1 Each member a command lists is taken; one it does not list is refused by its name.
//! - T2 What is read and written back unchanged changes nothing.
//! - T3 The guide's examples run as written: `guide.rs`.
//! - T4 A command kept for a person's editor names what an agent uses.
//! - T5 Two runs of two steps with `basis` are taken by every design in `conformance/`.
//! - T6 A design of `conformance/` opened and saved without a change is the same file.
//! - T7 A write with `basis` is refused when another changed what it is about, and taken when they
//!   changed something else.
//! - T8 Each command is offered to agents or one of those that are not.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::kdm::asset::AssetRef;
use kition_kits::tools::{self, CallOptions};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Map, Value, json};

/// What an agent writes with.
const WRITES: [&str; 38] = [
    "arrange.align",
    "arrange.distribute",
    "arrange.group",
    "arrange.ungroup",
    "code.add",
    "code.set",
    "edit.delete",
    "edit.duplicate",
    "edit.redo",
    "edit.replace",
    "edit.undo",
    "file.import",
    "file.properties",
    "frame.add",
    "frame.set",
    "image.add",
    "image.set",
    "layer.move",
    "layer.rename",
    "layer.resize",
    "layer.set",
    "page.adapt",
    "page.compose",
    "page.insert",
    "page.move",
    "page.recolor",
    "page.rename",
    "page.set",
    "shape.add",
    "shape.set",
    "style.add",
    "style.rename",
    "style.set",
    "swatch.add",
    "swatch.rename",
    "swatch.set",
    "text.add",
    "text.set",
];
/// What it reads with.
const READS: [&str; 4] = ["arrangement.list", "edit.find", "font.list", "layer.get"];
/// Kition's tools do these for an agent (`design_inspect`, `design_export`).
const SHARED: [&str; 3] = ["file.inspect", "file.render", "file.export"];
/// What is kept for the editor, with what an agent uses instead.
const EDITOR: [(&str, &str); 5] = [
    ("arrange.bringForward", "layer.move"),
    ("arrange.bringToFront", "layer.move"),
    ("arrange.sendBackward", "layer.move"),
    ("arrange.sendToBack", "layer.move"),
    ("edit.steps", "design_run"),
];

/// A drawing another program made.
const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><circle cx="20" cy="20" r="16" fill="#C8102E"/><rect x="40" y="8" width="36" height="24"/></svg>"##;

struct Folder {
    dir: tempfile::TempDir,
    kits: KitManager,
    designs: std::cell::Cell<usize>,
}

impl Folder {
    fn new() -> Folder {
        let dir = tempfile::tempdir().unwrap();
        let definition = KitDefinition::from_manifest_text(kition_design::MANIFEST).unwrap();
        let program = PathBuf::from(env!("CARGO_BIN_EXE_kition-design"));
        let kits = KitManager::new(Some(dir.path().to_path_buf()), vec![(definition, Some(program))]);
        std::fs::write(dir.path().join("Photo.png"), photo("#334455")).unwrap();
        std::fs::write(dir.path().join("Logo.svg"), LOGO).unwrap();
        Folder { dir, kits, designs: std::cell::Cell::new(0) }
    }

    async fn call(&self, tool: &str, input: Value) -> Result<Value, Value> {
        match tools::call_as(&self.kits, tool, &input, CallOptions::default(), "agent-one-way").await {
            Some(Ok(answer)) => Ok(answer.output),
            Some(Err(error)) => Err(error.structured()),
            None => panic!("there is no {tool}"),
        }
    }

    async fn ok(&self, tool: &str, input: Value) -> Value {
        self.call(tool, input.clone()).await.unwrap_or_else(|error| panic!("{tool} {input}: {error}"))
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The design as a new file of the folder.
    fn put(&self, bytes: &[u8]) -> String {
        self.designs.set(self.designs.get() + 1);
        let name = format!("Design {}.kdesign", self.designs.get());
        std::fs::write(self.at(&name), bytes).unwrap();
        name
    }

    async fn step(&self, path: &str, command: &str, params: &Value) -> Result<Value, Value> {
        self.call("design_run", json!({ "path": path, "steps": [{ "command": command, "params": params }] })).await
    }

    async fn revision(&self, path: &str) -> Value {
        self.ok("design_inspect", json!({ "path": path })).await["revision"].clone()
    }

    fn open(&self, name: &str) -> DesignDocument {
        DesignDocument::open(name, &std::fs::read(self.at(name)).unwrap()).unwrap()
    }
}

/// A picture file of one color, another for each.
fn photo(rgb: &str) -> Vec<u8> {
    let mut doc = DesignDocument::create("Photo.kdesign", 40, 30).unwrap();
    doc.execute("page.set", json!({ "id": "page:page", "fill": { "color": { "rgb": rgb } } })).unwrap();
    doc.export("png", &json!({})).unwrap()
}

/// A design with two of everything, and what each is called here.
struct Made {
    bytes: Vec<u8>,
    ids: BTreeMap<&'static str, Value>,
}

fn made() -> Made {
    let mut doc = DesignDocument::create("Design.kdesign", 1000, 1000).unwrap();
    let mut ids = BTreeMap::from([("page", json!("page:page"))]);
    let mut add = |name: &'static str, command: &str, params: Value| {
        let id = doc.execute(command, params.clone()).unwrap_or_else(|error| panic!("{command} {params}: {error}"))["id"].clone();
        ids.insert(name, id.clone());
        id
    };
    let page = json!("page:page");
    let frame = |x: i32, y: i32, width: i32, height: i32| json!({ "x": x, "y": y, "width": width, "height": height });
    let red = add("red", "swatch.add", json!({ "name": "Red", "color": { "rgb": "#C8102E" } }));
    add("blue", "swatch.add", json!({ "name": "Blue", "color": { "rgb": "#005BBB" } }));
    let heading = add("heading", "style.add", json!({ "name": "Heading", "fontFamily": "Inter", "fontSize": 60, "colorSwatch": red }));
    add("body", "style.add", json!({ "name": "Body", "fontFamily": "Inter", "fontSize": 30 }));
    let card = add(
        "card",
        "frame.add",
        json!({ "parent": page, "name": "Card", "frame": { "x": 50, "y": 500, "width": 400 }, "fillSwatch": red, "layout": { "direction": "vertical", "gap": 10 } }),
    );
    add("first", "text.add", json!({ "parent": card, "text": "First line", "fontSize": 24 }));
    add("second", "text.add", json!({ "parent": card, "text": "Second line", "fontSize": 24 }));
    add("title", "text.add", json!({ "parent": page, "text": "A title", "textStyle": heading, "frame": { "x": 50, "y": 50 } }));
    add("shape", "shape.add", json!({ "parent": page, "frame": frame(500, 500, 100, 100), "fill": { "color": { "rgb": "#22AA44" } } }));
    add("other", "shape.add", json!({ "parent": page, "frame": frame(630, 500, 100, 100) }));
    add("third", "shape.add", json!({ "parent": page, "frame": frame(800, 520, 100, 100) }));
    add("photo", "image.add", json!({ "parent": page, "data": STANDARD.encode(photo("#111111")), "frame": frame(500, 700, 200, 150) }));
    add("again", "image.add", json!({ "parent": page, "data": STANDARD.encode(photo("#222222")), "frame": frame(750, 700, 200, 150) }));
    add("code", "code.add", json!({ "parent": page, "text": "https://example.com", "frame": { "x": 50, "y": 800, "width": 150 } }));
    let inner = add("inner", "shape.add", json!({ "parent": page, "frame": frame(50, 300, 40, 40) }));
    let beside = add("beside", "shape.add", json!({ "parent": page, "frame": frame(100, 300, 40, 40) }));
    add("group", "arrange.group", json!({ "ids": [inner, beside], "name": "Pair" }));
    add("empty", "page.insert", json!({ "width": 600, "height": 400, "name": "Empty" }));
    let lone = add("lone", "page.insert", json!({ "width": 600, "height": 400, "name": "Lone" }));
    let source = add("source", "text.add", json!({ "parent": lone, "text": "Followed", "frame": { "x": 20, "y": 20 }, "fontSize": 40 }));
    let small = add("small", "page.adapt", json!({ "id": lone, "width": 300, "height": 200, "name": "Small" }));
    let copy = |doc: &DesignDocument| {
        let design = doc.inspect().unwrap();
        let page = design["pages"].as_array().unwrap().iter().find(|page| page["id"] == small).unwrap().clone();
        page["layers"].as_array().unwrap().iter().find(|layer| layer["source"] == source).unwrap()["id"].clone()
    };
    let copy = copy(&doc);
    ids.insert("copy", copy);
    Made { bytes: doc.save(None).unwrap(), ids }
}

fn and(base: &Value, more: Value) -> Value {
    let mut all = base.clone();
    all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    all
}

/// The commands with each parameter they list, several calls where some exclude others.
fn calls(ids: &BTreeMap<&'static str, Value>) -> Vec<(&'static str, Value)> {
    let id = |name: &str| ids[name].clone();
    let color = json!({ "rgb": "#C24B2A" });
    let place = |x: i32| json!({ "x": x, "y": 40, "width": 120, "height": 60 });
    let corners = json!({ "topLeft": 4, "topRight": 4, "bottomRight": 8, "bottomLeft": 8 });
    // What every kind of layer takes, and what goes instead of a part of it.
    let look = json!({
        "rotation": 5, "opacity": 0.9, "blendMode": "multiply", "hidden": false, "locked": false,
        "fill": { "gradient": { "angle": 90, "stops": [{ "position": 0, "color": color }, { "position": 1, "color": { "rgb": "#FFFFFF", "alpha": 0.5 } }] } },
        "stroke": { "color": color, "width": 2, "dash": "dash", "penAlign": "inside" },
        "strokeSwatch": id("red"),
        "effects": { "shadow": { "color": color, "blur": 6, "distance": 3, "angle": 90 } },
        "sizing": { "horizontal": "fixed", "vertical": "fixed" },
        "ignoredChecks": ["design.outside-page"]
    });
    let new = |more: Value| and(&and(&look, json!({ "parent": id("page"), "index": 1, "name": "New", "frame": place(40) })), more);
    let brand = json!({ "fillSwatch": id("blue") });
    let letters = json!({ "fontFamily": "Inter", "fontWeight": 700, "fontSize": 28, "color": color, "letterSpacing": 0.01, "lineSpacing": 1.2 });
    let words = and(
        &letters,
        json!({
            "text": "Other words", "textStyle": id("body"), "align": "center", "verticalAlign": "center", "corners": corners,
            "ranges": [
                { "start": 0, "end": 2, "fontFamily": "Lora", "fontWeight": 700, "fontSize": 40, "color": color, "letterSpacing": 0.1 },
                { "start": 2, "end": 4, "colorSwatch": id("blue") }
            ]
        }),
    );
    let layout = json!({
        "corners": corners, "clip": true,
        "layout": { "direction": "horizontal", "gap": 4, "padding": { "left": 1, "top": 2, "right": 3, "bottom": 4 }, "align": "center", "distribute": "center" }
    });
    let outline = json!({ "geometry": { "preset": "ellipse" }, "corners": corners });
    let framed = and(&outline, json!({ "crop": { "left": 0.1, "top": 0.1, "right": 0.1, "bottom": 0.1 }, "focus": { "x": 0.2, "y": 0.8 } }));
    let encoded = |rgb: &str| json!({ "data": STANDARD.encode(photo(rgb)), "mimeType": "image/png" });
    // The design has this file already, as its host keeps it.
    let kept = json!({ "asset": AssetRef::of_bytes(&photo("#222222"), "image/png").with_name("Kept.png") });
    let on = |name: &str, more: &Value| and(more, json!({ "id": id(name) }));
    let all = and(&look, json!({ "frame": place(60) }));
    let found = json!({ "text": "line", "matchCase": true, "wholeWord": true });
    let colors = json!({ "paper": color, "ink": color, "main": { "rgb": "#1F5C45" }, "accent": color, "soft": color });
    let said = json!({
        "title": "Read On", "kicker": "Corner Books", "subtitle": "Bring yours", "details": ["Friday", "Second floor", "Free"],
        "action": "Come by", "figure": "50%", "brand": "Us"
    });
    let composed = |name: &str, arrangement: &str| json!({ "id": id(name), "arrangement": arrangement, "words": said });
    vec![
        ("arrange.align", json!({ "ids": [id("shape"), id("third")], "horizontal": "left", "vertical": "bottom" })),
        ("arrange.distribute", json!({ "ids": [id("shape"), id("other"), id("third")], "axis": "horizontal" })),
        ("arrange.group", json!({ "ids": [id("shape"), id("other")], "name": "New" })),
        ("arrange.ungroup", json!({ "ids": [id("group")] })),
        ("arrangement.list", json!({ "kind": "logo" })),
        ("code.add", new(json!({ "text": "https://example.com/new", "corners": corners }))),
        ("code.add", json!({ "parent": id("page"), "text": "Words", "frame": { "width": 90 }, "fillSwatch": id("blue") })),
        ("code.set", on("code", &and(&all, json!({ "text": "https://example.com/new", "corners": corners })))),
        ("code.set", on("code", &brand)),
        ("edit.delete", json!({ "ids": [id("shape")] })),
        ("edit.duplicate", json!({ "ids": [id("shape")], "parent": id("empty"), "offset": { "x": 10, "y": 10 } })),
        ("edit.duplicate", json!({ "ids": [id("lone")] })),
        ("edit.find", and(&found, json!({ "backward": true }))),
        ("edit.replace", and(&found, json!({ "replacement": "row", "all": true }))),
        ("file.import", json!({ "path": "Logo.svg", "name": "New", "pages": "1", "index": 0 })),
        ("file.import", json!({ "base64": STANDARD.encode(LOGO), "parent": id("page"), "frame": place(40), "index": 1 })),
        ("file.properties", json!({ "set": { "name": "Named" } })),
        ("font.list", json!({ "query": "inter" })),
        ("frame.add", new(layout.clone())),
        ("frame.add", json!({ "parent": id("page"), "frame": place(40), "fillSwatch": id("blue") })),
        ("frame.set", on("card", &and(&all, layout))),
        ("frame.set", on("card", &brand)),
        ("image.add", new(and(&framed, encoded("#444444")))),
        ("image.add", json!({ "parent": id("page"), "path": "Photo.png", "fillSwatch": id("blue") })),
        ("image.add", and(&kept, json!({ "parent": id("page") }))),
        ("image.set", on("photo", &and(&and(&all, framed), encoded("#444444")))),
        ("image.set", on("photo", &json!({ "path": "Photo.png", "fillSwatch": id("blue") }))),
        ("image.set", on("photo", &kept)),
        ("layer.get", json!({ "id": id("title") })),
        ("layer.move", json!({ "ids": [id("shape")], "parent": id("card"), "index": 0 })),
        ("layer.rename", json!({ "id": id("shape"), "name": "Named" })),
        ("layer.resize", json!({ "id": id("card"), "width": 200 })),
        ("layer.resize", json!({ "id": id("card"), "height": 50 })),
        ("layer.set", and(&all, json!({ "ids": [id("shape"), id("other")] }))),
        ("layer.set", and(&brand, json!({ "ids": [id("shape")] }))),
        ("layer.set", json!({ "ids": [id("copy")], "sourceScale": 0.6 })),
        ("page.adapt", json!({ "id": id("page"), "width": 500, "height": 800, "name": "New" })),
        ("page.adapt", json!({ "id": id("page"), "width": 500, "height": 800, "ids": [id("title"), id("card")] })),
        ("page.compose", and(&composed("lone", "sunrise"), json!({ "look": "night", "colors": colors, "recolor": true, "language": "en" }))),
        ("page.compose", and(&composed("empty", "logoAbove"), json!({ "mark": "leaf" }))),
        ("page.compose", and(&composed("lone", "photo"), json!({ "path": "Photo.png" }))),
        ("page.compose", and(&composed("lone", "gallery"), encoded("#444444"))),
        ("page.compose", and(&composed("lone", "gallery"), kept.clone())),
        ("page.compose", and(&composed("empty", "logoAbove"), json!({ "mark": "leaf", "width": 500, "height": 800 }))),
        ("page.insert", json!({ "width": 500, "height": 800, "name": "New", "index": 0, "fill": { "color": color } })),
        ("page.insert", json!({ "width": 500, "height": 800, "fillSwatch": id("blue") })),
        ("page.move", json!({ "id": id("empty"), "index": 0 })),
        ("page.recolor", json!({ "id": id("lone"), "look": "night" })),
        ("page.recolor", json!({ "id": id("lone"), "colors": colors, "language": "en" })),
        ("page.rename", json!({ "id": id("empty"), "name": "Named" })),
        ("page.set", json!({ "id": id("empty"), "width": 500, "height": 800, "fill": { "color": color } })),
        ("page.set", json!({ "id": id("empty"), "fillSwatch": id("blue") })),
        ("shape.add", new(outline.clone())),
        ("shape.add", json!({ "parent": id("group"), "frame": place(0), "fillSwatch": id("blue") })),
        ("shape.set", on("shape", &and(&all, outline))),
        ("shape.set", on("shape", &brand)),
        ("style.add", and(&letters, json!({ "name": "New" }))),
        ("style.add", json!({ "name": "New", "colorSwatch": id("blue") })),
        ("style.rename", json!({ "id": id("body"), "name": "Named" })),
        ("style.set", on("body", &letters)),
        ("style.set", json!({ "id": id("body"), "colorSwatch": id("blue") })),
        ("swatch.add", json!({ "name": "New", "color": color })),
        ("swatch.rename", json!({ "id": id("blue"), "name": "Named" })),
        ("swatch.set", json!({ "id": id("red"), "color": color })),
        ("text.add", new(words.clone())),
        ("text.add", json!({ "parent": id("card"), "text": "Third line", "fillSwatch": id("blue"), "colorSwatch": id("red") })),
        ("text.set", on("title", &and(&all, words))),
        ("text.set", on("title", &json!({ "fillSwatch": id("blue"), "colorSwatch": id("red") }))),
        ("text.set", on("copy", &json!({ "sourceScale": 0.6 }))),
        ("text.set", on("first", &json!({ "text": "Another line", "fit": true }))),
    ]
}

/// The members a schema lists, as paths: `ranges.start`. What a value every kit writes in one form has is
/// that type's.
fn listed(schema: &Map<String, Value>, at: &str, out: &mut BTreeSet<String>) {
    for (name, node) in schema {
        let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
        let node = node.get("oneOf").and_then(|forms| forms.get(0)).unwrap_or(node);
        let node = node.get("items").unwrap_or(node);
        if let Some(properties) = node.get("properties").and_then(Value::as_object) {
            listed(properties, &path, out);
        }
        out.insert(path);
    }
}

/// The members a call writes, as the same paths.
fn written(value: &Value, at: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(members) => {
            for (name, value) in members {
                let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
                written(value, &path, out);
                out.insert(path);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| written(item, at, out)),
        _ => {}
    }
}

/// `value` with a member no command has, once in each of its objects.
fn with_another(value: &Value) -> Vec<Value> {
    let mut all = Vec::new();
    match value {
        Value::Object(members) => {
            let mut one = members.clone();
            one.insert("nonsense".into(), json!(1));
            all.push(Value::Object(one));
            for (name, inner) in members {
                for changed in with_another(inner) {
                    let mut one = members.clone();
                    one.insert(name.clone(), changed);
                    all.push(Value::Object(one));
                }
            }
        }
        Value::Array(items) => {
            for changed in items.first().map(with_another).unwrap_or_default() {
                let mut one = items.clone();
                one[0] = changed;
                all.push(Value::Array(one));
            }
        }
        _ => {}
    }
    all
}

#[test]
fn each_member_listed_is_tried() {
    let calls = calls(&made().ids);
    let offered: BTreeSet<&str> = WRITES.into_iter().chain(READS).collect();
    // A layer of its own page has no `sourceScale`, so a set of each kind is not tried with it.
    let elsewhere = |command: &str, member: &str| member == "sourceScale" && command != "layer.set" && command != "text.set";
    for command in DesignDocument::create("Design.kdesign", 10, 10).unwrap().commands() {
        if !offered.contains(command.id.as_str()) || ["edit.undo", "edit.redo"].contains(&command.id.as_str()) {
            continue;
        }
        let (mut has, mut given) = (BTreeSet::new(), BTreeSet::new());
        listed(command.schema.as_ref().unwrap().as_object().unwrap(), "", &mut has);
        calls.iter().filter(|(id, _)| *id == command.id).for_each(|(_, params)| written(params, "", &mut given));
        let left: Vec<&String> = has.difference(&given).filter(|member| !elsewhere(&command.id, member)).collect();
        assert!(left.is_empty(), "{} lists what this test does not write: {left:?}", command.id);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_member_listed_is_taken_and_another_is_refused_by_name() {
    let folder = Folder::new();
    let Made { bytes, ids } = made();
    let mut wrong = Vec::new();
    for (command, params) in calls(&ids) {
        let path = folder.put(&bytes);
        match folder.step(&path, command, &params).await {
            Ok(ran) if ran["completed"].as_array().map(Vec::len) == Some(1) => {}
            told => wrong.push(format!("{command} {params}: {told:?}")),
        }
        let path = folder.put(&bytes);
        for other in with_another(&params) {
            match folder.step(&path, command, &other).await {
                Ok(_) => wrong.push(format!("{command} takes {other}")),
                Err(refused) if !refused.to_string().contains("nonsense") => wrong.push(format!("{command} {other}: {refused}")),
                Err(_) => {}
            }
        }
        if std::fs::read(folder.at(&path)).unwrap() != bytes {
            wrong.push(format!("{command}: something was written"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    folder.kits.shutdown().await;
}

fn pick(from: &Value, names: &[&str]) -> Map<String, Value> {
    names.iter().filter_map(|name| from.get(*name).map(|value| ((*name).to_owned(), value.clone()))).collect()
}

/// The layers of a list and all in them.
fn every(layers: &Value) -> Vec<Value> {
    let inner = |layer: &Value| layer.get("layers").map(every).unwrap_or_default();
    layers.as_array().into_iter().flatten().flat_map(|layer| [vec![layer.clone()], inner(layer)].concat()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_read_and_written_back_changes_nothing() {
    let folder = Folder::new();
    let path = folder.put(&made().bytes);
    let before = std::fs::read(folder.at(&path)).unwrap();
    let read = folder.ok("design_inspect", json!({ "path": path })).await["details"].clone();
    let set = |command: &str, params: Map<String, Value>| json!({ "command": command, "params": params });
    let mut steps = Vec::new();
    for swatch in read["swatches"].as_array().unwrap() {
        steps.push(set("swatch.set", pick(swatch, &["id", "color"])));
        steps.push(set("swatch.rename", pick(swatch, &["id", "name"])));
    }
    let letters = ["id", "fontFamily", "fontWeight", "fontSize", "color", "colorSwatch", "letterSpacing", "lineSpacing"];
    for style in read["textStyles"].as_array().unwrap() {
        steps.push(set("style.set", pick(style, &letters)));
    }
    let common = [
        "id",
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
    ];
    for page in read["pages"].as_array().unwrap() {
        steps.push(set("page.rename", pick(page, &["id", "name"])));
        steps.push(set("page.set", and(&page["size"], Value::Object(pick(page, &["id", "fill", "fillSwatch"]))).as_object().unwrap().clone()));
        for layer in every(&page["layers"]) {
            let got = folder.step(&path, "layer.get", &json!({ "id": layer["id"] })).await.unwrap();
            let got = &got["completed"][0]["result"];
            let kind = got["kind"].as_str().unwrap();
            let own: &[&str] = match kind {
                "frame" => &["corners", "clip", "layout"],
                "shape" => &["geometry", "corners"],
                "text" => &["text", "textStyle", "align", "verticalAlign", "ranges", "corners"],
                "image" => &["geometry", "corners", "crop", "focus"],
                "code" => &["text", "corners"],
                _ => &[],
            };
            let looks: &[&str] = if kind == "text" { &letters[1..] } else { &[] };
            let mut params = pick(got, &[&common[..], own, looks].concat());
            if kind == "group" {
                params.insert("ids".into(), json!([params["id"]]));
                params.remove("id");
            }
            if params.len() > 1 {
                steps.push(set(&if kind == "group" { "layer.set".to_owned() } else { format!("{kind}.set") }, params));
            }
            steps.push(set("layer.rename", pick(got, &["id", "name"])));
        }
    }
    let written: BTreeSet<&str> = steps.iter().map(|step| step["command"].as_str().unwrap()).collect();
    for command in ["frame.set", "shape.set", "text.set", "image.set", "code.set", "page.set", "style.set", "swatch.set"] {
        assert!(written.contains(command) || ["shape.set", "image.set"].contains(&command), "the read tells what {command} writes: {read}");
    }
    folder.ok("design_run", json!({ "path": path, "steps": steps })).await;
    let (was, is) = (DesignDocument::open("Was.kdesign", &before).unwrap(), folder.open(&path));
    assert_eq!(is.model().pages, was.model().pages);
    assert_eq!((is.model().swatches.clone(), is.model().text_styles.clone()), (was.model().swatches.clone(), was.model().text_styles.clone()));
    folder.kits.shutdown().await;
}

fn corpus() -> Vec<(String, Vec<u8>)> {
    let conformance = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
    let entries = std::fs::read_dir(conformance).unwrap().map(|entry| entry.unwrap().path());
    let designs: Vec<_> = entries
        .filter(|path| path.extension().is_some_and(|extension| extension == "kdesign"))
        .map(|path| (path.file_name().unwrap().to_str().unwrap().to_owned(), std::fs::read(&path).unwrap()))
        .collect();
    assert!(designs.len() >= 22, "{}", designs.len());
    designs
}

#[tokio::test(flavor = "multi_thread")]
async fn every_design_takes_runs_with_a_basis_and_is_the_same_file_without_a_change() {
    let folder = Folder::new();
    for (name, bytes) in corpus() {
        std::fs::write(folder.at(&name), &bytes).unwrap();
        folder.step(&name, "file.properties", &json!({})).await.unwrap();
        folder.step(&name, "font.list", &json!({ "query": "inter" })).await.unwrap();
        assert!(std::fs::read(folder.at(&name)).unwrap() == bytes, "{name}");
        let mut revision = folder.revision(&name).await;
        for round in 0..2 {
            let steps = json!([
                { "command": "shape.add", "params": { "parent": "page:page", "frame": { "x": 10, "y": 10, "width": 20, "height": 20 } }, "as": "new" },
                { "command": "layer.set", "params": { "ids": ["$new"], "opacity": 0.5 } }
            ]);
            let ran = folder.ok("design_run", json!({ "path": name, "basis": revision, "steps": steps })).await;
            assert_eq!(ran["completed"].as_array().map(Vec::len), Some(2), "{name}, round {round}: {ran}");
            revision = ran["revision"].clone();
        }
    }
    folder.kits.shutdown().await;
}

type Theirs = (&'static str, Value);

/// What another did to the design since it was read, that a write is about: for each call of a command in
/// [`calls`], in that order. A call with nothing makes something new out of nothing there.
fn against(ids: &BTreeMap<&'static str, Value>) -> BTreeMap<&'static str, Vec<Vec<Theirs>>> {
    let id = |name: &str| ids[name].clone();
    let gone = |name: &str| ("edit.delete", json!({ "ids": [ids[name].clone()] }));
    let paint = |name: &str| ("layer.set", json!({ "ids": [ids[name].clone()], "fill": { "color": { "rgb": "#123456" } } }));
    let clear = |name: &str| ("layer.set", json!({ "ids": [ids[name].clone()], "opacity": 0.3 }));
    let placed = |name: &str| ("layer.set", json!({ "ids": [ids[name].clone()], "frame": { "x": 7, "y": 7 } }));
    let recolored = |name: &str| ("swatch.set", json!({ "id": ids[name].clone(), "color": { "rgb": "#123456" } }));
    BTreeMap::from([
        ("arrange.align", vec![vec![placed("shape"), gone("third")]]),
        ("arrange.distribute", vec![vec![placed("other"), gone("third")]]),
        ("arrange.group", vec![vec![placed("shape"), gone("other")]]),
        ("arrange.ungroup", vec![vec![clear("group"), clear("inner")]]),
        ("code.add", vec![vec![], vec![gone("blue")]]),
        ("code.set", vec![vec![clear("code")], vec![gone("blue"), paint("code")]]),
        ("edit.delete", vec![vec![clear("shape")]]),
        ("edit.duplicate", vec![vec![clear("shape"), gone("empty")], vec![clear("source")]]),
        ("edit.replace", vec![vec![("text.set", json!({ "id": id("first"), "text": "Another line" }))]]),
        ("file.import", vec![vec![], vec![gone("page")]]),
        ("file.properties", vec![vec![("file.properties", json!({ "set": { "name": "Theirs" } }))]]),
        ("frame.add", vec![vec![], vec![gone("blue")]]),
        ("frame.set", vec![vec![clear("card")], vec![gone("blue"), paint("card")]]),
        ("image.add", vec![vec![], vec![gone("blue")], vec![]]),
        ("image.set", vec![vec![clear("photo"), gone("photo")], vec![gone("blue"), paint("photo")], vec![gone("photo")]]),
        ("layer.move", vec![vec![gone("card"), placed("shape")]]),
        ("layer.rename", vec![vec![("layer.rename", json!({ "id": id("shape"), "name": "Theirs" }))]]),
        (
            "layer.resize",
            vec![
                vec![("text.set", json!({ "id": id("first"), "fontSize": 50 }))],
                vec![("frame.set", json!({ "id": id("card"), "layout": { "direction": "vertical", "gap": 90 } }))],
            ],
        ),
        ("layer.set", vec![vec![clear("shape"), gone("other")], vec![paint("shape"), gone("blue")], vec![clear("source"), gone("copy")]]),
        (
            "page.adapt",
            vec![vec![placed("shape"), clear("first"), ("page.set", json!({ "id": id("page"), "width": 900, "height": 900 }))], vec![clear("first")]],
        ),
        (
            "page.compose",
            vec![
                vec![clear("source"), clear("copy"), placed("copy"), ("page.set", json!({ "id": id("small"), "width": 350, "height": 250 }))],
                vec![("page.set", json!({ "id": id("empty"), "width": 900, "height": 900 }))],
                vec![gone("source")],
                vec![placed("source")],
                vec![gone("copy"), ("text.add", json!({ "parent": id("small"), "text": "Theirs" }))],
                vec![("page.set", json!({ "id": id("empty"), "width": 900, "height": 900 }))],
            ],
        ),
        ("page.insert", vec![vec![], vec![gone("blue")]]),
        ("page.move", vec![vec![gone("empty")]]),
        ("page.rename", vec![vec![("page.rename", json!({ "id": id("empty"), "name": "Theirs" }))]]),
        ("page.recolor", vec![vec![gone("source")], vec![clear("source")]]),
        (
            "page.set",
            vec![
                vec![("page.set", json!({ "id": id("empty"), "width": 900, "height": 900 }))],
                vec![("page.set", json!({ "id": id("empty"), "fill": { "color": { "rgb": "#123456" } } })), gone("blue")],
            ],
        ),
        ("shape.add", vec![vec![], vec![gone("group"), gone("blue")]]),
        ("shape.set", vec![vec![clear("shape")], vec![paint("shape"), gone("blue")]]),
        ("style.add", vec![vec![], vec![gone("blue")]]),
        ("style.rename", vec![vec![("style.rename", json!({ "id": id("body"), "name": "Theirs" }))]]),
        ("style.set", vec![vec![("style.set", json!({ "id": id("body"), "fontSize": 90 }))], vec![gone("blue")]]),
        ("swatch.add", vec![vec![]]),
        ("swatch.rename", vec![vec![("swatch.rename", json!({ "id": id("blue"), "name": "Theirs" }))]]),
        ("swatch.set", vec![vec![recolored("red")]]),
        ("text.add", vec![vec![gone("body")], vec![gone("card"), gone("blue")]]),
        (
            "text.set",
            vec![
                vec![("text.set", json!({ "id": id("title"), "text": "Theirs" })), gone("body")],
                vec![paint("title"), gone("blue")],
                vec![("text.set", json!({ "id": id("source"), "text": "Theirs" })), gone("copy")],
                vec![("layer.set", json!({ "ids": [id("card")], "frame": { "width": 500 } }))],
            ],
        ),
    ])
}

/// Another writes to the file as it lies in the folder.
fn meanwhile(folder: &Folder, path: &str, (command, params): &(&str, Value)) {
    let mut doc = folder.open(path);
    doc.execute(command, params.clone()).unwrap_or_else(|error| panic!("{command} {params}: {error}"));
    std::fs::write(folder.at(path), doc.save(None).unwrap()).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_with_a_basis_gives_way_to_what_another_changed() {
    let folder = Folder::new();
    let Made { bytes, ids } = made();
    let against = against(&ids);
    let covered: BTreeSet<&str> = against.keys().copied().chain(["edit.undo", "edit.redo"]).collect();
    assert_eq!(covered, WRITES.into());
    for (command, theirs) in &against {
        assert_eq!(calls(&ids).iter().filter(|(called, _)| called == command).count(), theirs.len(), "{command}: each of its calls has its own");
    }
    let mut wrong = Vec::new();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (command, params) in calls(&ids).into_iter().filter(|(command, _)| !READS.contains(command)) {
        let form = seen.entry(command).or_default();
        *form += 1;
        let run = |path: &str, basis: &Value| json!({ "path": path, "basis": basis, "steps": [{ "command": command, "params": params }] });
        for theirs in against.get(command).and_then(|forms| forms.get(*form - 1)).into_iter().flatten() {
            let path = folder.put(&bytes);
            let basis = folder.revision(&path).await;
            meanwhile(&folder, &path, theirs);
            let held = std::fs::read(folder.at(&path)).unwrap();
            match folder.call("design_run", run(&path, &basis)).await {
                Ok(ran) => wrong.push(format!("{command} {params} runs over {theirs:?}: {ran}")),
                Err(refused) if !refused.to_string().contains("conflict") => wrong.push(format!("{command} {params} against {theirs:?}: {refused}")),
                Err(_) if std::fs::read(folder.at(&path)).unwrap() != held => wrong.push(format!("{command} {params}: the file changed")),
                Err(_) => {}
            }
        }
        // Something else: a layer the call does not name.
        let path = folder.put(&bytes);
        let basis = folder.revision(&path).await;
        meanwhile(&folder, &path, &("layer.rename", json!({ "id": ids["again"], "name": "Theirs" })));
        match folder.call("design_run", run(&path, &basis)).await {
            Ok(_) if folder.open(&path).model().every_layer().iter().any(|(_, layer)| layer.name == "Theirs") => {}
            Ok(ran) => wrong.push(format!("{command} {params} takes their change back: {ran}")),
            Err(refused) => wrong.push(format!("{command} {params} beside their change: {refused}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    folder.kits.shutdown().await;
}

/// A page that has none of the brand colors takes others by itself: it rests on its own layers and styles, not on those
/// colors, which other pages have.
#[tokio::test(flavor = "multi_thread")]
async fn a_recolor_gives_way_to_a_color_of_the_page_itself() {
    let folder = Folder::new();
    let mut doc = DesignDocument::create("Design.kdesign", 1080, 1440).unwrap();
    let mut id = |command: &str, params: Value| {
        doc.execute(command, params.clone()).unwrap_or_else(|error| panic!("{command} {params}: {error}"))["id"].clone()
    };
    let words = json!({ "title": "Autumn market", "subtitle": "Down by the river" });
    let first = id("page.compose", json!({ "id": "page:page", "arrangement": "bands", "look": "harvest", "words": words }));
    let second = id("page.insert", json!({ "width": 600, "height": 600 }));
    let frame = json!({ "x": 40, "y": 300, "width": 90, "height": 90 });
    let shape = id("shape.add", json!({ "parent": second, "frame": frame, "fill": { "color": { "rgb": "#22AA44" } } }));
    let style = id("style.add", json!({ "name": "Heading", "fontFamily": "Inter", "fontSize": 60 }));
    id("text.add", json!({ "parent": second, "text": "By hand", "textStyle": style }));
    let bytes = doc.save(None).unwrap();
    let main = doc.inspect().unwrap()["swatches"][2]["id"].clone();
    let blue = json!({ "color": { "rgb": "#123456" } });
    let brand = ("swatch.set", json!({ "id": main, "color": blue["color"] }));
    for (page, theirs, gives_way) in [
        (&second, ("layer.set", json!({ "ids": [shape], "fill": blue })), true),
        (&second, ("page.set", json!({ "id": second, "fill": blue })), true),
        (&second, ("style.set", json!({ "id": style, "fontSize": 20 })), true),
        (&second, ("shape.add", json!({ "parent": second, "frame": frame })), true),
        (&second, brand.clone(), false),
        (&first, brand, true),
    ] {
        let path = folder.put(&bytes);
        let basis = folder.revision(&path).await;
        meanwhile(&folder, &path, &theirs);
        let recolor = json!({ "command": "page.recolor", "params": { "id": page, "look": "night" } });
        let ran = folder.call("design_run", json!({ "path": path, "basis": basis, "steps": [recolor] })).await;
        assert_eq!(ran.is_err(), gives_way, "{theirs:?}: {ran:?}");
        if let Err(refused) = ran {
            assert!(refused.to_string().contains("conflict"), "{theirs:?}: {refused}");
        }
    }
    folder.kits.shutdown().await;
}

/// The agent's own last step, with a basis: taken back unless another wrote over it.
#[tokio::test(flavor = "multi_thread")]
async fn an_undo_with_a_basis_gives_way_too() {
    let folder = Folder::new();
    let Made { bytes, ids } = made();
    for (name, taken) in [("other", true), ("shape", false)] {
        let path = folder.put(&bytes);
        folder.step(&path, "layer.set", &json!({ "ids": [ids["shape"]], "opacity": 0.5 })).await.unwrap();
        let basis = folder.revision(&path).await;
        meanwhile(&folder, &path, &("layer.set", json!({ "ids": [ids[name]], "opacity": 0.2 })));
        let undone = folder.call("design_run", json!({ "path": path, "basis": basis, "steps": [{ "command": "edit.undo" }] })).await;
        assert_eq!(undone.is_ok(), taken, "{name}: {undone:?}");
        let doc = folder.open(&path);
        let shape = ids["shape"].as_str().unwrap().trim_start_matches("layer:").to_owned();
        let opacity = doc.model().every_layer().into_iter().find(|(_, layer)| layer.id.as_str() == shape).unwrap().1.opacity;
        assert_eq!(opacity, if taken { 1.0 } else { 0.2 }, "{name}");
        if let Err(refused) = undone {
            assert!(refused.to_string().contains("conflict"), "{refused}");
        }
    }
    folder.kits.shutdown().await;
}

#[test]
fn each_command_is_offered_or_one_that_is_not() {
    let doc = DesignDocument::create("Design.kdesign", 10, 10).unwrap();
    let has: BTreeSet<String> = doc.commands().into_iter().map(|command| command.id).collect();
    let editor = EDITOR.map(|(command, _)| command);
    let all = WRITES.into_iter().chain(READS).chain(SHARED).chain(editor).map(str::to_owned).collect();
    assert_eq!(has, all, "a new command is put in one of the lists above");
    let manifest: Value = serde_json::from_str(kition_design::MANIFEST).unwrap();
    let kept: BTreeSet<&str> = manifest["agent"]["editorOnly"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(kept, editor.into(), "what is kept for the editor is tested here (T4)");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_that_is_not_offered_names_what_an_agent_uses() {
    let folder = Folder::new();
    let Made { bytes, ids } = made();
    let path = folder.put(&bytes);
    let params = |command: &str| match command {
        "edit.steps" => json!({ "steps": [{ "command": "page.rename", "params": { "id": "page:page", "name": "Other" } }] }),
        command if command.starts_with("arrange.") => json!({ "ids": [ids["shape"]] }),
        _ => json!({}),
    };
    let shared = [("file.inspect", "design_inspect"), ("file.render", "design_inspect"), ("file.export", "design_export")];
    for (command, instead) in EDITOR.into_iter().chain(shared) {
        let refused = folder.step(&path, command, &params(command)).await.unwrap_err();
        assert!(refused.to_string().contains(instead), "{command}: {refused}");
        assert!(std::fs::read(folder.at(&path)).unwrap() == bytes, "{command}: the file changed");
    }
    folder.kits.shutdown().await;
}
