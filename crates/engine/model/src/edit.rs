//! `edit.delete` and `edit.duplicate`, for every kind of object.

use std::collections::BTreeMap;

use kition_design_kdm::validate::layers_in;
use kition_design_kdm::view::{LAYER_FIELDS, Sizing};
use kition_design_kdm::{Layer, MAX_DISTANCE, root_id, types};
use kition_kit::kdm::ObjectId;
use serde_json::{Map, Value, json};

use crate::Edit;
use crate::layers::{size_in, takes};
use crate::pages::users;
use crate::params::{Params, Result, bare, invalid, named, not_found, typed};

/// `ids` with the frames that go with the last layer in them: one that is as large as what is in it would be an empty
/// spot of its color.
fn with_emptied(edit: &Edit<'_, '_>, mut ids: Vec<ObjectId>) -> Vec<ObjectId> {
    let mut at = 0;
    while let Some(id) = ids.get(at) {
        let holder = edit.model.holder_of(id).filter(|holder| !ids.contains(holder)).and_then(|holder| edit.model.layer(holder));
        let is_empty =
            |frame: &Layer| frame.layout.is_some() && frame.sizing.contains(&Sizing::Hug) && frame.layers.iter().all(|layer| ids.contains(&layer.id));
        if let Some((_, frame)) = holder.filter(|(_, frame)| is_empty(frame)) {
            ids.push(frame.id.clone());
        }
        at += 1;
    }
    ids
}

/// Pages that are another size of one follow it no more, and keep the background they had from it.
fn page_backgrounds_alone(edit: &mut Edit<'_, '_>, pages: &[ObjectId]) -> Result<()> {
    for page in pages.iter().filter_map(|id| edit.model.page(id)) {
        let bare = !page.own.contains_key("fill") && !page.own.contains_key("fillSwatch");
        let source = page.source.as_ref().and_then(|source| edit.model.page(source)).filter(|_| bare);
        let taken = source.and_then(|source| ["fill", "fillSwatch"].into_iter().find_map(|field| Some((field, source.own.get(field)?.clone()))));
        if let Some((field, value)) = taken {
            edit.put(&page.id, field, value)?;
        }
        edit.put(&page.id, "source", Value::Null)?;
    }
    Ok(())
}

/// Pages that are other sizes of one are pages of their own from now on, and look as they did.
pub fn stand_alone(edit: &mut Edit<'_, '_>, pages: &[ObjectId]) -> Result<()> {
    for page in pages.iter().filter_map(|id| edit.model.page(id)) {
        for layer in layers_in(edit.tx, &page.id) {
            kition_design_kdm::validate::stand_alone(edit.tx, &layer)?;
        }
    }
    page_backgrounds_alone(edit, pages)
}

pub fn delete(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let ids = with_emptied(edit, given.ids("ids")?);
    let is_page = |id: &ObjectId| edit.model.page(id).is_some();
    if edit.model.pages.iter().all(|page| ids.contains(&page.id)) {
        return Err(invalid("a design has at least one page: insert another before the last one is deleted"));
    }
    let mut gone: Vec<ObjectId> = Vec::new();
    for id in &ids {
        if is_page(id) || edit.model.layer(id).is_some() {
            for inner in [id.clone()].into_iter().chain(layers_in(edit.tx, id)) {
                if !gone.contains(&inner) {
                    gone.push(inner);
                }
            }
        }
    }
    let left = |user: &Value| user.as_str().is_some_and(|user| !gone.contains(&bare(user)) && !ids.contains(&bare(user)));
    let mut brand = Vec::new();
    for id in ids.iter().filter(|id| !gone.contains(id)) {
        let (ty, field) = if edit.model.swatches.iter().any(|swatch| swatch.id == *id) {
            (types::SWATCH, "swatches")
        } else if edit.model.text_styles.iter().any(|style| style.id == *id) {
            (types::TEXT_STYLE, "textStyles")
        } else {
            return Err(not_found(format!("nothing in the design is {}", id.as_str())));
        };
        let users: Vec<Value> = users(edit, id).into_iter().filter(left).collect();
        if !users.is_empty() {
            let some: Vec<&str> = users.iter().take(20).filter_map(Value::as_str).collect();
            return Err(invalid(format!("{} is used {} times ({}): give those another first", named(ty, id), users.len(), some.join(", "))));
        }
        brand.push((field, id.clone()));
    }
    // What other sizes took from them is written there first.
    edit.let_go(&gone)?;
    let orphans: Vec<ObjectId> = edit
        .model
        .pages
        .iter()
        .filter(|page| !gone.contains(&page.id) && page.source.as_ref().is_some_and(|source| gone.contains(source)))
        .map(|page| page.id.clone())
        .collect();
    page_backgrounds_alone(edit, &orphans)?;
    for id in &ids {
        if let Some(at) = edit.tx.list_items(&root_id(), "pages")?.iter().position(|page| page == id) {
            edit.tx.list_remove(&root_id(), "pages", at)?;
        } else {
            edit.unlist(id)?;
        }
    }
    for id in &gone {
        edit.tx.delete(id)?;
    }
    for (field, id) in brand {
        if let Some(at) = edit.tx.list_items(&root_id(), field)?.iter().position(|item| *item == id) {
            edit.tx.list_remove(&root_id(), field, at)?;
        }
        edit.tx.delete(&id)?;
    }
    Ok(json!({}))
}

/// The fields of an object as they are stored.
fn stored(edit: &Edit<'_, '_>, id: &ObjectId, names: &[&str]) -> Map<String, Value> {
    names.iter().filter_map(|name| Some(((*name).to_owned(), edit.tx.get(id, name).ok().filter(|value| !value.is_null())?))).collect()
}

impl Edit<'_, '_> {
    /// Copies a layer and all in it into `holder` at `at`. `came`: what each copy is of, by the original.
    pub(crate) fn copy_layer(&mut self, id: &ObjectId, holder: &ObjectId, at: usize, came: &mut BTreeMap<ObjectId, ObjectId>) -> Result<ObjectId> {
        let fields = stored(self, id, &LAYER_FIELDS);
        let copy = self.add(holder, "layers", types::LAYER, Value::Object(fields), Some(at))?;
        came.insert(id.clone(), copy.clone());
        for (at, inner) in self.tx.list_items(id, "layers")?.iter().enumerate() {
            self.copy_layer(inner, &copy, at, came)?;
        }
        Ok(copy)
    }
}

pub fn duplicate(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let ids = given.ids("ids")?;
    let parent = given.opt_id("parent")?;
    let to = parent.as_ref().map(|parent| edit.holder(parent)).transpose()?;
    let offset = match given.object("offset")? {
        None => (0.0, 0.0),
        Some(offset) => {
            offset.only(&["x", "y"])?;
            let side = |key: &str| -> Result<f64> { offset.require(key, offset.number(key, -MAX_DISTANCE, MAX_DISTANCE)?) };
            (side("x")?, side("y")?)
        }
    };
    let mut copies = Vec::new();
    for id in &ids {
        if let Some(page) = edit.model.page(id) {
            if parent.is_some() || given.given("offset").is_some() {
                return Err(invalid("`parent` and `offset` are for layers: a page is copied behind itself"));
            }
            edit.room_for_a_page()?;
            edit.room(layers_in(edit.tx, id).len())?;
            let mut fields = stored(edit, id, &["size", "fill", "fillSwatch", "source"]);
            fields.insert("name".into(), json!(format!("{} copy", page.name.chars().take(190).collect::<String>())));
            let at = edit.tx.list_items(&root_id(), "pages")?.iter().position(|page| page == id).map(|at| at + 1);
            let copy = edit.add(&root_id(), "pages", types::PAGE, Value::Object(fields), at)?;
            let mut came = BTreeMap::new();
            for (at, layer) in edit.tx.list_items(id, "layers")?.iter().enumerate() {
                edit.copy_layer(layer, &copy, at, &mut came)?;
            }
            copies.push(typed(types::PAGE, &copy));
        } else if let Some((page, layer)) = edit.model.layer(id) {
            edit.room(1 + layers_in(edit.tx, id).len())?;
            let own = edit.model.holder_of(id).cloned();
            let holder = to.as_ref().map(|to| to.id.clone()).or(own.clone()).ok_or_else(|| invalid("the layer lies nowhere"))?;
            if let Some(to) = &to {
                takes(to, layer, "copied")?;
            }
            let there = edit.model.page_of(&holder).map(|page| page.id.clone());
            let items = edit.tx.list_items(&holder, "layers")?;
            let at =
                if Some(&holder) == own.as_ref() { items.iter().position(|item| item == id).map_or(items.len(), |at| at + 1) } else { items.len() };
            let mut came = BTreeMap::new();
            let copy = edit.copy_layer(id, &holder, at, &mut came)?;
            if Some(&holder) != own.as_ref() {
                for (field, value) in size_in(edit, id, &holder) {
                    edit.put(&copy, field, value)?;
                }
            }
            // On another page there is nothing for it to follow.
            if there.as_ref() != Some(&page.id) {
                for copy in came.values() {
                    kition_design_kdm::validate::stand_alone(edit.tx, copy)?;
                }
            }
            if offset != (0.0, 0.0) {
                edit.put(&copy, "position", json!({ "x": layer.position.x + offset.0, "y": layer.position.y + offset.1 }))?;
            }
            copies.push(typed(types::LAYER, &copy));
        } else {
            return Err(not_found(format!("there is no page and no layer {}", id.as_str())));
        }
    }
    Ok(json!({ "ids": copies }))
}
