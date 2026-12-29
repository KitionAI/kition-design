//! A page as SVG. Every layer is a `<g>` in the coordinates of its own box, so its place, its turn and its
//! look are apart, and the editor can draw one layer anew without the others.

use std::fmt::Write as _;

use base64::Engine as _;
use kition_design_kdm::view::{DEFAULT_FAMILY, Look};
use kition_design_kdm::{Kind, Layer, Point, Size};
use kition_kit::kdm::ObjectId;
use kition_kit::kdm::asset::AssetRef;
use kition_kit::session::BlobSource;
use kition_office_core::kurbo::{Affine, BezPath, Shape as _};
use kition_office_core::preset::{self, FillMode, SubPath};
use kition_office_core::stored::{CustomPath, Effects, Fill, Geom, Line, PenAlign, Shadow};
use serde_json::{Value, json};

use crate::paint::{Names, color, num, paint, stored_color, stored_fill, stored_line, stroke};
use crate::picture::Picture;
use crate::place::{Placed, Sheet, Spot, look_of};

/// How a picture gets into the SVG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pictures {
    /// Its bytes are in it.
    Inline,
    /// It is named `kition-asset:<sha256>`, and the editor puts the file it has in its place.
    Named,
}

/// What is drawn behind the layers of a page.
#[derive(Clone, Copy, Debug)]
pub enum Behind<'a> {
    /// What the page is filled with.
    Page,
    Nothing,
    /// This color, a `kdm.Color`.
    Color(&'a Value),
}

#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub pictures: Pictures,
    pub blobs: &'a dyn BlobSource,
    /// Every layer's `<g>` has its id in `data-layer`.
    pub marks: bool,
    pub behind: Behind<'a>,
    pub letters: Letters,
    /// The layers in a frame or a group are left out: see [`layer_around`].
    pub hole: bool,
}

/// How the words of a page get into the SVG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letters {
    /// As their outlines: they look the same wherever it is shown.
    Outlines,
    /// As words, which another program can write over; they look as the fonts there make them.
    Words,
    /// Not at all: what is left is what they are read against.
    None,
}

/// What is there in place of the layers of a frame or a group with [`Options::hole`].
const HOLE: char = '\u{0}';

/// Text in an attribute.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

fn open(out: &mut String, x: f64, y: f64, size: Size) {
    let [x, y, w, h] = [x, y, size.width, size.height].map(num);
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}">"#
    );
}

/// The page as one SVG document.
pub fn page_svg(sheet: &Sheet<'_>, options: &Options<'_>) -> String {
    let mut out = String::new();
    open(&mut out, 0.0, 0.0, sheet.page.size);
    background(&mut out, sheet, options.behind);
    for layer in &sheet.layers {
        draw(&mut out, layer, options);
    }
    out.push_str("</svg>");
    out
}

/// What is behind the layers of a page.
fn background(out: &mut String, sheet: &Sheet<'_>, behind: Behind<'_>) {
    let fill = match behind {
        Behind::Page => sheet.page.fill.as_ref().and_then(stored_fill),
        Behind::Nothing => None,
        Behind::Color(color) => stored_color(color).map(Fill::Solid),
    };
    let Some(fill) = fill else { return };
    let mut names = Names::new(sheet.page.id.as_str());
    let paint = paint(out, &mut names, "fill", &fill, sheet.page.size);
    let _ = write!(out, r#"<rect width="{}" height="{}"{paint}/>"#, num(sheet.page.size.width), num(sheet.page.size.height));
}

/// The background and each layer of a page on its own, as the editor shows them.
pub fn page_parts(sheet: &Sheet<'_>, options: &Options<'_>) -> (String, Vec<(String, String)>) {
    let mut behind = String::new();
    background(&mut behind, sheet, options.behind);
    let part = |layer: &Placed<'_>| {
        let mut out = String::new();
        draw(&mut out, layer, options);
        (layer.layer.id.as_str().to_owned(), out)
    };
    (behind, sheet.layers.iter().map(part).collect())
}

/// One layer as an SVG document as large as its box, upright.
pub fn layer_svg(placed: &Placed<'_>, options: &Options<'_>) -> String {
    let mut out = String::new();
    open(&mut out, 0.0, 0.0, placed.size);
    inside(&mut out, placed, options);
    out.push_str("</svg>");
    out
}

/// What a layer shows in its own box, without its place, its opacity and how it is mixed with what is below it.
pub fn layer_inside(placed: &Placed<'_>, options: &Options<'_>) -> String {
    let mut out = String::new();
    inside(&mut out, placed, options);
    out
}

/// The same of a frame or a group, before and after the layers in it.
pub fn layer_around(placed: &Placed<'_>, options: &Options<'_>) -> (String, String) {
    let out = layer_inside(placed, &Options { hole: true, ..*options });
    let (before, after) = out.split_once(HOLE).unwrap_or((&out, ""));
    (before.to_owned(), after.to_owned())
}

/// What fills a page, as large as it is.
pub fn behind_svg(sheet: &Sheet<'_>) -> String {
    let mut out = String::new();
    background(&mut out, sheet, Behind::Page);
    out
}

/// Those layers of `ids` that are not in another of them, where they lie on the page, from back to front.
fn chosen<'a, 'b>(layers: &'b [Placed<'a>], around: Spot, ids: &[ObjectId], found: &mut Vec<(&'b Placed<'a>, Spot)>) {
    for placed in layers {
        let spot = around.of(placed);
        if ids.contains(&placed.layer.id) {
            found.push((placed, spot));
        } else {
            chosen(&placed.layers, spot, ids, found);
        }
    }
}

/// Layers of a page as they lie on it, with nothing else, in an SVG document as large as the box around
/// them and their shadows; none when none of `ids` is on the page.
pub fn layers_svg(sheet: &Sheet<'_>, ids: &[ObjectId], options: &Options<'_>) -> Option<(String, Size)> {
    let mut found = Vec::new();
    chosen(&sheet.layers, Spot::default(), ids, &mut found);
    let around = found.iter().map(|(placed, spot)| {
        let more = spill(placed.layer);
        let [left, top, right, bottom] = spot.bounds(placed.size);
        [left - more, top - more, right + more, bottom + more]
    });
    let [left, top, right, bottom] =
        around.reduce(|one, other| [one[0].min(other[0]), one[1].min(other[1]), one[2].max(other[2]), one[3].max(other[3])])?;
    let size = Size { width: (right - left).max(1.0), height: (bottom - top).max(1.0) };
    let mut out = String::new();
    open(&mut out, left, top, size);
    if let Behind::Color(color) = options.behind {
        let (ink, opacity) = stored_color(color).map_or_else(|| ("#FFFFFF".to_owned(), 1.0), |of| self::color(&of));
        let _ = write!(
            out,
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{ink}" fill-opacity="{}"/>"#,
            num(left),
            num(top),
            num(size.width),
            num(size.height),
            num(opacity)
        );
    }
    for (placed, spot) in found {
        let turn = [spot.cos, spot.sin, -spot.sin, spot.cos].map(|value| (value * 1e6).round() / 1e6);
        let [a, b, c, d] = turn;
        drawn(&mut out, placed, &format!("matrix({a} {b} {c} {d} {} {})", num(spot.x), num(spot.y)), options);
    }
    out.push_str("</svg>");
    Some((out, size))
}

fn draw(out: &mut String, placed: &Placed<'_>, options: &Options<'_>) {
    let layer = placed.layer;
    if layer.hidden {
        return;
    }
    let mut place = format!("translate({} {})", num(placed.position.x), num(placed.position.y));
    if layer.rotation != 0.0 {
        let _ = write!(place, " rotate({} {} {})", num(layer.rotation), num(placed.size.width / 2.0), num(placed.size.height / 2.0));
    }
    drawn(out, placed, &place, options);
}

/// A layer at the place that the transform `place` says.
fn drawn(out: &mut String, placed: &Placed<'_>, place: &str, options: &Options<'_>) {
    let layer = placed.layer;
    if layer.opacity <= 0.0 {
        return;
    }
    let _ = write!(out, r#"<g transform="{place}""#);
    if layer.opacity < 1.0 {
        let _ = write!(out, r#" opacity="{}""#, num(layer.opacity));
    }
    if layer.blend != "normal" {
        let _ = write!(out, r#" style="mix-blend-mode:{}""#, dashed(&layer.blend));
    }
    if options.marks {
        let _ = write!(out, r#" data-layer="{}""#, escaped(layer.id.as_str()));
    }
    out.push('>');
    inside(out, placed, options);
    out.push_str("</g>");
}

/// `colorBurn` as `color-burn`.
fn dashed(word: &str) -> String {
    let mut out = String::new();
    for c in word.chars().filter(char::is_ascii_alphabetic) {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Whether a layer is a row or a column that shows nothing but the layers in it.
pub fn only_lays_out(layer: &Layer) -> bool {
    let nothing = |paint: &Option<Value>| paint.as_ref().is_none_or(|paint| paint["none"] == true);
    layer.layout.is_some() && nothing(&layer.fill) && nothing(&layer.stroke) && layer.effects.is_none()
}

/// What a layer shows, in its own box.
fn inside(out: &mut String, placed: &Placed<'_>, options: &Options<'_>) {
    let layer = placed.layer;
    let mut names = Names::new(layer.id.as_str());
    let effects: Option<Effects> = layer.effects.as_ref().and_then(|effects| serde_json::from_value(effects.clone()).ok());
    let filter = effects.and_then(|effects| filter(out, &mut names, &effects, placed));
    if let Some(filter) = &filter {
        let _ = write!(out, r##"<g filter="url(#{filter})">"##);
    }
    let line = layer.stroke.as_ref().and_then(stored_line);
    let fill = layer.fill.as_ref().and_then(stored_fill);
    let box_of = || box_of(layer, placed.size);
    match layer.kind {
        Kind::Group => held(out, placed, options),
        Kind::Shape => outlines(out, &mut names, &shape(layer, placed.size), fill.as_ref(), line.as_ref(), placed.size),
        Kind::Frame => {
            let paths = box_of();
            outlines(out, &mut names, &paths, fill.as_ref(), None, placed.size);
            if layer.clip {
                let clip = clip(out, &mut names, &paths);
                let _ = write!(out, r##"<g clip-path="url(#{clip})">"##);
            }
            held(out, placed, options);
            if layer.clip {
                out.push_str("</g>");
            }
            outlines(out, &mut names, &paths, None, line.as_ref(), placed.size);
        }
        Kind::Text => {
            outlines(out, &mut names, &box_of(), fill.as_ref(), line.as_ref(), placed.size);
            match options.letters {
                Letters::Outlines => words(out, placed),
                Letters::Words => written(out, placed),
                Letters::None => {}
            }
        }
        Kind::Image => {
            // The outline of a shape, if it has one: a picture in a circle.
            let paths = if layer.geometry.is_some() { shape(layer, placed.size) } else { box_of() };
            outlines(out, &mut names, &paths, fill.as_ref(), None, placed.size);
            let clip = clip(out, &mut names, &paths);
            let _ = write!(out, r##"<g clip-path="url(#{clip})">"##);
            image(out, layer, placed.size, options);
            out.push_str("</g>");
            outlines(out, &mut names, &paths, None, line.as_ref(), placed.size);
        }
        Kind::Code => {
            let _ = write!(out, r##"<path fill="#FFFFFF" d="{}"/>"##, rounded(placed.size, layer.corners).to_svg());
            let ink = fill.unwrap_or_else(|| Fill::Solid(kition_kit::kdm::color::Color::rgb(kition_kit::kdm::color::Rgb(0, 0, 0))));
            let paint = paint(out, &mut names, "fill", &ink, placed.size);
            if let Some(modules) = code(&layer.content, placed.size) {
                let _ = write!(out, r#"<path shape-rendering="crispEdges"{paint} d="{modules}"/>"#);
            }
        }
    }
    if filter.is_some() {
        out.push_str("</g>");
    }
}

fn held(out: &mut String, placed: &Placed<'_>, options: &Options<'_>) {
    if options.hole {
        return out.push(HOLE);
    }
    for layer in &placed.layers {
        draw(out, layer, options);
    }
}

/// A rectangle with a radius for each corner: top left, top right, bottom right, bottom left. Radii that do not
/// fit beside each other shrink together, as a browser does it.
pub fn rounded(size: Size, corners: [f64; 4]) -> BezPath {
    // How far a control point is from the end of a quarter of a circle.
    const ROUND: f64 = 0.447_715_25;
    let (w, h) = (size.width, size.height);
    let [a, b, c, d] = corners;
    let fits = |room: f64, two: f64| if two > room && two > 0.0 { room / two } else { 1.0 };
    let shrink = fits(w, a + b).min(fits(h, b + c)).min(fits(w, c + d)).min(fits(h, d + a));
    let [a, b, c, d] = [a, b, c, d].map(|radius| radius * shrink);
    let mut path = BezPath::new();
    path.move_to((a, 0.0));
    path.line_to((w - b, 0.0));
    if b > 0.0 {
        path.curve_to((w - b * ROUND, 0.0), (w, b * ROUND), (w, b));
    }
    path.line_to((w, h - c));
    if c > 0.0 {
        path.curve_to((w, h - c * ROUND), (w - c * ROUND, h), (w - c, h));
    }
    path.line_to((d, h));
    if d > 0.0 {
        path.curve_to((d * ROUND, h), (0.0, h - d * ROUND), (0.0, h - d));
    }
    path.line_to((0.0, a));
    if a > 0.0 {
        path.curve_to((0.0, a * ROUND), (a * ROUND, 0.0), (a, 0.0));
    }
    path.close_path();
    path
}

/// The outlines of a shape at `size`; a rectangle for one that says nothing, or a name there is not.
pub fn shape(layer: &Layer, size: Size) -> Vec<SubPath> {
    let stored: Option<Geom> = layer.geometry.as_ref().and_then(|geometry| serde_json::from_value(geometry.clone()).ok());
    let built = match &stored {
        Some(Geom::Preset { preset, .. }) if preset == "rect" => None,
        Some(geometry @ Geom::Preset { preset, .. }) => {
            preset::build(preset, size.width, size.height, &geometry.adjust_values()).map(|built| built.paths)
        }
        Some(Geom::Custom { paths, .. }) => custom(paths, size),
        None => None,
    };
    let plain = || vec![SubPath { path: rounded(size, layer.corners), fill: FillMode::Norm, stroke: true, even_odd: false }];
    built.unwrap_or_else(plain)
}

/// Outlines of their own stretched over `size`; none when one of them cannot be read.
pub fn custom(paths: &[CustomPath], size: Size) -> Option<Vec<SubPath>> {
    let stretched = |part: &CustomPath| {
        let path = BezPath::from_svg(&part.d).ok()?;
        let by = |room: f64, own: f64| if own > 1e-9 { room / own } else { 1.0 };
        let turn = Affine::scale_non_uniform(by(size.width, part.width), by(size.height, part.height));
        Some(SubPath { path: turn * path, fill: part.fill_mode(), stroke: part.stroked, even_odd: false })
    };
    paths.iter().map(stretched).collect::<Option<Vec<_>>>().filter(|paths| !paths.is_empty())
}

fn path(path: &BezPath) -> String {
    let short = |point: kition_office_core::kurbo::Point| kition_office_core::kurbo::Point::new(num(point.x), num(point.y));
    use kition_office_core::kurbo::PathEl;
    let elements = path.elements().iter().map(|element| match *element {
        PathEl::MoveTo(a) => PathEl::MoveTo(short(a)),
        PathEl::LineTo(a) => PathEl::LineTo(short(a)),
        PathEl::QuadTo(a, b) => PathEl::QuadTo(short(a), short(b)),
        PathEl::CurveTo(a, b, c) => PathEl::CurveTo(short(a), short(b), short(c)),
        PathEl::ClosePath => PathEl::ClosePath,
    });
    elements.collect::<BezPath>().to_svg()
}

/// Fills and strokes outlines.
fn outlines(out: &mut String, names: &mut Names, paths: &[SubPath], fill: Option<&Fill>, line: Option<&Line>, size: Size) {
    if let Some(fill) = fill.filter(|fill| !fill.is_none()) {
        let paint = paint(out, names, "fill", fill, size);
        for part in paths.iter().filter(|part| part.fill != FillMode::None) {
            let rule = if part.even_odd { r#" fill-rule="evenodd""# } else { "" };
            let _ = write!(out, r#"<path{paint}{rule} d="{}"/>"#, path(&part.path));
            shade(out, part);
        }
    }
    let Some(line) = line else { return };
    // Inside its outline: twice as wide, and what is outside cut off.
    let inside = line.pen_align == Some(PenAlign::Inside) && paths.iter().any(|part| part.fill != FillMode::None);
    let Some(attributes) = stroke(out, names, line, size, if inside { 2.0 } else { 1.0 }) else { return };
    let cut = if inside { format!(r##" clip-path="url(#{})""##, clip(out, names, paths)) } else { String::new() };
    for part in paths.iter().filter(|part| part.stroke) {
        let _ = write!(out, r#"<path fill="none"{attributes}{cut} d="{}"/>"#, path(&part.path));
    }
}

/// The faces of a shape that looks solid are a little lighter or darker.
fn shade(out: &mut String, part: &SubPath) {
    let (ink, opacity) = match part.fill {
        FillMode::Lighten => ("#FFFFFF", 0.4),
        FillMode::LightenLess => ("#FFFFFF", 0.2),
        FillMode::Darken => ("#000000", 0.4),
        FillMode::DarkenLess => ("#000000", 0.2),
        FillMode::Norm | FillMode::None => return,
    };
    let _ = write!(out, r#"<path fill="{ink}" fill-opacity="{opacity}" d="{}"/>"#, path(&part.path));
}

fn clip(out: &mut String, names: &mut Names, paths: &[SubPath]) -> String {
    let name = names.name();
    let _ = write!(out, r#"<clipPath id="{name}">"#);
    for part in paths.iter().filter(|part| part.fill != FillMode::None) {
        let rule = if part.even_odd { r#" clip-rule="evenodd""# } else { "" };
        let _ = write!(out, r#"<path{rule} d="{}"/>"#, path(&part.path));
    }
    out.push_str("</clipPath>");
    name
}

/// How far below the top of its box the words of a layer start.
pub fn words_top(placed: &Placed<'_>) -> f64 {
    let (Some(laid), Some(words)) = (&placed.words, &placed.layer.words) else { return 0.0 };
    match words.vertical_align.as_str() {
        "center" => (placed.size.height - laid.height) / 2.0,
        "bottom" => placed.size.height - laid.height,
        _ => 0.0,
    }
}

fn words(out: &mut String, placed: &Placed<'_>) {
    let Some(laid) = &placed.words else { return };
    let top = words_top(placed);
    for run in laid.lines.iter().flat_map(|line| &line.runs).filter(|run| !run.outline.is_empty()) {
        let look = look_of(placed.layer, run.span);
        let (ink, opacity) = look.and_then(|look| stored_color(&look.color)).map_or_else(|| ("#000000".to_owned(), 1.0), |of| color(&of));
        let _ = write!(out, r#"<path transform="translate({} {})" fill="{ink}""#, num(run.left), num(top));
        if opacity < 1.0 {
            let _ = write!(out, r#" opacity="{}""#, num(opacity));
        }
        if run.embolden > 0.0 {
            let _ = write!(out, r#" stroke="{ink}" stroke-linejoin="round" stroke-width="{}""#, num(run.embolden));
        }
        let _ = write!(out, r#" d="{}"/>"#, run.outline);
    }
}

/// Words that stay words: a `<text>` with a line of its own for each line there is.
fn written(out: &mut String, placed: &Placed<'_>) {
    let (Some(laid), Some(words)) = (&placed.words, &placed.layer.words) else { return };
    let look = |look: &Look, base: Option<&Look>| {
        let mut said = String::new();
        let differs = |of: fn(&Look, &Look) -> bool| base.is_none_or(|base| of(look, base));
        if differs(|one, other| one.family != other.family) {
            let family = look.family.replace(['\'', '"', '\\'], "");
            let more = if family == DEFAULT_FAMILY { String::new() } else { format!(", '{DEFAULT_FAMILY}'") };
            let _ = write!(said, r#" font-family="'{}'{more}, sans-serif""#, escaped(&family));
        }
        if differs(|one, other| one.weight != other.weight) {
            let _ = write!(said, r#" font-weight="{}""#, look.weight);
        }
        if differs(|one, other| one.size != other.size) {
            let _ = write!(said, r#" font-size="{}""#, num(look.size));
        }
        if differs(|one, other| (one.letter_spacing, one.size) != (other.letter_spacing, other.size))
            && (base.is_some() || look.letter_spacing != 0.0)
        {
            let _ = write!(said, r#" letter-spacing="{}""#, num(look.letter_spacing * look.size));
        }
        if differs(|one, other| one.color != other.color) {
            let (ink, opacity) = stored_color(&look.color).map_or_else(|| ("#000000".to_owned(), 1.0), |of| color(&of));
            let _ = write!(said, r#" fill="{ink}""#);
            if opacity < 1.0 || base.is_some() {
                let _ = write!(said, r#" fill-opacity="{}""#, num(opacity));
            }
        }
        said
    };
    let letters: Vec<char> = words.text.chars().collect();
    let (anchor, share) = match words.align.as_str() {
        "center" => (r#" text-anchor="middle""#, 0.5),
        "right" => (r#" text-anchor="end""#, 1.0),
        _ => ("", 0.0),
    };
    let top = words_top(placed);
    let _ = write!(out, r#"<text xml:space="preserve"{anchor}{}>"#, look(&words.look, None));
    for line in &laid.lines {
        let end =
            (line.start..line.end).rev().find(|at| letters.get(*at).is_some_and(|letter| !letter.is_whitespace())).map_or(line.start, |at| at + 1);
        if end == line.start {
            continue;
        }
        let _ = write!(out, r#"<tspan x="{}" y="{}">"#, num(line.left + line.width * share), num(top + line.baseline));
        let mut at = line.start;
        while at < end {
            let range = words.ranges.iter().find(|range| (range.start..range.end).contains(&at));
            let next = range
                .map_or_else(|| words.ranges.iter().map(|range| range.start).filter(|start| *start > at).min().unwrap_or(end), |range| range.end);
            let next = next.min(end).max(at + 1);
            let text: String = letters.get(at..next).unwrap_or_default().iter().collect();
            let own = range.map(|range| look(&range.look, Some(&words.look))).unwrap_or_default();
            let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            if own.is_empty() {
                out.push_str(&text);
            } else {
                let _ = write!(out, "<tspan{own}>{text}</tspan>");
            }
            at = next;
        }
        out.push_str("</tspan>");
    }
    out.push_str("</text>");
}

fn part(value: Option<&Value>, name: &str) -> f64 {
    value.and_then(|value| value.get(name)).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Where the whole picture lies in a box of `size` it covers: left, top, and how many points a pixel is. What
/// `crop` cuts off is not seen; of the rest, `focus` stays in sight.
pub fn covered(layer: &Layer, picture: Size, size: Size) -> [f64; 3] {
    let crop = layer.crop.as_ref();
    let [left, top, right, bottom] = ["left", "top", "right", "bottom"].map(|side| part(crop, side));
    let seen = [picture.width * (1.0 - left - right), picture.height * (1.0 - top - bottom)].map(|side| side.max(1e-6));
    let scale = (size.width / seen[0]).max(size.height / seen[1]);
    let x = -left * picture.width * scale - (seen[0] * scale - size.width) * layer.focus.x.clamp(0.0, 1.0);
    let y = -top * picture.height * scale - (seen[1] * scale - size.height) * layer.focus.y.clamp(0.0, 1.0);
    [x, y, scale]
}

fn image(out: &mut String, layer: &Layer, size: Size, options: &Options<'_>) {
    let bytes = layer.asset.as_ref().and_then(|asset: &AssetRef| options.blobs.get(asset.hash()?));
    let known = bytes.as_ref().and_then(|bytes| Picture::read(bytes));
    let (Some(asset), Some(bytes), Some(known)) = (&layer.asset, bytes, known) else {
        // A picture that is not there: its place, crossed out.
        let [w, h] = [size.width, size.height].map(num);
        let _ = write!(out, r##"<path fill="#E9E9E9" stroke="#A8A8A8" d="M0 0H{w}V{h}H0ZL{w} {h}M{w} 0L0 {h}"/>"##);
        return;
    };
    let [x, y, scale] = covered(layer, known.size(), size);
    let href = match options.pictures {
        Pictures::Named => asset.asset.clone(),
        Pictures::Inline => format!("data:{};base64,{}", known.mime, base64::engine::general_purpose::STANDARD.encode(&bytes)),
    };
    let upright = known.upright().map(|turn| format!(" {turn}")).unwrap_or_default();
    // A browser would turn it once more.
    let _ = write!(
        out,
        r#"<image style="image-orientation:none" preserveAspectRatio="none" width="{}" height="{}" transform="translate({} {}) scale({}){upright}" xlink:href="{href}"/>"#,
        known.width,
        known.height,
        num(x),
        num(y),
        (scale * 1e6).round() / 1e6,
    );
}

/// The dark squares of a QR code in the middle of `size`, with four squares of white around it; none for more than a code holds.
pub fn code(content: &str, size: Size) -> Option<String> {
    let code = qrcodegen::QrCode::encode_text(content, qrcodegen::QrCodeEcc::Medium).ok()?;
    let count = code.size();
    let side = size.width.min(size.height) / f64::from(count + 8);
    let [left, top] = [size.width, size.height].map(|room| (room - side * f64::from(count)) / 2.0);
    let mut out = String::new();
    for y in 0..count {
        let mut x = 0;
        while x < count {
            let from = x;
            while x < count && code.get_module(x, y) {
                x += 1;
            }
            if x > from {
                let [a, b] = [from, x].map(|at| num(left + side * f64::from(at)));
                let [c, d] = [y, y + 1].map(|at| num(top + side * f64::from(at)));
                let _ = write!(out, "M{a} {c}H{b}V{d}H{a}Z");
            }
            x += 1;
        }
    }
    Some(out)
}

/// How many points a square of the QR code is wide; none for more than a code holds.
pub fn module_side(content: &str, size: Size) -> Option<f64> {
    let code = qrcodegen::QrCode::encode_text(content, qrcodegen::QrCodeEcc::Medium).ok()?;
    Some(size.width.min(size.height) / f64::from(code.size() + 8))
}

/// Whether a layer hides what is behind it at `at`, a point of its own box: what is in it, and what is
/// see-through, does not count.
pub fn hides(layer: &Layer, size: Size, at: Point) -> bool {
    let solid = |color: &kition_kit::kdm::color::Color| self::color(color).1 >= 0.9;
    let filled = || match layer.fill.as_ref().and_then(stored_fill) {
        Some(Fill::Solid(color)) => solid(&color),
        Some(Fill::Gradient(gradient)) => gradient.stops.iter().all(|stop| solid(&stop.color)),
        _ => false,
    };
    let opaque = match layer.kind {
        Kind::Group => false,
        Kind::Image | Kind::Code => true,
        Kind::Frame | Kind::Shape | Kind::Text => filled(),
    };
    let inside = || (0.0..=size.width).contains(&at.x) && (0.0..=size.height).contains(&at.y);
    let paths = || if matches!(layer.kind, Kind::Shape | Kind::Image) && layer.geometry.is_some() { shape(layer, size) } else { box_of(layer, size) };
    let within = |part: &SubPath| part.fill != FillMode::None && part.path.contains((at.x, at.y).into());
    layer.opacity >= 0.9 && layer.blend == "normal" && opaque && inside() && paths().iter().any(within)
}

/// The outline of a layer's box.
fn box_of(layer: &Layer, size: Size) -> Vec<SubPath> {
    vec![SubPath { path: rounded(size, layer.corners), fill: FillMode::Norm, stroke: true, even_odd: false }]
}

/// Whether a QR code can hold `content`.
pub fn fits_code(content: &str) -> bool {
    qrcodegen::QrCode::encode_text(content, qrcodegen::QrCodeEcc::Medium).is_ok()
}

/// How far a layer is drawn over the edge of its box: its line, its shadow and its glow.
pub fn spill(layer: &Layer) -> f64 {
    let effects: Effects = layer.effects.as_ref().and_then(|effects| serde_json::from_value(effects.clone()).ok()).unwrap_or_default();
    let line = layer.stroke.as_ref().and_then(stored_line).filter(|line| line.pen_align != Some(PenAlign::Inside)).and_then(|line| line.width);
    let shadow = effects.shadow.as_ref().map_or(0.0, |shadow| shadow.blur.max(0.0) * 1.5 + shadow.distance.abs());
    shadow.max(effects.glow.as_ref().map_or(0.0, |glow| glow.size.max(0.0) * 2.0)).max(line.unwrap_or(0.0) / 2.0)
}

/// How far from a point what is drawn there may come from, by the effects of a layer.
pub fn reach(layer: &Layer) -> f64 {
    let Some(effects) = layer.effects.as_ref().and_then(|effects| serde_json::from_value::<Effects>(effects.clone()).ok()) else { return 0.0 };
    let shadow = |shadow: &Shadow| shadow.blur.max(0.0) * 1.5 + shadow.distance.abs();
    let within = effects.inner_shadow.as_ref().map_or(0.0, shadow).max(effects.soft_edge.unwrap_or(0.0).max(0.0) * 3.5);
    spill(layer).max(within)
}

/// Writes the filter of a layer's effects; none when there is nothing to draw.
fn filter(out: &mut String, names: &mut Names, effects: &Effects, placed: &Placed<'_>) -> Option<String> {
    let mut around = [0.0, 0.0, placed.size.width, placed.size.height];
    for layer in &placed.layers {
        layer.each(Spot::default(), &mut |held, spot| {
            let [left, top, right, bottom] = spot.bounds(held.size);
            around = [around[0].min(left), around[1].min(top), around[2].max(right), around[3].max(bottom)];
        });
    }
    let margin = spill(placed.layer) + 2.0 + placed.layer.words.as_ref().map_or(0.0, |words| words.look.size);
    let shadow = |of: &Shadow| {
        let (sin, cos) = of.angle.to_radians().sin_cos();
        let (rgb, opacity) = color(&of.color);
        (num(cos * of.distance), num(sin * of.distance), num(of.blur.max(0.0) / 2.0), rgb, num(opacity))
    };
    // A blur of nothing is left out: some readers of SVG draw nothing for it, others what they are given.
    let blurred = |blur: f64, of: &str| if blur <= 0.0 { String::new() } else { format!(r#"<feGaussianBlur{of} stdDeviation="{blur}"/>"#) };
    let mut steps = String::new();
    let (mut below, mut top) = (Vec::new(), "SourceGraphic");
    if let Some(edge) = effects.soft_edge.filter(|edge| *edge > 0.0) {
        let _ = write!(
            steps,
            r#"<feMorphology in="SourceAlpha" operator="erode" radius="{0}"/><feGaussianBlur stdDeviation="{0}" result="edge"/><feComposite in="SourceGraphic" in2="edge" operator="in" result="soft"/>"#,
            num(edge / 2.0)
        );
        top = "soft";
    }
    if let Some(of) = &effects.inner_shadow {
        let (dx, dy, blur, rgb, opacity) = shadow(of);
        let _ = write!(
            steps,
            r#"<feFlood flood-color="{rgb}" flood-opacity="{opacity}"/><feComposite in2="SourceAlpha" operator="out"/><feOffset dx="{dx}" dy="{dy}"/>{}<feComposite in2="SourceAlpha" operator="in" result="within"/><feMerge result="lit"><feMergeNode in="{top}"/><feMergeNode in="within"/></feMerge>"#,
            blurred(blur, "")
        );
        top = "lit";
    }
    if let Some(of) = effects.glow.as_ref().filter(|glow| glow.size > 0.0) {
        let (rgb, opacity) = color(&of.color);
        let _ = write!(
            steps,
            r#"<feMorphology in="SourceAlpha" operator="dilate" radius="{0}"/><feGaussianBlur stdDeviation="{0}" result="halo"/><feFlood flood-color="{rgb}" flood-opacity="{1}"/><feComposite in2="halo" operator="in" result="glow"/>"#,
            num(of.size.max(0.0) / 2.0),
            num(opacity)
        );
        below.push("glow");
    }
    if let Some(of) = &effects.shadow {
        let (dx, dy, blur, rgb, opacity) = shadow(of);
        let (soft, of) = (blurred(blur, r#" in="SourceAlpha""#), if blur <= 0.0 { r#" in="SourceAlpha""# } else { "" });
        let _ = write!(
            steps,
            r#"{soft}<feOffset{of} dx="{dx}" dy="{dy}" result="cast"/><feFlood flood-color="{rgb}" flood-opacity="{opacity}"/><feComposite in2="cast" operator="in" result="shadow"/>"#
        );
        below.insert(0, "shadow");
    }
    if steps.is_empty() {
        return None;
    }
    let name = names.name();
    let [x, y, w, h] = [around[0] - margin, around[1] - margin, around[2] - around[0] + margin * 2.0, around[3] - around[1] + margin * 2.0].map(num);
    let _ = write!(
        out,
        r#"<filter id="{name}" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB" x="{x}" y="{y}" width="{w}" height="{h}">{steps}<feMerge>"#
    );
    for step in below.into_iter().chain([top]) {
        let _ = write!(out, r#"<feMergeNode in="{step}"/>"#);
    }
    out.push_str("</feMerge></filter>");
    Some(name)
}

/// The frame of a placed layer, as agents read and write it.
pub fn frame(placed: &Placed<'_>) -> Value {
    let [x, y, width, height] = [placed.position.x, placed.position.y, placed.size.width, placed.size.height].map(num);
    json!({ "x": x, "y": y, "width": width, "height": height })
}
