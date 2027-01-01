//! What makes words hard or impossible to read.

use kition_design_kdm::view::Look;
use kition_design_kdm::{Kind, Point, types};
use kition_design_model::params::named;
use kition_design_scene::Drawing;
use kition_design_scene::paint::{color, num, stored_color, stored_fill};
use kition_design_scene::place::look_of;
use kition_design_scene::svg::{module_side, words_top};
use kition_kit::diagnostics::Severity;
use kition_kit::session::BlobSource;
use kition_office_core::stored::Fill;
use serde_json::json;

use crate::seen::{Item, Seen, share};
use crate::{Found, called, fix};

/// How wide a phone shows a picture, and the smallest letters that are read there, in its points.
const PHONE: f64 = 360.0;
const LEAST: f64 = 12.0;
/// The least contrast of words with what is behind them, and of large ones.
const CONTRAST: f64 = 4.5;
const CONTRAST_LARGE: f64 = 3.0;
/// Below this ratio a letter nearly disappears into the background.
const INDISTINCT: f64 = 1.1;
/// The narrowest square of a QR code that a camera tells from the next, in pixels.
const MODULE: f64 = 3.0;

type Rgb = [f64; 3];

pub(crate) fn check(seen: &Seen<'_, '_>, blobs: &dyn BlobSource, found: &mut Found) {
    let page = seen.sheet.page;
    let backdrop =
        if seen.items.iter().any(|item| item.has_words() || item.placed.layer.kind == Kind::Code) { Backdrop::of(seen, blobs) } else { None };
    for (at, item) in seen.items.iter().enumerate() {
        if item.placed.layer.kind == Kind::Code {
            code(seen, at, item, found);
        }
        if !item.has_words() {
            continue;
        }
        placeholder(item, found);
        fonts(item, found);
        overflow(seen, item, found);
        let layer = item.placed.layer;
        let pieces = item.pieces();
        let points: Vec<Point> = pieces.iter().flat_map(|piece| piece.points.iter().copied()).collect();
        let outside = |at: Point| at.x < 0.0 || at.y < 0.0 || at.x > page.size.width || at.y > page.size.height;
        if share(&points, outside) > 0.01 {
            found.layer(
                "outside-page",
                Severity::Warning,
                layer,
                format!("Words of {} go over the edge of the page and are cut off there.", called(layer)),
            );
        }
        let cover = points.iter().find_map(|point| seen.hidden_by(at, *point));
        let covered = share(&points, |point| seen.hidden_by(at, point).is_some());
        if let Some(cover) = cover.filter(|_| covered > 0.08) {
            let message = format!("{} lies on the words of {}.", called(cover.placed.layer), called(layer));
            let one = found.layer("covered-text", Severity::Error, layer, message);
            if cover.holder == item.holder {
                // In front of all that lies beside it.
                let beside = item.holder.and_then(|at| seen.items.get(at)).map_or(&seen.sheet.layers, |holder| &holder.placed.layers).len();
                fix(one, "layer.move", json!({ "ids": [named(types::LAYER, &layer.id)], "index": beside.saturating_sub(1) }));
            }
        } else if let Some(other) =
            seen.items.iter().skip(at + 1).filter(|other| other.has_words()).find(|other| share(&points, |at| other.words_at(at)) > 0.06)
        {
            found.layer(
                "overlap-text",
                Severity::Warning,
                layer,
                format!("The words of {} and of {} lie on each other.", called(layer), called(other.placed.layer)),
            );
        }
        let least = pieces.iter().map(|piece| piece.size).fold(f64::INFINITY, f64::min);
        let shown = least * PHONE / page.size.width;
        if shown < LEAST {
            let size = (LEAST * page.size.width / PHONE).ceil();
            let message =
                format!("The letters of {} are {} points high, {shown:.0} pixels on a phone: {size} are read there.", called(layer), num(least));
            found.layer("text-too-small", Severity::Warning, layer, message);
        }
        if covered <= 0.08
            && let Some(backdrop) = &backdrop
        {
            contrast(item, backdrop, page.size.width, found);
        }
    }
}

/// Words nobody meant to publish.
fn placeholder(item: &Item<'_, '_>, found: &mut Found) {
    const WHOLE: [&str; 22] = [
        "text",
        "title",
        "heading",
        "subtitle",
        "subheading",
        "body text",
        "button",
        "label",
        "your name",
        "your logo",
        "logo",
        "标题",
        "主标题",
        "副标题",
        "正文",
        "文字",
        "文本",
        "按钮",
        "示例文字",
        "占位文字",
        "你的标题",
        "公司名称",
    ];
    const PART: [&str; 12] = [
        "lorem ipsum",
        "your text here",
        "your title here",
        "add a heading",
        "click to edit",
        "placeholder",
        "点击输入",
        "点击编辑",
        "在此输入",
        "请输入",
        "此处输入",
        "示例文本",
    ];
    let layer = item.placed.layer;
    let Some(words) = &layer.words else { return };
    let text = words.text.trim().to_lowercase();
    let crosses = text.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && text.chars().filter(|c| c.is_alphanumeric()).all(|c| c == 'x');
    let whole = WHOLE.contains(&text.as_str()) || PART.iter().any(|part| text.contains(part)) || crosses;
    // One line of several is enough: the contact of a business card is a line of its own.
    let sample = if whole { Some(words.text.trim()) } else { words.text.lines().map(str::trim).find(|line| is_sample(&line.to_lowercase())) };
    if let Some(sample) = sample {
        let short: String = sample.chars().take(40).collect();
        found.layer(
            "placeholder-text",
            Severity::Error,
            layer,
            format!("{short:?} was to be replaced: write what the design is to say, or delete the layer."),
        );
    }
}

/// A line the kit itself writes to show what goes there: the words that are added with a press, the contacts of
/// the ready designs, and what a model is told to write for a fact it was not given.
fn is_sample(line: &str) -> bool {
    const LINES: [&str; 6] =
        ["your title", "a line below it", "write what people should know.", "标题下面的一句话", "写下大家需要知道的内容。", "待定"];
    const TO_COME: [&str; 7] = ["date", "time", "place", "venue", "price", "contact", "details"];
    let address = |(at, _): (usize, &str)| !line.get(..at).unwrap_or_default().ends_with(|c: char| c.is_alphanumeric() || c == '-');
    LINES.contains(&line)
        || line.strip_suffix(" to come").is_some_and(|what| TO_COME.contains(&what))
        || [":待定", "：待定"].iter().any(|end| line.ends_with(end))
        || line.match_indices("example.com").any(address)
        || is_sample_number(line)
}

/// Whether a line has a telephone number that is nothing but zeros after its first figures.
fn is_sample_number(line: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '(' | ')')))
        .map(str::trim)
        .any(|part| part.starts_with(['+', '0', '(']) && part.chars().filter(char::is_ascii_digit).rev().take_while(|c| *c == '0').count() >= 9)
}

fn fonts(item: &Item<'_, '_>, found: &mut Found) {
    let layer = item.placed.layer;
    let Some(laid) = &item.placed.words else { return };
    if !laid.missing.is_empty() {
        let some: String = laid.missing.iter().take(10).collect();
        let message = format!(
            "No font has these characters of {}, and an empty box is drawn for each: {some}. Take them out, or set the text in a font that has them.",
            called(layer)
        );
        found.layer("missing-font", Severity::Warning, layer, message);
    } else if !laid.substituted.is_empty() {
        let names: Vec<&str> = laid.substituted.iter().map(String::as_str).collect();
        let message =
            format!("{} is set in {}, which is not there: another font stands in. font.list has those that are.", called(layer), names.join(", "));
        found.layer("missing-font", Severity::Warning, layer, message);
    }
}

fn overflow(seen: &Seen<'_, '_>, item: &Item<'_, '_>, found: &mut Found) {
    let (layer, size) = (item.placed.layer, item.placed.size);
    let Some(laid) = &item.placed.words else { return };
    // Less than a part of a line is only the room around letters.
    let slack = laid.lines.first().map_or(0.0, |line| line.size * 0.15);
    if laid.height > size.height + slack {
        let message = format!("The words of {} are {} points high and their box is {}.", called(layer), num(laid.height), num(size.height));
        let one = found.layer("text-overflow", Severity::Error, layer, message);
        fix(one, "text.set", json!({ "id": named(types::LAYER, &layer.id), "frame": { "height": laid.height.ceil() } }));
    } else if laid.width > size.width + slack {
        let message = format!("A line of {} is {} points wide and its box is {}.", called(layer), num(laid.width), num(size.width));
        found.layer("text-overflow", Severity::Error, layer, message);
    } else if laid.cut {
        found.layer(
            "text-overflow",
            Severity::Error,
            layer,
            format!("A word of {} is wider than its box and is broken in two: make the box wider or the letters smaller.", called(layer)),
        );
    } else {
        let points: Vec<Point> = item.pieces().into_iter().flat_map(|piece| piece.points).collect();
        if share(&points, |at| seen.cut(item, at)) > 0.03 {
            found.layer(
                "text-overflow",
                Severity::Error,
                layer,
                format!("Words of {} go over the edge of the frame they are in, which cuts them off.", called(layer)),
            );
        }
    }
}

fn code(seen: &Seen<'_, '_>, at: usize, item: &Item<'_, '_>, found: &mut Found) {
    let (layer, size) = (item.placed.layer, item.placed.size);
    if matches!(layer.content.trim(), "https://" | "http://") {
        let message = "The QR code opens nothing yet: give it the whole link as `text`, or delete the layer.".to_owned();
        found.layer("placeholder-text", Severity::Error, layer, message);
        return;
    }
    let Some(side) = module_side(&layer.content, size) else {
        found.layer("unscannable-code", Severity::Error, layer, "The QR code says more than one holds: use a shorter link.".to_owned());
        return;
    };
    if side < MODULE {
        let least = (size.width.min(size.height) * MODULE / side).ceil();
        let message = format!(
            "The squares of the QR code are {side:.1} pixels wide, too fine for a camera: make it at least {least} points wide, or its link shorter."
        );
        let one = found.layer("unscannable-code", Severity::Error, layer, message);
        fix(one, "code.set", json!({ "id": named(types::LAYER, &layer.id), "frame": { "width": least, "height": least } }));
        return;
    }
    let ink = match layer.fill.as_ref().and_then(stored_fill) {
        Some(Fill::Solid(ink)) => Some(vec![color(&ink)]),
        Some(Fill::Gradient(gradient)) => Some(gradient.stops.iter().map(|stop| color(&stop.color)).collect()),
        _ => None,
    };
    let white = [1.0; 3];
    let palest = ink
        .into_iter()
        .flatten()
        .filter_map(|(ink, opacity)| Some(ratio(mixed(rgb(&ink)?, white, opacity * layer.opacity), white)))
        .fold(f64::INFINITY, f64::min);
    if palest < 4.0 {
        found.layer(
            "unscannable-code",
            Severity::Error,
            layer,
            "The squares of the QR code are too pale to be told from the white between them: give it a darker `fill`.".to_owned(),
        );
        return;
    }
    let grid = |step: usize| (step as f64 + 0.5) / 12.0;
    let points: Vec<Point> = (0..144).map(|step| item.spot.point(size.width * grid(step % 12), size.height * grid(step / 12))).collect();
    if share(&points, |point| seen.hidden_by(at, point).is_some() || seen.cut(item, point)) > 0.03 {
        found.layer("unscannable-code", Severity::Error, layer, "Part of the QR code is covered or cut off.".to_owned());
    }
}

/// What a page looks like without its words, small.
struct Backdrop {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    scale: f64,
}

impl Backdrop {
    fn of(seen: &Seen<'_, '_>, blobs: &dyn BlobSource) -> Option<Self> {
        let size = seen.sheet.page.size;
        let scale = (640.0 / size.width.max(size.height)).min(1.0);
        let drawing = Drawing::without_words(seen.sheet, blobs).ok()?;
        let (width, height) = drawing.pixel_size(scale).ok()?;
        let pixels = drawing.rgba(0.0, 0.0, scale, width, height).ok()?;
        Some(Self { pixels, width, height, scale })
    }

    /// The color at a point of the page, on white where nothing is.
    fn at(&self, point: Point) -> Option<Rgb> {
        let [x, y] = [point.x * self.scale, point.y * self.scale].map(f64::floor);
        if x < 0.0 || y < 0.0 || x >= f64::from(self.width) || y >= f64::from(self.height) {
            return None;
        }
        let from = (y as usize * self.width as usize + x as usize) * 4;
        let [r, g, b, a] = <[u8; 4]>::try_from(self.pixels.get(from..from + 4)?).ok()?.map(|part| f64::from(part) / 255.0);
        Some(mixed([r, g, b], [1.0; 3], a))
    }
}

fn mixed(front: Rgb, behind: Rgb, opacity: f64) -> Rgb {
    let [r, g, b] = front;
    let [x, y, z] = behind;
    [(r, x), (g, y), (b, z)].map(|(front, behind)| front * opacity + behind * (1.0 - opacity))
}

/// `#RRGGBB` as parts from 0 to 1.
fn rgb(hex: &str) -> Option<Rgb> {
    let part = |from: usize| u8::from_str_radix(hex.get(from..from + 2)?, 16).ok().map(|part| f64::from(part) / 255.0);
    Some([part(1)?, part(3)?, part(5)?])
}

/// How bright a color is seen, 0 to 1 (WCAG 2 relative luminance).
fn brightness(color: Rgb) -> f64 {
    let [r, g, b] = color.map(|part| if part <= 0.040_45 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The contrast of two colors, 1 to 21.
fn ratio(one: Rgb, other: Rgb) -> f64 {
    let (one, other) = (brightness(one), brightness(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn ink_of(look: &Look) -> Option<(Rgb, f64)> {
    let (ink, opacity) = color(&stored_color(&look.color)?);
    Some((rgb(&ink)?, opacity))
}

/// Even one digit can matter. Look for ink almost identical to its background
/// across the middle of a letter. A single edge passing behind it is not enough.
fn lost_letter(item: &Item<'_, '_>, backdrop: &Backdrop) -> Option<f64> {
    let layer = item.placed.layer;
    let spaces: Vec<_> = layer.words.as_ref()?.text.chars().map(char::is_whitespace).collect();
    let top = words_top(item.placed);
    for line in &item.placed.words.as_ref()?.lines {
        // Stops are in reading order. Runs are in visual order, and the next
        // distinct stop to the right bounds the glyph even for joined letters.
        let mut stops: Vec<_> = line.stops.iter().copied().zip(spaces.get(line.start..line.end)?).collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut stops = stops.into_iter().peekable();
        for run in &line.runs {
            let end = run.left + run.width;
            let Some(look) = look_of(layer, run.span) else { continue };
            let Some((ink, opacity)) = ink_of(look) else { continue };
            while let Some((left, space)) = stops.next_if(|(x, _)| *x < end) {
                let right = stops.peek().map_or(end, |(x, _)| x.min(end));
                if *space || left < run.left || right <= left || run.outline.is_empty() {
                    continue;
                }
                let mut worst = f64::INFINITY;
                let lost = [0.25, 0.75].into_iter().all(|along| {
                    let x = left + along * (right - left);
                    [0.2, 0.5].into_iter().all(|above| {
                        let at = item.spot.point(x, top + line.baseline - above * look.size);
                        let Some(behind) = backdrop.at(at) else { return false };
                        let contrast = ratio(mixed(ink, behind, opacity * layer.opacity), behind);
                        worst = worst.min(contrast);
                        contrast < INDISTINCT
                    })
                });
                if lost {
                    return Some(worst);
                }
            }
        }
    }
    None
}

fn contrast(item: &Item<'_, '_>, backdrop: &Backdrop, page_width: f64, found: &mut Found) {
    let layer = item.placed.layer;
    let (mut low, mut all, mut worst) = (0, 0, f64::INFINITY);
    for piece in item.pieces() {
        let Some(look) = look_of(layer, piece.span) else { continue };
        let Some((ink, opacity)) = ink_of(look) else { continue };
        let shown = piece.size * PHONE / page_width;
        let least = if shown >= 18.0 || shown >= 14.0 && look.weight >= 700 { CONTRAST_LARGE } else { CONTRAST };
        for behind in piece.points.iter().filter_map(|at| backdrop.at(*at)) {
            let ratio = ratio(mixed(ink, behind, opacity * layer.opacity), behind);
            all += 1;
            if ratio < least {
                low += 1;
                worst = worst.min(ratio);
            }
        }
    }
    // A few points may be an edge behind a letter, or a whole letter lost in a long line.
    let widespread = all > 0 && f64::from(low) / f64::from(all) > 0.2;
    if let Some(worst) = widespread.then_some(worst).or_else(|| lost_letter(item, backdrop)) {
        let message = format!(
            "The words of {} are hard to tell from what is behind them: a contrast of {worst:.1} to 1, and {CONTRAST} is needed, {CONTRAST_LARGE} for large letters.",
            called(layer)
        );
        found.layer("low-contrast", Severity::Warning, layer, message);
    }
}
