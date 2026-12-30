//! An SVG read again, in the design that was kept of it. The file says what there is. A layer of the design that
//! the file has as it is stays the layer it was, with what no SVG says of it: that it is locked, which color of
//! the brand it has, that its shadow is a shadow and not a picture of one.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use kition_design_kdm::{Design, DesignModel, Kind, Layer, Page, root_id};
use kition_design_model::brought::Origin;
use kition_design_scene::{Placed, Spot, sheet};
use kition_kit::kdm::{KdmError, KdmState, ObjectId, Origin as By, Tx};
use kition_kit::session::{BlobSource, keep_comments, state, write_state};
use serde_json::{Map, Value, json};

use super::SvgFile;
use super::source::{ROOT, attribute, with_attribute};
use super::write::{Holder, Piece, Shown, Writer, every, place_of, same_value};

type State = Map<String, Value>;

/// How far a layer of the file may lie from one of the design and be it, in points.
const NEAR: f64 = 0.02;

/// The design as the file has it.
pub struct Taken {
    /// Its objects, as [`state`] gives them.
    before: State,
    after: State,
    file: SvgFile,
}

impl Taken {
    /// Writes the state in the design it was taken into.
    ///
    /// # Errors
    ///
    /// When the design does not take it.
    pub fn put(&self, tx: &mut Tx<'_>) -> kition_kit::session::Result<()> {
        write_state(tx, &kition_design_kdm::schema(), &self.before, &self.after)
    }

    /// [`Taken::put`] and [`Taken::file`] of a design nobody has open yet.
    ///
    /// # Errors
    ///
    /// When the design does not take it.
    pub fn into(self, held: &mut KdmState) -> Result<SvgFile, String> {
        let mut refused = None;
        let done = held.transact(&By::system("import"), |tx| {
            self.put(tx).map_err(|error| {
                let message = error.to_string();
                refused = Some(message.clone());
                KdmError::Engine(message)
            })
        });
        done.map_err(|error| refused.unwrap_or_else(|| error.to_string()))?;
        kition_design_kdm::file::repair_once(held).map_err(|error| error.to_string())?;
        held.take_changed();
        Ok(self.file(held))
    }

    /// The file, for what is saved over it, once `held` has taken the state.
    pub fn file(mut self, held: &KdmState) -> SvgFile {
        self.file.opened = Arc::new(Design::clone(&DesignModel::read(held)));
        self.file
    }
}

/// A layer of the design again.
enum Again {
    /// The file has just what the layer is written as: the element, and the layer stays with all in it.
    Whole(usize, ObjectId),
    /// A layer of the file, and the one of the design it is, if any.
    Read(ObjectId, Option<ObjectId>),
}

struct Taking<'a> {
    fresh: &'a SvgFile,
    read: HashMap<&'a ObjectId, Shown<'a>>,
    held: HashMap<&'a ObjectId, Shown<'a>>,
    read_state: &'a State,
    held_state: &'a State,
    writer: Writer<'a>,
    /// The elements of the file by what they are, without where they are.
    elements: HashMap<String, Vec<usize>>,
    layers: State,
    origins: BTreeMap<ObjectId, Origin>,
    /// Elements that are a layer of the design as a whole.
    whole: BTreeSet<usize>,
    used: BTreeSet<ObjectId>,
}

/// Takes the file `fresh`, read as `read`, into `held`, the design that was kept of an earlier one; none when that is
/// no design of an SVG.
///
/// # Errors
///
/// When one of the two cannot be read.
pub fn take(held: &KdmState, read: &KdmState, fresh: &SvgFile, blobs: &dyn BlobSource) -> Result<Option<Taken>, String> {
    let kept = DesignModel::read(held);
    let ([old], [new]) = (kept.pages.as_slice(), fresh.opened.pages.as_slice()) else { return Ok(None) };
    let states = |state: &KdmState| self::state(state).map_err(|error| error.to_string());
    let (before, read) = (states(held)?, states(read)?);
    let (old_sheet, new_sheet) = (sheet(old), sheet(new));
    let (layers, page, origins) = {
        let mut taking = Taking {
            fresh,
            read: every(&new_sheet),
            held: every(&old_sheet),
            read_state: &read,
            held_state: &before,
            writer: Writer::new(fresh, blobs, &new_sheet, None),
            elements: elements(fresh),
            layers: State::new(),
            origins: BTreeMap::new(),
            whole: BTreeSet::new(),
            used: BTreeSet::new(),
        };
        let root = Holder { unit: ROOT, place: fresh.places.get(&ROOT).copied().unwrap_or_default(), is_fresh: false };
        let layers = taking.holder(root, &new_sheet.layers, &old_sheet.layers, Spot::default());
        let page = taking.page(old, new, layers);
        (taking.layers, page, taking.origins)
    };

    let is_layer = |object: &Value| object.get("$type").and_then(Value::as_str) == Some("Layer");
    let mut after: State = before.iter().filter(|(_, object)| !is_layer(object)).map(|(id, object)| (id.clone(), object.clone())).collect();
    after.extend(layers);
    after.insert(old.id.as_str().to_owned(), page);
    keep_comments(&before, &mut after);
    debug_assert!(after.contains_key(root_id().as_str()));
    let file = SvgFile { origins, ..fresh.clone() };
    Ok(Some(Taken { before, after, file }))
}

/// What an element is, without where it is and what it is called.
fn told(tag: &str, rest: &str) -> String {
    format!("{}{rest}", with_attribute(&with_attribute(&with_attribute(tag, "id", None), "data-name", None), "transform", None))
}

/// The groups of a file that a layer may have been written as.
fn elements(file: &SvgFile) -> HashMap<String, Vec<usize>> {
    let mut all: HashMap<String, Vec<usize>> = HashMap::new();
    let source = &file.source;
    // Only what the kit writes itself lies in no more than a few of them.
    let is_shallow = |at: usize| source.above(at).take(40).count() < 40;
    for (at, element) in source.elements.iter().enumerate().filter(|(at, element)| *at != ROOT && element.is_drawn && element.name == "g") {
        if is_shallow(at) {
            let rest = source.cut(element.tag_end..element.range.end);
            all.entry(told(source.tag(at), rest)).or_default().push(at);
        }
    }
    all
}

/// The numbers of a transform.
fn numbers(text: &str) -> (String, Vec<f64>) {
    let is_of_number = |c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e');
    let word = text.split('(').next().unwrap_or_default().trim().to_owned();
    let inside = text.split_once('(').map_or("", |(_, inside)| inside);
    (word, inside.split(|c| !is_of_number(c)).filter_map(|part| part.parse().ok()).collect())
}

fn same_transform(one: Option<&str>, other: Option<&str>) -> bool {
    let ((one, first), (other, second)) = (numbers(one.unwrap_or_default()), numbers(other.unwrap_or_default()));
    one == other && first.len() == second.len() && first.iter().zip(&second).all(|(one, other)| (one - other).abs() < NEAR)
}

/// The fields of an object with `value` in place of one.
fn with(object: &Value, field: &str, value: Value) -> Value {
    let mut object = object.clone();
    if let Some(object) = object.as_object_mut() {
        object.insert(field.to_owned(), value);
    }
    object
}

fn ids(layers: Vec<ObjectId>) -> Value {
    layers.into_iter().map(|id| json!(id.as_str())).collect()
}

/// Whether a layer that was read looks like one of the design, wherever they are.
fn is_alike(read: &Layer, held: &Layer) -> bool {
    let optional = |one: &Option<Value>, other: &Option<Value>| match (one, other) {
        (Some(one), Some(other)) => same_value(one, other, 0.005),
        (None, None) => true,
        _ => false,
    };
    let words = match (&read.words, &held.words) {
        (Some(read), Some(held)) => {
            let look = |one: &kition_design_kdm::view::Look, other: &kition_design_kdm::view::Look| {
                (&one.family, one.weight) == (&other.family, other.weight)
                    && (one.size - other.size).abs() < NEAR
                    && (one.letter_spacing - other.letter_spacing).abs() < 0.002
                    && same_value(&one.color, &other.color, 0.005)
            };
            read.text == held.text
                && read.align == held.align
                && (read.line_spacing - held.line_spacing).abs() < 0.005
                && look(&read.look, &held.look)
                && read.ranges.len() == held.ranges.len()
                && read
                    .ranges
                    .iter()
                    .zip(&held.ranges)
                    .all(|(one, other)| (one.start, one.end) == (other.start, other.end) && look(&one.look, &other.look))
        }
        (None, None) => true,
        _ => false,
    };
    let picture = |layer: &Layer| layer.asset.as_ref().map(|asset| asset.asset.clone());
    words
        && read.kind == held.kind
        && read.clip == held.clip
        && read.content == held.content
        && read.blend == held.blend
        && read.hidden == held.hidden
        && (read.opacity - held.opacity).abs() < 0.002
        && picture(read) == picture(held)
        && optional(&read.fill, &held.fill)
        && optional(&read.stroke, &held.stroke)
        && optional(&read.effects, &held.effects)
        && optional(&read.crop, &held.crop)
        && read.corners.iter().zip(held.corners).all(|(one, other)| (one - other).abs() < NEAR)
        && same_outline(read.geometry.as_ref(), held.geometry.as_ref())
}

/// Outlines, whose numbers may be rounded one time more.
fn same_outline(one: Option<&Value>, other: Option<&Value>) -> bool {
    match (one, other) {
        (None, None) => true,
        (Some(Value::Object(one)), Some(Value::Object(other))) => {
            one.len() == other.len() && one.iter().all(|(name, one)| other.get(name).is_some_and(|other| same_outline(Some(one), Some(other))))
        }
        (Some(Value::Array(one)), Some(Value::Array(other))) => {
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same_outline(Some(one), Some(other)))
        }
        (Some(Value::String(one)), Some(Value::String(other))) if one != other => {
            let parts = |text: &str| -> (String, Vec<f64>) {
                let letters = text.chars().filter(|c| c.is_ascii_alphabetic() && *c != 'e').collect();
                (letters, text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.' | 'e'))).filter_map(|part| part.parse().ok()).collect())
            };
            let ((one, first), (other, second)) = (parts(one), parts(other));
            one == other && first.len() == second.len() && first.iter().zip(&second).all(|(one, other)| (one - other).abs() < NEAR)
        }
        (Some(one), Some(other)) => same_value(one, other, 0.005),
        _ => false,
    }
}

impl<'a> Taking<'a> {
    /// The layers in one element, from what was read of it and what the design has there. Answers their ids.
    fn holder(&mut self, holder: Holder, read: &'a [Placed<'a>], held: &'a [Placed<'a>], around: Spot) -> Vec<ObjectId> {
        // A layer that is written as an element of the file is that one, with all that the file cannot say of it.
        let mut again: Vec<(usize, Again)> = Vec::new();
        let mut left: Vec<&'a Placed<'a>> = Vec::new();
        let own: BTreeSet<&ObjectId> = read.iter().map(|placed| &placed.layer.id).collect();
        for placed in held {
            let found = if own.contains(&placed.layer.id) { None } else { self.written(placed, holder, around) };
            match found {
                Some(element) => {
                    self.whole.insert(element);
                    again.push((element, Again::Whole(element, placed.layer.id.clone())));
                }
                None => left.push(placed),
            }
        }
        let unit = |placed: &Placed<'_>| self.fresh.origins.get(&placed.layer.id).map_or(ROOT, |origin| origin.unit);
        let is_taken = |placed: &&'a Placed<'a>| self.whole.iter().any(|whole| self.fresh.source.holds(*whole, unit(placed)));
        let open: Vec<(usize, &'a Placed<'a>)> = if self.whole.is_empty() {
            read.iter().map(|placed| (unit(placed), placed)).collect()
        } else {
            read.iter().filter(|placed| !is_taken(placed)).map(|placed| (unit(placed), placed)).collect()
        };
        let pairs = self.pairs(&open.iter().map(|(_, placed)| *placed).collect::<Vec<_>>(), &left);
        again.extend(open.iter().zip(pairs).map(|((unit, placed), pair)| (*unit, Again::Read(placed.layer.id.clone(), pair))));
        again.sort_by_key(|(at, _)| *at);
        again.into_iter().map(|(_, again)| self.again(again)).collect()
    }

    /// The element of the file that says what a layer of the design is written as.
    fn written(&mut self, placed: &'a Placed<'a>, holder: Holder, around: Spot) -> Option<usize> {
        let mut text = String::new();
        self.writer.written = 0;
        for piece in self.writer.new_layer(placed, holder, around) {
            let Piece::Text(part) = piece else { return None };
            text.push_str(&part);
        }
        let (tag, rest) = text.split_at(text.find('>')? + 1);
        let source = &self.fresh.source;
        let fits = |at: &usize| {
            source.holds(holder.unit, *at)
                && !self.whole.iter().any(|whole| source.holds(*whole, *at))
                && same_transform(attribute(source.tag(*at), "transform"), attribute(tag, "transform"))
        };
        self.elements.get(&told(tag, rest))?.iter().copied().find(fits)
    }

    /// The layer of the design each layer that was read is.
    fn pairs(&self, read: &[&'a Placed<'a>], held: &[&'a Placed<'a>]) -> Vec<Option<ObjectId>> {
        let mut free: BTreeMap<i64, Vec<&'a Placed<'a>>> = BTreeMap::new();
        let ids: BTreeSet<&ObjectId> = held.iter().map(|placed| &placed.layer.id).collect();
        let own: BTreeSet<&ObjectId> = read.iter().map(|placed| &placed.layer.id).filter(|id| ids.contains(id)).collect();
        let column = |shown: &Shown<'_>| shown.spot.x.floor().clamp(-1e12, 1e12) as i64;
        for placed in held.iter().filter(|placed| !own.contains(&placed.layer.id)) {
            if let Some(shown) = self.held.get(&placed.layer.id) {
                free.entry(column(shown)).or_default().push(*placed);
            }
        }
        let mut pair = |placed: &&'a Placed<'a>| {
            let id = &placed.layer.id;
            if own.contains(id) {
                return Some(id.clone());
            }
            let shown = self.read.get(id)?;
            for near in column(shown) - 1..=column(shown) + 1 {
                let Some(list) = free.get_mut(&near) else { continue };
                if let Some(at) = list.iter().position(|other| self.is_it(shown, &other.layer.id)) {
                    return Some(list.remove(at).layer.id.clone());
                }
            }
            None
        };
        read.iter().map(&mut pair).collect()
    }

    fn is_there(&self, read: &Shown<'_>, held: &Shown<'_>) -> bool {
        let corners = |shown: &Shown<'_>| {
            let (size, place) = (shown.placed.size, place_of(shown.spot));
            [(0.0, 0.0), (size.width, 0.0), (size.width, size.height)].map(|corner| place * kition_office_core::kurbo::Point::from(corner))
        };
        corners(read).iter().zip(corners(held)).all(|(one, other)| one.distance(other) < NEAR * 2.0)
    }

    fn is_it(&self, read: &Shown<'a>, id: &ObjectId) -> bool {
        self.held.get(id).is_some_and(|held| {
            let (one, other) = (read.placed.layer, held.placed.layer);
            let is_same_group = one.kind != Kind::Group || one.layers.len() == other.layers.len();
            is_same_group && self.is_there(read, held) && is_alike(one, other)
        })
    }

    /// Puts a layer in the design that is made. Answers its id.
    fn again(&mut self, again: Again) -> ObjectId {
        match again {
            Again::Whole(element, id) => {
                let opacity = self.held.get(&id).map(|held| held.placed.layer.opacity);
                self.origins
                    .insert(id.clone(), Origin { unit: element, leaf: None, holds: false, opacity, is_wrapped: false, hidden: self.hiding(element) });
                self.keep_whole(&id);
                id
            }
            Again::Read(read, pair) => self.read_layer(&read, pair),
        }
    }

    fn hiding(&self, element: usize) -> Vec<usize> {
        self.fresh.source.element(element).filter(|element| element.is_hidden).map(|_| element).into_iter().collect()
    }

    fn keep_whole(&mut self, id: &ObjectId) {
        let Some(object) = self.held_state.get(id.as_str()) else { return };
        self.used.insert(id.clone());
        self.layers.insert(id.as_str().to_owned(), object.clone());
        let inner: Vec<ObjectId> =
            self.held.get(id).into_iter().flat_map(|held| held.placed.layer.layers.iter().map(|layer| layer.id.clone())).collect();
        inner.iter().for_each(|id| self.keep_whole(id));
    }

    fn read_layer(&mut self, read: &ObjectId, pair: Option<ObjectId>) -> ObjectId {
        let Some(shown) = self.read.get(read).copied() else { return read.clone() };
        let held = pair.as_ref().and_then(|id| self.held.get(id)).copied();
        // Its own id is another layer's by now.
        let id = pair.unwrap_or_else(|| if self.used.contains(read) || self.held.contains_key(read) { ObjectId::new() } else { read.clone() });
        self.used.insert(id.clone());
        let origin = self.fresh.origins.get(read).cloned();
        let holds = origin.as_ref().filter(|origin| origin.holds).map(|origin| origin.unit);
        self.origins.extend(origin.map(|origin| (id.clone(), origin)));

        let inner = match holds {
            Some(unit) => {
                let place = self.fresh.places.get(&unit).copied().unwrap_or_default();
                let holder = Holder { unit, place, is_fresh: false };
                self.holder(holder, &shown.placed.layers, held.map_or(&[][..], |held| &held.placed.layers), shown.spot)
            }
            None => shown.placed.layer.layers.iter().map(|layer| self.read_layer(&layer.id, None)).collect(),
        };
        let own = self.read_state.get(read.as_str()).cloned().unwrap_or_default();
        let mut object = own.clone();
        if let Some(kept) = held.and_then(|held| self.held_state.get(held.placed.layer.id.as_str())) {
            let is_same = held.is_some_and(|held| self.is_there(&shown, &held) && is_alike(shown.placed.layer, held.placed.layer));
            if is_same {
                object = kept.clone();
                for field in ["position", "size"] {
                    let (read, held) = (own.get(field).unwrap_or(&Value::Null), kept.get(field).unwrap_or(&Value::Null));
                    if !same_value(read, held, 0.0001) && !(field == "size" && shown.placed.layer.kind == Kind::Text) {
                        object = with(&object, field, read.clone());
                    }
                }
                if !shown.placed.layer.name.is_empty() && self.says_name(read) {
                    object = with(&object, "name", own.get("name").cloned().unwrap_or_default());
                }
            } else {
                // The file is right; what it does not say stays.
                for (field, value) in kept.as_object().into_iter().flatten() {
                    if matches!(field.as_str(), "locked" | "ignoredChecks") || own.get(field).is_none() {
                        object = with(&object, field, if matches!(field.as_str(), "locked" | "ignoredChecks") { value.clone() } else { Value::Null });
                    }
                }
            }
        }
        self.layers.insert(id.as_str().to_owned(), with(&object, "layers", ids(inner)));
        id
    }

    /// The file calls the layer by its name, in so many words.
    fn says_name(&self, read: &ObjectId) -> bool {
        let unit = self.fresh.origins.get(read).map(|origin| origin.unit);
        unit.is_some_and(|unit| attribute(self.fresh.source.tag(unit), "data-name").is_some())
    }

    fn page(&self, old: &Page, new: &Page, layers: Vec<ObjectId>) -> Value {
        let (Some(held), Some(read)) = (self.held_state.get(old.id.as_str()), self.read_state.get(new.id.as_str())) else { return Value::Null };
        let mut page = held.clone();
        let is_as_large = (old.size.width - new.size.width).abs() < NEAR && (old.size.height - new.size.height).abs() < NEAR;
        if !is_as_large {
            page = with(&page, "size", read.get("size").cloned().unwrap_or_default());
        }
        let is_same = match (&old.fill, &new.fill) {
            (Some(old), Some(new)) => same_value(old, new, 0.005),
            (old, new) => old == new,
        };
        // A page that is filled with nothing is white in an SVG too.
        if !is_same && !(self.fresh.background.is_none() && old.fill.is_none()) {
            page = with(&with(&page, "fill", read.get("fill").cloned().unwrap_or_default()), "fillSwatch", Value::Null);
        }
        with(&page, "layers", ids(layers))
    }
}
