//! Independent writers save between observation and guarded mutation.
use super::*;

fn rewrite(f: &Fixture, edit: impl FnOnce(&mut DesignDocument) -> Value) -> Value {
    let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
    let out = edit(&mut writer);
    std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    out
}

fn library(f: &Fixture, path: &str) -> Value {
    let mut lib = DesignDocument::create(path, 100, 100).unwrap();
    let main = lib.inspect().unwrap()["tree"][0]["id"].clone();
    lib.execute("component.add", json!({"ids":[main]})).unwrap();
    lib.execute("node.add", json!({"kind":"rectangle","parent":main,"width":10,"height":10})).unwrap();
    lib.execute("library.publish", json!({})).unwrap();
    let bytes = lib.save_file(None).unwrap();
    std::fs::write(f.workspace.path().join(path), &bytes).unwrap();
    rewrite(f, |d| {
        d.lend_library(path, Some(&bytes)).unwrap();
        let link = d.execute("library.add", json!({"path":path})).unwrap()["id"].clone();
        let local = d.execute("library.import", json!({"library":link,"component":"Frame 1"})).unwrap()["component"].clone();
        let instance = d.execute("instance.add", json!({"component":local,"parent":f.frame})).unwrap()["id"].clone();
        json!({"link":link,"main":local,"instance":instance})
    })
}

fn update_library(f: &Fixture, path: &str) {
    let bytes = std::fs::read(f.workspace.path().join(path)).unwrap();
    let mut lib = DesignDocument::open(path, &bytes).unwrap();
    let main = lib.inspect().unwrap()["tree"][0]["id"].clone();
    lib.execute("node.set", json!({"id":main,"props":{"width":120}})).unwrap();
    lib.execute("library.publish", json!({})).unwrap();
    std::fs::write(f.workspace.path().join(path), lib.save_file(None).unwrap()).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn library_refresh_swap_and_prune_are_refused_to_an_agent() {
    // Library links are the person's (decision 2026-12-11): after each change, related or not,
    // the agent's library write is refused naming the kept way.
    for change in ["main", "user", "prune", "swap", "unrelated", "prune-unrelated", "swap-unrelated"] {
        let f = Fixture::new(Guard::Premise);
        let lib = library(&f, "Library.kdesign");
        let other = library(&f, "Other.kdesign");
        update_library(&f, "Library.kdesign");
        let basis = f.basis().await;
        match change {
            "main" => {
                let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
                file.doc.get_mut(kition_design_doc::NodeId(lib["main"].as_u64().unwrap())).unwrap().width += 50.0;
                let bytes = kition_design_format::save_edited(&file).unwrap();
                std::fs::write(f.workspace.path().join(FILE), bytes).unwrap();
            }
            "user" | "swap" => f.colleague(&[("node.set", json!({"id":lib["instance"],"props":{"width":130}}))]),
            "prune" => f.colleague(&[("edit.delete", json!({"ids":[lib["instance"]]}))]),
            _ => f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]),
        }
        let (cmd, params) = match change {
            "swap" | "swap-unrelated" => ("library.swap", json!({"from":lib["link"],"to":other["link"]})),
            "prune" | "prune-unrelated" => ("library.remove", json!({"id":lib["link"]})),
            _ => ("library.acceptUpdates", json!({"ids":[lib["link"]]})),
        };
        refused_to_agent(&f, &basis, json!([{"command":cmd,"params":params}]), &kept(cmd)).await;
        f.shutdown().await;
    }
}

fn board_file(f: &Fixture) {
    let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
    file.doc.kind = kition_design_doc::FileKind::Board;
    let bytes = kition_design_format::save_edited(&file).unwrap();
    std::fs::write(f.workspace.path().join(FILE), bytes).unwrap();
}

// Item 3: handlers that read beyond the objects they name. Each family is the person's (decision
// 2026-12-11): after the colleague's change of what the handler reads, or an unrelated one, the
// agent's write is refused naming the kept way. What each rests on is asserted on the editor's
// path by declarations_independent.rs `every_write_rests_on_what_its_handler_reads`.
#[tokio::test(flavor = "multi_thread")]
async fn audited_families_are_refused_to_an_agent() {
    let cases =
        ["data.fill", "variable.import", "dev.resolveChange", "devStatus", "codeConnect.set", "board.tableEdit", "board.vote", "shapeBuilder.merge"];
    for case in cases {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let d: Vec<u64> = {
                let doc = DesignDocument::open(FILE, &f.bytes()).unwrap();
                doc.session().doc().unwrap().get(kition_design_doc::NodeId(f.destination)).unwrap().children.iter().map(|c| c.0).collect()
            };
            if matches!(case, "board.tableEdit" | "board.vote") {
                board_file(&f);
            }
            let setup = rewrite(&f, |doc| match case {
                "variable.import" => {
                    doc.execute("variable.addCollection", json!({"name":"Brand"})).unwrap();
                    doc.execute("variable.add", json!({"collection":"Brand","name":"Primary","kind":"color","value":{"rgb": "#FF0000"}})).unwrap();
                    let exported = doc.execute("variable.export", json!({})).unwrap();
                    json!({"export":exported})
                }
                "dev.resolveChange" => {
                    doc.execute("node.set", json!({"id":f.frame,"props":{"devStatus":"readyForDev"}})).unwrap();
                    doc.execute("node.set", json!({"id":f.a,"props":{"opacity":0.3}})).unwrap();
                    json!({})
                }
                "board.tableEdit" => doc.execute("board.table", json!({"cells":[["a","b"],["c","d"]],"x":0,"y":0})).unwrap(),
                "board.vote" => {
                    doc.execute("board.vote", json!({"action":"start"})).unwrap();
                    json!({})
                }
                "shapeBuilder.merge" => doc.execute("shapeBuilder.regions", json!({"ids":[d[0],d[1]]})).unwrap(),
                _ => json!({}),
            });
            let basis = f.basis().await;
            let unrelated = ("node.set", json!({"id":f.destination,"props":{"opacity":0.5}}));
            let (command, params, change): (&str, Value, Vec<(&str, Value)>) = match case {
                "data.fill" => (
                    "data.fill",
                    json!({"id":f.frame,"rows":[{"A":{"fill":{"rgb": "#00FF00"}}}]}),
                    vec![("object.rename", json!({"ids":[f.a],"name":"Z"}))],
                ),
                "variable.import" => (
                    "variable.import",
                    json!({"variables":setup["export"]["text"].as_str().map(|t| json!(t)).unwrap_or(setup["export"].clone())}),
                    vec![("variable.renameCollection", json!({"collection":"Brand","name":"Old"}))],
                ),
                "dev.resolveChange" => ("dev.resolveChange", json!({"ids":[f.frame]}), vec![("node.set", json!({"id":f.b,"props":{"opacity":0.4}}))]),
                "devStatus" => (
                    "node.set",
                    json!({"ids":[f.frame],"props":{"devStatus":"readyForDev"}}),
                    vec![("node.set", json!({"id":f.b,"props":{"opacity":0.4}}))],
                ),
                "codeConnect.set" => (
                    "codeConnect.set",
                    json!({"id":f.instance,"template":"<Source />"}),
                    vec![("codeConnect.set", json!({"id":f.component,"name":"Colleague","importPath":"./colleague"}))],
                ),
                "board.tableEdit" => (
                    "board.tableEdit",
                    json!({"id":setup["id"],"action":"removeColumn","index":1}),
                    // The indexed column changes when the preceding one is removed.
                    vec![("board.tableEdit", json!({"id":setup["id"],"action":"removeColumn","index":0}))],
                ),
                "board.vote" => (
                    "board.vote",
                    json!({"action":"end"}),
                    vec![("board.vote", json!({"action":"end"})), ("board.vote", json!({"action":"start","votes":5}))],
                ),
                _ => (
                    "shapeBuilder.merge",
                    json!({"ids":[d[0],d[1]],"points":[setup["regions"][0]["point"].clone()]}),
                    // D1 now lies where D0 was observed: the same page point picks another shape.
                    vec![("transform.move", json!({"ids":[f.destination],"dx":-20,"dy":0}))],
                ),
            };
            if necessary {
                f.colleague(&change);
            } else {
                f.colleague(&[unrelated]);
            }
            let named = if command == "node.set" { DEV_STATUS_REFUSED.to_owned() } else { kept(command) };
            refused_to_agent(&f, &basis, json!([{"command":command,"params":params}]), &named).await;
            f.shutdown().await;
        }
    }
}

/// What an agent's node.set with `devStatus`, a member node.set does not take, is refused with.
const DEV_STATUS_REFUSED: &str = "devStatus";

fn changed(answer: &Value) -> Vec<Value> {
    answer["changes"]["changed"].as_array().into_iter().flatten().map(|c| c["id"].clone()).collect()
}

// Item 4: a write the engine propagates lands on what the agent observed. Propagation sources
// it reads are held; the propagated targets are consequences named in the receipt. Setting a
// style's or a variable's value is the person's (decision 2026-12-11): those two families assert
// the agent's refusal after each change; the other three keep every expectation.
#[tokio::test(flavor = "multi_thread")]
async fn propagated_writes_hold_sources_and_report_targets_and_resource_setters_are_refused() {
    let mut failures = Vec::new();
    for family in ["style", "variable", "component", "autoLayout", "constraints"] {
        for colleague in ["source", "consequence", "unrelated"] {
            let f = Fixture::new(Guard::Premise);
            let setup = rewrite(&f, |d| match family {
                "style" => {
                    d.execute("style.apply", json!({"ids":[f.a],"style":f.style})).unwrap();
                    json!({})
                }
                "variable" => {
                    d.execute("variable.addCollection", json!({"name":"Tokens"})).unwrap();
                    let v = d
                        .execute("variable.add", json!({"collection":"Tokens","name":"Brand","kind":"color","value":{"rgb": "#FF0000"}}))
                        .unwrap()["id"]
                        .clone();
                    d.execute("variable.bind", json!({"ids":[f.a],"field":"fill","variable":v})).unwrap();
                    json!({"variable":v})
                }
                "component" => {
                    let child = d
                        .execute("node.add", json!({"kind":"rectangle","parent":f.component,"name":"Inner","x":5,"y":5,"width":10,"height":10}))
                        .unwrap()["id"]
                        .clone();
                    json!({"child":child})
                }
                "autoLayout" => {
                    d.execute("layout.add", json!({"ids":[f.destination],"direction":"horizontal"})).unwrap();
                    json!({})
                }
                _ => {
                    d.execute("node.set", json!({"id":f.a,"props":{"constraints":{"horizontal":"scale"}}})).unwrap();
                    json!({})
                }
            });
            let doc = DesignDocument::open(FILE, &f.bytes()).unwrap();
            let kids =
                |id: u64| doc.session().doc().unwrap().get(kition_design_doc::NodeId(id)).unwrap().children.iter().map(|c| c.0).collect::<Vec<_>>();
            let copy = if family == "component" { kids(f.instance).first().copied() } else { None };
            let d = kids(f.destination);
            let basis = f.basis().await;
            // (agent write, the source change that must refuse, the consequence change that must not, ids the receipt must name)
            let (command, params, source, consequence, expect) = match family {
                "style" => (
                    "style.set",
                    json!({"style":f.style,"value":[{"rgb": "#0000FF"}]}),
                    ("style.set", json!({"style":f.style,"value":[{"rgb": "#00FF00"}]})),
                    ("node.set", json!({"id":f.a,"props":{"name":"Renamed"}})),
                    vec![json!(f.a)],
                ),
                "variable" => (
                    "variable.set",
                    json!({"variable":setup["variable"],"value":{"rgb": "#0000FF"}}),
                    ("variable.set", json!({"variable":setup["variable"],"value":{"rgb": "#00FF00"}})),
                    ("node.set", json!({"id":f.a,"props":{"name":"Renamed"}})),
                    vec![json!(f.a)],
                ),
                "component" => (
                    "node.set",
                    json!({"ids":[setup["child"]],"props":{"opacity":0.5}}),
                    ("node.set", json!({"id":setup["child"],"props":{"opacity":0.25}})),
                    ("node.set", json!({"id":f.instance,"props":{"name":"Renamed"}})),
                    vec![json!(shape(copy.unwrap()))],
                ),
                "autoLayout" => (
                    "node.set",
                    json!({"ids":[d[0]],"props":{"frame":{"width":30}}}),
                    ("node.set", json!({"id":f.destination,"props":{"itemSpacing":7}})),
                    ("node.set", json!({"id":d[2],"props":{"name":"Renamed"}})),
                    vec![json!(shape(d[1])), json!(shape(d[2]))],
                ),
                _ => (
                    "node.set",
                    json!({"ids":[f.frame],"props":{"frame":{"width":1600}}}),
                    ("node.set", json!({"id":f.a,"props":{"constraints":{"horizontal":"left"}}})),
                    ("node.set", json!({"id":f.a,"props":{"name":"Renamed"}})),
                    vec![json!(shape(f.a))],
                ),
            };
            let necessary = colleague == "source";
            let change = match colleague {
                "source" => source,
                "consequence" => consequence,
                _ => ("node.set", json!({"id":f.b,"props":{"opacity":0.5}})),
            };
            f.colleague(&[(change.0, change.1)]);
            if matches!(family, "style" | "variable") {
                refused_to_agent(&f, &basis, json!([{"command":command,"params":params}]), &kept(command)).await;
                f.shutdown().await;
                continue;
            }
            let before = f.bytes();
            let answer = f.write(&basis, command, params).await;
            let refused = answer["error"]["code"] == "conflict";
            if refused != necessary {
                failures.push(format!("{family}/{colleague}: refused={refused}: {answer}"));
            } else if refused {
                if f.bytes() != before {
                    failures.push(format!("{family}/{colleague}: a refusal saved"));
                }
            } else if answer.get("error").is_some() {
                failures.push(format!("{family}/{colleague}: {answer}"));
            } else {
                let named = changed(&answer);
                let missing: Vec<_> = expect.iter().filter(|id| !named.contains(id)).collect();
                if !missing.is_empty() {
                    failures.push(format!("{family}/{colleague}: receipt misses propagated {missing:?}: {}", answer["changes"]));
                }
            }
            f.shutdown().await;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// A linked library file is outside the document's revision: when only the library changed
// between observation and write, the guard has no change set to answer. Accepting a library's
// updates is the person's (decision 2026-12-11), so an agent cannot meet this: its call is
// refused naming the kept way, and the file is as it was.
#[tokio::test(flavor = "multi_thread")]
async fn accepting_updates_after_a_library_only_change_is_refused_to_an_agent() {
    let f = Fixture::new(Guard::Premise);
    let lib = library(&f, "Library.kdesign");
    let basis = f.basis().await;
    update_library(&f, "Library.kdesign");
    let steps = json!([{"command":"library.acceptUpdates","params":{"ids":[lib["link"]]}}]);
    refused_to_agent(&f, &basis, steps, &kept("library.acceptUpdates")).await;
    f.shutdown().await;
}
