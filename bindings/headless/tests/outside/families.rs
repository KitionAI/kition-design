//! The kept write families [`super::every_kept_write_family_holds_what_it_reads_by_the_typed_id`]
//! does not reach on its fixture (agent-interface standard section 4, "concurrency protection
//! still works"): a text, a group, a second page, a component with an instance, a style and a
//! comment thread. For each, through the real tools with `basis`: (a) another program changes what
//! the write reads on the same object: the write is refused as a conflict naming that object by its
//! id as the tools name it (`shape:…`, `page:…`, a style's key, `thread:…`), and the file is unchanged; (b) it changes
//! an unrelated layer: the write applies and the file holds both changes.

use std::collections::HashMap;
use std::path::PathBuf;

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kits::tools::{self, CallOptions, Guard};
use kition_kits::{KitDefinition, KitManager};
use serde_json::{Value, json};

use super::applied;

const FILE: &str = "Families.kdesign";

/// The design every row starts from: each object by a short name, as the engine's number (a style
/// by its key, a thread by its number).
struct Design {
    bytes: Vec<u8>,
    ids: HashMap<&'static str, Value>,
}

fn design() -> Design {
    let mut doc = DesignDocument::create(FILE, 800, 600).unwrap();
    let mut ids = HashMap::new();
    let page = doc.inspect().unwrap()["page"].clone();
    let frame = doc.inspect().unwrap()["tree"][0]["id"].clone();
    let add = |doc: &mut DesignDocument, command: &str, params: Value| doc.execute(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
    let rect = |doc: &mut DesignDocument, name: &str, x: i64| {
        add(doc, "node.add", json!({"kind":"rectangle","parent":frame,"name":name,"x":x,"y":20,"width":40,"height":40}))["id"].clone()
    };
    let a = rect(&mut doc, "A", 20);
    let b = rect(&mut doc, "B", 100);
    let c = rect(&mut doc, "C", 180);
    let d = rect(&mut doc, "D", 260);
    let u = rect(&mut doc, "U", 340);
    let text = add(&mut doc, "text.add", json!({"parent":frame,"text":"Hello world","x":20,"y":100}))["id"].clone();
    let group = add(&mut doc, "arrange.group", json!({"ids":[c,d]}))["id"].clone();
    let source = add(&mut doc, "frame.add", json!({"parent":page,"name":"Source","x":500,"y":200,"width":60,"height":60}))["id"].clone();
    add(&mut doc, "component.add", json!({"ids":[source]}));
    let other = add(&mut doc, "frame.add", json!({"parent":page,"name":"Other","x":600,"y":200,"width":60,"height":60}))["id"].clone();
    add(&mut doc, "component.add", json!({"ids":[other]}));
    let instance = add(&mut doc, "instance.add", json!({"component":source,"parent":frame,"x":420,"y":20}))["id"].clone();
    let style = add(&mut doc, "style.add", json!({"kind":"paint","name":"Accent","value":[{"rgb": "#FF0000"}]}))["id"].clone();
    add(&mut doc, "style.apply", json!({"ids":[b],"style":style}));
    let second = add(&mut doc, "page.add", json!({"name":"Second"}))["id"].clone();
    add(&mut doc, "page.select", json!({"id":page}));
    let thread = add(&mut doc, "comment.add", json!({"body":"Check A","anchor":{"ids":[a.to_string()],"point":{"x":0,"y":0}}}))["id"].clone();
    for (name, id) in [
        ("page", page),
        ("frame", frame),
        ("a", a),
        ("b", b),
        ("u", u),
        ("text", text),
        ("group", group),
        ("source", source),
        ("other", other),
        ("instance", instance),
        ("style", style),
        ("second", second),
        ("thread", thread),
    ] {
        ids.insert(name, id);
    }
    Design { bytes: doc.save_file(None).unwrap(), ids }
}

struct Run {
    kits: KitManager,
    workspace: tempfile::TempDir,
    ids: HashMap<&'static str, Value>,
}

impl Run {
    fn new(design: &Design) -> Self {
        let workspace = tempfile::tempdir().unwrap();
        std::fs::write(workspace.path().join(FILE), &design.bytes).unwrap();
        let kit = KitDefinition::from_manifest_text(include_str!("../../../../kit.json")).unwrap();
        let kits = KitManager::new(Some(workspace.path().to_path_buf()), vec![(kit, Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))]);
        Self { kits, workspace, ids: design.ids.clone() }
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.workspace.path().join(FILE)).unwrap()
    }

    /// The engine's number (or key) of `name`.
    fn n(&self, name: &str) -> Value {
        self.ids[name].clone()
    }

    /// The id an agent names `name` by.
    fn id(&self, name: &str) -> String {
        let value = &self.ids[name];
        match name {
            "page" | "second" => format!("page:{value}"),
            "style" => value.as_str().unwrap().to_owned(),
            "thread" => format!("thread:{value}"),
            _ => format!("shape:{value}"),
        }
    }

    /// Another program opens the file, runs `commands` as the person's editor does, and saves.
    fn colleague(&self, commands: &[(&str, Value)]) {
        let mut writer = DesignDocument::open(FILE, &self.bytes()).unwrap();
        for (command, params) in commands {
            writer.execute(command, params.clone()).unwrap_or_else(|error| panic!("colleague {command} {params}: {error}"));
        }
        std::fs::write(self.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    }

    async fn call(&self, tool: &str, mut input: Value) -> Value {
        input["path"] = json!(FILE);
        let options = CallOptions { guard: Guard::Premise, ..CallOptions::default() };
        match tools::call_as(&self.kits, tool, &input, options, "observer").await.unwrap() {
            Ok(output) => output.output,
            Err(error) => error.structured(),
        }
    }

    fn name_of(&self, id: &str) -> Value {
        let doc = DesignDocument::open(FILE, &self.bytes()).unwrap();
        let number = self.ids[id].as_u64().unwrap();
        doc.session().doc().unwrap().get(kition_design_doc::NodeId(number)).map(|node| json!(node.name)).unwrap_or(Value::Null)
    }
}

type Params = fn(&Run) -> Value;
type Related = fn(&Run) -> (&'static str, Vec<(&'static str, Value)>);

#[tokio::test(flavor = "multi_thread")]
async fn every_other_kept_write_family_holds_what_it_reads_by_the_typed_id() {
    let rows: Vec<(&str, Params, Related)> = vec![
        (
            "node.add",
            |r| json!({"kind":"rectangle","parent":r.id("frame"),"frame":{"x":0,"y":0,"width":10,"height":10}}),
            |r| ("frame", vec![("edit.delete", json!({"ids":[r.n("frame")]}))]),
        ),
        ("text.style", |r| json!({"id":r.id("text"),"fontSize":30}), |r| ("text", vec![("edit.delete", json!({"ids":[r.n("text")]}))])),
        (
            "edit.replace",
            |r| json!({"ids":[r.id("text")],"text":"world","replacement":"there"}),
            |r| ("text", vec![("text.set", json!({"id":r.n("text"),"characters":"Hello world again"}))]),
        ),
        ("arrange.ungroup", |r| json!({"ids":[r.id("group")]}), |r| ("group", vec![("edit.delete", json!({"ids":[r.n("group")]}))])),
        ("arrange.frame", |r| json!({"ids":[r.id("a")]}), |r| ("a", vec![("edit.delete", json!({"ids":[r.n("a")]}))])),
        (
            "arrange.distribute",
            |r| json!({"ids":[r.id("a"),r.id("b"),r.id("instance")],"axis":"horizontal"}),
            |r| ("a", vec![("transform.move", json!({"ids":[r.n("a")],"dx":7,"dy":0}))]),
        ),
        ("page.add", |r| json!({"name":"Third","before":r.id("second")}), |r| ("second", vec![("page.move", json!({"id":r.n("second"),"index":0}))])),
        ("page.move", |r| json!({"id":r.id("second"),"before":r.id("page")}), |r| ("second", vec![("page.delete", json!({"id":r.n("second")}))])),
        ("page.duplicate", |r| json!({"id":r.id("second")}), |r| ("second", vec![("page.rename", json!({"id":r.n("second"),"name":"Colleague"}))])),
        ("page.delete", |r| json!({"id":r.id("second")}), |r| ("second", vec![("page.delete", json!({"id":r.n("second")}))])),
        (
            "component.combineVariants",
            |r| json!({"ids":[r.id("source"),r.id("other")]}),
            |r| ("source", vec![("edit.delete", json!({"ids":[r.n("source")]}))]),
        ),
        (
            "component.addProperty",
            |r| json!({"id":r.id("source"),"name":"Shown","kind":"boolean","default":true}),
            |r| ("source", vec![("edit.delete", json!({"ids":[r.n("source")]}))]),
        ),
        (
            "instance.add",
            |r| json!({"component":r.id("source"),"parent":r.id("frame"),"frame":{"x":0,"y":200}}),
            |r| ("source", vec![("edit.delete", json!({"ids":[r.n("source")]}))]),
        ),
        ("component.detach", |r| json!({"ids":[r.id("instance")]}), |r| ("instance", vec![("edit.delete", json!({"ids":[r.n("instance")]}))])),
        (
            "style.add",
            |r| json!({"kind":"paint","name":"Taken","from":r.id("a")}),
            |r| ("a", vec![("node.set", json!({"id":r.n("a"),"props":{"fills":[{"kind":"solid","color":{"rgb":"#00FF00"}}]}}))]),
        ),
        (
            "style.apply",
            |r| json!({"ids":[r.id("a")],"style":r.id("style")}),
            |r| ("style", vec![("style.set", json!({"style":r.n("style"),"value":[{"rgb":"#0000FF"}]}))]),
        ),
        ("comment.reply", |r| json!({"id":r.id("thread"),"body":"Agent"}), |r| ("thread", vec![("comment.resolve", json!({"id":r.n("thread")}))])),
        ("comment.resolve", |r| json!({"id":r.id("thread")}), |r| ("thread", vec![("comment.resolve", json!({"id":r.n("thread")}))])),
    ];
    let design = design();
    let mut failures = Vec::new();
    for (command, params, related) in rows {
        // (a) The same object's member the write reads.
        let r = Run::new(&design);
        let basis = r.call("design_inspect", json!({})).await["revision"].clone();
        let (target, change) = related(&r);
        r.colleague(&change);
        let before = r.bytes();
        let answer = r.call("design_run", json!({"basis":basis,"steps":[{"command":command,"params":params(&r)}]})).await;
        let typed = r.id(target);
        if answer["error"]["code"] != "conflict" || !answer["conflicts"].as_array().unwrap().iter().any(|c| c["id"] == typed.as_str()) {
            failures.push(format!("{command}: a change of {typed} is a conflict naming it: {answer}"));
        }
        if r.bytes() != before {
            failures.push(format!("{command}: a refused write saved"));
        }
        r.kits.shutdown().await;
        // (b) An unrelated layer.
        let r = Run::new(&design);
        let basis = r.call("design_inspect", json!({})).await["revision"].clone();
        r.colleague(&[("node.set", json!({"id":r.n("u"),"props":{"name":"Colleague"}}))]);
        let answer = r.call("design_run", json!({"basis":basis,"steps":[{"command":command,"params":params(&r)}]})).await;
        if answer.get("error").is_some() {
            failures.push(format!("{command}: an unrelated change refuses it: {answer}"));
        } else {
            applied(&answer);
            assert_eq!(r.name_of("u"), "Colleague", "{command}: the file keeps the other writer's change");
            assert!(answer["changes"].as_object().is_some_and(|c| !c.is_empty()), "{command}: the write changed the file: {answer}");
        }
        r.kits.shutdown().await;
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
