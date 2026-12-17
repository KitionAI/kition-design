//! A command never answers OK for a value it did not read as given (case
//! `regressions/issue-strict-params`): a list sent where the command reads an object (serde would
//! read it by position), a member it does not read (serde would drop it), and a value that is no
//! number or boolean where one is read (the default would stand in) are refused before anything
//! changes, with an error naming the parameter, what it got and the form to send. A parameter left
//! out still takes its default.

use serde_json::{Value, json};

use crate::Session;
use crate::params::id_of;

fn frame(s: &mut Session, x: f64) -> kition_design_doc::NodeId {
    id_of(&s.execute("frame.add", &json!({"x": x, "y": 0, "width": 200, "height": 300})).unwrap()["id"]).unwrap()
}

fn layer(s: &Session, id: kition_design_doc::NodeId) -> Value {
    serde_json::to_value(s.doc().unwrap().node(id).unwrap()).unwrap()
}

/// `command` with `params` is refused, the error says each of `words`, and layer `id` is as it was.
fn refused(s: &mut Session, id: kition_design_doc::NodeId, command: &str, params: Value, words: &[&str]) {
    let before = layer(s, id);
    let e = s.execute(command, &params).expect_err(&format!("{command} {params} is refused")).to_string();
    for w in words {
        assert!(e.contains(w), "{command} {params}: the error says {w:?}: {e}");
    }
    assert_eq!(layer(s, id), before, "{command} {params} changed nothing");
}

fn stops() -> Value {
    json!([{"position": 0, "color": {"rgb": "#000000"}}, {"position": 1, "color": {"rgb": "#FFFFFF"}}])
}

#[test]
fn a_gradient_point_sent_as_a_list_is_refused() {
    let mut s = Session::new();
    let f = frame(&mut s, 0.0);
    let paint = json!({"kind": "gradient", "shape": "linear", "stops": stops(), "from": [0, 0.5], "to": [1, 0.5]});
    refused(&mut s, f, "fill.add", json!({"ids": [f], "paint": paint}), &["`paint.from`", "[0,0.5]", "{x, y}"]);
    refused(&mut s, f, "node.set", json!({"ids": [f], "fills": [paint]}), &["`fills[0].from`", "{x, y}"]);
    // As objects, the same gradient is taken, its width handle square to its axis.
    let paint = json!({"kind": "gradient", "shape": "linear", "stops": stops(), "from": {"x": 0, "y": 0.5}, "to": {"x": 1, "y": 0.5}});
    s.execute("fill.add", &json!({"ids": [f], "paint": paint})).unwrap();
    assert_eq!(layer(&s, f)["fills"][1]["width"], json!({"x": 0.0, "y": 1.5}));
}

#[test]
fn a_paint_member_the_command_does_not_read_is_refused() {
    let mut s = Session::new();
    let f = frame(&mut s, 0.0);
    let paint = json!({"kind": "solid", "color": {"rgb": "#FF0000"}, "opacty": 0.5});
    refused(&mut s, f, "fill.add", json!({"ids": [f], "paint": paint}), &["`paint.opacty`", "opacity"]);
    refused(&mut s, f, "fill.set", json!({"ids": [f], "index": 0, "paint": paint}), &["`paint.opacty`"]);
    refused(&mut s, f, "node.set", json!({"ids": [f], "strokes": [paint]}), &["`strokes[0].opacty`"]);
    s.execute("fill.add", &json!({"ids": [f], "paint": {"kind": "solid", "color": {"rgb": "#FF0000"}, "opacity": 0.5}})).unwrap();
    assert_eq!(layer(&s, f)["fills"][1]["opacity"], json!(0.5));
}

#[test]
fn an_effect_offset_sent_as_a_list_is_refused() {
    let mut s = Session::new();
    let f = frame(&mut s, 0.0);
    let shadow = json!({"kind": "dropShadow", "color": {"rgb": "#000000"}, "offset": [3, 4], "radius": 4});
    refused(&mut s, f, "effect.add", json!({"ids": [f], "effect": shadow}), &["`effect.offset`", "[3,4]", "{x, y}"]);
    refused(&mut s, f, "node.set", json!({"ids": [f], "effects": [shadow]}), &["`effects[0].offset`", "{x, y}"]);
    let shadow = json!({"kind": "dropShadow", "color": {"rgb": "#000000"}, "offset": {"x": 3, "y": 4}, "radius": 4});
    s.execute("effect.add", &json!({"ids": [f], "effect": shadow})).unwrap();
    assert_eq!(layer(&s, f)["effects"][0]["offset"], json!({"x": 3.0, "y": 4.0}));
}

#[test]
fn an_interaction_part_not_read_as_given_is_refused() {
    let mut s = Session::new();
    let a = frame(&mut s, 0.0);
    let b = frame(&mut s, 400.0);
    let add = |action: Value| json!({"id": a, "trigger": {"kind": "onClick"}, "action": action});
    refused(&mut s, a, "proto.interaction.add", add(json!({"kind": "scrollTo", "dest": b, "offset": [5, 60]})), &["`action.offset`", "{x, y}"]);
    refused(
        &mut s,
        a,
        "proto.interaction.add",
        add(json!({"kind": "scrollTo", "dest": b, "ofset": {"x": 5, "y": 60}})),
        &["`action.ofset`", "no member"],
    );
    refused(
        &mut s,
        a,
        "proto.interaction.add",
        json!({"id": a, "trigger": {"kind": "onClick", "dleay": 3}, "action": {"kind": "back"}}),
        &["`trigger.dleay`"],
    );
    s.execute("proto.interaction.add", &add(json!({"kind": "scrollTo", "dest": b, "offset": {"x": 5, "y": 60}}))).unwrap();
    assert_eq!(layer(&s, a)["interactions"][0]["actions"][0]["offset"], json!({"x": 5.0, "y": 60.0}));
    refused(&mut s, a, "proto.interaction.set", json!({"id": a, "index": 0, "action": {"kind": "back", "dset": b}}), &["`action.dset`"]);
}

#[test]
fn an_auto_layout_object_not_read_as_given_is_refused() {
    let mut s = Session::new();
    let f = frame(&mut s, 0.0);
    refused(
        &mut s,
        f,
        "node.set",
        json!({"ids": [f], "props": {"layout": {"mode": "horizontal", "padding": [8, 12, 16, 20]}}}),
        &["`layout.padding`", "[8,12,16,20]", "top"],
    );
    refused(&mut s, f, "node.set", json!({"ids": [f], "props": {"layout": {"mode": "horizontal", "gapp": 3}}}), &["`layout.gapp`", "gap"]);
    s.execute("node.set", &json!({"ids": [f], "props": {"layout": {"mode": "horizontal", "gap": 3}}})).unwrap();
    assert_eq!(layer(&s, f)["layout"]["gap"], json!(3.0));
}

#[test]
fn a_flat_property_in_another_form_is_refused() {
    let mut s = Session::new();
    let f = frame(&mut s, 0.0);
    s.execute("node.set", &json!({"ids": [f], "props": {"layout": "horizontal"}})).unwrap();
    for (key, value) in [
        ("paddingHorizontal", json!("wide")),
        ("paddingVertical", json!([1])),
        ("cornerSmoothing", json!("smooth")),
        ("miterLimit", json!({"ratio": 2})),
        ("wrap", json!("yes please")),
        ("dashes", json!([4, "two"])),
        ("constraints", json!({"horizontal": "left", "vertcal": "top"})),
    ] {
        refused(&mut s, f, "node.set", json!({"ids": [f], "props": {key: value}}), &[&format!("`{key}")]);
    }
    // In their forms the same properties are taken.
    s.execute("node.set", &json!({"ids": [f], "props": {"paddingHorizontal": 6, "dashes": [4, 2], "wrap": true}})).unwrap();
    let after = layer(&s, f);
    assert_eq!((after["layout"]["padding"]["left"].clone(), after["layout"]["wrap"].clone()), (json!(6.0), json!(true)));
}

#[test]
fn a_number_or_switch_parameter_in_another_form_is_refused() {
    let mut s = Session::new();
    let f = frame(&mut s, 0.0);
    let page = s.ds().unwrap().page;
    // `x` that is no number placed the layer at 0; `select` that is no boolean selected it.
    let before = s.doc().unwrap().node(page).unwrap().children.len();
    let e = s.execute("shape.rectangle", &json!({"x": "left", "y": 0, "width": 10, "height": 10})).unwrap_err().to_string();
    assert!(e.contains("`x` must be a number") && e.contains("\"left\"") && e.contains("shape.rectangle"), "{e}");
    let e = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10, "select": "maybe"})).unwrap_err().to_string();
    assert!(e.contains("`select` must be true or false") && e.contains("\"maybe\""), "{e}");
    assert_eq!(s.doc().unwrap().node(page).unwrap().children.len(), before, "nothing was added");
    refused(&mut s, f, "transform.move", json!({"ids": [f], "dx": "far", "dy": 0}), &["`dx` must be a number"]);
    // Left out, each takes its default; as numbers and booleans, they are read.
    s.execute("shape.rectangle", &json!({"x": "12", "y": 0, "width": 10, "height": 10, "select": false})).unwrap();
    assert_eq!(s.doc().unwrap().node(page).unwrap().children.len(), before + 1);
}
