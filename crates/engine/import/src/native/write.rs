//! An SVG with what a design changed of it.
//!
//! Each layer that was read is an element, its *unit*. Where the layer only lies elsewhere, the element gets a
//! transform; where its paint is another, a `style`; both keep all the file says of it. An element whose layer is
//! something else now is written anew, one whose layer is gone is taken out, and a new layer is put after the
//! element that is below it. An element that changes places takes the tags along that it lay in.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::ops::Range;

use kition_design_kdm::validate::larger;
use kition_design_kdm::view::Words;
use kition_design_kdm::{Design, Kind, Size};
use kition_design_model::brought::Origin;
use kition_design_scene::paint::{color, num, stored_fill, stored_line};
use kition_design_scene::svg::{Letters, behind_svg, layer_around, layer_inside};
use kition_design_scene::{Behind, Options, Pictures, Placed, Sheet, Spot, sheet};
use kition_kit::kdm::ObjectId;
use kition_kit::session::BlobSource;
use kition_office_core::kurbo::{Affine, Point};
use kition_office_core::stored::Fill;
use serde_json::{Value, json};

use super::SvgFile;
use super::source::{CODE, ROOT, Source, attribute, attributes, declarations, escaped, with_attribute, with_style};
use crate::MOST_SVG;

const SVG: &str = "http://www.w3.org/2000/svg";

/// How far a corner may lie from where it was, in points, and still be there: places are kept to a thousandth.
const NEAR: f64 = 0.004;

/// What an element says to those in it, and what is so when none says anything.
const INHERITED: [(&str, &str); 29] = [
    ("fill", "#000"),
    ("fill-opacity", "1"),
    ("fill-rule", "nonzero"),
    ("clip-rule", "nonzero"),
    ("stroke", "none"),
    ("stroke-opacity", "1"),
    ("stroke-width", "1"),
    ("stroke-linecap", "butt"),
    ("stroke-linejoin", "miter"),
    ("stroke-miterlimit", "4"),
    ("stroke-dasharray", "none"),
    ("stroke-dashoffset", "0"),
    ("font-style", "normal"),
    ("font-variant", "normal"),
    ("font-stretch", "normal"),
    ("letter-spacing", "normal"),
    ("word-spacing", "normal"),
    ("text-anchor", "start"),
    ("dominant-baseline", "auto"),
    ("writing-mode", "horizontal-tb"),
    ("direction", "ltr"),
    ("visibility", "visible"),
    ("paint-order", "normal"),
    ("marker-start", "none"),
    ("marker-mid", "none"),
    ("marker-end", "none"),
    ("shape-rendering", "auto"),
    ("text-rendering", "auto"),
    ("image-rendering", "auto"),
];

/// Names that say no more than what a layer is.
const PLAIN_NAMES: [&str; 6] = ["Rectangle", "Ellipse", "Line", "Shape", "Picture", "Layer"];

type Styles = Vec<(&'static str, String)>;

/// A number of a place, short.
pub(super) fn short(value: f64) -> f64 {
    let rounded = (value * 1e6).round() / 1e6;
    if rounded == 0.0 || !rounded.is_finite() { 0.0 } else { rounded }
}

/// Where a layer's own box lies on the page.
pub(super) fn place_of(spot: Spot) -> Affine {
    Affine::new([spot.cos, spot.sin, -spot.sin, spot.cos, spot.x, spot.y])
}

/// Whether two ways put a page as large as `size` in the same place.
fn same_way(one: Affine, other: Affine, size: Size) -> bool {
    let corners = [(0.0, 0.0), (size.width, 0.0), (0.0, size.height), (size.width, size.height)];
    corners.into_iter().map(Point::from).all(|corner| (one * corner).distance(other * corner) < NEAR)
}

/// `transform` in words; none when it moves nothing.
fn transform(way: Affine) -> Option<String> {
    let [a, b, c, d, x, y] = way.as_coeffs();
    let [x, y] = [x, y].map(short);
    if [a - 1.0, b, c, d - 1.0].iter().all(|part| part.abs() < 1e-7) {
        return (x != 0.0 || y != 0.0).then(|| format!("translate({x} {y})"));
    }
    let fine = |value: f64| {
        let rounded = (value * 1e9).round() / 1e9;
        if rounded == 0.0 { 0.0 } else { rounded }
    };
    let [a, b, c, d] = [a, b, c, d].map(fine);
    Some(format!("matrix({a} {b} {c} {d} {x} {y})"))
}

/// The numbers of `translate(x y)` when `text` starts with it, and what follows.
fn moved_by(text: &str) -> Option<([f64; 2], &str)> {
    let (inside, rest) = text.trim_start().strip_prefix("translate")?.trim_start().strip_prefix('(')?.split_once(')')?;
    let numbers: Vec<f64> =
        inside.split(|c: char| c == ',' || c.is_whitespace()).filter(|part| !part.is_empty()).map_while(|part| part.parse().ok()).collect();
    match numbers.as_slice() {
        [x] => Some(([*x, 0.0], rest)),
        [x, y] => Some(([*x, *y], rest)),
        _ => None,
    }
}

/// A color and its opacity, of a paint that is nothing else.
fn solid(value: Option<&Value>) -> Option<(String, f64)> {
    match stored_fill(value?)? {
        Fill::Solid(of) => Some(color(&of)),
        _ => None,
    }
}

/// A layer where it is drawn.
#[derive(Clone, Copy)]
pub(super) struct Shown<'a> {
    pub placed: &'a Placed<'a>,
    pub spot: Spot,
    pub holder: Option<&'a ObjectId>,
    /// Which of those in its holder it is.
    pub at: usize,
}

/// Every layer of a page with where it is.
pub(super) fn every<'a>(sheet: &'a Sheet<'a>) -> HashMap<&'a ObjectId, Shown<'a>> {
    fn note<'a>(layers: &'a [Placed<'a>], around: Spot, holder: Option<&'a ObjectId>, all: &mut HashMap<&'a ObjectId, Shown<'a>>) {
        for (at, placed) in layers.iter().enumerate() {
            let spot = around.of(placed);
            all.insert(&placed.layer.id, Shown { placed, spot, holder, at });
            note(&placed.layers, spot, Some(&placed.layer.id), all);
        }
    }
    let mut all = HashMap::new();
    note(&sheet.layers, Spot::default(), None, &mut all);
    all
}

/// Numbers that are as good as the same.
fn close(one: f64, other: f64, near: f64) -> bool {
    (one - other).abs() <= near * one.abs().max(other.abs()).max(1.0)
}

/// Words, `scale` times as large.
fn same_words(was: Option<&Words>, is: Option<&Words>, scale: f64) -> bool {
    let (was, is) = match (was, is) {
        (None, None) => return true,
        (Some(was), Some(is)) => (was, is),
        _ => return false,
    };
    if scale == 1.0 {
        return was == is;
    }
    let mut large = was.clone();
    let mut fits = close(was.look.size * scale, is.look.size, 0.005);
    large.look.size = is.look.size;
    for (large, is) in large.ranges.iter_mut().zip(&is.ranges) {
        fits &= close(large.look.size * scale, is.look.size, 0.005);
        large.look.size = is.look.size;
    }
    fits && large == *is
}

/// Values that differ in nothing but how numbers are rounded.
pub(super) fn same_value(one: &Value, other: &Value, near: f64) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => one.as_f64().zip(other.as_f64()).is_some_and(|(one, other)| close(one, other, near)),
        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same_value(one, other, near))
        }
        (Value::Object(one), Value::Object(other)) => {
            one.len() == other.len() && one.iter().all(|(name, one)| other.get(name).is_some_and(|other| same_value(one, other, near)))
        }
        _ => one == other,
    }
}

/// What a unit is now.
#[derive(Clone, Debug)]
struct Plan {
    /// How what it draws has moved on the page.
    shift: Affine,
    unit: Styles,
    leaf: Styles,
    name: Option<String>,
    /// It was hidden and is shown.
    is_unhidden: bool,
}

/// What an element's start tag is to say.
#[derive(Clone, Debug, Default)]
struct Said {
    way: Option<String>,
    styles: Styles,
    name: Option<String>,
}

/// A piece of what is put in.
#[derive(Clone, Debug)]
pub(super) enum Piece {
    Text(String),
    /// An element of the file, from where it was.
    Unit(usize),
    /// What follows is on a line of its own, where the file has its elements so.
    Line,
}

/// What layers are put in.
#[derive(Clone, Copy, Debug)]
pub(super) struct Holder {
    /// The element of the file; the nearest one for a new layer that holds others.
    pub unit: usize,
    /// Where its coordinates lie on the page now.
    pub place: Affine,
    /// It is new, and says for those in it how things are when nothing says anything.
    pub is_fresh: bool,
}

enum Item<'a> {
    Unit(usize),
    New(&'a Placed<'a>),
}

pub(super) struct Writer<'a> {
    file: &'a SvgFile,
    source: &'a Source,
    options: Options<'a>,
    size: Size,
    was: HashMap<&'a ObjectId, Shown<'a>>,
    is: HashMap<&'a ObjectId, Shown<'a>>,
    /// The layers of each unit, in their order.
    units: BTreeMap<usize, Vec<&'a ObjectId>>,
    plans: BTreeMap<usize, Plan>,
    /// Units that stay between the same others.
    staying: BTreeSet<usize>,
    said: BTreeMap<usize, Said>,
    inserts: BTreeMap<usize, Vec<Piece>>,
    deletes: BTreeMap<usize, usize>,
    /// What a unit is put in, by where it starts.
    wraps: BTreeMap<usize, (usize, String, String)>,
    tags: BTreeMap<usize, (usize, String)>,
    /// The ids of elements that are written anew, which the new ones keep.
    ids: BTreeMap<&'a ObjectId, String>,
    opens_root: bool,
    /// The name of a new picture whose file is not there.
    lacks: Option<String>,
    /// How many bytes the new layers are so far. Above `MOST_SVG` no more of them are written.
    pub written: usize,
}

/// The text of `file` with what `design` changed.
pub(super) fn write(file: &SvgFile, design: &Design, blobs: &dyn BlobSource) -> Result<String, String> {
    let [page] = design.pages.as_slice() else {
        return Err(ONE_PAGE.to_owned());
    };
    let first = file.opened.pages.first().ok_or("the SVG has no page")?;
    let (was, is) = (sheet(first), sheet(page));
    let mut writer = Writer::new(file, blobs, &was, Some(&is));
    writer.plan();
    writer.page(&was, &is);
    match &writer.lacks {
        Some(name) => Err(format!("unavailable: the file of the picture {name:?} is not there: give it again with image.set, or delete the layer")),
        None if writer.written > MOST_SVG => Err(super::too_large()),
        None => Ok(writer.text()),
    }
}

/// Why a design with several pages is no SVG.
pub const ONE_PAGE: &str = "unsupported: an SVG file has one page: save the design as a .kdesign file to give it more";

impl<'a> Writer<'a> {
    pub fn new(file: &'a SvgFile, blobs: &'a dyn BlobSource, was: &'a Sheet<'a>, is: Option<&'a Sheet<'a>>) -> Self {
        let mut units: BTreeMap<usize, Vec<&'a ObjectId>> = BTreeMap::new();
        for (placed, _) in was.every() {
            if let Some(origin) = file.origins.get(&placed.layer.id) {
                units.entry(origin.unit).or_default().push(&placed.layer.id);
            }
        }
        Self {
            file,
            source: &file.source,
            options: Options { pictures: Pictures::Inline, blobs, marks: false, behind: Behind::Nothing, letters: Letters::Words, hole: false },
            size: was.page.size,
            was: every(was),
            is: is.map(every).unwrap_or_default(),
            units,
            plans: BTreeMap::new(),
            staying: BTreeSet::new(),
            said: BTreeMap::new(),
            inserts: BTreeMap::new(),
            deletes: BTreeMap::new(),
            wraps: BTreeMap::new(),
            tags: BTreeMap::new(),
            ids: BTreeMap::new(),
            opens_root: false,
            lacks: None,
            written: 0,
        }
    }

    /// Where the coordinates lie of what `at` lies in.
    fn around(&self, at: usize) -> Affine {
        let parent = self.source.element(at).map_or(ROOT, |element| element.parent);
        self.held_in(parent)
    }

    fn held_in(&self, at: usize) -> Affine {
        self.file.places.get(&at).copied().unwrap_or_default()
    }

    /// The text of a unit; what is in the root when the unit is all of the file.
    fn range(&self, unit: usize) -> Range<usize> {
        match self.source.element(unit) {
            Some(root) if unit == ROOT => root.tag_end..self.source.inner_end(ROOT),
            Some(element) => element.range.clone(),
            None => 0..0,
        }
    }

    // What became of each unit.

    fn plan(&mut self) {
        // What an element holds comes after it, so its units are known before it.
        let units: Vec<usize> = self.units.keys().rev().copied().collect();
        for unit in units {
            match self.plan_of(unit) {
                Some(plan) => {
                    self.plans.insert(unit, plan);
                }
                None => {
                    let ids = self.units.get(&unit).map(Vec::as_slice).unwrap_or_default();
                    if let ([id], Some(own)) = (ids, attribute(self.source.tag(unit), "id")) {
                        self.ids.insert(*id, own.replace('"', "&quot;"));
                    }
                }
            }
        }
    }

    fn plan_of(&self, unit: usize) -> Option<Plan> {
        let ids = self.units.get(&unit)?;
        let shown = |id: &&'a ObjectId| Some((*self.was.get(id)?, *self.is.get(id)?, self.file.origins.get(*id)?));
        let all: Vec<(Shown<'a>, Shown<'a>, &Origin)> = ids.iter().map(shown).collect::<Option<_>>()?;
        let (_, first, origin) = all.first()?;
        let together = all.iter().enumerate().all(|(step, (_, is, _))| is.holder == first.holder && is.at == first.at + step);
        if !together {
            return None;
        }
        if origin.holds {
            return self.change_of_holder(unit, &all);
        }
        let mut plan: Option<Plan> = None;
        for (was, is, origin) in &all {
            let own = self.change(was, is, origin, all.len() == 1)?;
            match &plan {
                Some(plan) if !same_way(plan.shift, own.shift, self.size) => return None,
                Some(_) => {}
                None => plan = Some(own),
            }
        }
        plan
    }

    /// A group moves when all in it moves alike; a frame, whose outline cuts, by itself.
    fn change_of_holder(&self, unit: usize, all: &[(Shown<'a>, Shown<'a>, &Origin)]) -> Option<Plan> {
        let [(was, is, origin)] = all else { return None };
        let mut plan = self.change(was, is, origin, true)?;
        if was.placed.layer.kind != Kind::Group {
            return Some(plan);
        }
        let mut shifts = Vec::new();
        for held in &was.placed.layers {
            let id = &held.layer.id;
            let Some(origin) = self.file.origins.get(id) else { continue };
            let stays = self.is.get(id).is_some_and(|now| now.holder == Some(&is.placed.layer.id));
            if let Some(plan) = self.plans.get(&origin.unit).filter(|_| stays && self.source.holds(unit, origin.unit)) {
                shifts.push(plan.shift);
            }
        }
        let first = shifts.first().copied().unwrap_or_default();
        plan.shift = if shifts.iter().all(|shift| same_way(*shift, first, self.size)) { first } else { Affine::IDENTITY };
        Some(plan)
    }

    /// What became of a layer, when its element can say it. `is_alone`: the element is this layer only.
    fn change(&self, was: &Shown<'a>, is: &Shown<'a>, origin: &Origin, is_alone: bool) -> Option<Plan> {
        let (old, new) = (was.placed.layer, is.placed.layer);
        let is_group = origin.holds && old.kind == Kind::Group;
        if old.kind != new.kind || (!origin.holds && old.layers != new.layers) {
            return None;
        }
        let hash = |layer: &kition_design_kdm::Layer| layer.asset.as_ref().map(|asset| asset.asset.clone());
        let is_same = (&old.geometry, old.clip, &old.content, &old.crop, old.focus, hash(old))
            == (&new.geometry, new.clip, &new.content, &new.crop, new.focus, hash(new));
        if !is_same {
            return None;
        }
        let mut plan = Plan { shift: Affine::IDENTITY, unit: Vec::new(), leaf: Vec::new(), name: None, is_unhidden: false };

        // How much larger it is, across and down.
        let (before, after) = (was.placed.size, is.placed.size);
        let times = |before: f64, after: f64| if (before - after).abs() < NEAR { 1.0 } else { after / before.max(1e-9) };
        let (across, down) = if is_group { (1.0, 1.0) } else { (times(before.width, after.width), times(before.height, after.height)) };
        if !(across.is_finite() && down.is_finite()) || across.min(down) < 1e-6 || across.max(down) > 1e6 {
            return None;
        }
        // A side that has no length says nothing of how much larger the layer is.
        let across = if before.width < 1e-6 { down } else { across };
        let down = if before.height < 1e-6 { across } else { down };
        let (is_as_large, is_even) = (across == 1.0 && down == 1.0, (across - down).abs() <= 0.005 * across);
        let scale = if is_as_large { 1.0 } else { (across + down) / 2.0 };
        let scaled = |field: &str, value: &Option<Value>| value.clone().map(|value| larger(field, value, scale));
        let same = |one: &Option<Value>, other: &Option<Value>| match (one, other) {
            (Some(one), Some(other)) => same_value(one, other, if is_as_large { 1e-9 } else { 0.005 }),
            (None, None) => true,
            _ => false,
        };
        let grew_with_all = is_as_large
            || is_even
                && !origin.holds
                && old.layers.is_empty()
                && same(&scaled("effects", &old.effects), &new.effects)
                && old.corners.iter().zip(new.corners).all(|(old, new)| close(old * scale, new, 0.005))
                && same(&scaled("stroke", &without_paint(old.stroke.as_ref())), &without_paint(new.stroke.as_ref()));
        let is_plain = |layer: &kition_design_kdm::Layer| {
            layer.kind == Kind::Shape
                && layer.stroke.is_none()
                && layer.effects.is_none()
                && layer.corners == [0.0; 4]
                && (layer.fill.is_none() || solid(layer.fill.as_ref()).is_some())
        };
        if !grew_with_all && !(is_plain(old) && is_plain(new)) {
            return None;
        }
        if is_as_large && (old.corners != new.corners || !same(&old.effects, &new.effects)) {
            return None;
        }
        if !same_words(old.words.as_ref(), new.words.as_ref(), scale) {
            return None;
        }
        if !is_group {
            plan.shift = place_of(is.spot) * Affine::scale_non_uniform(across, down) * place_of(was.spot).inverse();
            if same_way(plan.shift, Affine::IDENTITY, self.size) {
                plan.shift = Affine::IDENTITY;
            }
        }

        // Paint.
        let can_style = is_alone && !self.source.is_firm;
        let is_leaf = can_style && origin.leaf.is_some();
        if !same(&old.fill, &new.fill) {
            solid(old.fill.as_ref())?;
            let (ink, opacity) = solid(new.fill.as_ref()).filter(|_| is_leaf)?;
            plan.leaf.extend([("fill", ink), ("fill-opacity", num(opacity).to_string())]);
        }
        let line = |value: &Option<Value>| value.as_ref().and_then(stored_line);
        if !same(&scaled("stroke", &old.stroke), &new.stroke) {
            let (was, is) = (line(&old.stroke)?, line(&new.stroke)?);
            let (Some(Fill::Solid(_)), Some(Fill::Solid(ink))) = (&was.fill, &is.fill) else { return None };
            if !is_leaf || !same(&scaled("stroke", &without_paint(old.stroke.as_ref())), &without_paint(new.stroke.as_ref())) {
                return None;
            }
            let (ink, opacity) = color(ink);
            plan.leaf.extend([("stroke", ink), ("stroke-opacity", num(opacity).to_string())]);
        }
        if (old.opacity - new.opacity).abs() > 1e-6 {
            let own = origin.opacity.filter(|_| can_style && old.opacity > 0.0)? * new.opacity / old.opacity;
            if own > 1.0005 {
                return None;
            }
            plan.unit.push(("opacity", num(own.min(1.0)).to_string()));
        }
        if old.blend != new.blend {
            origin.opacity.filter(|_| can_style && !origin.is_wrapped)?;
            plan.unit.push(("mix-blend-mode", dashed(&new.blend)));
        }
        if old.hidden != new.hidden {
            if !can_style {
                return None;
            }
            if new.hidden {
                plan.unit.push(("display", "none".to_owned()));
            } else {
                plan.is_unhidden = true;
            }
        }
        if is_alone && old.name != new.name {
            plan.name = Some(new.name.clone());
        }
        Some(plan)
    }

    // Where everything goes.

    fn page(&mut self, was: &'a Sheet<'a>, is: &'a Sheet<'a>) {
        let is_as_large = (was.page.size.width - is.page.size.width).abs() < NEAR && (was.page.size.height - is.page.size.height).abs() < NEAR;
        if !is_as_large {
            self.resize(is.page.size);
        }
        let (old, new) = (&was.page.fill, &is.page.fill);
        let mut run = Vec::new();
        let mut last = None;
        let fills_anew = |new: &Option<Value>, run: &mut Vec<Piece>| {
            if new.as_ref().and_then(stored_fill).is_some_and(|fill| !fill.is_none()) {
                run.extend([Piece::Line, Piece::Text(self.behind(is))]);
            }
        };
        match &self.file.background {
            Some(origin) if is_as_large && old == new => last = Some(origin.unit),
            Some(origin) => {
                let ink = solid(new.as_ref()).filter(|_| is_as_large && !self.source.is_firm);
                match (origin.leaf, ink) {
                    (Some(leaf), Some((ink, opacity))) => {
                        last = Some(origin.unit);
                        self.said.entry(leaf).or_default().styles.extend([("fill", ink), ("fill-opacity", num(opacity).to_string())]);
                    }
                    _ => fills_anew(new, &mut run),
                }
            }
            // Behind an SVG that fills nothing is white, as behind any page.
            None if old != new => fills_anew(new, &mut run),
            None => {}
        }
        self.staying.extend(last);
        let root = Holder { unit: ROOT, place: self.held_in(ROOT), is_fresh: false };
        self.fill(root, Affine::IDENTITY, &is.layers, Spot::default(), run, last);

        let gone =
            self.units.keys().copied().chain(self.file.background.as_ref().map(|origin| origin.unit)).filter(|unit| !self.staying.contains(unit));
        self.deletes = gone.map(|unit| self.range(unit)).map(|range| (range.start, range.end)).collect();
        // What cut nothing may cut now.
        let is_still = |unit: &usize| self.staying.contains(unit) && self.plans.get(unit).is_some_and(|plan| plan.shift == Affine::IDENTITY);
        for loose in &self.file.loose {
            if self.units.keys().any(|unit| self.source.holds(*loose, *unit) && !is_still(unit)) {
                self.said.entry(*loose).or_default().styles.push(("clip-path", "none".to_owned()));
            }
        }
    }

    /// The box that fills the page, new.
    fn behind(&self, is: &Sheet<'_>) -> String {
        // The gradient in it is called after the page, as something else in the file may be.
        let mut name = "page-fill".to_owned();
        while self.source.text.contains(&name) {
            name.push('-');
        }
        let own = kition_design_scene::paint::Names::new(is.page.id.as_str()).name();
        let inside = self.styled(&behind_svg(is).replace(&own, &name));
        let root = Holder { unit: ROOT, place: self.held_in(ROOT), is_fresh: false };
        let styles = self.resets(root);
        format!("{}{inside}</g>", self.opening(root.place.inverse(), &styles, "", &inside))
    }

    /// The root says how large the page is, and what of the file's coordinates it shows.
    fn resize(&mut self, size: Size) {
        let place = self.held_in(ROOT).inverse();
        let (from, to) = (place * Point::ZERO, place * Point::new(size.width, size.height));
        let [x, y, width, height] = [from.x, from.y, to.x - from.x, to.y - from.y].map(short);
        let (own_width, own_height) = (short(size.width).to_string(), short(size.height).to_string());
        let mut tag = self.source.tag(ROOT).to_owned();
        for (name, value) in [("viewBox", format!("{x} {y} {width} {height}")), ("height", own_height), ("width", own_width)] {
            tag = with_attribute(&tag, name, Some(&value));
        }
        let styled = attribute(&tag, "style").map(str::to_owned).unwrap_or_default();
        let styles: Styles = [("width", size.width), ("height", size.height)]
            .into_iter()
            .filter(|(name, _)| declarations(&styled).iter().any(|(own, _)| own == name))
            .map(|(name, side)| (name, format!("{}px", short(side))))
            .collect();
        let tag = with_style(&tag, &styles);
        let end = self.source.element(ROOT).map_or(0, |root| root.tag_end);
        self.tags.insert(self.source.element(ROOT).map_or(0, |root| root.range.start), (end, tag));
    }

    /// The layers in `holder` as elements of the file and as new ones.
    fn items(&self, holder: Holder, layers: &'a [Placed<'a>]) -> Vec<Item<'a>> {
        let mut items = Vec::new();
        let mut last = None;
        for placed in layers {
            let unit = self.file.origins.get(&placed.layer.id).map(|origin| origin.unit).filter(|unit| self.plans.contains_key(unit));
            match unit.filter(|unit| self.can_be_in(*unit, holder)) {
                Some(unit) if last == Some(unit) => {}
                Some(unit) => {
                    last = Some(unit);
                    items.push(Item::Unit(unit));
                }
                None => items.push(Item::New(placed)),
            }
        }
        items
    }

    /// The nearest element around a unit whose layer holds it.
    fn home(&self, unit: usize) -> usize {
        self.source.above(unit).find(|above| self.units.contains_key(above)).unwrap_or(ROOT)
    }

    /// Whether an element looks the same in another one. What a style sheet says to those in it is not known.
    fn can_be_in(&self, unit: usize, holder: Holder) -> bool {
        !self.source.has_sheet || (!holder.is_fresh && (holder.unit == ROOT || self.source.holds(holder.unit, unit)))
    }

    /// Puts layers in an element of the file, whose content has moved by `shift`. `run`: what comes before them;
    /// `last`: the element that stays before all.
    fn fill(&mut self, holder: Holder, shift: Affine, layers: &'a [Placed<'a>], around: Spot, mut run: Vec<Piece>, mut last: Option<usize>) {
        let items = self.items(holder, layers);
        let own: Vec<usize> = items.iter().filter_map(|item| if let Item::Unit(unit) = item { Some(*unit) } else { None }).collect();
        let own: Vec<usize> = own.into_iter().filter(|unit| self.home(*unit) == holder.unit).collect();
        let staying: BTreeSet<usize> = in_order(&own).into_iter().collect();
        self.staying.extend(&staying);
        for item in items {
            match item {
                Item::Unit(unit) if staying.contains(&unit) => {
                    self.put(holder.unit, last, std::mem::take(&mut run), Some(unit));
                    last = Some(unit);
                    let place = self.around(unit);
                    let now = self.plans.get(&unit).map(|plan| plan.shift).unwrap_or_default();
                    let way = if now == shift { Affine::IDENTITY } else { place.inverse() * shift.inverse() * now * place };
                    self.say(unit, way);
                    self.fill_unit(unit);
                }
                item => {
                    run.push(Piece::Line);
                    run.extend(self.pieces(item, holder, around));
                }
            }
        }
        self.put(holder.unit, last, run, None);
    }

    /// Goes on with the layers in an element that holds some.
    fn fill_unit(&mut self, unit: usize) {
        let ids = self.units.get(&unit).map(Vec::as_slice).unwrap_or_default();
        let [id] = ids else { return };
        let (Some(origin), Some(is)) = (self.file.origins.get(*id), self.is.get(id).copied()) else { return };
        if origin.holds {
            let shift = self.plans.get(&unit).map(|plan| plan.shift).unwrap_or_default();
            let inner = Holder { unit, place: shift * self.held_in(unit), is_fresh: false };
            self.fill(inner, shift, &is.placed.layers, is.spot, Vec::new(), None);
        }
    }

    /// Puts `run` in the element `holder` after its unit `last`, where `next` comes after it.
    fn put(&mut self, holder: usize, last: Option<usize>, run: Vec<Piece>, next: Option<usize>) {
        if run.is_empty() {
            return;
        }
        let parent = |at: usize| self.source.element(at).map_or(ROOT, |element| element.parent);
        let (mut before, mut after) = (String::new(), String::new());
        let at = match (last, next) {
            (Some(last), next) => {
                let (mut at, mut inner) = (self.range(last).end, last);
                while inner != ROOT && parent(inner) != holder {
                    let around = parent(inner);
                    if next.is_some_and(|next| self.source.holds(around, next)) {
                        // Between two that lie in the same element: it ends here and starts again.
                        let mut open = around;
                        while open != holder && open != ROOT {
                            let _ = write!(before, "</{}>", self.source.element(open).map_or("g", |element| &element.written));
                            after = format!("{}{after}", self.dressed(open));
                            open = parent(open);
                        }
                        break;
                    }
                    at = self.range(around).end;
                    inner = around;
                }
                at
            }
            (None, Some(next)) => {
                let mut first = next;
                while first != ROOT && parent(first) != holder {
                    first = parent(first);
                }
                self.range(first).start
            }
            (None, None) => {
                self.opens_root |= holder == ROOT && self.source.element(ROOT).is_some_and(super::source::Element::is_closed);
                self.source.inner_end(holder)
            }
        };
        let all = std::iter::once(Piece::Text(before)).chain(run).chain([Piece::Text(after)]);
        self.inserts.entry(at).or_default().extend(all);
    }

    /// The start tag of an element, to put around something else. What it does to its own layer is left out.
    fn dressed(&self, at: usize) -> String {
        let tag = with_attribute(&with_attribute(self.source.tag(at), "id", None), "data-name", None);
        let mut styles: Styles = Vec::new();
        if self.units.contains_key(&at) {
            styles.extend([("opacity", "1".to_owned()), ("mix-blend-mode", "normal".to_owned()), ("display", "inline".to_owned())]);
        }
        if self.units.contains_key(&at) || self.file.loose.contains(&at) {
            styles.push(("clip-path", "none".to_owned()));
        }
        with_style(&tag, &styles)
    }

    fn say(&mut self, unit: usize, way: Affine) {
        let Some(plan) = self.plans.get(&unit) else { return };
        let origin = self.units.get(&unit).and_then(|ids| self.file.origins.get(*ids.first()?));
        let way = transform(way);
        let own = self.said.entry(unit).or_default();
        own.way = way;
        own.styles.extend(plan.unit.iter().cloned());
        own.name.clone_from(&plan.name);
        let Some(origin) = origin else { return };
        if let Some(leaf) = origin.leaf {
            self.said.entry(leaf).or_default().styles.extend(plan.leaf.iter().cloned());
        }
        for hidden in origin.hidden.iter().filter(|_| plan.is_unhidden) {
            self.said.entry(*hidden).or_default().styles.push(("display", "inline".to_owned()));
        }
    }

    /// What is put in for a layer.
    fn pieces(&mut self, item: Item<'a>, holder: Holder, around: Spot) -> Vec<Piece> {
        match item {
            Item::New(placed) => self.new_layer(placed, holder, around),
            Item::Unit(unit) => self.moved(unit, holder),
        }
    }

    /// An element that comes to lie elsewhere, in the tags it lay in.
    fn moved(&mut self, unit: usize, holder: Holder) -> Vec<Piece> {
        let is_within = unit == ROOT || holder.unit == ROOT || self.source.holds(holder.unit, unit);
        let home = if is_within { holder.unit } else { ROOT };
        let shift = self.plans.get(&unit).map(|plan| plan.shift).unwrap_or_default();
        let way = holder.place.inverse() * shift * self.held_in(home);
        let around: Vec<usize> = self.source.above(unit).take_while(|above| *above != home).collect();
        let says = if is_within && !holder.is_fresh { Vec::new() } else { self.says_again(home, holder) };
        let mut pieces = Vec::new();
        if around.is_empty() && says.is_empty() {
            self.say(unit, way);
            pieces.push(Piece::Unit(unit));
        } else {
            self.say(unit, Affine::IDENTITY);
            let is_plain = says.is_empty() && transform(way).is_none();
            let mut open = if is_plain { String::new() } else { self.opening(way, &says, "", "") };
            around.iter().rev().for_each(|at| open.push_str(&self.dressed(*at)));
            let mut close: String =
                around.iter().map(|at| format!("</{}>", self.source.element(*at).map_or("g", |element| &element.written))).collect();
            if !is_plain {
                close.push_str("</g>");
            }
            pieces.extend([Piece::Text(open), Piece::Unit(unit), Piece::Text(close)]);
        }
        self.fill_unit(unit);
        pieces
    }

    /// What `at` and those around it say to those in them, said again where `holder` says otherwise.
    fn says_again(&self, at: usize, holder: Holder) -> Styles {
        let said = |name: &str, from: usize| {
            std::iter::once(from).chain(self.source.above(from)).find_map(|at| {
                let tag = self.source.tag(at);
                let style = attribute(tag, "style").unwrap_or_default();
                let styled = declarations(style).into_iter().rev().find(|(own, _)| *own == name).map(|(_, value)| value.to_owned());
                styled.or_else(|| attribute(tag, name).map(str::to_owned)).map(|value| value.replace('"', "&quot;"))
            })
        };
        let differing = INHERITED.iter().filter_map(|(name, usual)| {
            let (own, other) = (said(name, at), if holder.is_fresh { None } else { said(name, holder.unit) });
            (own != other).then(|| (*name, own.unwrap_or_else(|| (*usual).to_owned())))
        });
        differing.collect()
    }

    /// How things are when nothing says anything, of what is said around new layers in `holder`.
    fn resets(&self, holder: Holder) -> Styles {
        if holder.is_fresh {
            return Vec::new();
        }
        let tags: Vec<&str> = std::iter::once(holder.unit).chain(self.source.above(holder.unit)).map(|at| self.source.tag(at)).collect();
        let is_said = |name: &str| self.source.sheet.contains(name) || tags.iter().any(|tag| tag.contains(name));
        INHERITED.iter().filter(|(name, _)| is_said(name)).map(|(name, usual)| (*name, (*usual).to_owned())).collect()
    }

    /// The start tag of a new element. `inside`: what it holds.
    fn opening(&self, way: Affine, styles: &[(&'static str, String)], more: &str, inside: &str) -> String {
        let root = self.source.tag(ROOT);
        let mut tag = "<g".to_owned();
        if attribute(root, "xmlns") != Some(SVG) {
            let _ = write!(tag, r#" xmlns="{SVG}""#);
        }
        if inside.contains("xlink:") && attribute(root, "xmlns:xlink").is_none() {
            tag.push_str(r#" xmlns:xlink="http://www.w3.org/1999/xlink""#);
        }
        if let Some(way) = transform(way) {
            let _ = write!(tag, r#" transform="{way}""#);
        }
        if !styles.is_empty() {
            let styles: Vec<String> = styles.iter().map(|(name, value)| format!("{name}:{value}")).collect();
            let _ = write!(tag, r#" style="{}""#, styles.join(";"));
        }
        tag.push_str(more);
        tag.push('>');
        tag
    }

    /// Markup of the kit's, so that no style sheet of the file has a say in it.
    fn styled(&self, markup: &str) -> String {
        if !self.source.has_sheet {
            return markup.to_owned();
        }
        let mut out = String::with_capacity(markup.len());
        let mut rest = markup;
        while let Some((before, after)) = rest.split_once('<') {
            out.push_str(before);
            let Some((tag, after)) = after.split_once('>') else {
                out.push('<');
                rest = after;
                continue;
            };
            let tag = format!("<{tag}>");
            let names =
                INHERITED.iter().map(|(name, _)| *name).chain(["opacity", "stop-color", "stop-opacity", "font-family", "font-size", "font-weight"]);
            let held = attributes(&tag);
            let found: Styles = names.filter_map(|name| held.iter().find(|own| own.name == name).map(|own| (name, own.value.to_owned()))).collect();
            let plain = found.iter().fold(tag.clone(), |tag, (name, _)| with_attribute(&tag, name, None));
            // A number of a font's size needs its unit in a style.
            let found: Styles = found
                .into_iter()
                .map(|(name, value)| {
                    if matches!(name, "font-size" | "letter-spacing") && value.parse::<f64>().is_ok() {
                        (name, format!("{value}px"))
                    } else {
                        (name, value)
                    }
                })
                .collect();
            out.push_str(&with_style(&plain, &found));
            rest = after;
        }
        out.push_str(rest);
        out
    }

    /// A layer that is no element of the file yet.
    pub fn new_layer(&mut self, placed: &'a Placed<'a>, holder: Holder, around: Spot) -> Vec<Piece> {
        if self.written > MOST_SVG {
            return Vec::new();
        }
        let (layer, spot) = (placed.layer, around.of(placed));
        let mut styles: Styles = Vec::new();
        if layer.opacity < 1.0 {
            styles.push(("opacity", num(layer.opacity.max(0.0)).to_string()));
        }
        if layer.blend != "normal" {
            styles.push(("mix-blend-mode", dashed(&layer.blend)));
        }
        if layer.hidden {
            styles.push(("display", "none".to_owned()));
        }
        let words = layer.words.as_ref().map(|words| words.text.split('\n').next().unwrap_or_default().trim().chars().take(40).collect::<String>());
        let says_nothing = layer.name.is_empty() || words.is_some_and(|words| words == layer.name) || PLAIN_NAMES.contains(&layer.name.as_str());
        let mut more = if says_nothing { String::new() } else { format!(r#" data-name="{}""#, escaped(&layer.name)) };
        if let Some(id) = self.ids.get(&layer.id) {
            let _ = write!(more, r#" id="{id}""#);
        }
        if layer.kind == Kind::Code {
            let _ = write!(more, r#" {CODE}="{}""#, escaped(&layer.content));
        }
        if let Some(asset) = &layer.asset {
            match asset.hash().and_then(|hash| self.options.blobs.get(hash)) {
                // Four letters say three bytes: what would be too much is not written first.
                Some(bytes) if self.written.saturating_add(bytes.len() / 3 * 4) > MOST_SVG => {
                    self.written = usize::MAX;
                    return Vec::new();
                }
                Some(_) => {}
                None => self.lacks = Some(layer.name.clone()),
            }
        }
        let mut pieces = Vec::new();
        // A group is only what is in it, where it is.
        if layer.kind == Kind::Group && layer.effects.is_none() {
            let more = if says_nothing { format!(r#" data-name="Group"{more}"#) } else { more };
            pieces.push(Piece::Text(self.opening(Affine::IDENTITY, &styles, &more, "")));
            self.within(&placed.layers, holder, spot, &mut pieces);
            pieces.push(Piece::Text("</g>".to_owned()));
            return pieces;
        }
        styles.extend(self.resets(holder));
        let way = holder.place.inverse() * place_of(spot);
        if layer.kind.holds_layers() {
            let (before, after) = layer_around(placed, &self.options);
            let (before, after) = (self.styled(&before), self.styled(&after));
            self.written = self.written.saturating_add(before.len() + after.len());
            pieces.push(Piece::Text(format!("{}{before}", self.opening(way, &styles, &more, &before))));
            self.within(&placed.layers, Holder { unit: holder.unit, place: place_of(spot), is_fresh: true }, spot, &mut pieces);
            pieces.push(Piece::Text(format!("{after}</g>")));
            return pieces;
        }
        let inside = self.styled(&layer_inside(placed, &self.options));
        self.written = self.written.saturating_add(inside.len());
        pieces.push(Piece::Text(format!("{}{inside}</g>", self.opening(way, &styles, &more, &inside))));
        pieces
    }

    fn within(&mut self, layers: &'a [Placed<'a>], holder: Holder, around: Spot, pieces: &mut Vec<Piece>) {
        for item in self.items(holder, layers) {
            pieces.extend(self.pieces(item, holder, around));
        }
    }

    // The text.

    fn text(mut self) -> String {
        for (at, said) in std::mem::take(&mut self.said) {
            self.write_tag(at, &said);
        }
        if self.opens_root {
            let root = self.source.element(ROOT).map_or(0..0, |root| root.range.clone());
            let tag = self.tags.remove(&root.start).map_or_else(|| self.source.tag(ROOT).to_owned(), |(_, tag)| tag);
            self.tags.insert(root.start, (root.end, format!("{}>", tag.trim_end_matches('>').trim_end().trim_end_matches('/').trim_end())));
            let written = self.source.element(ROOT).map_or("svg", |root| &root.written);
            self.inserts.entry(root.end).or_default().push(Piece::Text(format!("</{written}>")));
        }
        self.part(0..self.source.text.len(), false)
    }

    fn write_tag(&mut self, at: usize, said: &Said) {
        let Some(element) = self.source.element(at) else { return };
        let mut tag = self.source.tag(at).to_owned();
        if let Some(name) = said.name.as_ref().filter(|_| at != ROOT) {
            tag = with_attribute(&tag, "data-name", Some(&escaped(name)));
        }
        let style = attribute(&tag, "style").unwrap_or_default();
        // Not everything is moved by an attribute, and not where something else says how.
        let takes_way = at != ROOT
            && element.name != "svg"
            && attribute(&tag, "transform-origin").is_none()
            && !style.contains("transform")
            && !self.source.sheet.contains("transform");
        let mut around = Styles::new();
        if at == ROOT {
            around.clone_from(&said.styles);
        } else {
            let mut last: Styles = Vec::new();
            for (name, value) in &said.styles {
                last.retain(|(own, _)| own != name);
                last.push((name, value.clone()));
            }
            tag = with_style(&tag, &last);
        }
        let mut wrap = (at == ROOT && !around.is_empty()).then(String::new);
        if let Some(way) = &said.way {
            if takes_way {
                let own = attribute(&tag, "transform").unwrap_or_default().trim().to_owned();
                let together = moved_by(way)
                    .filter(|(_, rest)| rest.is_empty())
                    .zip(moved_by(&own))
                    .map(|(([x, y], _), ([own_x, own_y], rest))| format!("translate({} {}){rest}", short(x + own_x), short(y + own_y)));
                let way = together.unwrap_or_else(|| if own.is_empty() { way.clone() } else { format!("{way} {own}") });
                tag = with_attribute(&tag, "transform", Some(way.trim()));
            } else {
                wrap = Some(way.clone());
            }
        }
        if let Some(way) = wrap {
            let range = self.range(at);
            let mut open = self.opening(Affine::IDENTITY, &around, "", "");
            if !way.is_empty() {
                open = with_attribute(&open, "transform", Some(&way));
            }
            self.wraps.insert(range.start, (range.end, open, "</g>".to_owned()));
        }
        if at != ROOT && tag != self.source.tag(at) {
            self.tags.insert(element.range.start, (element.tag_end, tag));
        }
    }

    /// The text of `range` with what changed in it. `is_own`: it is an element that is put somewhere, itself.
    fn part(&self, range: Range<usize>, is_own: bool) -> String {
        let mut out = String::with_capacity(range.len() + 256);
        let mut at = range.start;
        let mut places: BTreeSet<usize> = self.inserts.range(range.start..=range.end).map(|(place, _)| *place).collect();
        places.extend(self.deletes.range(range.clone()).map(|(place, _)| *place));
        places.extend(self.wraps.range(range.clone()).map(|(place, _)| *place));
        places.extend(self.tags.range(range.clone()).map(|(place, _)| *place));
        for place in places {
            if place < at {
                continue;
            }
            out.push_str(self.source.cut(at..place));
            at = place;
            let is_edge = is_own && (place == range.start || place == range.end);
            if let Some(pieces) = self.inserts.get(&place).filter(|_| !is_edge) {
                self.put_in(&mut out, place, pieces);
            }
            if !is_edge && place < range.end {
                if let Some(end) = self.deletes.get(&place) {
                    at = self.after_line(&mut out, *end);
                    continue;
                }
                if let Some((end, open, close)) = self.wraps.get(&place) {
                    out.push_str(open);
                    out.push_str(&self.part(place..*end, true));
                    out.push_str(close);
                    at = *end;
                    continue;
                }
            }
            if let Some((end, tag)) = self.tags.get(&place).filter(|_| place < range.end) {
                out.push_str(tag);
                at = *end;
            }
        }
        out.push_str(self.source.cut(at..range.end));
        out
    }

    /// Writes what is put in at `place`, each element on its own line when the one beside it has one.
    fn put_in(&self, out: &mut String, place: usize, pieces: &[Piece]) {
        let is_blank = |out: &str| out.rfind('\n').and_then(|feed| out.get(feed + 1..)).is_some_and(|line| line.trim().is_empty());
        let rest = self.source.cut(place..self.source.text.len());
        let ends = rest.starts_with(['\r', '\n']);
        let has_lines = pieces.iter().any(|piece| matches!(piece, Piece::Line)) && (ends || is_blank(out));
        let line = self.source.cut(0..place).rsplit('\n').next().unwrap_or_default();
        let around = line.get(..line.len() - line.trim_start().len()).unwrap_or_default();
        // The end of what holds them stands further out than they do.
        let own = if rest.starts_with("</") { format!("{around}  ") } else { around.to_owned() };
        let feed = if self.source.text.contains("\r\n") { "\r\n" } else { "\n" };
        for piece in pieces {
            match piece {
                Piece::Text(text) => out.push_str(text),
                Piece::Unit(unit) => out.push_str(&self.unit_text(*unit)),
                Piece::Line if !has_lines => {}
                Piece::Line => {
                    if is_blank(out) {
                        out.truncate(out.trim_end_matches([' ', '\t']).len());
                    } else {
                        out.push_str(feed);
                    }
                    out.push_str(&own);
                }
            }
        }
        if has_lines && !ends {
            out.push_str(feed);
            out.push_str(around);
        }
    }

    /// Where the text goes on after something was taken out: a line that held nothing else goes with it.
    fn after_line(&self, out: &mut String, end: usize) -> usize {
        let held = out.trim_end_matches([' ', '\t']).len();
        let rest = self.source.cut(end..self.source.text.len());
        let feed = ["\r\n", "\n"].into_iter().find(|feed| rest.starts_with(feed));
        match feed {
            Some(feed) if out.get(..held).is_some_and(|out| out.ends_with('\n')) => {
                out.truncate(held);
                end + feed.len()
            }
            _ => end,
        }
    }

    fn unit_text(&self, unit: usize) -> String {
        let range = self.range(unit);
        match self.wraps.get(&range.start) {
            Some((_, open, close)) => format!("{open}{}{close}", self.part(range, true)),
            None => self.part(range, true),
        }
    }
}

/// `colorBurn` as `color-burn`.
fn dashed(word: &str) -> String {
    let mut out = String::new();
    for c in word.chars().filter(char::is_ascii_alphabetic) {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// A stroke without what it is painted with.
fn without_paint(stroke: Option<&Value>) -> Option<Value> {
    let mut stroke = stroke?.clone();
    if let Some(stroke) = stroke.as_object_mut() {
        stroke.remove("color");
        stroke.remove("fill");
        if !stroke.contains_key("width") {
            stroke.insert("width".into(), json!(kition_design_scene::paint::LINE_WIDTH));
        }
    }
    Some(stroke)
}

/// The most of `units` that are in the order of the file without the others.
fn in_order(units: &[usize]) -> Vec<usize> {
    // The end of the best row of each length, and what comes before each in its row.
    let (mut ends, mut before): (Vec<usize>, Vec<Option<usize>>) = (Vec::new(), Vec::with_capacity(units.len()));
    let unit = |at: usize| units.get(at).copied().unwrap_or_default();
    for (at, own) in units.iter().enumerate() {
        let length = ends.partition_point(|end| unit(*end) < *own);
        before.push(length.checked_sub(1).and_then(|last| ends.get(last)).copied());
        match ends.get_mut(length) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let last = ends.last().copied();
    let mut row: Vec<usize> = std::iter::successors(last, |at| before.get(*at).copied().flatten()).map(unit).collect();
    row.reverse();
    row
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn those_that_stay_are_as_many_as_can() {
        assert_eq!(in_order(&[3, 1, 2, 5, 4]).len(), 3);
        assert_eq!(in_order(&[2, 3, 4, 1]), [2, 3, 4]);
        assert_eq!(in_order(&[]), Vec::<usize>::new());
    }

    #[test]
    fn a_way_is_said_as_short_as_it_can() {
        assert_eq!(transform(Affine::IDENTITY), None);
        assert_eq!(transform(Affine::translate((4.999_999_999, -0.5))).unwrap(), "translate(5 -0.5)");
        assert_eq!(transform(Affine::scale(2.0)).unwrap(), "matrix(2 0 0 2 0 0)");
        assert_eq!(moved_by("translate(3,4) rotate(9)"), Some(([3.0, 4.0], " rotate(9)")));
        assert_eq!(moved_by("rotate(9)"), None);
    }

    /// The file of each picture, and how often it was asked for.
    struct Asked(std::sync::Arc<[u8]>, std::cell::Cell<usize>);

    impl BlobSource for Asked {
        fn get(&self, _: &str) -> Option<std::sync::Arc<[u8]>> {
            self.1.set(self.1.get() + 1);
            Some(self.0.clone())
        }
    }

    #[test]
    fn a_file_that_is_too_large_is_not_written_to_its_end() {
        let file = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100"><image width="10" height="10" xlink:href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="/></svg>"#;
        let mut picture = Vec::new();
        let mut keep = |bytes: &[u8]| {
            picture = bytes.to_vec();
            Ok(Some(kition_kit::kdm::asset::AssetRef::of_bytes(bytes, "image/png")))
        };
        let (state, svg) = super::super::open("Shelf", file.as_bytes(), kition_kit::kdm::ActorId::random(), &mut keep).unwrap();
        // Small on the page, and large in its file.
        picture.resize(8 << 20, 0);
        let blobs = Asked(picture.into(), std::cell::Cell::new(0));
        let mut design = Design::clone(&kition_design_kdm::DesignModel::read(&state));
        let one = design.pages[0].layers[0].clone();
        assert_eq!(one.kind, Kind::Image);
        let copy = |at: usize| kition_design_kdm::Layer { id: ObjectId::from_string(format!("copy{at}")), ..one.clone() };
        design.pages[0].layers.extend((0..5).map(copy));
        assert!(svg.save(&design, &blobs).unwrap().len() > 5 * (10 << 20));
        blobs.1.set(0);
        design.pages[0].layers.extend((5..40).map(copy));
        assert!(svg.save(&design, &blobs).unwrap_err().starts_with("too-large"));
        // Six are written before there is no more room: each is asked for once to be counted and once to be written.
        assert!(blobs.1.get() <= 14, "{}", blobs.1.get());
    }
}
