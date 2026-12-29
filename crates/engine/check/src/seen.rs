//! The layers of a page that are seen, from back to front, with where they are.

use kition_design_kdm::Point;
use kition_design_scene::svg::{hides, words_top};
use kition_design_scene::{Placed, Sheet, Spot};

pub(crate) struct Item<'a, 'b> {
    pub placed: &'b Placed<'a>,
    pub spot: Spot,
    /// What holds it, by its place in [`Seen::items`]; none for one on the page itself.
    pub holder: Option<usize>,
}

pub(crate) struct Seen<'a, 'b> {
    pub sheet: &'b Sheet<'a>,
    pub items: Vec<Item<'a, 'b>>,
}

/// Part of a line of words: its span, and points spread over it, on the page.
pub(crate) struct Piece {
    pub span: usize,
    /// The font size.
    pub size: f64,
    pub points: Vec<Point>,
}

impl Item<'_, '_> {
    /// The box around it on the page: left, top, right, bottom.
    pub fn bounds(&self) -> [f64; 4] {
        self.spot.bounds(self.placed.size)
    }

    /// A point of the page in the layer's own box.
    pub fn local(&self, at: Point) -> Point {
        self.spot.inverse(at.x - self.spot.x, at.y - self.spot.y)
    }

    pub fn has_words(&self) -> bool {
        self.placed.layer.words.as_ref().is_some_and(|words| !words.text.trim().is_empty())
    }

    /// Its words, in pieces of one line and one look.
    pub fn pieces(&self) -> Vec<Piece> {
        const ACROSS: usize = 14;
        const DOWN: usize = 4;
        let top = words_top(self.placed);
        let lines = self.placed.words.iter().flat_map(|laid| &laid.lines);
        let runs = lines.flat_map(|line| line.runs.iter().map(move |run| (line, run)));
        let shown = runs.filter(|(_, run)| !run.outline.is_empty() && run.width > 0.0);
        shown
            .map(|(line, run)| {
                // The square of the letters, without the room between lines.
                let high = line.size * 0.8;
                let start = top + line.top + (line.height - high) / 2.0;
                let at = |x: usize, y: usize| {
                    let across = run.left + run.width * (x as f64 + 0.5) / ACROSS as f64;
                    self.spot.point(across, start + high * (y as f64 + 0.5) / DOWN as f64)
                };
                Piece {
                    span: run.span,
                    size: line.size,
                    points: (0..DOWN).flat_map(|y| (0..ACROSS).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect(),
                }
            })
            .collect()
    }

    /// Whether one of its lines of words is at a point of the page.
    pub fn words_at(&self, at: Point) -> bool {
        let at = self.local(at);
        let top = words_top(self.placed);
        self.placed.words.iter().flat_map(|laid| &laid.lines).any(|line| {
            let high = line.size * 0.8;
            let start = top + line.top + (line.height - high) / 2.0;
            line.width > 0.0 && (line.left..=line.left + line.width).contains(&at.x) && (start..=start + high).contains(&at.y)
        })
    }
}

impl<'a, 'b> Seen<'a, 'b> {
    pub fn of(sheet: &'b Sheet<'a>) -> Self {
        fn add<'a, 'b>(items: &mut Vec<Item<'a, 'b>>, layers: &'b [Placed<'a>], around: Spot, holder: Option<usize>) {
            for placed in layers.iter().filter(|placed| !placed.layer.hidden && placed.layer.opacity > 0.0) {
                let (spot, own) = (around.of(placed), items.len());
                items.push(Item { placed, spot, holder });
                add(items, &placed.layers, spot, Some(own));
            }
        }
        let mut items = Vec::new();
        add(&mut items, &sheet.layers, Spot::default(), None);
        Self { sheet, items }
    }

    /// The layer in front of the item number `at` that hides a point of it.
    pub fn hidden_by(&self, at: usize, point: Point) -> Option<&Item<'a, 'b>> {
        self.items.iter().skip(at + 1).find(|item| hides(item.placed.layer, item.placed.size, item.local(point)) && !self.cut(item, point))
    }

    /// Whether a frame around `item` cuts off what it has at a point.
    pub fn cut(&self, item: &Item<'a, 'b>, point: Point) -> bool {
        let mut holder = item.holder;
        while let Some(around) = holder.and_then(|at| self.items.get(at)) {
            let (own, size) = (around.local(point), around.placed.size);
            let inside = (-0.5..=size.width + 0.5).contains(&own.x) && (-0.5..=size.height + 0.5).contains(&own.y);
            if around.placed.layer.clip && !inside {
                return true;
            }
            holder = around.holder;
        }
        false
    }
}

/// The part of `points` that `is` true of.
pub(crate) fn share(points: &[Point], is: impl Fn(Point) -> bool) -> f64 {
    points.iter().filter(|at| is(**at)).count() as f64 / points.len().max(1) as f64
}
