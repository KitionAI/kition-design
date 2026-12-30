//! What an arrangement draws on: it collects the commands that make one page, and knows the page's measures.

use serde_json::{Map, Value, json};

use super::Step;
use super::letters::{Room, lines_at, round, set_in, width_of};
use super::looks::{Face, Look, Paint, Paints};
use super::words::{Role, Words};
use kition_design_kdm::Size;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A box, or those of its sides that are not left to a row, a column or the words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl From<Rect> for Sides {
    fn from(Rect { x, y, width, height }: Rect) -> Self {
        Self { x: Some(x), y: Some(y), width: Some(width), height: Some(height) }
    }
}

pub const fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect { x, y, width, height }
}

/// As large as this, wherever what holds it puts it.
pub const fn sized(width: f64, height: f64) -> Sides {
    Sides { x: None, y: None, width: Some(width), height: Some(height) }
}

/// As wide as this, and as high as what is in it.
pub const fn across(width: f64) -> Sides {
    Sides { x: None, y: None, width: Some(width), height: None }
}

/// As large as what is in it.
pub const HUGS: Sides = Sides { x: None, y: None, width: None, height: None };

fn tenths(value: f64) -> f64 {
    round(value * 10.0) / 10.0
}

impl Sides {
    fn told(self) -> Value {
        let sides = [("x", self.x), ("y", self.y), ("width", self.width), ("height", self.height)];
        Value::Object(sides.into_iter().filter_map(|(name, side)| Some((name.to_owned(), json!(tenths(side?))))).collect())
    }
}

/// How a row or a column places what is in it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    pub gap: f64,
    /// Left, top, right, bottom.
    pub pad: [f64; 4],
    pub align: Option<&'static str>,
    pub distribute: Option<&'static str>,
}

/// What a row or a column looks like itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Panel<'t> {
    pub paint: Option<Paint>,
    pub radius: f64,
    pub name: Option<&'t str>,
}

/// The outline of a shape in its box.
#[derive(Clone, Copy, Debug)]
pub enum Outline<'t> {
    Plain,
    Round(f64),
    Ellipse,
    /// A path in 100 × 100.
    Path(&'t str),
    /// A path in a room of its own.
    PathIn(&'t str, f64, f64),
}

/// Words that are written the same way.
#[derive(Clone, Copy, Debug)]
pub struct Line<'t> {
    pub role: Role,
    pub text: &'t str,
    pub face: Face,
    pub size: f64,
    pub paint: Paint,
}

/// A title, set.
#[derive(Clone, Debug)]
pub struct Title {
    pub text: String,
    pub size: f64,
    pub face: Face,
}

/// How far the lines of a title are apart where an arrangement does not say.
pub const TITLE_SPACING: f64 = 1.12;

fn corners(radius: f64) -> Value {
    let radius = tenths(radius);
    json!({ "topLeft": radius, "topRight": radius, "bottomRight": radius, "bottomLeft": radius })
}

fn extend(params: &mut Map<String, Value>, more: Value) {
    if let Value::Object(more) = more {
        params.extend(more);
    }
}

/// The least that letters are reckoned with: on a page of a few points all is smaller than one.
const LEAST: f64 = 1.0;

/// Everything about a page but its measures.
#[derive(Clone, Debug)]
pub struct Given<'a> {
    pub page: &'a str,
    pub size: Size,
    pub look: &'a Look,
    pub words: &'a Words,
    /// The brand color of each paint, by its id in the design or the step that makes it.
    pub swatches: Paints<String>,
    pub language: &'static str,
    /// The file of a picture, as `image.add` takes it.
    pub picture: Option<&'a Map<String, Value>>,
    /// How many steps come before these.
    pub after: usize,
}

pub struct Board<'a> {
    pub given: Given<'a>,
    pub steps: Vec<Step>,
    pub page: &'a str,
    pub words: &'a Words,
    pub width: f64,
    pub height: f64,
    /// The shorter side: what sizes are taken from.
    pub side: f64,
    /// The room kept free at the edges.
    pub margin: f64,
    /// Letters that are read on a phone.
    pub body: f64,
    pub wide: bool,
    pub tall: bool,
    /// The room inside the margins.
    pub inside: Rect,
    /// What goes below each other. An arrangement takes out what it has another place for.
    pub facts: Vec<(Role, &'a String)>,
    details: usize,
}

impl<'a> Board<'a> {
    pub fn new(given: Given<'a>) -> Self {
        let Size { width, height } = given.size;
        let side = width.min(height);
        let wide = width / height > 1.25;
        let margin = round(side * if wide { 0.09 } else { 0.075 });
        let mut board = Self {
            page: given.page,
            words: given.words,
            steps: Vec::new(),
            width,
            height,
            side,
            margin,
            // A flat page is seen as wide as a high one, so its letters are large against its height.
            body: round((side * 0.038).max(width.min(1600.0) * 0.034)).max(LEAST),
            wide,
            tall: height / width > 1.2,
            inside: rect(margin, margin, width - 2.0 * margin, height - 2.0 * margin),
            facts: given.words.facts(),
            details: 0,
            given,
        };
        if wide {
            board.settle(board.inside.height, width * 0.5);
        }
        board
    }

    /// Makes the small letters smaller until all the words go below each other in a height, with a title over them.
    pub fn settle(&mut self, height: f64, width: f64) {
        let words = self.words;
        while self.body > self.side * 0.03 {
            let body = self.body;
            let lines = |text: &str, size: f64| lines_at(text, size, width, self.plain(text).family).min(2.0) * size * 1.45;
            let details: f64 = self.facts.iter().take(2).map(|(_, one)| lines(one, body) + body * 0.3).sum();
            let high = if words.over().is_some() { body * 1.9 } else { 0.0 }
                + body * 3.4
                + words.subtitle.as_ref().map_or(0.0, |text| lines(text, body * 1.22) + body * 0.6)
                + details
                + if words.action.is_some() { body * 2.6 } else { 0.0 }
                + body * 1.4;
            if high <= height {
                return;
            }
            self.body = (self.body - 1.0).max(LEAST);
            if self.body <= LEAST {
                return;
            }
        }
    }

    fn contrast(&self, one: Paint, other: Paint) -> f64 {
        self.given.look.colors.contrast(one, other)
    }

    /// The paper's or the ink's color, the one that is read on `ground`.
    pub fn on(&self, ground: Paint) -> Paint {
        if self.contrast(Paint::Paper, ground) >= self.contrast(Paint::Ink, ground) { Paint::Paper } else { Paint::Ink }
    }

    /// The first of `paints` that is read on `ground`, else that which `on` finds.
    pub fn first(&self, ground: Paint, paints: &[Paint]) -> Paint {
        paints.iter().copied().find(|paint| self.contrast(*paint, ground) >= 4.5).unwrap_or_else(|| self.on(ground))
    }

    /// The main color for large letters on `ground`, where they can be read in it.
    pub fn large(&self, ground: Paint) -> Paint {
        if self.contrast(Paint::Main, ground) >= 3.0 { Paint::Main } else { self.on(ground) }
    }

    /// The English or the Chinese name of a layer.
    pub fn called(&self, en: &'static str, zh: &'static str) -> &'static str {
        if self.given.language == "zh" { zh } else { en }
    }

    pub fn swatch(&self, paint: Paint) -> &str {
        self.given.swatches.of(paint)
    }

    /// Adds a command. What it makes is named by the answer in those after it.
    pub fn add(&mut self, command: &'static str, params: Value) -> String {
        self.steps.push(Step { command, params });
        format!("${}", self.given.after + self.steps.len() - 1)
    }

    fn put(&mut self, command: &'static str, parent: &str, params: Value, more: Value) -> String {
        let mut all = Map::from_iter([("parent".to_owned(), json!(parent))]);
        extend(&mut all, params);
        extend(&mut all, more);
        self.add(command, Value::Object(all))
    }

    pub fn ground(&mut self, paint: Paint) {
        let params = json!({ "id": self.page, "fillSwatch": self.swatch(paint) });
        self.add("page.set", params);
    }

    /// A shape in a color, or without one: then `more` says how its line is.
    pub fn shape(&mut self, parent: &str, sides: impl Into<Sides>, paint: impl Into<Option<Paint>>, outline: Outline<'_>, more: Value) -> String {
        let mut params = json!({ "name": self.called("Shape", "形状"), "frame": sides.into().told() });
        extend_with(
            &mut params,
            match paint.into() {
                Some(paint) => json!({ "fillSwatch": self.swatch(paint) }),
                None => json!({ "fill": { "none": true } }),
            },
        );
        let path =
            |d: &str, width: f64, height: f64| json!({ "geometry": { "paths": [{ "width": width, "height": height, "d": d, "filled": true }] } });
        extend_with(
            &mut params,
            match outline {
                Outline::Plain => Value::Null,
                Outline::Round(radius) => json!({ "corners": corners(radius) }),
                Outline::Ellipse => json!({ "geometry": { "preset": "ellipse" } }),
                Outline::Path(d) => path(d, 100.0, 100.0),
                Outline::PathIn(d, width, height) => path(d, width, height),
            },
        );
        self.put("shape.add", parent, params, more)
    }

    pub fn circle(&mut self, parent: &str, (x, y): (f64, f64), radius: f64, paint: impl Into<Option<Paint>>, more: Value) -> String {
        self.shape(parent, rect(x - radius, y - radius, 2.0 * radius, 2.0 * radius), paint, Outline::Ellipse, more)
    }

    /// The picture, where there is one. Whether there is.
    pub fn picture(&mut self, place: Rect, radius: f64, more: Value) -> bool {
        let Some(picture) = self.given.picture else { return false };
        let mut params = json!({ "name": self.called("Picture", "图片"), "frame": Sides::from(place).told() });
        extend_with(&mut params, Value::Object(picture.clone()));
        if radius > 0.0 {
            extend_with(&mut params, json!({ "corners": corners(radius) }));
        }
        self.put("image.add", self.page, params, more);
        true
    }

    fn flow(&mut self, parent: &str, direction: &'static str, sides: Sides, flow: Flow, panel: Panel<'_>) -> String {
        let [left, top, right, bottom] = flow.pad.map(tenths);
        let mut layout = json!({
            "direction": direction,
            "gap": tenths(flow.gap),
            "padding": { "left": left, "top": top, "right": right, "bottom": bottom },
        });
        if let Some(align) = flow.align {
            extend_with(&mut layout, json!({ "align": align }));
        }
        if let Some(distribute) = flow.distribute {
            extend_with(&mut layout, json!({ "distribute": distribute }));
        }
        let usual = if panel.paint.is_some() { self.called("Panel", "底板") } else { self.called("Words", "文字") };
        let mut params = json!({ "name": panel.name.unwrap_or(usual), "layout": layout });
        if sides != HUGS {
            extend_with(&mut params, json!({ "frame": sides.told() }));
        }
        if let Some(paint) = panel.paint {
            extend_with(&mut params, json!({ "fillSwatch": self.swatch(paint) }));
        }
        if panel.radius > 0.0 {
            extend_with(&mut params, json!({ "corners": corners(panel.radius) }));
        }
        self.put("frame.add", parent, params, Value::Null)
    }

    /// Layers below each other; without a height it is as high as they are.
    pub fn column(&mut self, parent: &str, sides: impl Into<Sides>, flow: Flow) -> String {
        self.flow(parent, "vertical", sides.into(), flow, Panel::default())
    }

    /// Layers beside each other.
    pub fn row(&mut self, parent: &str, sides: impl Into<Sides>, flow: Flow) -> String {
        self.flow(parent, "horizontal", sides.into(), flow, Panel::default())
    }

    /// A column with a name.
    pub fn named_column(&mut self, parent: &str, sides: impl Into<Sides>, flow: Flow, name: &str) -> String {
        self.flow(parent, "vertical", sides.into(), flow, Panel { name: Some(name), ..Panel::default() })
    }

    /// A row with a look or a name of its own.
    pub fn panel(&mut self, parent: &str, sides: impl Into<Sides>, flow: Flow, panel: Panel<'_>) -> String {
        self.flow(parent, "horizontal", sides.into(), flow, panel)
    }

    /// Words at a size, as wide as they are; `more` may say otherwise.
    pub fn write(&mut self, parent: &str, line: Line<'_>, more: Value) -> String {
        let mut name = line.role.name(self.given.language).to_owned();
        if line.role == Role::Detail {
            self.details += 1;
            if self.details > 1 {
                name = format!("{name} {}", self.details);
            }
        }
        let params = json!({
            "name": name,
            "text": line.text,
            "fontFamily": line.face.family,
            "fontWeight": line.face.weight,
            "fontSize": round(line.size).max(8.0),
            "colorSwatch": self.swatch(line.paint),
        });
        self.put("text.add", parent, params, more)
    }

    /// The letters of titles.
    pub fn display(&self, text: &str) -> Face {
        self.given.look.faces.display(text)
    }

    /// The letters of everything else.
    /// How large a fact is written: a number that is the message is seen before the others.
    pub fn fact_size(&self, role: Role) -> f64 {
        self.body
            * match role {
                Role::Figure if self.wide => 1.35,
                Role::Figure => 1.9,
                _ => 1.0,
            }
    }

    pub fn plain(&self, text: &str) -> Face {
        self.given.look.faces.text(text)
    }

    pub fn bold(&self, text: &str) -> Face {
        Face { weight: 700, ..self.plain(text) }
    }

    /// The title as large as a room lets it be, in at most `lines` lines, with its breaks.
    pub fn title(&self, width: f64, height: f64, lines: usize, most: f64) -> Title {
        let face = self.display(&self.words.title);
        let (text, size) = set_in(&self.words.title, &Room { width, height, font: face.family, line_spacing: TITLE_SPACING, lines, most });
        Title { text, size, face }
    }

    /// Words of the text face, no larger than `size`, and a little smaller when that spares them a line; but no
    /// line is spared for letters that are too small on a phone, where the page is about as wide as 30 of them.
    pub fn fits(&self, text: &str, size: f64, width: f64, lines: usize) -> f64 {
        let family = self.plain(text).family;
        for most in 1..=lines {
            let least = if most < lines { (size * 0.84).max(self.width / 30.0) } else { size * 0.6 };
            let mut now = size.max(LEAST);
            // So many steps make them smaller than any that is asked for here.
            for _ in 0..20 {
                if now < least {
                    break;
                }
                if lines_at(text, now, width * 0.97, family) <= most as f64 {
                    return round(now);
                }
                now *= 0.97;
            }
        }
        round(size * 0.6)
    }

    /// The room a button takes beside words, with what is between them; nothing without one.
    pub fn button_room(&self) -> f64 {
        let Some(action) = &self.words.action else { return 0.0 };
        let button = width_of(action, self.plain(action).family, 0.0) * self.body + self.body * 2.6;
        button + self.body
    }
}

fn extend_with(params: &mut Value, more: Value) {
    if let Some(params) = params.as_object_mut() {
        extend(params, more);
    }
}

/// `more` with one member besides, where `is`.
pub fn also(mut more: Value, is: bool, name: &str, value: impl Into<Value>) -> Value {
    if let Some(object) = more.as_object_mut().filter(|_| is) {
        object.insert(name.to_owned(), value.into());
    }
    more
}

/// As wide as what holds it.
pub fn fills() -> Value {
    json!({ "horizontal": "fill" })
}
