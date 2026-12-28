//! `page.adapt`: the same design on a page of another size.
//!
//! The new page follows the one it came from: a layer of it holds where it lies, how large it is and how
//! much larger its letters and lines are, and nothing else. Where it lies is worked out here:
//!
//! 1. A page of the same proportions is scaled as a whole.
//! 2. What fills the page, or goes across it, goes across the new one: a background, a band, a rule.
//!    So does a picture, a shape or a card from margin to margin, between margins as much larger as it is.
//! 3. The rest is put together in blocks: layers that overlap or nearly touch, and lines of words below
//!    each other. A block is scaled as one, with the area of the page. One that was at an edge keeps its
//!    distance to it, as much larger as it is, so what was in line there still is; another keeps its share
//!    of the room on either side of it.
//! 4. A block with words that could be read on a phone is as large as they have to be to be read there still.
//! 5. Blocks that come to lie on each other, or nearly, are pushed apart, in the order they were in. When
//!    there is no room for that they get smaller, small words too in the end; when even that does not help,
//!    all of them together are scaled as they were, and the answer says that somebody should look at it.

use std::collections::BTreeMap;

use kition_kit::kdm::ObjectId;
use kition_visual_kdm::validate::larger;
use kition_visual_kdm::{Kind, Layer, Page, Point, Size, root_id, types};
use kition_visual_scene::{Placed, sheet};
use serde_json::{Map, Value, json};

use crate::Edit;
use crate::pages::{first_of, size};
use crate::params::{Params, Result, invalid, typed};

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
}

/// Where a layer lies on the new page, and how much larger it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct To {
    position: Point,
    size: Size,
    scale: f64,
}

type Plan = BTreeMap<ObjectId, To>;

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

fn holds(outer: Bounds, inner: Bounds) -> bool {
    outer[0] <= inner[0] + 1.0 && outer[1] <= inner[1] + 1.0 && outer[2] >= inner[2] - 1.0 && outer[3] >= inner[3] - 1.0
}

/// A layer that lies directly on the page.
struct Item<'a, 'b> {
    placed: &'b Placed<'a>,
    bounds: Bounds,
    /// It goes from side to side, and from top to bottom.
    across: [bool; 2],
    /// From side to side with a margin, not from edge to edge.
    between: bool,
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

fn items<'a, 'b>(layers: &'b [Placed<'a>], from: Size) -> Vec<Item<'a, 'b>> {
    let spot = kition_visual_scene::Spot::default();
    let shown = layers.iter().filter(|placed| !placed.layer.hidden);
    shown
        .map(|placed| {
            let bounds = spot.of(placed).bounds(placed.size);
            let covers = |from: f64, to: f64, side: f64| (to.min(side) - from.max(0.0)) / side >= by::ACROSS;
            let level = placed.layer.rotation.rem_euclid(90.0) == 0.0 && placed.layer.kind != Kind::Text;
            let across = [level && covers(bounds[0], bounds[2], from.width), level && covers(bounds[1], bounds[3], from.height)];
            let margins = [bounds[0], from.width - bounds[2]];
            let between = placed.layer.rotation.rem_euclid(180.0) == 0.0
                && gives(placed.layer)
                && margins[0] > 0.0
                && margins[1] > 0.0
                && (margins[0] - margins[1]).abs() <= from.width * by::SAME_MARGIN
                && wide(bounds) >= from.width * by::BETWEEN_MARGINS;
            let across = [across[0] || between, across[1]];
            Item { placed, bounds: worded(placed, bounds), across, between }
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

/// Arranges layers that lay in `from` in `to`; answers whether somebody should look at it.
fn arrange(plan: &mut Plan, layers: &[Placed<'_>], from: Size, to: Size) -> bool {
    let even = (to.width / from.width).min(to.height / from.height);
    if ((to.width / to.height) / (from.width / from.height) - 1.0).abs() <= by::SAME {
        for placed in layers {
            scaled(plan, placed, Point { x: placed.position.x * even, y: placed.position.y * even }, even);
        }
        return false;
    }
    let area = ((to.width * to.height) / (from.width * from.height)).sqrt();
    let all = items(layers, from);
    // Hidden layers go along, so that showing one puts it about where it was.
    for placed in layers.iter().filter(|placed| placed.layer.hidden) {
        scaled(plan, placed, Point { x: placed.position.x * to.width / from.width, y: placed.position.y * to.height / from.height }, area);
    }
    let mut review = false;
    let mut free: Vec<Item<'_, '_>> = Vec::new();
    let words: Vec<Bounds> = all.iter().filter(|item| has_words(item.placed)).map(|item| item.bounds).collect();
    for item in all {
        let whole = item.across == [true; 2];
        // A panel under words belongs to them, unless it is the whole page.
        let under_words = !whole && item.across != [false; 2] && words.iter().any(|words| holds(item.bounds, *words));
        if whole {
            review |= stretch(plan, item.placed, item.bounds, from, to, area);
        } else if item.across == [false; 2] || item.between || under_words || has_words(item.placed) {
            free.push(item);
        } else {
            band(plan, &item, from, to, area);
        }
    }
    review | blocks(plan, &free, from, to, area, even)
}

/// A layer that is as large as the page is as large as the new one.
fn stretch(plan: &mut Plan, placed: &Placed<'_>, bounds: Bounds, from: Size, to: Size, area: f64) -> bool {
    // As far over the edge, or within it, as it was.
    let position = Point { x: bounds[0] * area, y: bounds[1] * area };
    let size = Size { width: to.width - (from.width - wide(bounds)) * area, height: to.height - (from.height - high(bounds)) * area };
    let layer = placed.layer;
    if layer.layout.is_none() {
        plan.insert(layer.id.clone(), To { position, size, scale: area });
        return if placed.layers.is_empty() { false } else { arrange(plan, &placed.layers, placed.size, size) };
    }
    // Its rows and columns find their places themselves, as large as there is room for.
    let mut scale = area;
    for _ in 0..by::TRIES {
        if fits(layer, size, scale) {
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

/// Whether everything in a frame that lays out its layers stays in it at this size.
fn fits(layer: &Layer, size: Size, scale: f64) -> bool {
    let mut frame = enlarged(layer, scale);
    frame.position = Point::default();
    frame.size = size;
    frame.sizing = Default::default();
    let layout = frame.layout.as_ref().map(|layout| layout.padding).unwrap_or_default();
    let page = Page { id: layer.id.clone(), name: String::new(), size, fill: None, source: None, own: Map::new(), layers: vec![frame] };
    let sheet = sheet(&page);
    let [left, top, right, bottom] = layout;
    let Some(frame) = sheet.layers.first() else { return true };
    let inside = |placed: &Placed<'_>, room: Size, [left, top, right, bottom]: [f64; 4]| {
        placed.position.x >= left - 0.5
            && placed.position.y >= top - 0.5
            && placed.position.x + placed.size.width <= room.width - right + 0.5
            && placed.position.y + placed.size.height <= room.height - bottom + 0.5
    };
    fn deep(placed: &Placed<'_>, inside: &dyn Fn(&Placed<'_>, Size, [f64; 4]) -> bool) -> bool {
        let words = placed.words.as_ref().is_none_or(|words| words.height <= placed.size.height + 0.5 && !words.cut);
        let padding = placed.layer.layout.as_ref().map(|layout| layout.padding);
        let held = || placed.layers.iter().filter(|inner| !inner.layer.hidden);
        words && padding.is_none_or(|padding| held().all(|inner| inside(inner, placed.size, padding))) && held().all(|inner| deep(inner, inside))
    }
    let shown = || frame.layers.iter().filter(|placed| !placed.layer.hidden);
    shown().all(|placed| inside(placed, size, [left, top, right, bottom])) && shown().all(|placed| deep(placed, &inside))
}

/// Something without words that goes across the page: from edge to edge again, as thick as the page is large.
fn band(plan: &mut Plan, item: &Item<'_, '_>, from: Size, to: Size, area: f64) {
    let [left, top, right, bottom] = item.bounds;
    let side = |across: bool, start: f64, end: f64, from: f64, to: f64| {
        if across {
            (start * area, to - (from - (end - start)) * area)
        } else {
            let long = ((end - start) * area).min(to);
            (share(start, end, from) * (to - long), long)
        }
    };
    let (x, width) = side(item.across[0], left, right, from.width, to.width);
    let (y, height) = side(item.across[1], top, bottom, from.height, to.height);
    // A turned one lies about the same middle with its sides changed over.
    let turned = item.placed.layer.rotation.rem_euclid(180.0) == 90.0;
    let size = if turned { Size { width: height, height: width } } else { Size { width, height } };
    let position = Point { x: x + (width - size.width) / 2.0, y: y + (height - size.height) / 2.0 };
    for inner in &item.placed.layers {
        scaled(plan, inner, Point { x: inner.position.x * area, y: inner.position.y * area }, area);
    }
    plan.insert(item.placed.layer.id.clone(), To { position, size, scale: area });
}

/// Where something `long` starts on a side of the new page that is `room` long. It went from `start` to `end`
/// on one that was `side` long, and what was beside it is `scale` times as wide now.
fn start_of((start, end): (f64, f64), side: f64, long: f64, room: f64, scale: f64) -> f64 {
    let (before, after) = (start, side - end);
    let near = |distance: f64| distance >= 0.0 && distance <= side * by::AT_EDGE;
    if (before - after).abs() <= side * by::SAME_MARGIN {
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

struct Block {
    items: Vec<usize>,
    bounds: Bounds,
    /// All of it goes from side to side, and is as wide as there is room.
    is_across: bool,
}

/// From side to side, or up and down.
#[derive(Clone, Copy)]
enum Axis {
    Across,
    Down,
}

impl Axis {
    const BOTH: [Self; 2] = [Self::Across, Self::Down];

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

/// Puts layers together that belong together.
fn together(items: &[Item<'_, '_>], from: Size) -> Vec<Block> {
    let touch = from.width.min(from.height) * by::TOUCH;
    let letters = |item: &Item<'_, '_>| item.placed.layer.words.as_ref().map(|words| words.look.size);
    let belongs = |one: &Item<'_, '_>, other: &Item<'_, '_>| {
        if overlap(one.bounds, other.bounds, touch) {
            return true;
        }
        let (Some(size), Some(next)) = (letters(one), letters(other)) else { return false };
        let shared = one.bounds[2].min(other.bounds[2]) - one.bounds[0].max(other.bounds[0]);
        let gap = (other.bounds[1] - one.bounds[3]).max(one.bounds[1] - other.bounds[3]);
        shared > 0.5 * wide(one.bounds).min(wide(other.bounds)) && gap < size.min(next) * by::LINES
    };
    let mut blocks: Vec<Vec<usize>> = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let (near, mut far): (Vec<_>, Vec<_>) =
            blocks.into_iter().partition(|block| block.iter().filter_map(|other| items.get(*other)).any(|other| belongs(item, other)));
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
        let is_across = members().all(|item| item.across[0]);
        Some(Block { items: own, bounds, is_across })
    };
    let mut blocks: Vec<Block> = blocks.into_iter().filter_map(block).collect();
    blocks.sort_by(|one, other| one.bounds[1].total_cmp(&other.bounds[1]).then(one.bounds[0].total_cmp(&other.bounds[0])));
    blocks
}

/// Arranges the layers that do not fill the page.
fn blocks(plan: &mut Plan, items: &[Item<'_, '_>], from: Size, to: Size, area: f64, even: f64) -> bool {
    let blocks = together(items, from);
    if blocks.is_empty() {
        return false;
    }
    let readable: Vec<f64> = blocks.iter().map(|block| read_at(block, items, from, to).min(area * by::LARGER)).collect();
    for least in [readable, vec![0.0; blocks.len()]] {
        let mut most = area;
        for _ in 0..by::TRIES {
            if let Some(places) = placed(&blocks, items, from, to, most, &least) {
                for (block, (bounds, scale)) in blocks.iter().zip(places) {
                    for item in block.items.iter().filter_map(|at| items.get(*at)) {
                        put(plan, item, (block.bounds, bounds), scale, most, (from, to));
                    }
                }
                return most < area * 0.75;
            }
            most *= by::STEP;
        }
    }
    // As it was, as large as it can be, in the middle.
    let (x, y) = ((to.width - from.width * even) / 2.0, (to.height - from.height * even) / 2.0);
    for item in items {
        let position = item.placed.position;
        scaled(plan, item.placed, Point { x: x + position.x * even, y: y + position.y * even }, even);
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
    let at = item.placed.position;
    let position = Point { x: is[0] + (at.x - was[0]) * scale, y: is[1] + (at.y - was[1]) * scale };
    scaled(plan, item.placed, position, scale);
    let level = item.placed.layer.rotation.rem_euclid(180.0) == 0.0;
    if let Some(own) = plan.get_mut(&item.placed.layer.id).filter(|_| level) {
        if item.across[0] {
            own.position.x = item.bounds[0] * margins;
            own.size.width = to.width - (from.width - wide(item.bounds)) * margins;
        }
        if item.across[1] {
            own.position.y = item.bounds[1] * scale;
            own.size.height = to.height - (from.height - high(item.bounds)) * scale;
        }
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

/// Where each block goes when it is `scale` times as large and no smaller than `readable` says, or smaller when
/// it would not fit alone; none when they do not all find room.
fn placed(blocks: &[Block], items: &[Item<'_, '_>], from: Size, to: Size, scale: f64, readable: &[f64]) -> Option<Vec<(Bounds, f64)>> {
    let margin = to.width.min(to.height) * by::MARGIN;
    // One that had room to the edge keeps some; one that lay over it does not have to.
    let edge = |room: f64| if room > 0.5 { margin.min(room * scale) } else { 0.0 };
    let mut places: Vec<(Bounds, f64)> = Vec::with_capacity(blocks.len());
    for (block, readable) in blocks.iter().zip(readable) {
        let was = block.bounds;
        let least = [edge(was[0]), edge(was[1])];
        let most = [to.width - edge(from.width - was[2]), to.height - edge(from.height - was[3])];
        let own = scale.max(*readable).min((most[1] - least[1]) / high(was).max(1e-6));
        let own = if block.is_across { own } else { own.min((most[0] - least[0]) / wide(was).max(1e-6)) };
        let own = block.items.iter().filter_map(|at| items.get(*at)).fold(own, |own, item| roomy(item, from, to, own, scale));
        let (width, height) = (if block.is_across { to.width - (from.width - wide(was)) * scale } else { wide(was) * own }, high(was) * own);
        let start = |axis: Axis, long: f64, side: f64, room: f64| {
            let (first, last) = axis.span(was);
            let (least, most) = (axis.of(least), axis.of(most));
            let at = start_of((first, last), side, long, room, scale);
            if first < -0.5 || last > side + 0.5 { first * own } else { at.clamp(least, (most - long).max(least)) }
        };
        let (x, y) = (start(Axis::Across, width, from.width, to.width), start(Axis::Down, height, from.height, to.height));
        places.push(([x, y, x + width, y + height], own));
    }
    // In their order from the top, each below or beside those before it, and not much nearer than it was.
    let beside = |own: &Block, first: &Block| if own.bounds[1] >= first.bounds[3] - 0.5 { Axis::Down } else { Axis::Across };
    let gap = |own: &Block, first: &Block| {
        let axis = beside(own, first);
        (axis.span(own.bounds).0 - axis.span(first.bounds).1).max(0.0) * scale * by::APART
    };
    // `bounds` with the room after it that the next one leaves.
    let with_room = |bounds: Bounds, axis: Axis, room: f64| {
        let (start, end) = axis.span(bounds);
        axis.with(bounds, (start, end + room))
    };
    for at in 1..blocks.len() {
        for before in 0..at {
            let (Some(own), Some(first)) = (blocks.get(at), blocks.get(before)) else { continue };
            let (Some((bounds, size)), Some((other, _))) = (places.get(at).copied(), places.get(before).copied()) else { continue };
            let (axis, room) = (beside(own, first), gap(own, first));
            if overlap(own.bounds, first.bounds, 0.0) || !overlap(bounds, with_room(other, axis, room), 0.0) {
                continue;
            }
            let (start, end) = axis.span(bounds);
            let by = axis.span(other).1 + room - start;
            *places.get_mut(at)? = (axis.with(bounds, (start + by, end + by)), size);
        }
    }
    // What was pushed over the edge pulls those before it back with it.
    for axis in Axis::BOTH {
        let (was_side, side) = (axis.of([from.width, from.height]), axis.of([to.width, to.height]));
        let over = |(place, block): (&(Bounds, f64), &Block)| {
            let after = was_side - axis.span(block.bounds).1;
            // One at the edge keeps its distance to it.
            let keeps = if after <= was_side * by::AT_EDGE { after.max(0.0) * scale } else { margin };
            if after < -0.5 { 0.0 } else { axis.span(place.0).1 - (side - keeps) }
        };
        let most = places.iter().zip(blocks).map(over).fold(0.0, f64::max);
        if most > 0.5 {
            for (bounds, _) in &mut places {
                let (start, end) = axis.span(*bounds);
                *bounds = axis.with(*bounds, (start - most, end - most));
            }
        }
    }
    let inside = |(place, block): (&(Bounds, f64), &Block)| {
        let was = block.bounds;
        let (is, _) = place;
        (was[0] < 0.0 || is[0] >= edge(was[0]) - 0.5)
            && (was[1] < 0.0 || is[1] >= edge(was[1]) - 0.5)
            && (was[2] > from.width || is[2] <= to.width + 0.5)
            && (was[3] > from.height || is[3] <= to.height + 0.5)
    };
    let apart = |at: usize| {
        let (Some((own, _)), Some(was)) = (places.get(at), blocks.get(at)) else { return true };
        places.iter().zip(blocks).take(at).all(|((other, _), first)| {
            overlap(was.bounds, first.bounds, 0.0) || !overlap(*own, with_room(*other, beside(was, first), gap(was, first)), -0.5)
        })
    };
    (places.iter().zip(blocks).all(inside) && (0..places.len()).all(apart)).then_some(places)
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
        if fits(layer, size, own) {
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
            for field in ["hidden", "locked", "ignoredChecks"] {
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
    placed.each(kition_visual_scene::Spot::default(), &mut |placed, _| {
        if let Some(words) = placed.layer.words.as_ref().filter(|words| !words.text.trim().is_empty()) {
            let scale = plan.get(&placed.layer.id).map_or(1.0, |to| to.scale);
            least = least.min(larger("fontSize", json!(words.look.size), scale).as_f64().unwrap_or(0.0));
        }
    });
    least
}

/// The smallest letters of the page as they are seen on a phone, in its points.
fn smallest(layers: &[Placed<'_>], plan: &Plan, to: Size) -> f64 {
    layers.iter().map(|placed| letters(placed, plan)).fold(f64::INFINITY, f64::min) * by::PHONE / to.width
}

pub fn adapt(edit: &mut Edit<'_, '_>, given: Params<'_>) -> Result<Value> {
    let page = edit.page(&given.id("id")?)?;
    let source = edit.page(&first_of(page).clone())?.clone();
    let (width, height) = size(&given)?.ok_or_else(|| invalid("`width` and `height` are required"))?;
    let to = Size { width, height };
    edit.room_for_a_page()?;
    let sheet = sheet(&source);
    edit.room(sheet.every().len())?;
    let mut plan = Plan::new();
    let proportions = (width / height) / (source.size.width / source.size.height);
    let mut review = arrange(&mut plan, &sheet.layers, source.size, to);
    review |= !(1.0 / by::FAR..=by::FAR).contains(&proportions);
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
