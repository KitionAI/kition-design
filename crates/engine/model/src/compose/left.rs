//! What `page.compose` left on the pages of a design, for as long as the design is open. A page that is still so has
//! nothing of a person's own on it, and a new design may take its place; any other page stays.

use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Arc;

use kition_design_kdm::{DesignModel, Kind, Layer, Page};
use kition_kit::kdm::ObjectId;
use serde_json::Value;

use super::Plan;
use super::looks::{PAINTS, paints_of};
use super::words::Words;

/// The most compositions, and the most pages as they were left, that are remembered: an undo goes back to one of them.
const MOST_COMPOSITIONS: usize = 100;
const MOST_PRINTS: usize = 400;

/// A page made of words.
pub(super) struct Composition {
    page: ObjectId,
    /// The page without its words and the size of its letters.
    laid: u64,
    /// The layers it made.
    made: BTreeSet<ObjectId>,
    pub plan: Plan,
    /// What the page said when it was made, which may be less than it was given.
    pub shown: Words,
}

#[derive(Clone, Default)]
pub struct Left {
    /// The pages as they were made here, the last ones last.
    prints: Vec<(ObjectId, u64)>,
    compositions: Vec<Arc<Composition>>,
}

fn told_by(layers: &[Layer], with_words: bool, all: &mut DefaultHasher) {
    layers.len().hash(all);
    for layer in layers {
        layer.id.as_str().hash(all);
        for (name, value) in &layer.own {
            if with_words || layer.kind != Kind::Text || !["text", "fontSize"].contains(&name.as_str()) {
                (name, value.to_string()).hash(all);
            }
        }
        told_by(&layer.layers, with_words, all);
    }
}

/// The size of a page and what is behind its layers. Its name is not in it: a page that is made again keeps that.
fn own(page: &Page, all: &mut DefaultHasher) {
    [page.size.width, page.size.height].map(f64::to_bits).hash(all);
    ["fill", "fillSwatch"].map(|name| page.own.get(name).map(Value::to_string)).hash(all);
}

/// A number that is another one when anything on the page is, or its size, and when a brand color is that a composition
/// brought.
pub fn print(model: &DesignModel, page: &Page) -> u64 {
    let mut all = DefaultHasher::new();
    own(page, &mut all);
    told_by(&page.layers, true, &mut all);
    if let Some(paints) = paints_of(model) {
        for id in PAINTS.map(|paint| paints.of(paint).clone()) {
            model.swatches.iter().find(|swatch| swatch.id == id).map(|swatch| swatch.color.to_string()).hash(&mut all);
        }
    }
    all.finish()
}

fn laid(page: &Page) -> u64 {
    let mut all = DefaultHasher::new();
    own(page, &mut all);
    told_by(&page.layers, false, &mut all);
    all.finish()
}

fn ids_of(layers: &[Layer], all: &mut BTreeSet<ObjectId>) {
    layers.iter().for_each(|layer| layer.each(&mut |layer| all.extend([layer.id.clone()])));
}

fn ids_on(page: &Page) -> BTreeSet<ObjectId> {
    let mut all = BTreeSet::new();
    ids_of(&page.layers, &mut all);
    all
}

fn keep_last<T>(all: &mut Vec<T>, most: usize) {
    all.drain(..all.len().saturating_sub(most));
}

impl Left {
    /// Whether the page is still as it was made here.
    pub(super) fn is_as_left(&self, model: &DesignModel, page: &Page) -> bool {
        let now = print(model, page);
        self.prints.iter().any(|(id, print)| *id == page.id && *print == now)
    }

    /// Whether nothing of a person's own would be lost when another design took the place of the page, with the pages
    /// that are other sizes of it: each is empty, or still as it was made here.
    pub fn is_free(&self, model: &DesignModel, page: &Page) -> bool {
        let is_free = |page: &Page| page.layers.is_empty() || self.is_as_left(model, page);
        is_free(page) && model.sizes_of(&page.id).all(is_free)
    }

    /// The pages that are still as they were made here.
    pub fn untouched(&self, model: &DesignModel) -> Vec<ObjectId> {
        model.pages.iter().filter(|page| self.is_as_left(model, page)).map(|page| page.id.clone()).collect()
    }

    /// Remembers pages as they are now: they were just made, or have the new colors they were given here.
    pub fn note(&mut self, model: &DesignModel, pages: &[ObjectId]) {
        for page in pages.iter().filter_map(|id| model.page(id)) {
            let now = (page.id.clone(), print(model, page));
            if !self.prints.contains(&now) {
                self.prints.push(now);
            }
        }
        keep_last(&mut self.prints, MOST_PRINTS);
    }

    /// Remembers what a page was made of. The layers of `kept` are a person's own.
    pub(super) fn put(&mut self, model: &DesignModel, page: &ObjectId, kept: &[ObjectId], plan: Plan) {
        let Some(page) = model.page(page) else { return };
        let mut made = BTreeSet::new();
        for layer in page.layers.iter().filter(|layer| !kept.contains(&layer.id)) {
            ids_of(std::slice::from_ref(layer), &mut made);
        }
        let shown = super::apart::words_on(page, &|layer| made.contains(&layer.id)).unwrap_or_default();
        self.compositions.push(Arc::new(Composition { page: page.id.clone(), laid: laid(page), made, plan, shown }));
        keep_last(&mut self.compositions, MOST_COMPOSITIONS);
    }

    fn of<'a>(&'a self, page: &Page) -> impl Iterator<Item = &'a Composition> + use<'a> {
        let id = page.id.clone();
        self.compositions.iter().rev().map(Arc::as_ref).filter(move |one| one.page == id)
    }

    /// What the page was made of: the last composition of which a layer is still there. One that was undone is not it.
    pub(super) fn composition(&self, page: &Page) -> Option<&Composition> {
        let there = ids_on(page);
        self.of(page).find(|one| !one.made.is_disjoint(&there))
    }

    /// What the page was made of, while nothing but its words is otherwise.
    pub(super) fn unchanged(&self, page: &Page) -> Option<&Composition> {
        let now = laid(page);
        self.of(page).find(|one| one.laid == now)
    }

    /// What the page was made of, while nothing but its words is otherwise and nothing on it is a person's own.
    pub(super) fn whole(&self, page: &Page) -> Option<&Composition> {
        self.unchanged(page).filter(|one| page.layers.iter().all(|layer| one.made.contains(&layer.id)))
    }

    /// The layers on the page that were made here; none for a page of which that is not known, such as one that was
    /// opened with its file.
    pub(super) fn made_on(&self, page: &Page) -> Option<BTreeSet<ObjectId>> {
        let made: BTreeSet<ObjectId> = self.of(page).flat_map(|one| one.made.iter().cloned()).collect();
        (!made.is_disjoint(&ids_on(page))).then_some(made)
    }
}
