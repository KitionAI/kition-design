//! Arrangements for posters, posts, covers and invitations: each draws the same words its own way, on any size.

use std::f64::consts::PI;

use serde_json::{Value, json};

use super::board::{Board, Flow, HUGS, Line, Outline, Panel, Sides, across, also, fills, rect, sized};
use super::letters::{lines_at, round, width_of};
use super::looks::Paint;
use super::parts::{Head, facts, facts_height, head, middled, pill, tiles};
use super::words::{Role, count_name};

/// Layers that go over the edge of the page on purpose, with their name.
fn beyond(name: &str) -> Value {
    json!({ "name": name, "ignoredChecks": ["design.outside-page"] })
}

fn named(name: &str) -> Value {
    json!({ "name": name })
}

/// The first at one end, the last at the other.
const SPREAD: Flow = Flow { gap: 0.0, pad: [0.0; 4], align: None, distribute: Some("spaceBetween") };
/// Words at the left and a button at the right.
const fn apart(align: &'static str, gap: f64) -> Flow {
    Flow { gap, pad: [0.0; 4], align: Some(align), distribute: Some("spaceBetween") }
}

const fn middle(gap: f64) -> Flow {
    Flow { gap, pad: [0.0; 4], align: Some("center"), distribute: Some("center") }
}

/// A sun at the edge, the words below it, the facts in a bar.
pub fn sunrise(board: &mut Board<'_>) {
    let Board { page, words, width, height, side, margin, body, wide, inside, .. } = *board;
    board.ground(Paint::Paper);
    let radius = if wide { height * 0.46 } else { side * 0.33 };
    let (x, y) = if wide { (width - radius * 0.62, height * 0.36) } else { (width - radius * 0.72, radius * 0.42) };
    let sun = beyond(board.called("Sun", "太阳"));
    board.circle(page, (x, y), radius, Paint::Accent, sun);
    board.picture(rect(x - radius, y - radius, 2.0 * radius, 2.0 * radius), radius, json!({ "ignoredChecks": ["design.outside-page"] }));
    let room = if wide { inside.width.min(width - radius * 1.62 - margin * 1.3) } else { inside.width };
    let top = if wide { margin } else { y + radius + margin * 0.35 };
    let has_bar = !board.facts.is_empty() || words.action.is_some();
    let pad = body * 1.05;
    let most = if wide { 2 } else { 4 };
    let bar = if has_bar { facts_height(board, room - 2.0 * pad, most) + 2.0 * pad } else { 0.0 };
    let flow = Flow { distribute: Some(if wide { "spaceBetween" } else { "end" }), gap: margin * 0.55, ..Flow::default() };
    let outer = board.column(page, rect(margin, top, room, height - margin - top), flow);
    head(board, &outer, Head::on(Paint::Paper, room, height - margin - top - bar - margin * 0.55).title(board.large(Paint::Paper)).most(side * 0.24));
    if !has_bar {
        return;
    }
    let flow = Flow { pad: [pad; 4], ..apart("center", body) };
    let holder = board.panel(&outer, across(room), flow, Panel { paint: Some(Paint::Main), radius: side * 0.026, name: None });
    facts(board, &holder, board.on(Paint::Main), room - 2.0 * pad - board.button_room(), most, false);
    pill(board, &holder, Paint::Accent);
}

/// Three bands: the title, a pattern, the facts.
pub fn bands(board: &mut Board<'_>) {
    const PAINTS: [Paint; 3] = [Paint::Accent, Paint::Soft, Paint::Main];
    let Board { page, width, height, margin, body, wide, inside, .. } = *board;
    board.ground(Paint::Paper);
    if wide {
        let cell = height / 2.0;
        let columns = round((round(cell) * 2.0).min(width * 0.42) / cell).max(1.0);
        let place = rect(width - columns * cell, 0.0, columns * cell, height);
        if !board.picture(place, 0.0, Value::Null) {
            tiles(board, place, PAINTS, columns as usize, 5);
        }
        let room = width - columns * cell - 2.0 * margin;
        let outer = board.column(page, rect(margin, margin, room, inside.height), SPREAD);
        head(board, &outer, Head::on(Paint::Paper, room, inside.height - facts_height(board, room, 2) - body).title(board.large(Paint::Paper)));
        facts(board, &outer, Paint::Ink, room, 2, false);
        return;
    }
    let cell = width / 4.0;
    let share = height / width;
    let rows = if share > 1.6 {
        3.0
    } else if share > 1.2 {
        2.0
    } else {
        1.0
    };
    let low = (facts_height(board, inside.width, 4) + margin * 1.7).max(height * 0.16);
    let band = height - low - rows * cell;
    let place = rect(0.0, band, width, rows * cell);
    if !board.picture(place, 0.0, Value::Null) {
        tiles(board, place, PAINTS, 4, 3);
    }
    board.shape(page, rect(0.0, height - low, width, low), Paint::Ink, Outline::Plain, Value::Null);
    let outer = board.column(page, rect(margin, margin, inside.width, band - margin * 1.6), Flow { distribute: Some("center"), ..Flow::default() });
    head(board, &outer, Head::on(Paint::Paper, inside.width, band - margin * 1.6).title(board.large(Paint::Paper)));
    let foot = board.row(page, rect(margin, height - low, inside.width, low), apart("center", body));
    facts(board, &foot, board.on(Paint::Ink), inside.width - board.button_room(), 4, false);
    pill(board, &foot, Paint::Accent);
}

/// One color, and the title as large as the page.
pub fn loud(board: &mut Board<'_>) {
    let Board { page, words, height, side, margin, body, inside, wide, .. } = *board;
    board.ground(Paint::Main);
    let paint = board.on(Paint::Main);
    let outer = board.column(page, inside, SPREAD);
    let top = board.row(&outer, across(inside.width), apart("center", 0.0));
    board.facts.retain(|(role, _)| *role != Role::Brand);
    let ends = [(Role::Kicker, words.kicker.as_ref()), (Role::Brand, words.brand.as_ref())];
    for (role, text) in ends.into_iter().filter_map(|(role, text)| Some((role, text?))) {
        board.write(&top, Line { role, text, face: board.bold(text), size: body, paint }, Value::Null);
    }
    let most = if wide {
        1
    } else if height < side * 1.05 {
        2
    } else {
        3
    };
    let said = facts_height(board, inside.width - board.button_room(), most);
    let low = said + if words.subtitle.is_some() { body * 2.6 } else { 0.0 } + margin;
    let set = board.title(inside.width, inside.height - low - body * 2.6, 4, f64::INFINITY);
    board.write(
        &outer,
        Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint },
        json!({ "sizing": fills(), "lineSpacing": 1.08 }),
    );
    let foot = board.column(&outer, across(inside.width), Flow { gap: body * 0.8, ..Flow::default() });
    let rule = json!({ "sizing": fills(), "name": board.called("Rule", "分隔线") });
    board.shape(&foot, sized(inside.width, round(side * 0.004).max(2.0)), paint, Outline::Plain, rule);
    let last = board.row(&foot, across(inside.width), apart("end", body));
    let room = inside.width - board.button_room();
    let column = board.column(&last, across(room), Flow { gap: body * 0.4, ..Flow::default() });
    if let Some(text) = &words.subtitle {
        let line = Line { role: Role::Subtitle, text, face: board.plain(text), size: board.fits(text, body * 1.15, room, 2), paint };
        board.write(&column, line, json!({ "sizing": fills(), "lineSpacing": 1.4 }));
    }
    facts(board, &column, paint, room, most, false);
    let button = if board.first(Paint::Main, &[Paint::Accent]) == Paint::Accent { Paint::Accent } else { Paint::Paper };
    pill(board, &last, button);
}

/// A card with a fine line around it, everything in the middle.
pub fn invitation(board: &mut Board<'_>) {
    let Board { page, words, width, height, side, margin, tall, .. } = *board;
    board.ground(Paint::Main);
    let edge = margin * 0.7;
    let card = named(board.called("Card", "卡片"));
    board.shape(page, rect(edge, edge, width - 2.0 * edge, height - 2.0 * edge), Paint::Paper, Outline::Round(side * 0.02), card);
    let inner = edge + side * 0.022;
    let line = ring(board, Paint::Accent, (side * 0.002).max(1.5), board.called("Fine line", "细线"));
    board.shape(page, rect(inner, inner, width - 2.0 * inner, height - 2.0 * inner), None, Outline::Round(side * 0.012), line);
    let pad = inner + margin * if tall { 0.75 } else { 0.55 };
    let room = rect(pad, pad, width - 2.0 * pad, height - 2.0 * pad);
    if !tall {
        board.settle(room.height - margin, room.width);
    }
    let body = board.body;
    let outer = board.column(page, room, middle(margin * if tall { 0.62 } else { 0.4 }));
    let button = if words.action.is_some() { body * 2.4 } else { 0.0 };
    let low = facts_height(board, room.width, 3) + button + margin * if tall { 2.2 } else { 1.3 };
    let above = if tall { side * 0.1 } else { 0.0 };
    if tall {
        flower(board, &outer, above);
    }
    head(board, &outer, Head::on(Paint::Paper, room.width, room.height - low - above).centered().title(board.large(Paint::Paper)).most(side * 0.2));
    let rule = named(board.called("Short rule", "短线"));
    board.shape(&outer, sized(side * 0.08, (side * 0.003).max(2.0)), Paint::Accent, Outline::Plain, rule);
    facts(board, &outer, Paint::Ink, room.width, 3, true);
    pill(board, &outer, Paint::Main);
}

/// What draws a line in a brand color around a shape, with its name.
pub(super) fn ring(board: &Board<'_>, paint: Paint, width: f64, name: &str) -> Value {
    let color = board.given.look.colors.of(paint).to_string();
    json!({ "strokeSwatch": board.swatch(paint), "stroke": { "width": width, "color": { "rgb": color } }, "name": name })
}

/// A small flower of eight leaves.
fn flower(board: &mut Board<'_>, parent: &str, size: f64) {
    let holder =
        board.add("frame.add", json!({ "parent": parent, "frame": { "width": size, "height": size }, "name": board.called("Flower", "花") }));
    for turn in [0.0, 45.0, 90.0, 135.0] {
        board.shape(&holder, rect(size * 0.4, 0.0, size * 0.2, size), Paint::Accent, Outline::Ellipse, json!({ "rotation": turn }));
    }
    board.circle(&holder, (size / 2.0, size / 2.0), size * 0.09, Paint::Paper, Value::Null);
}

/// The first line of the title in a colored label over the rest of it.
pub fn label(board: &mut Board<'_>) {
    let Board { page, words, width, height, side, margin, body, inside, wide, .. } = *board;
    board.ground(Paint::Paper);
    let paint = board.on(Paint::Paper);
    let radius = side * if wide { 0.34 } else { 0.4 };
    let circle = beyond(board.called("Circle", "圆"));
    board.circle(page, (width - radius * 0.35, height - radius * 0.2), radius, Paint::Soft, circle);
    // Beside the facts, which take up to seven tenths of the width.
    let small = beyond(board.called("Small circle", "小圆"));
    board.circle(page, (width - radius * 0.62, height - radius * 0.02), radius * 0.4, Paint::Accent, small);
    let most = if wide { 2 } else { 4 };
    let low = facts_height(board, inside.width * 0.7, most) + margin;
    let outer = board.column(page, inside, SPREAD);
    let set = board.title(inside.width * 0.94, inside.height - low - body * if wide { 2.6 } else { 6.0 }, 3, side * 0.2);
    let (first, rest) = set.text.split_once('\n').map_or((set.text.as_str(), None), |(first, rest)| (first, Some(rest)));
    let top = board.column(&outer, across(inside.width), Flow { gap: set.size * 0.16, ..Flow::default() });
    // On a flat page the title is not large, and nothing over or under it may be larger.
    let (over, under) = (body.min(set.size * 0.5), (body * 1.25).min(set.size * 0.62));
    if let Some((role, text)) = words.over() {
        board.write(&top, Line { role, text, face: board.bold(text), size: over, paint }, Value::Null);
    }
    let flow = Flow { pad: [set.size * 0.2, set.size * 0.04, set.size * 0.2, set.size * 0.1], ..Flow::default() };
    let lit = Panel { paint: Some(Paint::Main), radius: set.size * 0.14, name: Some(board.called("Label", "标签")) };
    let lit = board.panel(&top, HUGS, flow, lit);
    let title = Line { role: Role::Title, text: first, face: set.face, size: set.size, paint: board.on(Paint::Main) };
    board.write(&lit, title, json!({ "lineSpacing": 1.12 }));
    if let Some(text) = rest {
        let more = json!({ "lineSpacing": 1.12, "name": board.called("Title 2", "标题 2") });
        board.write(&top, Line { text, paint, ..title }, more);
    }
    if let Some(text) = &words.subtitle {
        let line = Line { role: Role::Subtitle, text, face: board.plain(text), size: board.fits(text, under, inside.width, 2), paint };
        board.write(&top, line, json!({ "sizing": fills(), "lineSpacing": 1.45 }));
    }
    let foot = board.column(&outer, across(inside.width * 0.7), Flow { gap: body * 0.7, ..Flow::default() });
    facts(board, &foot, paint, inside.width * 0.7, most, false);
    pill(board, &foot, Paint::Main);
}

/// Hills in the colors of the look, and the words in the sky.
pub fn hills(board: &mut Board<'_>) {
    const HILLS: [(f64, Paint, &str, f64); 3] = [
        (0.52, Paint::Main, "M0 210C140 90 260 60 400 150C520 226 640 210 760 110C860 30 940 40 1000 80L1000 400L0 400Z", 0.45),
        (0.62, Paint::Main, "M0 120C160 40 300 60 450 150C620 250 800 220 1000 90L1000 400L0 400Z", 1.0),
        (0.78, Paint::Ink, "M0 60C220 160 420 170 620 100C780 44 900 40 1000 70L1000 400L0 400Z", 1.0),
    ];
    let Board { page, width, height, side, margin, body, inside, wide, .. } = *board;
    board.ground(Paint::Soft);
    let sun = named(board.called("Sun", "太阳"));
    board.circle(page, (width * 0.78, height * if wide { 0.3 } else { 0.5 }), side * 0.12, Paint::Accent, sun);
    for (top, paint, d, opacity) in HILLS {
        let more = json!({ "opacity": opacity, "name": board.called("Hill", "山") });
        board.shape(page, rect(0.0, height * top, width, height * (1.0 - top)), paint, Outline::PathIn(d, 1000.0, 400.0), more);
    }
    let room = if wide { inside.width * 0.62 } else { inside.width };
    let sky = rect(margin, margin, room, height * if wide { 0.6 } else { 0.46 });
    let outer = board.column(page, sky, Flow { gap: margin * 0.4, ..Flow::default() });
    let title = board.first(Paint::Soft, &[Paint::Main]);
    head(board, &outer, Head::on(Paint::Soft, room, height * if wide { 0.44 } else { 0.32 }).title(title).most(side * 0.2));
    let foot = board.row(page, rect(margin, height * 0.84, inside.width, height * 0.16 - margin * 0.4), apart("center", body));
    facts(board, &foot, board.on(Paint::Ink), inside.width - board.button_room(), if wide { 1 } else { 2 }, false);
    pill(board, &foot, Paint::Accent);
}

/// A star of sixteen points, in 100 × 100.
fn burst() -> String {
    let point = |at: u32| {
        let (turn, radius) = (f64::from(at) * PI / 16.0, if at % 2 == 1 { 42.0 } else { 50.0 });
        let told = |value: f64| round(value * 100.0) / 100.0;
        format!("{}{} {}", if at == 0 { 'M' } else { 'L' }, told(50.0 + radius * turn.sin()), told(50.0 - radius * turn.cos()))
    };
    (0..32).map(point).chain(["Z".to_owned()]).collect()
}

/// A number that is the message: a price, a share, a date.
pub fn figure(board: &mut Board<'_>) {
    let Board { page, words, width, height, side, margin, body, inside, wide, .. } = *board;
    let number = words.figure.as_ref().unwrap_or(&words.title);
    // The number has its place, and who it is from is not said on it.
    board.facts.retain(|(role, _)| *role == Role::Detail);
    board.facts.extend(words.brand.as_ref().map(|text| (Role::Brand, text)));
    board.ground(Paint::Accent);
    let paint = board.on(Paint::Accent);
    let said = facts_height(board, inside.width, 2);
    let button = if words.action.is_some() { body * 2.6 } else { 0.0 };
    // On a flat page the star has the right side, and the title ends before it.
    let (across_title, down_title) =
        if wide { (width - 2.2 * margin - height * 0.98 * 0.96, inside.height * 0.55) } else { (inside.width, height * 0.17) };
    let set = board.title(across_title, down_title, 2, side * 0.16);
    let title_lines = set.text.split('\n').count() as f64;
    let above = margin + set.size * 1.1 * title_lines + if words.subtitle.is_some() { body * 2.3 } else { 0.0 } + body * 0.6;
    let between = if said > 0.0 && button > 0.0 { body * 0.6 } else { 0.0 };
    let below = margin * 0.8 + said + button + between + body * 0.6;
    let size = if wide { height * 0.98 } else { (width * 0.9).min(height - above - below) };
    let (x, y) = if wide { (width - margin - size * 0.46, height / 2.0) } else { (width / 2.0, above + (height - above - below) / 2.0) };
    let place = rect(x - size / 2.0, y - size / 2.0, size, size);
    let star = json!({ "rotation": 6, "name": board.called("Burst", "星芒") });
    board.shape(page, place, Paint::Main, Outline::Path(&burst()), star);
    let face = board.display(number);
    let letters = (size * 0.68 / width_of(number, face.family, 0.0)).min(size * 0.42);
    let badge = board.named_column(page, place, middle(body * 0.1), board.called("Number", "数字"));
    let light = board.on(Paint::Main);
    if let Some(text) = &words.kicker {
        board.write(&badge, Line { role: Role::Kicker, text, face: board.bold(text), size: body * 1.1, paint: light }, Value::Null);
    }
    board.write(&badge, Line { role: Role::Figure, text: number, face, size: letters, paint: light }, json!({ "lineSpacing": 1.05 }));
    let room = if wide { place.x - margin * 1.2 } else { inside.width };
    let flow = Flow {
        distribute: Some(if wide { "center" } else { "start" }),
        align: Some(if wide { "start" } else { "center" }),
        gap: body * 0.5,
        ..Flow::default()
    };
    let top = board.column(page, rect(margin, margin, room, if wide { inside.height } else { place.y - margin }), flow);
    let title = Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint };
    board.write(&top, title, middled(json!({ "sizing": fills(), "lineSpacing": 1.1 }), !wide));
    if let Some(text) = &words.subtitle {
        let line = Line { role: Role::Subtitle, text, face: board.plain(text), size: board.fits(text, body * 1.15, room, 2), paint };
        board.write(&top, line, middled(json!({ "sizing": fills(), "lineSpacing": 1.4 }), !wide));
    }
    let foot = if wide {
        top
    } else {
        let low = y + size / 2.0;
        let flow = Flow { align: Some("center"), distribute: Some("end"), gap: body * 0.6, ..Flow::default() };
        board.column(page, rect(margin, low, inside.width, height - margin * 0.8 - low), flow)
    };
    facts(board, &foot, paint, room, 2, !wide);
    pill(board, &foot, Paint::Ink);
}

/// The title and numbered points.
pub fn list(board: &mut Board<'_>) {
    let Board { page, words, width, height, side, margin, body, inside, wide, .. } = *board;
    board.ground(Paint::Paper);
    let points: Vec<&String> = words.details.iter().take(if wide { 4 } else { 6 }).collect();
    let bar = named(board.called("Bar", "色条"));
    board.shape(page, rect(0.0, 0.0, width, (side * 0.018).max(8.0)), Paint::Main, Outline::Plain, bar);
    let (left, right) = if wide { (inside.width * 0.44, inside.width * 0.5) } else { (inside.width, inside.width) };
    let above = if wide { inside.height } else { inside.height * if points.len() > 4 { 0.34 } else { 0.42 } };
    let flow = Flow { distribute: Some(if wide { "spaceBetween" } else { "start" }), gap: body, ..Flow::default() };
    let upper = board.column(page, rect(margin, margin * 1.1, left, above), flow);
    let button = if words.action.is_some() && wide { body * 3.0 } else { 0.0 };
    head(board, &upper, Head::on(Paint::Paper, left, above - button).title(board.large(Paint::Paper)));
    if wide {
        pill(board, &upper, Paint::Accent);
    }
    let start = if wide { margin } else { margin * 1.1 + above + body * 0.4 };
    let brand = words.brand.as_ref().filter(|_| words.kicker.is_some());
    let has_foot = !wide && (words.action.is_some() || brand.is_some());
    let end = height - margin - if has_foot { body * 2.8 } else { 0.0 };
    let row = ((end - start) / points.len().max(1) as f64).min(side * if wide { 0.19 } else { 0.17 });
    let size = (body * 1.15).min(row * 0.36);
    let place = rect(if wide { width - margin - right } else { margin }, start, right, end - start);
    let flow = Flow { distribute: Some(if wide { "center" } else { "start" }), ..Flow::default() };
    let lower = board.named_column(page, place, flow, board.called("Points", "要点"));
    let zh = board.given.language == "zh";
    for (at, point) in points.into_iter().enumerate() {
        let name = if zh { format!("第{}条", at + 1) } else { format!("Point {}", at + 1) };
        let flow = Flow { align: Some("center"), gap: size * 0.9, ..Flow::default() };
        let line = board.panel(&lower, sized(right, row), flow, Panel { name: Some(&name), ..Panel::default() });
        let dot = (row * 0.62).min(side * 0.16 * 0.7);
        let ground = if at % 2 == 1 { Paint::Soft } else { Paint::Accent };
        let mark = Panel { paint: Some(ground), radius: dot / 2.0, name: Some(board.called("Count", "序号")) };
        let mark = board.panel(&line, sized(dot, dot), middle(0.0), mark);
        let count = json!({
            "parent": mark,
            "text": (at + 1).to_string(),
            "name": count_name(board.given.language),
            "fontFamily": "Inter",
            "fontWeight": 800,
            "fontSize": round(dot * 0.46),
            "colorSwatch": board.swatch(board.on(ground)),
            "ignoredChecks": ["design.text-too-small"],
        });
        board.add("text.add", count);
        let letters = board.fits(point, size, right - dot - size, 2);
        let point = Line { role: Role::Detail, text: point, face: board.plain(point), size: letters, paint: Paint::Ink };
        board.write(&line, point, json!({ "sizing": fills(), "lineSpacing": 1.35 }));
    }
    if has_foot {
        let place = Sides { height: None, ..rect(margin, height - margin - body * 1.9, inside.width, 0.0).into() };
        let foot = board.row(page, place, apart("center", 0.0));
        pill(board, &foot, Paint::Main);
        if let Some(text) = brand {
            board.write(&foot, Line { role: Role::Brand, text, face: board.bold(text), size: body, paint: Paint::Ink }, Value::Null);
        }
    }
}

/// Words someone said.
pub fn quote(board: &mut Board<'_>) {
    const MARKS: &str =
        "M8 100L8 58C8 26 24 6 46 0L46 18C36 22 30 32 30 44L46 44L46 100ZM56 100L56 58C56 26 72 6 94 0L94 18C84 22 78 32 78 44L94 44L94 100Z";
    let Board { page, words, height, side, margin, body, inside, .. } = *board;
    board.ground(Paint::Soft);
    let paint = board.on(Paint::Soft);
    let size = side * 0.2;
    let marks = if board.first(Paint::Soft, &[Paint::Accent, Paint::Main]) == Paint::Accent { Paint::Accent } else { Paint::Main };
    let name = named(board.called("Quote mark", "引号"));
    board.shape(page, rect(margin, margin, size, size * 0.8), marks, Outline::Path(MARKS), name);
    let top = margin + size * 0.8 + margin * 0.5;
    let set = board.title(inside.width, height - margin - top - body * 3.4, 5, side * 0.13);
    let outer = board.column(page, rect(margin, top, inside.width, height - margin - top), SPREAD);
    board.write(
        &outer,
        Line { role: Role::Title, text: &set.text, face: set.face, size: set.size, paint },
        json!({ "sizing": fills(), "lineSpacing": 1.28 }),
    );
    let foot = board.row(&outer, across(inside.width), Flow { gap: body * 0.8, align: Some("center"), ..Flow::default() });
    let rule = named(board.called("Short rule", "短线"));
    board.shape(&foot, sized(side * 0.07, (side * 0.004).max(2.0)), Paint::Main, Outline::Plain, rule);
    if let Some(text) = words.brand.as_ref().or(words.subtitle.as_ref()).or(words.details.first()) {
        let role = if words.brand.is_some() { Role::Brand } else { Role::Subtitle };
        board.write(&foot, Line { role, text, face: board.bold(text), size: body, paint }, Value::Null);
    }
}

/// An arch, as of a door, with the words in it.
pub fn arch(board: &mut Board<'_>) {
    /// How far the curve of a quarter of a circle pulls, in radii.
    const PULL: f64 = 0.552_284_749_830_793_4;
    let Board { page, words, width, height, side, margin, wide, .. } = *board;
    board.ground(Paint::Soft);
    let size = if wide { (width * 0.66).min(height * 1.5) } else { width * 0.8 };
    let (left, top) = ((width - size) / 2.0, height * if wide { 0.07 } else { 0.075 });
    let (edge_name, name) = (board.called("Arch edge", "拱门边"), board.called("Arch", "拱门"));
    let mut door = |inset: f64, paint: Paint, name: &'static str| {
        let place = rect(left + inset, top + inset, size - 2.0 * inset, height - top - inset);
        let (w, h) = (place.width, place.height);
        let half = w / 2.0;
        let rise = if wide { half.min(h * 0.5) } else { half };
        let told = |points: &[f64]| points.iter().map(|one| (round(one * 1000.0) / 1000.0).to_string()).collect::<Vec<_>>().join(" ");
        let first = told(&[0.0, rise - PULL * rise, half - PULL * half, 0.0, half, 0.0]);
        let second = told(&[half + PULL * half, 0.0, w, rise - PULL * rise, w, rise]);
        let d = format!("M{}L{}C{first}C{second}L{}Z", told(&[0.0, h]), told(&[0.0, rise]), told(&[w, h]));
        board.shape(page, place, paint, Outline::PathIn(&d, w, h), named(name));
    };
    door(0.0, Paint::Accent, edge_name);
    door(side * 0.022, Paint::Paper, name);
    let room = size * if wide { 0.66 } else { 0.74 };
    let start = top + if wide { height * 0.12 } else { size * 0.24 };
    let flowers = height / width > 1.2;
    let free = height - start - margin * if wide { 0.5 } else { 1.0 };
    board.settle(free - if flowers { side * 0.16 } else { 0.0 }, room);
    let body = board.body;
    let outer = board.column(page, rect((width - room) / 2.0, start, room, free), middle(body * if wide { 0.5 } else { 1.1 }));
    let most = if wide { 2 } else { 3 };
    let button = if words.action.is_some() { body * 2.4 } else { 0.0 };
    let low = facts_height(board, room, most) + button + body * if wide { 1.0 } else { 3.0 };
    let above = if flowers { side * 0.09 } else { 0.0 };
    if flowers {
        flower(board, &outer, above);
    }
    head(board, &outer, Head::on(Paint::Paper, room, free - low - above).centered().title(board.large(Paint::Paper)).most(side * 0.19));
    facts(board, &outer, Paint::Ink, room, most, true);
    pill(board, &outer, Paint::Main);
}

/// Plain figures over the words.
pub fn blocks(board: &mut Board<'_>) {
    let Board { page, width, height, margin, body, wide, .. } = *board;
    board.ground(Paint::Main);
    let paint = board.on(Paint::Main);
    let cell = if wide { (height / 2.0).min(width * 0.265) } else { width / 3.0 };
    let rows = if height / width > 1.2 { 2.0 } else { 1.0 };
    let place = if wide { rect(0.0, 0.0, 2.0 * cell, height) } else { rect(0.0, 0.0, width, rows * cell) };
    if !board.picture(place, 0.0, Value::Null) {
        tiles(board, place, [Paint::Paper, Paint::Accent, Paint::Soft], if wide { 2 } else { 3 }, if wide { 11 } else { 8 });
    }
    let (x, y) = if wide { (2.0 * cell + margin, margin) } else { (margin, rows * cell + margin * 0.8) };
    let room = rect(x, y, width - margin - x, height - margin - y);
    let most = if wide { 2 } else { 3 };
    let outer = board.column(page, room, SPREAD);
    let low = facts_height(board, room.width, most) + body;
    let kicker = board.first(Paint::Main, &[Paint::Accent]);
    head(board, &outer, Head::on(Paint::Main, room.width, room.height - low).title(paint).kicker(kicker));
    let foot = board.row(&outer, across(room.width), apart("end", body));
    facts(board, &foot, paint, room.width - board.button_room(), most, false);
    pill(board, &foot, Paint::Paper);
}

/// The picture behind everything, darker where the words are.
pub fn photo(board: &mut Board<'_>) {
    let Board { page, words, width, height, side, margin, body, inside, wide, .. } = *board;
    board.ground(Paint::Ink);
    board.picture(rect(0.0, 0.0, width, height), 0.0, Value::Null);
    let room = if wide { inside.width * 0.58 } else { inside.width };
    let button = if words.action.is_some() { body * 2.6 } else { 0.0 };
    let low = facts_height(board, room, 3) + button + body * 1.4;
    let free = (inside.height - low).min(height * 0.55);
    // Dark enough for white letters from where the words begin, on any picture.
    let set = board.title(room, free, 3, side * 0.17);
    let title = set.size * 1.12 * set.text.split('\n').count() as f64;
    let begins = (1.0 - (margin + low + title + body * if words.subtitle.is_some() { 5.0 } else { 2.4 }) / height).max(0.12);
    let dark = |(position, alpha): (f64, f64)| json!({ "position": position, "color": { "rgb": "#000000", "alpha": alpha } });
    let (angle, stops) = if wide {
        (0, [(0.0, 0.76), (0.55, 0.64), (1.0, 0.08)].map(dark).to_vec())
    } else {
        (90, [(0.0, 0.06), (begins * 0.55, 0.12), (begins, 0.6), (1.0, 0.8)].map(dark).to_vec())
    };
    let gradient = json!({ "angle": angle, "stops": stops });
    let shade = json!({
        "parent": page,
        "name": board.called("Shade", "压暗"),
        "frame": { "x": 0, "y": 0, "width": width, "height": height },
        "fill": { "gradient": gradient },
    });
    board.add("shape.add", shade);
    let flow = Flow { distribute: Some("end"), gap: body * 0.9, ..Flow::default() };
    let outer = board.column(page, rect(margin, margin, room, inside.height), flow);
    let at = board.steps.len();
    head(board, &outer, Head::on(Paint::Ink, room, free).most(side * 0.17));
    facts(board, &outer, board.on(Paint::Ink), room, 3, false);
    // Words on a picture are white whatever the look is.
    for step in board.steps.iter_mut().skip(at).filter(|step| step.command == "text.add") {
        step.params = also(step.params.take(), true, "color", json!({ "rgb": "#FFFFFF" }));
        if let Some(params) = step.params.as_object_mut() {
            params.remove("colorSwatch");
        }
    }
    pill(board, &outer, Paint::Accent);
}

/// The picture in a window, the words below or beside it.
pub fn gallery(board: &mut Board<'_>) {
    let Board { page, width, height, side, margin, inside, wide, tall, .. } = *board;
    board.ground(Paint::Paper);
    let edge = margin * 0.6;
    let view = if wide {
        rect(width * 0.52, edge, width * 0.48 - edge, height - 2.0 * edge)
    } else {
        rect(edge, edge, width - 2.0 * edge, height * if tall { 0.54 } else { 0.46 })
    };
    let ground = named(board.called("Picture ground", "图片底"));
    board.shape(page, view, Paint::Soft, Outline::Round(side * 0.03), ground);
    board.picture(view, side * 0.03, Value::Null);
    let top = if wide { margin } else { view.y + view.height + margin * 0.6 };
    let room = rect(margin, top, if wide { view.x - margin * 1.7 } else { inside.width }, height - margin - top);
    if !tall {
        board.settle(room.height, room.width);
    }
    let body = board.body;
    // A square page has half its height for the words, and less for facts.
    let most = if tall { 3 } else { 2 };
    let outer = board.column(page, room, SPREAD);
    // Facts that would break beside the button lie over it.
    let beside = room.width - board.button_room();
    let stacked =
        board.words.action.is_some() && board.facts.iter().take(most).any(|(role, one)| lines_at(one, board.fact_size(*role), beside, "") > 1.0);
    let (long, button) = if stacked { (room.width, body * 3.0) } else { (beside, 0.0) };
    let low = facts_height(board, long, most) + button + body;
    head(board, &outer, Head::on(Paint::Paper, room.width, room.height - low).title(board.large(Paint::Paper)).most(side * 0.15));
    let foot = if stacked {
        board.column(&outer, across(room.width), Flow { gap: body * 0.7, ..Flow::default() })
    } else {
        board.row(&outer, across(room.width), apart("end", body))
    };
    facts(board, &foot, Paint::Ink, long, most, false);
    pill(board, &foot, Paint::Accent);
}
