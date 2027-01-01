//! A plan can place all its words and still lose some when the layers follow
//! their sources. Inspect the resolved layout, without rendering a picture.

use std::collections::BTreeMap;

use kition_design_kdm::{DesignModel, Kind, Page, Size};
use kition_design_scene::sheet;
use kition_design_scene::svg::module_side;

use crate::seen::{Item, Seen, share};

/// A print poster is measured in points, a cover at half size and a social post
/// at 360 pixels wide. Match the viewing sizes proposed for the comparison sheets.
fn displayed(size: Size) -> f64 {
    if size.width == 842.0 && size.height == 1191.0 {
        1.0
    } else if size.width > size.height {
        0.5
    } else {
        360.0 / size.width
    }
}

fn hard_to_read(seen: &Seen<'_, '_>, at: usize, item: &Item<'_, '_>) -> bool {
    let placed = item.placed;
    if placed.layer.kind == Kind::Code {
        return module_side(&placed.layer.content, placed.size).is_none_or(|side| side < 3.0);
    }
    if !item.has_words() {
        return false;
    }
    let Some(laid) = &placed.words else { return true };
    if laid.cut || laid.height > placed.size.height + 1.0 || laid.width > placed.size.width + 1.0 {
        return true;
    }
    let size = seen.sheet.page.size;
    let margin = size.width.min(size.height) * 0.04;
    for piece in item.pieces() {
        if piece.size * displayed(size) < 12.0 {
            return true;
        }
        let near_edge = piece.points.iter().any(|p| p.x.min(p.y).min(size.width - p.x).min(size.height - p.y) < margin);
        if near_edge || share(&piece.points, |p| seen.cut(item, p) || seen.hidden_by(at, p).is_some()) > 0.08 {
            return true;
        }
    }
    false
}

fn font(item: &Item<'_, '_>) -> f64 {
    item.placed.layer.words.as_ref().map_or(0.0, |words| words.look.size)
}

// A band that becomes a side panel still reaches across one dimension.
fn spans(item: &Item<'_, '_>, size: Size) -> u8 {
    let [left, top, right, bottom] = item.bounds();
    u8::from(left <= 1.0 && right >= size.width - 1.0) + u8::from(top <= 1.0 && bottom >= size.height - 1.0)
}

/// Check only the page just made and the source it follows. A hidden layer or
/// one intentionally left behind by `ids` cannot cover words or take priority.
pub fn needs_review(model: &DesignModel, page: &Page) -> bool {
    let here = sheet(page);
    let seen = Seen::of(&here);
    if seen.items.iter().enumerate().any(|(at, item)| hard_to_read(&seen, at, item)) {
        return true;
    }
    let Some(first) = page.source.as_ref().and_then(|id| model.page(id)) else { return false };
    let there = sheet(first);
    let original = Seen::of(&there);
    let copies: BTreeMap<_, _> = seen.items.iter().filter_map(|item| Some((item.placed.layer.source.as_ref()?, item))).collect();
    let mut largest = 0.0;
    let mut heading = None;
    for item in &original.items {
        let layer = item.placed.layer;
        let Some(copy) = copies.get(&layer.id) else { continue };
        if item.has_words() && font(item) > largest {
            largest = font(item);
            heading = Some((item, *copy));
        }
        if layer.kind == Kind::Shape && layer.fill.is_some() && spans(item, first.size) > spans(copy, page.size) {
            return true;
        }
    }
    if let Some((title, copy)) = heading {
        let [_, top, ..] = title.bounds();
        let [_, now, ..] = copy.bounds();
        if (top / first.size.height - now / page.size.height).abs() >= 0.3
            || seen.items.iter().any(|item| item.has_words() && font(item) > font(copy))
        {
            return true;
        }
    }
    false
}
