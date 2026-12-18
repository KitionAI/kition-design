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

/// A small PNG (`w` × `h` px) as base64, the bytes `image.place` takes.
fn png(w: u32, h: u32) -> String {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
    base64::engine::general_purpose::STANDARD.encode(out.into_inner())
}

fn text_layer(s: &mut Session, text: &str, x: f64, y: f64) -> NodeId {
    node(&ok(s, "text.add", json!({"text": text, "x": x, "y": y})))
}

/// A text layer's text as the document stores it (styles, runs, paragraphs, path).
fn text_data(s: &Session, id: NodeId) -> kition_design_doc::TextData {
    stored(s, id).kind.text().cloned().unwrap_or_else(|| panic!("{id} is not text"))
}

fn network_of(s: &Session, id: NodeId) -> kition_design_doc::VectorNetwork {
    match stored(s, id).kind {
        kition_design_doc::NodeKind::Vector { network } => network,
        _ => panic!("{id} is not a vector"),
    }
}

/// The points of vector `id` on the page, in network order, rounded to a millionth.
fn page_points(s: &Session, id: NodeId) -> Vec<(f64, f64)> {
    let w = s.doc().unwrap().world_transform(id);
    let round = |v: f64| (v * 1e6).round() / 1e6;
    network_of(s, id)
        .vertices
        .iter()
        .map(|v| {
            let p = w * v.point();
            (round(p.x), round(p.y))
        })
        .collect()
}

/// The index of the point of vector `id` at page point (`x`, `y`).
fn point_at(s: &Session, id: NodeId, x: f64, y: f64) -> usize {
    let points = page_points(s, id);
    points.iter().position(|p| (p.0 - x).abs() < 1e-6 && (p.1 - y).abs() < 1e-6).unwrap_or_else(|| panic!("no point at ({x}, {y}) in {points:?}"))
}

/// The segment of vector `id` between page points `p` and `q`.
fn segment_between(s: &Session, id: NodeId, p: (f64, f64), q: (f64, f64)) -> usize {
    let (a, b) = (point_at(s, id, p.0, p.1), point_at(s, id, q.0, q.1));
    let net = network_of(s, id);
    net.segments.iter().position(|g| (g.a, g.b) == (a, b) || (g.a, g.b) == (b, a)).unwrap_or_else(|| panic!("no segment {p:?}-{q:?} in {net:?}"))
}

fn near(a: Option<(f64, f64)>, b: (f64, f64)) -> bool {
    a.is_some_and(|a| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6)
}

#[test]
fn fills_and_strokes_survive_save_and_reopen() {
    use kition_design_color::{Paint, PaintKind};
    fn hexes(paints: &[Paint]) -> Vec<String> {
        paints.iter().map(|p| p.solid_color().map(|c| c.to_hex()).unwrap_or_default()).collect()
    }
    fn opacities(paints: &[Paint]) -> Vec<f32> {
        paints.iter().map(|p| p.opacity).collect()
    }
    let mut s = Session::new();

    // Fills: set, add, set one by index, move, remove.
    let a = rect(&mut s, 0.0, 0.0, 40.0, 40.0);
    ok(&mut s, "fill.set", json!({"ids": [a], "color": {"rgb": "#FFFF00"}}));
    assert_eq!(hexes(&stored(&s, a).fills), ["FFFF00"]);
    ok(&mut s, "fill.add", json!({"ids": [a], "color": {"rgb": "#00FF00"}}));
    ok(&mut s, "fill.set", json!({"ids": [a], "index": 1, "color": {"rgb": "#FF0000"}, "opacity": 0.5}));
    ok(&mut s, "fill.add", json!({"ids": [a], "color": {"rgb": "#0000FF"}}));
    assert_eq!(hexes(&stored(&s, a).fills), ["FFFF00", "FF0000", "0000FF"]);
    ok(&mut s, "fill.move", json!({"ids": [a], "from": 2, "to": 0}));
    assert_eq!(hexes(&stored(&s, a).fills), ["0000FF", "FFFF00", "FF0000"]);
    ok(&mut s, "fill.remove", json!({"ids": [a], "index": 1}));
    let fills = stored(&s, a).fills;
    assert_eq!(hexes(&fills), ["0000FF", "FF0000"]);
    assert_eq!(opacities(&fills), [1.0, 0.5]);

    // Strokes: add (default black, then a colour), set one by index, move, add and remove.
    let b = rect(&mut s, 100.0, 0.0, 40.0, 40.0);
    ok(&mut s, "stroke.add", json!({"ids": [b]}));
    ok(&mut s, "stroke.add", json!({"ids": [b], "color": {"rgb": "#00FF00"}}));
    assert_eq!(hexes(&stored(&s, b).strokes), ["000000", "00FF00"]);
    ok(&mut s, "stroke.set", json!({"ids": [b], "index": 0, "color": {"rgb": "#FF00FF"}, "opacity": 0.25}));
    ok(&mut s, "stroke.move", json!({"ids": [b], "from": 0, "to": 1}));
    ok(&mut s, "stroke.add", json!({"ids": [b], "color": {"rgb": "#0000FF"}}));
    ok(&mut s, "stroke.remove", json!({"ids": [b], "index": 2}));
    let strokes = stored(&s, b).strokes;
    assert_eq!(hexes(&strokes), ["00FF00", "FF00FF"]);
    assert_eq!(opacities(&strokes), [1.0, 0.25]);

    // Copy a fill onto another layer; copy a stroke, which takes its weight along.
    let c = rect(&mut s, 200.0, 0.0, 40.0, 40.0);
    let copied_fill = ok(&mut s, "fill.copy", json!({"id": a, "index": 1}));
    ok(&mut s, "fill.paste", json!({"ids": [c]}));
    assert_eq!(stored(&s, c).fills.last(), stored(&s, a).fills.get(1));
    ok(&mut s, "node.set", json!({"id": b, "props": {"strokeWeight": 6}}));
    let copied_stroke = ok(&mut s, "stroke.copy", json!({"id": b, "index": 1}));
    let d = rect(&mut s, 300.0, 0.0, 40.0, 40.0);
    ok(&mut s, "stroke.paste", json!({"ids": [d]}));
    let pasted = stored(&s, d);
    assert_eq!(pasted.strokes.last(), stored(&s, b).strokes.get(1));
    assert_eq!(pasted.stroke.weight, 6.0);

    // A pattern fill tiling another layer.
    let tile = rect(&mut s, 400.0, 0.0, 10.0, 10.0);
    let e = rect(&mut s, 500.0, 0.0, 100.0, 100.0);
    ok(&mut s, "fill.pattern", json!({"ids": [e], "source": tile, "spacing": {"x": 10, "y": 10}, "tile": "horizontalHex"}));
    let top = stored(&s, e).fills.last().cloned().unwrap();
    assert!(matches!(&top.kind, PaintKind::Pattern(p) if p.source == tile.0 && p.spacing == (10.0, 10.0)), "{top:?}");

    // A width profile and a brush on two stroked paths.
    let line = node(&ok(&mut s, "vector.add", json!({"points": [[0, 200], [100, 200]], "closed": false})));
    ok(&mut s, "node.set", json!({"id": line, "props": {"strokes": [{"rgb": "#000000"}], "strokeWeight": 10}}));
    ok(&mut s, "stroke.widthProfile", json!({"ids": [line], "preset": "eye"}));
    assert_eq!(inspect(&s, line)["widthProfile"]["preset"], "eye", "{}", inspect(&s, line));
    let brushed = node(&ok(&mut s, "vector.add", json!({"points": [[0, 300], [100, 300]], "closed": false})));
    ok(&mut s, "stroke.brush", json!({"ids": [brushed], "preset": "dots", "spacing": 2}));
    let brush = inspect(&s, brushed)["brush"].clone();
    assert_eq!((brush["preset"].as_str(), brush["spacing"].as_f64()), (Some("dots"), Some(2.0)), "{brush}");
    assert!(!stored(&s, brushed).strokes.is_empty(), "a brush needs a stroke");

    // fill.copy, stroke.copy and paint.documentColors only read: they answer the same after the reopen.
    let page = s.page().unwrap();
    let colors = ok(&mut s, "paint.documentColors", json!({"page": page}));
    assert!(colors["colors"].as_array().is_some_and(|c| c.iter().any(|x| x["color"]["rgb"] == "#FF0000")), "{colors}");
    let mut again = reopened(&s);
    assert_eq!(ok(&mut again, "fill.copy", json!({"id": a, "index": 1})), copied_fill);
    assert_eq!(ok(&mut again, "stroke.copy", json!({"id": b, "index": 1})), copied_stroke);
    assert_eq!(ok(&mut again, "paint.documentColors", json!({"page": page})), colors);
    survives_save_and_reopen(&mut s, "fills-and-strokes");
}

#[test]
fn shadows_blurs_and_effects_survive_save_and_reopen() {
    let mut s = Session::new();
    let kinds = |s: &Session, id: NodeId| -> Vec<String> {
        inspect(s, id)["effects"].as_array().map(|a| a.iter().map(|e| e["kind"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
    };
    let a = rect(&mut s, 0.0, 0.0, 40.0, 40.0);
    for kind in ["dropShadow", "layerBlur", "noise"] {
        ok(&mut s, "effect.add", json!({"ids": [a], "kind": kind}));
    }
    assert_eq!(kinds(&s, a), ["dropShadow", "layerBlur", "noise"]);
    ok(&mut s, "effect.set", json!({"ids": [a], "index": 1, "effect": {"kind": "backgroundBlur", "radius": 8}}));
    assert_eq!(kinds(&s, a), ["dropShadow", "backgroundBlur", "noise"]);
    assert_eq!(inspect(&s, a)["effects"][1]["radius"].as_f64(), Some(8.0), "{}", inspect(&s, a));
    ok(&mut s, "effect.move", json!({"ids": [a], "from": 0, "to": 2}));
    assert_eq!(kinds(&s, a), ["backgroundBlur", "noise", "dropShadow"]);
    ok(&mut s, "effect.remove", json!({"ids": [a], "index": 1}));
    assert_eq!(kinds(&s, a), ["backgroundBlur", "dropShadow"]);

    // Copy an effect onto another layer.
    let copied = ok(&mut s, "effect.copy", json!({"id": a, "index": 0}));
    assert_eq!((copied["kind"].clone(), copied["radius"].as_f64()), (json!("backgroundBlur"), Some(8.0)), "{copied}");
    let b = rect(&mut s, 100.0, 0.0, 40.0, 40.0);
    ok(&mut s, "effect.add", json!({"ids": [b], "kind": "innerShadow"}));
    ok(&mut s, "effect.paste", json!({"ids": [b]}));
    assert_eq!(kinds(&s, b), ["innerShadow", "backgroundBlur"]);
    assert_eq!(stored(&s, b).effects[1], stored(&s, a).effects[0]);

    // effect.copy only reads: it answers the same after the reopen.
    assert_eq!(ok(&mut reopened(&s), "effect.copy", json!({"id": a, "index": 0})), copied);
    survives_save_and_reopen(&mut s, "effects");
}

#[test]
fn character_styles_survive_save_and_reopen() {
    use kition_design_doc::{LetterSpacing, LineHeight, TextCase, TextDecoration};
    let mut s = Session::new();
    let style = |s: &Session, id: NodeId| text_data(s, id).style_at(0).clone();

    // Bold, weight steps and italic.
    let w = text_layer(&mut s, "Weight", 0.0, 0.0);
    ok(&mut s, "format.bold", json!({"ids": [w]}));
    assert_eq!(style(&s, w).weight(), 700, "{}", style(&s, w).font_style);
    ok(&mut s, "text.weightUp", json!({"ids": [w]}));
    assert_eq!(style(&s, w).weight(), 800, "{}", style(&s, w).font_style);
    ok(&mut s, "text.weightDown", json!({"ids": [w]}));
    ok(&mut s, "text.weightDown", json!({"ids": [w]}));
    ok(&mut s, "format.italic", json!({"ids": [w]}));
    let st = style(&s, w);
    assert_eq!((st.weight(), st.italic()), (600, true), "{}", st.font_style);

    // Font size, line height and letter spacing steps.
    let sized = text_layer(&mut s, "Size", 0.0, 100.0);
    let size = style(&s, sized).font_size;
    ok(&mut s, "format.increaseFontSize", json!({"ids": [sized]}));
    ok(&mut s, "format.increaseFontSize", json!({"ids": [sized]}));
    ok(&mut s, "format.decreaseFontSize", json!({"ids": [sized]}));
    assert_eq!(style(&s, sized).font_size, size + 1.0);
    ok(&mut s, "text.lineHeightUp", json!({"ids": [sized]}));
    let LineHeight::Pixels(up) = style(&s, sized).line_height else { panic!("{:?}", style(&s, sized).line_height) };
    ok(&mut s, "text.lineHeightUp", json!({"ids": [sized]}));
    assert_eq!(style(&s, sized).line_height, LineHeight::Pixels(up + 1.0));
    ok(&mut s, "text.lineHeightDown", json!({"ids": [sized]}));
    assert_eq!(style(&s, sized).line_height, LineHeight::Pixels(up));
    ok(&mut s, "text.trackingUp", json!({"ids": [sized]}));
    let LetterSpacing::Percent(wide) = style(&s, sized).letter_spacing else { panic!("{:?}", style(&s, sized).letter_spacing) };
    ok(&mut s, "text.trackingUp", json!({"ids": [sized]}));
    assert_eq!(style(&s, sized).letter_spacing, LetterSpacing::Percent(wide + 1.0));
    ok(&mut s, "text.trackingDown", json!({"ids": [sized]}));
    assert_eq!(style(&s, sized).letter_spacing, LetterSpacing::Percent(wide));

    // Underline, strikethrough and the decoration command.
    let deco = text_layer(&mut s, "Lines", 0.0, 200.0);
    ok(&mut s, "format.underline", json!({"ids": [deco]}));
    assert_eq!(style(&s, deco).decoration, TextDecoration::Underline);
    ok(&mut s, "format.strikethrough", json!({"ids": [deco]}));
    assert_eq!(style(&s, deco).decoration, TextDecoration::Strikethrough);
    ok(&mut s, "text.decoration", json!({"ids": [deco], "decoration": "underline"}));
    assert_eq!(style(&s, deco).decoration, TextDecoration::Underline);

    // Letter case.
    let cased = text_layer(&mut s, "Case", 0.0, 300.0);
    for (cmd, case) in [
        ("text.caseUpper", TextCase::Upper),
        ("text.caseLower", TextCase::Lower),
        ("text.caseTitle", TextCase::Title),
        ("text.caseSmallCaps", TextCase::SmallCaps),
        ("text.caseOriginal", TextCase::Original),
    ] {
        ok(&mut s, cmd, json!({"ids": [cased]}));
        assert_eq!(style(&s, cased).case, case, "{cmd}");
    }
    ok(&mut s, "text.case", json!({"ids": [cased], "case": "upper"}));
    assert_eq!(style(&s, cased).case, TextCase::Upper);

    // A link, a styled range, new characters and a variable font axis.
    let linked = text_layer(&mut s, "Link", 0.0, 400.0);
    ok(&mut s, "text.link", json!({"ids": [linked], "url": "https://example.com/"}));
    assert_eq!(style(&s, linked).link.as_deref(), Some("https://example.com/"));
    let ranged = text_layer(&mut s, "Ranged text", 0.0, 500.0);
    ok(&mut s, "text.style", json!({"id": ranged, "start": 0, "end": 6, "fontSize": 30}));
    let t = text_data(&s, ranged);
    assert_eq!(t.style_at(0).font_size, 30.0);
    assert_ne!(t.style_at(7).font_size, 30.0, "only the range");
    let set = text_layer(&mut s, "Before", 0.0, 600.0);
    ok(&mut s, "text.set", json!({"id": set, "characters": "After"}));
    assert_eq!(text_data(&s, set).characters, "After");
    let axes = text_layer(&mut s, "Axes", 0.0, 700.0);
    ok(&mut s, "text.setVariations", json!({"ids": [axes], "variations": {"wght": 550}}));
    assert_eq!(style(&s, axes).variations.get("wght"), Some(&550.0));
    survives_save_and_reopen(&mut s, "character-styles");
}

#[test]
fn paragraphs_lists_and_text_on_paths_survive_save_and_reopen() {
    use kition_design_doc::{ListStyle, TextAlignH, TextAutoResize};
    let mut s = Session::new();
    let lists = |s: &Session, id: NodeId| -> Vec<(ListStyle, u8)> {
        let td = text_data(s, id);
        (0..td.characters.split('\n').count()).map(|p| (td.para_list(p).list, td.para_list(p).indent)).collect()
    };

    // Alignment.
    let aligned = text_layer(&mut s, "Aligned", 0.0, 0.0);
    for (cmd, align) in [
        ("format.alignCenter", TextAlignH::Center),
        ("format.justify", TextAlignH::Justify),
        ("format.alignLeft", TextAlignH::Left),
        ("format.alignRight", TextAlignH::Right),
    ] {
        ok(&mut s, cmd, json!({"ids": [aligned]}));
        assert_eq!(text_data(&s, aligned).align_h, align, "{cmd}");
    }

    // Lists.
    let bullets = text_layer(&mut s, "One\nTwo", 200.0, 0.0);
    ok(&mut s, "text.bulletList", json!({"ids": [bullets]}));
    assert_eq!(lists(&s, bullets), [(ListStyle::Bulleted, 0), (ListStyle::Bulleted, 0)]);
    let numbers = text_layer(&mut s, "One\nTwo", 400.0, 0.0);
    ok(&mut s, "text.numberList", json!({"ids": [numbers]}));
    assert_eq!(lists(&s, numbers), [(ListStyle::Numbered, 0), (ListStyle::Numbered, 0)]);
    let styled = text_layer(&mut s, "One\nTwo", 600.0, 0.0);
    ok(&mut s, "text.listStyle", json!({"ids": [styled], "style": "numbered"}));
    assert_eq!(lists(&s, styled), [(ListStyle::Numbered, 0), (ListStyle::Numbered, 0)]);

    // Paragraph indent and spacing, a line limit and OpenType features.
    let para = text_layer(&mut s, "Paragraph one\nParagraph two", 0.0, 200.0);
    ok(&mut s, "text.paragraphIndent", json!({"ids": [para], "indent": 12}));
    ok(&mut s, "text.paragraphSpacing", json!({"ids": [para], "spacing": 8}));
    ok(&mut s, "text.maxLines", json!({"ids": [para], "lines": 2}));
    ok(&mut s, "text.setFeatures", json!({"ids": [para], "features": {"liga": false, "tnum": true}}));
    let td = text_data(&s, para);
    assert_eq!((td.paragraph_indent, td.paragraph_spacing, td.max_lines, td.auto_resize), (12.0, 8.0, 2, TextAutoResize::Truncate));
    assert_eq!((td.features.get("liga").copied(), td.features.get("tnum").copied()), (Some(false), Some(true)));

    // Text on a path, its path options; another text put on a path and taken off again.
    let around = text_layer(&mut s, "Around", 0.0, 400.0);
    let curve = node(&ok(&mut s, "vector.add", json!({"path": "M0 0 C50 -50 150 -50 200 0", "x": 40, "y": 500})));
    assert_eq!(node(&ok(&mut s, "text.onPath", json!({"ids": [around, curve], "start": 0.25}))), around);
    assert!(!s.doc().unwrap().contains(curve), "the path layer became the text's path");
    ok(&mut s, "text.pathOptions", json!({"ids": [around], "start": 0.5, "flip": true}));
    let path = text_data(&s, around).path.unwrap_or_else(|| panic!("no text path"));
    assert_eq!((path.start, path.flip), (0.5, true));
    let off = text_layer(&mut s, "Off again", 300.0, 400.0);
    let ring = node(&ok(&mut s, "shape.ellipse", json!({"x": 300, "y": 500, "width": 100, "height": 100})));
    ok(&mut s, "text.onPath", json!({"text": off, "path": ring}));
    assert!(text_data(&s, off).path.is_some());
    ok(&mut s, "text.removeFromPath", json!({"ids": [off]}));
    let td = text_data(&s, off);
    assert!(td.path.is_none());
    assert_eq!(td.auto_resize, TextAutoResize::WidthAndHeight);
    survives_save_and_reopen(&mut s, "paragraphs-lists-paths");
}

#[test]
fn typed_text_and_list_levels_survive_save_and_reopen() {
    use kition_design_doc::ListStyle;
    let mut s = Session::new();
    let t = text_layer(&mut s, "One", 0.0, 0.0);

    // Type a new paragraph.
    ok(&mut s, "text.edit.begin", json!({"id": t, "caret": 3}));
    ok(&mut s, "text.edit.key", json!({"key": "Enter"}));
    ok(&mut s, "text.edit.insert", json!({"text": "Two"}));
    assert_eq!(text_data(&s, t).characters, "One\nTwo");

    // Both paragraphs become a bulleted list; the second goes two levels in and one back out.
    ok(&mut s, "text.edit.caret", json!({"index": 0}));
    ok(&mut s, "text.edit.caret", json!({"index": 7, "extend": true}));
    ok(&mut s, "text.bulletList", json!({}));
    ok(&mut s, "text.edit.caret", json!({"index": 5}));
    assert_eq!(ok(&mut s, "text.listIndent", json!({})), json!({"changed": true}));
    ok(&mut s, "text.edit.key", json!({"key": "Tab"}));
    assert_eq!(ok(&mut s, "text.listOutdent", json!({})), json!({"changed": true}));
    let td = text_data(&s, t);
    let levels = [td.para_list(0), td.para_list(1)].map(|p| (p.list, p.indent));
    assert_eq!(levels, [(ListStyle::Bulleted, 0), (ListStyle::Bulleted, 1)]);

    // The first word in bold, the second line in italic.
    ok(&mut s, "text.edit.selectWord", json!({"index": 1}));
    ok(&mut s, "format.bold", json!({}));
    ok(&mut s, "text.edit.selectLine", json!({"index": 5}));
    ok(&mut s, "format.italic", json!({}));

    // A composition is shown at the caret and is not in the text until it is committed.
    ok(&mut s, "text.edit.caret", json!({"index": 7}));
    ok(&mut s, "text.edit.preedit", json!({"text": "x"}));
    assert_eq!(text_data(&s, t).characters, "One\nTwo");
    ok(&mut s, "text.edit.preedit", json!({"text": ""}));
    assert_eq!(ok(&mut s, "text.edit.selection", json!({}))["id"], json!(t));
    ok(&mut s, "text.edit.end", json!({}));
    let td = text_data(&s, t);
    assert_eq!((td.style_at(0).weight(), td.style_at(0).italic()), (700, false));
    assert_eq!((td.style_at(5).weight(), td.style_at(5).italic()), (400, true));
    survives_save_and_reopen(&mut s, "typed-text");
}

#[test]
fn fitted_text_and_font_reads_survive_save_and_reopen() {
    // Index the system fonts first (as the text.fit tests do), so a scan started elsewhere cannot
    // change text.fonts between the two reads below.
    kition_design_text::scan_system_fonts();
    let mut s = Session::new();
    // text.fit: a fixed-width headline that cannot fit one line even at the floor takes the floor.
    let headline = node(&ok(
        &mut s,
        "text.add",
        json!({"text": "A headline far too long to fit on one line of this box", "x": 0, "y": 0, "props": {"fontSize": 40}}),
    ));
    ok(&mut s, "node.set", json!({"id": headline, "props": {"width": 100, "textAutoResize": "height"}}));
    let fitted = ok(&mut s, "text.fit", json!({"ids": [headline], "maxLines": 1, "minSize": 30}));
    assert_eq!(fitted["fitted"][0]["fits"], false, "{fitted}");
    assert_eq!(fitted["fitted"][0]["fontSize"].as_f64(), Some(30.0), "{fitted}");
    assert_eq!(text_data(&s, headline).style.font_size, 30.0);

    // A font the editor lacks; text.refit finds nothing measured in other fonts.
    ok(&mut s, "text.add", json!({"text": "Missing", "x": 0, "y": 200, "props": {"fontFamily": "Kition Missing Sans"}}));
    let report = ok(&mut s, "text.missingFonts", json!({}));
    assert!(report["families"].as_array().is_some_and(|f| f.iter().any(|m| m["family"] == "Kition Missing Sans" && m["layers"] == 1)), "{report}");
    assert_eq!(ok(&mut s, "text.refit", json!({})), json!({"refitted": []}));

    // text.missingFonts and text.fonts only read: they answer the same after the reopen.
    let fonts = ok(&mut s, "text.fonts", json!({}));
    let mut again = reopened(&s);
    assert_eq!(ok(&mut again, "text.missingFonts", json!({})), report);
    assert_eq!(ok(&mut again, "text.fonts", json!({})), fonts);
    survives_save_and_reopen(&mut s, "fitted-text");
}

#[test]
fn placed_and_adjusted_images_and_presets_survive_save_and_reopen() {
    use kition_design_color::{ImageFilters, PaintKind};
    let mut s = Session::new();
    let filters = |s: &Session, id: NodeId| -> Vec<ImageFilters> {
        stored(s, id)
            .fills
            .iter()
            .filter_map(|f| match &f.kind {
                PaintKind::Image(img) => Some(img.filters),
                _ => None,
            })
            .collect()
    };

    // Place an image as a layer, and on top of another layer's fills.
    let photo = node(&ok(&mut s, "image.place", json!({"data": png(4, 2), "name": "Photo", "x": 0, "y": 0, "width": 40, "height": 20})));
    let info = inspect(&s, photo);
    assert_eq!(
        (info["kind"].clone(), info["name"].clone(), info["width"].as_f64(), info["height"].as_f64()),
        (json!("rectangle"), json!("Photo"), Some(40.0), Some(20.0)),
        "{info}"
    );
    assert_eq!(filters(&s, photo).len(), 1, "an image fill");
    let r = rect(&mut s, 100.0, 0.0, 40.0, 40.0);
    ok(&mut s, "image.place", json!({"data": png(3, 3), "target": r}));
    let fills = stored(&s, r).fills;
    assert!(fills.len() == 2 && matches!(fills[1].kind, PaintKind::Image(_)), "the image goes on top of the fill");

    // Adjust with a built-in preset and a value over it.
    ok(&mut s, "image.adjust", json!({"ids": [photo], "preset": "warm", "filters": {"exposure": 0.25}}));
    let f = filters(&s, photo)[0];
    assert_eq!((f.temperature, f.exposure, f.saturation), (0.5, 0.25, 0.1));

    // Save two presets, delete one, adjust with the one left.
    let names = |s: &Session| s.doc().unwrap().image_presets.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    ok(&mut s, "image.savePreset", json!({"name": "Soft", "filters": {"contrast": -0.25}}));
    ok(&mut s, "image.savePreset", json!({"name": "From photo", "ids": [photo]}));
    assert_eq!(names(&s), ["Soft", "From photo"]);
    assert_eq!(s.doc().unwrap().image_presets[1].filters, filters(&s, photo)[0], "taken from the photo's image fill");
    ok(&mut s, "image.deletePreset", json!({"name": "From photo"}));
    assert_eq!(names(&s), ["Soft"]);
    ok(&mut s, "image.adjust", json!({"ids": [r], "preset": "Soft"}));
    assert_eq!(filters(&s, r)[0].contrast, -0.25);

    // image.presets only reads: it answers the same after the reopen.
    let presets = ok(&mut s, "image.presets", json!({}));
    assert_eq!(presets["saved"][0]["name"], "Soft", "{presets}");
    assert_eq!(ok(&mut reopened(&s), "image.presets", json!({})), presets);
    survives_save_and_reopen(&mut s, "images");
}

#[test]
fn vector_paths_survive_save_and_reopen() {
    use kition_design_doc::geom::Point;
    use kition_design_doc::{NodeKind, WindingRule};
    let mut s = Session::new();
    let counts = |s: &Session, id: NodeId| {
        let n = network_of(s, id);
        (n.vertices.len(), n.segments.len(), n.regions.len())
    };

    // vector.add from points (an open path); vector.reverse turns every segment round.
    let open = node(&ok(&mut s, "vector.add", json!({"points": [[0, 0], [100, 0], [100, 60]], "closed": false})));
    assert_eq!(counts(&s, open), (3, 2, 0));
    assert_eq!(page_points(&s, open), [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0)]);
    ok(&mut s, "vector.reverse", json!({"ids": [open]}));
    let ends: Vec<(usize, usize)> = network_of(&s, open).segments.iter().map(|g| (g.a, g.b)).collect();
    assert_eq!(ends, [(1, 0), (2, 1)]);

    // vector.join closes one open path, and puts two paths in one layer.
    let tri = node(&ok(&mut s, "vector.add", json!({"points": [[200, 0], [300, 0], [300, 60]], "closed": false})));
    ok(&mut s, "vector.join", json!({"ids": [tri]}));
    assert_eq!(counts(&s, tri), (3, 3, 1));
    let a = node(&ok(&mut s, "vector.add", json!({"points": [[0, 200], [100, 200]], "closed": false})));
    let b = node(&ok(&mut s, "vector.add", json!({"points": [[100, 200], [100, 300]], "closed": false})));
    let joined = node(&ok(&mut s, "vector.join", json!({"ids": [a, b]})));
    assert!(!s.doc().unwrap().contains(a) && !s.doc().unwrap().contains(b));
    assert_eq!(counts(&s, joined).1, 2, "both paths in one layer");

    // vector.flatten: a rectangle and an ellipse become one vector with both areas.
    let r = rect(&mut s, 400.0, 0.0, 50.0, 50.0);
    let e = node(&ok(&mut s, "shape.ellipse", json!({"x": 425, "y": 25, "width": 50, "height": 50})));
    let flat = node(&ok(&mut s, "vector.flatten", json!({"ids": [r, e]})));
    assert!(!s.doc().unwrap().contains(r) && !s.doc().unwrap().contains(e));
    assert_eq!(counts(&s, flat).2, 2, "{:?}", network_of(&s, flat));

    // vector.outlineStroke: a stroked path becomes a filled outline in the stroke's colour.
    let stroked = node(&ok(&mut s, "vector.add", json!({"points": [[0, 400], [100, 400]], "closed": false})));
    ok(&mut s, "node.set", json!({"id": stroked, "props": {"fills": [], "strokes": [{"rgb": "#FF0000"}], "strokeWeight": 10}}));
    let outlined = ok(&mut s, "vector.outlineStroke", json!({"ids": [stroked]}));
    let outline = id_of(&outlined["ids"][0]).unwrap_or_else(|| panic!("{outlined}"));
    assert!(!s.doc().unwrap().contains(stroked));
    let o = stored(&s, outline);
    assert_eq!(o.fills.first().and_then(|f| f.solid_color()).map(|c| c.to_hex()), Some("FF0000".to_string()));
    assert!(o.strokes.is_empty() && !network_of(&s, outline).regions.is_empty(), "{}", inspect(&s, outline));

    // vector.simplify: five points on a line become fewer.
    let wavy = node(&ok(&mut s, "vector.add", json!({"points": [[0, 500], [25, 500], [50, 500], [75, 500], [100, 500]], "closed": false})));
    ok(&mut s, "vector.simplify", json!({"ids": [wavy], "tolerance": 1}));
    assert!(counts(&s, wavy).0 < 5, "{:?}", network_of(&s, wavy));

    // vector.offset: a 50 square grows by 5 on every side.
    let grown = rect(&mut s, 200.0, 500.0, 50.0, 50.0);
    ok(&mut s, "vector.offset", json!({"ids": [grown], "offset": 5}));
    let g = stored(&s, grown);
    assert!(matches!(g.kind, NodeKind::Vector { .. }) && (g.width - 60.0).abs() < 0.5 && (g.height - 60.0).abs() < 0.5, "{}", inspect(&s, grown));

    // A square with a square hole whose loops run the same way: even-odd empties the hole, and so
    // does turning the inner loop round.
    const RING: &str = "M0 0 L100 0 L100 100 L0 100 Z M25 25 L75 25 L75 75 L25 75 Z";
    let (hole, band) = (Point::new(50.0, 50.0), Point::new(10.0, 50.0));
    let even = node(&ok(&mut s, "vector.add", json!({"path": RING, "x": 0, "y": 700})));
    assert_eq!(ok(&mut s, "vector.fillRule", json!({"id": even, "rule": "evenOdd"}))["rule"], "evenOdd");
    let n = network_of(&s, even);
    assert_eq!(n.regions[0].winding, WindingRule::EvenOdd);
    assert!(!n.region_contains(0, hole) && n.region_contains(0, band));
    let turned = node(&ok(&mut s, "vector.add", json!({"path": RING, "x": 200, "y": 700})));
    assert!(network_of(&s, turned).region_contains(0, hole), "the hole fills while both loops run the same way");
    assert_eq!(ok(&mut s, "vector.reverseLoop", json!({"id": turned, "region": 0, "loop": 1}))["reversed"], true);
    let n = network_of(&s, turned);
    assert!(!n.region_contains(0, hole) && n.region_contains(0, band));
    survives_save_and_reopen(&mut s, "vector-paths");
}

#[test]
fn vector_point_edits_survive_save_and_reopen() {
    use kition_design_doc::{HandleMirroring, NodeKind, StrokeCap, StrokeJoin};
    let mut s = Session::new();

    // vector.edit.begin turns a rectangle into a vector.
    let r = rect(&mut s, 0.0, 0.0, 100.0, 100.0);
    assert_eq!(ok(&mut s, "vector.edit.begin", json!({"id": r}))["id"], json!(r));
    assert!(matches!(stored(&s, r).kind, NodeKind::Vector { .. }));
    assert_eq!(page_points(&s, r).len(), 4);
    assert_eq!(ok(&mut s, "vector.edit.tool", json!({"tool": "pen"}))["tool"], "pen");
    ok(&mut s, "vector.edit.tool", json!({"tool": "move"}));
    let (tl, tr, br, bl) = (point_at(&s, r, 0.0, 0.0), point_at(&s, r, 100.0, 0.0), point_at(&s, r, 100.0, 100.0), point_at(&s, r, 0.0, 100.0));

    // Move a point (local units), nudge it (page units), then place it.
    ok(&mut s, "vector.edit.select", json!({"vertices": [tr]}));
    ok(&mut s, "vector.edit.moveVertices", json!({"dx": 10, "dy": 0}));
    assert_eq!(page_points(&s, r)[tr], (110.0, 0.0));
    ok(&mut s, "vector.edit.nudge", json!({"dx": 0, "dy": -10}));
    assert_eq!(page_points(&s, r)[tr], (110.0, -10.0));
    ok(&mut s, "vector.edit.position", json!({"x": 120}));
    assert_eq!(page_points(&s, r)[tr], (120.0, -10.0));

    // A corner radius on the lassoed point; a cap, a join and mirroring on another; a smooth point.
    let lassoed = ok(&mut s, "vector.edit.lasso", json!({"points": [[-10, 90], [10, 90], [10, 110], [-10, 110]]}));
    assert_eq!(lassoed["vertices"], json!([bl]));
    ok(&mut s, "vector.edit.cornerRadius", json!({"radius": 8}));
    ok(&mut s, "vector.edit.strokeCap", json!({"cap": "round", "vertices": [tl]}));
    ok(&mut s, "vector.edit.strokeJoin", json!({"join": "bevel", "vertices": [tl]}));
    ok(&mut s, "vector.edit.mirroring", json!({"mode": "angle", "vertices": [tl]}));
    ok(&mut s, "vector.edit.smooth", json!({"vertices": [br]}));
    let n = network_of(&s, r);
    assert_eq!(n.vertices[bl].radius, 8.0);
    assert_eq!((n.vertices[tl].cap, n.vertices[tl].join, n.mirroring(tl)), (Some(StrokeCap::Round), Some(StrokeJoin::Bevel), HandleMirroring::Angle));
    assert!(n.incident(br).iter().all(|(g, start)| n.handle(*g, *start).is_some_and(|h| h != (0.0, 0.0))), "a smooth point has handles: {n:?}");

    // vector.edit.bounds and vector.edit.state only read: after the reopen, with the same points
    // selected, they answer the same.
    ok(&mut s, "vector.edit.select", json!({"vertices": [tl, br]}));
    let bounds = ok(&mut s, "vector.edit.bounds", json!({}));
    let state = ok(&mut s, "vector.edit.state", json!({}));
    let mut again = reopened(&s);
    ok(&mut again, "vector.edit.begin", json!({"id": r}));
    ok(&mut again, "vector.edit.select", json!({"vertices": [tl, br]}));
    assert_eq!(ok(&mut again, "vector.edit.bounds", json!({})), bounds);
    let again_state = ok(&mut again, "vector.edit.state", json!({}));
    assert_eq!((&again_state["network"], &again_state["mirroring"]), (&state["network"], &state["mirroring"]));
    ok(&mut s, "vector.edit.end", json!({}));
    assert!(s.doc().unwrap().contains(r));

    // Handles, a bent segment, a new point and a connection on a second square.
    let h = rect(&mut s, 300.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": h}));
    let top = segment_between(&s, h, (300.0, 0.0), (400.0, 0.0));
    let start = network_of(&s, h).segments[top].a == point_at(&s, h, 300.0, 0.0);
    ok(&mut s, "vector.edit.setHandle", json!({"segment": top, "start": start, "x": 30, "y": -20}));
    assert!(near(network_of(&s, h).handle(top, start), (30.0, -20.0)), "{:?}", network_of(&s, h));
    ok(&mut s, "vector.edit.moveHandles", json!({"dx": 0, "dy": -10, "handles": [[top, start]], "independent": true}));
    assert!(near(network_of(&s, h).handle(top, start), (30.0, -30.0)), "{:?}", network_of(&s, h));
    let bottom = segment_between(&s, h, (300.0, 100.0), (400.0, 100.0));
    ok(&mut s, "vector.edit.bend", json!({"segment": bottom, "t": 0.5, "x": 350, "y": 130}));
    assert!(!network_of(&s, h).segments[bottom].is_straight());
    let right = segment_between(&s, h, (400.0, 0.0), (400.0, 100.0));
    let added = ok(&mut s, "vector.edit.addVertex", json!({"segment": right, "t": 0.5}));
    let mid = added["vertex"].as_u64().unwrap_or_else(|| panic!("{added}")) as usize;
    assert_eq!(page_points(&s, h)[mid], (400.0, 50.0));
    let (corner, opposite) = (point_at(&s, h, 300.0, 0.0), point_at(&s, h, 400.0, 100.0));
    let before = network_of(&s, h).segments.len();
    ok(&mut s, "vector.edit.connect", json!({"a": corner, "b": opposite}));
    assert_eq!(network_of(&s, h).segments.len(), before + 1);
    ok(&mut s, "vector.edit.end", json!({}));

    // Delete and heal a point (the path stays closed), then delete one (the path opens).
    let d = rect(&mut s, 600.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": d}));
    let healed = point_at(&s, d, 700.0, 0.0);
    ok(&mut s, "vector.deleteHeal", json!({"vertices": [healed]}));
    let n = network_of(&s, d);
    assert_eq!((n.vertices.len(), n.segments.len(), n.regions.len()), (3, 3, 1), "healed and still closed");
    let deleted = point_at(&s, d, 700.0, 100.0);
    ok(&mut s, "vector.edit.delete", json!({"vertices": [deleted]}));
    let n = network_of(&s, d);
    assert_eq!((n.vertices.len(), n.segments.len()), (2, 1), "the path opens");
    ok(&mut s, "vector.edit.end", json!({}));

    // A smooth join of an open path's two ends.
    let open = node(&ok(&mut s, "vector.add", json!({"points": [[600, 300], [700, 300], [700, 400]], "closed": false})));
    ok(&mut s, "vector.edit.begin", json!({"id": open}));
    let ends = [point_at(&s, open, 600.0, 300.0), point_at(&s, open, 700.0, 400.0)];
    ok(&mut s, "vector.edit.select", json!({"vertices": ends}));
    assert_eq!(ok(&mut s, "vector.smoothJoin", json!({}))["joins"], 1);
    let n = network_of(&s, open);
    assert_eq!(n.segments.len(), 3);
    assert!(!n.segments[2].is_straight(), "a smooth join curves: {n:?}");
    ok(&mut s, "vector.edit.end", json!({}));

    // A layer whose every point is deleted goes when editing ends.
    let gone = rect(&mut s, 900.0, 0.0, 50.0, 50.0);
    ok(&mut s, "vector.edit.begin", json!({"id": gone}));
    assert_eq!(ok(&mut s, "vector.edit.selectAll", json!({}))["count"], 4);
    ok(&mut s, "vector.edit.delete", json!({}));
    ok(&mut s, "vector.edit.end", json!({}));
    assert!(!s.doc().unwrap().contains(gone));
    survives_save_and_reopen(&mut s, "vector-points");
}

#[test]
fn vector_pen_cuts_erasing_fills_and_width_points_survive_save_and_reopen() {
    use kition_design_doc::HandleMirroring;
    use kition_design_doc::geom::Point;
    let mut s = Session::new();

    // Paint bucket: a square split by a diagonal; clicking the top-right triangle unfills it.
    let sq = rect(&mut s, 0.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": sq}));
    let (a, c) = (point_at(&s, sq, 0.0, 0.0), point_at(&s, sq, 100.0, 100.0));
    ok(&mut s, "vector.edit.connect", json!({"a": a, "b": c}));
    assert_eq!(ok(&mut s, "vector.edit.paint", json!({"x": 75, "y": 25}))["filled"], false);
    let n = network_of(&s, sq);
    assert!(!n.fill_contains(Point::new(75.0, 25.0)) && n.fill_contains(Point::new(25.0, 75.0)), "{n:?}");
    ok(&mut s, "vector.edit.end", json!({}));

    // Pen: continue an open path from its end, the last point dragged into a smooth one.
    let pen = node(&ok(&mut s, "vector.add", json!({"points": [[0, 300], [100, 300]], "closed": false})));
    ok(&mut s, "vector.edit.begin", json!({"id": pen}));
    ok(&mut s, "vector.edit.tool", json!({"tool": "pen"}));
    ok(&mut s, "vector.edit.pen", json!({"x": 100, "y": 300}));
    ok(&mut s, "vector.edit.pen", json!({"x": 100, "y": 400}));
    ok(&mut s, "vector.edit.pen", json!({"x": 200, "y": 400, "dx": 0, "dy": 30}));
    ok(&mut s, "vector.edit.penEnd", json!({}));
    let n = network_of(&s, pen);
    assert_eq!((n.vertices.len(), n.segments.len()), (4, 3), "{n:?}");
    let last = point_at(&s, pen, 200.0, 400.0);
    assert_eq!(n.mirroring(last), HandleMirroring::AngleAndLength, "a dragged pen point is smooth");
    ok(&mut s, "vector.edit.end", json!({}));

    // Cut a segment and a point.
    let cut = rect(&mut s, 300.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": cut}));
    let top = segment_between(&s, cut, (300.0, 0.0), (400.0, 0.0));
    let cut_ends = ok(&mut s, "vector.edit.cut", json!({"segment": top, "t": 0.5}));
    assert_eq!(cut_ends["vertices"].as_array().map(Vec::len), Some(2), "{cut_ends}");
    assert_eq!(page_points(&s, cut).iter().filter(|p| **p == (350.0, 0.0)).count(), 2, "two ends where the top was cut");
    let corner = point_at(&s, cut, 400.0, 100.0);
    ok(&mut s, "vector.edit.cut", json!({"vertex": corner}));
    assert_eq!(page_points(&s, cut).iter().filter(|p| **p == (400.0, 100.0)).count(), 2, "the corner came apart");
    ok(&mut s, "vector.edit.end", json!({}));

    // Cut across a square: the part that comes apart moves to a layer of its own.
    let across = rect(&mut s, 600.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": across}));
    let parts = ok(&mut s, "vector.edit.cut", json!({"from": [590, 50], "to": [710, 50]}));
    let layers: Vec<NodeId> = parts["layers"].as_array().unwrap_or_else(|| panic!("{parts}")).iter().filter_map(id_of).collect();
    assert_eq!((layers.len(), layers[0]), (2, across), "{parts}");
    assert!(layers.iter().all(|l| s.doc().unwrap().contains(*l)));
    ok(&mut s, "vector.edit.end", json!({}));

    // Erase a gap into a square's top edge.
    let erased = rect(&mut s, 900.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": erased}));
    assert_eq!(ok(&mut s, "vector.edit.erase", json!({"points": [[950, 0]], "radius": 5}))["changed"], true);
    assert_eq!(network_of(&s, erased).segments.len(), 5, "{:?}", network_of(&s, erased));
    ok(&mut s, "vector.edit.end", json!({}));

    // Width points: one added, then moved and narrowed.
    let w = node(&ok(&mut s, "vector.add", json!({"points": [[0, 600], [100, 600]], "closed": false})));
    ok(&mut s, "node.set", json!({"id": w, "props": {"strokes": [{"rgb": "#000000"}], "strokeWeight": 10, "strokeAlign": "center"}}));
    ok(&mut s, "vector.edit.begin", json!({"id": w}));
    ok(&mut s, "vector.edit.widthPoint", json!({"t": 0.25, "width": 30}));
    ok(&mut s, "vector.edit.widthPoint", json!({"index": 1, "t": 0.75, "scale": 0.5}));
    ok(&mut s, "vector.edit.end", json!({}));
    let round = |v: f64| (v * 1e6).round() / 1e6;
    let points: Vec<(f64, f64)> =
        stored(&s, w).stroke.width_profile.map(|p| p.points.iter().map(|q| (round(q.t), round(q.scale))).collect()).unwrap_or_default();
    assert_eq!(points, [(0.0, 1.0), (0.75, 0.5), (1.0, 1.0)]);
    survives_save_and_reopen(&mut s, "vector-pen-cut-erase");
}

#[test]
fn vector_point_transforms_survive_save_and_reopen() {
    let mut s = Session::new();
    // Resize the selected points' box, then about its centre.
    let r = rect(&mut s, 0.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": r}));
    ok(&mut s, "vector.edit.selectAll", json!({}));
    let b = ok(&mut s, "vector.edit.bounds", json!({}));
    assert_eq!((b["x"].as_f64(), b["width"].as_f64(), b["height"].as_f64()), (Some(0.0), Some(100.0), Some(100.0)), "{b}");
    ok(&mut s, "vector.edit.resize", json!({"width": 50}));
    ok(&mut s, "vector.edit.resize", json!({"height": 200, "center": true}));
    let rb = s.doc().unwrap().world_bounds(r).unwrap();
    assert_eq!((rb.x0, rb.x1, rb.y0, rb.y1), (0.0, 50.0, -50.0, 150.0));
    ok(&mut s, "vector.edit.end", json!({}));

    // Rotate the points a quarter turn counterclockwise about their centre.
    let turned = rect(&mut s, 300.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": turned}));
    let corner = point_at(&s, turned, 400.0, 0.0);
    ok(&mut s, "vector.edit.selectAll", json!({}));
    ok(&mut s, "vector.edit.rotate", json!({"angle": -90}));
    assert_eq!(page_points(&s, turned)[corner], (300.0, 0.0));
    ok(&mut s, "vector.edit.end", json!({}));

    // Transform one point by a page-space matrix.
    let stretched = rect(&mut s, 600.0, 0.0, 100.0, 100.0);
    ok(&mut s, "vector.edit.begin", json!({"id": stretched}));
    let v = point_at(&s, stretched, 700.0, 0.0);
    ok(&mut s, "vector.edit.transform", json!({"matrix": [2, 0, 0, 1, 10, 0], "vertices": [v]}));
    assert_eq!(page_points(&s, stretched)[v], (1410.0, 0.0));
    ok(&mut s, "vector.edit.end", json!({}));
    survives_save_and_reopen(&mut s, "vector-transforms");
}

/// The layer of instance `inst` that mirrors layer `src` of its main component.
fn mirror_of(s: &Session, inst: NodeId, src: NodeId) -> NodeId {
    let doc = s.doc().unwrap();
    doc.subtree(inst).into_iter().find(|i| doc.node(*i).and_then(|n| n.source) == Some(src)).unwrap_or_else(|| panic!("no copy of {src} in {inst}"))
}

/// A layer's first solid fill as `RRGGBB`.
fn first_fill(s: &Session, id: NodeId) -> String {
    stored(s, id).fills.first().and_then(|p| p.solid_color()).map(|c| c.to_hex()).unwrap_or_default()
}

/// The main component instance `id` shows.
fn main_component(s: &Session, id: NodeId) -> NodeId {
    match stored(s, id).kind {
        kition_design_doc::NodeKind::Instance { component, .. } => component,
        _ => panic!("{id} is not an instance"),
    }
}

/// A `w` × `h` frame named `name` at (`x`, `y`), made a component.
fn component_from_frame(s: &mut Session, name: &str, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    let f = node(&ok(s, "frame.add", json!({"x": x, "y": y, "width": w, "height": h, "name": name})));
    node(&ok(s, "component.add", json!({"ids": [f]})))
}

#[test]
fn components_variants_and_properties_survive_save_and_reopen() {
    use kition_design_doc::{NodeKind, PropDef};
    let mut s = Session::new();
    let names = |s: &Session, id: NodeId| -> Vec<String> { stored(s, id).children.iter().map(|c| stored(s, *c).name).collect() };
    let place = |s: &Session, id: NodeId| {
        let c = stored(s, id).transform.as_coeffs();
        (c[4], c[5])
    };

    // A component from a frame holding a text, a dot and a nested instance; two components at once.
    let glyph = component_from_frame(&mut s, "Glyph", 0.0, 0.0, 24.0, 24.0);
    let f = node(&ok(&mut s, "frame.add", json!({"x": 100, "y": 0, "width": 160, "height": 40, "name": "Button"})));
    let label = node(&ok(&mut s, "text.add", json!({"text": "Buy", "x": 40, "y": 10, "parent": f, "props": {"name": "Label"}})));
    let dot = node(&ok(&mut s, "shape.ellipse", json!({"x": 140, "y": 12, "width": 16, "height": 16, "parent": f, "props": {"name": "Dot"}})));
    let nested = node(&ok(&mut s, "instance.add", json!({"component": glyph, "x": 8, "y": 8, "parent": f})));
    let button = node(&ok(&mut s, "component.add", json!({"ids": [f]})));
    assert_eq!(button, f, "the frame becomes the component");
    assert!(matches!(stored(&s, button).kind, NodeKind::Component { .. }));
    let small = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 200, "width": 80, "height": 32, "name": "Small"})));
    let large = node(&ok(&mut s, "frame.add", json!({"x": 100, "y": 200, "width": 120, "height": 48, "name": "Large"})));
    let made = ok(&mut s, "component.addMultiple", json!({"ids": [small, large]}));
    let made: Vec<NodeId> = made["ids"].as_array().unwrap().iter().map(|v| id_of(v).unwrap()).collect();
    assert_eq!(made, [small, large]);
    assert!(made.iter().all(|c| matches!(stored(&s, *c).kind, NodeKind::Component { .. })));

    // Combine them as variants, rename the property and its values, add a variant, change the default.
    let set = node(&ok(&mut s, "component.combineVariants", json!({"ids": made})));
    assert!(matches!(stored(&s, set).kind, NodeKind::ComponentSet { .. }));
    assert_eq!(names(&s, set), ["Property 1=Default", "Property 1=Variant2"]);
    ok(&mut s, "component.editProperty", json!({"id": set, "name": "Property 1", "newName": "Size"}));
    ok(&mut s, "component.editProperty", json!({"id": set, "name": "Size", "value": "Default", "newValue": "Small"}));
    ok(&mut s, "component.editProperty", json!({"id": set, "name": "Size", "value": "Variant2", "newValue": "Large"}));
    let medium = node(&ok(&mut s, "component.addVariant", json!({"id": set, "property": "Size", "value": "Medium"})));
    assert_eq!(names(&s, set), ["Size=Small", "Size=Large", "Size=Medium"]);
    assert_eq!(stored(&s, medium).parent, Some(set));
    let (was_small, was_large) = (place(&s, small), place(&s, large));
    ok(&mut s, "component.editProperty", json!({"id": set, "name": "Size", "default": "Large"}));
    assert_eq!((place(&s, large), place(&s, small)), (was_small, was_large), "the default variant takes the top-left place");

    // Text, boolean and instance swap properties, bound to the button's layers; one renamed, one deleted.
    ok(&mut s, "component.addProperty", json!({"id": button, "name": "Label", "kind": "text", "layer": label}));
    ok(&mut s, "component.addProperty", json!({"id": button, "name": "Show dot", "kind": "boolean", "default": true}));
    ok(&mut s, "component.bindProperty", json!({"layer": dot, "property": "Show dot"}));
    ok(&mut s, "component.addProperty", json!({"id": button, "name": "Glyph", "kind": "instanceSwap", "layer": nested}));
    ok(&mut s, "component.addProperty", json!({"id": button, "name": "Note", "kind": "text"}));
    ok(&mut s, "component.editProperty", json!({"id": button, "name": "Show dot", "newName": "Dot", "default": false}));
    ok(&mut s, "component.deleteProperty", json!({"id": button, "name": "Note"}));
    let NodeKind::Component { props, .. } = stored(&s, button).kind else { panic!("not a component") };
    assert_eq!(props.keys().map(String::as_str).collect::<Vec<_>>(), ["Dot", "Glyph", "Label"]);
    assert!(matches!(&props["Label"], PropDef::Text { default } if default == "Buy"), "{props:?}");
    assert!(matches!(&props["Dot"], PropDef::Boolean { default: false }), "{props:?}");
    assert!(matches!(&props["Glyph"], PropDef::InstanceSwap { default, .. } if *default == glyph), "{props:?}");
    let refs = |s: &Session, id: NodeId, field: &str| stored(s, id).prop_refs.get(field).cloned();
    assert_eq!(refs(&s, label, "characters").as_deref(), Some("Label"));
    assert_eq!((refs(&s, dot, "visible").as_deref(), stored(&s, dot).visible), (Some("Dot"), false), "the main shows the new default");
    assert_eq!(refs(&s, nested, "mainComponent").as_deref(), Some("Glyph"));

    // Expose the nested instance's properties on the button's instances.
    ok(&mut s, "component.exposeInstance", json!({"id": nested}));
    assert!(stored(&s, nested).exposed);

    // A variant property on a lone component wraps it in a set.
    let tag = component_from_frame(&mut s, "Tag", 0.0, 400.0, 60.0, 24.0);
    let tags = node(&ok(&mut s, "component.addProperty", json!({"id": tag, "name": "State", "kind": "variant", "default": "Rest"})));
    assert!(matches!(stored(&s, tags).kind, NodeKind::ComponentSet { .. }));
    assert_eq!((stored(&s, tag).name, stored(&s, tag).parent), ("State=Rest".to_string(), Some(tags)));

    // Slots: two frames made slots, one of them removed again.
    let card_frame = node(&ok(&mut s, "frame.add", json!({"x": 300, "y": 400, "width": 200, "height": 120, "name": "Card"})));
    let content = node(&ok(&mut s, "frame.add", json!({"x": 10, "y": 10, "width": 180, "height": 60, "parent": card_frame, "name": "Content"})));
    let footer = node(&ok(&mut s, "frame.add", json!({"x": 10, "y": 80, "width": 180, "height": 30, "parent": card_frame, "name": "Footer"})));
    let card = node(&ok(&mut s, "component.add", json!({"ids": [card_frame]})));
    ok(&mut s, "component.makeSlot", json!({"id": content}));
    ok(&mut s, "component.makeSlot", json!({"id": footer, "name": "Footer"}));
    ok(&mut s, "component.removeSlot", json!({"id": footer}));
    let NodeKind::Component { props, .. } = stored(&s, card).kind else { panic!("not a component") };
    assert_eq!(props.keys().map(String::as_str).collect::<Vec<_>>(), ["Content"]);
    assert!(matches!(props["Content"], PropDef::Slot { .. }));
    assert_eq!((refs(&s, content, "slot").as_deref(), stored(&s, footer).prop_refs.is_empty()), (Some("Content"), true));

    // Hide a component when publishing: its name gets a leading dot.
    let r = ok(&mut s, "component.hideWhenPublishing", json!({"ids": [glyph], "on": true}));
    assert_eq!((r["hidden"].clone(), stored(&s, glyph).name), (json!(true), ".Glyph".to_string()));

    // component.properties, component.list and component.playground only read: they answer the same after the reopen.
    let properties = ok(&mut s, "component.properties", json!({"id": button}));
    assert_eq!(properties["properties"].as_array().map(Vec::len), Some(3), "{properties}");
    let list = ok(&mut s, "component.list", json!({}));
    assert!(list.as_array().is_some_and(|l| l.iter().any(|c| c["name"] == ".Glyph")), "{list}");
    let tried = ok(&mut s, "component.playground", json!({"id": button, "properties": {"Label": "Sell"}}));
    assert!(tried["properties"].as_array().is_some_and(|p| p.iter().any(|x| x["name"] == "Label" && x["value"] == "Sell")), "{tried}");
    let mut again = reopened(&s);
    assert_eq!(ok(&mut again, "component.properties", json!({"id": button})), properties);
    assert_eq!(ok(&mut again, "component.list", json!({})), list);
    assert_eq!(ok(&mut again, "component.playground", json!({"id": button, "properties": {"Label": "Sell"}})), tried);
    survives_save_and_reopen(&mut s, "components-variants-properties");
}

#[test]
fn instance_overrides_resets_detaching_and_restored_mains_survive_save_and_reopen() {
    use kition_design_doc::NodeKind;
    let mut s = Session::new();
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 200, "height": 100, "name": "Card"})));
    let bg = node(&ok(
        &mut s,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 200, "height": 100, "parent": f, "props": {"name": "Bg", "fill": {"rgb": "#CCCCCC"}}}),
    ));
    let title = node(&ok(&mut s, "text.add", json!({"text": "Title", "x": 10, "y": 10, "parent": f, "props": {"name": "Title"}})));
    let card = node(&ok(&mut s, "component.add", json!({"ids": [f]})));
    let instances: Vec<NodeId> = (0..5).map(|i| node(&ok(&mut s, "instance.add", json!({"component": card, "x": 250 * i, "y": 200})))).collect();
    let &[a, b, c, d, e] = instances.as_slice() else { panic!("five instances") };

    // Push changes: c's new background becomes the main's, and every instance follows.
    let cbg = mirror_of(&s, c, bg);
    ok(&mut s, "node.set", json!({"id": cbg, "props": {"fill": {"rgb": "#00FF00"}}}));
    assert!(stored(&s, cbg).overrides.contains("fills"), "{:?}", stored(&s, cbg).overrides);
    let r = ok(&mut s, "component.pushChanges", json!({"id": c}));
    assert_eq!(r["layers"], 1, "{r}");
    assert_eq!((first_fill(&s, bg), first_fill(&s, mirror_of(&s, e, bg))), ("00FF00".to_string(), "00FF00".to_string()));
    assert!(stored(&s, cbg).overrides.is_empty());

    // Reset one group of overrides: the fill follows the main again, the name stays.
    let abg = mirror_of(&s, a, bg);
    ok(&mut s, "node.set", json!({"id": abg, "props": {"fill": {"rgb": "#FF0000"}, "name": "Red"}}));
    ok(&mut s, "component.resetOverride", json!({"id": abg, "group": "fills"}));
    let reset = stored(&s, abg);
    assert_eq!((first_fill(&s, abg), reset.name.as_str()), ("00FF00".to_string(), "Red"));
    assert!(!reset.overrides.contains("fills") && reset.overrides.contains("name"), "{:?}", reset.overrides);

    // Reset all changes.
    let (bbg, btitle) = (mirror_of(&s, b, bg), mirror_of(&s, b, title));
    ok(&mut s, "node.set", json!({"id": bbg, "props": {"fill": {"rgb": "#0000FF"}}}));
    ok(&mut s, "text.set", json!({"id": btitle, "characters": "Mine"}));
    assert_eq!(text_data(&s, btitle).characters, "Mine");
    ok(&mut s, "component.resetInstance", json!({"ids": [b]}));
    assert_eq!((first_fill(&s, bbg), text_data(&s, btitle).characters), ("00FF00".to_string(), "Title".to_string()));
    assert!(stored(&s, bbg).overrides.is_empty() && stored(&s, btitle).overrides.is_empty());

    // Detach: a frame with the same layers, no longer linked to the main.
    ok(&mut s, "component.detach", json!({"ids": [d]}));
    let detached = stored(&s, d);
    assert!(matches!(detached.kind, NodeKind::Frame) && detached.source.is_none(), "{}", inspect(&s, d));
    assert_eq!(detached.children.len(), 2);
    assert!(detached.children.iter().all(|k| stored(&s, *k).source.is_none()));

    // Go to the main component: it selects the main (the selection belongs to the session).
    let etitle = mirror_of(&s, e, title);
    let r = ok(&mut s, "component.goToMain", json!({"id": etitle}));
    assert_eq!((node(&r), s.selection().to_vec()), (card, vec![card]));

    // Restore a deleted main from one of its instances: it comes back in its place, with its id.
    let chip_frame = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 400, "width": 60, "height": 30, "name": "Chip"})));
    ok(&mut s, "shape.ellipse", json!({"x": 5, "y": 5, "width": 20, "height": 20, "parent": chip_frame, "props": {"name": "Dot"}}));
    let chip = node(&ok(&mut s, "component.add", json!({"ids": [chip_frame]})));
    let from = node(&ok(&mut s, "instance.add", json!({"component": chip, "x": 300, "y": 400})));
    let other = node(&ok(&mut s, "instance.add", json!({"component": chip, "x": 400, "y": 400})));
    ok(&mut s, "edit.delete", json!({"ids": [chip]}));
    assert!(!s.doc().unwrap().contains(chip));
    let r = ok(&mut s, "component.restoreMain", json!({"id": from}));
    assert_eq!(node(&r), chip);
    assert!(matches!(stored(&s, chip).kind, NodeKind::Component { .. }) && !s.doc().unwrap().contains(from));
    assert_eq!((xy(&s, chip), main_component(&s, other)), ((300.0, 400.0), chip));
    survives_save_and_reopen(&mut s, "instance-overrides");
}

#[test]
fn instances_slots_swaps_and_properties_survive_save_and_reopen() {
    let mut s = Session::new();
    // Small components to place and swap, and a button set with two variants.
    let chip = component_from_frame(&mut s, "Chip", 0.0, 600.0, 40.0, 20.0);
    let badge = component_from_frame(&mut s, "Badge", 100.0, 600.0, 40.0, 20.0);
    let rest = component_from_frame(&mut s, "State=Rest", 0.0, 700.0, 80.0, 30.0);
    let hover = component_from_frame(&mut s, "State=Hover", 100.0, 700.0, 80.0, 30.0);
    let buttons = node(&ok(&mut s, "component.combineVariants", json!({"ids": [rest, hover]})));
    // A card with a text property, an exposed nested chip and a "Content" slot holding a placeholder.
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 300, "height": 200, "name": "Card"})));
    let title = node(&ok(&mut s, "text.add", json!({"text": "Title", "x": 10, "y": 10, "parent": f, "props": {"name": "Title"}})));
    let corner = node(&ok(&mut s, "instance.add", json!({"component": chip, "x": 250, "y": 10, "parent": f})));
    let content = node(&ok(&mut s, "frame.add", json!({"x": 10, "y": 50, "width": 280, "height": 140, "parent": f, "name": "Content"})));
    let placeholder = node(&ok(
        &mut s,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 100, "height": 40, "parent": content, "props": {"name": "Placeholder"}}),
    ));
    let card = node(&ok(&mut s, "component.add", json!({"ids": [f]})));
    ok(&mut s, "component.addProperty", json!({"id": card, "name": "Title", "kind": "text", "layer": title}));
    ok(&mut s, "component.exposeInstance", json!({"id": corner}));
    ok(&mut s, "component.makeSlot", json!({"id": content}));

    // An instance and a value for its text property.
    let a = node(&ok(&mut s, "instance.add", json!({"component": card, "x": 400, "y": 0})));
    assert_eq!(main_component(&s, a), card);
    ok(&mut s, "instance.setProperties", json!({"ids": [a], "properties": {"Title": "Hello"}}));
    assert!(
        matches!(&stored(&s, a).kind, kition_design_doc::NodeKind::Instance { props, .. } if props.get("Title") == Some(&json!("Hello"))),
        "{}",
        inspect(&s, a)
    );
    assert_eq!(text_data(&s, mirror_of(&s, a, title)).characters, "Hello");
    let exposed = ok(&mut s, "instance.exposed", json!({"id": a}));
    assert_eq!(exposed["instances"][0]["id"], json!(mirror_of(&s, a, corner).0), "{exposed}");

    // Fill a's slot with a chip; fill b's, replacing the default content, then reset it.
    let r = ok(&mut s, "instance.slotInsert", json!({"id": a, "slot": "Content", "component": chip}));
    let in_slot = node(&r);
    let aslot = mirror_of(&s, a, content);
    assert_eq!((stored(&s, in_slot).parent, main_component(&s, in_slot)), (Some(aslot), chip));
    assert_eq!(stored(&s, aslot).children.len(), 2, "the default content stays, under the chip");
    let b = node(&ok(&mut s, "instance.add", json!({"component": card, "x": 800, "y": 0})));
    ok(&mut s, "instance.slotInsert", json!({"id": b, "slot": "Content", "component": badge, "replace": true}));
    let bslot = mirror_of(&s, b, content);
    assert_eq!(stored(&s, bslot).children.iter().map(|k| main_component(&s, *k)).collect::<Vec<_>>(), [badge]);
    let r = ok(&mut s, "instance.resetSlot", json!({"id": b, "slot": "Content"}));
    assert_eq!(r["changed"], true, "{r}");
    assert_eq!(stored(&s, bslot).children.iter().map(|k| stored(&s, *k).source).collect::<Vec<_>>(), [Some(placeholder)]);

    // A variant property switches the instance to the hover variant.
    let btn = node(&ok(&mut s, "instance.add", json!({"component": buttons, "x": 0, "y": 900})));
    assert_eq!(main_component(&s, btn), rest);
    ok(&mut s, "instance.setProperties", json!({"ids": [btn], "properties": {"State": "Hover"}}));
    assert_eq!(main_component(&s, btn), hover);

    // Place an instance centred on a page point; swap it; swap another one at a page point.
    let placed = ok(&mut s, "instance.place", json!({"component": chip, "x": 1000, "y": 1000}));
    let page = s.page().unwrap();
    assert_eq!(id_of(&placed["parent"]), Some(page));
    let placed = node(&placed);
    assert_eq!((xy(&s, placed), main_component(&s, placed)), ((980.0, 990.0), chip));
    ok(&mut s, "instance.swap", json!({"ids": [placed], "component": badge}));
    assert_eq!(main_component(&s, placed), badge);
    let target = node(&ok(&mut s, "instance.add", json!({"component": badge, "x": 0, "y": 1200})));
    let r = ok(&mut s, "instance.swapAt", json!({"component": chip, "x": 20, "y": 1210}));
    assert_eq!((node(&r), main_component(&s, target)), (target, chip));

    // instance.exposed only reads: it answers the same after the reopen.
    assert_eq!(ok(&mut reopened(&s), "instance.exposed", json!({"id": a})), exposed);
    survives_save_and_reopen(&mut s, "instances-slots-swaps");
}

#[test]
fn shared_styles_survive_save_and_reopen() {
    let mut s = Session::new();
    let sid = |v: Value| v["id"].as_str().unwrap_or_else(|| panic!("no style id in {v}")).to_string();
    let names = |s: &Session| s.doc().unwrap().styles.iter().map(|st| st.name.clone()).collect::<Vec<_>>();

    // Paint, effect and text styles from layers.
    let red = node(&ok(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 40, "height": 40, "props": {"fill": {"rgb": "#FF0000"}}})));
    let paint = sid(ok(&mut s, "style.add", json!({"kind": "paint", "name": "Brand/Red", "from": red})));
    let shadowed = rect(&mut s, 100.0, 0.0, 40.0, 40.0);
    ok(&mut s, "effect.add", json!({"ids": [shadowed], "kind": "dropShadow"}));
    let shadow = sid(ok(&mut s, "style.add", json!({"kind": "effect", "name": "Shadow", "from": shadowed})));
    let heading = text_layer(&mut s, "Heading", 0.0, 100.0);
    ok(&mut s, "node.set", json!({"id": heading, "props": {"fontSize": 32}}));
    let large = sid(ok(&mut s, "style.add", json!({"kind": "text", "name": "Heading/Large", "from": heading})));
    assert_eq!(names(&s), ["Brand/Red", "Shadow", "Heading/Large"]);

    // Apply them: as a fill, as a stroke (by name), as an effect and as a text style.
    let (a, b, c) = (rect(&mut s, 200.0, 0.0, 40.0, 40.0), rect(&mut s, 300.0, 0.0, 40.0, 40.0), rect(&mut s, 400.0, 0.0, 40.0, 40.0));
    ok(&mut s, "style.apply", json!({"ids": [a], "style": paint}));
    ok(&mut s, "style.apply", json!({"ids": [b], "style": "Brand/Red", "target": "stroke"}));
    ok(&mut s, "style.apply", json!({"ids": [c], "style": shadow}));
    let body = text_layer(&mut s, "Body", 0.0, 200.0);
    ok(&mut s, "style.apply", json!({"ids": [body], "style": large}));
    assert_eq!((stored(&s, a).styles.fill, first_fill(&s, a)), (Some(paint.clone()), "FF0000".to_string()));
    assert_eq!(stored(&s, b).styles.stroke, Some(paint.clone()));
    assert_eq!((stored(&s, c).styles.effect, stored(&s, c).effects.len()), (Some(shadow.clone()), 1));
    assert!(text_data(&s, body).links_text_style(&large) && text_data(&s, body).style.font_size == 32.0, "{}", inspect(&s, body));

    // Detach the stroke: the paint stays, the link goes.
    ok(&mut s, "style.detach", json!({"ids": [b], "which": "stroke"}));
    let detached = stored(&s, b);
    assert_eq!(
        (detached.styles.stroke, detached.strokes.first().and_then(|p| p.solid_color()).map(|c| c.to_hex())),
        (None, Some("FF0000".to_string()))
    );

    // Edit the paint style, then bind a variable to its colour: its users follow.
    ok(&mut s, "style.set", json!({"style": paint, "value": [{"rgb": "#0000FF"}], "description": "Primary"}));
    assert_eq!(first_fill(&s, a), "0000FF");
    ok(&mut s, "variable.addCollection", json!({"name": "Theme"}));
    ok(&mut s, "variable.add", json!({"collection": "Theme", "name": "accent", "kind": "color", "value": {"rgb": "#00AA00"}}));
    ok(&mut s, "style.bind", json!({"style": paint, "field": "fill", "variable": "accent"}));
    let st = s.doc().unwrap().style(&paint).unwrap().clone();
    assert_eq!((st.description.as_str(), st.bound.keys().map(String::as_str).collect::<Vec<_>>()), ("Primary", vec!["fills/0/color"]));
    assert_eq!(first_fill(&s, a), "00AA00");

    // Duplicate, move into a folder and to the top, rename a folder.
    let copy = sid(ok(&mut s, "style.duplicate", json!({"style": paint})));
    assert_eq!(names(&s), ["Brand/Red", "Brand/Red copy", "Shadow", "Heading/Large"]);
    ok(&mut s, "style.move", json!({"styles": [copy], "folder": "Archive"}));
    ok(&mut s, "style.move", json!({"styles": [shadow], "before": paint}));
    ok(&mut s, "style.renameFolder", json!({"folder": "Brand", "name": "Core"}));
    assert_eq!(names(&s), ["Shadow", "Core/Red", "Heading/Large", "Archive/Red copy"]);

    // Delete the effect style: the layer keeps its shadow and loses the link.
    ok(&mut s, "style.delete", json!({"style": shadow}));
    assert!(s.doc().unwrap().style(&shadow).is_none());
    assert_eq!((stored(&s, c).styles.effect, stored(&s, c).effects.len()), (None, 1));
    assert_eq!(names(&s), ["Core/Red", "Heading/Large", "Archive/Red copy"]);

    // style.list only reads: it answers the same after the reopen.
    let list = ok(&mut s, "style.list", json!({}));
    assert_eq!(list.as_array().map(Vec::len), Some(3), "{list}");
    assert_eq!(ok(&mut reopened(&s), "style.list", json!({})), list);
    survives_save_and_reopen(&mut s, "styles");
}

#[test]
fn variable_collections_modes_and_bindings_survive_save_and_reopen() {
    use kition_design_doc::VariableValue;
    let mut s = Session::new();
    let var = |s: &Session, name: &str| s.doc().unwrap().variables.get(name).cloned().unwrap_or_else(|| panic!("no variable {name}"));
    let has = |s: &Session, name: &str| s.doc().unwrap().variables.get(name).is_some();
    let mode_names =
        |s: &Session, c: &str| s.doc().unwrap().variables.collection(c).unwrap().modes.iter().map(|m| m.name.clone()).collect::<Vec<_>>();

    // A collection with two modes and a variable of each type; a third mode copied from the second.
    let theme = ok(&mut s, "variable.addCollection", json!({"name": "Theme", "modes": ["Light", "Dark"]}))["id"].as_str().unwrap().to_string();
    let (light, dark) = {
        let c = s.doc().unwrap().variables.collection(&theme).unwrap();
        (c.modes[0].id.clone(), c.modes[1].id.clone())
    };
    ok(
        &mut s,
        "variable.add",
        json!({"collection": "Theme", "name": "bg", "kind": "color", "values": {"Light": {"rgb": "#FFFFFF"}, "Dark": {"rgb": "#000000"}}}),
    );
    ok(&mut s, "variable.add", json!({"collection": "Theme", "name": "radius", "kind": "number", "value": 4}));
    ok(&mut s, "variable.add", json!({"collection": "Theme", "name": "label", "kind": "string", "value": "Hi"}));
    ok(&mut s, "variable.add", json!({"collection": "Theme", "name": "on", "kind": "boolean", "value": true}));
    ok(&mut s, "variable.add", json!({"collection": "Theme", "name": "surface", "kind": "color", "value": {"rgb": "#EEEEEE"}}));
    let dim = ok(&mut s, "variable.addMode", json!({"collection": "Theme", "name": "Dim", "from": "Dark"}))["id"].as_str().unwrap().to_string();
    let bg = var(&s, "bg");
    assert_eq!(bg.values.get(&dim), bg.values.get(&dark), "Dim starts with Dark's values");
    assert!(matches!(bg.values.get(&light), Some(VariableValue::Color(c)) if c.to_hex() == "FFFFFF"), "{bg:?}");

    // Values: one mode's number, an alias.
    ok(&mut s, "variable.set", json!({"variable": "radius", "mode": "Dark", "value": 8}));
    ok(&mut s, "variable.set", json!({"variable": "surface", "mode": "Dark", "value": {"alias": "bg"}}));
    assert_eq!(var(&s, "radius").values.get(&dark), Some(&VariableValue::Number(8.0)));
    assert_eq!(var(&s, "surface").values.get(&dark), Some(&VariableValue::Alias(bg.id.clone())));

    // Edit a variable's name, description, scopes, publishing and code syntax; duplicate one, delete one.
    ok(
        &mut s,
        "variable.update",
        json!({"variable": "radius", "name": "radius/md", "description": "Corners", "scopes": ["CORNER_RADIUS"], "hiddenFromPublishing": true, "codeSyntax": {"WEB": "--radius-md"}}),
    );
    let radius = var(&s, "radius/md");
    assert_eq!(
        (radius.description.as_str(), radius.scopes.clone(), radius.hidden_from_publishing, radius.code_syntax.get("WEB").map(String::as_str)),
        ("Corners", Some(vec!["CORNER_RADIUS".to_string()]), true, Some("--radius-md"))
    );
    let copy = ok(&mut s, "variable.duplicate", json!({"variable": "label"}))["id"].as_str().unwrap().to_string();
    assert_eq!((var(&s, &copy).name.as_str(), var(&s, &copy).values.get(&light)), ("label copy", Some(&VariableValue::String("Hi".into()))));
    ok(&mut s, "variable.delete", json!({"variable": "on"}));
    assert!(!has(&s, "on"));

    // Modes: rename, move to the front, add and remove.
    ok(&mut s, "variable.renameMode", json!({"collection": "Theme", "mode": "Dim", "name": "Night"}));
    ok(&mut s, "variable.moveMode", json!({"collection": "Theme", "mode": "Dark", "to": 0}));
    ok(&mut s, "variable.addMode", json!({"collection": "Theme", "name": "Spare"}));
    ok(&mut s, "variable.removeMode", json!({"collection": "Theme", "mode": "Spare"}));
    assert_eq!(mode_names(&s, &theme), ["Dark", "Light", "Night"]);

    // Collections: delete one with its variables, rename another.
    ok(&mut s, "variable.addCollection", json!({"name": "Scratch"}));
    ok(&mut s, "variable.add", json!({"collection": "Scratch", "name": "tmp", "kind": "number", "value": 1}));
    ok(&mut s, "variable.deleteCollection", json!({"collection": "Scratch"}));
    ok(&mut s, "variable.renameCollection", json!({"collection": "Theme", "name": "Colors"}));
    let collections: Vec<String> = s.doc().unwrap().variables.collections.iter().map(|c| c.name.clone()).collect();
    assert_eq!((collections, has(&s, "tmp")), (vec!["Colors".to_string()], false));

    // Bind a fill and a corner radius; a frame shows the Light mode.
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 200, "height": 200})));
    let r = node(&ok(&mut s, "shape.rectangle", json!({"parent": f, "x": 20, "y": 20, "width": 100, "height": 100})));
    ok(&mut s, "variable.bind", json!({"ids": [r], "field": "fill", "variable": "bg"}));
    ok(&mut s, "variable.bind", json!({"ids": [r], "field": "cornerRadius", "variable": "radius/md"}));
    assert_eq!((first_fill(&s, r), inspect(&s, r)["cornerRadius"].as_f64()), ("000000".to_string(), Some(8.0)), "the default mode is Dark now");
    ok(&mut s, "variable.setMode", json!({"ids": [f], "collection": "Colors", "mode": "Light"}));
    assert_eq!(stored(&s, f).var_modes.get(&theme), Some(&light));
    assert_eq!((first_fill(&s, r), inspect(&s, r)["cornerRadius"].as_f64()), ("FFFFFF".to_string(), Some(4.0)));
    let bound = stored(&s, r).bound;
    assert!(bound.values().any(|v| *v == bg.id) && bound.values().any(|v| *v == radius.id), "{bound:?}");

    // variable.list only reads: it answers the same after the reopen.
    let list = ok(&mut s, "variable.list", json!({}));
    assert_eq!(ok(&mut reopened(&s), "variable.list", json!({})), list);
    survives_save_and_reopen(&mut s, "variable-collections");
}

#[test]
fn extended_collection_overrides_and_imported_variables_survive_save_and_reopen() {
    use kition_design_doc::VariableValue;
    // A library file, made in the test, that publishes a "Theme" collection.
    let dir = std::env::temp_dir().join(format!("kition-design-roundtrip-{}-theme-library", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lib_path = dir.join("theme.kdesign").to_string_lossy().into_owned();
    let mut lib = Session::new();
    ok(&mut lib, "variable.addCollection", json!({"name": "Theme", "modes": ["Light", "Dark"]}));
    ok(
        &mut lib,
        "variable.add",
        json!({"collection": "Theme", "name": "primary", "kind": "color", "values": {"Light": {"rgb": "#0000FF"}, "Dark": {"rgb": "#FFFFFF"}}}),
    );
    let library = ok(&mut lib, "library.publish", json!({}))["id"].as_str().unwrap().to_string();
    ok(&mut lib, "file.saveAs", json!({"path": lib_path}));

    // Extend it; override the inherited variable in both modes, then reset the Dark override.
    let mut s = Session::new();
    ok(&mut s, "library.add", json!({"path": lib_path}));
    let ext = ok(&mut s, "library.extendCollection", json!({"library": library, "collection": "Theme"}))["id"].as_str().unwrap().to_string();
    let primary = |s: &Session| s.doc().unwrap().variables.variables.iter().find(|v| v.collection == ext && v.name == "primary").cloned().unwrap();
    let (light, dark) = {
        let c = s.doc().unwrap().variables.collection(&ext).unwrap();
        (c.modes[0].id.clone(), c.modes[1].id.clone())
    };
    let id = primary(&s).id;
    ok(&mut s, "variable.set", json!({"variable": id, "mode": "Light", "value": {"rgb": "#00FF00"}}));
    ok(&mut s, "variable.set", json!({"variable": id, "mode": "Dark", "value": {"rgb": "#FF0000"}}));
    assert_eq!(primary(&s).overrides.len(), 2);
    ok(&mut s, "variable.resetOverride", json!({"variable": id, "mode": "Dark"}));
    let v = primary(&s);
    assert_eq!(v.overrides.iter().collect::<Vec<_>>(), [&light]);
    let hex = |v: Option<&VariableValue>| match v {
        Some(VariableValue::Color(c)) => c.to_hex(),
        other => format!("{other:?}"),
    };
    assert_eq!((hex(v.values.get(&light)), hex(v.values.get(&dark))), ("00FF00".to_string(), "FFFFFF".to_string()), "Dark follows the library again");

    // Import variables exported from another design.
    let mut other = Session::new();
    ok(&mut other, "variable.addCollection", json!({"name": "Spacing"}));
    ok(&mut other, "variable.add", json!({"collection": "Spacing", "name": "gap", "kind": "number", "value": 8}));
    let exported = ok(&mut other, "variable.export", json!({}))["text"].as_str().unwrap().to_string();
    let r = ok(&mut s, "variable.import", json!({"variables": exported}));
    assert_eq!((r["collections"].as_u64(), r["variables"].as_u64()), (Some(1), Some(1)), "{r}");
    let gap = s.doc().unwrap().variables.get("gap").cloned().unwrap();
    assert_eq!(gap.values.values().collect::<Vec<_>>(), [&VariableValue::Number(8.0)]);

    // variable.export only reads: it answers the same after the reopen.
    let text = ok(&mut s, "variable.export", json!({}));
    assert!(text["text"].as_str().is_some_and(|t| t.contains("gap")), "{text}");
    assert_eq!(ok(&mut reopened(&s), "variable.export", json!({})), text);
    survives_save_and_reopen(&mut s, "extended-variables");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn pages_survive_save_and_reopen() {
    use kition_design_doc::NodeKind;
    let mut s = Session::new();
    let background = |s: &Session, p: NodeId| match stored(s, p).kind {
        NodeKind::Page { background, .. } => background.to_hex(),
        _ => panic!("{p} is not a page"),
    };
    let names = |s: &Session| s.doc().unwrap().pages.iter().map(|p| stored(s, *p).name).collect::<Vec<_>>();

    // Rename the first page and colour it; a new page takes its colour and becomes the open one.
    let cover = s.page().unwrap();
    ok(&mut s, "page.rename", json!({"id": cover, "name": "Cover"}));
    ok(&mut s, "page.setBackground", json!({"id": cover, "color": {"rgb": "#202020"}}));
    rect(&mut s, 0.0, 0.0, 100.0, 100.0);
    let screens = node(&ok(&mut s, "page.add", json!({"name": "Screens"})));
    assert_eq!((s.page().unwrap(), background(&s, cover), background(&s, screens)), (screens, "202020".to_string(), "202020".to_string()));
    ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 375, "height": 812, "name": "Home"}));

    // Duplicate it, add a divider, add a page and delete it, move the copy to the front.
    let copy = node(&ok(&mut s, "page.duplicate", json!({"id": screens})));
    let copied: Vec<String> = stored(&s, copy).children.iter().map(|c| stored(&s, *c).name).collect();
    assert_eq!(copied, ["Home"]);
    let divider = ok(&mut s, "page.add", json!({"name": "---"}));
    assert_eq!(divider["divider"], true, "{divider}");
    let scratch = node(&ok(&mut s, "page.add", json!({"name": "Scratch"})));
    ok(&mut s, "page.delete", json!({"id": scratch}));
    ok(&mut s, "page.move", json!({"id": copy, "index": 0}));
    assert_eq!(names(&s), ["Copy of Screens", "Cover", "Screens", "---"]);

    // Open the cover page (the open page belongs to the session) and add a layer there.
    ok(&mut s, "page.select", json!({"id": cover}));
    let dot = node(&ok(&mut s, "shape.ellipse", json!({"x": 200, "y": 0, "width": 20, "height": 20})));
    assert_eq!(s.doc().unwrap().page_of(dot), Some(cover));

    // page.list only reads: it answers the same after the reopen, on the same open page.
    let list = ok(&mut s, "page.list", json!({}));
    assert_eq!(list.as_array().map(Vec::len), Some(4), "{list}");
    let mut again = reopened(&s);
    ok(&mut again, "page.select", json!({"id": cover}));
    assert_eq!(ok(&mut again, "page.list", json!({})), list);
    survives_save_and_reopen(&mut s, "pages");
}

#[test]
fn guides_survive_save_and_reopen() {
    let mut s = Session::new();
    let guides = |s: &Session, owner: NodeId| -> Vec<(bool, f64)> { stored(s, owner).guides().iter().map(|g| (g.vertical, g.offset)).collect() };
    let page = s.page().unwrap();
    let f = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 400, "height": 300, "name": "Screen"})));
    let g = node(&ok(&mut s, "frame.add", json!({"x": 500, "y": 0, "width": 200, "height": 200, "name": "Other"})));

    // Guides on the page and on two top-level frames.
    assert_eq!(ok(&mut s, "guide.add", json!({"page": page, "vertical": true, "offset": 100}))["index"], 0);
    assert_eq!(ok(&mut s, "guide.add", json!({"vertical": false, "offset": 50}))["index"], 1);
    for (vertical, offset) in [(true, 40), (false, 60), (true, 200)] {
        ok(&mut s, "guide.add", json!({"frame": f, "vertical": vertical, "offset": offset}));
    }
    ok(&mut s, "guide.add", json!({"frame": g, "vertical": true, "offset": 10}));
    ok(&mut s, "guide.add", json!({"frame": g, "vertical": false, "offset": 20}));

    // Move two, remove one by index, select one (the selection belongs to the session) and remove it, clear a frame's.
    ok(&mut s, "guide.move", json!({"index": 1, "offset": 75}));
    ok(&mut s, "guide.move", json!({"frame": f, "index": 0, "offset": 20}));
    ok(&mut s, "guide.remove", json!({"frame": f, "index": 2}));
    assert_eq!(ok(&mut s, "guide.select", json!({"frame": f, "index": 1}))["index"], 1);
    ok(&mut s, "guide.remove", json!({}));
    ok(&mut s, "guide.clear", json!({"frame": g}));
    assert_eq!(guides(&s, page), [(true, 100.0), (false, 75.0)]);
    assert_eq!(guides(&s, f), [(true, 20.0)]);
    assert!(guides(&s, g).is_empty());
    survives_save_and_reopen(&mut s, "guides");
}

#[test]
fn prototype_interactions_flows_and_conditionals_survive_save_and_reopen() {
    use kition_design_doc::NodeKind;
    use kition_design_doc::proto::{Action, DeviceRotation, Flow};
    let mut s = Session::new();
    let interactions = |s: &Session, id: NodeId| serde_json::to_value(&stored(s, id).interactions).unwrap();
    let home = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 0, "width": 375, "height": 812, "name": "Home"})));
    let details = node(&ok(&mut s, "frame.add", json!({"x": 500, "y": 0, "width": 375, "height": 812, "name": "Details"})));
    let menu = node(&ok(&mut s, "frame.add", json!({"x": 1000, "y": 0, "width": 200, "height": 300, "name": "Menu"})));
    let btn = node(&ok(&mut s, "shape.rectangle", json!({"parent": home, "x": 20, "y": 700, "width": 335, "height": 48})));
    let link = node(&ok(&mut s, "shape.rectangle", json!({"parent": home, "x": 20, "y": 20, "width": 40, "height": 40})));
    ok(&mut s, "variable.addCollection", json!({"name": "State"}));
    ok(&mut s, "variable.add", json!({"collection": "State", "name": "count", "kind": "number", "value": 0}));
    ok(&mut s, "variable.add", json!({"collection": "State", "name": "open", "kind": "boolean", "value": false}));

    // A click that navigates (the short form), then other triggers, actions, transitions and easings.
    ok(&mut s, "proto.interaction.add", json!({"id": btn, "dest": details}));
    ok(
        &mut s,
        "proto.interaction.add",
        json!({"id": btn, "trigger": {"kind": "afterDelay", "delay": 800}, "action": {"kind": "openOverlay", "dest": menu, "closeOnOutside": false}, "transition": {"kind": "moveIn", "direction": "left"}, "duration": 400, "easing": "easeIn"}),
    );
    ok(&mut s, "proto.interaction.add", json!({"id": btn, "trigger": {"kind": "keyPress", "key": "Shift+K"}, "action": {"kind": "back"}}));
    ok(
        &mut s,
        "proto.interaction.add",
        json!({"id": link, "trigger": {"kind": "onHover"}, "action": {"kind": "openUrl", "url": "https://example.com"}}),
    );
    let list = interactions(&s, btn);
    assert_eq!(list.as_array().map(Vec::len), Some(3), "{list}");
    assert_eq!((list[0]["actions"][0]["kind"].clone(), list[0]["actions"][0]["dest"].clone()), (json!("navigate"), json!(details.0)), "{list}");
    assert_eq!(
        (list[1]["trigger"].clone(), list[1]["transition"]["kind"].clone(), list[1]["duration"].clone(), list[1]["easing"]["kind"].clone()),
        (json!({"kind": "afterDelay", "delay": 800}), json!("moveIn"), json!(400), json!("easeIn")),
        "{list}"
    );
    assert_eq!(list[1]["actions"][0]["closeOnOutside"], false, "{list}");
    assert_eq!(list[2]["trigger"], json!({"kind": "keyPress", "key": "Shift+K"}), "{list}");
    assert_eq!(interactions(&s, link)[0]["actions"][0]["url"], "https://example.com");

    // Edit the first, remove the third, clear the link's.
    ok(&mut s, "proto.interaction.set", json!({"id": btn, "index": 0, "duration": 450, "transition": {"kind": "dissolve"}}));
    ok(&mut s, "proto.interaction.remove", json!({"id": btn, "index": 2}));
    ok(&mut s, "proto.interaction.clear", json!({"ids": [link]}));
    let list = interactions(&s, btn);
    assert_eq!(
        (list.as_array().map(Vec::len), list[0]["duration"].clone(), list[0]["transition"]["kind"].clone()),
        (Some(2), json!(450), json!("dissolve")),
        "{list}"
    );
    assert!(stored(&s, link).interactions.is_empty());

    // Actions one at a time: a conditional after the navigate, with an else if and an else and actions in them.
    let r = ok(
        &mut s,
        "proto.action.add",
        json!({"id": btn, "index": 0, "action": {"kind": "conditional", "blocks": [{"expression": "count >= 3", "actions": []}]}}),
    );
    assert_eq!(r["path"], json!([1]));
    ok(&mut s, "proto.conditional.addBlock", json!({"id": btn, "index": 0, "path": [1]}));
    ok(&mut s, "proto.conditional.addBlock", json!({"id": btn, "index": 0, "path": [1], "else": true}));
    ok(&mut s, "proto.conditional.addBlock", json!({"id": btn, "index": 0, "path": [1], "expression": "open == true"}));
    ok(&mut s, "proto.conditional.setCondition", json!({"id": btn, "index": 0, "path": [1], "block": 1, "expression": "count < 10"}));
    ok(&mut s, "proto.conditional.removeBlock", json!({"id": btn, "index": 0, "path": [1], "block": 2}));
    ok(
        &mut s,
        "proto.action.add",
        json!({"id": btn, "index": 0, "path": [1, 0, 0], "action": {"kind": "setVariable", "variable": "count", "expression": "count + 1"}}),
    );
    ok(&mut s, "proto.action.add", json!({"id": btn, "index": 0, "path": [1, 1, 0], "action": {"kind": "back"}}));
    ok(&mut s, "proto.action.add", json!({"id": btn, "index": 0, "path": [1, 1, 1], "action": {"kind": "closeOverlay"}}));
    ok(&mut s, "proto.action.remove", json!({"id": btn, "index": 0, "path": [1, 1, 0]}));
    ok(&mut s, "proto.action.add", json!({"id": btn, "index": 0, "path": [1, 2, 0], "action": {"kind": "back"}}));
    ok(&mut s, "proto.action.add", json!({"id": btn, "index": 0, "path": [1, 2, 1], "action": {"kind": "navigate", "dest": home}}));
    assert_eq!(ok(&mut s, "proto.action.move", json!({"id": btn, "index": 0, "path": [1, 2, 1], "to": 0}))["path"], json!([1, 2, 0]));
    ok(&mut s, "proto.action.set", json!({"id": btn, "index": 0, "path": [1, 2, 1], "action": {"kind": "closeOverlay"}}));
    let actions = stored(&s, btn).interactions[0].actions.clone();
    assert_eq!(actions[0], Action::Navigate { dest: details, preserve_scroll: false });
    let Action::Conditional { blocks } = &actions[1] else { panic!("{actions:?}") };
    let shown: Vec<Option<String>> = blocks.iter().map(|b| b.condition.as_ref().map(|c| c.display(&s.doc().unwrap().variables))).collect();
    assert_eq!(shown, [Some("count >= 3".to_string()), Some("count < 10".to_string()), None]);
    assert!(matches!(blocks[0].actions[..], [Action::SetVariable { .. }]), "{blocks:?}");
    assert_eq!(blocks[1].actions, [Action::CloseOverlay]);
    assert_eq!(blocks[2].actions, [Action::Navigate { dest: home, preserve_scroll: false }, Action::CloseOverlay]);

    // Flows: two added, one renamed and described, one removed.
    assert_eq!(ok(&mut s, "proto.flow.add", json!({"start": home, "name": "Onboarding"}))["name"], "Onboarding");
    assert_eq!(ok(&mut s, "proto.flow.add", json!({"start": details}))["name"], "Flow 2");
    ok(&mut s, "proto.flow.rename", json!({"start": home, "name": "Sign up", "description": "First run"}));
    ok(&mut s, "proto.flow.remove", json!({"start": details}));
    // Prototype settings: a device turned, its finish, a background, responsive frames.
    ok(
        &mut s,
        "proto.settings",
        json!({"device": "iPhone 16", "rotation": "landscape", "finish": "Teal", "background": {"rgb": "#101010"}, "responsive": true}),
    );
    let NodeKind::Page { flows, prototype, .. } = stored(&s, s.page().unwrap()).kind else { panic!("not a page") };
    assert_eq!(flows, [Flow { name: "Sign up".into(), start: home, description: "First run".into() }]);
    assert_eq!(
        (prototype.device.as_str(), prototype.rotation, prototype.finish.as_str(), prototype.background.to_hex(), prototype.responsive),
        ("iPhone 16", DeviceRotation::Landscape, "Teal", "101010".to_string(), true)
    );

    // proto.evaluate only reads: it answers the same after the reopen.
    let value = ok(&mut s, "proto.evaluate", json!({"expression": "count + 1", "id": btn}));
    assert!(!value["value"].is_null(), "{value}");
    assert_eq!(ok(&mut reopened(&s), "proto.evaluate", json!({"expression": "count + 1", "id": btn})), value);
    survives_save_and_reopen(&mut s, "prototype");
}

#[test]
fn board_stickies_shapes_connectors_stamps_and_ink_survive_save_and_reopen() {
    use kition_design_doc::{BoardItem, BoardShape, End, Routing, Side, Stamp, StrokeCap};
    let mut s = Session::new();
    ok(&mut s, "file.newBoard", json!({"name": "Ideas"}));
    let item = |s: &Session, id: NodeId| stored(s, id).board.unwrap_or_else(|| panic!("{id} is not a board object"));
    let connector = |s: &Session, id: NodeId| match item(s, id) {
        BoardItem::Connector(c) => c,
        other => panic!("not a connector: {other:?}"),
    };
    let text_in = |s: &Session, id: NodeId| stored(s, id).children.iter().find_map(|c| stored(s, *c).kind.text().cloned()).unwrap();

    // A sticky, and the next one below it in the same colour.
    let a = node(&ok(&mut s, "board.sticky", json!({"x": 0, "y": 0, "text": "Ship it", "color": {"rgb": "#FFD966"}, "author": "Ada"})));
    assert_eq!(
        (item(&s, a), first_fill(&s, a), text_in(&s, a).characters),
        (BoardItem::Sticky { author: "Ada".into() }, "FFD966".to_string(), "Ship it".to_string())
    );
    let below = node(&ok(&mut s, "board.nextSticky", json!({"id": a, "side": "below"})));
    assert!(matches!(item(&s, below), BoardItem::Sticky { .. }));
    assert_eq!(first_fill(&s, below), "FFD966");
    assert!(xy(&s, below).0 == xy(&s, a).0 && xy(&s, below).1 > xy(&s, a).1, "{:?}", xy(&s, below));

    // A shape with text, joined to the sticky by a labelled elbow connector.
    let shape = node(&ok(
        &mut s,
        "board.shape",
        json!({"shape": "diamond", "x": 400, "y": 0, "width": 160, "height": 120, "text": "Decide", "color": {"rgb": "#A7C7E7"}}),
    ));
    assert_eq!((item(&s, shape), text_in(&s, shape).characters), (BoardItem::Shape { shape: BoardShape::Diamond }, "Decide".to_string()));
    let joined = ok(&mut s, "board.connector", json!({"from": a, "to": shape, "style": "elbow", "label": "next"}));
    let (k, label) = (node(&joined), id_of(&joined["label"]).unwrap_or_else(|| panic!("no label in {joined}")));
    let c = connector(&s, k);
    assert!(
        matches!((c.from, c.to, c.routing), (End::Node { node: x, .. }, End::Node { node: y, .. }, Routing::Elbow) if x == a && y == shape),
        "{c:?}"
    );
    assert_eq!(item(&s, label), BoardItem::Label { connector: k });

    // A connector from a free point, reattached to the second sticky's top and labelled.
    let free = node(&ok(&mut s, "board.connector", json!({"from": {"x": 0, "y": 600}, "to": {"x": 300, "y": 600}})));
    ok(&mut s, "board.reattach", json!({"id": free, "end": "to", "target": below, "side": "top"}));
    assert_eq!(connector(&s, free).to, End::Node { node: below, side: Side::Top });
    assert!(matches!(connector(&s, free).from, End::Point { .. }));
    let tag = id_of(&ok(&mut s, "board.label", json!({"id": free, "text": "then"}))["label"]).unwrap();
    assert_eq!((item(&s, tag), text_in(&s, tag).characters), (BoardItem::Label { connector: free }, "then".to_string()));

    // A stamp and a highlighter stroke.
    let stamp = node(&ok(&mut s, "board.stamp", json!({"x": 700, "y": 300, "stamp": "heart"})));
    assert!(matches!(item(&s, stamp), BoardItem::Stamp { stamp: Stamp::Heart, .. }));
    let ink = node(&ok(&mut s, "board.ink", json!({"points": [[0, 800], [100, 850], [200, 800]], "highlighter": true, "color": {"rgb": "#FF6600"}})));
    let drawn = stored(&s, ink);
    assert_eq!((drawn.board, drawn.blend), (Some(BoardItem::Ink), kition_design_color::BlendMode::Multiply));
    assert!(drawn.opacity < 1.0 && !drawn.strokes.is_empty());

    // Colours and styles.
    ok(&mut s, "board.setColor", json!({"ids": [a], "color": {"rgb": "#B4E7B0"}}));
    assert_eq!(first_fill(&s, a), "B4E7B0");
    let line = stored(&s, k).strokes;
    ok(&mut s, "board.setColor", json!({"ids": [k], "color": {"rgb": "#7C5CFF"}}));
    assert_ne!(stored(&s, k).strokes, line);
    ok(&mut s, "board.setStyle", json!({"ids": [shape], "shape": "ellipse", "fontSize": 24}));
    assert_eq!((item(&s, shape), text_in(&s, shape).style.font_size), (BoardItem::Shape { shape: BoardShape::Ellipse }, 24.0));
    ok(&mut s, "board.setStyle", json!({"ids": [k], "style": "curved", "endCap": "circleFilled"}));
    assert_eq!((connector(&s, k).routing, stored(&s, k).stroke.cap_end), (Routing::Curved, StrokeCap::CircleFilled));
    survives_save_and_reopen(&mut s, "board-objects");
}

#[test]
fn board_tables_templates_timers_and_votes_survive_save_and_reopen() {
    use kition_design_doc::{BoardItem, BoardTimer};
    let mut s = Session::new();
    ok(&mut s, "file.newBoard", json!({"name": "Retro"}));
    let texts = |s: &Session, r: &Value| -> Vec<Vec<String>> {
        r["cells"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_array().unwrap().iter().map(|c| text_data(s, id_of(c).unwrap()).characters).collect())
            .collect()
    };

    // A table, a column added, a row removed.
    let t = ok(&mut s, "board.table", json!({"x": 0, "y": 0, "cells": [["Name", "Role"], ["Ada", "Lead"]], "rows": 3}));
    let table = node(&t);
    assert_eq!(stored(&s, table).board, Some(BoardItem::Table));
    assert_eq!(texts(&s, &t), [["Name", "Role"], ["Ada", "Lead"], ["", ""]]);
    let r = ok(&mut s, "board.tableEdit", json!({"id": table, "action": "addColumn"}));
    assert_eq!(r["columns"], 3, "{r}");
    let r = ok(&mut s, "board.tableEdit", json!({"id": table, "action": "removeRow", "index": 2}));
    assert_eq!(texts(&s, &r), [["Name", "Role", ""], ["Ada", "Lead", ""]]);

    // A template from the list.
    let templates = ok(&mut s, "board.templates", json!({}));
    let first = templates[0]["id"].as_str().unwrap_or_else(|| panic!("no template in {templates}")).to_string();
    let placed = ok(&mut s, "board.template", json!({"name": first, "x": 2000, "y": 0}));
    let ids: Vec<NodeId> = placed["ids"].as_array().unwrap().iter().map(|v| id_of(v).unwrap()).collect();
    assert!(!ids.is_empty() && ids.iter().all(|i| s.doc().unwrap().contains(*i)), "{placed}");

    // The timer: started and stopped, started again, paused, resumed, paused and given two more minutes.
    assert_eq!(ok(&mut s, "board.timer", json!({"action": "start", "minutes": 3}))["state"], "running");
    assert_eq!(ok(&mut s, "board.timer", json!({"action": "stop"}))["state"], "off");
    ok(&mut s, "board.timer", json!({"action": "start", "minutes": 5}));
    ok(&mut s, "board.timer", json!({"action": "pause"}));
    ok(&mut s, "board.timer", json!({"action": "resume"}));
    ok(&mut s, "board.timer", json!({"action": "pause"}));
    assert_eq!(ok(&mut s, "board.timer", json!({"action": "add", "minutes": 2}))["state"], "paused");
    let Some(BoardTimer::Paused { left }) = s.doc().unwrap().timer else { panic!("{:?}", s.doc().unwrap().timer) };
    assert!(left > 6 * 60_000 && left <= 7 * 60_000, "{left}");

    // A vote started and cleared; another on stickies, cast, retracted and ended.
    let keep = node(&ok(&mut s, "board.sticky", json!({"x": 0, "y": 600, "text": "Keep", "author": "Ada"})));
    let drop = node(&ok(&mut s, "board.sticky", json!({"x": 300, "y": 600, "text": "Drop", "author": "Ada"})));
    ok(&mut s, "board.vote", json!({"action": "start"}));
    ok(&mut s, "board.vote", json!({"action": "clear"}));
    assert!(s.doc().unwrap().vote.is_none());
    ok(&mut s, "board.vote", json!({"action": "start", "votes": 2, "on": "stickies"}));
    for (voter, on) in [("Ada", keep), ("Ada", keep), ("Bo", drop)] {
        ok(&mut s, "board.vote", json!({"action": "cast", "id": on, "voter": voter}));
    }
    ok(&mut s, "board.vote", json!({"action": "retract", "id": keep, "voter": "Ada"}));
    ok(&mut s, "board.vote", json!({"action": "end"}));
    let doc = s.doc().unwrap();
    assert!(doc.vote.as_ref().is_some_and(|v| v.ended && v.per_person == 2), "{:?}", doc.vote);
    assert_eq!((doc.votes.get("Ada"), doc.votes.get("Bo")), (Some(&vec![keep]), Some(&vec![drop])));

    // board.templates, board.timerState and board.voteResults only read: they answer the same after the reopen.
    let timer = ok(&mut s, "board.timerState", json!({}));
    assert_eq!(timer["state"], "paused", "{timer}");
    let results = ok(&mut s, "board.voteResults", json!({"voter": "Ada"}));
    assert_eq!(results["state"], "ended", "{results}");
    let mut again = reopened(&s);
    assert_eq!(ok(&mut again, "board.templates", json!({})), templates);
    assert_eq!(ok(&mut again, "board.timerState", json!({})), timer);
    assert_eq!(ok(&mut again, "board.voteResults", json!({"voter": "Ada"})), results);
    survives_save_and_reopen(&mut s, "board-tables-votes");
}

#[test]
fn widgets_and_data_fills_survive_save_and_reopen() {
    // The tally widget (it shows 1, and 2 after a click on `inc`) and a note widget made here:
    // a `label` field and a `big` toggle in its menu, which redraws it small.
    let mut s = crate::widgets_tests::session();
    let look = |big: bool| {
        let text = if big { "Big" } else { "Small" };
        json!({"state": {"big": big}, "root": {"type": "frame", "name": "Note", "layout": "vertical", "padding": 10, "fill": "#FFFFFF", "children": [
            {"type": "text", "name": "Label", "field": "label", "text": text, "size": 14, "width": 120, "color": "#111111"},
        ]}, "menu": [{"item": "big", "label": "Big", "type": "toggle", "checked": big}]})
    };
    let mut w = crate::widgets_tests::W::default();
    let (field, big) = (w.has(r#""field":"label""#), w.has(r#""menu":"big""#));
    let (small, full) = (w.render(&look(false)), w.render(&look(true)));
    let wasm = w.build(&format!("(if {field} (then (return (i32.const 0)))) (if {big} (then {small} (return (i32.const 0)))) {full}"));
    let manifest = json!({"id": "org.test.note", "name": "Note", "version": "1.0.0", "main": "n.wasm", "api": 4, "widget": true, "permissions": {"access": "read"}});
    crate::plugins_tests::install(&mut s, manifest, &wasm);

    // Insert both, click the tally, pick the note's menu item and type in its field.
    let (tally, _) = crate::widgets_tests::insert(&mut s);
    assert_eq!(ok(&mut s, "widget.click", json!({"id": tally, "target": "inc"}))["state"], json!({"n": 2}));
    let note = node(&ok(&mut s, "widget.insert", json!({"plugin": "org.test.note", "x": 300, "y": 60})));
    assert_eq!(ok(&mut s, "widget.menu", json!({"id": note, "item": "big"}))["state"], json!({"big": false}));
    let r = ok(&mut s, "widget.setText", json!({"id": note, "field": "label", "value": "Hello"}));
    assert_eq!(r["state"], json!({"big": false, "label": "Hello"}), "{r}");
    let label = stored(&s, note).children[0];
    assert_eq!(text_data(&s, label).characters, "Hello");
    let widgets = ok(&mut s, "widget.list", json!({}));
    assert_eq!(widgets["widgets"].as_array().map(Vec::len), Some(2), "{widgets}");

    // Fill copies of a post with rows of text, placed in a row to its right.
    let post = node(&ok(&mut s, "frame.add", json!({"x": 0, "y": 400, "width": 200, "height": 100, "name": "Post"})));
    ok(&mut s, "text.add", json!({"text": "Title", "x": 10, "y": 10, "parent": post, "props": {"name": "Title"}}));
    let r = ok(&mut s, "data.fill", json!({"id": post, "rows": [{"name": "Post A", "Title": "Alpha"}, {"Title": "Beta"}], "gap": 50}));
    let copies: Vec<NodeId> = r["ids"].as_array().unwrap().iter().map(|v| id_of(v).unwrap()).collect();
    let title_of = |s: &Session, f: NodeId| {
        let doc = s.doc().unwrap();
        doc.subtree(f)
            .into_iter()
            .find_map(|i| doc.node(i).filter(|n| n.name == "Title").and_then(|n| n.kind.text()).map(|t| t.characters.clone()))
            .unwrap()
    };
    assert_eq!(copies.iter().map(|c| title_of(&s, *c)).collect::<Vec<_>>(), ["Alpha", "Beta"]);
    assert_eq!((stored(&s, copies[0]).name, xy(&s, copies[0])), ("Post A".to_string(), (250.0, 400.0)));
    assert_eq!(title_of(&s, post), "Title", "the source is untouched");

    // widget.list only reads: it answers the same after the reopen.
    assert_eq!(ok(&mut reopened(&s), "widget.list", json!({})), widgets);
    survives_save_and_reopen(&mut s, "widgets-data");
}
