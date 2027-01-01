//! Refit continuous rows of painted rectangles after block placement. A frame can
//! stretch independently of its contents, and an entire pattern can be one block.
//! Keep the solved height and vertical placement in both cases.

use super::{Bounds, Kind, Layer, ObjectId, Placed, Plan, Point, Size, To, by, gives, overlap, painted};

fn visible(item: &Placed<'_>) -> bool {
    !item.layer.hidden && item.layer.opacity > 0.0 && item.size.width > 0.0 && item.size.height > 0.0
}

// A square with four fully rounded corners is a disc even with rectangular geometry.
fn rectangle(item: &Placed<'_>) -> bool {
    gives(item.layer) && item.layer.corners.iter().any(|corner| *corner < item.size.width.min(item.size.height) / 2.0)
}

fn tile(item: &Placed<'_>) -> bool {
    let layer = item.layer;
    layer.kind == Kind::Shape && layer.rotation == 0.0 && layer.words.is_none() && rectangle(item) && painted(layer)
}

fn right(item: &Placed<'_>) -> f64 {
    item.position.x + item.size.width
}

fn bottom(item: &Placed<'_>) -> f64 {
    item.position.y + item.size.height
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= by::SEAM
}

/// Only accept a row with no missing, overlapping or deliberately separated cells.
fn continuous(row: &[&Placed<'_>], width: f64) -> bool {
    let [first, .., last] = row else { return false };
    near(first.position.x, 0.0) && near(right(last), width) && row.iter().zip(row.iter().skip(1)).all(|(a, b)| near(right(a), b.position.x))
}

/// A path covering a tile goes with its edges. A figure inside it keeps its
/// proportions, including the spacing of the parts of a multi-layer figure.
fn on_tile(item: &Placed<'_>, tile: &Placed<'_>, target: To) -> Option<To> {
    if item.layer.kind != Kind::Shape || item.layer.words.is_some() || item.layer.rotation != 0.0 {
        return None;
    }
    let dx = item.position.x - tile.position.x;
    let dy = item.position.y - tile.position.y;
    if dx < -by::SEAM || dy < -by::SEAM || dx + item.size.width > tile.size.width + by::SEAM || dy + item.size.height > tile.size.height + by::SEAM {
        return None;
    }
    let path = item.layer.geometry.as_ref().is_some_and(|shape| shape.get("paths").is_some());
    if item.layer.id == tile.layer.id || ((path || rectangle(item)) && item.position == tile.position && item.size == tile.size) {
        return Some(target);
    }
    let scale = (target.size.width / tile.size.width).min(target.size.height / tile.size.height);
    let position = Point {
        x: target.position.x + target.size.width / 2.0 + (dx - tile.size.width / 2.0) * scale,
        y: target.position.y + target.size.height / 2.0 + (dy - tile.size.height / 2.0) * scale,
    };
    Some(To { position, size: Size { width: item.size.width * scale, height: item.size.height * scale }, scale })
}

/// The box around a layer, turned as it is.
fn around(layer: &Layer, position: Point, size: Size) -> Bounds {
    let (sin, cos) = layer.rotation.to_radians().sin_cos();
    let half_x = ((size.width * cos).abs() + (size.height * sin).abs()) / 2.0;
    let half_y = ((size.width * sin).abs() + (size.height * cos).abs()) / 2.0;
    let (x, y) = (position.x + size.width / 2.0, position.y + size.height / 2.0);
    [x - half_x, y - half_y, x + half_x, y + half_y]
}

/// Whether a layer that was above or below the row has come to stand beside it, where the row would lie on it
/// when it goes from side to side.
fn taken(plan: &Plan, layers: &[Placed<'_>], row: &[&Placed<'_>], from: f64, to: f64) -> bool {
    let Some((first, target)) = row.first().and_then(|first| Some((first, plan.get(&first.layer.id)?))) else { return false };
    let was = [0.0, first.position.y, from, bottom(first)];
    let is = [0.0, target.position.y, to, target.position.y + target.size.height];
    layers
        .iter()
        .filter(|item| visible(item) && !overlap(was, around(item.layer, item.position, item.size), 0.0))
        .any(|item| plan.get(&item.layer.id).is_some_and(|now| overlap(is, around(item.layer, now.position, now.size), -0.5)))
}

/// Whether another piece of the pattern begins or ends where the rows do, with a side at one of their joins,
/// ends or middles: a picture among tiles, say, or bricks set off by half a tile. The joins would part when the
/// rows went across without it.
fn goes_on(layers: &[Placed<'_>], pattern: &[&[&Placed<'_>]], from: f64) -> bool {
    let (Some(first), Some(last)) = (pattern.first(), pattern.last()) else { return false };
    let meets = |item: &Placed<'_>, row: &[&Placed<'_>]| {
        let sides = [item.position.x, right(item)];
        let marks = |cell: &Placed<'_>| [cell.position.x, cell.position.x + cell.size.width / 2.0, right(cell)];
        row.iter().any(|cell| marks(cell).iter().any(|mark| sides.iter().any(|side| near(*side, *mark))))
    };
    let across = |item: &Placed<'_>| item.position.x <= by::SEAM && right(item) >= from - by::SEAM;
    layers.iter().filter(|item| visible(item) && item.layer.kind != Kind::Text && !across(item)).any(|item| {
        let above = first.first().is_some_and(|cell| near(bottom(item), cell.position.y)) && meets(item, first);
        let below = last.first().is_some_and(|cell| near(item.position.y, bottom(cell))) && meets(item, last);
        above || below
    })
}

/// Whether a row, where it is placed now, ends before one of the sides.
fn short(plan: &Plan, row: &[&Placed<'_>], to: f64) -> bool {
    let at = |cell: Option<&&Placed<'_>>| cell.and_then(|cell| plan.get(&cell.layer.id));
    at(row.first()).is_some_and(|first| first.position.x > 0.5) || at(row.last()).is_some_and(|last| last.position.x + last.size.width < to - 0.5)
}

/// Where the layers of a row lie when it goes from side to side.
fn refit(plan: &Plan, layers: &[Placed<'_>], row: &[&Placed<'_>], from: f64, to: f64) -> Option<Vec<(ObjectId, To)>> {
    let first = row.first()?;
    let top = first.position.y;
    let bottom = bottom(first);
    let mut changes = Vec::new();
    // Do not split a foreground element across two cells, or move just part of a row.
    for item in layers.iter().filter(|item| visible(item)) {
        // A solid background already spans the page, independently of the pattern.
        if tile(item) && item.position.x <= 0.0 && right(item) >= from {
            continue;
        }
        if item.position.y >= bottom || item.position.y + item.size.height <= top {
            continue;
        }
        let center = item.position.x + item.size.width / 2.0;
        let index = row.partition_point(|cell| right(cell) <= center);
        let cell = row.get(index)?;
        let mut target = *plan.get(&cell.layer.id)?;
        let edge = |x: f64| x * to / from;
        target.position.x = edge(cell.position.x);
        target.size.width = edge(right(cell)) - target.position.x;
        changes.push((item.layer.id.clone(), on_tile(item, cell, target)?));
    }
    Some(changes)
}

/// Answers whether a pattern stays narrower because something stands beside it or goes on with it.
pub(super) fn fit(plan: &mut Plan, layers: &[Placed<'_>], from: f64, to: f64) -> bool {
    if from <= 0.0 || to <= 0.0 {
        return false;
    }
    let mut tiles: Vec<_> = layers.iter().filter(|item| visible(item) && tile(item) && item.size.width < from).collect();
    tiles.sort_by(|a, b| {
        a.position.y.total_cmp(&b.position.y).then(a.size.height.total_cmp(&b.size.height)).then(a.position.x.total_cmp(&b.position.x))
    });
    let rows: Vec<_> =
        tiles.chunk_by(|a, b| a.position.y == b.position.y && a.size.height == b.size.height).filter(|row| continuous(row, from)).collect();
    let mut narrow = false;
    // Rows that touch are one pattern: all of them go from side to side, or none does.
    for pattern in rows.chunk_by(|a, b| a.first().zip(b.first()).is_some_and(|(a, b)| near(bottom(a), b.position.y))) {
        if goes_on(layers, pattern, from) {
            narrow |= pattern.iter().any(|row| short(plan, row, to));
            continue;
        }
        let changes: Option<Vec<_>> = pattern.iter().map(|row| refit(plan, layers, row, from, to)).collect();
        let Some(changes) = changes else { continue };
        if pattern.iter().any(|row| taken(plan, layers, row, from, to)) {
            narrow = true;
        } else {
            plan.extend(changes.into_iter().flatten());
        }
    }
    for holder in layers.iter().filter(|item| visible(item) && !item.layers.is_empty() && item.layer.layout.is_none()) {
        if let Some(target) = plan.get(&holder.layer.id) {
            narrow |= fit(plan, &holder.layers, holder.size.width, target.size.width);
        }
    }
    narrow
}
