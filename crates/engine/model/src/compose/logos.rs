//! Arrangements for logos: a name, a mark or a first letter, and little else.

use serde_json::{Value, json};

use super::board::{Board, Flow, HUGS, Line, Outline, Panel, also, rect, sized};
use super::letters::{is_wide, round, width_of};
use super::looks::Paint;
use super::marks::Mark;
use super::pages::ring;
use super::words::{Role, first_name};

const fn middle(gap: f64) -> Flow {
    Flow { gap, pad: [0.0; 4], align: Some("center"), distribute: Some("center") }
}

/// Lines below each other, in the middle.
const fn centered(gap: f64) -> Flow {
    Flow { gap, pad: [0.0; 4], align: Some("center"), distribute: None }
}

/// The colors of a mark and of the name beside it. On paper the main color; `dark` turns that about.
#[derive(Clone, Copy)]
struct Grounds {
    ground: Paint,
    main: Paint,
    name: Paint,
}

fn grounds(board: &Board<'_>, dark: bool) -> Grounds {
    if dark {
        let main = board.on(Paint::Main);
        Grounds { ground: Paint::Main, main, name: main }
    } else {
        Grounds { ground: Paint::Paper, main: Paint::Main, name: board.first(Paint::Paper, &[Paint::Main, Paint::Ink]) }
    }
}

fn draw(board: &mut Board<'_>, parent: &str, mark: &Mark, size: f64, colors: Grounds) {
    let name = board.called("Mark", "图形");
    let holder = board.add("frame.add", json!({ "parent": parent, "name": name, "frame": { "width": size, "height": size } }));
    for part in &mark.parts {
        let paint = match part.paint {
            "accent" => Paint::Accent,
            "hole" => colors.ground,
            _ => colors.main,
        };
        let more = if part.turn == 0.0 { Value::Null } else { json!({ "rotation": part.turn }) };
        board.shape(&holder, rect(0.0, 0.0, size, size), paint, Outline::Path(part.d), more);
    }
}

/// The name on one line, or two when it is long.
fn name(board: &mut Board<'_>, parent: &str, paint: Paint, width: f64, most: f64) {
    let set = board.title(width, most * 1.12 * 2.0, 2, most);
    let spacing = if is_wide(&set.text) { 0.06 } else { -0.01 };
    let line = Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint };
    board.write(parent, line, json!({ "lineSpacing": 1.1, "align": "center", "letterSpacing": spacing }));
}

/// The line under a name, its letters apart. It is small beside the name however large the logo is shown.
fn tagline(board: &mut Board<'_>, parent: &str, paint: Paint, width: f64, size: f64) {
    let words = board.words;
    let Some(text) = &words.subtitle else { return };
    let spacing = if is_wide(text) { 0.24 } else { 0.16 };
    let size = size.min(width * 0.96 / width_of(text, "", spacing).max(1.0));
    board.write(
        parent,
        Line { role: Role::Subtitle, text, face: board.plain(text), size, paint },
        json!({ "letterSpacing": spacing, "ignoredChecks": ["design.text-too-small"] }),
    );
}

/// The mark over the name.
pub fn above(board: &mut Board<'_>, mark: &Mark, dark: bool) {
    let (page, side) = (board.page, board.side);
    let colors = grounds(board, dark);
    board.ground(colors.ground);
    let outer = board.column(page, board.inside, middle(side * 0.055));
    draw(board, &outer, mark, side * 0.42, colors);
    let words = board.column(&outer, HUGS, centered(side * 0.018));
    name(board, &words, colors.name, side * 0.82, side * 0.17);
    tagline(board, &words, colors.name, side * 0.76, side * 0.042);
}

/// The mark at the left of the name.
pub fn beside(board: &mut Board<'_>, mark: &Mark, dark: bool) {
    let (page, side) = (board.page, board.side);
    let colors = grounds(board, dark);
    board.ground(colors.ground);
    let set = board.title(side * 0.58, side * 0.3, 2, side * 0.2);
    let size = (set.size * if set.text.contains('\n') { 2.1 } else { 1.35 }).max(side * 0.19).min(side * 0.3);
    let outer = board.row(page, board.inside, middle(size * 0.24));
    draw(board, &outer, mark, size, colors);
    let words = board.column(&outer, HUGS, Flow { gap: side * 0.012, ..Flow::default() });
    let spacing = if is_wide(&set.text) { 0.04 } else { -0.015 };
    let line = Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint: colors.name };
    board.write(&words, line, json!({ "lineSpacing": 1.08, "letterSpacing": spacing }));
    tagline(board, &words, colors.name, side * 0.56, side * 0.038);
}

/// The mark in a round square, as an app has it.
pub fn tile(board: &mut Board<'_>, mark: &Mark) {
    let (page, side) = (board.page, board.side);
    board.ground(Paint::Paper);
    let outer = board.column(page, rect(0.0, 0.0, board.width, board.height), middle(side * 0.06));
    let size = side * 0.48;
    let its = Panel { paint: Some(Paint::Main), radius: size * 0.235, name: Some(board.called("Tile", "底板")) };
    let holder = board.panel(&outer, sized(size, size), middle(0.0), its);
    draw(board, &holder, mark, size * 0.58, grounds(board, true));
    below(board, &outer);
}

/// The name and the line under it, below something.
fn below(board: &mut Board<'_>, parent: &str) {
    let side = board.side;
    let words = board.column(parent, HUGS, centered(side * 0.018));
    name(board, &words, Paint::Ink, side * 0.8, side * 0.14);
    tagline(board, &words, Paint::Ink, side * 0.74, side * 0.04);
}

/// What a first letter stands in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Behind {
    Circle,
    Arch,
    Diamond,
}

/// The first letter in a plain figure.
pub fn letter(board: &mut Board<'_>, behind: Behind) {
    let (page, side, words) = (board.page, board.side, board.words);
    board.ground(Paint::Paper);
    let outer = board.column(page, board.inside, middle(side * 0.055));
    let size = side * 0.44;
    let mark = board.called("Mark", "图形");
    let holder = board.add("frame.add", json!({ "parent": outer, "name": mark, "frame": { "width": size, "height": size } }));
    let shown: String = words.title.trim().chars().next().unwrap_or('A').to_uppercase().collect();
    let outline = match behind {
        Behind::Circle => Outline::Ellipse,
        Behind::Arch => Outline::Path("M8 100L8 42C8 18.804 26.804 0 50 0C73.196 0 92 18.804 92 42L92 100Z"),
        Behind::Diamond => Outline::Path("M50 0L100 50L50 100L0 50Z"),
    };
    board.shape(&holder, rect(0.0, 0.0, size, size), Paint::Main, outline, Value::Null);
    let is_diamond = behind == Behind::Diamond;
    board.circle(&holder, (size * 0.84, size * if is_diamond { 0.16 } else { 0.12 }), size * 0.1, Paint::Accent, Value::Null);
    let low = if behind == Behind::Arch { size * 0.06 } else { 0.0 };
    let inner = board.row(&holder, rect(0.0, low, size, size), middle(0.0));
    let face = board.display(&shown);
    let first = json!({
        "parent": inner,
        "text": shown,
        "name": first_name(board.given.language),
        "fontFamily": face.family,
        "fontWeight": face.weight,
        "fontSize": round(size * if is_diamond { 0.44 } else { 0.56 }),
        "colorSwatch": board.swatch(board.on(Paint::Main)),
        "lineSpacing": 1.1,
    });
    board.add("text.add", first);
    below(board, &outer);
}

/// The name alone, with a dot after it.
pub fn word(board: &mut Board<'_>) {
    let (page, side, words) = (board.page, board.side, board.words);
    board.ground(Paint::Paper);
    let outer = board.column(page, board.inside, middle(side * 0.03));
    let set = board.title(side * 0.74, side * 0.4, 2, side * 0.26);
    // The dot goes with the last line, which may be the shorter one.
    let (over, last) = set.text.rsplit_once('\n').map_or((None, set.text.as_str()), |(over, last)| (Some(over), last));
    let name = board.column(&outer, HUGS, Flow::default());
    let its = json!({ "lineSpacing": 1.06, "letterSpacing": if is_wide(&words.title) { 0.02 } else { -0.03 } });
    let line = Line { role: Role::Title, text: last, face: set.face, size: set.size, paint: board.large(Paint::Paper) };
    if let Some(text) = over {
        board.write(&name, Line { text, ..line }, its.clone());
    }
    let row = board.row(&name, HUGS, Flow { align: Some("end"), gap: set.size * 0.06, ..Flow::default() });
    board.write(&row, line, also(its, over.is_some(), "name", board.called("Title 2", "标题 2")));
    let dot = set.size * 0.2;
    let low = board.column(&row, HUGS, Flow { pad: [0.0, 0.0, 0.0, dot], ..Flow::default() });
    let name = json!({ "name": board.called("Dot", "圆点") });
    board.shape(&low, sized(dot, dot), Paint::Accent, Outline::Ellipse, name);
    tagline(board, &outer, Paint::Ink, side * 0.74, side * 0.038);
}

/// The name between two lines in a ring, as on a stamp.
pub fn stamp(board: &mut Board<'_>, mark: &Mark) {
    let (page, side) = (board.page, board.side);
    board.ground(Paint::Paper);
    let (x, y) = (board.width / 2.0, board.height / 2.0);
    for (radius, thick) in [(0.4, 0.014), (0.372, 0.004)] {
        let line = ring(board, Paint::Main, side * thick, board.called("Ring", "圆环"));
        board.circle(page, (x, y), side * radius, None, line);
    }
    let across = side * 0.62;
    let outer = board.column(page, rect(x - across / 2.0, y - side * 0.32, across, side * 0.64), middle(side * 0.026));
    // The ring is narrower where the last line stands, the more so the higher all of it is.
    let one = board.title(across * 0.96, side * 0.314, 2, side * 0.14);
    let most = if one.text.contains('\n') { side * 0.105 } else { side * 0.14 };
    let set = board.title(across * 0.96, most * 2.24, 2, most);
    let high = side * 0.356 + set.size * 1.1 * set.text.split('\n').count() as f64;
    let ring = 2.0 * ((side * 0.365).powi(2) - (high / 2.0).powi(2)).max(0.0).sqrt();
    draw(board, &outer, mark, side * 0.19, grounds(board, false));
    let rule = sized(side * 0.42, side * 0.005);
    board.shape(&outer, rule, Paint::Main, Outline::Plain, Value::Null);
    name(board, &outer, board.large(Paint::Paper), across * 0.96, most);
    board.shape(&outer, rule, Paint::Main, Outline::Plain, Value::Null);
    tagline(board, &outer, Paint::Ink, (ring * 0.94).min(across * 0.8), side * 0.036);
}
