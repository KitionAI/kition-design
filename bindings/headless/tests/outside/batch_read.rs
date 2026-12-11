//! Batch results carried dependencies from their source queries into later writes. command.batch
//! is the person's (decision 2026-12-11): an agent writes design_run steps, a later step naming what
//! an earlier one made with `as`, and has no form for "a value an earlier read answered"; each
//! batch below is refused to an agent after the colleague's change, naming that way. What
//! command.batch rests on is asserted on the editor's path by declarations_independent.rs
//! `every_write_rests_on_what_its_handler_reads` (its command.batch rows).
use super::*;

fn prepare(f: &Fixture, edit: impl FnOnce(&mut DesignDocument) -> Value) -> Value {
    let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
    let made = edit(&mut writer);
    std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    made
}

/// The same setup and the same two changes of the colleague; after either, the agent's batch is
/// refused naming the kept way and the file is as the colleague left it.
async fn closed(
    setup: impl Fn(&Fixture) -> Value,
    batch: impl Fn(&Fixture, &Value) -> Value,
    related: impl Fn(&Fixture, &Value) -> Vec<(&'static str, Value)>,
    unrelated: impl Fn(&Fixture, &Value) -> Vec<(&'static str, Value)>,
) {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let made = setup(&f);
        let basis = f.basis().await;
        f.colleague(&if necessary { related(&f, &made) } else { unrelated(&f, &made) });
        let steps = json!([{"command":"command.batch","params":batch(&f, &made)}]);
        refused_to_agent(&f, &basis, steps, &kept("command.batch")).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_feeding_a_grid_cell_to_a_write_is_refused_to_an_agent() {
    closed(
        |f| {
            prepare(f, |d| {
                let page = d.inspect().unwrap()["page"].clone();
                let grid = d.execute("frame.add", json!({"parent":page,"width":0,"height":0,"x":900,"y":900})).unwrap()["id"].clone();
                d.execute("node.set", json!({"id":grid,"props":{"layout":"grid","gridColumns":2,"gridRows":2}})).unwrap();
                let mut child = Value::Null;
                for _ in 0..3 {
                    child = d.execute("node.add", json!({"kind":"rectangle","parent":grid,"width":0,"height":0})).unwrap()["id"].clone();
                }
                json!({"grid":grid,"child":child})
            })
        },
        |f, made| {
            json!({"commands":[
                {"command":"node.get","params":{"id":made["child"]}},
                {"command":"node.set","params":{"id":f.b,"props":{"width":{"$step":0,"field":"gridCell/column"}}}}
            ]})
        },
        |_, made| vec![("node.set", json!({"id":made["grid"],"props":{"gridColumns":3}}))],
        |_, made| vec![("node.set", json!({"id":made["grid"],"props":{"opacity":0.5}}))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_feeding_a_mode_name_to_a_write_is_refused_to_an_agent() {
    closed(
        |f| {
            prepare(f, |d| {
                d.execute("variable.addCollection", json!({"name":"Theme","modes":["Light","Dark"]})).unwrap();
                d.execute("variable.setMode", json!({"ids":[f.frame],"collection":"Theme","mode":"Dark"})).unwrap();
                Value::Null
            })
        },
        |f, _| {
            json!({"commands":[
                {"command":"node.get","params":{"id":f.frame}},
                {"command":"object.rename","params":{"ids":[f.b],"name":{"$step":0,"field":"variableModes/Theme"}}}
            ]})
        },
        |_, _| vec![("variable.renameMode", json!({"collection":"Theme","mode":"Dark","name":"Night"}))],
        |f, _| vec![("node.set", json!({"id":f.frame,"props":{"opacity":0.5}}))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_feeding_a_dev_resource_to_a_write_is_refused_to_an_agent() {
    closed(
        |f| {
            prepare(f, |d| {
                d.execute("devResource.add", json!({"id":f.component,"url":"https://example.com/main","name":"Initial"})).unwrap();
                Value::Null
            })
        },
        |f, _| {
            json!({"commands":[
                {"command":"node.get","params":{"id":f.instance}},
                {"command":"object.rename","params":{"ids":[f.b],"name":{"$step":0,"field":"devResources/0/name"}}}
            ]})
        },
        |f, _| vec![("devResource.edit", json!({"id":f.component,"index":0,"name":"Colleague"}))],
        |f, _| vec![("node.set", json!({"id":f.component,"props":{"opacity":0.5}}))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_feeding_a_style_name_to_a_write_is_refused_to_an_agent() {
    closed(
        |_| Value::Null,
        |f, _| {
            json!({"commands":[
                {"command":"style.list","params":{"kind":"paint"}},
                {"command":"object.rename","params":{"ids":[f.b],"name":{"$step":0,"field":"0/name"}}}
            ]})
        },
        |f, _| vec![("style.set", json!({"style":f.style,"name":"Colleague"}))],
        |f, _| vec![("node.set", json!({"id":f.a,"props":{"opacity":0.5}}))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_nested_batch_with_reference_scopes_is_refused_to_an_agent() {
    closed(
        |_| Value::Null,
        |f, _| {
            json!({"commands":[
                {"command":"node.get","params":{"id":f.b},"as":"source"},
                {"command":"command.batch","as":"inner","params":{"commands":[
                    {"command":"node.get","params":{"id":f.a},"as":"source"},
                    {"command":"node.set","params":{"id":f.b,"props":{"height":{"$ref":"source","field":"height"}}}}
                ]}},
                {"command":"node.set","params":{"id":f.b,"props":{"width":{"$ref":"inner","field":"0/width"}}}}
            ]})
        },
        |f, _| vec![("node.set", json!({"id":f.a,"props":{"width":80}}))],
        |f, _| vec![("node.set", json!({"id":f.a,"props":{"opacity":0.5}}))],
    )
    .await;
}
