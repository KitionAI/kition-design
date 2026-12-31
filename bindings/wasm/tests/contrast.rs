//! A few lost letters can change a name even if most of the sign is easy to read.
mod common;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::json;

fn warnings(doc: &DesignDocument) -> Vec<String> {
    doc.check()
        .into_iter()
        .filter(|one| one.code == "design.low-contrast")
        .map(|one| one.target.object_id.map(|id| id.text()).unwrap_or_default())
        .collect()
}

#[test]
fn a_circle_hides_the_end_of_a_name() {
    let mut doc = new(1080, 1920);
    let page = page(&doc);
    let clay = json!({ "rgb": "#C4532F" });
    run(&mut doc, "page.set", json!({ "id": page, "fill": { "color": { "rgb": "#F1E0CC" } } }));
    let circle = id(&run(
        &mut doc,
        "shape.add",
        json!({
            "parent": page, "geometry": { "preset": "ellipse" }, "fill": { "color": clay },
            "frame": { "x": 390, "y": 1217, "width": 758, "height": 758 }
        }),
    ));
    let name = id(&run(
        &mut doc,
        "text.add",
        json!({
            "parent": page, "text": "Finch & Oak", "fontFamily": "Lora", "fontSize": 69, "fontWeight": 700,
            "color": clay, "frame": { "x": 96, "y": 1749 }
        }),
    ));
    assert_eq!(warnings(&doc), [name]);
    run(&mut doc, "layer.set", json!({ "ids": [circle], "frame": { "x": 505 } }));
    assert!(warnings(&doc).is_empty());
}

#[test]
fn one_lost_letter_in_the_middle_but_not_the_space_next_to_it() {
    let mut doc = new(1080, 400);
    let page = page(&doc);
    let ink = json!({ "rgb": "#14203C" });
    let stripe = id(&run(
        &mut doc,
        "shape.add",
        json!({
            "parent": page, "fill": { "color": ink }, "frame": { "x": 0, "y": 120, "width": 1, "height": 130 }
        }),
    ));
    let text = "Express 19:20 to West Port";
    let sign = id(&run(
        &mut doc,
        "text.add",
        json!({
            "parent": page, "text": text, "fontFamily": "JetBrains Mono", "fontSize": 60,
            "color": ink, "frame": { "x": 60, "y": 150 }
        }),
    ));
    let [left, _, width, _] = frame(&mut doc, &sign);
    let step = width / text.chars().count() as f64;
    for (at, lost) in [(7, false), (8, true), (13, false)] {
        run(&mut doc, "layer.set", json!({ "ids": [stripe], "frame": { "x": left + f64::from(at) * step, "width": step } }));
        assert_eq!(warnings(&doc).is_empty(), !lost, "character {at}");
    }
}

#[test]
fn a_single_styled_character_on_the_last_line_uses_its_own_ink() {
    let mut doc = new(800, 800);
    let page = page(&doc);
    let text = "青石站\n云台站\n城南站\n平湖站\n北门站\n西河站";
    let end = text.chars().count();
    let label = id(&run(
        &mut doc,
        "text.add",
        json!({
            "parent": page, "text": text, "fontFamily": "Screen Sans SC", "fontSize": 64, "color": { "rgb": "#14203C" },
            "frame": { "x": 100, "y": 100, "width": 600 }, "align": "right",
            "ranges": [{ "start": end - 1, "end": end, "color": { "rgb": "#FEFEFE" } }]
        }),
    ));
    assert_eq!(warnings(&doc), [label.as_str()]);
    run(&mut doc, "text.set", json!({ "id": label, "ranges": [] }));
    assert!(warnings(&doc).is_empty());
}
