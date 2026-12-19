//! Independent file rewrites of omitted handler inputs.
use super::*;

fn prepare(f: &Fixture, edit: impl FnOnce(&mut DesignDocument) -> Value) -> Value {
    let mut writer = DesignDocument::open(FILE, &f.bytes()).unwrap();
    let value = edit(&mut writer);
    std::fs::write(f.workspace.path().join(FILE), writer.save_file(None).unwrap()).unwrap();
    value
}

#[tokio::test(flavor = "multi_thread")]
async fn review_grouping_holds_the_kind_used_to_reject_sections() {
    let f = Fixture::new(Guard::Premise);
    let other = prepare(&f, |d| {
        let page = d.inspect().unwrap()["page"].clone();
        d.execute("shape.rectangle", json!({"parent":page,"x":900,"y":600,"width":20,"height":20})).unwrap()["id"].clone()
    });
    let basis = f.basis().await;
    f.colleague(&[("object.convertToSection", json!({"ids":[f.destination]}))]);
    let before = f.bytes();
    let answer = f.write(&basis, "arrange.group", json!({"ids":[f.destination,other]})).await;
    assert_eq!(answer["error"]["code"], "conflict", "grouping tests whether a target is a section: {}", answer["error"]);
    assert_eq!(f.bytes(), before);
    f.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn review_board_commands_are_refused_to_an_agent_after_the_file_kind_changed() {
    // Board items and the tools are the person's (decision 2026-12-11): the agent's run is
    // refused at its first step, naming the kept way.
    for command in ["board.label", "tool.stamp"] {
        let f = Fixture::new(Guard::Premise);
        let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
        file.doc.kind = kition_design_doc::FileKind::Board;
        std::fs::write(f.workspace.path().join(FILE), kition_design_format::save_edited(&file).unwrap()).unwrap();
        let made = prepare(&f, |d| d.execute("board.connector", json!({"from":{"x":0,"y":0},"to":{"x":100,"y":0},"label":"Before"})).unwrap());
        let basis = f.basis().await;
        // A separate native-file writer changes this persisted precondition.
        let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
        file.doc.kind = kition_design_doc::FileKind::Design;
        std::fs::write(f.workspace.path().join(FILE), kition_design_format::save_edited(&file).unwrap()).unwrap();
        let (steps, first) = if command == "board.label" {
            (json!([{"command":command,"params":{"id":made["id"],"text":"Agent"}}]), command)
        } else {
            (json!([{"command":"vector.edit.begin","params":{"id":f.a}}, {"command":command,"params":{}}]), "vector.edit.begin")
        };
        refused_to_agent(&f, &basis, steps, &kept(first)).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn review_publication_is_refused_to_an_agent_after_a_file_rename() {
    // Publishing a library is the person's (decision 2026-12-11).
    for explicit in [true, false] {
        let f = Fixture::new(Guard::Premise);
        let basis = f.basis().await;
        f.colleague(&[("file.rename", json!({"name":"Colleague library"}))]);
        let params = if explicit { json!({"include":[f.component]}) } else { json!({}) };
        refused_to_agent(&f, &basis, json!([{"command":"library.publish","params":params}]), &kept("library.publish")).await;
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn review_a_new_image_preset_is_refused_to_an_agent_at_capacity_or_not() {
    for adding in [true, false] {
        let f = Fixture::new(Guard::Premise);
        // The reader can append Mine. A second writer either fills the final slot or
        // changes an independent existing record without changing capacity.
        let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
        file.doc.image_presets =
            (0..499).map(|i| kition_design_doc::ImagePreset { name: format!("Other {i}"), filters: Default::default() }).collect();
        std::fs::write(f.workspace.path().join(FILE), kition_design_format::save_edited(&file).unwrap()).unwrap();
        let basis = f.basis().await;
        let name = if adding { "Final slot" } else { "Other 0" };
        f.colleague(&[("image.savePreset", json!({"name":name,"filters":{"exposure":0.5}}))]);
        // Saving a preset is the person's (decision 2026-12-11); what a save does to the list:
        // paint_tests.rs `saved_image_presets`.
        let steps = json!([{"command":"image.savePreset","params":{"name":"Mine","filters":{"exposure":0.2}}}]);
        refused_to_agent(&f, &basis, steps, &kept("image.savePreset")).await;
        let file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
        assert_eq!(file.doc.image_presets.len(), if adding { 500 } else { 499 }, "the colleague's presets, and no Mine");
        f.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn review_an_id_addressed_swap_reads_the_instances_variable_mode() {
    let f = Fixture::new(Guard::Premise);
    let made = prepare(&f, |d| {
        let collection = d.execute("variable.addCollection", json!({"name":"Opacity modes","modes":["Light","Dark"]})).unwrap()["id"].clone();
        let variable = d
            .execute("variable.add", json!({"collection":collection,"name":"opacity","kind":"number","values":{"Light":0.2,"Dark":0.8}}))
            .unwrap()["id"]
            .clone();
        let main = d.execute("frame.add", json!({"name":"Bound main","x":900,"y":100})).unwrap()["id"].clone();
        d.execute("component.add", json!({"ids":[main]})).unwrap();
        d.execute("variable.bind", json!({"ids":[main],"variable":variable,"field":"opacity"})).unwrap();
        json!({"collection":collection,"main":main})
    });
    let basis = f.basis().await;
    f.colleague(&[("variable.setMode", json!({"ids":[f.instance],"collection":made["collection"],"mode":"Dark"}))]);
    let before = f.bytes();
    let answer = f.write(&basis, "instance.swap", json!({"ids":[f.instance],"component":made["main"]})).await;
    assert_eq!(answer["error"]["code"], "conflict", "the new main resolves its opacity in the preserved instance mode: {answer}");
    assert_eq!(f.bytes(), before);
    f.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn review_column_removal_is_refused_to_an_agent_after_a_cell_edit() {
    let f = Fixture::new(Guard::Premise);
    let mut file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
    file.doc.kind = kition_design_doc::FileKind::Board;
    std::fs::write(f.workspace.path().join(FILE), kition_design_format::save_edited(&file).unwrap()).unwrap();
    let table = prepare(&f, |board| board.execute("board.table", json!({"cells":[["a","b"],["c","d"]],"x":0,"y":0})).unwrap());
    let text = table["cells"][0][1].clone();
    let basis = f.basis().await;
    // The previous executor replaced this exact kind of interference with removal of
    // column zero. Retain it as a negative control: deletion never consumes its text.
    f.colleague(&[("node.set", json!({"id":text,"props":{"characters":"typed"}}))]);
    // Board tables are the person's (decision 2026-12-11); a column's removal with its text:
    // board_tables_tests.rs `table_edits_add_and_remove_rows_and_columns_keeping_text`.
    let steps = json!([{"command":"board.tableEdit","params":{"id":table["id"],"action":"removeColumn","index":1}}]);
    refused_to_agent(&f, &basis, steps, &kept("board.tableEdit")).await;
    let file = kition_design_format::load_with_kdm_state(&f.bytes()).unwrap();
    assert!(file.doc.contains(kition_design_doc::NodeId(text.as_u64().unwrap())), "the colleague's cell stays");
    f.shutdown().await;
}
