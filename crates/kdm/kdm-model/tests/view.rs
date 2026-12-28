//! What is left out is filled in: from the text style, the brand color and the page a page is a size of.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_visual_kdm::{DesignModel, Point, Size};
use serde_json::json;

#[test]
fn a_text_takes_its_style_and_the_brand_color() {
    let model = DesignModel::read(&design());
    let (_, title) = model.layer(&id("title")).unwrap();
    let words = title.words.as_ref().unwrap();
    assert_eq!((words.look.weight, words.look.size, &words.look.color), (700, 96.0, &json!({ "rgb": "#C8102E" })));
    assert_eq!((words.ranges[0].look.weight, words.ranges[0].look.size), (700, 48.0));
}

#[test]
fn a_page_of_another_size_follows_until_it_says_otherwise() {
    let mut state = design();
    let title = |state: &_| DesignModel::read(state).layer(&id("title-2")).unwrap().1.clone();
    let held = title(&state);
    assert_eq!((held.position, held.size), (Point { x: 80.0, y: 200.0 }, Size { width: 1380.0, height: 360.0 }));
    write(&mut state, |tx| {
        tx.set(&id("title"), "text", json!("New words")).unwrap();
        tx.set(&id("title"), "size", json!({ "width": 500, "height": 100 })).unwrap();
        tx.set(&id("title"), "hidden", json!(true)).unwrap();
        tx.set(&id("red"), "color", json!({ "rgb": "#0000FF" })).unwrap();
    });
    let held = title(&state);
    let words = held.words.as_ref().unwrap();
    // Its box is its own; so is whether it is hidden.
    assert_eq!((words.text.as_str(), held.size.width, held.hidden), ("New words", 1380.0, false));
    assert_eq!(words.look.color, json!({ "rgb": "#0000FF" }));
    // A color of its own takes the place of the brand color it followed.
    write(&mut state, |tx| tx.set(&id("title-2"), "color", json!({ "rgb": "#00FF00" })).unwrap());
    assert_eq!(title(&state).words.unwrap().look.color, json!({ "rgb": "#00FF00" }));
}

#[test]
fn a_page_of_another_size_has_the_background_of_its_source() {
    let model = DesignModel::read(&design());
    assert_eq!(model.page(&id("story")).unwrap().fill, Some(json!({ "color": { "rgb": "#FFFFFF" } })));
}
