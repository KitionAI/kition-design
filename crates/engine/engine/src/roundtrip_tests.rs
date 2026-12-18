//! Command-level round trips: a realistic edit made only with commands survives saving the
//! `.kdesign` file and opening it again, both from a path (`file.saveAs`, then `file.open {path}`, as
//! the desktop does) and from bytes (the kit's save, then `file.open {name, data}`, as the web
//! editor does). The whole document is compared with [`kition_design_kdm::same_content`], which leaves
//! out only what the file keeps for itself (the published library) and the editing person's own
//! state (the current page, the id counter).

use base64::Engine as _;
use kition_design_doc::NodeId;
use serde_json::{Value, json};

use crate::Session;
use crate::params::id_of;

fn ok(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

fn node(v: &Value) -> NodeId {
    id_of(&v["id"]).unwrap_or_else(|| panic!("no id in {v}"))
}

fn inspect(s: &Session, id: NodeId) -> Value {
    crate::inspect::node_json(s.doc().unwrap(), id, 2)
}

/// The first JSON pointer at which two documents differ, for a readable failure.
fn first_difference(a: &Value, b: &Value, at: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x
            .keys()
            .chain(y.keys())
            .find_map(|k| first_difference(x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), &format!("{at}/{k}"))),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (u, v))| first_difference(u, v, &format!("{at}/{i}")))
        }
        _ if a == b => None,
        _ => Some(format!("{at}: {a} != {b}")),
    }
}

fn assert_same(before: &kition_design_doc::Document, after: &Session, how: &str) {
    let after = after.doc().unwrap();
    if !kition_design_kdm::same_content(before, after) {
        let comparable = |d: &kition_design_doc::Document| {
            let mut d = d.clone();
            d.current_page = None;
            d.published = None;
            serde_json::to_value(d).unwrap()
        };
        let difference = first_difference(&comparable(before), &comparable(after), "");
        panic!("{how} changed the design at {}", difference.unwrap_or_else(|| "a field JSON does not show".into()));
    }
}

/// Save and reopen both ways; each reopened design must have the same content as the edited one.
/// Opening a file titles the design after the file (as upstream does), so the file is named after
/// the design.
fn survives_save_and_reopen(s: &mut Session, case: &str) {
    let before = s.doc().unwrap().clone();
    let name = before.name.clone();

    let bytes = crate::cmd::file::file_bytes(s.ds().unwrap()).unwrap();
    let mut from_bytes = Session::empty();
    let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
    ok(&mut from_bytes, "file.open", json!({"name": format!("{name}.kdesign"), "data": data}));
    assert_same(&before, &from_bytes, "saving to bytes and opening them");

    let dir = std::env::temp_dir().join(format!("kition-design-roundtrip-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.kdesign")).to_string_lossy().into_owned();
    ok(s, "file.saveAs", json!({"path": path}));
    let mut from_path = Session::empty();
    ok(&mut from_path, "file.open", json!({"path": path}));
    assert_same(&before, &from_path, "file.saveAs then file.open");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn frames_shapes_and_text_survive_save_and_reopen() {
    let mut s = Session::new();
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 400, "height": 300})));
    ok(&mut s, "node.set", json!({"id": f, "props": {"name": "Card"}}));
    let r = node(&ok(&mut s, "shape.rectangle", json!({"parent": f, "x": 20, "y": 20, "width": 120, "height": 80})));
    let e = node(&ok(&mut s, "shape.ellipse", json!({"parent": f, "x": 200, "y": 20, "width": 80, "height": 80})));
    let t = node(&ok(&mut s, "text.add", json!({"text": "Hello, design", "x": 20, "y": 140, "parent": f})));
    ok(&mut s, "transform.move", json!({"ids": [e], "dx": 40, "dy": 10}));
    let card = inspect(&s, f);
    assert_eq!(card["name"], "Card");
    assert_eq!(card["children"].as_array().unwrap().len(), 3, "{card}");
    assert!(inspect(&s, t).to_string().contains("Hello, design"));
    assert_eq!((inspect(&s, r)["kind"].clone(), inspect(&s, e)["x"].as_f64()), (json!("rectangle"), Some(240.0)), "moved by 40");
    survives_save_and_reopen(&mut s, "frames-shapes-text");
}

#[test]
fn components_and_instances_survive_save_and_reopen() {
    let mut s = Session::new();
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 160, "height": 48})));
    ok(&mut s, "shape.rectangle", json!({"parent": f, "x": 0, "y": 0, "width": 160, "height": 48}));
    ok(&mut s, "text.add", json!({"text": "Button", "x": 16, "y": 12, "parent": f}));
    let comp = ok(&mut s, "component.add", json!({"ids": [f]}));
    let comp = id_of(&comp["id"]).or_else(|| id_of(&comp["ids"][0])).or_else(|| id_of(&comp[0])).unwrap_or(f);
    let a = node(&ok(&mut s, "instance.add", json!({"component": comp, "x": 0, "y": 200})));
    let b = node(&ok(&mut s, "instance.add", json!({"component": comp, "x": 200, "y": 200})));
    ok(&mut s, "node.set", json!({"id": b, "props": {"name": "Secondary"}}));
    assert_eq!(inspect(&s, a)["kind"], "instance", "{}", inspect(&s, a));
    assert_eq!(inspect(&s, b)["name"], "Secondary");
    survives_save_and_reopen(&mut s, "components");
}

#[test]
fn auto_layout_survives_save_and_reopen() {
    let mut s = Session::new();
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 300, "height": 200})));
    for i in 0..3 {
        ok(&mut s, "shape.rectangle", json!({"parent": f, "x": i * 10, "y": 0, "width": 40, "height": 20}));
    }
    ok(&mut s, "layout.add", json!({"ids": [f]}));
    ok(&mut s, "node.set", json!({"id": f, "props": {"sizingH": "hug"}}));
    let frame = inspect(&s, f);
    assert_eq!((frame["layout"]["mode"].clone(), frame["sizing"]["horizontal"].clone()), (json!("horizontal"), json!("hug")), "{frame}");
    let xs: Vec<f64> = frame["children"].as_array().unwrap().iter().map(|c| c["x"].as_f64().unwrap()).collect();
    assert_eq!(xs, [0.0, 40.0, 80.0], "laid out in a row");
    survives_save_and_reopen(&mut s, "auto-layout");
}

#[test]
fn fills_strokes_effects_and_styles_survive_save_and_reopen() {
    let mut s = Session::new();
    let r = node(&ok(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 100, "height": 100})));
    let v = node(&ok(&mut s, "shape.rectangle", json!({"x": 200, "y": 0, "width": 100, "height": 100})));
    ok(&mut s, "fill.set", json!({"ids": [r], "color": {"rgb": "#FF0000"}}));
    ok(&mut s, "stroke.add", json!({"ids": [r], "color": {"rgb": "#0000FF"}}));
    ok(&mut s, "effect.add", json!({"ids": [r], "kind": "dropShadow"}));
    ok(&mut s, "style.add", json!({"kind": "paint", "name": "Brand/Blue", "value": {"rgb": "#0D6EFD"}}));
    ok(&mut s, "style.apply", json!({"ids": [v], "style": "Brand/Blue"}));
    let rect = inspect(&s, r).to_string();
    assert!(rect.contains("dropShadow") || rect.contains("DROP_SHADOW"), "{rect}");
    assert!(inspect(&s, r).to_string().contains("#0000FF"), "the stroke");
    let styled = inspect(&s, v);
    assert_eq!((styled["styles"]["fill"].is_string(), styled["fills"][0]["color"].clone()), (true, json!({"rgb": "#0D6EFD"})), "{styled}");
    survives_save_and_reopen(&mut s, "paints-and-styles");
}

#[test]
fn vectors_pages_and_guides_survive_save_and_reopen() {
    let mut s = Session::new();
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 400, "height": 400})));
    ok(&mut s, "vector.add", json!({"path": "M0 0 C50 -50 150 -50 200 0", "x": 40, "y": 100}));
    ok(&mut s, "guide.add", json!({"frame": f, "vertical": true, "offset": 40}));
    ok(&mut s, "page.add", json!({"name": "Two"}));
    ok(&mut s, "shape.ellipse", json!({"x": 10, "y": 10, "width": 20, "height": 20}));
    assert_eq!(s.doc().unwrap().pages.len(), 2);
    survives_save_and_reopen(&mut s, "vectors-pages");
}

#[test]
fn variables_survive_save_and_reopen() {
    let mut s = Session::new();
    let r = node(&ok(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 100, "height": 100})));
    ok(&mut s, "variable.addCollection", json!({"name": "Tokens"}));
    ok(&mut s, "variable.add", json!({"collection": "Tokens", "name": "radius/sm", "kind": "number", "value": 4}));
    ok(&mut s, "variable.bind", json!({"ids": [r], "field": "cornerRadius", "variable": "radius/sm"}));
    let rect = inspect(&s, r);
    assert_eq!((rect["boundVariables"]["cornerRadius"].is_string(), rect["cornerRadius"].as_f64()), (true, Some(4.0)), "{rect}");
    survives_save_and_reopen(&mut s, "variables");
}

/// The design saved to bytes and opened again in a new session, to compare what a command that
/// only reads answers before the save with what it answers after the reopen.
fn reopened(s: &Session) -> Session {
    let name = s.doc().unwrap().name.clone();
    let bytes = crate::cmd::file::file_bytes(s.ds().unwrap()).unwrap();
    let mut again = Session::empty();
    let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
    ok(&mut again, "file.open", json!({"name": format!("{name}.kdesign"), "data": data}));
    again
}

/// A layer as the document stores it, for what the inspect readout leaves out (flips, line ends,
/// image fills, layout tracks).
fn stored(s: &Session, id: NodeId) -> kition_design_doc::Node {
    s.doc().unwrap().node(id).unwrap().clone()
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    node(&ok(s, "shape.rectangle", json!({"x": x, "y": y, "width": w, "height": h})))
}

fn xy(s: &Session, id: NodeId) -> (f64, f64) {
    let v = inspect(s, id);
    (v["x"].as_f64().unwrap(), v["y"].as_f64().unwrap())
}

#[test]
fn shape_primitives_survive_save_and_reopen() {
    let mut s = Session::new();
    let r = rect(&mut s, 0.0, 0.0, 120.0, 80.0);
    let e = node(&ok(&mut s, "shape.ellipse", json!({"x": 140, "y": 0, "width": 60, "height": 40})));
    let p = node(&ok(&mut s, "shape.polygon", json!({"x": 0, "y": 100, "width": 80, "height": 80, "props": {"pointCount": 6}})));
    let st = node(&ok(&mut s, "shape.star", json!({"x": 100, "y": 100, "width": 80, "height": 80, "props": {"pointCount": 7, "innerRadius": 0.5}})));
    let l = node(&ok(&mut s, "shape.line", json!({"x": 0, "y": 220, "width": 150, "props": {"rotation": 45}})));
    let a = node(&ok(&mut s, "shape.arrow", json!({"x": 0, "y": 300, "width": 90})));
    let box_of = |s: &Session, id: NodeId| {
        let v = inspect(s, id);
        (v["kind"].as_str().unwrap().to_string(), v["width"].as_f64().unwrap(), v["height"].as_f64().unwrap())
    };
    assert_eq!(box_of(&s, r), ("rectangle".into(), 120.0, 80.0));
    assert_eq!(box_of(&s, e), ("ellipse".into(), 60.0, 40.0));
    assert_eq!(box_of(&s, p), ("polygon".into(), 80.0, 80.0));
    assert_eq!(inspect(&s, p)["pointCount"], 6, "{}", inspect(&s, p));
    let star = inspect(&s, st);
    assert_eq!((star["kind"].clone(), star["pointCount"].clone(), star["innerRadius"].as_f64()), (json!("star"), json!(7), Some(0.5)), "{star}");
    let line = inspect(&s, l);
    assert_eq!((line["kind"].clone(), line["width"].as_f64(), line["rotation"].as_f64()), (json!("line"), Some(150.0), Some(45.0)), "{line}");
    assert_eq!(box_of(&s, a), ("line".into(), 90.0, 0.0));
    assert_eq!(stored(&s, a).stroke.cap_end, kition_design_doc::StrokeCap::LineArrow, "an arrow is a line ending in an arrowhead");
    survives_save_and_reopen(&mut s, "shape-primitives");
}

#[test]
fn frames_groups_masks_and_sections_survive_save_and_reopen() {
    let mut s = Session::new();
    let doc_has = |s: &Session, id: NodeId| s.doc().unwrap().contains(id);
    let kind = |s: &Session, id: NodeId| inspect(s, id)["kind"].as_str().unwrap().to_string();

    // frame.add with a preset from frame.presets, then swap its orientation and make it the thumbnail.
    let presets = ok(&mut s, "frame.presets", json!({}));
    assert!(presets.as_array().unwrap().iter().any(|p| p["name"] == "Slide 4:3" && p["width"] == 1024.0 && p["height"] == 768.0), "{presets}");
    let slide = node(&ok(&mut s, "frame.add", json!({"preset": "Slide 4:3", "x": 0, "y": 0})));
    let info = inspect(&s, slide);
    assert_eq!((info["name"].clone(), info["width"].as_f64(), info["height"].as_f64()), (json!("Slide 4:3"), Some(1024.0), Some(768.0)), "{info}");
    ok(&mut s, "frame.swapOrientation", json!({"ids": [slide]}));
    assert_eq!((inspect(&s, slide)["width"].as_f64(), inspect(&s, slide)["height"].as_f64()), (Some(768.0), Some(1024.0)));
    ok(&mut s, "object.setThumbnail", json!({"id": slide}));
    assert_eq!(inspect(&s, slide)["pluginData"]["kition-design.thumbnail"], "true", "{}", inspect(&s, slide));

    // Group, then ungroup: the group goes and its layers stay on the page.
    let page = s.page().unwrap();
    let (a, b) = (rect(&mut s, 1200.0, 0.0, 40.0, 40.0), rect(&mut s, 1260.0, 0.0, 40.0, 40.0));
    let g = node(&ok(&mut s, "arrange.group", json!({"ids": [a, b], "name": "Pair"})));
    assert_eq!((kind(&s, g), inspect(&s, g)["name"].clone(), inspect(&s, g)["childCount"].clone()), ("group".into(), json!("Pair"), json!(2)));
    ok(&mut s, "arrange.ungroup", json!({"ids": [g]}));
    assert!(!doc_has(&s, g));
    assert_eq!((stored(&s, a).parent, stored(&s, b).parent), (Some(page), Some(page)));

    // Frame selection, then remove the frame.
    let (c, d) = (rect(&mut s, 1200.0, 100.0, 40.0, 40.0), rect(&mut s, 1260.0, 100.0, 40.0, 40.0));
    let f = node(&ok(&mut s, "object.frameSelection", json!({"ids": [c, d], "name": "Wrapper"})));
    let framed = inspect(&s, f);
    assert_eq!((framed["kind"].clone(), framed["clip"].clone(), framed["childCount"].clone()), (json!("frame"), json!(true), json!(2)), "{framed}");
    ok(&mut s, "object.removeFrame", json!({"ids": [f]}));
    assert!(!doc_has(&s, f));
    assert_eq!(stored(&s, c).parent, Some(page));

    // Resize to fit: the frame shrinks to its child, which stays where it is on the page.
    let fit = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 1100, "width": 400, "height": 400})));
    let inner = node(&ok(&mut s, "shape.rectangle", json!({"parent": fit, "x": 50, "y": 60, "width": 100, "height": 80})));
    ok(&mut s, "object.resizeToFit", json!({"ids": [fit]}));
    let fitted = inspect(&s, fit);
    assert_eq!(
        (fitted["x"].as_f64(), fitted["y"].as_f64(), fitted["width"].as_f64(), fitted["height"].as_f64()),
        (Some(50.0), Some(1160.0), Some(100.0), Some(80.0)),
        "{fitted}"
    );
    assert_eq!(xy(&s, inner), (0.0, 0.0));

    // Use as mask: two layers become a mask group whose bottom layer masks; a second mask is released.
    let (m, shown) = (rect(&mut s, 0.0, 1600.0, 100.0, 100.0), rect(&mut s, 20.0, 1620.0, 100.0, 100.0));
    let mg = node(&ok(&mut s, "object.mask", json!({"ids": [m, shown]})));
    assert_eq!((kind(&s, mg), inspect(&s, mg)["name"].clone()), ("group".into(), json!("Mask group")));
    assert_eq!(inspect(&s, m)["isMask"], true, "{}", inspect(&s, m));
    let lone = rect(&mut s, 200.0, 1600.0, 100.0, 100.0);
    ok(&mut s, "object.mask", json!({"ids": [lone]}));
    assert_eq!(inspect(&s, lone)["isMask"], true);
    ok(&mut s, "object.releaseMask", json!({"ids": [lone]}));
    assert!(inspect(&s, lone)["isMask"].is_null(), "{}", inspect(&s, lone));

    // Convert a frame to a group, a group to a frame and a frame to a section.
    let to_group = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 1800, "width": 200, "height": 100})));
    ok(&mut s, "shape.ellipse", json!({"parent": to_group, "x": 10, "y": 10, "width": 30, "height": 30}));
    ok(&mut s, "object.convertToGroup", json!({"ids": [to_group]}));
    assert_eq!(kind(&s, to_group), "group");
    let (e1, e2) = (rect(&mut s, 300.0, 1800.0, 30.0, 30.0), rect(&mut s, 350.0, 1800.0, 30.0, 30.0));
    let to_frame = node(&ok(&mut s, "arrange.group", json!({"ids": [e1, e2]})));
    ok(&mut s, "object.convertToFrame", json!({"ids": [to_frame]}));
    assert_eq!((kind(&s, to_frame), inspect(&s, to_frame)["clip"].clone()), ("frame".into(), json!(false)));
    let to_section = node(&ok(&mut s, "frame.add", json!({"x": 600, "y": 1800, "width": 200, "height": 100})));
    ok(&mut s, "shape.rectangle", json!({"parent": to_section, "x": 10, "y": 10, "width": 30, "height": 30}));
    ok(&mut s, "object.convertToSection", json!({"ids": [to_section]}));
    assert_eq!((kind(&s, to_section), inspect(&s, to_section)["childCount"].clone()), ("section".into(), json!(1)));

    // Wrap two layers in a new section, then hide its contents.
    let (w1, w2) = (rect(&mut s, 0.0, 2100.0, 50.0, 50.0), rect(&mut s, 100.0, 2100.0, 50.0, 50.0));
    let sec = node(&ok(&mut s, "object.wrapInSection", json!({"ids": [w1, w2], "name": "Board"})));
    let section = inspect(&s, sec);
    assert_eq!(
        (section["kind"].clone(), section["name"].clone(), section["childCount"].clone()),
        (json!("section"), json!("Board"), json!(2)),
        "{section}"
    );
    ok(&mut s, "section.toggleContents", json!({"ids": [sec], "hidden": true}));
    assert_eq!(inspect(&s, sec)["sectionContentsHidden"], true);

    // Move a layer to another page.
    let moved = rect(&mut s, 0.0, 2400.0, 60.0, 60.0);
    let two = node(&ok(&mut s, "page.add", json!({"name": "Two"})));
    ok(&mut s, "object.moveToPage", json!({"ids": [moved], "page": two}));
    assert_eq!(s.doc().unwrap().page_of(moved), Some(two));

    // frame.presets only reads: it answers the same after the reopen.
    assert_eq!(ok(&mut reopened(&s), "frame.presets", json!({})), presets);
    survives_save_and_reopen(&mut s, "frames-groups-sections");
}

#[test]
fn object_menu_edits_survive_save_and_reopen() {
    let mut s = Session::new();
    let coeffs = |s: &Session, id: NodeId| stored(s, id).transform.as_coeffs();

    // Flips and quarter turns.
    let fh = rect(&mut s, 0.0, 0.0, 60.0, 30.0);
    let fv = rect(&mut s, 100.0, 0.0, 60.0, 30.0);
    let half = rect(&mut s, 200.0, 0.0, 60.0, 30.0);
    let left = rect(&mut s, 300.0, 0.0, 60.0, 30.0);
    let right = rect(&mut s, 400.0, 0.0, 60.0, 30.0);
    ok(&mut s, "object.flipH", json!({"ids": [fh]}));
    ok(&mut s, "object.flipV", json!({"ids": [fv]}));
    ok(&mut s, "object.rotate180", json!({"ids": [half]}));
    ok(&mut s, "object.rotateLeft", json!({"ids": [left]}));
    ok(&mut s, "object.rotateRight", json!({"ids": [right]}));
    let [a, b, c, d, ..] = coeffs(&s, fh);
    assert_eq!((a, b, c, d), (-1.0, 0.0, 0.0, 1.0), "mirrored left to right");
    let [a, b, c, d, ..] = coeffs(&s, fv);
    assert_eq!((a, b, c, d), (1.0, 0.0, 0.0, -1.0), "mirrored top to bottom");
    assert_eq!(inspect(&s, half)["rotation"].as_f64().map(f64::abs), Some(180.0), "{}", inspect(&s, half));
    assert_eq!(inspect(&s, left)["rotation"].as_f64(), Some(-90.0), "{}", inspect(&s, left));
    assert_eq!(inspect(&s, right)["rotation"].as_f64(), Some(90.0), "{}", inspect(&s, right));

    // Rasterize: the layer becomes a rectangle filled with its picture.
    let shape = node(&ok(&mut s, "shape.ellipse", json!({"x": 0, "y": 100, "width": 20, "height": 20, "props": {"fill": {"rgb": "#FF0000"}}})));
    let raster = ok(&mut s, "object.rasterize", json!({"ids": [shape], "scale": 1}));
    let raster = id_of(&raster["ids"][0]).unwrap_or_else(|| panic!("no raster in {raster}"));
    assert!(!s.doc().unwrap().contains(shape));
    let pixels = stored(&s, raster);
    assert!(
        matches!(pixels.kind, kition_design_doc::NodeKind::Rectangle)
            && matches!(pixels.fills.first().map(|f| &f.kind), Some(kition_design_color::PaintKind::Image(_))),
        "{}",
        inspect(&s, raster)
    );

    // Hide, lock, fills and strokes, names and opacity.
    let hidden = rect(&mut s, 0.0, 200.0, 40.0, 40.0);
    let locked = rect(&mut s, 100.0, 200.0, 40.0, 40.0);
    ok(&mut s, "object.toggleVisible", json!({"ids": [hidden], "hidden": true}));
    ok(&mut s, "object.toggleLock", json!({"ids": [locked], "locked": true}));
    assert_eq!((inspect(&s, hidden)["hidden"].clone(), inspect(&s, locked)["locked"].clone()), (json!(true), json!(true)));
    let no_fill = rect(&mut s, 0.0, 300.0, 40.0, 40.0);
    let no_stroke = rect(&mut s, 100.0, 300.0, 40.0, 40.0);
    let swapped = rect(&mut s, 200.0, 300.0, 40.0, 40.0);
    ok(&mut s, "stroke.add", json!({"ids": [no_stroke]}));
    assert!(inspect(&s, no_fill)["fills"].is_array() && inspect(&s, no_stroke)["strokes"].is_array());
    ok(&mut s, "object.removeFill", json!({"ids": [no_fill]}));
    ok(&mut s, "object.removeStroke", json!({"ids": [no_stroke]}));
    assert!(inspect(&s, no_fill)["fills"].is_null(), "{}", inspect(&s, no_fill));
    assert!(inspect(&s, no_stroke)["strokes"].is_null(), "{}", inspect(&s, no_stroke));
    let fill_before = stored(&s, swapped).fills;
    ok(&mut s, "object.swapFillStroke", json!({"ids": [swapped]}));
    let after = stored(&s, swapped);
    assert_eq!((after.fills.is_empty(), after.strokes.clone()), (true, fill_before), "the fill became the stroke");
    ok(&mut s, "object.rename", json!({"ids": [hidden], "name": "Hidden square"}));
    assert_eq!(inspect(&s, hidden)["name"], "Hidden square");
    let tiles: Vec<NodeId> = (0..3).map(|i| rect(&mut s, f64::from(i) * 50.0, 400.0, 40.0, 40.0)).collect();
    ok(&mut s, "object.batchRename", json!({"ids": tiles, "name": "Tile $n"}));
    let names: Vec<Value> = tiles.iter().map(|t| inspect(&s, *t)["name"].clone()).collect();
    assert_eq!(names, [json!("Tile 1"), json!("Tile 2"), json!("Tile 3")]);
    ok(&mut s, "object.opacityKeys", json!({"ids": [tiles[0]], "digits": "5"}));
    assert_eq!(inspect(&s, tiles[0])["opacity"].as_f64(), Some(0.5));

    // Hide other layers: every top-level layer but the selected one is hidden.
    let kept = rect(&mut s, 0.0, 500.0, 40.0, 40.0);
    ok(&mut s, "select.set", json!({"ids": [kept]}));
    ok(&mut s, "object.hideOthers", json!({}));
    assert!(inspect(&s, kept)["hidden"].is_null());
    assert!(tiles.iter().chain([&fh, &raster, &swapped]).all(|t| inspect(&s, *t)["hidden"] == true), "the others are hidden");
    survives_save_and_reopen(&mut s, "object-menu-edits");
}

#[test]
fn layer_order_alignment_and_spacing_survive_save_and_reopen() {
    let mut s = Session::new();
    // Stacking order inside a frame (bottom first).
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 400, "height": 300})));
    let r: Vec<NodeId> =
        (0..4).map(|i| node(&ok(&mut s, "shape.rectangle", json!({"parent": f, "x": i * 30, "y": i * 30, "width": 60, "height": 60})))).collect();
    let order = |s: &Session| stored(s, f).children;
    ok(&mut s, "arrange.bringToFront", json!({"ids": [r[0]]}));
    assert_eq!(order(&s), [r[1], r[2], r[3], r[0]]);
    ok(&mut s, "arrange.sendToBack", json!({"ids": [r[3]]}));
    assert_eq!(order(&s), [r[3], r[1], r[2], r[0]]);
    ok(&mut s, "arrange.bringForward", json!({"ids": [r[1]]}));
    assert_eq!(order(&s), [r[3], r[2], r[1], r[0]]);
    ok(&mut s, "arrange.sendBackward", json!({"ids": [r[0]]}));
    assert_eq!(order(&s), [r[3], r[2], r[0], r[1]]);

    // Align two layers to their combined bounds.
    let a = rect(&mut s, 0.0, 400.0, 40.0, 40.0);
    let b = rect(&mut s, 100.0, 460.0, 80.0, 20.0);
    ok(&mut s, "align.left", json!({"ids": [a, b]}));
    assert_eq!((xy(&s, a).0, xy(&s, b).0), (0.0, 0.0));
    ok(&mut s, "align.right", json!({"ids": [a, b]}));
    assert_eq!((xy(&s, a).0, xy(&s, b).0), (40.0, 0.0));
    ok(&mut s, "align.hcenter", json!({"ids": [a, b]}));
    assert_eq!((xy(&s, a).0, xy(&s, b).0), (20.0, 0.0));
    ok(&mut s, "align.top", json!({"ids": [a, b]}));
    assert_eq!((xy(&s, a).1, xy(&s, b).1), (400.0, 400.0));
    ok(&mut s, "align.bottom", json!({"ids": [a, b]}));
    assert_eq!((xy(&s, a).1, xy(&s, b).1), (400.0, 420.0));
    ok(&mut s, "align.vcenter", json!({"ids": [a, b]}));
    assert_eq!((xy(&s, a).1, xy(&s, b).1), (400.0, 410.0));

    // Distribute, then pack, three layers in a row and three in a column.
    let row = [rect(&mut s, 0.0, 600.0, 20.0, 20.0), rect(&mut s, 30.0, 600.0, 20.0, 20.0), rect(&mut s, 100.0, 600.0, 20.0, 20.0)];
    let col = [rect(&mut s, 300.0, 700.0, 20.0, 20.0), rect(&mut s, 300.0, 710.0, 20.0, 20.0), rect(&mut s, 300.0, 800.0, 20.0, 20.0)];
    ok(&mut s, "distribute.horizontal", json!({"ids": row}));
    assert_eq!(row.map(|i| xy(&s, i).0), [0.0, 50.0, 100.0]);
    ok(&mut s, "distribute.vertical", json!({"ids": col}));
    assert_eq!(col.map(|i| xy(&s, i).1), [700.0, 750.0, 800.0]);
    ok(&mut s, "arrange.packH", json!({"ids": row}));
    assert_eq!(row.map(|i| xy(&s, i).0), [0.0, 20.0, 40.0]);
    ok(&mut s, "arrange.packV", json!({"ids": col}));
    assert_eq!(col.map(|i| xy(&s, i).1), [700.0, 720.0, 740.0]);

    // Tidy up two layers into one row 10 apart.
    let t1 = rect(&mut s, 0.0, 900.0, 30.0, 30.0);
    let t2 = rect(&mut s, 45.0, 905.0, 30.0, 30.0);
    ok(&mut s, "arrange.tidy", json!({"ids": [t1, t2], "spacing": 10}));
    assert_eq!((xy(&s, t1), xy(&s, t2)), ((0.0, 900.0), (40.0, 900.0)));

    // Round to pixels.
    let px = rect(&mut s, 10.4, 1000.6, 20.5, 19.4);
    ok(&mut s, "arrange.roundToPixels", json!({"ids": [px]}));
    let rounded = inspect(&s, px);
    assert_eq!(
        (rounded["x"].as_f64(), rounded["y"].as_f64(), rounded["width"].as_f64(), rounded["height"].as_f64()),
        (Some(10.0), Some(1001.0), Some(21.0), Some(19.0)),
        "{rounded}"
    );

    // Spacing: the gaps of a row become 12.
    let g = [rect(&mut s, 0.0, 1100.0, 50.0, 40.0), rect(&mut s, 70.0, 1100.0, 50.0, 40.0), rect(&mut s, 140.0, 1100.0, 50.0, 40.0)];
    ok(&mut s, "arrange.spacing", json!({"ids": g, "horizontal": 12}));
    assert_eq!(g.map(|i| xy(&s, i).0), [0.0, 62.0, 124.0]);

    // Reorder: the first of a row takes the last one's place, the others close up.
    let h = [rect(&mut s, 0.0, 1200.0, 40.0, 30.0), rect(&mut s, 50.0, 1200.0, 60.0, 30.0), rect(&mut s, 120.0, 1200.0, 20.0, 30.0)];
    ok(&mut s, "arrange.reorder", json!({"ids": h, "source": h[0], "target": h[2]}));
    assert_eq!(h.map(|i| xy(&s, i)), [(100.0, 1200.0), (0.0, 1200.0), (70.0, 1200.0)]);
    survives_save_and_reopen(&mut s, "arrange");
}

#[test]
fn nudges_moves_rotations_and_resizes_survive_save_and_reopen() {
    let mut s = Session::new();
    let r = rect(&mut s, 0.0, 0.0, 100.0, 50.0);
    ok(&mut s, "transform.nudge", json!({"ids": [r], "dx": 1, "dy": 0}));
    assert_eq!(xy(&s, r), (1.0, 0.0));
    ok(&mut s, "transform.nudge", json!({"ids": [r], "dx": 0, "dy": 1, "big": true}));
    assert_eq!(xy(&s, r), (1.0, 10.0));
    ok(&mut s, "transform.nudgeSize", json!({"ids": [r], "dw": 1, "dh": 0, "big": true}));
    ok(&mut s, "transform.nudgeSize", json!({"ids": [r], "dw": 0, "dh": 1}));
    let grown = inspect(&s, r);
    assert_eq!((grown["width"].as_f64(), grown["height"].as_f64()), (Some(110.0), Some(51.0)), "{grown}");
    ok(&mut s, "transform.move", json!({"ids": [r], "dx": 20, "dy": 30}));
    assert_eq!(xy(&s, r), (21.0, 40.0));
    ok(&mut s, "transform.moveTo", json!({"ids": [r], "x": 200, "y": 300}));
    assert_eq!(xy(&s, r), (200.0, 300.0));

    let turned = rect(&mut s, 0.0, 400.0, 100.0, 50.0);
    ok(&mut s, "transform.rotate", json!({"ids": [turned], "degrees": 30}));
    assert_eq!(inspect(&s, turned)["rotation"].as_f64(), Some(30.0), "{}", inspect(&s, turned));

    let scaled = rect(&mut s, 0.0, 600.0, 40.0, 20.0);
    ok(&mut s, "stroke.add", json!({"ids": [scaled]}));
    let weight = inspect(&s, scaled)["strokeWeight"].as_f64().unwrap();
    ok(&mut s, "transform.scale", json!({"ids": [scaled], "factor": 2}));
    let big = inspect(&s, scaled);
    assert_eq!(
        (big["x"].as_f64(), big["y"].as_f64(), big["width"].as_f64(), big["height"].as_f64(), big["strokeWeight"].as_f64()),
        (Some(0.0), Some(600.0), Some(80.0), Some(40.0), Some(weight * 2.0)),
        "{big}"
    );

    let sized = rect(&mut s, 0.0, 800.0, 100.0, 50.0);
    ok(&mut s, "transform.resize", json!({"ids": [sized], "width": 80, "height": 40, "origin": "center"}));
    let resized = inspect(&s, sized);
    assert_eq!(
        (resized["x"].as_f64(), resized["y"].as_f64(), resized["width"].as_f64(), resized["height"].as_f64()),
        (Some(10.0), Some(805.0), Some(80.0), Some(40.0)),
        "{resized}"
    );
    survives_save_and_reopen(&mut s, "transform");
}

#[test]
fn auto_layout_and_layout_grids_survive_save_and_reopen() {
    use kition_design_doc::{GridKind, GridTrack, LayoutMode};
    let mut s = Session::new();
    let layout = |s: &Session, f: NodeId| stored(s, f).layout;

    // layout.add with a direction: three layers side by side are stacked instead.
    let col = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 300, "height": 200})));
    let kids: Vec<NodeId> =
        (0..3).map(|i| node(&ok(&mut s, "shape.rectangle", json!({"parent": col, "x": 10 + i * 50, "y": 10, "width": 40, "height": 30})))).collect();
    ok(&mut s, "layout.add", json!({"ids": [col], "direction": "vertical"}));
    assert_eq!(layout(&s, col).map(|l| l.mode), Some(LayoutMode::Vertical));
    let ys: Vec<f64> = kids.iter().map(|k| xy(&s, *k).1).collect();
    assert_eq!(ys, [10.0, 50.0, 90.0], "stacked 10 apart");

    // layout.suggest infers the direction and the gap from where the layers are.
    let sug = node(&ok(&mut s, "frame.add", json!({"x": 400, "y": 0, "width": 200, "height": 300})));
    ok(&mut s, "shape.rectangle", json!({"parent": sug, "x": 20, "y": 20, "width": 60, "height": 40}));
    ok(&mut s, "shape.rectangle", json!({"parent": sug, "x": 20, "y": 80, "width": 60, "height": 40}));
    ok(&mut s, "layout.suggest", json!({"ids": [sug]}));
    let suggested = layout(&s, sug).unwrap();
    assert_eq!((suggested.mode, suggested.gap), (LayoutMode::Vertical, 20.0));

    // layout.remove.
    let plain = node(&ok(&mut s, "frame.add", json!({"x": 700, "y": 0, "width": 200, "height": 100, "props": {"layout": "horizontal"}})));
    ok(&mut s, "shape.rectangle", json!({"parent": plain, "x": 0, "y": 0, "width": 40, "height": 40}));
    assert!(layout(&s, plain).is_some());
    ok(&mut s, "layout.remove", json!({"ids": [plain]}));
    assert!(layout(&s, plain).is_none());
    assert!(inspect(&s, plain)["layout"].is_null());

    // Layout grids: add, move, remove.
    let gf = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 400, "width": 400, "height": 300})));
    let kinds = |s: &Session| stored(s, gf).grids.iter().map(|g| g.kind).collect::<Vec<_>>();
    ok(&mut s, "grid.add", json!({"ids": [gf], "grid": {"kind": "columns", "count": 4, "gutter": 16}}));
    ok(&mut s, "grid.add", json!({"ids": [gf], "grid": {"kind": "rows", "count": 3, "gutter": 8}}));
    assert_eq!(kinds(&s), [GridKind::Columns, GridKind::Rows]);
    ok(&mut s, "grid.move", json!({"ids": [gf], "from": 0, "to": 1}));
    assert_eq!(kinds(&s), [GridKind::Rows, GridKind::Columns]);
    ok(&mut s, "grid.add", json!({"ids": [gf], "grid": {"kind": "grid", "size": 8}}));
    ok(&mut s, "grid.remove", json!({"ids": [gf], "index": 0}));
    assert_eq!(kinds(&s), [GridKind::Columns, GridKind::Grid]);
    let with_grids = stored(&s, gf);
    let columns = &with_grids.grids[0];
    assert_eq!((columns.count, columns.gutter), (4, 16.0));

    // Grid auto layout tracks.
    let grid = node(&ok(
        &mut s,
        "frame.add",
        json!({"x": 500, "y": 400, "width": 320, "height": 200, "props": {"layout": "grid", "gridColumns": 3, "columnGap": 10, "rowGap": 10}}),
    ));
    for _ in 0..3 {
        ok(&mut s, "shape.rectangle", json!({"parent": grid, "x": 0, "y": 0, "width": 20, "height": 20}));
    }
    ok(&mut s, "layout.setTrack", json!({"ids": [grid], "axis": "columns", "index": 1, "kind": "fixed", "value": 120}));
    ok(&mut s, "layout.setTrack", json!({"ids": [grid], "axis": "rows", "index": 0, "kind": "fill", "value": 2}));
    let tracks = layout(&s, grid).unwrap();
    assert_eq!(tracks.column_tracks.get(1), Some(&GridTrack::fixed(120.0)), "{:?}", tracks.column_tracks);
    assert_eq!(tracks.row_tracks.first(), Some(&GridTrack::fill(2.0)), "{:?}", tracks.row_tracks);
    survives_save_and_reopen(&mut s, "layout-and-grids");
}

#[test]
fn boolean_groups_and_shape_builder_survive_save_and_reopen() {
    use kition_design_doc::{BoolOp, NodeKind};
    let mut s = Session::new();
    let square = |s: &mut Session, x: f64, y: f64, fill: &str| {
        node(&ok(s, "shape.rectangle", json!({"x": x, "y": y, "width": 10, "height": 10, "props": {"fill": {"rgb": fill}}})))
    };
    let op = |s: &Session, g: NodeId| match stored(s, g).kind {
        NodeKind::BooleanOp { op } => Some(op),
        _ => None,
    };

    // The four boolean operations, each on a new pair of overlapping squares.
    let mut groups = Vec::new();
    for (i, cmd) in ["bool.union", "bool.subtract", "bool.intersect", "bool.exclude"].into_iter().enumerate() {
        let x = i as f64 * 50.0;
        let (a, b) = (square(&mut s, x, 0.0, "#FF0000"), square(&mut s, x + 5.0, 5.0, "#0000FF"));
        let g = node(&ok(&mut s, cmd, json!({"ids": [a, b]})));
        assert_eq!(inspect(&s, g)["childCount"], 2);
        groups.push((g, a, b));
    }
    let ops: Vec<Option<BoolOp>> = groups.iter().map(|(g, ..)| op(&s, *g)).collect();
    assert_eq!(ops, [Some(BoolOp::Union), Some(BoolOp::Subtract), Some(BoolOp::Intersect), Some(BoolOp::Exclude)]);
    // An operand inside a boolean group gets an operation of its own.
    let (_, _, top) = groups[0];
    ok(&mut s, "bool.exclude", json!({"ids": [top]}));
    assert_eq!(inspect(&s, top)["operandOperation"], "exclude", "{}", inspect(&s, top));

    // Flatten a boolean group into one vector.
    let (a, b) = (square(&mut s, 300.0, 0.0, "#00FF00"), square(&mut s, 305.0, 5.0, "#00FF00"));
    let g = node(&ok(&mut s, "bool.union", json!({"ids": [a, b]})));
    let flat = node(&ok(&mut s, "bool.flatten", json!({"ids": [g]})));
    assert!(!s.doc().unwrap().contains(g));
    assert_eq!(inspect(&s, flat)["kind"], "vector", "{}", inspect(&s, flat));

    // Shape builder: merge the overlap of two squares into a new shape.
    let (a, b) = (square(&mut s, 0.0, 600.0, "#FF0000"), square(&mut s, 5.0, 605.0, "#0000FF"));
    let merged = ok(&mut s, "shapeBuilder.merge", json!({"ids": [a, b], "points": [[7, 607]]}));
    let m = node(&merged);
    assert_eq!((inspect(&s, m)["width"].as_f64(), inspect(&s, m)["height"].as_f64()), (Some(5.0), Some(5.0)), "{}", inspect(&s, m));
    assert!(matches!(stored(&s, a).kind, NodeKind::Vector { .. }), "the square lost the overlap");
    // Shape builder: remove the overlap and the rest of the upper square.
    let (c, d) = (square(&mut s, 100.0, 600.0, "#FF0000"), square(&mut s, 105.0, 605.0, "#0000FF"));
    ok(&mut s, "shapeBuilder.remove", json!({"ids": [c, d], "points": [[107, 607], [112, 612]]}));
    assert!(!s.doc().unwrap().contains(d), "nothing was left of the upper square");
    assert!(matches!(stored(&s, c).kind, NodeKind::Vector { .. }));

    // shapeBuilder.regions only reads: it answers the same after the reopen.
    let (e, f) = (square(&mut s, 200.0, 600.0, "#FF0000"), square(&mut s, 205.0, 605.0, "#0000FF"));
    let regions = ok(&mut s, "shapeBuilder.regions", json!({"ids": [e, f]}));
    assert_eq!(regions["regions"].as_array().map(Vec::len), Some(3), "{regions}");
    assert_eq!(ok(&mut reopened(&s), "shapeBuilder.regions", json!({"ids": [e, f]})), regions);
    survives_save_and_reopen(&mut s, "booleans");
}
