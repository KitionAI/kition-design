//! Where every layer lies: the box it has of its own, or the one a frame that lays out its layers gives it.
//!
//! A frame with a `layout` puts its layers in a row or a column. Along it, a layer has its own size, that of
//! what is in it (`hug`), or an equal part of the room that is left (`fill`); across it, the same with
//! `fill` for all the room there is. Hidden layers take no room. A turned layer takes the room it would
//! take unturned.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use kition_design_kdm::view::{Look, Place, Sizing};
use kition_design_kdm::{Design, Kind, Layer, Page, Point, Size};
use kition_design_text::{Align, Laid, Style, Words, fonts, lay_out};

/// A layer where it is drawn.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub layer: &'a Layer,
    /// In what holds it.
    pub position: Point,
    pub size: Size,
    pub words: Option<Arc<Laid>>,
    pub layers: Vec<Placed<'a>>,
}

/// A page with its layers where they are drawn, from back to front.
#[derive(Clone, Debug)]
pub struct Sheet<'a> {
    pub page: &'a Page,
    pub layers: Vec<Placed<'a>>,
}

/// What decides a side of a layer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Own,
    Content,
    Given(f64),
}

pub fn sheet(page: &Page) -> Sheet<'_> {
    Sheet { page, layers: page.layers.iter().map(free).collect() }
}

pub fn sheets(design: &Design) -> Vec<Sheet<'_>> {
    design.pages.iter().map(sheet).collect()
}

/// A layer that lies where it says it does.
fn free(layer: &Layer) -> Placed<'_> {
    let side = |sizing: Sizing| if sizing == Sizing::Hug { Side::Content } else { Side::Own };
    solve(layer, layer.sizing.map(side))
}

/// The words of a layer in lines, from a store of those laid out last.
fn words(layer: &Layer, width: Option<f64>) -> Option<Arc<Laid>> {
    type Store = (usize, HashMap<String, Arc<Laid>>);
    static STORE: Mutex<Option<Store>> = Mutex::new(None);
    const MOST: usize = 4096;
    let words = layer.words.as_ref()?;
    let style = |look: &Look| Style { family: look.family.clone(), weight: look.weight, size: look.size, letter_spacing: look.letter_spacing };
    let count = words.text.chars().count();
    let (mut spans, mut from) = (Vec::new(), 0);
    for range in &words.ranges {
        if range.start > from {
            spans.push((range.start, style(&words.look)));
        }
        spans.push((range.end, style(&range.look)));
        from = range.end;
    }
    if from < count || spans.is_empty() {
        spans.push((count, style(&words.look)));
    }
    let align = match words.align.as_str() {
        "center" => Align::Center,
        "right" => Align::Right,
        "justify" => Align::Justify,
        _ => Align::Left,
    };
    let key = format!("{:?}|{spans:?}|{width:?}|{align:?}|{}", words.text, words.line_spacing);
    let faces = fonts::book().faces().len() + fonts::book().wanted().len() * 1000;
    let mut store = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    let store = store.get_or_insert_with(|| (faces, HashMap::new()));
    // Another font came: lines may break elsewhere.
    if store.0 != faces || store.1.len() >= MOST {
        *store = (faces, HashMap::new());
    }
    if let Some(laid) = store.1.get(&key) {
        return Some(laid.clone());
    }
    let laid = Arc::new(lay_out(&Words { text: &words.text, spans: &spans, width, align, line_spacing: words.line_spacing }));
    store.1.insert(key, laid.clone());
    Some(laid)
}

/// The span each part of the words' `index` belongs to, as [`words`] made them: its look.
pub fn look_of(layer: &Layer, index: usize) -> Option<&Look> {
    let words = layer.words.as_ref()?;
    let (mut at, mut from) = (0, 0);
    for range in &words.ranges {
        if range.start > from {
            if at == index {
                return Some(&words.look);
            }
            at += 1;
        }
        if at == index {
            return Some(&range.look);
        }
        at += 1;
        from = range.end;
    }
    Some(&words.look)
}

fn solve(layer: &Layer, sides: [Side; 2]) -> Placed<'_> {
    let own = [layer.size.width, layer.size.height];
    let placed = |size: [f64; 2], words, layers| Placed {
        layer,
        position: layer.position,
        size: Size { width: size[0].max(0.0), height: size[1].max(0.0) },
        words,
        layers,
    };
    let known = |side: Side, own: f64| match side {
        Side::Own => Some(own),
        Side::Given(size) => Some(size),
        Side::Content => None,
    };
    let [across, down] = [known(sides[0], own[0]), known(sides[1], own[1])];
    match layer.kind {
        Kind::Text => {
            let laid = words(layer, across);
            let (width, height) = laid.as_ref().map_or((0.0, 0.0), |laid| (laid.width, laid.height));
            placed([across.unwrap_or(width), down.unwrap_or(height)], laid, Vec::new())
        }
        Kind::Group => {
            let layers: Vec<Placed<'_>> = layer.layers.iter().map(free).collect();
            let shown = || layers.iter().filter(|held| !held.layer.hidden);
            let width = shown().map(|held| held.position.x + held.size.width).fold(0.0, f64::max);
            let height = shown().map(|held| held.position.y + held.size.height).fold(0.0, f64::max);
            placed([width, height], None, layers)
        }
        Kind::Frame if layer.layout.is_some() => laid_out(layer, [across, down]),
        _ => placed([across.unwrap_or(own[0]), down.unwrap_or(own[1])], None, layer.layers.iter().map(free).collect()),
    }
}

/// How far below its top a layer has its first line of words; its foot when it has none.
fn baseline(placed: &Placed<'_>) -> f64 {
    if let Some(line) = placed.words.as_ref().and_then(|words| words.lines.first()) {
        return line.baseline;
    }
    let inner = placed.layers.iter().find(|held| !held.layer.hidden);
    inner.map_or(placed.size.height, |held| held.position.y + baseline(held))
}

/// Puts the layers of a frame in a row or a column. `known`: the sides of the frame that are given.
fn laid_out<'a>(layer: &'a Layer, known: [Option<f64>; 2]) -> Placed<'a> {
    let Some(layout) = &layer.layout else { return Placed { layer, position: layer.position, size: layer.size, words: None, layers: Vec::new() } };
    // Along the direction, then across it.
    let turn = |pair: [f64; 2]| if layout.vertical { [pair[1], pair[0]] } else { pair };
    let sides = |along: Side, across: Side| if layout.vertical { [across, along] } else { [along, across] };
    let [left, top, right, bottom] = layout.padding;
    let before = turn([left, top]);
    let around = turn([left + right, top + bottom]);
    let known = if layout.vertical { [known[1], known[0]] } else { known };
    let inner = [known[0].map(|size| (size - around[0]).max(0.0)), known[1].map(|size| (size - around[1]).max(0.0))];
    let ways = |held: &Layer| if layout.vertical { [held.sizing[1], held.sizing[0]] } else { held.sizing };
    let side = |way: Sizing, room: Option<f64>| match (way, room) {
        (Sizing::Fixed, _) => Side::Own,
        (Sizing::Fill, Some(room)) => Side::Given(room),
        _ => Side::Content,
    };
    let sized = |placed: &Placed<'_>| turn([placed.size.width, placed.size.height]);
    let shown: Vec<&'a Layer> = layer.layers.iter().filter(|held| !held.hidden).collect();
    let gaps = layout.gap * shown.len().saturating_sub(1) as f64;

    // Those with a size of their own first; what is left is shared by the others.
    let place = |across: Option<f64>| -> Vec<Placed<'a>> {
        let fills = |held: &Layer| ways(held)[0] == Sizing::Fill && inner[0].is_some();
        let across_of = |held: &Layer| side(ways(held)[1], across);
        let sized_first = |held: &'a Layer| (!fills(held)).then(|| solve(held, sides(side(ways(held)[0], None), across_of(held))));
        let first: Vec<Option<Placed<'a>>> = shown.iter().map(|held| sized_first(held)).collect();
        let taken: f64 = first.iter().flatten().map(|placed| sized(placed)[0]).sum();
        let sharing = first.iter().filter(|placed| placed.is_none()).count().max(1) as f64;
        let share = ((inner[0].unwrap_or(0.0) - taken - gaps) / sharing).max(0.0);
        let shared = |held: &'a Layer| solve(held, sides(Side::Given(share), across_of(held)));
        first.into_iter().zip(&shown).map(|(placed, held)| placed.unwrap_or_else(|| shared(held))).collect()
    };
    let level = layout.align == Place::Baseline && !layout.vertical;
    let lowest = |placed: &[Placed<'_>]| placed.iter().map(baseline).fold(0.0, f64::max);
    let extent = |placed: &[Placed<'_>]| {
        let plain = placed.iter().map(|placed| sized(placed)[1]).fold(0.0, f64::max);
        let line = lowest(placed);
        if level { placed.iter().map(|placed| line - baseline(placed) + sized(placed)[1]).fold(plain, f64::max) } else { plain }
    };
    let mut placed = place(inner[1]);
    let across = inner[1].unwrap_or_else(|| extent(&placed));
    if inner[1].is_none() && shown.iter().any(|held| ways(held)[1] == Sizing::Fill) {
        placed = place(Some(across));
    }
    let taken: f64 = placed.iter().map(|placed| sized(placed)[0]).sum();
    let along = inner[0].unwrap_or(taken + gaps);
    let (mut at, gap) = match layout.distribute {
        Place::Center => ((along - taken - gaps) / 2.0, layout.gap),
        Place::End => (along - taken - gaps, layout.gap),
        Place::SpaceBetween if placed.len() > 1 => (0.0, ((along - taken) / (placed.len() - 1) as f64).max(0.0)),
        _ => (0.0, layout.gap),
    };
    let line = lowest(&placed);
    for held in &mut placed {
        let size = sized(held);
        let over = match layout.align {
            Place::Center => (across - size[1]) / 2.0,
            Place::End => across - size[1],
            Place::Baseline if level => line - baseline(held),
            _ => 0.0,
        };
        let [x, y] = turn([before[0] + at, before[1] + over]);
        held.position = Point { x, y };
        at += size[0] + gap;
    }
    // Hidden layers keep their place in the order, so whoever lists the layers sees them all.
    let mut placed = placed.into_iter();
    let layers = layer.layers.iter().filter_map(|held| if held.hidden { Some(free(held)) } else { placed.next() }).collect();
    let [width, height] = turn([along + around[0], across + around[1]]);
    Placed { layer, position: layer.position, size: Size { width, height }, words: None, layers }
}

impl<'a> Placed<'a> {
    /// `see` with this layer and every one in it, each with where its top left corner is on the page and by how
    /// much it is turned there.
    pub fn each<'b>(&'b self, from: Spot, see: &mut dyn FnMut(&'b Placed<'a>, Spot)) {
        let spot = from.of(self);
        see(self, spot);
        for layer in &self.layers {
            layer.each(spot, see);
        }
    }
}

/// Where a layer's own coordinates lie on the page: `x' = a x - b y + x0`, `y' = b x + a y + y0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub cos: f64,
    pub sin: f64,
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
}

impl Default for Spot {
    fn default() -> Self {
        Self { cos: 1.0, sin: 0.0, x: 0.0, y: 0.0, rotation: 0.0 }
    }
}

impl Spot {
    pub fn point(&self, x: f64, y: f64) -> Point {
        Point { x: self.cos * x - self.sin * y + self.x, y: self.sin * x + self.cos * y + self.y }
    }

    /// A distance on the page in the layer's own directions.
    pub fn inverse(&self, x: f64, y: f64) -> Point {
        Point { x: self.cos * x + self.sin * y, y: self.cos * y - self.sin * x }
    }

    /// Of a layer in this one.
    pub fn of(&self, placed: &Placed<'_>) -> Self {
        let rotation = placed.layer.rotation;
        let (sin, cos) = if rotation == 0.0 { (0.0, 1.0) } else { rotation.to_radians().sin_cos() };
        let (half_x, half_y) = (placed.size.width / 2.0, placed.size.height / 2.0);
        // Turned about its center.
        let x = placed.position.x + half_x - (cos * half_x - sin * half_y);
        let y = placed.position.y + half_y - (sin * half_x + cos * half_y);
        let at = self.point(x, y);
        Self { cos: self.cos * cos - self.sin * sin, sin: self.sin * cos + self.cos * sin, x: at.x, y: at.y, rotation: self.rotation + rotation }
    }

    /// The box on the page around a layer of `size`: left, top, right, bottom.
    pub fn bounds(&self, size: Size) -> [f64; 4] {
        let corners = [(0.0, 0.0), (size.width, 0.0), (size.width, size.height), (0.0, size.height)].map(|(x, y)| self.point(x, y));
        let least = |of: fn(&Point) -> f64| corners.iter().map(of).fold(f64::INFINITY, f64::min);
        let most = |of: fn(&Point) -> f64| corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        [least(|at| at.x), least(|at| at.y), most(|at| at.x), most(|at| at.y)]
    }
}

impl<'a> Sheet<'a> {
    /// Every layer with its place on the page, each after the one that holds it.
    pub fn every<'b>(&'b self) -> Vec<(&'b Placed<'a>, Spot)> {
        let mut all = Vec::new();
        for layer in &self.layers {
            layer.each(Spot::default(), &mut |placed, spot| all.push((placed, spot)));
        }
        all
    }
}
