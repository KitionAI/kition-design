//! `arrange.*`: groups, the order from back to front, and layers in line with each other.

use kition_design_kdm::{Point, Size, types};
use kition_design_scene::{Sheet, Spot, sheet};
use kition_kit::kdm::ObjectId;
use serde_json::{Value, json};

use crate::Edit;
use crate::layers::{keep_size, local, not_too_deep};
use crate::params::{Params, Result, invalid, missing, typed};

pub const HORIZONTAL: [&str; 3] = ["left", "center", "right"];
pub const VERTICAL: [&str; 3] = ["top", "center", "bottom"];

/// The layers `ids` names, which one thing holds, in their order from back to front.
fn beside(edit: &Edit<'_, '_>, ids: &[ObjectId]) -> Result<(ObjectId, Vec<ObjectId>)> {
    let first = ids.first().ok_or_else(|| invalid("`ids` names no layer"))?;
    let mut holder = None;
    for id in ids {
        edit.layer(id)?;
        let own = edit.model.holder_of(id).ok_or_else(|| missing(types::LAYER, id))?;
        if holder.is_some_and(|holder| holder != own) {
            return Err(invalid(format!(
                "layer:{} and layer:{} do not lie in the same page, frame or group: move one with layer.move",
                first.as_str(),
                id.as_str()
            )));
        }
        holder = Some(own);
    }
    let holder = holder.ok_or_else(|| missing(types::LAYER, first))?.clone();
    let ordered = edit.tx.list_items(&holder, "layers")?.into_iter().filter(|id| ids.contains(id)).collect();
    Ok((holder, ordered))
}

pub fn group(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let (holder, ids) = beside(edit, &given.ids("ids")?)?;
    let depth = edit.holder(&holder)?.depth;
    for id in &ids {
        not_too_deep(depth + 1, edit.layer(id)?.1)?;
    }
    edit.room(1)?;
    let page = edit.model.page_of(&holder).ok_or_else(|| missing(types::PAGE, &holder))?;
    let sheet = sheet(page);
    let held: Vec<(ObjectId, Point)> = sheet
        .every()
        .into_iter()
        .filter(|(placed, _)| ids.contains(&placed.layer.id))
        .map(|(placed, _)| (placed.layer.id.clone(), placed.position))
        .collect();
    let left = held.iter().map(|(_, at)| at.x).fold(f64::INFINITY, f64::min);
    let top = held.iter().map(|(_, at)| at.y).fold(f64::INFINITY, f64::min);
    let last = edit.tx.list_items(&holder, "layers")?.iter().rposition(|id| ids.contains(id)).unwrap_or(0);
    let name = given.given("name").map(|_| given.title("name")).transpose()?.unwrap_or("Group");
    let fields = json!({ "kind": "group", "name": name, "position": { "x": left, "y": top }, "size": { "width": 0, "height": 0 } });
    for id in &ids {
        edit.unlist(id)?;
    }
    let id = edit.add(&holder, "layers", types::LAYER, fields, Some(last + 1 - ids.len()))?;
    for (at, inner) in ids.iter().enumerate() {
        keep_size(edit, inner, &id)?;
        edit.tx.list_insert(&id, "layers", at, inner)?;
        if let Some((_, position)) = held.iter().find(|(held, _)| held == inner) {
            edit.put(inner, "position", json!({ "x": position.x - left, "y": position.y - top }))?;
        }
    }
    Ok(json!({ "id": typed(types::LAYER, &id) }))
}

pub fn ungroup(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let ids = given.ids("ids")?;
    let mut freed = Vec::new();
    for id in &ids {
        let (page, layer) = edit.layer(id)?;
        if !layer.kind.holds_layers() {
            return Err(invalid(format!("layer:{} is of the kind {}: only a group or a frame is taken apart", id.as_str(), layer.kind.word())));
        }
        if edit.model.holder_of(id).is_some_and(|holder| ids.contains(holder)) {
            return Err(invalid(format!("layer:{} lies in another of `ids`: take them apart one after the other", id.as_str())));
        }
        let holder = edit.model.holder_of(id).ok_or_else(|| missing(types::LAYER, id))?.clone();
        let sheet = sheet(page);
        let every = sheet.every();
        let spot_of = |id: &ObjectId| every.iter().find(|(placed, _)| placed.layer.id == *id).map(|(placed, spot)| (placed.size, *spot));
        let around = spot_of(&holder).map_or_else(Spot::default, |(_, spot)| spot);
        edit.let_go(std::slice::from_ref(id))?;
        let at = edit.tx.list_items(&holder, "layers")?.iter().position(|item| item == id).unwrap_or(0);
        edit.unlist(id)?;
        for (step, inner) in layer.layers.iter().enumerate() {
            keep_size(edit, &inner.id, &holder)?;
            edit.tx.list_remove(id, "layers", 0)?;
            edit.tx.list_insert(&holder, "layers", at + step, &inner.id)?;
            if let Some((size, spot)) = spot_of(&inner.id) {
                let (position, rotation) = local(size, spot, around);
                edit.put(&inner.id, "position", json!({ "x": position.x, "y": position.y }))?;
                edit.put(&inner.id, "rotation", if rotation == 0.0 && inner.source.is_none() { Value::Null } else { json!(rotation) })?;
            }
            if layer.opacity < 1.0 {
                edit.put(&inner.id, "opacity", json!(inner.opacity * layer.opacity))?;
            }
            freed.push(typed(types::LAYER, &inner.id));
        }
        edit.tx.delete(id)?;
    }
    Ok(json!({ "ids": freed }))
}

pub fn stack(edit: &mut Edit<'_, '_>, given: Params<'_>, command: &str) -> Result<Value> {
    let (holder, ids) = beside(edit, &given.ids("ids")?)?;
    let held = edit.tx.list_items(&holder, "layers")?;
    let mut order = held.clone();
    let chosen = |id: &ObjectId| ids.contains(id);
    match command {
        "arrange.bringToFront" => order.sort_by_key(|id| chosen(id)),
        "arrange.sendToBack" => order.sort_by_key(|id| !chosen(id)),
        "arrange.bringForward" => {
            for at in (1..order.len()).rev() {
                if order.get(at - 1).is_some_and(chosen) && !order.get(at).is_some_and(chosen) {
                    order.swap(at - 1, at);
                }
            }
        }
        _ => {
            for at in 1..order.len() {
                if order.get(at).is_some_and(chosen) && !order.get(at - 1).is_some_and(chosen) {
                    order.swap(at - 1, at);
                }
            }
        }
    }
    if order != held {
        for id in &ids {
            edit.unlist(id)?;
        }
        for (at, id) in order.iter().enumerate().filter(|(_, id)| chosen(id)) {
            edit.tx.list_insert(&holder, "layers", at, id)?;
        }
    }
    Ok(json!({}))
}

/// A chosen layer with the box around it on the page, and where what holds it lies.
struct Item {
    id: ObjectId,
    bounds: [f64; 4],
    position: Point,
    around: Spot,
}

fn items(edit: &Edit<'_, '_>, sheet: &Sheet<'_>, ids: &[ObjectId]) -> Result<Vec<Item>> {
    let every = sheet.every();
    let spot_of = |id: &ObjectId| every.iter().find(|(placed, _)| placed.layer.id == *id);
    ids.iter()
        .map(|id| {
            let (placed, spot) = spot_of(id).ok_or_else(|| invalid(format!("layer:{} is on another page than the first of `ids`", id.as_str())))?;
            let holder = edit.model.holder_of(id);
            let holder = holder.and_then(spot_of);
            if holder.is_some_and(|(holder, _)| holder.layer.layout.is_some()) {
                return Err(invalid(format!(
                    "layer:{} lies in a frame that lays out its layers: set the `align` of its `layout` with frame.set",
                    id.as_str()
                )));
            }
            Ok(Item {
                id: id.clone(),
                bounds: spot.bounds(placed.size),
                position: placed.position,
                around: holder.map_or_else(Spot::default, |(_, spot)| *spot),
            })
        })
        .collect()
}

/// Moves a layer by a distance on the page.
fn shift(edit: &mut Edit<'_, '_>, item: &Item, x: f64, y: f64) -> Result<()> {
    let by = item.around.inverse(x, y);
    if by.x.abs() < 1e-9 && by.y.abs() < 1e-9 {
        return Ok(());
    }
    edit.put(&item.id, "position", json!({ "x": item.position.x + by.x, "y": item.position.y + by.y }))?;
    Ok(())
}

pub fn align(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let ids = given.ids("ids")?;
    let (horizontal, vertical) = (given.word("horizontal", &HORIZONTAL)?, given.word("vertical", &VERTICAL)?);
    if horizontal.is_none() && vertical.is_none() {
        return Err(invalid("give `horizontal`, `vertical` or both"));
    }
    let first = ids.first().ok_or_else(|| invalid("`ids` names no layer"))?;
    let (page, _) = edit.layer(first)?;
    let (sheet, Size { width, height }) = (sheet(page), page.size);
    let items = items(edit, &sheet, &ids)?;
    // One layer is put in line with the page, several with each other.
    let whole = if items.len() == 1 {
        [0.0, 0.0, width, height]
    } else {
        let mut whole = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for [left, top, right, bottom] in items.iter().map(|item| item.bounds) {
            whole = [whole[0].min(left), whole[1].min(top), whole[2].max(right), whole[3].max(bottom)];
        }
        whole
    };
    let distance = |word: Option<&str>, [from, to]: [f64; 2], [start, end]: [f64; 2]| match word {
        None => 0.0,
        Some("left" | "top") => start - from,
        Some("center") => (start + end - from - to) / 2.0,
        Some(_) => end - to,
    };
    for item in &items {
        let [left, top, right, bottom] = item.bounds;
        let x = distance(horizontal, [left, right], [whole[0], whole[2]]);
        let y = distance(vertical, [top, bottom], [whole[1], whole[3]]);
        shift(edit, item, x, y)?;
    }
    Ok(json!({}))
}

pub fn distribute(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let ids = given.ids("ids")?;
    let axis = given.require("axis", given.word("axis", &["horizontal", "vertical"])?)?;
    if ids.len() < 3 {
        return Err(invalid("`ids` names fewer than 3 layers: the first and the last stay, and those between get the same room around them"));
    }
    let first = ids.first().ok_or_else(|| invalid("`ids` names no layer"))?;
    let (page, _) = edit.layer(first)?;
    let sheet = sheet(page);
    let side = |bounds: [f64; 4]| if axis == "horizontal" { (bounds[0], bounds[2]) } else { (bounds[1], bounds[3]) };
    let mut items = items(edit, &sheet, &ids)?;
    items.sort_by(|one, other| side(one.bounds).0.total_cmp(&side(other.bounds).0));
    let start = items.first().map_or(0.0, |item| side(item.bounds).0);
    let end = items.iter().map(|item| side(item.bounds).1).fold(f64::NEG_INFINITY, f64::max);
    let taken: f64 = items.iter().map(|item| side(item.bounds).1 - side(item.bounds).0).sum();
    let gap = (end - start - taken) / (items.len() - 1) as f64;
    let mut at = start;
    for item in &items {
        let (from, to) = side(item.bounds);
        let by = at - from;
        shift(edit, item, if axis == "horizontal" { by } else { 0.0 }, if axis == "horizontal" { 0.0 } else { by })?;
        at += to - from + gap;
    }
    Ok(json!({}))
}
