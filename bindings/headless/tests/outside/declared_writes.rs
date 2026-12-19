//! Expectations are declared before exercising independent file rewrites.
use super::*;

#[path = "addresses.rs"]
mod addresses;
#[path = "normalisation.rs"]
mod normalisation;

fn rewrite(f: &Fixture, edit: impl FnOnce(&mut DesignDocument) -> Value) -> Value {
    let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
    let out = edit(&mut writer);
    std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    out
}

/// An agent's `command`, closed to agents (decision 2026-12-11), is refused after the colleague's
/// change, interfering or not, naming the kept way; the file is as the colleague left it. What the
/// command rests on is asserted on the editor's path by declarations_independent.rs
/// `every_write_rests_on_what_its_handler_reads`.
async fn refused(f: &Fixture, basis: &Value, command: &str, params: Value) {
    refused_to_agent(f, basis, json!([{"command":command,"params":params}]), &kept(command)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn placing_with_a_tool_is_refused_to_an_agent_after_any_change() {
    // Each row pairs an interfering edit with a spatially unrelated edit; tool.place is the
    // person's, so the agent's call is refused after each.
    for change in ["move", "delete", "cover", "layout", "unrelated-move", "unrelated-field"] {
        let f = Fixture::new(Guard::Premise);
        let basis = f.basis().await;
        match change {
            "move" => f.colleague(&[("transform.move", json!({"ids":[f.destination],"dx":300}))]),
            "delete" => f.colleague(&[("edit.delete", json!({"ids":[f.destination]}))]),
            "cover" => {
                rewrite(&f, |d| {
                    let page = d.inspect().unwrap()["page"].clone();
                    d.execute("frame.add", json!({"parent":page,"x":490,"y":390,"width":120,"height":120})).unwrap()
                });
            }
            "layout" => f.colleague(&[("layout.add", json!({"ids":[f.destination]}))]),
            "unrelated-move" => f.colleague(&[("transform.move", json!({"ids":[f.b],"dx":10}))]),
            _ => f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]),
        }
        refused(&f, &basis, "tool.place", json!({"tool":"rectangle","x":550,"y":450})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn placing_a_frame_with_a_tool_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let child = {
            let doc = DesignDocument::open(FILE, &f.bytes()).unwrap();
            doc.session().doc().unwrap().get(kition_design_doc::NodeId(f.destination)).unwrap().children[0].0
        };
        let basis = f.basis().await;
        let props = if necessary { json!({"x":200}) } else { json!({"opacity":0.5}) };
        f.colleague(&[("node.set", json!({"id":child,"props":props}))]);
        refused(&f, &basis, "tool.place", json!({"tool":"frame","x":550,"y":450})).await;
        if !necessary {
            assert_eq!(f.node(child)["opacity"], 0.5);
        }
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vector_session_is_refused_to_an_agent_and_keeps_a_colleagues_point() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let vector = rewrite(&f, |d| d.execute("node.add", json!({"kind":"vector","parent":f.destination})).unwrap())["id"].clone();
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("vector.edit.begin", json!({"ids":[vector]})), ("vector.edit.pen", json!({"x":510,"y":410}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        // The refused session does not delete the colleague's point (the file is unchanged); the
        // person's session deleting an empty vector: vector_session_writes.rs
        // `leaving_a_vector_edit_deletes_an_empty_edited_vector_and_keeps_a_drawn_one`.
        let steps = json!([
            {"command":"vector.edit.begin","params":{"ids":[vector]}},
            {"command":"vector.edit.end","params":{}}
        ]);
        refused_to_agent(&f, &basis, steps, &kept("vector.edit.begin")).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vector_session_on_a_boolean_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let boolean = rewrite(&f, |d| d.execute("bool.union", json!({"ids":[f.a,f.b]})).unwrap())["id"].clone();
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("node.set", json!({"id":f.a,"props":{"cornerRadius":8}}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.destination,"props":{"opacity":0.5}}))]);
        }
        refused(&f, &basis, "vector.edit.begin", json!({"ids":[boolean]})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_switch_leaving_a_vector_session_is_refused_to_an_agent() {
    for command in ["tool.rectangle", "tool.set", "edit.pickColor"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let vector = rewrite(&f, |d| d.execute("node.add", json!({"kind":"vector","parent":f.destination})).unwrap())["id"].clone();
            let basis = f.basis().await;
            if necessary {
                f.colleague(&[("vector.edit.begin", json!({"ids":[vector]})), ("vector.edit.pen", json!({"x":510,"y":410}))]);
            } else {
                f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
            }
            // The person's tool switch deleting the empty vector: vector_session_writes.rs
            // `tool_switches_declare_vector_cleanup_writes_and_inputs`.
            let params = if command == "tool.set" { json!({"tool":"ellipse"}) } else { json!({}) };
            let steps = json!([
                {"command":"vector.edit.begin","params":{"ids":[vector]}},
                {"command":command,"params":params}
            ]);
            refused_to_agent(&f, &basis, steps, &kept("vector.edit.begin")).await;
            f.shutdown().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_placed_without_place_parameters_is_refused_to_an_agent() {
    let f = Fixture::new(Guard::Premise);
    let frame = rewrite(&f, |d| {
        let view = d.session().ds().unwrap().view.clone();
        let page = d.inspect().unwrap()["page"].clone();
        d.execute("frame.add", json!({"parent":page,"x":view.cx-60.0,"y":view.cy-60.0,"width":120,"height":120})).unwrap()
    })["id"]
        .clone();
    let basis = f.basis().await;
    f.colleague(&[("transform.move", json!({"ids":[frame],"dx":1000}))]);
    // The tool and its default point were session state of the person's editor (decision
    // 2026-12-11): the agent's run is refused at its first step, naming the kept way.
    let steps = json!([
        {"command":"tool.rectangle","params":{}},
        {"command":"tool.place","params":{}}
    ]);
    refused_to_agent(&f, &basis, steps, &kept("tool.rectangle")).await;
    f.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn dev_resource_edits_and_a_document_wide_refit_are_refused_to_an_agent() {
    for family in ["dev-resource", "font-refit"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let text = rewrite(&f, |d| {
                d.execute("devResource.add", json!({"id":f.a,"url":"https://example.test/spec","name":"Before"})).unwrap();
                d.execute("text.add", json!({"parent":f.destination,"text":"Before"})).unwrap()["id"].clone()
            });
            let basis = f.basis().await;
            match (family, necessary) {
                ("dev-resource", true) => f.colleague(&[("devResource.edit", json!({"id":f.a,"index":0,"name":"Colleague"}))]),
                ("font-refit", true) => f.colleague(&[("text.set", json!({"id":text,"characters":"A much longer colleague string"}))]),
                _ => f.colleague(&[("node.set", json!({"id":f.a,"props":{"opacity":0.5}}))]),
            }
            if family == "dev-resource" {
                refused(&f, &basis, "devResource.edit", json!({"id":f.a,"index":0,"name":"Agent"})).await;
            } else {
                refused(&f, &basis, "text.refit", json!({})).await;
            }
            f.shutdown().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn reattaching_a_board_connector_is_refused_to_an_agent() {
    for change in ["fixed-end", "routing", "unrelated"] {
        let f = Fixture::new(Guard::Premise);
        let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
        file.doc.kind = kition_design_doc::FileKind::Board;
        std::fs::write(f.workspace.path().join(FILE), kition_design_format::save_edited(&file).unwrap()).unwrap();
        let connector = rewrite(&f, |d| {
            let ends = if change == "routing" {
                json!({"from":{"x":0,"y":0},"to":{"x":200,"y":0},"label":"Route"})
            } else {
                json!({"from":f.a,"to":f.destination,"label":"Route"})
            };
            d.execute("board.connector", ends).unwrap()
        });
        let basis = f.basis().await;
        match change {
            "fixed-end" => f.colleague(&[("transform.move", json!({"ids":[f.destination],"dx":100}))]),
            "routing" => f.colleague(&[("board.setStyle", json!({"ids":[connector["id"]],"style":"straight"}))]),
            _ => f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]),
        }
        refused(&f, &basis, "board.reattach", json!({"id":connector["label"],"end":"from","target":f.b})).await;
        f.shutdown().await;
    }
}
