//! A page taken apart to be arranged another way: what it says, its picture, and what on it is a person's own. That
//! stays, whatever is made of the rest. All is a person's own but the layers that are known to have been made here: what
//! one is called, or the color it has, says nothing of that.

use std::collections::BTreeSet;

use kition_design_kdm::{DesignModel, Kind, Layer, Page, types};
use kition_kit::kdm::ObjectId;
use kition_kit::kdm::asset::AssetRef;
use serde_json::{Map, Value};

use super::NAMES;
use super::left::Left;
use super::looks::{Paints, paints_of};
use super::words::{Said, Words, is_drawn, is_role, said_by, seen, words_of};
use crate::params::named;

pub struct Apart {
    pub words: Option<Words>,
    pub picture: Option<AssetRef>,
    /// Whether `page.compose` made it since the design was opened: what it made goes when it is arranged another way.
    pub is_composed: bool,
    /// Whether it says more than `words`.
    pub says_more: bool,
    /// The layers that go, each with those in it.
    pub gone: Vec<ObjectId>,
    /// The person's own that lie in one of those, and have to be put on the page first.
    pub out: Vec<ObjectId>,
    /// The person's own that lay over something that goes, from back to front.
    pub front: Vec<ObjectId>,
    /// All of the person's own that is on the page itself afterwards.
    pub kept: Vec<ObjectId>,
}

/// What a page says, by the texts that `is_made` names.
pub(super) fn words_on(page: &Page, is_made: &dyn Fn(&Layer) -> bool) -> Option<Words> {
    let texts: Vec<Said> = seen(page).into_iter().filter(|layer| is_made(layer)).filter_map(said_by).collect();
    words_of(&texts).map(|(words, _)| words)
}

fn is_called(name: &str) -> bool {
    let made = |language: &str| NAMES.get("made").and_then(|names| names.get(language)).and_then(Value::as_array);
    ["en", "zh"].into_iter().filter_map(made).flatten().any(|one| one.as_str() == Some(name))
}

/// Whether this darkens a picture below words: the one shape of an arrangement that has none of the brand's colors.
fn is_shade(layer: &Layer) -> bool {
    layer.kind == Kind::Shape
        && ["Shade", "压暗"].contains(&layer.name.as_str())
        && layer.own.get("fill").is_some_and(|fill| fill.get("gradient").is_some())
}

/// Whether a layer is like those `page.compose` makes: it has the name such a layer has and one of the brand colors
/// `paints`. A frame that has another name holds nothing but such layers. A person's own may be like them too.
fn looks_made(layer: &Layer, paints: Option<&Paints<ObjectId>>) -> bool {
    let is_paint = |field: &str| {
        let named = layer.own.get(field).and_then(Value::as_str);
        named.is_some_and(|id| paints.is_some_and(|paints| paints.all().iter().any(|paint| paint.as_str() == id)))
    };
    let is_plain = !layer.own.contains_key("fill") && !layer.own.contains_key("fillSwatch");
    match layer.kind {
        Kind::Text => is_role(&layer.name) || is_drawn(&layer.name),
        Kind::Shape => is_shade(layer) || is_called(&layer.name) && (is_paint("fillSwatch") || is_paint("strokeSwatch")),
        Kind::Image => is_called(&layer.name),
        Kind::Frame => {
            (is_plain || is_paint("fillSwatch"))
                && !layer.layers.is_empty()
                && (is_called(&layer.name) || layer.layers.iter().all(|inner| looks_made(inner, paints)))
        }
        Kind::Group | Kind::Code => false,
    }
}

/// Whether this is like what an arrangement draws for itself, a shape or what holds others: on another size it draws
/// others, so that the check does not miss it there.
pub fn is_decoration(model: &DesignModel, layer: &Layer) -> bool {
    matches!(layer.kind, Kind::Shape | Kind::Frame) && looks_made(layer, paints_of(model).as_ref())
}

struct Walk<'a> {
    is_made: &'a dyn Fn(&Layer) -> bool,
    /// The texts whose words are taken, and the picture.
    taken: BTreeSet<ObjectId>,
    gone: Vec<ObjectId>,
    out: Vec<ObjectId>,
    /// In the order they are drawn: layers that stay and lie on the page then, and where one that goes was.
    order: Vec<Option<ObjectId>>,
}

impl Walk<'_> {
    fn holds_made(&self, layer: &Layer) -> bool {
        !layer.hidden && ((self.is_made)(layer) || layer.layers.iter().any(|inner| self.holds_made(inner)))
    }

    /// Whether a layer stays with all in it.
    fn stays_whole(&self, layer: &Layer) -> bool {
        layer.hidden
            || !self.holds_made(layer)
            || match layer.kind {
                Kind::Text => !self.taken.contains(&layer.id) && !is_drawn(&layer.name),
                Kind::Image => !self.taken.contains(&layer.id),
                Kind::Code => true,
                Kind::Shape | Kind::Frame | Kind::Group => false,
            }
    }

    /// `is_held`: what it lies in stays. `is_on_page`: that is the page.
    fn see(&mut self, layer: &Layer, is_held: bool, is_on_page: bool) {
        let is_whole = self.stays_whole(layer);
        let goes = !is_whole && (self.is_made)(layer);
        if goes {
            if is_held {
                self.gone.push(layer.id.clone());
            }
            self.order.push(None);
        } else {
            if !is_held {
                self.out.push(layer.id.clone());
            }
            if is_on_page || !is_held {
                // What goes out of a group or a frame that stays was as far in front as that is.
                self.order.extend((!is_whole).then_some(None));
                self.order.push(Some(layer.id.clone()));
            }
            if is_whole {
                return;
            }
        }
        for inner in &layer.layers {
            self.see(inner, !goes, false);
        }
    }
}

impl Apart {
    /// `wanted`: what texts are to say by the ids of their layers, where that is something else; null for one that goes.
    pub fn of(page: &Page, left: &Left, wanted: &Map<String, Value>) -> Self {
        let made = left.made_on(page);
        let is_composed = made.is_some();
        let is_made = |layer: &Layer| made.as_ref().is_some_and(|made| made.contains(&layer.id));
        let seen = seen(page);
        let texts: Vec<&Layer> = seen.iter().copied().filter(|layer| layer.kind == Kind::Text && (!is_composed || is_made(layer))).collect();
        let now = |layer: &Layer| {
            let said = said_by(layer)?;
            let text = wanted.get(&named(types::LAYER, &layer.id)).map(|text| text.as_str().unwrap_or_default().to_owned());
            Some(Said { text: text.unwrap_or_else(|| said.text.clone()), ..said })
        };
        let said: Vec<Said> = texts.iter().copied().filter_map(now).collect();
        let (words, used) = words_of(&said).unzip();
        let used = used.unwrap_or_default();
        let picture = seen.iter().copied().find(|layer| layer.kind == Kind::Image && (!is_composed || is_made(layer)));
        let taken = used.iter().filter_map(|at| texts.get(*at)).copied().chain(picture).map(|layer| layer.id.clone()).collect();
        let mut walk = Walk { is_made: &is_made, taken, gone: Vec::new(), out: Vec::new(), order: Vec::new() };
        page.layers.iter().for_each(|layer| walk.see(layer, true, true));
        let Walk { gone, out, order, .. } = walk;
        let lowest = order.iter().position(Option::is_none).unwrap_or(order.len());
        Self {
            words,
            picture: picture.and_then(|layer| layer.asset.clone()),
            is_composed,
            says_more: said.iter().enumerate().any(|(at, one)| !used.contains(&at) && !one.text.trim().is_empty() && !is_drawn(&one.name)),
            front: order.iter().skip(lowest).flatten().cloned().collect(),
            kept: order.into_iter().flatten().collect(),
            gone,
            out,
        }
    }
}
