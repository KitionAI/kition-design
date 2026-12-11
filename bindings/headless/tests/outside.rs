//! Another program rewrites the file between observation and writing.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kits::tools::{self, CallOptions, Guard};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Value, json};

const FILE: &str = "Outside.kdesign";

#[path = "outside/batch_read.rs"]
mod batch_read;
#[path = "outside/declared_writes.rs"]
mod declared_writes;
#[path = "outside/expectations_review.rs"]
mod expectations_review;
#[path = "outside/families.rs"]
mod families;
#[path = "outside/guarded_writes.rs"]
mod guarded_writes;
#[path = "outside/precision_read.rs"]
mod precision_read;
#[path = "outside/read.rs"]
mod read;
#[path = "outside/resource_read.rs"]
mod resource_read;
#[path = "outside/review.rs"]
mod review;
#[path = "outside/sdk_waiting.rs"]
mod sdk_waiting;

struct Fixture {
    kits: KitManager,
    workspace: tempfile::TempDir,
    options: CallOptions,
    frame: u64,
    a: u64,
    b: u64,
    destination: u64,
    component: u64,
    instance: u64,
    style: Value,
}

impl Fixture {
    fn new(guard: Guard) -> Self {
        let workspace = tempfile::tempdir().unwrap();
        let mut doc = DesignDocument::create(FILE, 800, 600).unwrap();
        let frame = doc.inspect().unwrap()["tree"][0]["id"].as_u64().unwrap();
        let mut rect = |name, x| {
            doc.execute("node.add", json!({"kind":"rectangle", "parent":frame, "name":name, "x":x,"y":20,"width":40,"height":40})).unwrap()["id"]
                .as_u64()
                .unwrap()
        };
        let a = rect("A", 20);
        let b = rect("B", 100);
        let page = doc.inspect().unwrap()["page"].clone();
        let destination =
            doc.execute("frame.add", json!({"parent":page,"name":"Destination","x":500,"y":400,"width":100,"height":100})).unwrap()["id"]
                .as_u64()
                .unwrap();
        for i in 0..3 {
            doc.execute("node.add", json!({"kind":"rectangle","parent":destination,"name":format!("D{i}"),"x":i*20,"y":0,"width":10,"height":10}))
                .unwrap();
        }
        let component =
            doc.execute("frame.add", json!({"parent":page,"name":"Source","x":500,"y":200,"width":60,"height":60})).unwrap()["id"].as_u64().unwrap();
        doc.execute("component.add", json!({"ids":[component]})).unwrap();
        let instance = doc.execute("instance.add", json!({"component":component,"parent":frame,"x":200,"y":20})).unwrap()["id"].as_u64().unwrap();
        let style = doc.execute("style.add", json!({"kind":"paint","name":"Accent","value":[{"rgb": "#FF0000"}]})).unwrap()["id"].clone();
        std::fs::write(workspace.path().join(FILE), doc.save_file(None).unwrap()).unwrap();
        let kit = KitDefinition::from_manifest_text(include_str!("../../../kit.json")).unwrap();
        let kits = KitManager::new(Some(workspace.path().to_path_buf()), vec![(kit, Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
        Self { kits, workspace, options: CallOptions { guard, ..CallOptions::default() }, frame, a, b, destination, component, instance, style }
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.workspace.path().join(FILE)).unwrap()
    }

    fn colleague(&self, commands: &[(&str, Value)]) {
        let mut writer = DesignDocument::open(FILE, &self.bytes()).unwrap();
        for (command, params) in commands {
            writer.execute(command, params.clone()).unwrap_or_else(|error| panic!("colleague {command} {params}: {error}"));
        }
        std::fs::write(self.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    }

    async fn call(&self, action: &str, mut input: Value) -> Value {
        input["path"] = json!(FILE);
        if action == "run" {
            let doc = DesignDocument::open(FILE, &self.bytes()).unwrap();
            typed_steps(doc.session().doc().unwrap(), &mut input);
        }
        match tools::call_as(&self.kits, &format!("design_{action}"), &input, self.options, "observer").await.unwrap() {
            Ok(output) => output.output,
            Err(error) => error.structured(),
        }
    }

    async fn basis(&self) -> Value {
        let seen = self.call("inspect", json!({})).await;
        assert!(seen.get("error").is_none(), "{seen}");
        assert!(seen["revision"].is_string(), "{seen}");
        seen["revision"].clone()
    }

    async fn write(&self, basis: &Value, command: &str, params: Value) -> Value {
        self.call("run", json!({"basis":basis,"steps":[{"command":command,"params":params}]})).await
    }

    /// The fixture's page.
    fn page(&self) -> u64 {
        let doc = DesignDocument::open(FILE, &self.bytes()).unwrap();
        doc.session().doc().unwrap().pages[0].0
    }

    /// A layer no write of [`every_kept_write_family_holds_what_it_reads_by_the_typed_id`] reads:
    /// the destination's last rectangle.
    fn unrelated(&self) -> u64 {
        let doc = DesignDocument::open(FILE, &self.bytes()).unwrap();
        doc.session().doc().unwrap().get(kition_design_doc::NodeId(self.destination)).unwrap().children[2].0
    }

    fn node(&self, id: u64) -> Value {
        let doc = DesignDocument::open(FILE, &self.bytes()).unwrap();
        serde_json::to_value(doc.session().doc().unwrap().get(kition_design_doc::NodeId(id)).unwrap()).unwrap()
    }

    async fn shutdown(self) {
        self.kits.shutdown().await;
    }
}

/// The parameters that name a layer or a page, as an agent's step writes them.
const NAMING: &[&str] = &["id", "ids", "parent", "node", "component", "dest", "layer", "source", "target", "before"];

/// A run's steps as an agent writes them: the layer and page numbers these tests build their
/// calls from, in naming parameters and in `on`, as their ids (`shape:<n>`, `page:<n>`).
fn typed_steps(doc: &kition_design_doc::Document, input: &mut Value) {
    fn typed(doc: &kition_design_doc::Document, value: &mut Value) {
        match value {
            Value::Array(items) => items.iter_mut().for_each(|item| typed(doc, item)),
            Value::Number(n) => {
                if let Some(id) = n.as_u64().map(kition_design_doc::NodeId).filter(|id| doc.contains(*id)) {
                    *value = json!(kition_design_kdm::node_key(id, doc.pages.contains(&id)));
                }
            }
            _ => {}
        }
    }
    for step in input["steps"].as_array_mut().into_iter().flatten() {
        if let Some(on) = step.get_mut("on") {
            typed(doc, on);
        }
        if let Some(Value::Object(params)) = step.get_mut("params") {
            for key in NAMING {
                if let Some(value) = params.get_mut(*key) {
                    typed(doc, value);
                }
            }
        }
    }
}

fn applied(answer: &Value) {
    assert!(answer.get("error").is_none(), "{answer}");
}

fn differences(left: &Value, right: &Value, path: &str, out: &mut Vec<String>) {
    if left == right || out.len() >= 5 {
        return;
    }
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).collect();
            for key in keys {
                differences(&left[key], &right[key], &format!("{path}.{key}"), out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                differences(a, b, &format!("{path}.{i}"), out);
            }
        }
        _ => out.push(format!("{path}: {left} != {right}")),
    }
}

/// A layer's id as an agent reads it.
fn shape(id: u64) -> String {
    format!("shape:{id}")
}

/// What `kit.json` names as an agent's way instead of `entry`, a command or `command#param`
/// closed to agents (`agent.editorOnly`).
fn kept(entry: &str) -> String {
    let manifest: Value = serde_json::from_str(include_str!("../../../kit.json")).unwrap();
    manifest["agent"]["editorOnly"][entry].as_str().unwrap_or_else(|| panic!("{entry} is open to agents")).to_owned()
}

/// Whether any text in `answer` holds `text`.
fn says(answer: &Value, text: &str) -> bool {
    match answer {
        Value::String(s) => s.contains(text),
        Value::Array(items) => items.iter().any(|item| says(item, text)),
        Value::Object(members) => members.values().any(|value| says(value, text)),
        _ => false,
    }
}

/// An agent's run of `steps` in a command or form closed to agents (decision 2026-12-11) is
/// refused before anything runs, the refusal names `kept` (the way an agent does it), and the
/// file is as it was.
async fn refused_to_agent(f: &Fixture, basis: &Value, steps: Value, kept: &str) {
    let before = f.bytes();
    let answer = f.call("run", json!({"basis":basis,"steps":steps})).await;
    assert!(answer.get("error").is_some(), "ran for an agent: {answer}");
    assert_ne!(answer["error"]["code"], "conflict", "refused as the agent's form, not as a conflict: {answer}");
    assert!(says(&answer, kept), "the refusal names `{kept}`: {answer}");
    assert_eq!(f.bytes(), before, "a refused run never saves");
}

fn conflict(answer: &Value, id: u64, reason: &str) {
    assert_eq!(answer["error"]["code"], "conflict", "{answer}");
    assert!(answer["conflicts"].as_array().unwrap().iter().any(|c| c["id"] == shape(id) && c["reason"] == reason), "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scalar_id_is_held_after_the_file_changes() {
    let f = Fixture::new(Guard::Premise);
    let basis = f.basis().await;
    f.colleague(&[("node.set", json!({"id":f.a,"props":{"name":"Colleague"}}))]);
    let bytes = f.bytes();
    let answer = f.write(&basis, "node.set", json!({"ids":[f.a],"props":{"name":"Agent"}})).await;
    conflict(&answer, f.a, "changed");
    assert_eq!(f.bytes(), bytes, "a refused write never saves");
    assert_eq!(f.node(f.a)["name"], "Colleague");
    f.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unrelated_field_on_the_target_applies_and_others_tells_only_that_field() {
    let f = Fixture::new(Guard::Premise);
    let basis = f.basis().await;
    f.colleague(&[("node.set", json!({"id":f.a,"props":{"opacity":0.5}}))]);
    let answer = f.write(&basis, "node.set", json!({"ids":[f.a],"props":{"name":"Agent"}})).await;
    applied(&answer);
    let others = answer["others"]["changed"].as_array().unwrap();
    assert_eq!(others.len(), 1, "{answer}");
    assert_eq!(others[0]["id"], shape(f.a), "{answer}");
    assert_eq!(others[0]["fields"], json!(["opacity"]), "{answer}");
    assert_eq!(f.node(f.a)["name"], "Agent");
    f.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_target_is_refused() {
    let f = Fixture::new(Guard::Premise);
    let basis = f.basis().await;
    f.colleague(&[("edit.delete", json!({"ids":[f.a]}))]);
    // The deleted layer by the id the agent read.
    conflict(&f.write(&basis, "node.set", json!({"ids":[shape(f.a)],"props":{"name":"Agent"}})).await, f.a, "deleted");
    f.shutdown().await;
}

/// A place by index is the person's (D4, decision 2026-12-11): an agent's node.reparent with
/// `index` is refused naming the one form (a neighbour's id in `before`), whether the colleague
/// inserted before that index or after it, and the file is as the colleague left it.
#[tokio::test(flavor = "multi_thread")]
async fn a_reparent_at_an_index_is_refused_to_an_agent_naming_before() {
    for before in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let basis = f.basis().await;
        let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
        let created = writer.execute("node.add", json!({"kind":"rectangle","parent":f.destination,"width":10,"height":10})).unwrap()["id"].clone();
        if before {
            writer.execute("node.reorder", json!({"id":created,"index":0})).unwrap();
        }
        std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
        let steps = json!([{"command":"node.reparent","params":{"ids":[f.a],"parent":f.destination,"index":1}}]);
        refused_to_agent(&f, &basis, steps, "`node.reparent` has no parameter `index` (it takes `before`").await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_parent_move_invalidates_world_motion_but_not_a_rename() {
    let f = Fixture::new(Guard::Premise);
    let basis = f.basis().await;
    f.colleague(&[("transform.move", json!({"ids":[f.frame],"dx":300,"dy":0}))]);
    let answer = f.write(&basis, "node.transform", json!({"ids":[f.a],"dx":5,"dy":0})).await;
    assert_eq!(answer["error"]["code"], "conflict", "{answer}");
    applied(&f.write(&basis, "node.set", json!({"ids":[f.a],"props":{"name":"Agent"}})).await);
    f.shutdown().await;
}

/// A swap at a canvas point is the person's (decision 2026-12-11): after the colleague moved the
/// instance under the point, an agent's instance.swapAt is refused naming instance.swap by ids, and
/// a rename by the instance's id still applies.
#[tokio::test(flavor = "multi_thread")]
async fn an_agents_swap_at_a_point_is_refused_and_its_rename_by_id_applies() {
    let f = Fixture::new(Guard::Premise);
    let basis = f.basis().await;
    f.colleague(&[("transform.move", json!({"ids":[f.instance],"dx":100,"dy":0}))]);
    let steps = json!([{"command":"instance.swapAt","params":{"component":f.component,"x":210,"y":30}}]);
    refused_to_agent(&f, &basis, steps, &kept("instance.swapAt")).await;
    applied(&f.write(&basis, "node.set", json!({"ids":[f.instance],"props":{"name":"Agent"}})).await);
    f.shutdown().await;
}

/// A style edited by its name is the person's (decision 2026-12-11): after the colleague renamed
/// the style away, or gave its name to another, an agent's style.set by name is refused naming the
/// kept way, and the file is as the colleague left it.
#[tokio::test(flavor = "multi_thread")]
async fn a_style_set_by_name_is_refused_to_an_agent_after_a_rename_or_swap() {
    for swap in [false, true] {
        let f = Fixture::new(Guard::Premise);
        let basis = f.basis().await;
        f.colleague(&[("style.set", json!({"style":f.style,"name":"Away"}))]);
        if swap {
            f.colleague(&[("style.add", json!({"kind":"paint","name":"Accent","value":[{"rgb": "#00FF00"}]}))]);
        }
        let steps = json!([{"command":"style.set","params":{"style":"Accent","description":"Agent"}}]);
        refused_to_agent(&f, &basis, steps, &kept("style.set")).await;
        f.shutdown().await;
    }
}

/// The guard sees others' changes by the typed id (`shape:<n>`, `page:<n>`); every premise the kit
/// answers for an agent's write must name the object the same way, or a write by id holds nothing.
/// One kept write per family, through the real tools with `basis`: (a) another writer changes what
/// the write reads on the same object: the write is refused as a conflict naming that object by its
/// typed id, and the file is unchanged; (b) another writer changes an unrelated layer: the write
/// applies and the file holds both changes.
#[tokio::test(flavor = "multi_thread")]
async fn every_kept_write_family_holds_what_it_reads_by_the_typed_id() {
    type Related = fn(&Fixture) -> (u64, Vec<(&'static str, Value)>);
    type Row = (&'static str, fn(&Fixture) -> Value, Related);
    let rows: [Row; 12] = [
        ("node.set", |f| json!({"ids":[f.a],"props":{"name":"Agent"}}), |f| (f.a, vec![("object.rename", json!({"ids":[f.a],"name":"Colleague"}))])),
        ("node.transform", |f| json!({"ids":[f.a],"dx":5}), |f| (f.a, vec![("transform.move", json!({"ids":[f.a],"dx":10,"dy":0}))])),
        ("node.reparent", |f| json!({"ids":[f.a],"parent":f.destination}), |f| (f.a, vec![("transform.move", json!({"ids":[f.a],"dx":10,"dy":0}))])),
        ("arrange.bringToFront", |f| json!({"ids":[shape(f.a)]}), |f| (f.a, vec![("edit.delete", json!({"ids":[f.a]}))])),
        ("arrange.align", |f| json!({"ids":[f.a,f.b],"edge":"left"}), |f| (f.a, vec![("transform.move", json!({"ids":[f.a],"dx":10,"dy":0}))])),
        ("arrange.group", |f| json!({"ids":[shape(f.a),shape(f.b)]}), |f| (f.a, vec![("edit.delete", json!({"ids":[f.a]}))])),
        ("bool.combine", |f| json!({"ids":[f.a,f.b],"operation":"union"}), |f| (f.a, vec![("transform.move", json!({"ids":[f.a],"dx":10,"dy":0}))])),
        ("edit.delete", |f| json!({"ids":[shape(f.a)]}), |f| (f.a, vec![("edit.delete", json!({"ids":[f.a]}))])),
        ("edit.duplicate", |f| json!({"ids":[f.a],"dx":100}), |f| (f.a, vec![("node.set", json!({"id":f.a,"props":{"opacity":0.5}}))])),
        ("component.add", |f| json!({"ids":[f.a]}), |f| (f.a, vec![("transform.move", json!({"ids":[f.a],"dx":10,"dy":0}))])),
        (
            "instance.swap",
            |f| json!({"ids":[shape(f.instance)],"component":f.component}),
            |f| (f.instance, vec![("edit.delete", json!({"ids":[f.instance]}))]),
        ),
        ("page.rename", |f| json!({"id":f.page(),"name":"Agent"}), |f| (f.page(), vec![("page.rename", json!({"id":f.page(),"name":"Colleague"}))])),
    ];
    for (command, params, related) in rows {
        // (a) The same object's member the write reads.
        let f = Fixture::new(Guard::Premise);
        let basis = f.basis().await;
        let (target, change) = related(&f);
        f.colleague(&change);
        let before = f.bytes();
        let answer = f.write(&basis, command, params(&f)).await;
        assert_eq!(answer["error"]["code"], "conflict", "{command}: {answer}");
        let typed = kition_design_kdm::node_key(kition_design_doc::NodeId(target), command.starts_with("page."));
        assert!(answer["conflicts"].as_array().unwrap().iter().any(|c| c["id"] == typed), "{command}: the conflict names {typed}: {answer}");
        assert_eq!(f.bytes(), before, "{command}: a refused write never saves");
        f.shutdown().await;
        // (b) An unrelated layer.
        let f = Fixture::new(Guard::Premise);
        let basis = f.basis().await;
        let unrelated = f.unrelated();
        f.colleague(&[("node.set", json!({"id":unrelated,"props":{"name":"Colleague"}}))]);
        let answer = f.write(&basis, command, params(&f)).await;
        applied(&answer);
        assert_eq!(f.node(unrelated)["name"], "Colleague", "{command}: the file keeps the other writer's change");
        assert!(answer["changes"].as_object().is_some_and(|c| !c.is_empty()), "{command}: the write changed the file: {answer}");
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn guard_modes_distinguish_unrelated_and_overlapping_changes() {
    for (guard, overlap, refused) in
        [(Guard::Premise, false, false), (Guard::Premise, true, true), (Guard::Epoch, false, true), (Guard::Off, true, false)]
    {
        let f = Fixture::new(guard);
        let basis = f.basis().await;
        let target = if overlap { f.a } else { f.b };
        f.colleague(&[("object.rename", json!({"ids":[target],"name":"Colleague"}))]);
        let answer = f.write(&basis, "node.set", json!({"ids":[f.a],"props":{"name":"Agent"}})).await;
        assert_eq!(answer["error"]["code"] == "conflict", refused, "{guard:?} {answer}");
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn fifty_unrelated_rounds() {
    for guard in [Guard::Premise, Guard::Epoch] {
        let f = Fixture::new(guard);
        let mut refused = 0;
        for round in 0..50 {
            let basis = f.basis().await;
            f.colleague(&[("object.rename", json!({"ids":[f.b],"name":format!("Colleague {round}")}))]);
            let answer = f.write(&basis, "node.set", json!({"ids":[f.a],"props":{"name":format!("Agent {round}")}})).await;
            if answer["error"]["code"] == "conflict" {
                refused += 1;
            } else {
                applied(&answer);
            }
        }
        println!("UNRELATED {guard:?} applied={} refused={refused}", 50 - refused);
        assert_eq!(refused, if matches!(guard, Guard::Epoch) { 50 } else { 0 });
        f.shutdown().await;
    }
}

// The necessary-conflict rules are fixed before running the table:
// id rename: A was renamed/deleted; position and unrelated fields do not matter.
// name description: Accent was renamed/reassigned or its description changed.
// point swap: the instance at (210,30), its source component, or its parent's placement changed.
// structural reparent: A was deleted/moved, or either parent's transform/hierarchy changed.
// An applied write is also compared with executing it on the colleague's saved file.
// The name and point forms are the person's (decision 2026-12-11): for an agent each is refused,
// naming the kept way, after every change, and the file is as the colleague left it.
#[tokio::test(flavor = "multi_thread")]
async fn fixed_seed_mixed_table_refuses_the_closed_forms_and_keeps_the_others_exact() {
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut changes: Vec<_> = (0..50).map(|i| i % 10).collect();
    for i in (1..changes.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        changes.swap(i, (seed as usize) % (i + 1));
    }
    let mut counts = [0usize; 5];
    let mut cells = [[[0usize; 5]; 4]; 10];
    for (round, change) in changes.into_iter().enumerate() {
        for form in 0..4 {
            let f = Fixture::new(Guard::Premise);
            let basis = f.basis().await;
            let (kind, colleague, colleague_params) = match change {
                0 => ("B-name", "object.rename", json!({"ids":[f.b],"name":"Colleague"})),
                1 => ("A-opacity", "node.set", json!({"id":f.a,"props":{"opacity":0.5}})),
                2 => ("A-name", "object.rename", json!({"ids":[f.a],"name":"Colleague"})),
                3 => ("A-delete", "edit.delete", json!({"ids":[f.a]})),
                4 => ("A-move", "transform.move", json!({"ids":[f.a],"dx":10,"dy":0})),
                5 => ("parent-move", "transform.move", json!({"ids":[f.frame],"dx":300,"dy":0})),
                6 => ("style-name", "style.set", json!({"style":f.style,"name":"Away"})),
                7 => ("point-move", "transform.move", json!({"ids":[f.instance],"dx":100,"dy":0})),
                8 => ("style-description", "style.set", json!({"style":f.style,"description":"Colleague"})),
                _ => ("destination-move", "transform.move", json!({"ids":[f.destination],"dx":10,"dy":0})),
            };
            let (write, command, params, person, necessary) = match form {
                0 => (
                    "id",
                    "node.set",
                    json!({"ids":[shape(f.a)],"props":{"name":"Agent"}}),
                    json!({"id":f.a,"props":{"name":"Agent"}}),
                    matches!(change, 2 | 3),
                ),
                1 => ("name", "style.set", json!({"style":"Accent","description":"Agent"}), Value::Null, matches!(change, 6 | 8)),
                2 => ("point", "instance.swapAt", json!({"component":f.component,"x":210,"y":30}), Value::Null, matches!(change, 5 | 7)),
                _ => {
                    let person = json!({"ids":[f.a],"parent":f.destination});
                    ("structure", "node.reparent", json!({"ids":[shape(f.a)],"parent":shape(f.destination)}), person, matches!(change, 3 | 4 | 5 | 9))
                }
            };
            f.colleague(&[(colleague, colleague_params)]);
            if matches!(form, 1 | 2) {
                println!("MIXED {:02} {kind} {write} closed to agents: refused", round + 1);
                refused_to_agent(&f, &basis, json!([{"command":command,"params":params}]), &kept(command)).await;
                f.shutdown().await;
                continue;
            }
            let before = f.bytes();
            let mut oracle = DesignDocument::open(FILE, &before).unwrap();
            let expected = oracle.execute(command, person);
            let answer = f.write(&basis, command, params).await;
            let class = if answer["error"]["code"] == "conflict" {
                assert_eq!(f.bytes(), before);
                if necessary { 1 } else { 2 }
            } else if answer.get("error").is_some() {
                4
            } else if necessary {
                3
            } else {
                let saved = DesignDocument::open(FILE, &f.bytes()).unwrap();
                let (mut actual, mut expected_doc) =
                    (serde_json::to_value(saved.session().doc().unwrap()).unwrap(), serde_json::to_value(oracle.session().doc().unwrap()).unwrap());
                // Opening allocates a fresh client id range; next_id is allocator state, not KDM content.
                actual.as_object_mut().unwrap().remove("nextId");
                expected_doc.as_object_mut().unwrap().remove("nextId");
                let mut diff = Vec::new();
                differences(&actual, &expected_doc, "doc", &mut diff);
                if !diff.is_empty() {
                    println!("ORACLE {diff:?}");
                }
                if expected.is_err() || actual != expected_doc { 3 } else { 0 }
            };
            counts[class] += 1;
            cells[change][form][class] += 1;
            println!(
                "MIXED {:02} {kind} {write} necessary={necessary} {}",
                round + 1,
                ["applied", "refused-necessary", "refused-false", "applied-wrongly", "failed-at-kit"][class]
            );
            if class >= 2 {
                println!("MIXED-DETAIL {answer}");
            }
            f.shutdown().await;
        }
    }
    for (change, row) in cells.iter().enumerate() {
        for (form, counts) in row.iter().enumerate() {
            println!(
                "MIXED CELL change={change} form={form} applied={} necessary={} false={} wrong={} failed={}",
                counts[0], counts[1], counts[2], counts[3], counts[4]
            );
        }
    }
    println!(
        "MIXED TOTAL applied={} refused-necessary={} refused-false={} applied-wrongly={} failed-at-kit={}",
        counts[0], counts[1], counts[2], counts[3], counts[4]
    );
    assert_eq!(counts[2..], [0, 0, 0]);
}
