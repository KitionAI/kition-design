//! Pictures, places and colors: what is missing, and what is nearly right.

use std::collections::{BTreeMap, BTreeSet};

use kition_design_kdm::validate::{ARRANGED, FOLLOWED};
use kition_design_kdm::{DesignModel, Kind, Layer, Size, types};
use kition_design_model::params::named;
use kition_design_scene::paint::{color, num, stored_color, stored_fill};
use kition_design_scene::svg::{covered, words_top};
use kition_design_scene::{Picture, Spot};
use kition_kit::diagnostics::Severity;
use kition_kit::kdm::ObjectId;
use kition_kit::session::BlobSource;
use kition_office_core::stored::Fill;
use serde_json::{Value, json};

use crate::seen::{Item, Seen};
use crate::{Found, called, fix};

/// How many times larger than its pixels a picture is drawn before it looks soft.
const SOFT: f64 = 1.5;
/// The part of a page that is empty before it is said.
const EMPTY: f64 = 0.4;
const MOST_FONTS: usize = 3;
const MOST_COLORS: usize = 8;

pub(crate) fn check(model: &DesignModel, seen: &Seen<'_, '_>, blobs: &dyn BlobSource, found: &mut Found) {
    for item in &seen.items {
        if item.placed.layer.kind == Kind::Image {
            picture(item, blobs, found);
        }
        outside(seen, item, found);
        near_edge(seen, item, found);
        brand(model, item.placed.layer, found);
        detached(item.placed.layer, found);
    }
    left_out(model, seen, found);
    heading(seen, found);
    alignment(seen, found);
    spacing(seen, found);
    // A new design has one page with nothing on it.
    empty(seen, model.pages.len() == 1, found);
    colors(seen, found);
}

fn picture(item: &Item<'_, '_>, blobs: &dyn BlobSource, found: &mut Found) {
    let layer = item.placed.layer;
    let bytes = layer.asset.as_ref().and_then(|asset| blobs.get(asset.hash()?));
    let Some(picture) = bytes.and_then(|bytes| Picture::read(&bytes)) else {
        let message = format!("The file of the picture {} is not there, or cannot be read: give it again with image.set.", called(layer));
        found.layer("missing-image", Severity::Error, layer, message);
        return;
    };
    let [_, _, scale] = covered(layer, picture.size(), item.placed.size);
    if scale > SOFT {
        let size = picture.size();
        let message = format!(
            "The picture {} is {} × {} pixels and is drawn {scale:.1} times as large, so it looks soft: use a larger file, or a smaller box.",
            called(layer),
            size.width,
            size.height
        );
        found.layer("low-resolution", Severity::Warning, layer, message);
    }
}

/// A layer that nobody sees because it lies beside the page.
fn outside(seen: &Seen<'_, '_>, item: &Item<'_, '_>, found: &mut Found) {
    let size = seen.sheet.page.size;
    let [left, top, right, bottom] = item.bounds();
    if item.holder.is_none() && (right <= 0.0 || bottom <= 0.0 || left >= size.width || top >= size.height) {
        found.layer(
            "outside-page",
            Severity::Warning,
            item.placed.layer,
            format!("{} lies beside the page and is not seen.", called(item.placed.layer)),
        );
    }
}

fn near_edge(seen: &Seen<'_, '_>, item: &Item<'_, '_>, found: &mut Found) {
    let size = seen.sheet.page.size;
    let least = size.width.min(size.height) * 0.025;
    if !item.has_words() {
        return;
    }
    let points = || item.pieces().into_iter().flat_map(|piece| piece.points);
    let room = points().map(|at| at.x.min(at.y).min(size.width - at.x).min(size.height - at.y)).fold(f64::INFINITY, f64::min);
    if (0.0..least).contains(&room) {
        let message = format!("The words of {} are {} points from the edge of the page.", called(item.placed.layer), num(room.round()));
        found.layer("near-edge", Severity::Info, item.placed.layer, message);
    }
}

/// Layers of the page this one is another size of that it has not got.
fn left_out(model: &DesignModel, seen: &Seen<'_, '_>, found: &mut Found) {
    fn missing<'a>(model: &DesignModel, layers: &'a [Layer], here: &BTreeSet<&ObjectId>, all: &mut Vec<&'a Layer>) {
        for layer in layers.iter().filter(|layer| !layer.hidden) {
            // What an arrangement drew around the words is another on every size; what is in it is looked for.
            if here.contains(&layer.id) || kition_design_model::compose::is_decoration(model, layer) {
                missing(model, &layer.layers, here, all);
            } else {
                all.push(layer);
            }
        }
    }
    let page = seen.sheet.page;
    let Some(source) = page.source.as_ref().and_then(|source| model.page(source)) else { return };
    let mut here = BTreeSet::new();
    for layer in &page.layers {
        layer.each(&mut |layer| {
            here.extend(layer.source.as_ref());
        });
    }
    let mut all = Vec::new();
    missing(model, &source.layers, &here, &mut all);
    if !all.is_empty() {
        let names: Vec<String> = all.iter().take(5).map(|layer| format!("{} ({})", called(layer), named(types::LAYER, &layer.id))).collect();
        let more = if all.len() > 5 { format!(" and {} more", all.len() - 5) } else { String::new() };
        let message = format!(
            "The page {:?} has {}{more}, which this size has not: copy it here with edit.duplicate, or leave it out when there is no room for it.",
            source.name,
            names.join(", ")
        );
        found.whole("missing-from-size", Severity::Warning, message);
    }
}

fn heading(seen: &Seen<'_, '_>, found: &mut Found) {
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for item in seen.items.iter().filter(|item| item.has_words()) {
        if let Some(words) = &item.placed.layer.words {
            sizes.push((words.look.size, words.text.chars().filter(|c| !c.is_whitespace()).count()));
        }
    }
    sizes.sort_by(|one, other| one.0.total_cmp(&other.0));
    let half = sizes.iter().map(|(_, count)| count).sum::<usize>() / 2;
    let mut read = 0;
    let common = sizes.iter().find(|(_, count)| {
        read += count;
        read > half
    });
    if let (true, Some((common, _)), Some((largest, _))) = (sizes.len() >= 4, common, sizes.last())
        && *largest < common * 1.4
    {
        let message =
            format!("The largest words are {} points high and most others {}: nothing stands out as the heading.", num(*largest), num(*common));
        found.whole("weak-heading", Severity::Info, message);
    }
}

/// The items one thing holds that are where they are because somebody put them there.
fn beside<'s, 'a, 'b>(seen: &'s Seen<'a, 'b>) -> Vec<Vec<&'s Item<'a, 'b>>> {
    let mut groups: BTreeMap<Option<usize>, Vec<&Item<'_, '_>>> = BTreeMap::new();
    for item in &seen.items {
        let laid_out = item.holder.and_then(|at| seen.items.get(at)).is_some_and(|holder| holder.placed.layer.layout.is_some());
        if !laid_out && item.placed.layer.rotation == 0.0 {
            groups.entry(item.holder).or_default().push(item);
        }
    }
    groups.into_values().collect()
}

/// Where a layer starts and ends in what holds it: down the page, or across it.
fn along(item: &Item<'_, '_>, down: bool) -> (f64, f64) {
    let (at, size) = (item.placed.position, item.placed.size);
    if down { (at.y, at.y + size.height) } else { (at.x, at.x + size.width) }
}

fn alignment(seen: &Seen<'_, '_>, found: &mut Found) {
    let size = seen.sheet.page.size;
    let near = |side: f64| side * 0.006;
    for group in beside(seen) {
        // Many layers side by side are a drawing.
        if group.len() > 60 {
            continue;
        }
        for (at, one) in group.iter().enumerate() {
            let nearly = group.iter().skip(at + 1).find_map(|other| {
                let axis = |down: bool, side: f64| {
                    let ((start, end), (first, last)) = (along(one, down), along(other, down));
                    let by = (start - first).abs();
                    let in_line = by < 0.75 || (end - last).abs() < 0.75 || (start + end - first - last).abs() < 1.5;
                    (!in_line && by < near(side)).then_some(by)
                };
                let words = if let Some(by) = axis(false, size.width) { Some(("left", by)) } else { axis(true, size.height).map(|by| ("top", by)) };
                words.map(|(edge, by)| (*other, edge, by))
            });
            if let Some((other, edge, by)) = nearly {
                let message = format!(
                    "The {edge} edges of {} and {} are {} points apart: nearly in line.",
                    called(one.placed.layer),
                    called(other.placed.layer),
                    num(by)
                );
                let ids = [other, one].map(|item| named(types::LAYER, &item.placed.layer.id));
                let params = if edge == "left" { json!({ "ids": ids, "horizontal": "left" }) } else { json!({ "ids": ids, "vertical": "top" }) };
                fix(found.layer("near-alignment", Severity::Info, one.placed.layer, message), "arrange.align", params);
            }
        }
    }
}

/// Three or more layers in a row or a column with nearly the same room between them.
fn spacing(seen: &Seen<'_, '_>, found: &mut Found) {
    for group in beside(seen) {
        for (down, axis) in [(true, "vertical"), (false, "horizontal")] {
            // In line with each other, and equally large across.
            let mut rows: BTreeMap<(i64, i64), Vec<&Item<'_, '_>>> = BTreeMap::new();
            for item in &group {
                let (start, end) = along(item, !down);
                rows.entry((start.round() as i64, end.round() as i64)).or_default().push(item);
            }
            for mut row in rows.into_values().filter(|row| row.len() >= 3) {
                row.sort_by(|one, other| along(one, down).0.total_cmp(&along(other, down).0));
                let gaps: Vec<f64> = row.iter().zip(row.iter().skip(1)).map(|(one, next)| along(next, down).0 - along(one, down).1).collect();
                let (least, most) = gaps.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), gap| (least.min(*gap), most.max(*gap)));
                if let (true, Some(first)) = (least > 0.0 && most - least > 1.5 && most < least * 1.3, row.first()) {
                    let message = format!(
                        "The room between {} and those after it goes from {} to {} points: nearly the same.",
                        called(first.placed.layer),
                        num(least),
                        num(most)
                    );
                    let ids: Vec<String> = row.iter().map(|item| named(types::LAYER, &item.placed.layer.id)).collect();
                    fix(
                        found.layer("uneven-spacing", Severity::Info, first.placed.layer, message),
                        "arrange.distribute",
                        json!({ "ids": ids, "axis": axis }),
                    );
                }
            }
        }
    }
}

fn empty(seen: &Seen<'_, '_>, alone: bool, found: &mut Found) {
    let size = seen.sheet.page.size;
    if seen.items.is_empty() && !alone {
        found.whole("empty-area", Severity::Info, "Nothing is on the page.".to_owned());
    }
    if seen.items.is_empty() {
        return;
    }
    let whole = |bounds: [f64; 4]| bounds[2] - bounds[0] > size.width * 0.92 && bounds[3] - bounds[1] > size.height * 0.92;
    // A picture that fills the page leaves nothing empty.
    if seen.items.iter().any(|item| item.placed.layer.kind == Kind::Image && whole(item.bounds())) {
        return;
    }
    let shows = |item: &&Item<'_, '_>| !item.placed.layer.kind.holds_layers() && !whole(item.bounds());
    let mut rows: Vec<(f64, f64)> =
        seen.items.iter().filter(shows).map(|item| (item.bounds()[1].max(0.0), item.bounds()[3].min(size.height))).collect();
    rows.sort_by(|one, other| one.0.total_cmp(&other.0));
    let (mut at, mut widest) = (0.0_f64, (0.0, 0.0));
    for (top, bottom) in rows.into_iter().chain([(size.height, size.height)]) {
        if top - at > widest.1 - widest.0 {
            widest = (at, top);
        }
        at = at.max(bottom);
    }
    if widest.1 - widest.0 > size.height * EMPTY {
        let message = format!("Nothing is on the page from {} to {} points below its top.", num(widest.0.round()), num(widest.1.round()));
        found.whole("empty-area", Severity::Info, message);
    } else if let Some(side) = empty_side(seen, &whole) {
        let message = format!("The {side} side of the page is nearly empty. Check the spacing across the page.");
        found.whole("empty-area", Severity::Info, message);
    }
}

/// Compare the two outer strips of the page. A short signature at the foot
/// of a banner should not make a mostly empty side look occupied.
fn empty_side(seen: &Seen<'_, '_>, whole: &dyn Fn([f64; 4]) -> bool) -> Option<&'static str> {
    let size = seen.sheet.page.size;
    let strip = size.width * EMPTY;
    let (mut left, mut right) = (0.0, 0.0);
    for item in &seen.items {
        let layer = item.placed.layer;
        let mut clip = [0.0_f64, 0.0, size.width, size.height];
        let mut holder = item.holder;
        while let Some(frame) = holder.and_then(|at| seen.items.get(at)) {
            if frame.placed.layer.clip {
                let [l, t, r, b] = frame.bounds();
                clip = [clip[0].max(l), clip[1].max(t), clip[2].min(r), clip[3].min(b)];
            }
            holder = frame.holder;
        }
        let mut count = |[l, t, r, b]: [f64; 4]| {
            let height = (b.min(clip[3]) - t.max(clip[1])).max(0.0);
            let (start, end) = (l.max(clip[0]), r.min(clip[2]));
            left += height * (end.min(strip) - start).max(0.0);
            right += height * (end - start.max(size.width - strip)).max(0.0);
        };
        // What fills a text box is its lines. A box may span the whole page
        // while the lettering sits at just one end.
        if let Some(words) = &item.placed.words {
            let top = words_top(item.placed);
            for line in &words.lines {
                let at = item.spot.point(line.left, top + line.top);
                let spot = Spot { x: at.x, y: at.y, ..item.spot };
                count(spot.bounds(Size { width: line.width, height: line.height }));
            }
        } else if !whole(item.bounds()) {
            let painted = |paint: &Value| {
                paint.get("none").and_then(Value::as_bool) != Some(true) && paint.pointer("/color/alpha").and_then(Value::as_f64) != Some(0.0)
            };
            if !matches!(layer.kind, Kind::Image | Kind::Code) && !layer.fill.iter().chain(&layer.stroke).any(painted) {
                continue;
            }
            count(item.bounds());
        }
    }
    // Bounds overestimate ink, particularly where several layers overlap.
    // Leave space that is intentional on both sides alone.
    let area = strip * size.height;
    let sparse = |one: f64, other: f64| one <= area * 0.08 && other >= area * 0.25;
    if sparse(left, right) {
        Some("left")
    } else if sparse(right, left) {
        Some("right")
    } else {
        None
    }
}

/// The colors somebody chose for a layer, not by the brand.
fn chosen(layer: &Layer) -> BTreeSet<String> {
    let hex = |value: Option<&Value>| value.and_then(stored_color).map(|of| color(&of).0);
    let mut all: BTreeSet<String> = hex(layer.own.get("color")).filter(|_| layer.kind == Kind::Text).into_iter().collect();
    let line = layer.own.get("stroke").filter(|_| !layer.own.contains_key("strokeSwatch")).and_then(|line| line.get("color"));
    all.extend(hex(line));
    if let Some(Fill::Solid(own)) = layer.own.get("fill").and_then(stored_fill) {
        all.insert(color(&own).0);
    }
    all
}

/// Black, white and the greys between them go with every brand.
fn is_grey(hex: &str) -> bool {
    let part = |from: usize| hex.get(from..from + 2).and_then(|part| i32::from_str_radix(part, 16).ok()).unwrap_or(0);
    let parts = [part(1), part(3), part(5)];
    parts.iter().max().zip(parts.iter().min()).is_some_and(|(most, least)| most - least <= 12)
}

fn brand(model: &DesignModel, layer: &Layer, found: &mut Found) {
    let own: BTreeSet<String> = model.swatches.iter().filter_map(|swatch| stored_color(&swatch.color)).map(|of| color(&of).0).collect();
    let other: Vec<String> = chosen(layer).into_iter().filter(|hex| !own.contains(hex) && !is_grey(hex)).collect();
    if !own.is_empty() && !other.is_empty() {
        found.layer(
            "off-brand-color",
            Severity::Info,
            layer,
            format!("{} has {}, which is none of the brand's colors.", called(layer), other.join(" and ")),
        );
    }
}

fn colors(seen: &Seen<'_, '_>, found: &mut Found) {
    let mut all = BTreeSet::new();
    for item in &seen.items {
        let layer = item.placed.layer;
        if let Some(Fill::Solid(own)) = layer.fill.as_ref().and_then(stored_fill) {
            all.insert(color(&own).0);
        }
        if item.has_words() {
            all.extend(layer.words.as_ref().and_then(|words| stored_color(&words.look.color)).map(|of| color(&of).0));
        }
    }
    all.retain(|hex| !is_grey(hex));
    if all.len() > MOST_COLORS {
        found.whole(
            "too-many-colors",
            Severity::Info,
            format!("The page has {} colors besides black, white and grey: fewer look calmer.", all.len()),
        );
    }
}

/// What a layer of another size sets itself, so that a change of its source does not show here. A look of its own may be
/// meant to be there; words that stay as they are when the first page says something else are told in any case.
fn detached(layer: &Layer, found: &mut Found) {
    const CODE: &str = "detached-from-source";
    if layer.source.is_none() {
        return;
    }
    let is_meant = layer.ignored.contains(&format!("design.{CODE}"));
    let own = layer.own.keys().map(String::as_str).filter(|name| FOLLOWED.contains(name) && !ARRANGED.contains(name));
    let own: Vec<&str> = own.filter(|name| !is_meant || *name == "text").collect();
    if !own.is_empty() {
        let message = format!("{} has {} of its own here, which no longer follow the page it came from.", called(layer), own.join(", "));
        found.always(CODE, Severity::Info, layer, message);
    }
}

pub(crate) fn fonts(model: &DesignModel, found: &mut Found) {
    let words =
        |layer: &Layer| layer.words.as_ref().filter(|words| !layer.hidden && !words.text.trim().is_empty()).map(|words| words.look.family.clone());
    let all: BTreeSet<String> = model.every_layer().into_iter().filter_map(|(_, layer)| words(layer)).collect();
    if all.len() > MOST_FONTS {
        let names: Vec<&str> = all.iter().map(String::as_str).collect();
        found.whole("too-many-fonts", Severity::Info, format!("The design has {} fonts: {}. Two or three are enough.", all.len(), names.join(", ")));
    }
}
