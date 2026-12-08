use kition_design_color::Paint;
use kition_design_doc::NodeId;
use kition_design_engine::{
    Session,
    selection_colors::{SelectionColor, collect},
};
use serde_json::{Value, json};

fn run(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap()
}
fn rectangle(s: &mut Session, color: &str) -> NodeId {
    NodeId(run(s, "shape.rectangle", json!({"width":40,"height":40,"props":{"fill":{"rgb":color}}}))["id"].as_u64().unwrap())
}
fn group(s: &Session, ids: &[NodeId], hex: &str) -> SelectionColor {
    collect(s.doc().unwrap(), ids).into_iter().find(|g| g.paint.solid_color().is_some_and(|c| c.to_hex() == hex)).unwrap()
}
fn fill(s: &Session, id: NodeId) -> String {
    s.doc().unwrap().node(id).unwrap().fills[0].solid_color().unwrap().to_hex()
}

#[test]
fn aggregate_descendants_deduplicate_roots_and_ignore_images_and_hidden_paints() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#00ff00");
    run(&mut s, "stroke.add", json!({"id":b,"color":{"rgb": "#FF0000"}}));
    let parent = NodeId(run(&mut s, "arrange.group", json!({"ids":[a,b]}))["id"].as_u64().unwrap());
    let colors = collect(s.doc().unwrap(), &[parent, a]);
    assert_eq!(colors.len(), 2);
    assert_eq!(group(&s, &[parent, a], "FF0000").targets.len(), 2);
    run(&mut s, "fill.add", json!({"id":a,"paint":Paint::image("synthetic",kition_design_color::ImageScaleMode::Fill)}));
    run(&mut s, "fill.add", json!({"id":a,"paint":{"kind":"solid","color":{"rgb": "#0000FF"},"hidden":true}}));
    assert_eq!(collect(s.doc().unwrap(), &[parent]).len(), 2);
    run(&mut s, "select.set", json!({"ids":[parent]}));
    assert_eq!(run(&mut s, "select.colors", json!({}))["colors"].as_array().unwrap().len(), 2);
}

#[test]
fn editing_only_matching_slots_is_one_undo_step_and_keeps_selection() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#0000ff");
    let c = rectangle(&mut s, "#00ff00");
    run(&mut s, "stroke.add", json!({"id":b,"color":{"rgb": "#FF0000"}}));
    run(&mut s, "select.set", json!({"ids":[a,b]}));
    let red = group(&s, &[a, b], "FF0000");
    let before = s.undo_depth();
    run(&mut s, "select.setPaint", json!({"targets":red.targets,"paint":{"rgb": "#FFFF00"}}));
    assert_eq!(fill(&s, a), "FFFF00");
    assert_eq!(fill(&s, b), "0000FF");
    assert_eq!(fill(&s, c), "00FF00");
    assert_eq!(s.doc().unwrap().node(b).unwrap().strokes[0].solid_color().unwrap().to_hex(), "FFFF00");
    assert_eq!(s.selection(), vec![a, b]);
    assert_eq!(s.undo_depth().0, before.0 + 1);
    s.undo().unwrap();
    assert_eq!(fill(&s, a), "FF0000");
    s.redo().unwrap();
    assert_eq!(fill(&s, a), "FFFF00");
}

#[test]
fn live_picker_targets_do_not_expand_when_colors_merge() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#0000ff");
    let red = group(&s, &[a, b], "FF0000");
    let before = s.undo_depth();
    s.begin_interaction("Color").unwrap();
    for hex in ["#0000ff", "#00ff00"] {
        run(&mut s, "select.setPaint", json!({"targets":red.targets,"paint":{"rgb":hex}}));
    }
    s.commit_interaction().unwrap();
    assert_eq!(fill(&s, a), "00FF00");
    assert_eq!(fill(&s, b), "0000FF");
    assert_eq!(s.undo_depth().0, before.0 + 1);
    s.undo().unwrap();
    assert_eq!(fill(&s, a), "FF0000");
}

#[test]
fn text_range_colors_use_character_offsets_and_preserve_typography() {
    let mut s = Session::new();
    let id = NodeId(run(&mut s, "text.add", json!({"text":"Яab","props":{"fill":{"rgb": "#FF0000"}}}))["id"].as_u64().unwrap());
    run(&mut s, "text.style", json!({"id":id,"start":1,"end":2,"fontSize":30,"textFills":[{"rgb": "#0000FF"}]}));
    let blue = group(&s, &[id], "0000FF");
    assert_eq!(blue.targets[0].range, Some((1, 2)));
    run(&mut s, "select.setPaint", json!({"targets":blue.targets,"paint":{"rgb": "#00FF00"}}));
    let n = s.doc().unwrap().node(id).unwrap();
    let t = n.kind.text().unwrap();
    assert_eq!(t.characters, "Яab");
    assert_eq!(t.style_at(1).font_size, 30.0);
    assert_eq!(t.style_at(1).fills.as_ref().unwrap()[0].solid_color().unwrap().to_hex(), "00FF00");
    assert_eq!(t.style_at(0).fills.as_deref().unwrap_or(&n.fills)[0].solid_color().unwrap().to_hex(), "FF0000");
    assert_eq!(t.style_at(2).fills.as_deref().unwrap_or(&n.fills)[0].solid_color().unwrap().to_hex(), "FF0000");
}

#[test]
fn selecting_color_selects_its_unique_owners_without_document_history() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#0000ff");
    run(&mut s, "stroke.add", json!({"id":a,"color":{"rgb": "#FF0000"}}));
    let red = group(&s, &[a, b], "FF0000");
    let before = s.undo_depth();
    run(&mut s, "select.selectColor", json!({"targets":red.targets}));
    assert_eq!(s.selection(), vec![a]);
    assert_eq!(s.undo_depth(), before);
}

#[test]
fn applying_color_styles_links_matching_fill_and_stroke_lists_only() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#0000ff");
    run(&mut s, "stroke.add", json!({"id":b,"color":{"rgb": "#FF0000"}}));
    let red = group(&s, &[a, b], "FF0000");
    let style = run(&mut s, "style.add", json!({"type":"paint","name":"Brand","value":{"rgb": "#00FF00"}}))["id"].clone();
    let before = s.undo_depth();
    run(&mut s, "select.applyColorStyle", json!({"targets":red.targets,"style":style}));
    assert_eq!(fill(&s, a), "00FF00");
    assert_eq!(fill(&s, b), "0000FF");
    assert_eq!(s.doc().unwrap().node(a).unwrap().styles.fill.as_deref(), style.as_str());
    assert_eq!(s.doc().unwrap().node(b).unwrap().styles.stroke.as_deref(), style.as_str());
    assert_eq!(s.undo_depth().0, before.0 + 1);
    run(&mut s, "style.set", json!({"style":style,"value":{"rgb": "#FFFF00"}}));
    assert_eq!(fill(&s, a), "FFFF00");
    assert_eq!(fill(&s, b), "0000FF");
}

#[test]
fn explicit_color_detaches_its_binding_but_keeps_other_bindings() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    run(&mut s, "variable.addCollection", json!({"name":"Theme"}));
    let v = run(&mut s, "variable.add", json!({"collection":"Theme","name":"Brand","type":"color","value":{"rgb": "#FF0000"}}))["id"].clone();
    run(&mut s, "variable.bind", json!({"id":a,"field":"fill","variable":v}));
    let red = group(&s, &[a], "FF0000");
    run(&mut s, "select.setPaint", json!({"targets":red.targets,"paint":{"rgb": "#0000FF"}}));
    assert_eq!(fill(&s, a), "0000FF");
    assert!(s.doc().unwrap().node(a).unwrap().bound.is_empty());
    s.undo().unwrap();
    assert_eq!(fill(&s, a), "FF0000");
    assert!(!s.doc().unwrap().node(a).unwrap().bound.is_empty());
}

#[test]
fn invalid_or_stale_targets_roll_back_atomically() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let mut red = group(&s, &[a], "FF0000");
    let mut bad = red.targets[0].clone();
    bad.index = 999;
    red.targets.push(bad);
    let before = s.undo_depth();
    assert!(s.execute("select.setPaint", &json!({"targets":red.targets,"paint":{"rgb": "#0000FF"}})).is_err());
    assert_eq!(fill(&s, a), "FF0000");
    assert_eq!(s.undo_depth(), before);
    for command in ["select.setPaint", "select.selectColor", "select.applyColorStyle", "select.bindColorVariable", "select.detachColor"] {
        for params in [json!({}), json!({"targets":[]}), json!({"targets":[{"id":a,"fills":true,"index":0,"range":[0,1]}]})] {
            assert!(s.execute(command, &params).is_err());
        }
    }
}

#[test]
fn equal_resolved_colors_from_different_styles_or_variables_stay_separate() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#ff0000");
    let c = rectangle(&mut s, "#ff0000");
    let style = run(&mut s, "style.add", json!({"type":"paint","name":"Brand","value":{"rgb": "#FF0000"}}))["id"].clone();
    run(&mut s, "style.apply", json!({"id":a,"style":style,"target":"fill"}));
    run(&mut s, "variable.addCollection", json!({"name":"Theme"}));
    let variable = run(&mut s, "variable.add", json!({"collection":"Theme","name":"Accent","type":"color","value":{"rgb": "#FF0000"}}))["id"].clone();
    run(&mut s, "variable.bind", json!({"id":b,"field":"fill","variable":variable}));
    let colors = collect(s.doc().unwrap(), &[a, b, c]);
    assert_eq!(colors.len(), 3);
    assert_eq!(colors[0].style.as_deref(), style.as_str());
    assert_eq!(colors[1].variable.as_deref(), variable.as_str());
    assert!(colors[2].style.is_none() && colors[2].variable.is_none());
}

#[test]
fn gradients_and_multiple_paints_are_edited_without_replacing_other_slots() {
    use kition_design_color::{Color, Gradient, GradientKind};
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let paint = Paint::gradient(Gradient::default_for(GradientKind::Linear, Color::BLACK));
    run(&mut s, "fill.add", json!({"id":a,"paint":paint}));
    let colors = collect(s.doc().unwrap(), &[a]);
    assert_eq!(colors.len(), 2);
    let gradient = colors.iter().find(|g| g.paint == paint).unwrap();
    run(&mut s, "select.setPaint", json!({"targets":gradient.targets,"paint":{"rgb": "#00FF00"}}));
    let paints = &s.doc().unwrap().node(a).unwrap().fills;
    assert_eq!(paints.len(), 2);
    assert_eq!(paints[0].solid_color().unwrap().to_hex(), "FF0000");
    assert_eq!(paints[1].solid_color().unwrap().to_hex(), "00FF00");
}

#[test]
fn masks_and_boolean_operands_are_not_selection_colors() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#00ff00");
    let boolean = NodeId(run(&mut s, "bool.union", json!({"ids":[a,b]}))["id"].as_u64().unwrap());
    run(&mut s, "fill.set", json!({"id":boolean,"color":{"rgb": "#0000FF"}}));
    let colors = collect(s.doc().unwrap(), &[boolean]);
    assert_eq!(colors.len(), 1);
    assert_eq!(colors[0].paint.solid_color().unwrap().to_hex(), "0000FF");
    s.doc_mut().unwrap().get_mut(boolean).unwrap().is_mask = true;
    assert!(collect(s.doc().unwrap(), &[boolean]).is_empty());
}

#[test]
fn range_edit_keeps_a_node_binding_that_other_characters_inherit() {
    let mut s = Session::new();
    let id = NodeId(run(&mut s, "text.add", json!({"text":"abc","props":{"fill":{"rgb": "#FF0000"}}}))["id"].as_u64().unwrap());
    run(&mut s, "variable.addCollection", json!({"name":"Theme"}));
    let v = run(&mut s, "variable.add", json!({"collection":"Theme","name":"Brand","type":"color","value":{"rgb": "#FF0000"}}))["id"].clone();
    run(&mut s, "variable.bind", json!({"id":id,"field":"fill","variable":v}));
    run(&mut s, "text.style", json!({"id":id,"start":1,"end":2,"textFills":[{"rgb": "#0000FF"}]}));
    let blue = group(&s, &[id], "0000FF");
    run(&mut s, "select.setPaint", json!({"targets":blue.targets,"paint":{"rgb": "#00FF00"}}));
    assert!(!s.doc().unwrap().node(id).unwrap().bound.is_empty());
    assert_eq!(fill(&s, id), "FF0000");
    assert_eq!(
        s.doc().unwrap().node(id).unwrap().kind.text().unwrap().style_at(1).fills.as_ref().unwrap()[0].solid_color().unwrap().to_hex(),
        "00FF00"
    );
}

#[test]
fn selection_color_edits_respect_read_only_version_previews() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    s.enable_kdm();
    let version = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, s.snapshot().unwrap());
    run(&mut s, "version.preview", json!({"snapshot": version}));
    let red = group(&s, &[a], "FF0000");
    let before = s.undo_depth();
    assert!(s.execute("select.setPaint", &json!({"targets":red.targets,"paint":{"rgb": "#0000FF"}})).is_err());
    assert_eq!(fill(&s, a), "FF0000");
    assert_eq!(s.undo_depth(), before);
}

#[test]
fn opacity_edits_keep_the_color_variable_binding() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    run(&mut s, "variable.addCollection", json!({"name":"Theme"}));
    let v = run(&mut s, "variable.add", json!({"collection":"Theme","name":"Brand","type":"color","value":{"rgb": "#FF0000"}}))["id"].clone();
    run(&mut s, "variable.bind", json!({"id":a,"field":"fill","variable":v}));
    let mut red = group(&s, &[a], "FF0000");
    red.paint.opacity = 0.5;
    run(&mut s, "select.setPaint", json!({"targets":red.targets,"paint":red.paint}));
    let n = s.doc().unwrap().node(a).unwrap();
    assert_eq!(n.fills[0].opacity, 0.5);
    assert!(!n.bound.is_empty());
}

#[test]
fn whole_text_fill_keeps_a_color_style_link() {
    let mut s = Session::new();
    let id = NodeId(run(&mut s, "text.add", json!({"text":"Text","props":{"fill":{"rgb": "#FF0000"}}}))["id"].as_u64().unwrap());
    let red = group(&s, &[id], "FF0000");
    assert_eq!(red.targets[0].range, None);
    let style = run(&mut s, "style.add", json!({"type":"paint","name":"Brand","value":{"rgb": "#0000FF"}}))["id"].clone();
    run(&mut s, "select.applyColorStyle", json!({"targets":red.targets,"style":style}));
    assert_eq!(s.doc().unwrap().node(id).unwrap().styles.fill.as_deref(), style.as_str());
    run(&mut s, "style.set", json!({"style":style,"value":{"rgb": "#00FF00"}}));
    assert_eq!(fill(&s, id), "00FF00");
}

fn theme_variable(s: &mut Session, name: &str, hex: &str) -> Value {
    if s.doc().unwrap().variables.collection("Theme").is_none() {
        run(s, "variable.addCollection", json!({"name":"Theme"}));
    }
    run(s, "variable.add", json!({"collection":"Theme","name":name,"type":"color","value":kition_design_color::kdm::json(kition_design_color::Color::from_hex(hex).unwrap())}))["id"].clone()
}

#[test]
fn applying_a_color_variable_binds_matching_fill_and_stroke_slots_only() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#0000ff");
    run(&mut s, "stroke.add", json!({"id":b,"color":{"rgb": "#FF0000"}}));
    let v = theme_variable(&mut s, "Brand", "#00ff00");
    let red = group(&s, &[a, b], "FF0000");
    let before = s.undo_depth();
    run(&mut s, "select.bindColorVariable", json!({"targets":red.targets,"variable":"Brand"}));
    assert_eq!(fill(&s, a), "00FF00");
    assert_eq!(fill(&s, b), "0000FF");
    assert_eq!(s.doc().unwrap().node(b).unwrap().strokes[0].solid_color().unwrap().to_hex(), "00FF00");
    assert_eq!(s.doc().unwrap().node(a).unwrap().bound.get("fills/0/color").map(String::as_str), v.as_str());
    assert_eq!(s.doc().unwrap().node(b).unwrap().bound.get("strokes/0/color").map(String::as_str), v.as_str());
    assert_eq!(s.undo_depth().0, before.0 + 1);
    run(&mut s, "variable.set", json!({"variable":v,"value":{"rgb": "#FFFF00"}}));
    assert_eq!(fill(&s, a), "FFFF00");
    assert_eq!(fill(&s, b), "0000FF");
    let bound = collect(s.doc().unwrap(), &[a, b]).into_iter().find(|g| g.variable.is_some()).unwrap();
    assert_eq!(bound.targets.len(), 2);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(fill(&s, a), "FF0000");
    assert!(s.doc().unwrap().node(a).unwrap().bound.is_empty());
}

#[test]
fn a_color_variable_replaces_a_style_link_and_an_earlier_binding() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#ff0000");
    let style = run(&mut s, "style.add", json!({"type":"paint","name":"Brand","value":{"rgb": "#FF0000"}}))["id"].clone();
    run(&mut s, "style.apply", json!({"id":a,"style":style,"target":"fill"}));
    let old = theme_variable(&mut s, "Old", "#ff0000");
    run(&mut s, "variable.bind", json!({"id":b,"field":"fill","variable":old}));
    let new = theme_variable(&mut s, "New", "#0000ff");
    let targets: Vec<_> = collect(s.doc().unwrap(), &[a, b]).into_iter().flat_map(|g| g.targets).collect();
    run(&mut s, "select.bindColorVariable", json!({"targets":targets,"variable":new}));
    for id in [a, b] {
        let n = s.doc().unwrap().node(id).unwrap();
        assert!(n.styles.fill.is_none());
        assert_eq!(n.bound.len(), 1, "one binding for the slot: {:?}", n.bound);
        assert_eq!(n.bound.values().next().map(String::as_str), new.as_str());
        assert_eq!(fill(&s, id), "0000FF");
    }
    assert_eq!(collect(s.doc().unwrap(), &[a, b]).len(), 1);
}

#[test]
fn a_color_variable_on_a_text_range_with_its_own_fills_takes_its_value() {
    let mut s = Session::new();
    let id = NodeId(run(&mut s, "text.add", json!({"text":"abc","props":{"fill":{"rgb": "#FF0000"}}}))["id"].as_u64().unwrap());
    run(&mut s, "text.style", json!({"id":id,"start":1,"end":2,"fontSize":30,"textFills":[{"rgb": "#0000FF"}]}));
    theme_variable(&mut s, "Brand", "#00ff0080");
    let blue = group(&s, &[id], "0000FF");
    run(&mut s, "select.bindColorVariable", json!({"targets":blue.targets,"variable":"Brand"}));
    let n = s.doc().unwrap().node(id).unwrap();
    let t = n.kind.text().unwrap();
    let paint = &t.style_at(1).fills.as_ref().unwrap()[0];
    assert_eq!(paint.solid_color().unwrap().to_css_hex(), "#00FF0080");
    assert_eq!(t.style_at(1).font_size, 30.0);
    assert!(n.bound.is_empty());
    assert_eq!(fill(&s, id), "FF0000");
}

#[test]
fn detaching_a_selection_color_keeps_its_value() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let b = rectangle(&mut s, "#ff0000");
    let c = rectangle(&mut s, "#0000ff");
    let style = run(&mut s, "style.add", json!({"type":"paint","name":"Brand","value":{"rgb": "#00FF00"}}))["id"].clone();
    run(&mut s, "style.apply", json!({"id":a,"style":style,"target":"fill"}));
    let v = theme_variable(&mut s, "Accent", "#ffff0080");
    run(&mut s, "variable.bind", json!({"id":b,"field":"fill","variable":v}));
    run(&mut s, "variable.bind", json!({"id":c,"field":"fill","variable":v}));
    let colors = collect(s.doc().unwrap(), &[a, b]);
    assert_eq!(colors.len(), 2);
    let before = s.undo_depth();
    for g in &colors {
        run(&mut s, "select.detachColor", json!({"targets":g.targets}));
    }
    assert_eq!(s.undo_depth().0, before.0 + 2);
    assert!(s.doc().unwrap().node(a).unwrap().styles.fill.is_none());
    assert!(s.doc().unwrap().node(b).unwrap().bound.is_empty());
    assert!(!s.doc().unwrap().node(c).unwrap().bound.is_empty());
    assert_eq!(fill(&s, a), "00FF00");
    assert_eq!(s.doc().unwrap().node(b).unwrap().fills[0].solid_color().unwrap().to_css_hex(), "#FFFF0080");
    run(&mut s, "variable.set", json!({"variable":v,"value":{"rgb": "#000000"}}));
    assert_eq!(fill(&s, b), "FFFF00");
    assert!(collect(s.doc().unwrap(), &[a, b]).iter().all(|g| g.style.is_none() && g.variable.is_none()));
}

#[test]
fn color_variables_refuse_gradients_other_types_and_unknown_names() {
    use kition_design_color::{Color, Gradient, GradientKind};
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    let gradient = Paint::gradient(Gradient::default_for(GradientKind::Linear, Color::BLACK));
    run(&mut s, "fill.add", json!({"id":a,"paint":gradient}));
    theme_variable(&mut s, "Brand", "#00ff00");
    run(&mut s, "variable.add", json!({"collection":"Theme","name":"Gap","type":"number","value":8}));
    let colors = collect(s.doc().unwrap(), &[a]);
    let solid = colors.iter().find(|g| g.paint.solid_color().is_some()).unwrap();
    let ramp = colors.iter().find(|g| g.paint.solid_color().is_none()).unwrap();
    let before = s.undo_depth();
    for (targets, variable) in [(&ramp.targets, "Brand"), (&solid.targets, "Gap"), (&solid.targets, "Missing")] {
        assert!(s.execute("select.bindColorVariable", &json!({"targets":targets,"variable":variable})).is_err());
    }
    assert!(s.execute("select.bindColorVariable", &json!({"targets":solid.targets})).is_err());
    assert!(s.doc().unwrap().node(a).unwrap().bound.is_empty());
    assert_eq!(s.undo_depth(), before);
    run(&mut s, "select.bindColorVariable", json!({"targets":solid.targets,"variable":"Brand"}));
    assert_eq!(s.doc().unwrap().node(a).unwrap().bound.len(), 1);
    assert_eq!(s.undo_depth().0, before.0 + 1);
}

#[test]
fn scopes_filter_the_menu_but_the_command_binds_anyway() {
    let mut s = Session::new();
    let a = rectangle(&mut s, "#ff0000");
    run(&mut s, "stroke.add", json!({"id":a,"color":{"rgb": "#FF0000"}}));
    theme_variable(&mut s, "Line", "#00ff00");
    theme_variable(&mut s, "Hidden", "#0000ff");
    run(&mut s, "variable.update", json!({"variable":"Line","scopes":["STROKE_COLOR"]}));
    run(&mut s, "variable.update", json!({"variable":"Hidden","scopes":[]}));
    let red = group(&s, &[a], "FF0000");
    let fill_slot: Vec<_> = red.targets.iter().filter(|t| t.fills).cloned().collect();
    let stroke_slot: Vec<_> = red.targets.iter().filter(|t| !t.fills).cloned().collect();
    let doc = s.doc().unwrap();
    let offered =
        |targets: &[kition_design_engine::selection_colors::PaintTarget], v: &str| kition_design_engine::selection_colors::in_scope(doc, targets, v);
    assert!(offered(&stroke_slot, "Line"));
    assert!(!offered(&red.targets, "Line") && !offered(&fill_slot, "Line") && !offered(&stroke_slot, "Hidden"));
    run(&mut s, "select.bindColorVariable", json!({"targets":stroke_slot,"variable":"Line"}));
    assert_eq!(s.doc().unwrap().node(a).unwrap().strokes[0].solid_color().unwrap().to_hex(), "00FF00");
    assert_eq!(fill(&s, a), "FF0000");
    // As with `variable.bind`, the command itself binds outside the scopes.
    run(&mut s, "select.bindColorVariable", json!({"targets":fill_slot,"variable":"Line"}));
    assert_eq!(fill(&s, a), "00FF00");
}
