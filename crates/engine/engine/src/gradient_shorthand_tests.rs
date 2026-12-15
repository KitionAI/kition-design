//! The documented gradient shorthand (`{"kind":"linearGradient","stops":[colour,…]}`) works
//! through every route into the engine: every caller sends params straight to
//! `Session::execute`.

use kition_design_color::Paint;
use kition_design_doc::NodeId;
use serde_json::{Value, json};

use crate::Session;
use crate::params::{id_of, paint_of};

/// The red→blue left-to-right gradient as written in the docs.
fn short() -> Value {
    json!({"kind": "linearGradient", "stops": [{"rgb": "#FF0000"}, {"rgb": "#0000FF"}], "from": {"x": 0, "y": 0.5}, "to": {"x": 1, "y": 0.5}})
}

/// The same gradient in the engine's own form.
fn long() -> Value {
    json!({"kind": "gradient", "shape": "linear",
        "stops": [{"position": 0, "color": {"rgb": "#FF0000"}},
                  {"position": 1, "color": {"rgb": "#0000FF"}}],
        "from": {"x": 0, "y": 0.5}, "to": {"x": 1, "y": 0.5}, "width": {"x": 0, "y": 1.5}})
}

fn rect(s: &mut Session) -> NodeId {
    id_of(&s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 200, "height": 100})).unwrap()["id"]).unwrap()
}

fn fills(s: &Session, id: NodeId) -> Vec<Paint> {
    s.doc().unwrap().node(id).unwrap().fills.clone()
}

#[test]
fn the_shorthand_reads_as_the_long_form() {
    assert_eq!(paint_of(&short()).expect("the documented shorthand is a paint"), paint_of(&long()).unwrap());
}

#[test]
fn node_set_takes_the_shorthand() {
    let mut s = Session::new();
    let r = rect(&mut s);
    s.execute("node.set", &json!({"ids": [r], "fills": [short()]})).unwrap();
    s.execute("node.set", &json!({"ids": [r], "strokes": [short()]})).unwrap();
    let want = paint_of(&long()).unwrap();
    assert_eq!(fills(&s, r), vec![want.clone()]);
    assert_eq!(s.doc().unwrap().node(r).unwrap().strokes, vec![want]);
}

#[test]
fn node_create_fill_add_and_fill_set_take_the_shorthand() {
    let want = paint_of(&long()).unwrap();
    let mut s = Session::new();
    let v = s.execute("node.add", &json!({"kind": "rectangle", "width": 200, "height": 100, "props": {"fills": [short()]}})).unwrap();
    let r = id_of(&v["id"]).unwrap();
    assert_eq!(fills(&s, r), vec![want.clone()]);
    s.execute("fill.add", &json!({"ids": [r], "paint": short()})).unwrap();
    assert_eq!(fills(&s, r), vec![want.clone(), want.clone()]);
    let r2 = rect(&mut s);
    s.execute("fill.set", &json!({"ids": [r2], "index": 0, "paint": short()})).unwrap();
    assert_eq!(fills(&s, r2), vec![want]);
}

#[test]
fn shorthand_defaults_match_the_mcp_server() {
    // No handles: top to bottom, with a square width handle.
    let p = paint_of(&json!({"kind": "linearGradient", "stops": [{"rgb": "#000000"}, {"rgb": "#FFFFFF"}]})).unwrap();
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(
        (v["shape"].clone(), v["from"].clone(), v["to"].clone(), v["width"].clone()),
        (json!("linear"), json!({"x": 0.5, "y": 0.0}), json!({"x": 0.5, "y": 1.0}), json!({"x": -0.5, "y": 0.0}))
    );
    // Plain colour stops are spread evenly.
    let p = paint_of(&json!({"kind": "radialGradient", "stops": [{"rgb": "#000000"}, {"rgb": "#808080"}, {"rgb": "#FFFFFF"}]})).unwrap();
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["shape"], "radial");
    let pos: Vec<f64> = v["stops"].as_array().unwrap().iter().map(|s| s["position"].as_f64().unwrap()).collect();
    assert_eq!(pos, vec![0.0, 0.5, 1.0]);
    for kind in ["angular", "diamond"] {
        let p = paint_of(&json!({"kind": format!("{kind}Gradient"), "stops": [{"rgb": "#000000"}, {"rgb": "#FFFFFF"}]})).unwrap();
        assert_eq!(serde_json::to_value(&p).unwrap()["shape"], kind);
    }
    // A CSS colour inside a solid paint or a positioned stop is read too.
    assert_eq!(paint_of(&json!({"kind": "solid", "color": {"rgb": "#00FF00"}})), paint_of(&json!({"rgb": "#00FF00"})));
    let p = paint_of(&json!({"kind": "gradient", "stops": [{"position": 0, "color": {"rgb": "#FF0000"}}, {"position": 1, "color": {"rgb": "#0000FF"}}], "from": {"x": 0, "y": 0.5}, "to": {"x": 1, "y": 0.5}})).unwrap();
    assert_eq!(p, paint_of(&long()).unwrap());
}

#[test]
fn junk_is_still_refused() {
    let mut s = Session::new();
    let r = rect(&mut s);
    for junk in [
        json!({"kind": "linearGradient", "stops": "red"}),
        json!({"kind": "linearGradient", "stops": [42]}),
        json!({"kind": "fooGradient", "stops": [{"rgb": "#FF0000"}]}),
        json!({"kind": "linearGradient", "stops": [{"rgb": "#FF0000"}], "from": "left"}),
    ] {
        let e = s.execute("node.set", &json!({"ids": [r], "fills": [junk.clone()]})).unwrap_err().to_string();
        assert!(e.contains("`fills` must be paints or colours"), "{junk}: {e}");
    }
    // Deep nesting doesn't overflow the stack.
    let mut deep = json!({"rgb": "#FF0000"});
    for _ in 0..200 {
        deep = json!({"kind": "linearGradient", "stops": [{"position": 0, "color": deep}]});
    }
    assert!(paint_of(&deep).is_none());
}
