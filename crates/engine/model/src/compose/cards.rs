//! Arrangements for business cards: a name, what someone does, and how to reach them.

use serde_json::{Value, json};

use super::board::{Board, Flow, Line, Outline, across, also, fills, rect, sized};
use super::looks::Paint;
use super::parts::tiles;
use super::words::Role;

/// What someone does.
fn does<'a>(board: &Board<'a>) -> Option<&'a String> {
    board.words.subtitle.as_ref().or(board.words.kicker.as_ref())
}

/// Where they are from, and how to reach them.
fn lines<'a>(board: &Board<'a>) -> Vec<(Role, &'a String)> {
    let from = board.words.brand.iter().map(|text| (Role::Brand, text));
    from.chain(board.words.details.iter().take(4).map(|text| (Role::Detail, text))).collect()
}

fn reach(board: &mut Board<'_>, parent: &str, width: f64, size: f64) {
    let all = lines(board);
    if all.is_empty() {
        return;
    }
    let holder = board.column(parent, across(width), Flow { gap: size * 0.35, ..Flow::default() });
    for (role, text) in all {
        let line = Line { role, text, face: board.plain(text), size: board.fits(text, size, width, 1), paint: Paint::Ink };
        board.write(&holder, line, printed());
    }
}

/// A card is held in the hand: its letters are not those of a page seen on a phone.
fn printed() -> Value {
    json!({ "ignoredChecks": ["design.text-too-small"] })
}

const SPREAD: Flow = Flow { gap: 0.0, pad: [0.0; 4], align: None, distribute: Some("spaceBetween") };

/// The name large, everything at the left, much left free.
pub fn plain(board: &mut Board<'_>) {
    let (page, side, inside) = (board.page, board.side, board.inside);
    board.ground(Paint::Paper);
    board.shape(page, rect(0.0, 0.0, side * 0.03, board.height), Paint::Main, Outline::Plain, json!({ "name": board.called("Bar", "色条") }));
    let outer = board.column(page, rect(board.margin * 1.3, board.margin, inside.width, inside.height), SPREAD);
    let top = board.column(&outer, across(inside.width), Flow { gap: side * 0.02, ..Flow::default() });
    let set = board.title(inside.width * 0.72, side * 0.22, 1, side * 0.15);
    let title = Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint: board.large(Paint::Paper) };
    board.write(&top, title, json!({ "sizing": fills(), "lineSpacing": 1.2 }));
    if let Some(text) = does(board) {
        let size = board.fits(text, side * 0.052, inside.width, 1);
        board.write(&top, Line { role: Role::Subtitle, text, face: board.plain(text), size, paint: Paint::Ink }, printed());
    }
    reach(board, &outer, inside.width, side * 0.05);
}

/// Everything in the middle on the main color.
pub fn center(board: &mut Board<'_>) {
    let (page, side, inside) = (board.page, board.side, board.inside);
    board.ground(Paint::Main);
    let paint = board.on(Paint::Main);
    let outer = board.column(page, inside, Flow { align: Some("center"), distribute: Some("center"), gap: side * 0.045, ..Flow::default() });
    let set = board.title(inside.width * 0.8, side * 0.26, 1, side * 0.17);
    board.write(
        &outer,
        Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint },
        json!({ "sizing": fills(), "align": "center", "lineSpacing": 1.2 }),
    );
    if let Some(text) = does(board) {
        let size = board.fits(text, side * 0.052, inside.width, 1);
        board.write(&outer, Line { role: Role::Subtitle, text, face: board.plain(text), size, paint }, printed());
    }
    board.shape(&outer, sized(side * 0.12, (side * 0.006).max(2.0)), Paint::Accent, Outline::Plain, Value::Null);
    let last = lines(board).into_iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join("  ·  ");
    if !last.is_empty() {
        let size = board.fits(&last, side * 0.044, inside.width, 1);
        board.write(&outer, Line { role: Role::Detail, text: &last, face: board.plain(&last), size, paint }, printed());
    }
}

/// A pattern at the right, the words at the left.
pub fn pattern(board: &mut Board<'_>) {
    let (page, side, margin, width, height) = (board.page, board.side, board.margin, board.width, board.height);
    board.ground(Paint::Paper);
    let cell = (height / 3.0).min(width * 0.2);
    tiles(board, rect(width - 2.0 * cell, 0.0, 2.0 * cell, height), [Paint::Accent, Paint::Soft, Paint::Main], 2, 4);
    let room = width - 2.0 * cell - 2.0 * margin;
    let outer = board.column(page, rect(margin, margin, room, board.inside.height), SPREAD);
    let top = board.column(&outer, across(room), Flow { gap: side * 0.02, ..Flow::default() });
    let set = board.title(room, side * 0.3, 2, side * 0.13);
    let title = Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint: board.large(Paint::Paper) };
    board.write(&top, title, json!({ "sizing": fills(), "lineSpacing": 1.15 }));
    if let Some(text) = does(board) {
        let line = Line { role: Role::Subtitle, text, face: board.plain(text), size: board.fits(text, side * 0.05, room, 2), paint: Paint::Ink };
        board.write(&top, line, also(printed(), true, "sizing", fills()));
    }
    reach(board, &outer, room, side * 0.046);
}
