//! Every rule of `validate`: a design that breaks it is repaired, once, into what the rule says.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_kit::kdm::{KdmState, Tx};
use kition_visual_kdm::{DesignModel, MAX_DEPTH, root_id, types};
use serde_json::{Value, json};

fn after(change: impl FnOnce(&mut Tx<'_>)) -> KdmState {
    let mut state = design();
    write(&mut state, change);
    repaired(state)
}

#[test]
fn a_healthy_design_is_left_alone() {
    let mut state = design();
    let before = state.version();
    assert!(!kition_visual_kdm::file::repair_once(&mut state).unwrap());
    assert_eq!(state.version(), before);
}

#[test]
fn v1_an_entry_without_its_object_or_listed_twice_goes() {
    let state = after(|tx| tx.delete(&id("photo")).unwrap());
    assert_eq!(state.list(&id("card"), "layers").unwrap(), [id("badge")]);
    let state = after(|tx| tx.list_insert(&id("page"), "layers", 2, &id("badge")).unwrap());
    let twice = [state.list(&id("page"), "layers").unwrap(), state.list(&id("card"), "layers").unwrap()].concat();
    assert_eq!(twice.iter().filter(|layer| **layer == id("badge")).count(), 1);
}

#[test]
fn v2_what_nothing_holds_is_deleted_with_all_it_held() {
    let state = after(|tx| {
        tx.list_remove(&id("page"), "layers", 1).unwrap();
    });
    for gone in ["card", "photo", "badge"] {
        assert!(!state.exists(&id(gone)), "{gone}");
    }
    assert!(state.exists(&id("title")));
}

#[test]
fn v3_a_design_without_a_page_gets_one() {
    let state = after(|tx| {
        for page in ["story", "page"] {
            tx.delete(&id(page)).unwrap();
        }
    });
    let pages = state.list(&root_id(), "pages").unwrap();
    assert_eq!(pages, [id("page")]);
    assert!(state.list(&id("page"), "layers").unwrap().is_empty());
}

#[test]
fn v4_only_frames_and_groups_hold_layers_and_not_too_deep() {
    let state = after(|tx| add(tx, "badge", "layers", types::LAYER, "in-shape", layer("text", 0.0, 0.0, 10.0, 10.0)));
    assert!(state.exists(&id("badge")) && !state.exists(&id("in-shape")));
    let state = after(|tx| {
        let mut holder = "page".to_owned();
        for depth in 0..MAX_DEPTH + 2 {
            let name = format!("deep-{depth}");
            add(tx, &holder, "layers", types::LAYER, &name, layer("group", 0.0, 0.0, 1.0, 1.0));
            holder = name;
        }
    });
    assert!(state.exists(&id(&format!("deep-{}", MAX_DEPTH - 1))));
    assert!(!state.exists(&id(&format!("deep-{MAX_DEPTH}"))) && !state.exists(&id(&format!("deep-{}", MAX_DEPTH + 1))));
}

#[test]
fn v5_and_v6_a_size_of_nothing_stands_for_itself_and_looks_as_it_did() {
    let words = |state: &KdmState| DesignModel::read(state).layer(&id("title-2")).unwrap().1.words.clone().unwrap();
    let before = words(&design());
    assert_eq!((before.look.size, before.ranges[0].look.size), (144.0, 72.0), "all its font sizes are larger");
    // A size of a size is one too many.
    let state = after(|tx| tx.set(&id("page"), "source", json!("story")).unwrap());
    assert_eq!(state.get(&id("page"), "source").unwrap(), Value::Null);
    let page = DesignModel::read(&state);
    assert!(page.page(&id("page")).unwrap().source.is_none());
    // The layer it came from is on another page now.
    let state = after(|tx| {
        add(tx, "visual", "pages", types::PAGE, "other", json!({ "name": "Other", "size": { "width": 100, "height": 100 } }));
        tx.set(&id("story"), "source", json!("other")).unwrap();
    });
    assert_eq!(state.get(&id("title-2"), "source").unwrap(), Value::Null);
    assert_eq!(state.get(&id("title-2"), "text").unwrap(), json!("Hello world"));
    assert_eq!(words(&state).ranges[0].look.size, 72.0);
}

#[test]
fn v7_sizes_and_places_are_in_range() {
    let state = after(|tx| {
        tx.set(&id("page"), "size", json!({ "width": 0, "height": 999_999 })).unwrap();
        tx.set(&id("card"), "size", json!({ "width": -5, "height": 10 })).unwrap();
        tx.set(&id("card"), "position", json!({ "x": 9e9, "y": 1 })).unwrap();
    });
    let two = |name: &str, field: &str, members: [&str; 2]| {
        let held = state.get(&id(name), field).unwrap();
        members.map(|member| held[member].as_f64().unwrap())
    };
    assert_eq!(two("page", "size", ["width", "height"]), [1.0, 20_000.0]);
    assert_eq!(two("card", "size", ["width", "height"]), [0.0, 10.0]);
    assert_eq!(two("card", "position", ["x", "y"]), [200_000.0, 1.0]);
}

#[test]
fn v8_parts_of_a_text_are_in_order_and_in_it() {
    let state = after(|tx| {
        let ranges = json!([{ "start": 4, "end": 99, "fontSize": 20 }, { "start": 0, "end": 6, "fontWeight": 900 }, { "start": 50, "end": 60 }]);
        tx.set(&id("title"), "ranges", ranges).unwrap();
    });
    let held = state.get(&id("title"), "ranges").unwrap();
    assert_eq!(held, json!([{ "start": 0, "end": 6, "fontWeight": 900 }, { "start": 6, "end": 11, "fontSize": 20 }]));
}
