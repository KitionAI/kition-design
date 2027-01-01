//! A full-width frame can conceal a much shorter row of stripes inside it.
//! Compare the painted layers with their sources, independently of the layout pass.

use std::collections::BTreeMap;

use kition_design_kdm::{DesignModel, Kind};
use kition_design_scene::paint::num;
use kition_design_scene::sheet;
use kition_kit::diagnostics::Severity;

use crate::seen::{Item, Seen};
use crate::{Found, called};

fn painted(item: &Item<'_, '_>) -> bool {
    let layer = item.placed.layer;
    item.spot.rotation == 0.0
        && layer.kind == Kind::Shape
        && layer.geometry.as_ref().is_none_or(|g| g["preset"] == "rect")
        && layer
            .fill
            .as_ref()
            .is_some_and(|fill| fill["none"] != true && fill.pointer("/color/alpha").and_then(serde_json::Value::as_f64) != Some(0.0))
}

fn aligned(a: &Item<'_, '_>, b: &Item<'_, '_>) -> bool {
    a.holder == b.holder && (a.spot.y - b.spot.y).abs() < 0.01 && (a.placed.size.height - b.placed.size.height).abs() < 0.01
}

/// The largest break in a horizontal strip. Ignore a row that was rearranged
/// into a column, and leave absent layers to the missing-from-size check.
fn gap(row: &[&Item<'_, '_>], width: f64) -> Option<f64> {
    let first = row.first()?;
    let mut end = 0.0_f64;
    let mut largest = 0.0_f64;
    for item in row {
        if !aligned(first, item) {
            return None;
        }
        largest = largest.max(item.spot.x - end);
        end = end.max(item.spot.x + item.placed.size.width);
    }
    Some(largest.max(width - end))
}

pub(crate) fn check(model: &DesignModel, seen: &Seen<'_, '_>, found: &mut Found) {
    let page = seen.sheet.page;
    let Some(source) = page.source.as_ref().and_then(|id| model.page(id)) else { return };
    let sheet = sheet(source);
    let original = Seen::of(&sheet);
    let mut shapes: Vec<_> = original.items.iter().filter(|item| painted(item)).collect();
    shapes.sort_by(|a, b| {
        a.holder
            .cmp(&b.holder)
            .then(a.spot.y.total_cmp(&b.spot.y))
            .then(a.placed.size.height.total_cmp(&b.placed.size.height))
            .then(a.spot.x.total_cmp(&b.spot.x))
    });
    let copies: BTreeMap<_, _> =
        seen.items.iter().filter(|item| painted(item)).filter_map(|item| Some((item.placed.layer.source.as_ref()?, item))).collect();
    for row in shapes.chunk_by(|a, b| aligned(a, b)) {
        let Some(first) = row.first() else { continue };
        if first.placed.size.height >= source.size.height || !gap(row, source.size.width).is_some_and(|gap| gap <= 1.0) {
            continue;
        }
        let Some(mut now) = row.iter().map(|item| copies.get(&item.placed.layer.id).copied()).collect::<Option<Vec<_>>>() else { continue };
        // A horizontal panel may become a full-height side panel.
        if now.iter().all(|item| item.placed.size.height >= page.size.height) {
            continue;
        }
        now.sort_by(|a, b| a.spot.x.total_cmp(&b.spot.x));
        if let Some(missing) = gap(&now, page.size.width).filter(|gap| *gap > 1.0) {
            let message = format!(
                "The band with {} went across the original page. This size leaves a gap of {} points.",
                called(first.placed.layer),
                num(missing)
            );
            found.whole("empty-area", Severity::Info, message);
            return;
        }
    }
}
