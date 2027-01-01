//! A poster with a heading, a list and a sign-up row has a natural break.
//! In a wide cover keep the heading and sign-up together, beside the list.

use kition_design_scene::svg::module_side;

use super::{Kind, Placed, Plan, Point, Size, by, fits, has_words, scaled};

fn right(item: &Placed<'_>) -> f64 {
    item.position.x + item.size.width
}

fn bottom(item: &Placed<'_>) -> f64 {
    item.position.y + item.size.height
}

// Leave partial selections, turned groups and degenerate boxes to the usual placement.
fn upright(item: &Placed<'_>) -> bool {
    !item.layer.hidden && item.layer.rotation == 0.0 && item.size.width > 0.0 && item.size.height > 0.0 && item.layers.iter().all(upright)
}

fn largest_type(item: &Placed<'_>) -> f64 {
    let mut size = 0.0_f64;
    item.layer.each(&mut |layer| {
        if let Some(words) = &layer.words {
            size = words.ranges.iter().map(|range| range.look.size).fold(size.max(words.look.size), f64::max);
        }
    });
    size
}

pub(super) fn fit(plan: &mut Plan, layers: &[Placed<'_>], from: Size, to: Size) {
    if from.width >= from.height || to.width < to.height * 1.5 || !layers.iter().all(upright) {
        return;
    }
    let Some(list) = layers.iter().find(|item| item.layer.layout.as_ref().is_some_and(|layout| layout.vertical)) else { return };
    let Some(code) = layers.iter().find(|item| item.layer.kind == Kind::Code) else { return };
    let Some(head) = layers.iter().find(|item| item.layer.kind == Kind::Text && bottom(item) <= list.position.y) else { return };
    if list.size.width < from.width * by::BETWEEN_MARGINS
        || list.layers.len() < 2
        || !list.layers.iter().all(has_words)
        || bottom(list) > code.position.y
        || code.size.width != code.size.height
        || !has_words(head)
    {
        return;
    }

    // Reject ambiguous breaks. The only decoration allowed is beside the heading.
    let mut pictures = Vec::new();
    let mut notes = Vec::new();
    for item in layers {
        if [head, list, code].iter().any(|one| one.layer.id == item.layer.id) {
            continue;
        }
        if item.layer.kind == Kind::Text && item.position.x > right(code) && item.position.y >= code.position.y && item.position.y < bottom(code) {
            notes.push(item);
        } else if item.layer.kind == Kind::Shape
            && item.position.x > right(head)
            && bottom(item) > 0.0
            && bottom(item) <= list.position.y
            && !has_words(item)
        {
            pictures.push(item);
        } else {
            return;
        }
    }
    if notes.is_empty() {
        return;
    }
    let Some(module) = module_side(&code.layer.content, code.size) else { return };
    // Leave room for at least three points per module, including the quiet zone.
    let least_code = code.size.width * 3.01 / module;
    let notes_width = notes.iter().map(|item| right(item) - right(code)).fold(0.0, f64::max);
    let notes_height = notes.iter().map(|item| bottom(item) - code.position.y).fold(0.0, f64::max);
    let gap = by::MARGIN * to.height;
    let room = to.width - 3.0 * gap;
    let available = to.height - 2.0 * gap;
    // A list with flexible columns can often be a little narrower. Confirm
    // the actual lines and padding fit before changing any part of the plan.
    let natural = room / (list.size.width + notes_width + code.size.width);
    let largest = (available / list.size.height).min((available - gap) / (head.size.height + notes_height.max(code.size.height)));
    // Keep the notes at least as large as in the ordinary placement. Insist
    // on actual gains for the title, the list and the code.
    let note_min = notes.iter().filter_map(|item| plan.get(&item.layer.id)).map(|target| target.scale).fold(0.0, f64::max);
    let larger = |item: &Placed<'_>, scale: f64| plan.get(&item.layer.id).is_some_and(|was| scale > was.scale);
    let (heading_type, list_type) = (largest_type(head), largest_type(list));
    let note_type = notes.iter().map(|item| largest_type(item)).fold(0.0, f64::max);
    for factor in [1.1, 1.05, 1.0, 0.95, 0.9] {
        let scale = (natural * factor).min(largest);
        let side = (code.size.width * scale).max(least_code);
        let note_scale = scale.max(note_min);
        let foot = (notes_height * note_scale).max(side);
        let column = (notes_width * note_scale + side).max(head.size.width * scale);
        let title = scale.min((available - gap - foot) / head.size.height);
        let width = room - column;
        if width <= 0.0 || note_type * note_scale >= heading_type * title || !larger(head, title) || !larger(code, side / code.size.width) {
            continue;
        }
        // Let a short list use any extra space without overtaking the heading.
        let full = (width / list.size.width).min(available / list.size.height);
        let list_size = |scale| Size { width, height: list.size.height * scale };
        let fits_list = |factor| factor * list_type < title * heading_type && larger(list, factor) && fits(list, list_size(factor), factor);
        let list_scale = if full > scale && fits_list(full) {
            full
        } else if fits_list(scale) {
            scale
        } else {
            continue;
        };
        let size = list_size(list_scale);
        if !pictures.is_empty() {
            let art_left = pictures.iter().map(|item| item.position.x).fold(f64::INFINITY, f64::min);
            let art_right = pictures.iter().map(|item| right(item)).fold(0.0, f64::max);
            let art_bottom = pictures.iter().map(|item| bottom(item)).fold(0.0, f64::max);
            let art = ((column - head.size.width * title - gap) / (art_right - art_left)).min((available - foot) / art_bottom);
            if !art.is_finite() || art <= 0.0 {
                continue;
            }
            for item in pictures {
                let x = gap + column - (art_right - item.position.x) * art;
                scaled(plan, item, Point { x, y: item.position.y * art }, art);
            }
        }
        scaled(plan, head, Point { x: gap, y: gap }, title);
        let y = to.height - gap - foot;
        scaled(plan, code, Point { x: gap, y }, side / code.size.width);
        for item in notes {
            let x = gap + side + (item.position.x - right(code)) * note_scale;
            scaled(plan, item, Point { x, y: y + (item.position.y - code.position.y) * note_scale }, note_scale);
        }
        scaled(plan, list, Point { x: column + 2.0 * gap, y: (to.height - size.height) / 2.0 }, list_scale);
        if let Some(target) = plan.get_mut(&list.layer.id) {
            target.size = size;
        }
        return;
    }
}
