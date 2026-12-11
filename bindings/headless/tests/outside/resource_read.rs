//! A resource dependency holds the references it uses, with outside-writer controls.
use super::*;

fn prepare(f: &Fixture, edit: impl FnOnce(&mut DesignDocument) -> Value) -> Value {
    let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
    let out = edit(&mut writer);
    std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    out
}

async fn check(f: &Fixture, basis: &Value, command: &str, params: Value, necessary: bool) -> Option<String> {
    let before = f.bytes();
    let answer = f.write(basis, command, params).await;
    if answer["error"]["code"] == "conflict" {
        assert_eq!(f.bytes(), before, "a refusal must not save");
        (!necessary).then(|| format!("{command}: false refusal: {answer}"))
    } else if necessary || answer.get("error").is_some() {
        Some(format!("{command}: necessary={necessary}: {answer}"))
    } else {
        None
    }
}

#[tokio::test(flavor = "multi_thread")]
/// Accepting a library's updates is the person's (decision 2026-12-11): after the colleague's
/// change of an alias or of a literal value, the agent's library.acceptUpdates is refused naming
/// the kept way, and the file is as the colleague left it.
async fn accepting_library_updates_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let path = "Resource Library.kdesign";
        let mut library = DesignDocument::create(path, 100, 100).unwrap();
        library.execute("variable.addCollection", json!({"name":"Library Tokens"})).unwrap();
        library.execute("variable.add", json!({"collection":"Library Tokens","name":"size","kind":"number","value":4})).unwrap();
        library.execute("library.publish", json!({})).unwrap();
        let bytes = library.save_file(None).unwrap();
        std::fs::write(f.workspace.path().join(path), &bytes).unwrap();
        let made = prepare(&f, |d| {
            d.lend_library(path, Some(&bytes)).unwrap();
            let link = d.execute("library.add", json!({"path":path})).unwrap()["id"].clone();
            let copied = d.execute("library.importVariable", json!({"library":link,"variable":"size"})).unwrap()["variable"].clone();
            let collection = d.execute("variable.addCollection", json!({"name":"Local"})).unwrap()["id"].clone();
            let plain = d.execute("variable.add", json!({"collection":collection,"name":"plain","kind":"number","value":1})).unwrap()["id"].clone();
            json!({"link":link,"copied":copied,"plain":plain})
        });
        let basis = f.basis().await;
        let value = if necessary { json!({"alias":made["copied"]}) } else { json!(2) };
        f.colleague(&[("variable.set", json!({"variable":made["plain"],"value":value}))]);
        let steps = json!([{"command":"library.acceptUpdates","params":{"ids":[made["link"]]}}]);
        refused_to_agent(&f, &basis, steps, &kept("library.acceptUpdates")).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
/// Prototype interactions are the person's (decision 2026-12-11): after the colleague renamed
/// the named mode or another, the agent's proto.interaction.add is refused naming the kept way.
async fn a_mode_action_interaction_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        prepare(&f, |d| d.execute("variable.addCollection", json!({"name":"Colors","modes":["Light","Dark"]})).unwrap());
        let basis = f.basis().await;
        let mode = if necessary { "Dark" } else { "Light" };
        f.colleague(&[("variable.renameMode", json!({"collection":"Colors","mode":mode,"name":"Dawn"}))]);
        let params = json!({"id":f.a,"action":{"kind":"setVariableMode","collection":"Colors","mode":"Dark"}});
        refused_to_agent(&f, &basis, json!([{"command":"proto.interaction.add","params":params}]), &kept("proto.interaction.add")).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn property_setters_do_not_hold_unrelated_variable_modes() {
    let mut failures = Vec::new();
    for property in ["opacity", "fill"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            prepare(&f, |d| d.execute("variable.addCollection", json!({"name":"Colors","modes":["Light","Dark"]})).unwrap());
            let basis = f.basis().await;
            if necessary {
                let value = if property == "opacity" { json!(0.5) } else { json!({"rgb": "#FF0000"}) };
                f.colleague(&[("node.set", json!({"id":f.a,"props":{property:value}}))]);
            } else {
                f.colleague(&[("variable.setMode", json!({"ids":[f.a],"collection":"Colors","mode":"Dark"}))]);
            }
            let (member, value) =
                if property == "opacity" { ("opacity", json!(0.8)) } else { ("fills", json!([{"kind":"solid","color":{"rgb": "#00FF00"}}])) };
            if let Some(failure) = check(&f, &basis, "node.set", json!({"ids":[f.a],"props":{member:value}}), necessary).await {
                failures.push(format!("{property}: {failure}"));
            }
            f.shutdown().await;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
/// Importing variables is the person's (decision 2026-12-11): after each of the colleague's five
/// changes, the agent's variable.import is refused naming the kept way.
async fn importing_variables_is_refused_to_an_agent() {
    for change in ["default value", "default mode", "new local variable", "nondefault value", "other collection"] {
        let f = Fixture::new(Guard::Premise);
        let made = prepare(&f, |d| {
            d.execute("variable.addCollection", json!({"name":"Brand","modes":["Light","Dark"]})).unwrap();
            d.execute("variable.add", json!({"collection":"Brand","name":"Primary","kind":"number","value":8})).unwrap();
            let imported = d.execute("variable.export", json!({"collections":["Brand"]})).unwrap()["text"].clone();
            d.execute("variable.removeMode", json!({"collection":"Brand","mode":"Dark"})).unwrap();
            d.execute("variable.addMode", json!({"collection":"Brand","name":"Extra"})).unwrap();
            let local = d
                .execute("variable.add", json!({"collection":"Brand","name":"Local Only","kind":"number","values":{"Light":1,"Extra":2}}))
                .unwrap()["id"]
                .clone();
            d.execute("variable.addCollection", json!({"name":"Other"})).unwrap();
            let other = d.execute("variable.add", json!({"collection":"Other","name":"Unrelated","kind":"number","value":1})).unwrap()["id"].clone();
            json!({"imported":imported,"local":local,"other":other})
        });
        let basis = f.basis().await;
        let edit = match change {
            "default value" => ("variable.set", json!({"variable":made["local"],"mode":"Light","value":9})),
            "default mode" => ("variable.moveMode", json!({"collection":"Brand","mode":"Extra","to":0})),
            "new local variable" => ("variable.add", json!({"collection":"Brand","name":"New Local","kind":"number","value":9})),
            "nondefault value" => ("variable.set", json!({"variable":made["local"],"mode":"Extra","value":9})),
            _ => ("variable.set", json!({"variable":made["other"],"value":9})),
        };
        f.colleague(&[edit]);
        let steps = json!([{"command":"variable.import","params":{"variables":made["imported"]}}]);
        refused_to_agent(&f, &basis, steps, &kept("variable.import")).await;
        f.shutdown().await;
    }
}
