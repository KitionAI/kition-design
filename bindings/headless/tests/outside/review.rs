//! Each colleague opens and rewrites the actual file independently.
use super::*;

fn rewrite(f: &Fixture, edit: impl FnOnce(&mut DesignDocument) -> Value) -> Value {
    let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
    let out = edit(&mut writer);
    std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    out
}

async fn outcome(f: &Fixture, basis: &Value, command: &str, params: Value, necessary: bool) {
    let before = f.bytes();
    let answer = f.write(basis, command, params).await;
    assert_eq!(answer["error"]["code"] == "conflict", necessary, "{command}, necessary={necessary}: {answer}");
    if necessary {
        assert_eq!(f.bytes(), before, "refusal must not save");
    } else {
        applied(&answer);
    }
}

/// An agent's `command`, closed to agents (decision 2026-12-11), is refused after the colleague's
/// change, related or not, naming the kept way; the file is as the colleague left it. What the
/// command rests on is asserted on the editor's path by declarations_independent.rs
/// `every_write_rests_on_what_its_handler_reads`.
async fn refused(f: &Fixture, basis: &Value, command: &str, params: Value) {
    refused_to_agent(f, basis, json!([{"command":command,"params":params}]), &kept(command)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn placing_an_instance_at_a_drop_point_is_refused_to_an_agent_after_any_change() {
    for change in ["destination", "source", "unrelated"] {
        let f = Fixture::new(Guard::Premise);
        let child =
            rewrite(&f, |d| d.execute("node.add", json!({"parent":f.component,"kind":"rectangle","width":10,"height":10})).unwrap())["id"].clone();
        let basis = f.basis().await;
        match change {
            "destination" => f.colleague(&[("transform.move", json!({"ids":[f.destination],"dx":300,"dy":0}))]),
            "source" => f.colleague(&[("node.set", json!({"id":child,"props":{"fill":{"rgb": "#00FF00"}}}))]),
            _ => f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]),
        }
        refused(&f, &basis, "instance.place", json!({"component":f.component,"x":520,"y":420})).await;
        f.shutdown().await;
    }
}

fn library(f: &Fixture) -> Value {
    let mut lib = DesignDocument::create("Library.kdesign", 100, 100).unwrap();
    let component = lib.inspect().unwrap()["tree"][0]["id"].clone();
    lib.execute("component.add", json!({"ids":[component]})).unwrap();
    lib.execute("library.publish", json!({})).unwrap();
    let bytes = lib.save_file(None).unwrap();
    std::fs::write(f.workspace.path().join("Library.kdesign"), &bytes).unwrap();
    rewrite(f, |d| {
        d.lend_library("Library.kdesign", Some(&bytes)).unwrap();
        d.execute("library.add", json!({"path":"Library.kdesign"})).unwrap()
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn accepting_updates_of_a_named_link_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let link = library(&f);
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("library.remove", json!({"id":link["id"]}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        refused(&f, &basis, "library.acceptUpdates", json!({"ids":[link["id"]]})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn library_writes_at_a_point_are_refused_to_an_agent() {
    for command in ["library.swapAt", "library.place"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let link = library(&f);
            let basis = f.basis().await;
            let target = if command == "library.swapAt" { f.instance } else { f.destination };
            f.colleague(&[("transform.move", json!({"ids":[if necessary {target} else {f.b}],"dx":100,"dy":0}))]);
            let (x, y) = if command == "library.swapAt" { (210, 30) } else { (520, 420) };
            refused(&f, &basis, command, json!({"library":link["id"],"component":"Frame 1","x":x,"y":y})).await;
            f.shutdown().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn library_place_at_the_view_point_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let link = library(&f);
        let destination = rewrite(&f, |d| {
            let view = d.session().ds().unwrap().view.clone();
            let page = d.inspect().unwrap()["page"].clone();
            d.execute("frame.add", json!({"parent":page,"x":view.cx-50.0,"y":view.cy-50.0,"width":100,"height":100})).unwrap()["id"].clone()
        });
        let basis = f.basis().await;
        f.colleague(&[("transform.move", json!({"ids":[if necessary {destination} else {json!(f.b)}],"dx":300,"dy":0}))]);
        refused(&f, &basis, "library.place", json!({"library":link["id"],"component":"Frame 1"})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn library_point_writes_over_a_local_main_are_refused_to_an_agent() {
    for command in ["library.place", "library.swapAt"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let link = library(&f);
            let local = rewrite(&f, |d| {
                let bytes = std::fs::read(f.workspace.path().join("Library.kdesign")).unwrap();
                d.lend_library("Library.kdesign", Some(&bytes)).unwrap();
                d.execute("library.import", json!({"library":link["id"],"component":"Frame 1"})).unwrap()["component"].clone()
            })
            .as_u64()
            .unwrap();
            let basis = f.basis().await;
            if necessary {
                let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
                file.doc.get_mut(kition_design_doc::NodeId(local)).unwrap().width += 50.0;
                let bytes = kition_design_format::save_edited(&file).unwrap();
                std::fs::write(f.workspace.path().join(FILE), bytes).unwrap();
            } else {
                f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
            }
            let (x, y) = if command == "library.place" { (520, 420) } else { (210, 30) };
            refused(&f, &basis, command, json!({"library":link["id"],"component":"Frame 1","x":x,"y":y})).await;
            f.shutdown().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_expression_interaction_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let ids = rewrite(&f, |d| {
            let c = d.execute("variable.addCollection", json!({"name":"Counts"})).unwrap()["id"].clone();
            let v = d.execute("variable.add", json!({"collection":c,"name":"count","kind":"number","value":1})).unwrap()["id"].clone();
            let dest = d.execute("variable.add", json!({"collection":c,"name":"result","kind":"number","value":0})).unwrap()["id"].clone();
            json!({"collection":c,"variable":v,"dest":dest})
        });
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[
                ("variable.update", json!({"variable":ids["variable"],"name":"away"})),
                ("variable.add", json!({"collection":ids["collection"],"name":"count","kind":"number","value":99})),
            ]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        refused(
            &f,
            &basis,
            "proto.interaction.add",
            json!({"id":f.a,"action":{"kind":"setVariable","variable":ids["dest"],"expression":"count + 1"}}),
        )
        .await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn adding_a_prototype_condition_block_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let variable = rewrite(&f, |d| {
            let c = d.execute("variable.addCollection", json!({"name":"Counts"})).unwrap()["id"].clone();
            let v = d.execute("variable.add", json!({"collection":c,"name":"count","kind":"number","value":1})).unwrap()["id"].clone();
            d.execute("proto.interaction.add", json!({"id":f.a,"action":{"kind":"conditional","blocks":[{"expression":"count == 1","actions":[]}]}}))
                .unwrap();
            v
        });
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("variable.set", json!({"variable":variable,"value":2}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        refused(&f, &basis, "proto.conditional.addBlock", json!({"id":f.a,"index":0,"path":[0]})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn binding_to_an_alias_variable_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let variables = rewrite(&f, |d| {
            let c = d.execute("variable.addCollection", json!({"name":"Numbers"})).unwrap()["id"].clone();
            let base = d.execute("variable.add", json!({"collection":c,"name":"Base","kind":"number","value":0.5})).unwrap()["id"].clone();
            let alias =
                d.execute("variable.add", json!({"collection":c,"name":"Alias","kind":"number","value":{"alias":base}})).unwrap()["id"].clone();
            json!({"base":base,"alias":alias})
        });
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("variable.set", json!({"variable":variables["base"],"value":0.8}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        refused(&f, &basis, "variable.bind", json!({"ids":[f.a],"variable":variables["alias"],"field":"opacity"})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
/// A property's default and an instance's stored defaults are premises of the kept writes; editing
/// a property and setting an instance's properties are the person's (decision 2026-12-11) and are
/// refused to an agent after each change.
async fn component_property_references_are_premises_and_closed_property_writes_are_refused() {
    for form in ["default", "preferred", "definition", "property", "stored-default"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let other = rewrite(&f, |d| {
                let c = d.execute("frame.add", json!({"x":900,"width":30,"height":30})).unwrap()["id"].clone();
                d.execute("component.add", json!({"ids":[c]})).unwrap();
                d.execute("component.addProperty", json!({"id":f.component,"name":"Swap","kind":"instanceSwap","default":c})).unwrap();
                c
            });
            let basis = f.basis().await;
            if necessary {
                match form {
                    "definition" => f.colleague(&[("component.editProperty", json!({"id":f.component,"name":"Swap","default":f.component}))]),
                    _ => f.colleague(&[("edit.delete", json!({"ids":[other]}))]),
                }
            } else {
                f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
            }
            let (command, params) = match form {
                "default" => {
                    ("component.addProperty", json!({"id":f.component,"name":"New","kind":"instanceSwap","default":shape(other.as_u64().unwrap())}))
                }
                "preferred" => ("component.editProperty", json!({"id":f.component,"name":"Swap","preferred":[other.to_string()]})),
                "definition" => ("instance.setProperties", json!({"ids":[f.instance],"properties":{"Swap":f.component}})),
                "stored-default" => ("instance.add", json!({"component":f.component,"parent":f.frame,"frame":{"x":300,"y":20}})),
                _ => ("instance.setProperties", json!({"ids":[f.instance],"properties":{"Swap":other}})),
            };
            if matches!(form, "default" | "stored-default") {
                outcome(&f, &basis, command, params, necessary).await;
            } else {
                refused(&f, &basis, command, params).await;
            }
            f.shutdown().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
/// Duplicating a page holds the descendants it copies; bold on a frame, auto layout, flattening
/// and publishing are the person's (decision 2026-12-11; an agent styles text with text.style and
/// sets a layout with node.set) and are refused to an agent after each change.
async fn traversing_writes_hold_the_descendants_they_consume_and_closed_ones_are_refused() {
    let mut failures = Vec::new();
    for family in ["text", "layout", "flatten", "page", "publish"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let text = rewrite(&f, |d| d.execute("text.add", json!({"parent":f.frame,"text":"Original","x":0,"y":100})).unwrap())["id"].clone();
            let page = DesignDocument::open(FILE, &f.bytes()).unwrap().inspect().unwrap()["page"].clone();
            let basis = f.basis().await;
            if necessary {
                if family == "publish" {
                    f.colleague(&[("object.rename", json!({"ids":[f.component],"name":"Colleague"}))]);
                } else {
                    f.colleague(&[("text.set", json!({"id":text,"characters":"Colleague"}))]);
                }
            } else {
                if family == "publish" {
                    f.colleague(&[("node.set", json!({"id":f.destination,"props":{"opacity":0.5}}))]);
                } else {
                    f.colleague(&[("style.set", json!({"style":f.style,"description":"Colleague"}))]);
                }
            }
            let (command, params) = match family {
                "text" => ("format.bold", json!({"ids":[f.frame]})),
                "layout" => ("layout.add", json!({"ids":[f.frame],"direction":"horizontal"})),
                "flatten" => ("vector.flatten", json!({"ids":[f.frame]})),
                "page" => ("page.duplicate", json!({"id":page})),
                _ => ("library.publish", json!({})),
            };
            if family != "page" {
                refused(&f, &basis, command, params).await;
                f.shutdown().await;
                continue;
            }
            let answer = f.write(&basis, command, params).await;
            if (answer["error"]["code"] == "conflict") != necessary || (!necessary && answer.get("error").is_some()) {
                failures.push(format!("{family}, necessary={necessary}: {answer}"));
            }
            f.shutdown().await;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn resizing_a_plain_frame_holds_its_constrained_children() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        f.colleague(&[("node.set", json!({"id":f.a,"props":{"constraints":{"horizontal":"right"}}}))]);
        let basis = f.basis().await;
        f.colleague(&[("node.set", json!({"id":if necessary {f.a} else {f.destination},"props":{"x":35}}))]);
        outcome(&f, &basis, "node.set", json!({"ids":[f.frame],"props":{"frame":{"width":900}}}), necessary).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn comment_reply_indexes_hold_the_message_and_order() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        // The first reply, named by its id as comment.list gives it.
        let made = rewrite(&f, |d| {
            let id = d.execute("comment.add", json!({"anchor":{"ids":[],"point":{"x":10,"y":10}},"body":"Thread"})).unwrap()["id"].clone();
            let replies: Vec<Value> = ["First", "Second"]
                .into_iter()
                .map(|text| d.execute("comment.reply", json!({"id":id,"body":text})).unwrap()["comment"].clone())
                .collect();
            json!([id, replies[0]])
        });
        let (thread, first) = (made[0].clone(), made[1].clone());
        // The reply as comment.list names it.
        let comment = format!("comment:{}", first.as_u64().map_or_else(|| first.as_str().unwrap().to_owned(), |n| n.to_string()));
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("comment.delete", json!({"id":thread,"comment":first}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        outcome(&f, &basis, "comment.edit", json!({"id":comment,"body":"Agent"}), necessary).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn editing_an_annotation_category_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let category =
            rewrite(&f, |d| d.execute("annotation.addCategory", json!({"name":"Review","color":{"rgb": "#FF0000"}})).unwrap())["id"].clone();
        let other = rewrite(&f, |d| d.execute("annotation.addCategory", json!({"name":"Other","color":{"rgb": "#00FF00"}})).unwrap())["id"].clone();
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("annotation.editCategory", json!({"id":category,"name":"Colleague"}))]);
        } else {
            f.colleague(&[("annotation.editCategory", json!({"id":other,"name":"Unrelated"}))]);
        }
        refused(&f, &basis, "annotation.editCategory", json!({"id":category,"name":"Agent"})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
/// Layout and search dependencies are held by the kept writes (node.set's `layout`, edit.replace
/// in the frame's ids); editing a component property and bold on a frame are the person's
/// (decision 2026-12-11) and are refused to an agent after each change.
async fn normalization_search_and_layout_dependencies_are_held_and_closed_ones_are_refused() {
    let mut failures = Vec::new();
    for family in ["component-users", "layout-props", "search", "text-membership"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let text = rewrite(&f, |d| {
                d.execute("component.addProperty", json!({"id":f.component,"name":"Label","kind":"text","default":"Original"})).unwrap();
                d.execute("node.set", json!({"id":f.frame,"props":{"layout":"horizontal"}})).unwrap();
                if family == "layout-props" {
                    d.execute("node.set", json!({"id":f.frame,"props":{"sizingH":"fixed","sizingV":"fixed","width":800,"height":600}})).unwrap();
                }
                d.execute("text.add", json!({"parent":f.frame,"text":"Original"})).unwrap()["id"].clone()
            });
            let basis = f.basis().await;
            if necessary {
                match family {
                    "component-users" => f.colleague(&[("instance.setProperties", json!({"ids":[f.instance],"properties":{"Label":"Colleague"}}))]),
                    "layout-props" => f.colleague(&[("node.set", json!({"id":f.a,"props":{"width":100}}))]),
                    "text-membership" => f.colleague(&[("text.add", json!({"parent":f.frame,"text":"New"}))]),
                    _ => f.colleague(&[("text.set", json!({"id":text,"characters":"Colleague Original"}))]),
                }
            } else {
                f.colleague(&[("style.set", json!({"style":f.style,"description":"Unrelated"}))]);
            }
            let (command, params) = match family {
                "component-users" => ("component.editProperty", json!({"id":f.component,"name":"Label","newName":"Title"})),
                "layout-props" => ("node.set", json!({"ids":[f.frame],"props":{"layout":{"gap":30}}})),
                "text-membership" => ("format.bold", json!({"ids":[f.frame]})),
                _ => ("edit.replace", json!({"ids":[f.frame],"text":"Original","replacement":"Agent"})),
            };
            if matches!(family, "component-users" | "text-membership") {
                refused(&f, &basis, command, params).await;
                f.shutdown().await;
                continue;
            }
            let answer = f.write(&basis, command, params).await;
            if (answer["error"]["code"] == "conflict") != necessary || (!necessary && answer.get("error").is_some()) {
                failures.push(format!("{family}, necessary={necessary}: {answer}"));
            }
            f.shutdown().await;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
/// A frame's size set by node.set holds its children; the variable, style-folder and interaction
/// writes are the person's (decision 2026-12-11) and are refused to an agent after each change.
async fn stored_resources_and_nested_setters_are_refused_and_a_frames_size_holds_its_children() {
    let mut failures = Vec::new();
    // (No "history" family: saved versions are a session's, never in the file a colleague writes.)
    for family in ["mode-copy", "default-mode", "style-name", "folder", "nested-action", "new-child"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            let setup = rewrite(&f, |d| {
                let c = d.execute("variable.addCollection", json!({"name":"Counts","modes":["Day","Night"]})).unwrap()["id"].clone();
                let v = d.execute("variable.add", json!({"collection":c,"name":"count","kind":"number","value":1})).unwrap()["id"].clone();
                let dest = d.execute("variable.add", json!({"collection":c,"name":"result","kind":"number","value":0})).unwrap()["id"].clone();
                d.execute("style.set", json!({"style":f.style,"name":"Folder/Accent"})).unwrap();
                json!({"collection":c,"variable":v,"dest":dest})
            });
            let basis = f.basis().await;
            if necessary {
                match family {
                    "mode-copy" => f.colleague(&[("variable.set", json!({"variable":setup["variable"],"value":9}))]),
                    "default-mode" => f.colleague(&[("variable.moveMode", json!({"collection":setup["collection"],"mode":"Night","to":0}))]),
                    "style-name" | "folder" => f.colleague(&[
                        ("style.set", json!({"style":f.style,"name":"Away"})),
                        ("style.add", json!({"kind":"paint","name":"Folder/Accent","value":[{"rgb": "#00FF00"}]})),
                    ]),
                    "nested-action" => f.colleague(&[
                        ("variable.update", json!({"variable":setup["variable"],"name":"away"})),
                        ("variable.add", json!({"collection":setup["collection"],"name":"count","kind":"number","value":9})),
                    ]),
                    _ => f.colleague(&[("node.add", json!({"parent":f.frame,"kind":"rectangle","width":10,"height":10}))]),
                }
            } else {
                f.colleague(&[("node.set", json!({"id":f.destination,"props":{"opacity":0.5}}))]);
            }
            let (command, params) = match family {
                "mode-copy" => ("variable.addMode", json!({"collection":setup["collection"],"name":"Copy"})),
                "default-mode" => ("variable.set", json!({"variable":setup["variable"],"value":3})),
                "style-name" => ("style.move", json!({"styles":["Folder/Accent"],"folder":"Moved"})),
                "folder" => ("style.renameFolder", json!({"folder":"Folder","name":"Moved"})),
                "nested-action" => (
                    "node.set",
                    json!({"ids":[f.a],"props":{"interactions":[{"trigger":{"kind":"onClick"},"actions":[{"kind":"setVariable","variable":setup["dest"],"value":0,"expr":{"kind":"value","value":{"kind":"alias","variable":"count"}}}]}]}}),
                ),
                _ => ("node.set", json!({"ids":[f.frame],"props":{"frame":{"width":900}}})),
            };
            if family == "nested-action" {
                // Interactions are no member of node.set's props for an agent.
                refused_to_agent(&f, &basis, json!([{"command":command,"params":params}]), "`props.interactions` is not a field of `props`").await;
                f.shutdown().await;
                continue;
            }
            if family != "new-child" {
                refused(&f, &basis, command, params).await;
                f.shutdown().await;
                continue;
            }
            let answer = f.write(&basis, command, params).await;
            if (answer["error"]["code"] == "conflict") != necessary || (!necessary && answer.get("error").is_some()) {
                failures.push(format!("{family}, necessary={necessary}: {answer}"));
            }
            f.shutdown().await;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn legacy_numeric_thread_and_node_ids_do_not_share_a_guard_identity() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        rewrite(&f, |d| d.execute("comment.add", json!({"body":"Original","anchor":{"ids":[],"point":{"x":10,"y":10}}})).unwrap());
        let opened = DesignDocument::open(FILE, &f.bytes()).unwrap();
        let mut legacy = opened.session().doc().unwrap().clone();
        legacy.comments[0].id = f.a;
        let bytes = kition_design_format::save_bytes(&legacy).unwrap();
        std::fs::write(f.workspace.path().join(FILE), bytes).unwrap();
        let thread = DesignDocument::open(FILE, &f.bytes()).unwrap().session().doc().unwrap().comments[0].id;
        // The thread's first comment as comment.list names it.
        let first = {
            let doc = DesignDocument::open(FILE, &f.bytes()).unwrap();
            let thread = &doc.session().doc().unwrap().comments[0];
            let own = thread.messages().next().map_or(0, |m| m.id);
            format!("comment:{}", if own == 0 { thread.id } else { own })
        };
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("comment.edit", json!({"id":thread,"body":"Colleague"}))]);
        } else {
            f.colleague(&[("node.set", json!({"id":f.a,"props":{"opacity":0.5}}))]);
        }
        outcome(&f, &basis, "comment.edit", json!({"id":first,"body":"Agent"}), necessary).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn image_presets_and_annotation_categories_by_name_are_refused_to_an_agent() {
    // Adjusting an image by preset name and annotating are the person's (decision 2026-12-11).
    for family in ["preset", "category"] {
        for necessary in [true, false] {
            let f = Fixture::new(Guard::Premise);
            rewrite(&f, |d| {
                d.execute("fill.add", json!({"ids":[f.a],"paint":{"kind":"image","image":"synthetic"}})).unwrap();
                d.execute("image.savePreset", json!({"name":"Review","filters":{"contrast":0.2}})).unwrap();
                d.execute("annotation.addCategory", json!({"name":"Review","color":{"rgb": "#FF0000"}})).unwrap()
            });
            let basis = f.basis().await;
            if necessary {
                if family == "preset" {
                    f.colleague(&[("image.savePreset", json!({"name":"Review","filters":{"contrast":0.8}}))]);
                } else {
                    f.colleague(&[
                        ("annotation.editCategory", json!({"id":"Review","name":"Away"})),
                        ("annotation.addCategory", json!({"name":"Review"})),
                    ]);
                }
            } else {
                f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
            }
            let (command, params) = if family == "preset" {
                ("image.adjust", json!({"ids":[f.a],"preset":"Review"}))
            } else {
                ("annotation.add", json!({"id":f.a,"label":"Agent","category":"Review"}))
            };
            refused(&f, &basis, command, params).await;
            f.shutdown().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn page_move_holds_the_destination_window() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let pages = rewrite(&f, |d| {
            let first = d.inspect().unwrap()["page"].clone();
            d.execute("page.add", json!({"name":"Second"})).unwrap();
            let third = d.execute("page.add", json!({"name":"Third"})).unwrap()["id"].clone();
            json!({"first":first,"third":third})
        });
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("page.move", json!({"id":pages["third"],"index":1}))]);
        } else {
            f.colleague(&[("style.set", json!({"style":f.style,"description":"Unrelated"}))]);
        }
        // `First` between `Second` and `Third`.
        outcome(&f, &basis, "page.move", json!({"id":pages["first"],"before":pages["third"]}), necessary).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pinned_sdk_root_position_hold_also_conflicts_with_parent_size() {
    let f = Fixture::new(Guard::Premise);
    let basis = f.basis().await;
    f.colleague(&[("node.set", json!({"id":f.frame,"props":{"width":900}}))]);
    // The pinned SDK's Need::position matches exact paths or their root only. Keeping the
    // required parent transform held means using `frame`, which also holds its width.
    let answer = f.write(&basis, "node.transform", json!({"ids":[f.a],"dx":5,"dy":0})).await;
    assert_eq!(answer["error"]["code"], "conflict", "SDK position limitation changed: {answer}");
    println!("SDK POSITION REPRO parent width alone refuses child move: {}", answer["conflicts"]);
    f.shutdown().await;
}

/// The saved version a checkpoint of the file would carry: the file's content (a KDM content
/// opens as a snapshot), base64.
fn file_version(f: &Fixture) -> String {
    let file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
    let content = &file.kdm_state.iter().find(|(name, _)| name == kition_design_kdm::file::CONTENT).unwrap().1;
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, content)
}

// A restore names its version by the snapshot its checkpoint carries (which never changes), never
// a label, and writes the whole design: the version's content is what it holds, so a colleague's
// change of a layer it replaces refuses it, and a conversation beside it (kept by the restore)
// does not.
#[tokio::test(flavor = "multi_thread")]
/// Restoring a version is the person's (decision 2026-12-11; what a restore writes:
/// version_tests.rs `restore_takes_the_content_at_a_version_as_one_undo_step`): refused to an
/// agent after each change, and the colleague's content stays.
async fn restoring_a_version_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        rewrite(&f, |d| d.execute("object.rename", json!({"ids":[f.a],"name":"Original"})).unwrap());
        let version = file_version(&f);
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("object.rename", json!({"ids":[f.a],"name":"Replaced snapshot"}))]);
        } else {
            f.colleague(&[("comment.add", json!({"body":"Unrelated conversation","anchor":{"ids":[],"point":{"x":1,"y":1}}}))]);
        }
        refused(&f, &basis, "version.restore", json!({"snapshot":version})).await;
        let name = if necessary { "Replaced snapshot" } else { "Original" };
        assert_eq!(f.node(f.a)["name"], name, "the file holds the colleague's content");
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn restoring_a_version_after_a_style_change_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let version = file_version(&f);
        let basis = f.basis().await;
        if necessary {
            f.colleague(&[("style.set", json!({"style":f.style,"description":"Colleague"}))]);
        } else {
            f.colleague(&[("comment.add", json!({"body":"Unrelated conversation","anchor":{"ids":[],"point":{"x":1,"y":1}}}))]);
        }
        refused(&f, &basis, "version.restore", json!({"snapshot":version})).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn publishing_over_a_previous_snapshot_is_refused_to_an_agent() {
    for necessary in [true, false] {
        let f = Fixture::new(Guard::Premise);
        rewrite(&f, |d| {
            d.execute("library.publish", json!({})).unwrap();
            d.execute("object.rename", json!({"ids":[f.component],"name":"Pending publication"})).unwrap()
        });
        let basis = f.basis().await;
        if necessary {
            let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
            let publication = std::sync::Arc::make_mut(file.doc.published.as_mut().unwrap());
            let snapshot = std::sync::Arc::make_mut(&mut publication.doc);
            snapshot.styles.iter_mut().find(|s| json!(s.id) == f.style).unwrap().name = "Replaced snapshot".into();
            let bytes = kition_design_format::save_edited(&file).unwrap();
            std::fs::write(f.workspace.path().join(FILE), bytes).unwrap();
        } else {
            f.colleague(&[("node.set", json!({"id":f.b,"props":{"opacity":0.5}}))]);
        }
        refused(&f, &basis, "library.publish", json!({})).await;
        f.shutdown().await;
    }
}
