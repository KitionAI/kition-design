//! Another size of a page that was made here. An arrangement knows how to be of any size, so what the page says is
//! arranged anew for that one, and does not only move there: each layer follows its like on the first page all the same.

use std::collections::{BTreeSet, HashMap};

use kition_design_kdm::validate::{ARRANGED, FOLLOWED, larger};
use kition_design_kdm::{DesignModel, Kind, Layer, Page, Size, types};
use kition_kit::kdm::ObjectId;
use serde_json::{Map, Value, json};

use super::{Place, Plan, Step, apart, drawn, said};
use crate::Edit;
use crate::compose::left::Left;
use crate::compose::looks::{Look, Paints, colors_of, paints_of};
use crate::compose::words::{Said, said_by, seen};
use crate::pages::{first_of, size};
use crate::params::{Params, Result, named};

/// Texts by what they are called and which of that name they are, as layers are found on another size.
fn counted(texts: impl Iterator<Item = Said>) -> impl Iterator<Item = (String, usize, String)> {
    let mut count: HashMap<String, usize> = HashMap::new();
    texts.map(move |Said { name, text, .. }| {
        let at = count.entry(name.clone()).or_default();
        *at += 1;
        (name, *at, text)
    })
}

pub struct Sized {
    /// The first of them makes the page.
    pub steps: Vec<Step>,
    /// The page it is another size of.
    pub first: ObjectId,
    /// Whether some of the words have no room there.
    pub needs_review: bool,
}

/// What makes another size of a page that `page.compose` made and on which nothing but words was changed since; none
/// for any other page, whose layers are placed anew one by one. None also where the arrangement sets the words in other
/// layers or lines on that size, such as a title in two parts: a text that is not the one it follows would stay as it
/// is when that changes.
pub fn sized(model: &DesignModel, left: &Left, given: Params<'_>) -> Result<Option<Sized>> {
    let named_page = model.page(&given.id("id")?);
    let first = named_page.and_then(|page| model.page(first_of(page)));
    let Some((first, made)) = first.and_then(|first| Some((first, left.whole(first)?))) else { return Ok(None) };
    let (Some((width, height)), Some(brand), Some(words)) = (size(&given)?, paints_of(model), apart::words_on(first, &|_| true)) else {
        return Ok(None);
    };
    if given.given("ids").is_some() {
        return Ok(None);
    }
    let picture = seen(first).into_iter().find(|layer| layer.kind == Kind::Image).and_then(|layer| layer.own.get("asset"));
    let picture = picture.map(|asset| Map::from_iter([("asset".to_owned(), asset.clone())]));
    // The colors are those the design has now, and stay.
    let paints = Paints::each(|paint| Some(named(types::SWATCH, brand.of(paint))));
    let look = Look { colors: colors_of(model, &brand), ..made.plan.look.clone() };
    let plan = Plan { words, picture, look, ..made.plan.clone() };
    let name = match given.given("name") {
        Some(_) => given.title("name")?.to_owned(),
        None => format!("{} {width} × {height}", first.name.chars().take(170).collect::<String>()),
    };
    let mut steps = vec![Step { command: "page.insert", params: json!({ "width": width, "height": height, "name": name }) }];
    let place = Place { page: "$0", size: Size { width, height }, paints, keeps: true, after: 1 };
    let made = drawn(&plan, place);
    let texts: Vec<_> = made.iter().filter(|step| step.command == "text.add").map(said).collect();
    let there: BTreeSet<_> = counted(seen(first).into_iter().filter_map(said_by)).collect();
    if counted(texts.iter().cloned()).any(|text| !there.contains(&text)) {
        return Ok(None);
    }
    let needs_review = !plan.words.left_out(&texts).is_empty();
    steps.extend(made);
    Ok(Some(Sized { steps, first: first.id.clone(), needs_review }))
}

/// What a layer has of its own when it follows one and does not say so.
fn usual(name: &str) -> Option<Value> {
    match name {
        "align" => Some(json!("left")),
        "rotation" | "letterSpacing" => Some(json!(0)),
        "opacity" => Some(json!(1)),
        _ => None,
    }
}

/// What is a layer's own on every size, and says nothing of how it looks beside the one it follows.
const OWN: [&str; 7] = ["kind", "name", "position", "size", "hidden", "locked", "ignoredChecks"];
/// What the check tells of a layer whose look does not follow.
const DETACHED: &str = "design.detached-from-source";

/// The layers by what they are: the second text of a name is its second on another size too.
fn by_name(page: &Page) -> Vec<((Kind, &str, usize), &Layer)> {
    let mut count: HashMap<(Kind, &str), usize> = HashMap::new();
    let mut all = Vec::new();
    let mut every: Vec<&Layer> = Vec::new();
    page.layers.iter().for_each(|layer| layer.each(&mut |layer| every.push(layer)));
    for layer in every {
        let at = count.entry((layer.kind, layer.name.as_str())).or_default();
        all.push(((layer.kind, layer.name.as_str(), *at), layer));
        *at += 1;
    }
    all
}

/// Has the page follow the one it is another size of, and each layer its like there. It looks as it did.
pub fn follow(edit: &mut Edit<'_, '_>, page: &ObjectId, first: &ObjectId) -> Result<()> {
    let (Some(page), Some(first)) = (edit.model.page(page), edit.model.page(first)) else { return Ok(()) };
    edit.put(&page.id, "source", json!(first.id.as_str()))?;
    if page.own.get("fillSwatch").is_some() && page.own.get("fillSwatch") == first.own.get("fillSwatch") {
        edit.put(&page.id, "fillSwatch", Value::Null)?;
    }
    let there: HashMap<_, _> = by_name(first).into_iter().collect();
    for (key, layer) in by_name(page) {
        let Some(its) = there.get(&key) else { continue };
        // What only the other one says would be taken from it.
        let lacks: Vec<&str> = its.own.keys().map(String::as_str).filter(|name| !OWN.contains(name) && !layer.own.contains_key(*name)).collect();
        let unsaid: Vec<(&str, Value)> = lacks.iter().filter_map(|name| Some((*name, usual(name)?))).collect();
        if unsaid.len() < lacks.len() {
            continue;
        }
        let mut looks: BTreeSet<&str> = layer.own.keys().map(String::as_str).chain(unsaid.iter().map(|(name, _)| *name)).collect();
        looks.retain(|name| FOLLOWED.contains(name) && !ARRANGED.contains(name));
        for (name, value) in unsaid {
            edit.put(&layer.id, name, value)?;
        }
        edit.put(&layer.id, "source", json!(its.id.as_str()))?;
        let mut scale = 1.0;
        let [own, other] = [layer, its].map(|layer| layer.own.get("fontSize").and_then(Value::as_f64));
        if let (Some(own), Some(other)) = (own, other.filter(|size| *size > 0.0)) {
            scale = (own / other * 1e6).round() / 1e6;
            edit.put(&layer.id, "sourceScale", json!(scale))?;
            edit.put(&layer.id, "fontSize", Value::Null)?;
            looks.remove("fontSize");
        }
        // What both have is the first one's.
        for (name, value) in layer.own.iter().filter(|(name, _)| !OWN.contains(&name.as_str()) && FOLLOWED.contains(&name.as_str())) {
            if name != "fontSize" && its.own.get(name).is_some_and(|other| larger(name, other.clone(), scale) == *value) {
                edit.put(&layer.id, name, Value::Null)?;
                looks.remove(name.as_str());
            }
        }
        // What is drawn for this size alone, such as an outline, is meant to be another one.
        if !looks.is_empty() {
            let mut codes = layer.own.get("ignoredChecks").and_then(Value::as_array).cloned().unwrap_or_default();
            codes.push(json!(DETACHED));
            edit.put(&layer.id, "ignoredChecks", Value::Array(codes))?;
        }
    }
    Ok(())
}
