//! One way per thing (agent-interface standard section 4): what an agent is offered is exactly what
//! the kit takes, through the kits' MCP server's tools on the `kition-design` executable, as an
//! agent calls them.
//!
//! - Written forms: each command offered lists the members it takes, and a member it does not list
//!   is refused naming it; every member `node.set` lists is taken, each paint kind is taken, and a
//!   second name is refused naming the one way.
//! - Read and write use one name: each layer's values as `design_query` reads them (its paints and
//!   effects as their `paint` and `effect`) and its `frame` as `design_inspect` lists it, written
//!   back with `node.set`, read the same; a pattern names its layer and a style is named by the
//!   ids the answers give (`shape:…`, a style's key `S:…`).
//! - On the kit's own designs (`conformance/`, `examples/`): two runs of two steps with `basis` are
//!   not refused, and a design opened and saved, or written with a value as it was read, keeps its
//!   entries, its objects and their ids.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::io::Read;
use std::path::PathBuf;

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kits::tools::{self, CallOptions, KitToolError, KitToolOutput};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Map, Value, json};

const AGENT: &str = "agent-one-way";

/// The kit's own designs: the conformance fixture and the example designs.
const CORPUS: &[(&str, &[u8])] = &[
    ("basic.kdesign", include_bytes!("../../../conformance/basic.kdesign")),
    ("design-system.kdesign", include_bytes!("../../../examples/design-system.kdesign")),
    ("landing-page.kdesign", include_bytes!("../../../examples/landing-page.kdesign")),
    ("mobile-app.kdesign", include_bytes!("../../../examples/mobile-app.kdesign")),
];

/// The members `node.set`'s `props` takes, as the guide lists them.
const NODE_SET: &[&str] = &[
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

fn kit() -> &'static KitDefinition {
    KitDefinition::from_manifest_text(include_str!("../../../kit.json")).unwrap()
}

struct Workspace {
    kits: KitManager,
    dir: tempfile::TempDir,
}

impl Workspace {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let kits = KitManager::new(Some(dir.path().to_path_buf()), vec![(kit(), Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
        Self { kits, dir }
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.dir.path().join(name), bytes).unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.dir.path().join(name)).unwrap()
    }

    async fn call(&self, tool: &str, input: &Value) -> Result<KitToolOutput, KitToolError> {
        tools::call_as(&self.kits, tool, input, CallOptions::default(), AGENT).await.unwrap_or_else(|| panic!("{tool} is no tool"))
    }

    async fn ok(&self, tool: &str, input: Value) -> Value {
        self.call(tool, &input).await.map(|output| output.output).unwrap_or_else(|error| panic!("{tool} {input}: {}", error.structured()))
    }

    async fn refused(&self, tool: &str, input: Value) -> String {
        match self.call(tool, &input).await {
            Ok(output) => panic!("{tool} {input} ran: {}", output.output),
            Err(error) => format!("{} {}", error.message, error.structured()),
        }
    }

    /// One `design_run` of one step: the step's answer.
    async fn step(&self, path: &str, command: &str, params: Value) -> Value {
        let ran = self.ok("design_run", json!({ "path": path, "steps": [{ "command": command, "params": params }] })).await;
        ran["completed"][0]["result"].clone()
    }

    async fn step_refused(&self, path: &str, command: &str, params: Value) -> String {
        self.refused("design_run", json!({ "path": path, "steps": [{ "command": command, "params": params }] })).await
    }

    /// The first page's id.
    async fn page(&self, path: &str) -> String {
        let read = self.ok("design_inspect", json!({ "path": path })).await;
        read["details"]["pages"][0]["id"].as_str().unwrap_or_else(|| panic!("a page: {read}")).to_owned()
    }

    /// The layers of `page` as design_inspect lists them, depth first.
    async fn layers(&self, path: &str, page: &str) -> Vec<Value> {
        fn walk(layer: &Value, out: &mut Vec<Value>) {
            out.push(layer.clone());
            for child in layer["children"].as_array().into_iter().flatten() {
                walk(child, out);
            }
        }
        let read = self.ok("design_inspect", json!({ "path": path, "target": { "id": page } })).await;
        let mut out = Vec::new();
        for layer in read["part"]["layers"].as_array().unwrap_or_else(|| panic!("layers: {read}")) {
            walk(layer, &mut out);
        }
        out
    }

    /// A layer's fields as design_query reads them, its paints and effects as their values.
    async fn query(&self, path: &str, id: &str) -> Map<String, Value> {
        let read = self.ok("design_query", json!({ "path": path, "objects": [id] })).await;
        let mut fields = read["objects"][0]["fields"].as_object().unwrap_or_else(|| panic!("{id}: {read}")).clone();
        for (list, value) in [("fills", "paint"), ("strokes", "paint"), ("effects", "effect")] {
            let items = if fields[list].as_array().is_some_and(|items| !items.is_empty()) {
                let read = self.ok("design_query", json!({ "path": path, "objects": [id], "follow": list })).await;
                read["objects"].as_array().unwrap().iter().map(|item| item["fields"][value].clone()).collect()
            } else {
                Vec::new()
            };
            fields.insert(list.to_owned(), Value::Array(items));
        }
        fields
    }

    async fn listed(&self, path: &str, command: &str) -> Option<Value> {
        let answer = self.ok("design_commands", json!({ "path": path, "query": command })).await;
        answer["commands"].as_array().unwrap().iter().find(|listed| listed["id"] == command).map(|listed| listed["params"].clone())
    }

    async fn close(self) {
        self.kits.shutdown().await;
    }
}

fn members(schema: &Value) -> BTreeSet<String> {
    schema["properties"].as_object().map(|properties| properties.keys().cloned().collect()).unwrap_or_default()
}

fn red() -> Value {
    json!({ "rgb": "#FF0000" })
}

// Written forms.

#[tokio::test(flavor = "multi_thread")]
async fn each_command_offered_lists_what_it_takes_and_refuses_what_it_does_not() {
    let ws = Workspace::new();
    ws.ok("design_create", json!({ "path": "Plan.kdesign" })).await;
    let doc = DesignDocument::create("Plan.kdesign", 400, 300).unwrap();
    let offered: Vec<String> = doc.agent_commands().into_iter().map(|c| c.id).filter(|id| DesignDocument::offered_to_agents(id)).collect();
    assert!(offered.len() >= 40, "{offered:?}");
    let before = ws.read("Plan.kdesign");
    for id in &offered {
        // The tools' own reads, offered through design_inspect and design_export.
        if matches!(id.as_str(), "file.inspect" | "file.render" | "file.export") {
            continue;
        }
        let listed = ws.listed("Plan.kdesign", id).await.unwrap_or_else(|| panic!("{id} is listed"));
        for (member, node) in listed["properties"].as_object().into_iter().flatten() {
            let text = node.to_string();
            assert!(!text.contains("read by the command beside"), "{id}.{member} is listed only because the command reads it: {node}");
            if node.get("x-khp-types").is_some() {
                assert!(!text.contains("\"integer\""), "{id}.{member}: an id is a string, never a number: {node}");
            }
        }
        if members(&listed).is_empty() || matches!(id.as_str(), "edit.undo" | "edit.redo") {
            continue;
        }
        let refused = ws.step_refused("Plan.kdesign", id, json!({ "zzz": 1 })).await;
        assert!(refused.contains("zzz"), "{id}: an unlisted member is refused by name: {refused}");
    }
    assert_eq!(ws.read("Plan.kdesign"), before, "a refused step never saves");

    // `node.set` lists the members the guide names, and takes each of them.
    let listed = ws.listed("Plan.kdesign", "node.set").await.unwrap();
    let props: BTreeSet<String> = members(&listed["properties"]["props"]);
    assert_eq!(props, NODE_SET.iter().map(|m| (*m).to_owned()).collect::<BTreeSet<_>>(), "{listed}");
    let page = ws.page("Plan.kdesign").await;
    let made = ws
        .ok(
            "design_run",
            json!({ "path": "Plan.kdesign", "steps": [
                { "command": "node.add", "as": "box", "params": { "kind": "frame", "parent": page, "frame": { "x": 0, "y": 0, "width": 300, "height": 200 } } },
                { "command": "node.add", "as": "item", "params": { "kind": "rectangle", "parent": "$box", "frame": { "x": 10, "y": 10, "width": 40, "height": 40 } } },
                { "command": "node.add", "as": "poly", "params": { "kind": "polygon", "parent": page, "frame": { "x": 400, "y": 0, "width": 40, "height": 40 } } },
                { "command": "node.add", "as": "words", "params": { "kind": "text", "parent": page, "frame": { "x": 400, "y": 100 }, "props": { "text": "Hi" } } },
                { "command": "node.add", "as": "path", "params": { "kind": "vector", "parent": page, "frame": { "x": 500, "y": 0, "width": 20, "height": 20 } } },
            ] }),
        )
        .await;
    let id = |n: usize| made["completed"][n]["result"]["id"].as_str().unwrap().to_owned();
    let (frame, item, polygon, text, vector) = (id(0), id(1), id(2), id(3), id(4));
    let mut written = BTreeSet::new();
    let gradient = json!({ "kind": "gradient", "shape": "linear", "stops": [{ "position": 0, "color": red() }, { "position": 1, "color": { "rgb": "#0000FF" } }] });
    let pattern =
        json!({ "kind": "pattern", "source": polygon, "tile": "horizontalHex", "scale": 0.5, "spacing": {"x": 2, "y": 4}, "align": "center" });
    for (target, props) in [
        (
            &frame,
            json!({ "name": "Box", "hidden": false, "locked": false, "opacity": 0.8, "fills": [{ "kind": "solid", "color": red() }, gradient], "strokes": [pattern], "stroke": { "weight": 2, "align": "inside", "dashes": [4, 2] }, "effects": [{ "kind": "dropShadow", "color": { "rgb": "#000000", "alpha": 0.25 }, "offset": {"x": 0, "y": 2}, "radius": 4, "spread": 0 }], "corners": { "radii": {"topLeft": 8, "topRight": 8, "bottomRight": 0, "bottomLeft": 0}, "smoothing": 0.6 }, "layout": { "mode": "horizontal", "gap": 8, "padding": {"top": 4, "right": 4, "bottom": 4, "left": 4} }, "props": { "blend": "multiply" } }),
        ),
        (&item, json!({ "childLayout": { "sizingH": "fill" }, "constraints": { "horizontal": "center", "vertical": "top" } })),
        (&polygon, json!({ "kind": { "count": 6 }, "frame": { "x": 400, "y": 0, "width": 60, "height": 60 } })),
        (&text, json!({ "text": "Hello" })),
        (&vector, json!({ "d": "M0 0 L20 0 L20 20 Z" })),
    ] {
        written.extend(props.as_object().unwrap().keys().cloned());
        ws.step("Plan.kdesign", "node.set", json!({ "ids": [target], "props": props })).await;
    }
    assert_eq!(written, props, "every listed member is written");
    let read = ws.query("Plan.kdesign", &frame).await;
    assert_eq!(read["strokes"][0]["source"], json!(polygon), "a pattern names its layer by the id it was given: {read:?}");
    // A member it does not list, a second name, a number for an id, and an unlisted paint member.
    for (props, says) in [
        (json!({ "zzz": 1 }), "zzz"),
        (json!({ "x": 1 }), "`props.x`"),
        (json!({ "fills": [{ "kind": "pattern", "source": polygon.trim_start_matches("shape:").parse::<u64>().unwrap() }] }), "source"),
        (json!({ "fills": [{ "kind": "solid", "color": red(), "width": 2 }] }), "width"),
    ] {
        let refused = ws.step_refused("Plan.kdesign", "node.set", json!({ "ids": [frame], "props": props })).await;
        assert!(refused.contains(says), "{props}: the refusal names `{says}`: {refused}");
    }
    ws.close().await;
}

// Read and write.

/// The members of a layer's read that `node.set` takes back, as read (`frame` from design_inspect).
const WRITTEN_BACK: &[&str] = &[
    "name",
    "hidden",
    "locked",
    "opacity",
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
];

#[tokio::test(flavor = "multi_thread")]
async fn each_layer_read_and_written_back_reads_the_same() {
    let ws = Workspace::new();
    ws.ok("design_create", json!({ "path": "Plan.kdesign" })).await;
    let page = ws.page("Plan.kdesign").await;
    let gradient = json!({ "kind": "gradient", "shape": "radial", "stops": [{ "position": 0, "color": red() }, { "position": 1, "color": { "rgb": "#00FF00", "alpha": 0.5 } }] });
    let made = ws
        .ok(
            "design_run",
            json!({ "path": "Plan.kdesign", "steps": [
                { "command": "node.add", "as": "card", "params": { "kind": "frame", "parent": page, "frame": { "x": 20, "y": 20, "width": 320, "height": 200 },
                  "props": { "name": "Card", "fills": [{ "kind": "solid", "color": { "rgb": "#FFFFFF" } }, gradient], "corners": 12, "opacity": 0.9,
                    "stroke": { "weight": 2, "align": "outside" }, "strokes": [{ "kind": "solid", "color": red() }],
                    "effects": [{ "kind": "dropShadow", "color": { "rgb": "#000000", "alpha": 0.2 }, "offset": {"x": 0, "y": 4}, "radius": 8, "spread": 0 }, { "kind": "layerBlur", "radius": 2 }],
                    "layout": { "mode": "vertical", "gap": 12, "padding": {"top": 16, "right": 12, "bottom": 16, "left": 12} } } } },
                { "command": "node.add", "as": "title", "params": { "kind": "text", "parent": "$card", "frame": { "x": 0, "y": 0 }, "props": { "text": "Weekly report" } } },
                { "command": "text.style", "params": { "id": "$title", "fontSize": 24, "fontStyle": "Bold" } },
                { "command": "node.add", "as": "bar", "params": { "kind": "rectangle", "parent": "$card", "frame": { "x": 0, "y": 0, "width": 200, "height": 8 },
                  "props": { "childLayout": { "sizingH": "fill" }, "constraints": { "horizontal": "leftRight", "vertical": "top" } } } },
                { "command": "node.add", "as": "star", "params": { "kind": "star", "parent": page, "frame": { "x": 400, "y": 20, "width": 60, "height": 60, "rotation": 30 }, "props": { "kind": { "count": 7, "innerRatio": 0.4 }, "hidden": true } } },
                { "command": "node.add", "as": "tile", "params": { "kind": "rectangle", "parent": page, "frame": { "x": 500, "y": 20, "width": 100, "height": 100 } } },
                { "command": "style.add", "as": "red", "params": { "kind": "paint", "name": "Red", "from": "$card" } },
                { "command": "style.apply", "params": { "ids": ["$bar"], "style": "$red" } },
            ] }),
        )
        .await;
    let star = made["completed"][4]["result"]["id"].as_str().unwrap().to_owned();
    let tile = made["completed"][5]["result"]["id"].as_str().unwrap().to_owned();
    let style = made["completed"][6]["result"]["id"].as_str().unwrap().to_owned();
    assert!(style.starts_with("S:"), "a style's id is its key, as the object model names it: {made}");
    ws.step("Plan.kdesign", "node.set", json!({ "ids": [tile], "props": { "fills": [{ "kind": "pattern", "source": star, "tile": "grid", "scale": 0.5, "spacing": {"x": 4, "y": 4}, "align": "start" }] } })).await;
    // The style an answer named is the style design_query lists.
    let root = ws.ok("design_query", json!({ "path": "Plan.kdesign", "objects": ["root"], "fields": ["styles"] })).await;
    assert_eq!(root["objects"][0]["fields"]["styles"], json!([style]), "{root}");

    let layers = ws.layers("Plan.kdesign", &page).await;
    let mut before = Vec::new();
    for layer in &layers {
        let id = layer["id"].as_str().unwrap();
        before.push((layer.clone(), ws.query("Plan.kdesign", id).await));
    }
    for (layer, read) in &before {
        let id = layer["id"].as_str().unwrap();
        let mut props = Map::new();
        for member in WRITTEN_BACK {
            if let Some(value) = read.get(*member).filter(|v| !v.is_null()) {
                props.insert((*member).to_owned(), value.clone());
            }
        }
        props.insert("frame".into(), layer["frame"].clone());
        ws.step("Plan.kdesign", "node.set", json!({ "ids": [id], "props": props })).await;
    }
    let mut again = Vec::new();
    for layer in &ws.layers("Plan.kdesign", &page).await {
        let id = layer["id"].as_str().unwrap();
        again.push((layer.clone(), ws.query("Plan.kdesign", id).await));
    }
    assert_eq!(again.len(), before.len());
    for ((layer, read), (layer_again, read_again)) in before.iter().zip(&again) {
        assert_eq!(layer_again, layer, "the layer lists the same");
        assert_eq!(read_again, read, "{}: every value reads the same", layer["id"]);
    }
    ws.close().await;
}

// The corpus.

#[tokio::test(flavor = "multi_thread")]
async fn two_runs_of_two_steps_with_basis_are_not_refused_on_the_kits_designs() {
    let ws = Workspace::new();
    for (name, bytes) in CORPUS {
        ws.write(name, bytes);
        let read = ws.ok("design_inspect", json!({ "path": name })).await;
        let page = read["details"]["pages"][0]["id"].as_str().unwrap().to_owned();
        let layers = ws.layers(name, &page).await;
        assert!(layers.len() >= 2, "{name}: {layers:?}");
        let (a, b) = (layers[0]["id"].as_str().unwrap().to_owned(), layers[layers.len() - 1]["id"].as_str().unwrap().to_owned());
        let revision = ws.ok("design_inspect", json!({ "path": name })).await["revision"].as_str().unwrap().to_owned();
        let ran = ws
            .ok(
                "design_run",
                json!({ "path": name, "basis": revision, "steps": [
                    { "command": "node.transform", "params": { "ids": [a], "dx": 5, "dy": 5 } },
                    { "command": "node.add", "as": "mark", "params": { "kind": "rectangle", "parent": page, "frame": { "x": 10, "y": 10, "width": 20, "height": 20 }, "props": { "fills": [{ "kind": "solid", "color": red() }] } } },
                ] }),
            )
            .await;
        assert!(ran.get("error").is_none(), "{name}: {ran}");
        let revision = ran["revision"].as_str().unwrap_or_else(|| panic!("{name}: a revision: {ran}")).to_owned();
        let ran = ws
            .ok(
                "design_run",
                json!({ "path": name, "basis": revision, "steps": [
                    { "command": "node.set", "params": { "ids": [b], "props": { "name": "Checked" } } },
                    { "command": "arrange.bringToFront", "params": { "ids": [b] } },
                ] }),
            )
            .await;
        assert!(ran.get("error").is_none(), "{name}: {ran}");
    }
    ws.close().await;
}

/// A `.kdesign`'s entries, by name.
fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut entry = zip.by_index(i).unwrap();
            let mut content = Vec::new();
            entry.read_to_end(&mut content).unwrap();
            (entry.name().to_owned(), content)
        })
        .collect()
}

/// Every object's id in a `.kdesign`'s content.
fn object_ids(bytes: &[u8]) -> BTreeSet<String> {
    let content = entries(bytes).into_iter().find(|(name, _)| name == "content.json").unwrap().1;
    let content: Value = serde_json::from_slice(&content).unwrap();
    content["objects"].as_object().unwrap().keys().cloned().collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_design_saves_unchanged_and_keeps_its_ids() {
    for (name, bytes) in CORPUS {
        let doc = DesignDocument::open(name, bytes).unwrap();
        assert_eq!(doc.save(Some(name)).unwrap(), *bytes, "{name}: opened and saved, the same bytes");
    }
    let ws = Workspace::new();
    for (name, bytes) in CORPUS {
        ws.write(name, bytes);
        let page = ws.page(name).await;
        let layers = ws.layers(name, &page).await;
        let first = layers[0]["id"].as_str().unwrap().to_owned();
        let read = ws.query(name, &first).await;
        // A name written as it was read: nothing changes.
        ws.step(name, "node.set", json!({ "ids": [first], "props": { "name": read["name"] } })).await;
        let saved = ws.read(name);
        let names = |bytes: &[u8]| entries(bytes).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names(&saved), names(bytes), "{name}: no entry added or lost");
        assert_eq!(object_ids(&saved), object_ids(bytes), "{name}: every object keeps its id");
        assert_eq!(ws.layers(name, &page).await, layers, "{name}: the layers list the same");
        let reopened = DesignDocument::open(name, &saved).unwrap();
        assert_eq!(reopened.save(Some(name)).unwrap(), saved, "{name}: what was saved saves unchanged");
    }
    ws.close().await;
}

/// Every fix `design_check` gives is a step `design_run` takes as it is, and it repairs what it was
/// given for (KHP A21); what only the person's editor changes has no fix.
#[tokio::test(flavor = "multi_thread")]
async fn a_checks_fix_runs_as_it_is_and_repairs_the_design() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
    let codes: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(folder.join("../agent/checks.json")).unwrap()).unwrap();
    let ws = Workspace::new();
    let mut without = Vec::new();
    for entry in &codes {
        let (code, name) = (entry["code"].as_str().unwrap(), entry["fixture"].as_str().unwrap());
        ws.write(name, &std::fs::read(folder.join(name)).unwrap());
        let of = |found: &Value| -> Vec<Value> {
            found["diagnostics"].as_array().unwrap().iter().filter(|found| found["code"] == code).cloned().collect()
        };
        let before = of(&ws.ok("design_check", json!({ "path": name })).await);
        let first = before.first().unwrap_or_else(|| panic!("{name} does not report {code}"));
        let Some(fix) = first.get("fix") else {
            without.push(code);
            continue;
        };
        ws.step(name, fix["command"].as_str().unwrap(), fix["params"].clone()).await;
        let after = of(&ws.ok("design_check", json!({ "path": name })).await);
        assert!(after.iter().all(|left| left["target"] != first["target"]), "{code}: {fix} left {after:?}");
        assert!(after.len() < before.len(), "{code}: {fix} left {after:?}");
    }
    assert_eq!(
        without,
        [
            // The picture may be in the person's editor: only its paint names it.
            "design.missing-image",
            "design.broken-interaction",
            "design.broken-flow",
            "design.missing-variable",
            "design.missing-style",
            "design.font-substituted",
            "design.unbound-color",
            "design.unused-style",
            "design.truncated",
        ]
    );

    // On whole pixels, a text that sizes itself still does.
    let page = ws.page("check-off-pixel.kdesign").await;
    let text = json!({ "kind": "text", "parent": page, "frame": { "x": 10.5, "y": 200 }, "props": { "text": "Fits itself" } });
    let id = ws.step("check-off-pixel.kdesign", "node.add", text).await["id"].as_str().unwrap().to_owned();
    let kind = ws.query("check-off-pixel.kdesign", &id).await["kind"].clone();
    let found = ws.ok("design_check", json!({ "path": "check-off-pixel.kdesign" })).await;
    let fix = found["diagnostics"].as_array().unwrap().iter().find(|found| found["target"]["objectId"] == id.as_str()).unwrap()["fix"].clone();
    ws.step("check-off-pixel.kdesign", fix["command"].as_str().unwrap(), fix["params"].clone()).await;
    assert_eq!(ws.query("check-off-pixel.kdesign", &id).await["kind"], kind, "{fix}");
    ws.close().await;
}

/// `edit.replace` changes the words in the layers `ids` names and in no other, and answers how many
/// it replaced.
#[tokio::test(flavor = "multi_thread")]
async fn replace_changes_the_layers_named_and_counts_what_it_replaced() {
    let ws = Workspace::new();
    let path = "Words.kdesign";
    ws.ok("design_create", json!({ "path": path })).await;
    let page = ws.page(path).await;
    let mut ids = Vec::new();
    for (y, words) in [(0, "Hello world, hello again"), (100, "Hello there")] {
        let text = json!({ "kind": "text", "parent": page, "frame": { "x": 0, "y": y }, "props": { "text": words } });
        ids.push(ws.step(path, "node.add", text).await["id"].as_str().unwrap().to_owned());
    }
    let replace = |ids: Value, text: &str, more: Value| {
        let mut params = json!({ "ids": ids, "text": text, "replacement": "Bye" });
        params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        params
    };
    let words = async |id: &str| -> String {
        let text = ws.query(path, id).await["text"].clone();
        let inserts: String = text.as_array().unwrap_or_else(|| panic!("{text}")).iter().filter_map(|run| run["insert"].as_str()).collect();
        // The delta ends with its last line's newline.
        inserts.trim_end_matches('\n').to_owned()
    };
    assert_eq!(ws.step(path, "edit.replace", replace(json!([ids[0]]), "Hello", json!({}))).await, json!({ "count": 2 }));
    assert_eq!(words(&ids[0]).await, "Bye world, Bye again");
    assert_eq!(words(&ids[1]).await, "Hello there", "a layer not named stays");
    // A word in another case, then one both layers were searched for.
    assert_eq!(ws.step(path, "edit.replace", replace(json!(ids), "bye", json!({ "matchCase": true }))).await, json!({ "count": 0 }));
    assert_eq!(ws.step(path, "edit.replace", replace(json!(ids), "there", json!({}))).await, json!({ "count": 1 }));
    assert_eq!(words(&ids[1]).await, "Hello Bye");
    ws.close().await;
}
