//! Refit continuous rows of painted rectangles after block placement. A frame can
//! stretch independently of its contents, and an entire pattern can be one block.
//! Keep the solved height and vertical placement in both cases.

use super::{Kind, Placed, Plan, Point, Size, To, by, gives};

fn visible(item: &Placed<'_>) -> bool {
    !item.layer.hidden && item.layer.opacity > 0.0 && item.size.width > 0.0 && item.size.height > 0.0
}

// A square with four fully rounded corners is a disc even with rectangular geometry.
fn rectangle(item: &Placed<'_>) -> bool {
    gives(item.layer) && item.layer.corners.iter().any(|corner| *corner < item.size.width.min(item.size.height) / 2.0)
}

fn tile(item: &Placed<'_>) -> bool {
    let layer = item.layer;
    layer.kind == Kind::Shape
        && layer.rotation == 0.0
        && layer.words.is_none()
        && rectangle(item)
        && layer.fill.as_ref().is_some_and(|fill| fill["none"] != true && fill.pointer("/color/alpha").and_then(|alpha| alpha.as_f64()) != Some(0.0))
}

fn right(item: &Placed<'_>) -> f64 {
    item.position.x + item.size.width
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

fn refit(plan: &mut Plan, layers: &[Placed<'_>], row: &[&Placed<'_>], from: f64, to: f64) -> Option<()> {
    let first = row.first()?;
    let top = first.position.y;
    let bottom = top + first.size.height;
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
    plan.extend(changes);
    Some(())
}

pub(super) fn fit(plan: &mut Plan, layers: &[Placed<'_>], from: f64, to: f64) {
    if from <= 0.0 || to <= 0.0 {
        return;
    }
    let mut tiles: Vec<_> = layers.iter().filter(|item| visible(item) && tile(item) && item.size.width < from).collect();
    tiles.sort_by(|a, b| {
        a.position.y.total_cmp(&b.position.y).then(a.size.height.total_cmp(&b.size.height)).then(a.position.x.total_cmp(&b.position.x))
    });
    for row in tiles.chunk_by(|a, b| a.position.y == b.position.y && a.size.height == b.size.height) {
        if continuous(row, from) {
            refit(plan, layers, row, from, to);
        }
    }
    for holder in layers.iter().filter(|item| visible(item) && !item.layers.is_empty() && item.layer.layout.is_none()) {
        if let Some(target) = plan.get(&holder.layer.id) {
            fit(plan, &holder.layers, holder.size.width, target.size.width);
        }
    }
}
