//! Other words and larger letters in the room there is: `text.set` with `fit`, and what goes with the last words in it.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::diagnostics::Severity;
use serde_json::{Value, json};

/// Every layer of the first page, with what is in it.
fn every(doc: &DesignDocument) -> Vec<Value> {
    fn each(layers: &Value, all: &mut Vec<Value>) {
        for layer in layers.as_array().into_iter().flatten() {
            all.push(layer.clone());
            each(&layer["layers"], all);
        }
    }
    let mut all = Vec::new();
    each(&doc.inspect().unwrap()["pages"][0]["layers"], &mut all);
    all
}

fn called(doc: &DesignDocument, name: &str) -> Value {
    every(doc).into_iter().find(|layer| layer["name"] == name).unwrap_or_else(|| panic!("no layer {name}"))
}

fn composed(arrangement: &str, words: Value) -> DesignDocument {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": arrangement, "look": "harvest", "words": words }));
    doc
}

/// The words and the size of a layer after `text.set`.
fn set(doc: &mut DesignDocument, layer: &Value, more: Value) -> (String, f64) {
    let mut params = json!({ "id": layer["id"], "fit": true });
    params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    run(doc, "text.set", params);
    let now = get(doc, layer["id"].as_str().unwrap());
    let found: Vec<String> = doc.check().into_iter().filter(|one| one.severity != Severity::Info).map(|one| one.message).collect();
    assert!(found.is_empty(), "{found:?}");
    let shown = every(doc).into_iter().find(|one| one["id"] == layer["id"]).unwrap();
    (now["text"].as_str().unwrap().to_owned(), shown["fontSize"].as_f64().unwrap())
}

fn market() -> Value {
    json!({ "title": "二手市集", "subtitle": "闲置好物，换个主人", "details": ["本周六 9:00", "中心花园"] })
}

#[test]
fn a_larger_heading_stays_on_the_page() {
    let mut doc = composed("sunrise", market());
    let title = called(&doc, "标题");
    let was = title["fontSize"].as_f64().unwrap();
    // Too wide for one line as large as that: two, broken between words.
    assert_eq!(set(&mut doc, &title, json!({ "fontSize": was * 1.3 })), ("二手\n市集".to_owned(), was * 1.3));
    // Without `fit` a command does what it is told, no more.
    let mut doc = composed("sunrise", market());
    let title = called(&doc, "标题");
    run(&mut doc, "text.set", json!({ "id": title["id"], "fontSize": was * 1.3 }));
    assert_eq!(called(&doc, "标题")["text"], "二手市集");
}

#[test]
fn other_words_get_the_room_the_first_had() {
    let mut doc = composed("sunrise", market());
    let title = called(&doc, "标题");
    let was = title["fontSize"].as_f64().unwrap();
    let (text, size) = set(&mut doc, &title, json!({ "text": "Flea Market" }));
    assert_eq!(text, "Flea Market");
    assert!(size > was * 0.6 && size < was, "{size} of {was}");
    // Words that have room keep their size, and breaks that were given stay.
    assert_eq!(set(&mut doc, &title, json!({ "text": "市集", "fontSize": 200 })), ("市集".to_owned(), 200.0));
    assert_eq!(set(&mut doc, &title, json!({ "text": "周末\n市集" })), ("周末\n市集".to_owned(), 200.0));
    // Small words go on in the next line by themselves.
    let subtitle = called(&doc, "副标题");
    let long = "闲置好物，换个主人，也给自己换个心情，带上你不用的东西来吧";
    assert_eq!(set(&mut doc, &subtitle, json!({ "text": long })), (long.to_owned(), subtitle["fontSize"].as_f64().unwrap()));
}

#[test]
fn a_heading_without_a_box_ends_before_the_edge_of_the_page() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    for (x, align) in [(80, "left"), (400, "left"), (700, "right")] {
        let made = run(
            &mut doc,
            "text.add",
            json!({ "parent": page, "text": "Hello", "fontFamily": "Inter", "fontSize": 120, "align": align, "frame": { "x": x, "y": 200 } }),
        );
        let layer = json!({ "id": made["id"] });
        let (text, _) = set(&mut doc, &layer, json!({ "text": "Hello again everybody" }));
        assert_eq!(text.replace('\n', " "), "Hello again everybody");
        run(&mut doc, "edit.delete", json!({ "ids": [made["id"]] }));
    }
}

#[test]
fn a_title_typed_longer_goes_on_in_the_next_line() {
    for arrangement in ["sunrise", "bands", "loud", "blocks", "hills", "invitation", "arch", "quote", "figure"] {
        let words = if arrangement == "quote" { json!({ "title": "今晚维护" }) } else { json!({ "title": "今晚维护", "figure": "5折" }) };
        let mut doc = composed(arrangement, words);
        let title = called(&doc, "标题");
        run(&mut doc, "text.set", json!({ "id": title["id"], "text": "今晚十点到明天早上六点系统维护" }));
        let over = |one: &Value| one["frame"]["width"].as_f64().unwrap() > 1080.0;
        assert!(!over(&called(&doc, "标题")), "{arrangement}");
    }
}

#[test]
fn a_title_is_drawn_with_the_breaks_it_was_given() {
    let mut wrapped = Vec::new();
    let list = run(&mut new(100, 100), "arrangement.list", json!({}));
    let looks: Vec<&Value> = list["looks"].as_array().unwrap().iter().map(|look| &look["id"]).collect();
    let titles = ["城市夜跑活动", "芋泥波波", "Yoga on the grass", "WE HALVED OUR CLOUD BILL", "三里屯的 Summer Market", "早起的五个办法"];
    for arrangement in list["arrangements"].as_array().unwrap().iter().filter(|one| one["needs"].is_null() && one["marked"].is_null()) {
        for (at, title) in titles.iter().enumerate() {
            for look in looks.iter().skip(at % 3).step_by(3) {
                for (width, height) in [(1080, 1440), (1200, 630)] {
                    let mut doc = new(width, height);
                    let page = page(&doc);
                    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": arrangement["id"], "look": look, "words": { "title": title } }));
                    for layer in every(&doc)
                        .iter()
                        .filter(|one| one["name"].as_str().is_some_and(|name| name.starts_with("Title") || name.starts_with("标题")))
                    {
                        let held = get(&mut doc, layer["id"].as_str().unwrap());
                        let line = layer["fontSize"].as_f64().unwrap() * held["lineSpacing"].as_f64().unwrap();
                        let (drawn, given) = (layer["frame"]["height"].as_f64().unwrap() / line, layer["text"].as_str().unwrap().split('\n').count());
                        if drawn > given as f64 + 0.5 {
                            wrapped.push(format!("{} {look} {width}: {:?} in {drawn:.1} lines", arrangement["id"], layer["text"]));
                        }
                    }
                }
            }
        }
    }
    assert!(wrapped.is_empty(), "{} {}", wrapped.len(), wrapped.join("\n"));
}

#[test]
fn a_button_goes_with_its_words() {
    let words = json!({ "title": "Autumn market", "details": ["10 October"], "action": "Come by" });
    let mut doc = composed("sunrise", words);
    let holder = |doc: &DesignDocument| {
        every(doc).into_iter().filter(|one| one["layers"].as_array().is_some_and(|all| all.iter().any(|one| one["name"] == "Action"))).count()
    };
    assert_eq!(holder(&doc), 1);
    let count = every(&doc).len();
    let action = called(&doc, "Action")["id"].clone();
    run(&mut doc, "edit.delete", json!({ "ids": [action] }));
    assert_eq!((holder(&doc), every(&doc).len()), (0, count - 2));
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!((holder(&doc), every(&doc).len()), (1, count));
    // One with something left in it stays, and one that has a size of its own.
    let page = page(&doc);
    let card = run(
        &mut doc,
        "frame.add",
        json!({ "parent": page, "frame": { "x": 0, "y": 0, "width": 300, "height": 200 }, "layout": { "direction": "vertical" } }),
    );
    let inner = run(&mut doc, "text.add", json!({ "parent": card["id"], "text": "One" }));
    run(&mut doc, "edit.delete", json!({ "ids": [inner["id"]] }));
    assert!(every(&doc).iter().any(|one| one["id"] == card["id"]));
}
