//! `page.*`: the pages of a design.

use kition_design_kdm::{MAX_PAGES, MAX_SIDE, MIN_SIDE, Page, page_fields, root_id, types};
use kition_kit::kdm::ObjectId;
use serde_json::{Value, json};

use crate::Edit;
use crate::params::{Params, Result, invalid, missing, typed};
use crate::values::{fill, reference};

impl<'a> Edit<'a, '_> {
    pub(crate) fn page(&self, id: &ObjectId) -> Result<&'a Page> {
        self.model.page(id).ok_or_else(|| missing(types::PAGE, id))
    }

    pub(crate) fn room_for_a_page(&self) -> Result<()> {
        self.room_for_another(0)
    }

    /// The same when `more` were added before it in this transaction.
    pub(crate) fn room_for_another(&self, more: usize) -> Result<()> {
        if self.model.pages.len() + more >= MAX_PAGES {
            Err(invalid(format!("the design has {MAX_PAGES} pages, the most there are")))
        } else {
            Ok(())
        }
    }
}

/// The width and the height that are given, both or neither.
pub(crate) fn size(given: &Params<'_>) -> Result<Option<(f64, f64)>> {
    match (given.number("width", MIN_SIDE, MAX_SIDE)?, given.number("height", MIN_SIDE, MAX_SIDE)?) {
        (Some(width), Some(height)) => Ok(Some((width, height))),
        (None, None) => Ok(None),
        _ => Err(invalid("`width` and `height` are given together")),
    }
}

/// What the page is filled with: the fields to write.
fn background(edit: &Edit<'_, '_>, given: &Params<'_>) -> Result<Vec<(&'static str, Value)>> {
    let (paint, swatch) = (fill(given, "fill")?, given.opt_id("fillSwatch")?);
    if paint.is_some() && swatch.is_some() {
        return Err(invalid("`fill` and `fillSwatch` are both given: a page has one of them"));
    }
    if let Some(id) = swatch {
        let known = edit.model.swatches.iter().any(|swatch| swatch.id == id) || edit.tx.exists(&id);
        return if known { Ok(vec![("fill", Value::Null), ("fillSwatch", json!(id.as_str()))]) } else { Err(missing(types::SWATCH, &id)) };
    }
    if let Some(paint) = paint {
        return Ok(vec![("fill", paint), ("fillSwatch", Value::Null)]);
    }
    Ok(["fill", "fillSwatch"].into_iter().filter(|name| given.cleared(name)).map(|name| (name, Value::Null)).collect())
}

pub fn insert(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    edit.room_for_a_page()?;
    let count = edit.tx.list_items(&root_id(), "pages")?.len();
    let (width, height) = size(&given)?.ok_or_else(|| invalid("`width` and `height` are required"))?;
    let name = given.given("name").map(|_| given.title("name")).transpose()?.map_or_else(|| format!("Page {}", count + 1), str::to_owned);
    let mut fields = page_fields(&name, width, height);
    for (name, value) in background(edit, &given)? {
        if value.is_null() {
            fields.remove(name)
        } else {
            fields.insert(name.to_owned(), value)
        };
    }
    let at = given.whole("index", 0, count as i64)?.map(|at| at as usize);
    let id = edit.add(&root_id(), "pages", types::PAGE, Value::Object(fields), at)?;
    Ok(json!({ "id": typed(types::PAGE, &id) }))
}

pub fn set(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    edit.page(&id)?;
    let (size, background) = (size(&given)?, background(edit, &given)?);
    if size.is_none() && background.is_empty() {
        return Err(invalid("nothing to set: give `width` and `height`, `fill` or `fillSwatch`"));
    }
    if let Some((width, height)) = size {
        edit.put(&id, "size", json!({ "width": width, "height": height }))?;
    }
    for (field, value) in background {
        edit.put(&id, field, value)?;
    }
    Ok(json!({}))
}

pub fn rename(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    edit.page(&id)?;
    edit.put(&id, "name", json!(given.title("name")?))?;
    Ok(json!({}))
}

pub fn move_page(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    edit.page(&id)?;
    let pages = edit.tx.list_items(&root_id(), "pages")?;
    let from = pages.iter().position(|page| *page == id).ok_or_else(|| missing(types::PAGE, &id))?;
    let to = given.require("index", given.whole("index", 0, pages.len() as i64 - 1)?)? as usize;
    if from != to {
        edit.tx.list_remove(&root_id(), "pages", from)?;
        edit.tx.list_insert(&root_id(), "pages", to, &id)?;
    }
    Ok(json!({}))
}

/// The page a page is another size of, or itself.
pub(crate) fn first_of(page: &Page) -> &ObjectId {
    page.source.as_ref().unwrap_or(&page.id)
}

/// Whether an object with these fields names the color or the style `id`.
pub(crate) fn names(fields: &serde_json::Map<String, Value>, id: &ObjectId) -> bool {
    let named = ["fillSwatch", "strokeSwatch", "colorSwatch", "textStyle"].iter().filter_map(|field| fields.get(*field));
    let in_parts = fields.get("ranges").and_then(Value::as_array).into_iter().flatten().filter_map(|range| range.get("colorSwatch"));
    named.chain(in_parts).filter_map(reference).any(|named| named == *id)
}

/// What names the color or the style `id`.
pub(crate) fn users(edit: &Edit<'_, '_>, id: &ObjectId) -> Vec<Value> {
    let names = |fields: &serde_json::Map<String, Value>| names(fields, id);
    let pages = edit.model.pages.iter().filter(|page| names(&page.own)).map(|page| typed(types::PAGE, &page.id));
    let layers = edit.model.every_layer().into_iter().filter(|(_, layer)| names(&layer.own)).map(|(_, layer)| typed(types::LAYER, &layer.id));
    let styles = edit.model.text_styles.iter().filter(|style| names(&style.own)).map(|style| typed(types::TEXT_STYLE, &style.id));
    pages.chain(layers).chain(styles).collect()
}
