//! What a write is based on. An agent's write names the version of the design it was decided on, and is
//! refused when another changed since what is said here (`kition_kit::KitDocument::under`).

use std::collections::BTreeSet;

use kition_design_kdm::validate::FOLLOWED;
use kition_design_kdm::{DesignModel, Kind, Layer, root_id, types};
use kition_kit::kdm::{KdmState, ObjectId, UndoScope};
use kition_kit::{Premise, Under, Within};
use serde_json::Value;

use crate::compose::{brand, worn};
use crate::find::{Query, matches};
use crate::pages::first_of;
use crate::params::{Params, bare, named, typed};

/// Parameters that point at something the command does not change: it has to be there, no more.
const POINTS_AT: [&str; 5] = ["parent", "fillSwatch", "strokeSwatch", "colorSwatch", "textStyle"];

fn on(ty: &str, id: &ObjectId, fields: &[&str]) -> Premise {
    Premise::on(typed(ty, id)).fields(fields.iter().copied()).positions([""; 0])
}

/// A layer and all in it, as whole as they are.
fn all_of(layer: &Layer, held: &mut Vec<Premise>) {
    layer.each(&mut |layer| held.push(Premise::on(typed(types::LAYER, &layer.id)).positions([""; 0])));
}

/// What another size of a page is made from: all that is drawn or taken over, and which layers there are. A layer's
/// name is taken over as it is by then.
fn drawn(holder: Value, layers: &[Layer], under: &mut Under) {
    for layer in layers {
        let id = typed(types::LAYER, &layer.id);
        let fields = FOLLOWED.into_iter().chain(["hidden", "locked", "ignoredChecks"]);
        under.premises.push(Premise::on(id.clone()).fields(fields).positions(["position"]));
        if !layer.layers.is_empty() || matches!(layer.kind, Kind::Frame | Kind::Group) {
            drawn(id, &layer.layers, under);
        }
    }
    under.within.push(Within { parent: holder, field: "layers".into(), from: 0, to: layers.len(), time: None });
}

/// What `command` reads of the design beside the objects it names in `id` and `ids`, which are held whole.
pub fn under(model: &DesignModel, command: &str, params: &Value) -> Under {
    let given = |name: &str| params.get(name).filter(|value| !value.is_null());
    let ids = ["id", "ids"].into_iter().filter_map(given).flat_map(|ids| ids.as_array().map_or(std::slice::from_ref(ids), Vec::as_slice));
    let ids: BTreeSet<ObjectId> = ids.filter_map(Value::as_str).map(bare).collect();
    let mut premises = Vec::new();
    match command {
        "file.properties" if given("set").is_some() => premises.push(on(types::DESIGN, &root_id(), &["name"])),
        // Everything on the page decides where everything goes.
        "page.adapt" => {
            let named = given("id").and_then(Value::as_str).and_then(|id| model.page(&bare(id)));
            if let Some((named, page)) = named.and_then(|named| Some((named, model.page(first_of(named))?))) {
                let mut under = Under { premises: vec![on(types::PAGE, &page.id, &["size"])], ..Under::default() };
                if named.id != page.id {
                    under.premises.push(on(types::PAGE, &named.id, &[]));
                }
                drawn(typed(types::PAGE, &page.id), &page.layers, &mut under);
                return under;
            }
        }
        // The words that are replaced are those that were found.
        "edit.replace" => {
            if let Ok(query) = Params::new(params).and_then(|given| Query::of(&given)) {
                let texts: BTreeSet<ObjectId> = matches(model, &query).into_iter().map(|one| one.id).collect();
                premises.extend(texts.iter().map(|id| on(types::LAYER, id, &["text", "ranges"])));
            }
        }
        // What the page says is arranged anew, with the pages that follow it, where also the places go that were set
        // there; and its colors may be those of others.
        "page.compose" => {
            for page in ids.iter().filter_map(|id| model.page(id)) {
                let others: Vec<_> = model.sizes_of(&page.id).collect();
                premises.extend(others.iter().map(|other| on(types::PAGE, &other.id, &["name", "size", "layers"])));
                for layer in others.iter().chain([&page]).flat_map(|page| &page.layers) {
                    layer.each(&mut |layer| premises.push(Premise::on(typed(types::LAYER, &layer.id))));
                }
            }
            premises.extend(brand(model).iter().map(|id| on(types::SWATCH, id, &["name", "color"])));
        }
        // New colors are read where those before them were; on a page that has no brand color each layer takes its own,
        // by how large its words are, which a style may say.
        "page.recolor" => {
            for page in ids.iter().filter_map(|id| model.page(id)).filter_map(|page| model.page(first_of(page))) {
                if let Some(paints) = worn(model, page) {
                    premises.extend(paints.all().iter().map(|id| on(types::SWATCH, id, &["name", "color"])));
                    continue;
                }
                premises.push(on(types::PAGE, &page.id, &["fill", "fillSwatch", "layers"]));
                let mut styles: BTreeSet<ObjectId> = BTreeSet::new();
                for layer in &page.layers {
                    all_of(layer, &mut premises);
                    layer.each(&mut |layer| styles.extend(layer.own.get("textStyle").and_then(Value::as_str).map(ObjectId::from_string)));
                }
                premises.extend(styles.iter().map(|id| on(types::TEXT_STYLE, id, &["fontSize", "color", "colorSwatch"])));
            }
        }
        // What is in them goes, comes along or gets larger with them.
        "edit.delete" | "edit.duplicate" | "layer.resize" | "arrange.ungroup" => {
            for id in &ids {
                if let Some(page) = model.page(id) {
                    page.layers.iter().for_each(|layer| all_of(layer, &mut premises));
                } else if let Some((_, layer)) = model.layer(id) {
                    layer.layers.iter().for_each(|layer| all_of(layer, &mut premises));
                }
            }
        }
        _ => {}
    }
    // Where a layer lies on the page follows from what it lies in, and what it leaves out from its source.
    let fits = command == "text.set" && given("fit") == Some(&Value::Bool(true));
    if fits || command.starts_with("arrange.") || matches!(command, "layer.move" | "layer.resize") {
        let mut around: BTreeSet<ObjectId> = BTreeSet::new();
        for id in &ids {
            let mut at = id;
            while let Some(holder) = model.holder_of(at).filter(|holder| around.insert((*holder).clone())) {
                at = holder;
            }
        }
        for id in around.iter().filter(|id| !ids.contains(id)) {
            // In a frame that lays out its layers, each lies where the others leave room.
            let lays_out = model.layer(id).is_some_and(|(_, layer)| layer.layout.is_some());
            premises.push(match (model.page(id).is_some(), lays_out) {
                (true, _) => on(types::PAGE, id, &["size"]),
                (false, true) => on(types::LAYER, id, &["position", "size", "rotation", "layout", "layers"]),
                (false, false) => on(types::LAYER, id, &["position", "size", "rotation", "layout"]),
            });
        }
    }
    for source in ids.iter().filter_map(|id| model.layer(id)).filter_map(|(_, layer)| layer.source.as_ref()) {
        if command != "edit.delete" && !ids.contains(source) {
            premises.push(on(types::LAYER, source, &FOLLOWED));
        }
    }
    for id in POINTS_AT.iter().filter_map(|name| given(name)).filter(|id| id.is_string()) {
        premises.push(Premise::on(id.clone()).fields([""; 0]).positions([""; 0]));
    }
    Under { premises, ..Under::default() }
}

/// What the next step to take back, or to make again, wrote.
pub fn under_history(state: &KdmState, scope: UndoScope, undo: bool) -> Under {
    let touched = if undo { state.undo_touches_in(scope) } else { state.redo_touches_in(scope) };
    let premises = touched
        .into_iter()
        .map(|touch| {
            let id = ObjectId::from_string(&touch.id);
            Premise {
                id: Value::String(state.object_type(&id).map_or(touch.id, |ty| named(&ty, &id))),
                fields: touch.fields.map(|fields| fields.into_iter().collect()),
                ..Premise::default()
            }
        })
        .collect();
    Under { premises, ..Under::default() }
}
