//! `page.adapt`: the same design on a page of another size.
//!
//! The new page follows the one it came from: a layer of it holds where it lies, how large it is and how
//! much larger its letters and lines are, and nothing else. Where it lies is worked out here:
//!
//! 1. A page of the same proportions is scaled as a whole.
//! 2. What fills the page, or goes across it, goes across the new one: a background, a band, a rule.
//!    So does a picture, a shape or a card from margin to margin, between margins as much larger as it is.
//!    A circle stays round instead, unless it is the ground: one of color that opposite edges cut off.
//! 3. A picture or a plain area that goes across the page with nothing else on it takes up some of the
//!    difference: it gets higher on a page that is higher, and lower on one that is lower.
//! 4. All that does not fill the page is put together in blocks: layers that overlap or nearly touch, and
//!    lines of words below each other. A block is scaled as one, with the area of the page. One that was at an
//!    edge keeps its distance to it, as much larger as it is, so what was in line there still is; another keeps
//!    its share of the room on either side of it. What was cut off by an edge is cut off by it again, and what
//!    went beyond two opposite edges has the same share of what is too much, or too little, on either side.
//! 5. A block with words that could be read on a phone is as large as they have to be to be read there still.
//! 6. Blocks that come to lie on each other, or nearly, are pushed apart, in the order they were in. When
//!    there is no room for that they get smaller, small words too in the end; when even that does not help,
//!    all of them together are scaled as they were, and the answer says that somebody should look at it.
//!
//! Layers may be left out: they are on the new page, hidden, and the room they had on the page is closed.

use std::collections::{BTreeMap, BTreeSet};

use kition_design_kdm::validate::larger;
use kition_design_kdm::{Kind, Layer, Page, Point, Size, root_id, types};
use kition_design_scene::{Placed, sheet};
use kition_kit::kdm::ObjectId;
use serde_json::{Map, Value, json};

use crate::Edit;
use crate::pages::{first_of, size};
use crate::params::{Params, Result, invalid, named, typed};

mod pattern;

/// The numbers the arrangement goes by, all in one place.
mod by {
    /// Proportions that differ by less are the same.
    pub const SAME: f64 = 0.01;
    /// A layer goes across a page when it covers this much of it.
    pub const ACROSS: f64 = 0.92;
    /// So does one that covers this much of it with the same margin on both sides, which differ by no more
    /// than a part of the page.
    pub const BETWEEN_MARGINS: f64 = 0.75;
    pub const SAME_MARGIN: f64 = 0.03;
    /// What is no further from an edge than this part of the page belongs to that edge.
    pub const AT_EDGE: f64 = 0.13;
    /// The most that edges of two adjacent tiles may differ through rounding.
    pub const SEAM: f64 = 0.001;
    /// Layers closer than this part of the page's shorter side are one block.
    pub const TOUCH: f64 = 0.012;
    /// Lines of words closer than this many font sizes are one block.
    pub const LINES: f64 = 1.1;
    /// The least room between a block and the edge, as part of the shorter side, for one that had some.
    pub const MARGIN: f64 = 0.04;
    /// How much smaller blocks get with each try, and how many there are.
    pub const STEP: f64 = 0.93;
    pub const TRIES: usize = 24;
    /// Proportions that differ by more need somebody to look at them.
    pub const FAR: f64 = 1.9;
    /// Words narrower than this on a phone's screen are not read.
    pub const PHONE: f64 = 360.0;
    pub const LEAST_TEXT: f64 = 12.0;
    /// A block with small words may be this many times as large as the others, so that they are read.
    pub const LARGER: f64 = 1.35;
    /// How much of the room between two blocks stays, at least.
    pub const APART: f64 = 0.5;
    /// A plain area is at least this part of the page's side, or it is a rule and stays as thick as it is.
    pub const AREA: f64 = 0.15;
    /// How much thinner and thicker an area gets for a page of other proportions: a picture, and one of color.
    pub const PICTURE_GIVES: [f64; 2] = [0.5, 2.0];
    pub const COLOR_GIVES: [f64; 2] = [0.75, 1.5];
    /// How much of what was cut off by an edge is cut off again, at least.
    pub const CUT: f64 = 0.25;
    /// How often blocks are pushed from each other, and back from the edge.
    pub const PASSES: usize = 4;
}

/// Where a layer lies on the new page, and how much larger it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct To {
    position: Point,
    size: Size,
    scale: f64,
}

type Plan = BTreeMap<ObjectId, To>;

mod columns;

/// Left, top, right, bottom.
type Bounds = [f64; 4];

fn wide(bounds: Bounds) -> f64 {
    bounds[2] - bounds[0]
}

fn high(bounds: Bounds) -> f64 {
    bounds[3] - bounds[1]
}

fn joined(one: Bounds, other: Bounds) -> Bounds {
    [one[0].min(other[0]), one[1].min(other[1]), one[2].max(other[2]), one[3].max(other[3])]
}

fn overlap(one: Bounds, other: Bounds, slack: f64) -> bool {
    one[0] < other[2] + slack && other[0] < one[2] + slack && one[1] < other[3] + slack && other[1] < one[3] + slack
}

/// A layer that lies directly on the page.
struct Item<'a, 'b> {
    placed: &'b Placed<'a>,
    /// Where it lies, and what its words or its box take up: as it was, or where that went when the page gave.
    position: Point,
    bounds: Bounds,
    /// It goes from side to side, and from top to bottom.
    across: [bool; 2],
    /// From side to side with a margin, not from edge to edge.
    between: bool,
}

impl Item<'_, '_> {
    fn is_whole(&self) -> bool {
        self.across == [true; 2]
    }

    /// It goes from edge to edge, in one direction.
    fn is_band(&self) -> bool {
        !self.between && self.across[0] != self.across[1]
    }

    /// How much thinner and thicker it may get along `axis`, when it is an area that goes across the page there.
    fn gives_along(&self, axis: Axis, side: f64) -> Option<[f64; 2]> {
        let (start, end) = axis.span(self.bounds);
        let level = self.placed.layer.rotation.rem_euclid(180.0) == 0.0;
        let area = self.is_band() && axis.other().of(self.across) && level && gives(self.placed.layer) && !has_words(self.placed);
        let given = if self.placed.layer.kind == Kind::Image { by::PICTURE_GIVES } else { by::COLOR_GIVES };
        (area && end - start >= side * by::AREA).then_some(given)
    }
}

/// Where the words of an upright text start and end from side to side: its box may be much wider.
fn worded(placed: &Placed<'_>, bounds: Bounds) -> Bounds {
    let lines = placed.words.as_ref().filter(|_| placed.layer.kind == Kind::Text && placed.layer.rotation == 0.0).map(|words| &words.lines);
    let widest = lines.into_iter().flatten().filter(|line| line.width > 0.0).map(|line| (line.left, line.left + line.width));
    let [left, top, _, bottom] = bounds;
    widest.reduce(|one, other| (one.0.min(other.0), one.1.max(other.1))).map_or(bounds, |(start, end)| [left + start, top, left + end, bottom])
}

/// Whether a layer can be wider without looking wrong: what is in it goes along.
fn gives(layer: &Layer) -> bool {
    match layer.kind {
        Kind::Shape => layer.geometry.is_none() || layer.geometry.as_ref().and_then(|shape| shape.get("preset")).is_some_and(|name| name == "rect"),
        Kind::Image => layer.geometry.is_none(),
        Kind::Frame => layer.layout.is_some() || layer.layers.is_empty(),
        Kind::Text | Kind::Group | Kind::Code => false,
    }
}

fn has_words(placed: &Placed<'_>) -> bool {
    placed.words.is_some() || placed.layers.iter().any(has_words)
}

fn oval(layer: &Layer) -> bool {
    layer.kind == Kind::Shape && layer.geometry.as_ref().is_some_and(|g| g["preset"] == "ellipse")
}

fn painted(layer: &Layer) -> bool {
    layer.fill.as_ref().is_some_and(|fill| fill["none"] != true && fill.pointer("/color/alpha").and_then(Value::as_f64) != Some(0.0))
}

fn items<'a, 'b>(layers: &'b [Placed<'a>], from: Size) -> Vec<Item<'a, 'b>> {
    let spot = kition_design_scene::Spot::default();
    let shown = layers.iter().filter(|placed| !placed.layer.hidden);
    shown
        .map(|placed| {
            let bounds = spot.of(placed).bounds(placed.size);
            let covers = |from: f64, to: f64, side: f64| (to.min(side) - from.max(0.0)) / side >= by::ACROSS;
            let level = placed.layer.rotation.rem_euclid(90.0) == 0.0 && placed.layer.kind != Kind::Text;
            let across = [level && covers(bounds[0], bounds[2], from.width), level && covers(bounds[1], bounds[3], from.height)];
            // A disc or a ring is a figure and stays round, also when it is as wide as the page. One of color that
            // goes from side to side and is cut off by opposite edges is the ground, and goes as far on the new page.
            let round = oval(placed.layer) && (placed.size.width / placed.size.height - 1.0).abs() <= by::SAME;
            let beyond = (bounds[0] < -0.5 && bounds[2] > from.width + 0.5) || (bounds[1] < -0.5 && bounds[3] > from.height + 0.5);
            let across = if round && !(across[0] && beyond && painted(placed.layer)) { [false; 2] } else { across };
            let margins = [bounds[0], from.width - bounds[2]];
            let between = placed.layer.rotation.rem_euclid(180.0) == 0.0
                && gives(placed.layer)
                && margins[0] > 0.0
                && margins[1] > 0.0
                && (margins[0] - margins[1]).abs() <= from.width * by::SAME_MARGIN
                && wide(bounds) >= from.width * by::BETWEEN_MARGINS;
            let across = [across[0] || between, across[1]];
            Item { placed, position: placed.position, bounds: worded(placed, bounds), across, between }
        })
        .collect()
}

/// A layer and all in it `scale` times as large, its top left corner at `position`.
fn scaled(plan: &mut Plan, placed: &Placed<'_>, position: Point, scale: f64) {
    let size = Size { width: placed.size.width * scale, height: placed.size.height * scale };
    plan.insert(placed.layer.id.clone(), To { position, size, scale });
    for inner in &placed.layers {
        scaled(plan, inner, Point { x: inner.position.x * scale, y: inner.position.y * scale }, scale);
    }
}

/// Moves everything along `axis`, each coordinate where `to` says: what fills the page and what `stretches` with
/// both its ends, the rest as it is.
fn moved(items: &mut [Item<'_, '_>], axis: Axis, stretches: &dyn Fn(usize) -> bool, to: &dyn Fn(f64) -> f64) {
    for (at, item) in items.iter_mut().enumerate() {
        let (start, end) = axis.span(item.bounds);
        if item.is_whole() || stretches(at) {
            item.bounds = axis.with(item.bounds, (to(start), to(end)));
            continue;
        }
        let middle = (start + end) / 2.0;
        let by = to(middle) - middle;
        item.bounds = axis.with(item.bounds, (start + by, end + by));
        match axis {
            Axis::Across => item.position.x += by,
            Axis::Down => item.position.y += by,
        }
    }
}

/// Closes the room that layers left out had from top to bottom; answers how large the page is then.
fn closed(items: &mut [Item<'_, '_>], layers: &[Placed<'_>], left_out: &BTreeSet<ObjectId>, from: Size) -> Size {
    let middle = |placed: &Placed<'_>| placed.position.y + placed.size.height / 2.0;
    let gone: Vec<f64> = layers.iter().filter(|placed| left_out.contains(&placed.layer.id)).map(middle).collect();
    let mut taken: Vec<(f64, f64)> = items.iter().filter(|item| !item.is_whole()).map(|item| Axis::Down.span(item.bounds)).collect();
    if gone.is_empty() || taken.is_empty() {
        return from;
    }
    taken.sort_by(|one, other| one.0.total_cmp(&other.0));
    // Where nothing lies, from the top of the page to its foot.
    let (mut runs, mut end) = (Vec::new(), 0.0);
    for (start, last) in taken {
        if start > end {
            runs.push((end, start));
        }
        end = last.max(end);
    }
    if end < from.height {
        runs.push((end, from.height));
    }
    let was_there = |(start, end): (f64, f64)| gone.iter().any(|middle| (start..=end).contains(middle));
    // No more room stays there than is between the others, and at the foot no more than at the top.
    let long = |run: &(f64, f64)| run.1 - run.0;
    let others = || runs.iter().filter(|run| !was_there(**run));
    let top = others().find(|run| run.0 <= 0.0).map(long);
    let most = others().filter(|run| run.0 > 0.0 && run.1 < from.height).map(long).reduce(f64::max).or(top).unwrap_or(from.height * by::MARGIN);
    let kept = |run: &(f64, f64)| if run.0 <= 0.0 || run.1 >= from.height { top.unwrap_or(most) } else { most };
    let closing: Vec<((f64, f64), f64)> = runs.iter().filter(|run| was_there(**run)).map(|run| (*run, (long(run) - kept(run)).max(0.0))).collect();
    let to = |at: f64| closing.iter().fold(at, |now, ((start, end), by)| now - by * ((at - start) / (end - start)).clamp(0.0, 1.0));
    moved(items, Axis::Down, &|_| false, &to);
    Size { width: from.width, height: to(from.height) }
}

/// Makes areas that go across the page thicker or thinner, so that its proportions are nearer to those of `to`;
/// answers how large it is then.
fn given_way(items: &mut [Item<'_, '_>], from: Size, to: Size) -> Size {
    let touch = from.width.min(from.height) * by::TOUCH;
    let mut from = from;
    for axis in [Axis::Down, Axis::Across] {
        let side = axis.of([from.width, from.height]);
        let wanted = axis.of([from.height * to.width / to.height, from.width * to.height / to.width]) - side;
        let clear = |at: usize, item: &Item<'_, '_>| {
            let (start, end) = axis.span(item.bounds);
            let beside = |other: &Item<'_, '_>| {
                let (first, last) = axis.span(other.bounds);
                other.is_whole() || first >= end - touch || last <= start + touch
            };
            start >= -0.5 && end <= side + 0.5 && items.iter().enumerate().all(|(own, other)| own == at || beside(other))
        };
        let areas: Vec<(usize, (f64, f64), [f64; 2])> = items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| Some((at, axis.span(item.bounds), item.gives_along(axis, side).filter(|_| clear(at, item))?)))
            .collect();
        let thick: f64 = areas.iter().map(|(_, (start, end), _)| end - start).sum();
        if thick <= 0.0 {
            continue;
        }
        let grows = 1.0 + wanted / thick;
        let to = |at: f64| {
            areas.iter().fold(at, |now, (_, (start, end), [least, most])| {
                let long = end - start;
                now + long * (grows.clamp(*least, *most) - 1.0) * ((at - start) / long).clamp(0.0, 1.0)
            })
        };
        moved(items, axis, &|own| areas.iter().any(|(at, ..)| *at == own), &to);
        match axis {
            Axis::Across => from.width = to(side),
            Axis::Down => from.height = to(side),
        }
    }
    from
}

/// Arranges layers that lay in `from` in `to`; answers whether somebody should look at it.
fn arrange(plan: &mut Plan, layers: &[Placed<'_>], left_out: &BTreeSet<ObjectId>, from: Size, to: Size) -> bool {
    let mut all = items(layers, from);
    let page = closed(&mut all, layers, left_out, from);
    let even = (to.width / page.width).min(to.height / page.height);
    let same = ((to.width / to.height) / (page.width / page.height) - 1.0).abs() <= by::SAME;
    if same && page == from {
        for placed in layers {
            scaled(plan, placed, Point { x: placed.position.x * even, y: placed.position.y * even }, even);
        }
        return false;
    }
    // Hidden layers go along, so that showing one puts it about where it was.
    let area = |from: Size| ((to.width * to.height) / (from.width * from.height)).sqrt();
    for placed in layers.iter().filter(|placed| placed.layer.hidden) {
        let position = Point { x: placed.position.x * to.width / from.width, y: placed.position.y * to.height / from.height };
        scaled(plan, placed, position, area(from));
    }
    let from = if same { page } else { given_way(&mut all, page, to) };
    let area = area(from);
    let (whole, free): (Vec<_>, Vec<_>) = all.into_iter().partition(Item::is_whole);
    let mut review = false;
    for item in &whole {
        review |= stretch(plan, item, left_out, from, to, area);
    }
    review | blocks(plan, &free, from, to, area)
}

/// A layer that is as large as the page is as large as the new one.
fn stretch(plan: &mut Plan, item: &Item<'_, '_>, left_out: &BTreeSet<ObjectId>, from: Size, to: Size, area: f64) -> bool {
    let (placed, bounds) = (item.placed, item.bounds);
    // As far over the edge, or within it, as it was.
    let position = Point { x: bounds[0] * area, y: bounds[1] * area };
    let size = Size { width: to.width - (from.width - wide(bounds)) * area, height: to.height - (from.height - high(bounds)) * area };
    let layer = placed.layer;
    if layer.layout.is_none() {
        plan.insert(layer.id.clone(), To { position, size, scale: area });
        return if placed.layers.is_empty() { false } else { arrange(plan, &placed.layers, left_out, placed.size, size) };
    }
    // Its rows and columns find their places themselves, as large as there is room for.
    let mut scale = area;
    for _ in 0..by::TRIES {
        if fits(placed, size, scale) {
            break;
        }
        scale *= by::STEP;
    }
    for inner in &placed.layers {
        scaled(plan, inner, Point { x: inner.position.x * scale, y: inner.position.y * scale }, scale);
    }
    plan.insert(layer.id.clone(), To { position, size, scale });
    scale < area * 0.75
}

/// A copy of a layer and all in it, `scale` times as large.
fn enlarged(layer: &Layer, scale: f64) -> Layer {
    let mut copy = layer.clone();
    copy.size = Size { width: layer.size.width * scale, height: layer.size.height * scale };
    if let Some(layout) = &mut copy.layout {
        layout.gap *= scale;
        layout.padding = layout.padding.map(|side| side * scale);
    }
    if let Some(words) = &mut copy.words {
        words.look.size *= scale;
        words.ranges.iter_mut().for_each(|range| range.look.size *= scale);
    }
    copy.layers = layer.layers.iter().map(|inner| enlarged(inner, scale)).collect();
    copy
}

/// How far what is in a frame that lays out its layers goes beyond it at this size.
fn beyond(layer: &Layer, size: Size, scale: f64) -> f64 {
    let mut frame = enlarged(layer, scale);
    frame.position = Point::default();
    frame.size = size;
    frame.sizing = Default::default();
    let page = Page { id: layer.id.clone(), name: String::new(), size, fill: None, source: None, own: Map::new(), layers: vec![frame] };
    fn deep(placed: &Placed<'_>) -> f64 {
        let words = placed.words.as_ref().map_or(0.0, |words| if words.cut { f64::INFINITY } else { words.height - placed.size.height });
        let padding = placed.layer.layout.as_ref().map(|layout| layout.padding);
        let over = |inner: &Placed<'_>| {
            let Some([left, top, right, bottom]) = padding else { return 0.0 };
            let (at, size, room) = (inner.position, inner.size, placed.size);
            let ends = (at.x + size.width - (room.width - right)).max(at.y + size.height - (room.height - bottom));
            ends.max(left - at.x).max(top - at.y)
        };
        placed.layers.iter().filter(|inner| !inner.layer.hidden).fold(words, |most, inner| most.max(over(inner)).max(deep(inner)))
    }
    sheet(&page).layers.first().map_or(0.0, deep)
}

/// Whether everything in a frame that lays out its layers stays in it at this size, as far as it did before.
fn fits(placed: &Placed<'_>, size: Size, scale: f64) -> bool {
    let before = beyond(placed.layer, placed.size, 1.0).max(0.0);
    beyond(placed.layer, size, scale) <= before * scale + 0.5
}

/// Where something `long` starts on a side of the new page that is `room` long. It went from `start` to `end`
/// on one that was `side` long, and what was beside it is `scale` times as wide now. `leads`: its words start
/// at its start, so it belongs there when it is near to both ends.
fn start_of((start, end): (f64, f64), side: f64, long: f64, room: f64, scale: f64, leads: bool) -> f64 {
    let (before, after) = (start, side - end);
    let near = |distance: f64| distance >= 0.0 && distance <= side * by::AT_EDGE;
    if leads && near(before) {
        before * scale
    } else if (before - after).abs() <= side * by::SAME_MARGIN {
        (room - long) / 2.0
    } else if near(before) && before <= after {
        before * scale
    } else if near(after) {
        room - long - after * scale
    } else {
        share(start, end, side) * (room - long)
    }
}

/// How much of the room beside it lies before it: 0 at the start, 1 at the end, a half in the middle.
fn share(start: f64, end: f64, side: f64) -> f64 {
    let (before, after) = (start.max(0.0), (side - end).max(0.0));
    if before + after < 1e-6 { 0.5 } else { before / (before + after) }
}

/// Where something starts that an edge cuts off: it went from `start` to beyond the end of a side that was
/// `side` long, and is `scale` times as large on one that is `room` long. It is cut off again, by no more than
/// it was.
fn cut_off((start, end): (f64, f64), side: f64, room: f64, scale: f64) -> f64 {
    let (long, over) = ((end - start) * scale, (end - side) * scale);
    (start / side * room).max(room - long + over * by::CUT).min(room - long + over)
}

struct Block {
    items: Vec<usize>,
    bounds: Bounds,
    /// All of it goes from side to side, or from top to bottom, and is as long as there is room.
    across: [bool; 2],
    /// What others keep clear of: `bounds`, and each layer in it that goes further across the page than those.
    parts: Vec<(Bounds, [bool; 2])>,
    /// Its words start at its left side.
    leads: bool,
    /// It is one picture between the margins, which is whole when it keeps its proportions.
    is_picture: bool,
}

/// Which of two that do not lie on each other comes first, and along what: whether `one` does.
fn in_order(one: Bounds, other: Bounds) -> (Axis, bool) {
    if one[3] <= other[1] + 0.5 {
        (Axis::Down, true)
    } else if other[3] <= one[1] + 0.5 {
        (Axis::Down, false)
    } else {
        (Axis::Across, one[0] < other[0])
    }
}

/// Parts of two blocks that did not lie on each other, by the number of the block and of the part.
#[derive(Clone, Copy)]
struct Pair {
    first: (usize, usize),
    second: (usize, usize),
    axis: Axis,
    /// How much room stays between them, at least.
    room: f64,
}

/// From side to side, or up and down.
#[derive(Clone, Copy)]
enum Axis {
    Across,
    Down,
}

impl Axis {
    const BOTH: [Self; 2] = [Self::Across, Self::Down];

    fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }

    /// The one of two values that is of this axis.
    fn of<T>(self, [across, down]: [T; 2]) -> T {
        match self {
            Self::Across => across,
            Self::Down => down,
        }
    }

    /// Where `bounds` start and end.
    fn span(self, [left, top, right, bottom]: Bounds) -> (f64, f64) {
        self.of([(left, right), (top, bottom)])
    }

    /// `bounds` that start and end elsewhere.
    fn with(self, [left, top, right, bottom]: Bounds, (start, end): (f64, f64)) -> Bounds {
        self.of([[start, top, end, bottom], [left, start, right, end]])
    }
}

/// A circle cut by the page edge can have a title in an empty corner of
/// its box. Only bind the title to it when it reaches the paint.
fn beside_oval(art: &Item<'_, '_>, text: &Item<'_, '_>, from: Size, touch: f64) -> bool {
    let layer = art.placed.layer;
    if text.placed.layer.kind != Kind::Text || text.placed.layer.rotation != 0.0 || !oval(layer) || layer.rotation != 0.0 || layer.stroke.is_some() {
        return false;
    }
    // One that goes across the page does not keep its shape.
    if art.across != [false; 2] {
        return false;
    }
    let [left, top, right, bottom] = art.bounds;
    if left >= 0.0 && top >= 0.0 && right <= from.width && bottom <= from.height {
        return false;
    }
    clear_of_oval(art.bounds, text.bounds, touch)
}

fn clear_of_oval([left, top, right, bottom]: Bounds, [l, t, r, b]: Bounds, touch: f64) -> bool {
    let distance = |start: f64, end: f64, low: f64, high: f64| {
        let centre = (start + end) / 2.0;
        ((low - centre).max(centre - high) - touch).max(0.0) / ((end - start) / 2.0).max(1e-6)
    };
    distance(left, right, l, r).hypot(distance(top, bottom, t, b)) > 1.0
}

/// Puts layers together that belong together.
fn together(items: &[Item<'_, '_>], from: Size, corners: &mut Vec<(usize, usize)>) -> Vec<Block> {
    let touch = from.width.min(from.height) * by::TOUCH;
    let letters = |item: &Item<'_, '_>| item.placed.layer.words.as_ref().map(|words| words.look.size);
    let mut belongs = |a: usize, b: usize| {
        let (Some(one), Some(other)) = (items.get(a), items.get(b)) else { return false };
        // Beside a band is not on it; two that go the same way lie on each other like lines.
        let bands = one.is_band() || other.is_band();
        let same_way = one.is_band() && other.is_band() && one.across == other.across;
        if overlap(one.bounds, other.bounds, if bands && !same_way { -touch } else { touch }) {
            if beside_oval(one, other, from, touch) {
                corners.push((a, b));
            } else if beside_oval(other, one, from, touch) {
                corners.push((b, a));
            } else {
                return true;
            }
            return false;
        }
        let (Some(size), Some(next)) = (letters(one), letters(other)) else { return false };
        let shared = one.bounds[2].min(other.bounds[2]) - one.bounds[0].max(other.bounds[0]);
        let gap = (other.bounds[1] - one.bounds[3]).max(one.bounds[1] - other.bounds[3]);
        shared > 0.5 * wide(one.bounds).min(wide(other.bounds)) && gap < size.min(next) * by::LINES
    };
    let mut blocks: Vec<Vec<usize>> = Vec::new();
    for at in 0..items.len() {
        let (near, mut far): (Vec<_>, Vec<_>) = blocks.into_iter().partition(|block| block.iter().any(|other| belongs(at, *other)));
        let mut own: Vec<usize> = near.into_iter().flatten().collect();
        own.push(at);
        own.sort_unstable();
        far.push(own);
        blocks = far;
    }
    let block = |own: Vec<usize>| {
        let members = || own.iter().filter_map(|at| items.get(*at));
        // What goes across the page says nothing of where the others lie from side to side.
        let mut bounds = members().map(|item| item.bounds).reduce(joined)?;
        for axis in Axis::BOTH {
            let narrow = members().filter(|item| !axis.of(item.across)).map(|item| item.bounds).reduce(joined);
            if let Some(narrow) = narrow {
                bounds = axis.with(bounds, axis.span(narrow));
            }
        }
        let across = Axis::BOTH.map(|axis| members().all(|item| axis.of(item.across)));
        let starts = |item: &Item<'_, '_>| {
            let words = item.placed.layer.words.as_ref().filter(|_| item.placed.layer.kind == Kind::Text);
            words.is_some_and(|words| !matches!(words.align.as_str(), "center" | "right"))
                && item.bounds[0] <= bounds[0] + from.width * by::SAME_MARGIN
        };
        let leads = members().any(starts);
        let is_picture = own.len() == 1 && members().all(|item| item.between && item.placed.layer.kind == Kind::Image);
        let further = members().filter(|item| item.across != across).filter(|item| item.across != [false; 2]);
        let parts = std::iter::once((bounds, across)).chain(further.map(|item| (item.bounds, item.across))).collect();
        Some(Block { items: own, bounds, across, parts, leads, is_picture })
    };
    let mut blocks: Vec<Block> = blocks.into_iter().filter_map(block).collect();
    blocks.sort_by(|one, other| one.bounds[1].total_cmp(&other.bounds[1]).then(one.bounds[0].total_cmp(&other.bounds[0])));
    blocks
}

/// Arranges the layers that do not fill the page.
fn blocks(plan: &mut Plan, items: &[Item<'_, '_>], from: Size, to: Size, area: f64) -> bool {
    let mut corners = Vec::new();
    let blocks = together(items, from, &mut corners);
    if blocks.is_empty() {
        return false;
    }
    let readable: Vec<f64> = blocks.iter().map(|block| read_at(block, items, from, to).min(area * by::LARGER)).collect();
    // Pictures are whole where there is room for that, and lose something above and below where there is not.
    let ways: &[bool] = if blocks.iter().any(|block| block.is_picture) { &[true, false] } else { &[false] };
    for least in [readable, vec![0.0; blocks.len()]] {
        let mut most = area;
        for _ in 0..by::TRIES {
            if let Some(places) = ways.iter().find_map(|whole| placed(&blocks, items, from, to, (most, least.as_slice()), *whole)) {
                // An originally overlapping pair of boxes has no ordering constraint.
                // Check the actual ellipse again before accepting its new position.
                if !corners.is_empty() {
                    let mut boxes = vec![[0.0; 4]; items.len()];
                    for (block, (at, scale)) in blocks.iter().zip(&places) {
                        for &index in &block.items {
                            let (Some(item), Some(target)) = (items.get(index), boxes.get_mut(index)) else { continue };
                            for axis in Axis::BOTH {
                                let (start, end) = axis.span(item.bounds);
                                let offset = axis.span(*at).0 - axis.span(block.bounds).0 * scale;
                                *target = axis.with(*target, (offset + start * scale, offset + end * scale));
                            }
                        }
                    }
                    let clear = |&(art, text): &(usize, usize)| boxes.get(art).zip(boxes.get(text)).is_some_and(|(a, t)| clear_of_oval(*a, *t, 0.5));
                    if !corners.iter().all(clear) {
                        most *= by::STEP;
                        continue;
                    }
                }
                for (block, (bounds, scale)) in blocks.iter().zip(places) {
                    for item in block.items.iter().filter_map(|at| items.get(*at)) {
                        put(plan, item, (block.bounds, bounds), scale, most, (from, to));
                    }
                }
                return !corners.is_empty() || most < area * 0.75;
            }
            most *= by::STEP;
        }
    }
    // As it was, as large as it can be, in the middle.
    let even = (to.width / from.width).min(to.height / from.height);
    let (x, y) = ((to.width - from.width * even) / 2.0, (to.height - from.height * even) / 2.0);
    for item in items {
        put(plan, item, ([0.0, 0.0, from.width, from.height], [x, y, to.width - x, to.height - y]), even, even, (from, to));
    }
    true
}

/// How large a block has to be for its words to be read on a phone, when they could be read there before.
fn read_at(block: &Block, items: &[Item<'_, '_>], from: Size, to: Size) -> f64 {
    let least = block.items.iter().filter_map(|at| items.get(*at)).map(|item| letters(item.placed, &Plan::new())).fold(f64::INFINITY, f64::min);
    let read = |width: f64| by::LEAST_TEXT * width / by::PHONE;
    // A little more, for what rounding takes away.
    if least.is_finite() && least >= read(from.width) { read(to.width) / least * 1.0005 } else { 0.0 }
}

/// Puts one layer of a block where the block went. The margins of the page are `margins` times as wide.
fn put(plan: &mut Plan, item: &Item<'_, '_>, (was, is): (Bounds, Bounds), scale: f64, margins: f64, (from, to): (Size, Size)) {
    let (at, layer) = (item.position, item.placed.layer);
    let position = Point { x: is[0] + (at.x - was[0]) * scale, y: is[1] + (at.y - was[1]) * scale };
    scaled(plan, item.placed, position, scale);
    if let Some(own) = plan.get_mut(&layer.id).filter(|_| item.across != [false; 2]) {
        let mut bounds = item.bounds;
        for axis in Axis::BOTH {
            let (start, end) = axis.span(item.bounds);
            let (side, room) = (axis.of([from.width, from.height]), axis.of([to.width, to.height]));
            let edges = (start * margins, room - (side - end) * margins);
            let first = axis.span(is).0 - axis.span(was).0 * scale;
            let (mut start_at, mut end_at) = (first + start * scale, first + end * scale);
            // An area that reached the edge reaches it still.
            let reaches = item.is_band() && matches!(layer.kind, Kind::Image | Kind::Shape) && gives(layer);
            if axis.of(item.across) || (reaches && start <= 0.5) {
                start_at = edges.0;
            }
            if axis.of(item.across) || (reaches && end >= side - 0.5) {
                end_at = edges.1;
            }
            bounds = axis.with(bounds, (start_at, end_at));
        }
        // A turned one lies about the same middle with its sides changed over.
        let turned = layer.rotation.rem_euclid(180.0) == 90.0;
        let size = if turned { Size { width: high(bounds), height: wide(bounds) } } else { Size { width: wide(bounds), height: high(bounds) } };
        own.position = Point { x: (bounds[0] + bounds[2] - size.width) / 2.0, y: (bounds[1] + bounds[3] - size.height) / 2.0 };
        own.size = size;
    }
    let words = item.placed.layer.words.as_ref().filter(|_| item.placed.layer.rotation == 0.0);
    if let (Some(words), Some(own)) = (words, plan.get_mut(&item.placed.layer.id)) {
        let room = (at.x.max(0.0) * margins, to.width - (from.width - at.x - item.placed.size.width).max(0.0) * margins);
        let needed = (is[0] + (item.bounds[0] - was[0]) * scale - 0.5, is[0] + (item.bounds[2] - was[0]) * scale + 0.5);
        let (start, end) = narrowed(&words.align, (own.position.x, own.position.x + own.size.width), needed, room);
        (own.position.x, own.size.width) = (start, end - start);
    }
}

/// The box of a text, from `start` to `end`, brought into `room` without another place for its words, which
/// lie at `needed`.
fn narrowed(align: &str, (start, end): (f64, f64), needed: (f64, f64), room: (f64, f64)) -> (f64, f64) {
    match align {
        "center" => {
            let middle = (start + end) / 2.0;
            let half = ((end - start) / 2.0).min(middle - room.0).min(room.1 - middle).max(middle - needed.0).max(needed.1 - middle);
            (middle - half, middle + half)
        }
        "right" => (start.max(room.0.min(needed.0)), end),
        _ => (start, end.min(room.1.max(needed.1))),
    }
}

/// Where each block goes when it is `scale` times as large, or as `readable` says when that is more; smaller than it is to be when it would not fit alone; none when they do not all find
/// room. `whole`: pictures between the margins keep their proportions.
fn placed(
    blocks: &[Block],
    items: &[Item<'_, '_>],
    from: Size,
    to: Size,
    (scale, readable): (f64, &[f64]),
    whole: bool,
) -> Option<Vec<(Bounds, f64)>> {
    let margin = to.width.min(to.height) * by::MARGIN;
    // One that had room to the edge keeps some; one that lay over it does not have to.
    let edge = |room: f64| if room > 0.5 { margin.min(room * scale) } else { 0.0 };
    let mut places: Vec<(Bounds, f64)> = Vec::with_capacity(blocks.len());
    for (block, readable) in blocks.iter().zip(readable) {
        let was = block.bounds;
        let least = [edge(was[0]), edge(was[1])];
        let most = [to.width - edge(from.width - was[2]), to.height - edge(from.height - was[3])];
        let across = |axis: Axis| {
            let (start, end) = axis.span(was);
            axis.of([to.width, to.height]) - (axis.of([from.width, from.height]) - (end - start)) * scale
        };
        let own = if block.is_picture && whole { across(Axis::Across) / wide(was) } else { scale.max(*readable) };
        let is_cut = was[3] > from.height + 0.5;
        let own = if block.across[1] || (is_cut && block.is_picture) { own } else { own.min((most[1] - least[1]) / high(was).max(1e-6)) };
        let own = if block.across[0] { own } else { own.min((most[0] - least[0]) / wide(was).max(1e-6)) };
        let own = block.items.iter().filter_map(|at| items.get(*at)).fold(own, |own, item| roomy(item, from, to, own, scale));
        let long = |axis: Axis| if axis.of(block.across) { across(axis) } else { axis.of([wide(was), high(was)]) * own };
        let start = |axis: Axis| {
            let (first, last) = axis.span(was);
            let (side, room) = (axis.of([from.width, from.height]), axis.of([to.width, to.height]));
            let (least, most, long) = (axis.of(least), axis.of(most), long(axis));
            match (first < -0.5, last > side + 0.5) {
                _ if axis.of(block.across) => first * scale,
                // By as much of the difference on either side as it went beyond that edge.
                (true, true) => first / (first + side - last) * (room - long),
                (false, true) => cut_off((first, last), side, room, own),
                (true, false) => room - long - cut_off((side - last, side - first), side, room, own),
                (false, false) => {
                    let leads = block.leads && matches!(axis, Axis::Across);
                    start_of((first, last), side, long, room, scale, leads).clamp(least, (most - long).max(least))
                }
            }
        };
        let (x, y) = (start(Axis::Across), start(Axis::Down));
        places.push(([x, y, x + long(Axis::Across), y + long(Axis::Down)], own));
    }
    let mut pairs: Vec<Pair> = Vec::new();
    let every =
        || blocks.iter().enumerate().flat_map(|(at, block)| block.parts.iter().enumerate().map(move |(part, (bounds, _))| ((at, part), *bounds)));
    for (own, bounds) in every() {
        for (other, others) in every().take_while(|(other, _)| other.0 < own.0).filter(|(_, others)| !overlap(bounds, *others, 0.0)) {
            let (axis, is_first) = in_order(others, bounds);
            let (before, after) = if is_first { (others, bounds) } else { (bounds, others) };
            let room = (axis.span(after).0 - axis.span(before).1).max(0.0) * scale * by::APART;
            let (first, second) = if is_first { (other, own) } else { (own, other) };
            pairs.push(Pair { first, second, axis, room });
        }
    }
    let part_at = |places: &[(Bounds, f64)], (at, part): (usize, usize)| {
        let (block, (place, own)) = (blocks.get(at)?, places.get(at)?);
        let (bounds, across) = block.parts.get(part)?;
        let mut is = *place;
        for axis in Axis::BOTH {
            let (start, end) = axis.span(*bounds);
            let origin = axis.span(*place).0 - axis.span(block.bounds).0 * own;
            let far = axis.of([to.width, to.height]) - (axis.of([from.width, from.height]) - end) * scale;
            is = axis.with(is, if axis.of(*across) { (start * scale, far) } else { (origin + start * own, origin + end * own) });
        }
        Some(is)
    };
    // How far the second one lies in the first, or in the room after it.
    let lies_in = |places: &[(Bounds, f64)], pair: &Pair, slack: f64| {
        let (first, second) = (part_at(places, pair.first)?, part_at(places, pair.second)?);
        let (start, end) = pair.axis.span(first);
        overlap(second, pair.axis.with(first, (start, end + pair.room)), slack).then_some(end + pair.room - pair.axis.span(second).0)
    };
    let shift = |places: &mut [(Bounds, f64)], at: usize, axis: Axis, by: f64| {
        if let Some((bounds, _)) = places.get_mut(at) {
            let (start, end) = axis.span(*bounds);
            *bounds = axis.with(*bounds, (start + by, end + by));
        }
    };
    for _ in 0..by::PASSES {
        for pair in &pairs {
            if let Some(by) = lies_in(&places, pair, 0.0) {
                shift(&mut places, pair.second.0, pair.axis, by);
            }
        }
    }
    // What was pushed over the edge goes back: across the page with all the others, which stay in line; down the
    // page alone, and those above it as far as they have to.
    for axis in Axis::BOTH {
        let (was_side, side) = (axis.of([from.width, from.height]), axis.of([to.width, to.height]));
        let over = |(place, block): (&(Bounds, f64), &Block)| {
            let after = was_side - axis.span(block.bounds).1;
            // One at the edge keeps its distance to it.
            let keeps = if after <= was_side * by::AT_EDGE { after.max(0.0) * scale } else { margin };
            if after < -0.5 { 0.0 } else { (axis.span(place.0).1 - (side - keeps)).max(0.0) }
        };
        let mut back: Vec<f64> = places.iter().zip(blocks).map(over).collect();
        let most = back.iter().copied().fold(0.0, f64::max);
        if most <= 0.5 {
            continue;
        }
        if matches!(axis, Axis::Across) {
            back.fill(most);
        }
        for (at, by) in back.into_iter().enumerate() {
            shift(&mut places, at, axis, -by);
        }
        for _ in 0..by::PASSES {
            for pair in pairs.iter().rev().filter(|pair| matches!((axis, pair.axis), (Axis::Down, Axis::Down))) {
                if let Some(by) = lies_in(&places, pair, 0.0) {
                    shift(&mut places, pair.first.0, axis, -by);
                }
            }
        }
    }
    let inside = |(place, block): (&(Bounds, f64), &Block)| {
        let was = block.bounds;
        let (is, own) = place;
        // Let the backdrop bleed, without cutting off a figure on it that
        // used to be entirely visible. Try a smaller scale if it would.
        let visible = |item: &Item<'_, '_>| {
            Axis::BOTH.into_iter().all(|axis| {
                let (side, room) = (axis.of([from.width, from.height]), axis.of([to.width, to.height]));
                let (start, end) = axis.span(was);
                if axis.of(item.across) || (start >= 0.0 && end <= side) {
                    return true;
                }
                let (near, far) = axis.span(item.bounds);
                let offset = axis.span(*is).0 - start * own;
                (near < 0.0 || offset + near * own >= -0.5) && (far > side || offset + far * own <= room + 0.5)
            })
        };
        block.items.iter().filter_map(|at| items.get(*at)).all(visible)
            && (was[0] < 0.0 || is[0] >= edge(was[0]) - 0.5)
            && (was[1] < 0.0 || is[1] >= edge(was[1]) - 0.5)
            && (was[2] > from.width || is[2] <= to.width + 0.5)
            && (was[3] > from.height || is[3] <= to.height + 0.5)
    };
    (places.iter().zip(blocks).all(inside) && pairs.iter().all(|pair| lies_in(&places, pair, -0.5).is_none())).then_some(places)
}

/// How large what is in a card that goes across the page may be, at most `scale`, to stay in it.
fn roomy(item: &Item<'_, '_>, from: Size, to: Size, scale: f64, margins: f64) -> f64 {
    let layer = item.placed.layer;
    if !item.across[0] || layer.layout.is_none() {
        return scale;
    }
    let mut own = scale;
    for _ in 0..by::TRIES {
        let size = Size { width: to.width - (from.width - wide(item.bounds)) * margins, height: high(item.bounds) * own };
        if fits(item.placed, size, own) {
            break;
        }
        own *= by::STEP;
    }
    own
}

/// Adds the layers of the new page, each following the one it came from.
fn follow(edit: &mut Edit<'_, '_>, layers: &[Placed<'_>], holder: &ObjectId, plan: &Plan) -> Result<()> {
    for (at, placed) in layers.iter().enumerate() {
        let layer = placed.layer;
        let to = plan.get(&layer.id).copied().unwrap_or(To { position: placed.position, size: placed.size, scale: 1.0 });
        let round = |value: f64| (value * 1_000.0).round() / 1_000.0;
        let mut fields = json!({
            "kind": layer.kind.word(), "name": layer.name, "source": layer.id.as_str(),
            "position": { "x": round(to.position.x), "y": round(to.position.y) },
            "size": { "width": round(to.size.width.max(0.0)), "height": round(to.size.height.max(0.0)) },
        });
        if let Some(fields) = fields.as_object_mut() {
            if to.scale != 1.0 {
                fields.insert("sourceScale".into(), json!((to.scale * 1e6).round() / 1e6));
            }
            if layer.hidden {
                fields.insert("hidden".into(), json!(true));
            }
            for field in ["locked", "ignoredChecks"] {
                if let Some(own) = layer.own.get(field) {
                    fields.insert(field.to_owned(), own.clone());
                }
            }
        }
        let id = edit.add(holder, "layers", types::LAYER, fields, Some(at))?;
        follow(edit, &placed.layers, &id, plan)?;
    }
    Ok(())
}

/// The smallest letters of a layer and all in it, at the size `plan` gives them.
fn letters(placed: &Placed<'_>, plan: &Plan) -> f64 {
    let mut least = f64::INFINITY;
    placed.each(kition_design_scene::Spot::default(), &mut |placed, _| {
        if let Some(words) = placed.layer.words.as_ref().filter(|words| !words.text.trim().is_empty()) {
            let scale = plan.get(&placed.layer.id).map_or(1.0, |to| to.scale);
            least = least.min(larger("fontSize", json!(words.look.size), scale).as_f64().unwrap_or(0.0));
        }
    });
    least
}

/// The smallest letters of the page as they are seen on a phone, in its points.
fn smallest(layers: &[Placed<'_>], plan: &Plan, to: Size) -> f64 {
    layers.iter().filter(|placed| !placed.layer.hidden).map(|placed| letters(placed, plan)).fold(f64::INFINITY, f64::min) * by::PHONE / to.width
}

/// Hides the layers that `ids` does not name: a layer goes along with what holds it and with what it holds.
/// Answers those that are hidden now, and takes the ids it finds out of `missing`.
fn leave_out(layers: &mut [Layer], ids: &[ObjectId], missing: &mut BTreeSet<ObjectId>, left_out: &mut BTreeSet<ObjectId>) {
    fn names(layer: &Layer, ids: &[ObjectId]) -> bool {
        ids.contains(&layer.id) || layer.layers.iter().any(|inner| names(inner, ids))
    }
    fn found(layer: &Layer, missing: &mut BTreeSet<ObjectId>) {
        missing.remove(&layer.id);
        layer.layers.iter().for_each(|inner| found(inner, missing));
    }
    for layer in layers {
        if ids.contains(&layer.id) {
            found(layer, missing);
        } else if names(layer, ids) {
            leave_out(&mut layer.layers, ids, missing, left_out);
        } else if !layer.hidden {
            layer.hidden = true;
            left_out.insert(layer.id.clone());
        }
    }
}

pub fn adapt(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let page = edit.page(&given.id("id")?)?;
    let mut source = edit.page(&first_of(page).clone())?.clone();
    let (width, height) = size(&given)?.ok_or_else(|| invalid("`width` and `height` are required"))?;
    let to = Size { width, height };
    edit.room_for_a_page()?;
    let mut left_out = BTreeSet::new();
    if given.given("ids").is_some() {
        let ids = given.ids("ids")?;
        let mut missing: BTreeSet<ObjectId> = ids.iter().cloned().collect();
        leave_out(&mut source.layers, &ids, &mut missing, &mut left_out);
        if let Some(id) = missing.first() {
            return Err(invalid(format!("`ids`: {} is not on {}, whose layers go along", named(types::LAYER, id), named(types::PAGE, &source.id))));
        }
    }
    let sheet = sheet(&source);
    edit.room(sheet.every().len())?;
    let mut plan = Plan::new();
    let proportions = (width / height) / (source.size.width / source.size.height);
    let mut review = arrange(&mut plan, &sheet.layers, &left_out, source.size, to);
    review |= pattern::fit(&mut plan, &sheet.layers, source.size.width, to.width);
    review |= !(1.0 / by::FAR..=by::FAR).contains(&proportions);
    columns::fit(&mut plan, &sheet.layers, source.size, to);
    review |= smallest(&sheet.layers, &plan, to) < by::LEAST_TEXT && smallest(&sheet.layers, &Plan::new(), source.size) >= by::LEAST_TEXT;
    let name = match given.given("name") {
        Some(_) => given.title("name")?.to_owned(),
        None => format!("{} {width} × {height}", source.name.chars().take(170).collect::<String>()),
    };
    let fields = json!({ "name": name, "size": { "width": width, "height": height }, "source": source.id.as_str() });
    let id = edit.add(&root_id(), "pages", types::PAGE, fields, None)?;
    follow(edit, &sheet.layers, &id, &plan)?;
    Ok(json!({ "id": typed(types::PAGE, &id), "needsReview": review }))
}
