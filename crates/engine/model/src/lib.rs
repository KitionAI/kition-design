//! `kition-design-model`: the Design kit's commands.
//!
//! Every command that changes a design is one transaction: it reads the design as it was
//! (`kition_design_kdm::DesignModel`) and writes the transaction, or refuses and writes nothing. What it
//! would break of the design's rules (`kition_design_kdm::validate`) it refuses, and says what to do
//! instead. Parameters and answers name objects by typed ids (`layer:…`).

use kition_design_kdm::validate::stand_alone;
use kition_design_kdm::{DesignModel, Kind};
use kition_kit::kdm::{ObjectId, Tx};
use serde_json::{Value, json};

pub(crate) use kition_design_kdm::MAX_DISTANCE;

pub mod adapt;
pub mod arrange;
pub mod brand;
pub mod brought;
pub mod catalogue;
pub mod compose;
pub mod edit;
pub mod find;
mod fit;
pub mod layers;
pub mod pages;
pub mod params;
pub mod premises;
pub mod read;
pub mod values;

pub use params::Result;
use params::{Params, invalid};

/// What a command works on: the design before it and the transaction it writes.
pub struct Edit<'a, 'b> {
    pub model: &'a DesignModel,
    pub tx: &'a mut Tx<'b>,
}

/// Runs a command that changes the design.
pub fn run(model: &DesignModel, tx: &mut Tx<'_>, command: &str, params: &Value) -> Result<Value> {
    let given = Params::new(params)?;
    let edit = &mut Edit { model, tx };
    match command {
        "page.insert" => pages::insert(edit, given),
        "page.set" => pages::set(edit, given),
        "page.rename" => pages::rename(edit, given),
        "page.move" => pages::move_page(edit, given),
        "page.adapt" => adapt::adapt(edit, given),
        "frame.add" => layers::add_frame(edit, given),
        "shape.add" => layers::add_shape(edit, given),
        "text.add" => layers::add_text(edit, given),
        "code.add" => layers::add_code(edit, given),
        "frame.set" => layers::set(edit, given, Some(Kind::Frame), None),
        "shape.set" => layers::set(edit, given, Some(Kind::Shape), None),
        "text.set" => layers::set(edit, given, Some(Kind::Text), None),
        "image.set" => layers::set(edit, given, Some(Kind::Image), None),
        "code.set" => layers::set(edit, given, Some(Kind::Code), None),
        "layer.set" => layers::set(edit, given, None, None),
        "layer.rename" => layers::rename(edit, given),
        "layer.move" => layers::move_layer(edit, given),
        "layer.resize" => layers::resize(edit, given),
        "arrange.group" => arrange::group(edit, given),
        "arrange.ungroup" => arrange::ungroup(edit, given),
        "arrange.align" => arrange::align(edit, given),
        "arrange.distribute" => arrange::distribute(edit, given),
        "arrange.bringToFront" | "arrange.bringForward" | "arrange.sendBackward" | "arrange.sendToBack" => arrange::stack(edit, given, command),
        "swatch.add" => brand::add_swatch(edit, given),
        "swatch.set" => brand::set_swatch(edit, given),
        "swatch.rename" => brand::rename(edit, given, kition_design_kdm::types::SWATCH),
        "style.add" => brand::add_style(edit, given),
        "style.set" => brand::set_style(edit, given),
        "style.rename" => brand::rename(edit, given, kition_design_kdm::types::TEXT_STYLE),
        "edit.delete" => edit::delete(edit, given),
        "edit.duplicate" => edit::duplicate(edit, given),
        "edit.replace" => find::replace(edit, given, None),
        _ => Err(invalid(format!("{command} is not a command that changes a design"))),
    }
}

/// Runs a command that only reads the design.
pub fn read(model: &DesignModel, command: &str, params: &Value) -> Result<Value> {
    let given = Params::new(params)?;
    match command {
        "file.inspect" => Ok(read::design(model)),
        "layer.get" => read::layer(model, given),
        "font.list" => read::fonts(given),
        "arrangement.list" => compose::list(given),
        _ => Err(invalid(format!("{command} is not a command that reads a design"))),
    }
}

/// Gives the design another name.
pub fn rename(tx: &mut Tx<'_>, model: &DesignModel, name: &Value) -> Result<Value> {
    let params = json!({ "name": name });
    let name = Params::new(&params)?.title("name")?.to_owned();
    Edit { model, tx }.put(&kition_design_kdm::root_id(), "name", json!(name))?;
    Ok(json!({}))
}

impl Edit<'_, '_> {
    /// Creates an object at the end of a list, or at a place in it.
    pub(crate) fn add(&mut self, owner: &ObjectId, field: &str, ty: &str, fields: Value, at: Option<usize>) -> Result<ObjectId> {
        let id = self.tx.create(ty, kition_design_kdm::fields(fields))?;
        let at = match at {
            Some(at) => at,
            None => self.tx.list_items(owner, field)?.len(),
        };
        self.tx.list_insert(owner, field, at, &id)?;
        Ok(id)
    }

    /// Sets a field when it differs from what it holds.
    pub(crate) fn put(&mut self, id: &ObjectId, field: &str, value: Value) -> Result<bool> {
        let held = self.tx.get(id, field)?;
        let same = held == value || (held.as_f64().is_some() && held.as_f64() == value.as_f64());
        if !same {
            self.tx.set(id, field, value)?;
        }
        Ok(!same)
    }

    /// Takes a layer out of what holds it, in the transaction.
    pub(crate) fn unlist(&mut self, id: &ObjectId) -> Result<()> {
        let Some(holder) = self.model.holder_of(id) else { return Ok(()) };
        if let Some(at) = self.tx.list_items(holder, "layers")?.iter().position(|item| item == id) {
            self.tx.list_remove(holder, "layers", at)?;
        }
        Ok(())
    }

    /// The layers of other sizes that came from one of `ids` look as they do without it from now on.
    pub(crate) fn let_go(&mut self, ids: &[ObjectId]) -> Result<()> {
        let followers: Vec<ObjectId> = self
            .model
            .every_layer()
            .into_iter()
            .filter(|(_, layer)| layer.source.as_ref().is_some_and(|source| ids.contains(source)))
            .map(|(_, layer)| layer.id.clone())
            .collect();
        for id in followers.iter().filter(|id| !ids.contains(id)) {
            stand_alone(self.tx, id)?;
        }
        Ok(())
    }
}
