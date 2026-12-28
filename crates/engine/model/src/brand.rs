//! `swatch.*` and `style.*`: the colors and the text styles of a brand. What takes one changes with it.

use kition_visual_kdm::{root_id, types};
use serde_json::{Value, json};

use crate::Edit;
use crate::params::{Params, Result, invalid, missing, typed};
use crate::values::{LETTERS, color, writes};

/// The most colors and the most text styles a design has.
pub const MAX_BRAND: usize = 500;

/// What a text style sets.
pub fn style_fields() -> Vec<&'static str> {
    LETTERS.into_iter().filter(|name| *name != "ranges").collect()
}

fn room(count: usize) -> Result<()> {
    if count >= MAX_BRAND { Err(invalid(format!("there are {MAX_BRAND} already, the most there are"))) } else { Ok(()) }
}

pub fn add_swatch(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    room(edit.model.swatches.len())?;
    let fields = json!({ "name": given.title("name")?, "color": given.require("color", color(&given, "color")?)? });
    let id = edit.add(&root_id(), "swatches", types::SWATCH, fields, None)?;
    Ok(json!({ "id": typed(types::SWATCH, &id) }))
}

pub fn set_swatch(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    if !edit.model.swatches.iter().any(|swatch| swatch.id == id) {
        return Err(missing(types::SWATCH, &id));
    }
    let color = given.require("color", color(&given, "color")?)?;
    edit.put(&id, "color", color)?;
    Ok(json!({ "used": crate::pages::users(edit, &id) }))
}

pub fn rename(edit: &mut Edit<'_, '_>, given: Params<'_>, ty: &str) -> Result<Value> {
    let id = given.id("id")?;
    let known = if ty == types::SWATCH {
        edit.model.swatches.iter().any(|swatch| swatch.id == id)
    } else {
        edit.model.text_styles.iter().any(|style| style.id == id)
    };
    if !known {
        return Err(missing(ty, &id));
    }
    edit.put(&id, "name", json!(given.title("name")?))?;
    Ok(json!({}))
}

fn check_color(edit: &Edit<'_, '_>, given: &Params<'_>) -> Result<()> {
    match given.opt_id("colorSwatch")? {
        Some(id) if !edit.tx.exists(&id) => Err(missing(types::SWATCH, &id)),
        _ => Ok(()),
    }
}

pub fn add_style(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    room(edit.model.text_styles.len())?;
    check_color(edit, &given)?;
    let fields = writes(&given, &style_fields(), 0)?;
    let mut value = json!({ "name": given.title("name")? });
    if let Some(object) = value.as_object_mut() {
        object.extend(fields.into_iter().filter(|(_, value)| !value.is_null()).map(|(name, value)| (name.to_owned(), value)));
    }
    let id = edit.add(&root_id(), "textStyles", types::TEXT_STYLE, value, None)?;
    Ok(json!({ "id": typed(types::TEXT_STYLE, &id) }))
}

pub fn set_style(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let id = given.id("id")?;
    if !edit.model.text_styles.iter().any(|style| style.id == id) {
        return Err(missing(types::TEXT_STYLE, &id));
    }
    check_color(edit, &given)?;
    let fields = writes(&given, &style_fields(), 0)?;
    if fields.is_empty() {
        return Err(invalid(format!("nothing to set: give one of {}", style_fields().join(", "))));
    }
    for (field, value) in fields {
        edit.put(&id, field, value)?;
    }
    Ok(json!({ "used": crate::pages::users(edit, &id) }))
}
