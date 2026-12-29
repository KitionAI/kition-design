//! What several arrangements are made of.

use serde_json::{Value, json};

use super::board::{Board, Flow, HUGS, Line, Outline, Panel, Rect, TITLE_SPACING, across, also, fills, rect};
use super::letters::{lines_at, round};
use super::looks::Paint;
use super::words::Role;

/// The small heading, the title and the subtitle: where they lie and how the title looks.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub ground: Paint,
    pub width: f64,
    pub height: f64,
    /// The largest the title may be.
    pub most: f64,
    pub centered: bool,
    pub title: Option<Paint>,
    pub kicker: Option<Paint>,
}

impl Head {
    pub const fn on(ground: Paint, width: f64, height: f64) -> Self {
        Self { ground, width, height, most: f64::INFINITY, centered: false, title: None, kicker: None }
    }

    #[must_use]
    pub const fn title(self, title: Paint) -> Self {
        Self { title: Some(title), ..self }
    }

    #[must_use]
    pub const fn most(self, most: f64) -> Self {
        Self { most, ..self }
    }

    #[must_use]
    pub const fn centered(self) -> Self {
        Self { centered: true, ..self }
    }

    #[must_use]
    pub const fn kicker(self, kicker: Paint) -> Self {
        Self { kicker: Some(kicker), ..self }
    }
}

/// `more` for words that are in the middle where `centered`.
pub fn middled(more: Value, centered: bool) -> Value {
    also(more, centered, "align", "center")
}

const fn side(centered: bool) -> &'static str {
    if centered { "center" } else { "start" }
}

/// The small heading, the title as large as there is room, and the subtitle, below each other.
pub fn head(board: &mut Board<'_>, parent: &str, its: Head) {
    let (words, body, width) = (board.words, board.body, its.width);
    let paint = board.on(its.ground);
    let small = words.subtitle.as_ref().map_or(0.0, |text| board.fits(text, body * 1.22, width, 2));
    let gap = body * 0.62;
    let above = if words.over().is_some() { body * 1.3 + gap } else { 0.0 };
    let below = words.subtitle.as_ref().map_or(0.0, |text| lines_at(text, small, width, board.plain(text).family) * small * 1.45 + gap);
    let set = board.title(width, (its.height - above - below).max(body * 2.0), 3, its.most);
    let holder = board.column(parent, across(width), Flow { gap, align: Some(side(its.centered)), ..Flow::default() });
    if let Some((role, text)) = words.over() {
        let paint = its.kicker.unwrap_or_else(|| board.first(its.ground, &[Paint::Accent, Paint::Main]));
        board.write(&holder, Line { role, text, face: board.bold(text), size: body, paint }, json!({ "letterSpacing": 0.04 }));
    }
    let title = Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint: its.title.unwrap_or(paint) };
    board.write(&holder, title, middled(json!({ "sizing": fills(), "lineSpacing": TITLE_SPACING }), its.centered));
    if let Some(text) = &words.subtitle {
        let line = Line { role: Role::Subtitle, text, face: board.plain(text), size: small, paint };
        board.write(&holder, line, middled(json!({ "sizing": fills(), "lineSpacing": 1.45 }), its.centered));
    }
}

/// The facts below each other; the first is the most important, a date or a place.
pub fn facts(board: &mut Board<'_>, parent: &str, paint: Paint, width: f64, most: usize, centered: bool) {
    let gap = board.body * 0.28;
    let lines: Vec<_> = board.facts.iter().copied().take(most).collect();
    if lines.is_empty() {
        return;
    }
    let holder = board.column(parent, across(width), Flow { gap, align: Some(side(centered)), ..Flow::default() });
    let first = lines.iter().position(|(role, _)| *role == Role::Detail);
    for (at, (role, text)) in lines.into_iter().enumerate() {
        let face = if Some(at) == first || role != Role::Detail { board.bold(text) } else { board.plain(text) };
        let size = board.fact_size(role);
        let line = Line { role, text, face, size: board.fits(text, size, width, 2), paint };
        board.write(&holder, line, middled(json!({ "sizing": fills(), "lineSpacing": 1.4 }), centered));
    }
}

/// How high `facts` comes out.
pub fn facts_height(board: &Board<'_>, width: f64, most: usize) -> f64 {
    let high = |(role, one): &(Role, &String)| {
        let size = board.fact_size(*role);
        lines_at(one, size, width, "") * size * 1.4 + board.body * 0.28
    };
    board.facts.iter().take(most).map(high).sum()
}

/// What to do, as a button that is only seen.
pub fn pill(board: &mut Board<'_>, parent: &str, ground: Paint) {
    let (words, size) = (board.words, board.body);
    let Some(text) = &words.action else { return };
    let flow = Flow { pad: [size * 0.95, size * 0.42, size * 0.95, size * 0.42], align: Some("center"), ..Flow::default() };
    let holder = board.panel(parent, HUGS, flow, Panel { paint: Some(ground), radius: size * 1.2, name: Some(text) });
    board.write(&holder, Line { role: Role::Action, text, face: board.bold(text), size, paint: board.on(ground) }, Value::Null);
}

/// A tile, in 100 × 100: its figure, and what is behind it. The back ends under the figure and does not go along with
/// its straight edges: seen small, a line of its color would show there.
const TILES: [(&str, &str); 8] = [
    ("M0 0L100 0C100 55.228 55.228 100 0 100Z", "M100 0L100 100L0 100Z"),
    ("M100 0L100 100C44.772 100 0 55.228 0 0Z", "M0 0L0 100L100 100Z"),
    ("M100 100L0 100C0 44.772 44.772 0 100 0Z", "M0 0L100 0L0 100Z"),
    ("M0 100L0 0C55.228 0 100 44.772 100 100Z", "M0 0L100 0L100 100Z"),
    ("M0 50C0 22.386 22.386 0 50 0C77.614 0 100 22.386 100 50L100 100L0 100Z", "M0 0L100 0L100 50L0 50Z"),
    ("M50 0C77.614 0 100 22.386 100 50C100 77.614 77.614 100 50 100C22.386 100 0 77.614 0 50C0 22.386 22.386 0 50 0Z", "M0 0L100 0L100 100L0 100Z"),
    ("M0 0L50 0C77.614 0 100 22.386 100 50L100 100L50 100C22.386 100 0 77.614 0 50Z", "M50 0L100 0L100 50L50 50ZM0 50L50 50L50 100L0 100Z"),
    ("M100 0L50 0C22.386 0 0 22.386 0 50L0 100L50 100C77.614 100 100 77.614 100 50Z", "M0 0L50 0L50 50L0 50ZM50 50L100 50L100 100L50 100Z"),
];

/// Numbers that are the same for the same seed.
struct Chance(u64);

impl Chance {
    fn next(&mut self, most: usize) -> usize {
        self.0 = self.0 * 48_271 % 2_147_483_647;
        (self.0 % most as u64) as usize
    }
}

/// The most rows of tiles: a field that is much higher than it is wide has larger ones.
const MOST_ROWS: f64 = 24.0;

/// A field of plain figures. The same `seed` gives the same one.
pub fn tiles(board: &mut Board<'_>, place: Rect, paints: [Paint; 3], columns: usize, seed: u64) {
    let place = rect(round(place.x), round(place.y), round(place.width), round(place.height));
    // A field without room has no tiles.
    if place.width < 1.0 || place.height < 1.0 {
        return;
    }
    let across = columns as f64;
    let rows = place.height * across / place.width;
    let down = (rows - 0.02).ceil().min(MOST_ROWS);
    // The field goes a little beyond what is seen of it, and each tile over the next: no edge lies on another.
    let over = (place.width / across / 60.0).ceil();
    let high = if rows > down - 0.05 { (place.height + 2.0 * over) / down } else { 0.0 };
    let cell = ((place.width + 2.0 * over) / across).max(high).ceil();
    let frame = json!({ "x": place.x, "y": place.y, "width": place.width, "height": place.height });
    let holder = board.add("frame.add", json!({ "parent": board.page, "frame": frame, "clip": true, "name": board.called("Pattern", "图案") }));
    let whole = rect(-over, -over, place.width + 2.0 * over, place.height + 2.0 * over);
    board.shape(&holder, whole, Paint::Main, Outline::Plain, Value::Null);
    let mut chance = Chance(seed * 7_919 + 13);
    let mut before = None;
    let mut figures = Vec::new();
    for at in 0..columns * down as usize {
        let its = rect((at % columns) as f64 * cell - over, (at / columns) as f64 * cell - over, cell + over, cell + over);
        let mut paint = chance.next(paints.len());
        if Some(paint) == before {
            paint = (paint + 1) % paints.len();
        }
        before = Some(paint);
        let behind = (paint + 1 + chance.next(paints.len() - 1)) % paints.len();
        let (Some(front), Some(back)) = (paints.get(paint), paints.get(behind)) else { continue };
        let is_backed = back != front && chance.next(3) > 0;
        let Some((figure, rest)) = TILES.get(chance.next(TILES.len())) else { continue };
        if is_backed {
            board.shape(&holder, its, *back, Outline::Path(rest), Value::Null);
        }
        figures.push((its, *front, *figure));
    }
    for (its, front, figure) in figures {
        board.shape(&holder, its, front, Outline::Path(figure), Value::Null);
    }
}
