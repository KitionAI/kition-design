//! Designs written straight into a KDM state, past the commands that would refuse them.
#![allow(dead_code)]

use kition_kit::kdm::{ActorId, KdmState, ObjectId, Origin, Tx};
use kition_visual_kdm::{create_kdm_state, fields, file, types};
use serde_json::{Value, json};

pub fn id(text: &str) -> ObjectId {
    ObjectId::from_string(text)
}

/// Creates an object at the end of a list of another.
pub fn add(tx: &mut Tx<'_>, owner: &str, field: &str, ty: &str, name: &str, value: Value) {
    tx.create_with_id(ty, &id(name), fields(value)).unwrap();
    let at = tx.list_items(&id(owner), field).unwrap().len();
    tx.list_insert(&id(owner), field, at, &id(name)).unwrap();
}

pub fn layer(kind: &str, x: f64, y: f64, width: f64, height: f64) -> Value {
    json!({ "kind": kind, "name": kind, "position": { "x": x, "y": y }, "size": { "width": width, "height": height } })
}

/// `layer` with more members.
pub fn with(mut layer: Value, more: Value) -> Value {
    if let (Value::Object(layer), Value::Object(more)) = (&mut layer, more) {
        layer.extend(more);
    }
    layer
}

pub fn write(state: &mut KdmState, write: impl FnOnce(&mut Tx<'_>)) {
    state
        .transact(&Origin::person("person:test"), |tx| {
            write(tx);
            Ok(())
        })
        .unwrap();
}

/// A page with a title in a brand color and a card of two layers, and another size of it.
pub fn design() -> KdmState {
    let mut state = create_kdm_state("Test", 1080.0, 1440.0, ActorId::random(), &Origin::system("create")).unwrap();
    write(&mut state, |tx| {
        add(tx, "visual", "swatches", types::SWATCH, "red", json!({ "name": "Red", "color": { "rgb": "#C8102E" } }));
        add(tx, "visual", "textStyles", types::TEXT_STYLE, "heading", json!({ "name": "Heading", "fontWeight": 700, "fontSize": 96 }));
        add(
            tx,
            "page",
            "layers",
            types::LAYER,
            "title",
            with(
                layer("text", 80.0, 80.0, 920.0, 240.0),
                json!({ "text": "Hello world", "textStyle": "heading", "colorSwatch": "red", "ranges": [{ "start": 0, "end": 5, "fontSize": 48 }] }),
            ),
        );
        add(
            tx,
            "page",
            "layers",
            types::LAYER,
            "card",
            with(layer("frame", 80.0, 400.0, 920.0, 600.0), json!({ "fill": { "color": { "rgb": "#FFFFFF" } } })),
        );
        add(tx, "card", "layers", types::LAYER, "photo", layer("image", 0.0, 0.0, 400.0, 600.0));
        add(tx, "card", "layers", types::LAYER, "badge", layer("shape", 440.0, 40.0, 100.0, 100.0));
        add(tx, "visual", "pages", types::PAGE, "story", json!({ "name": "Story", "size": { "width": 1080, "height": 1920 }, "source": "page" }));
        add(
            tx,
            "story",
            "layers",
            types::LAYER,
            "title-2",
            json!({ "kind": "text", "name": "text", "source": "title", "position": { "x": 80, "y": 200 }, "size": { "width": 1380, "height": 360 }, "sourceScale": 1.5 }),
        );
    });
    state
}

pub fn repaired(mut state: KdmState) -> KdmState {
    assert!(file::repair_once(&mut state).unwrap(), "nothing was repaired");
    let version = state.version();
    assert!(!file::repair_once(&mut state).unwrap(), "a second repair wrote");
    assert_eq!(state.version(), version);
    state
}
