//! An SVG as layers. Each shape, each text and each picture is a layer where it lies; a group with a name or a
//! look of its own stays a group, and a box that cuts what is in it becomes a frame. What the kit has nothing
//! like is drawn, twice as fine as it is shown, and put in its place as a picture.

use std::sync::atomic::{AtomicUsize, Ordering};

use kition_design_kdm::{Kind, Size};
use kition_design_model::brought::{Brought, NewLayer, NewPage, group};
use kition_design_scene::Picture;
use kition_office_core::kurbo::{Affine, Point, Rect, Shape as _, Vec2};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{self, BlendMode, FillRule, Group, ImageHrefResolver, ImageKind, Node, PaintOrder, Transform, Tree};
use serde_json::json;

use crate::outline::{self, Form, affine, bez, similar};
use crate::{boxed, paint, words};

/// More layers than this are more than a person arranges: the whole comes as one picture.
const MOST_LAYERS: usize = 5_000;
/// How deep groups stay groups. Deeper ones are drawn.
const MOST_DEEP: usize = 20;
/// How many pixels a point has in what is drawn, and the most a side and all pictures together have.
const FINE: f64 = 2.0;
const MOST_SIDE: f64 = 4_096.0;
const MOST_DRAWN: f64 = 200_000_000.0;

struct Reader {
    /// The page the file shows.
    page: Rect,
    count: usize,
    drawn: f64,
    /// There is more than is taken apart.
    too_much: bool,
}

/// Reads an SVG called `name`.
///
/// # Errors
///
/// When it is no SVG, or nothing can be seen in it.
pub fn read(name: &str, svg: &str) -> Result<Brought, String> {
    let missing = AtomicUsize::new(0);
    let options = usvg::Options {
        font_family: kition_design_kdm::view::DEFAULT_FAMILY.to_owned(),
        font_resolver: words::resolver(),
        image_href_resolver: ImageHrefResolver {
            resolve_data: ImageHrefResolver::default_data_resolver(),
            // A file next to it, or an address: nothing outside of the file is read.
            resolve_string: Box::new(|_, _| {
                missing.fetch_add(1, Ordering::Relaxed);
                None
            }),
        },
        ..usvg::Options::default()
    };
    let tree = Tree::from_str(svg, &options).map_err(|error| format!("unsupported-format: the SVG cannot be read: {error}"))?;
    drop(options);
    let size = Size { width: f64::from(tree.size().width()), height: f64::from(tree.size().height()) };
    let mut reader = Reader { page: Rect::new(0.0, 0.0, size.width, size.height), count: 0, drawn: 0.0, too_much: false };
    let mut layers = reader.children(tree.root(), 0);
    if reader.too_much {
        layers = whole(&tree, size).into_iter().collect();
    }
    let mut page = NewPage { name: name.to_owned(), size, fill: None, layers };
    background(&mut page);
    Ok(Brought { pages: vec![page], missing_images: missing.load(Ordering::Relaxed) })
}

/// A plain box behind everything, as large as the page, is what the page is filled with; not one that is seen
/// through, which lies on white as any page does.
fn background(page: &mut NewPage) {
    let covers = |layer: &NewLayer| {
        let near = |one: f64, other: f64| (one - other).abs() < 0.5;
        let plain = layer.fields.keys().all(|name| name == "fill");
        let is_clear = layer.fields.get("fill").and_then(|fill| fill.pointer("/color/alpha")).is_some_and(|alpha| alpha.as_f64() < Some(1.0));
        layer.kind == Kind::Shape
            && plain
            && !is_clear
            && near(layer.position.x, 0.0)
            && near(layer.position.y, 0.0)
            && near(layer.size.width, page.size.width)
            && near(layer.size.height, page.size.height)
    };
    if page.layers.first().is_some_and(covers) {
        page.fill = page.layers.remove(0).fields.remove("fill");
    }
}

/// A name somebody gave, not one a program did.
fn given_name(id: &str) -> Option<String> {
    // Some programs write a character that an id cannot have as its number.
    let mut parts = id.split("_x");
    let mut name = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let coded = part.split_once('_').filter(|(code, _)| (2..=5).contains(&code.len()));
        let coded = coded.and_then(|(code, rest)| Some((char::from_u32(u32::from_str_radix(code, 16).ok()?)?, rest)));
        match coded {
            Some((letter, rest)) => name.extend([letter].into_iter().chain(rest.chars())),
            None => name.extend("_x".chars().chain(part.chars())),
        }
    }
    let name = name.trim().to_owned();
    const PLAIN: [&str; 22] = [
        "g", "group", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "shape", "text", "tspan", "image", "use", "svg", "layer",
        "vector", "union", "subtract", "mask", "clip", "frame",
    ];
    let word = name.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '_' | '-' | ' ' | '.')).to_lowercase();
    (!word.is_empty() && !PLAIN.contains(&word.as_str())).then_some(name)
}

fn bounds_of(rect: usvg::Rect) -> Rect {
    Rect::new(f64::from(rect.left()), f64::from(rect.top()), f64::from(rect.right()), f64::from(rect.bottom()))
}

/// `rect` as the box of a layer, and its layer.
fn layer(kind: Kind, name: &str, rect: Rect) -> NewLayer {
    let (position, size) = boxed(rect.x0, rect.y0, rect.width(), rect.height());
    NewLayer::new(kind, name, position, size)
}

fn png(name: &str, rect: Rect, pixels: &Pixmap) -> Option<NewLayer> {
    if pixels.data().chunks(4).all(|pixel| pixel.last() == Some(&0)) {
        return None;
    }
    Some(NewLayer { picture: Some(pixels.encode_png().ok()?), is_drawn: true, ..layer(Kind::Image, name, rect) })
}

/// All of the file as one picture.
fn whole(tree: &Tree, size: Size) -> Option<NewLayer> {
    let fine = (MOST_SIDE / size.width.max(size.height)).min(FINE);
    let side = |side: f64| (side * fine).round().max(1.0) as u32;
    let mut pixels = Pixmap::new(side(size.width), side(size.height))?;
    resvg::render(tree, Transform::from_scale(fine as f32, fine as f32), &mut pixels.as_mut());
    png("Picture", Rect::new(0.0, 0.0, size.width, size.height), &pixels)
}

/// The one outline a clip path has, on the page; none when it has several or is cut itself.
fn clip_outline(clip: &usvg::ClipPath, around: Affine) -> Option<outline::Clip> {
    fn only(group: &Group) -> Option<&usvg::Path> {
        if group.clip_path().is_some() || group.mask().is_some() {
            return None;
        }
        match group.children() {
            [Node::Path(path)] => Some(path),
            [Node::Group(group)] => only(group),
            _ => None,
        }
    }
    let path = only(clip.root()).filter(|_| clip.clip_path().is_none())?;
    let own = around * affine(clip.transform()) * affine(path.abs_transform()) * bez(path.data());
    let is_even_odd = path.fill().is_some_and(|fill| fill.rule() == FillRule::EvenOdd);
    let own = if is_even_odd { outline::without_even_odd(&own)? } else { own };
    Some(outline::Clip { corners: outline::as_box(&own), bounds: own.bounding_box(), path: own })
}

impl Reader {
    fn children(&mut self, group: &Group, depth: usize) -> Vec<NewLayer> {
        let (mut layers, held) = (Vec::new(), group.abs_transform());
        for node in group.children() {
            if self.too_much {
                break;
            }
            let new = match node {
                Node::Group(inner) => self.group(node, inner, held, depth),
                Node::Path(path) => self.path(node, path, held),
                Node::Image(image) => self.image(node, image, held),
                Node::Text(text) => self.text(node, text, held),
            };
            layers.extend(new);
        }
        layers
    }

    fn add(&mut self, layer: NewLayer) -> NewLayer {
        self.count += 1;
        self.too_much |= self.count > MOST_LAYERS;
        layer
    }

    /// A node drawn as it looks. `held`: the transform of the group that holds it.
    fn drawn(&mut self, node: &Node, held: Transform) -> Vec<NewLayer> {
        let Some(own) = node.abs_layer_bounding_box() else { return Vec::new() };
        let bounds = bounds_of(own.to_rect());
        let seen = bounds.intersect(self.page);
        // One beside the page is left whole, but not made larger than the page.
        let seen = if seen.width() > 0.0 && seen.height() > 0.0 { seen } else { bounds };
        let fine = (MOST_SIDE / seen.width().max(seen.height()).max(1e-6)).min(FINE);
        let side = |side: f64| (side * fine).ceil().clamp(1.0, MOST_SIDE);
        let (width, height) = (side(seen.width()), side(seen.height()));
        self.drawn += width * height;
        if self.drawn > MOST_DRAWN {
            self.too_much = true;
            return Vec::new();
        }
        let Some(mut pixels) = Pixmap::new(width as u32, height as u32) else { return Vec::new() };
        // The node is drawn as if its own box were at the start, and without the transform of what holds it.
        let turn = Transform::from_scale(fine as f32, fine as f32)
            .pre_translate(-seen.x0 as f32, -seen.y0 as f32)
            .pre_concat(held)
            .pre_translate(own.x(), own.y());
        if resvg::render_node(node, turn, &mut pixels.as_mut()).is_none() {
            return Vec::new();
        }
        let name = given_name(node.id()).unwrap_or_else(|| "Picture".to_owned());
        let rect = Rect::from_origin_size(seen.origin(), (width / fine, height / fine));
        png(&name, rect, &pixels).map(|layer| self.add(layer)).into_iter().collect()
    }

    fn group(&mut self, node: &Node, group: &Group, held: Transform, depth: usize) -> Vec<NewLayer> {
        if !group.filters().is_empty() || group.mask().is_some() || depth >= MOST_DEEP {
            return self.drawn(node, held);
        }
        let mut layers = self.children(group, depth + 1);
        if layers.is_empty() {
            return layers;
        }
        if let Some(clip) = group.clip_path() {
            match clip_outline(clip, affine(group.abs_transform()))
                .and_then(|clip| self.clipped(clip, &layers, bounds_of(group.abs_stroke_bounding_box())))
            {
                Some(cut) => layers = cut,
                None => return self.drawn(node, held),
            }
        }
        let name = given_name(group.id());
        let opacity = f64::from(group.opacity().get());
        let (is_seen_through, is_mixed) = (opacity < 0.9995, group.blend_mode() != BlendMode::Normal);
        let mut look = Vec::new();
        if is_mixed {
            look.push(("blendMode", json!(paint::blend(group.blend_mode()))));
        }
        if let [only] = layers.as_mut_slice()
            && !(is_mixed && only.fields.contains_key("blendMode"))
        {
            if is_seen_through {
                let own = only.fields.get("opacity").and_then(serde_json::Value::as_f64).unwrap_or(1.0);
                look.push(("opacity", json!((own * opacity * 1e3).round() / 1e3)));
            }
            only.fields.extend(look.into_iter().map(|(name, value)| (name.to_owned(), value)));
            // The words of a text say more than what a program called it.
            if let Some(name) = name.filter(|_| only.kind != Kind::Text) {
                only.name = name;
            }
            return layers;
        }
        if !is_seen_through && !is_mixed && (name.is_none() || layers.len() == 1) {
            return layers;
        }
        if is_seen_through {
            look.push(("opacity", json!((opacity * 1e3).round() / 1e3)));
        }
        let mut one = self::group(name.as_deref().unwrap_or("Group"), layers);
        one.fields.extend(look.into_iter().map(|(name, value)| (name.to_owned(), value)));
        vec![self.add(one)]
    }

    /// Layers that an outline cuts: a picture has the outline itself, others go in a frame. None when that cannot
    /// say it.
    fn clipped(&mut self, clip: outline::Clip, layers: &[NewLayer], content: Rect) -> Option<Vec<NewLayer>> {
        let near = 0.5;
        let within = |inner: Rect, outer: Rect| {
            inner.x0 >= outer.x0 - near && inner.y0 >= outer.y0 - near && inner.x1 <= outer.x1 + near && inner.y1 <= outer.y1 + near
        };
        if clip.corners == Some([0.0; 4]) && within(content, clip.bounds) {
            return Some(layers.to_vec());
        }
        if let [only] = layers
            && only.kind == Kind::Image
            && ["rotation", "geometry", "corners", "crop"].iter().all(|field| !only.fields.contains_key(*field))
        {
            let whole = Rect::new(only.position.x, only.position.y, only.position.x + only.size.width, only.position.y + only.size.height);
            let seen = if clip.corners == Some([0.0; 4]) { clip.bounds.intersect(whole) } else { clip.bounds };
            if within(seen, whole) && seen.width() > 0.01 && seen.height() > 0.01 {
                let part = |cut: f64, side: f64| ((cut / side).clamp(0.0, 0.99) * 1e5).round() / 1e5;
                let [left, right] = [seen.x0 - whole.x0, whole.x1 - seen.x1].map(|cut| part(cut, whole.width()));
                let [top, bottom] = [seen.y0 - whole.y0, whole.y1 - seen.y1].map(|cut| part(cut, whole.height()));
                let (position, size) = boxed(seen.x0, seen.y0, seen.width(), seen.height());
                let mut cut = NewLayer { position, size, ..only.clone() };
                if left + right > 0.99 || top + bottom > 0.99 {
                    return None;
                }
                if left + right + top + bottom > 0.0005 {
                    cut = cut.with("crop", json!({ "left": left, "top": top, "right": right, "bottom": bottom }));
                }
                cut = match (clip.corners, outline::form(&clip.path)) {
                    (_, Form::Ellipse) => cut.with("geometry", json!({ "preset": "ellipse" })),
                    (Some([0.0, 0.0, 0.0, 0.0]), _) => cut,
                    (Some(corners), _) => cut.with("corners", outline::corners(corners)),
                    (None, _) => cut.with("geometry", outline::geometry(&clip.path, true, true)),
                };
                return Some(vec![cut]);
            }
        }
        let corners = clip.corners?;
        let mut frame = layer(Kind::Frame, "Frame", clip.bounds).with("clip", json!(true));
        if corners != [0.0; 4] {
            frame = frame.with("corners", outline::corners(corners));
        }
        frame.layers = layers.to_vec();
        for inner in &mut frame.layers {
            inner.position.x -= clip.bounds.x0;
            inner.position.y -= clip.bounds.y0;
        }
        Some(vec![self.add(frame)])
    }

    fn path(&mut self, node: &Node, path: &usvg::Path, held: Transform) -> Vec<NewLayer> {
        if !path.is_visible() {
            return Vec::new();
        }
        match shapes(path, affine(path.abs_transform())) {
            Some(layers) => layers.into_iter().map(|layer| self.add(layer)).collect(),
            None => self.drawn(node, held),
        }
    }

    fn image(&mut self, node: &Node, image: &usvg::Image, held: Transform) -> Vec<NewLayer> {
        if !image.is_visible() {
            return Vec::new();
        }
        match picture(image, affine(image.abs_transform())) {
            Some(layer) => vec![self.add(layer)],
            None => self.drawn(node, held),
        }
    }

    fn text(&mut self, node: &Node, text: &usvg::Text, held: Transform) -> Vec<NewLayer> {
        let place = affine(text.abs_transform());
        if let Some(layers) = words::texts(text, place) {
            return layers.into_iter().map(|layer| self.add(layer)).collect();
        }
        let Some(layers) = outlined(text.flattened(), place) else { return self.drawn(node, held) };
        let layers: Vec<NewLayer> = layers.into_iter().map(|layer| self.add(layer)).collect();
        let words: String = text.chunks().iter().map(|chunk| chunk.text()).collect::<String>().trim().chars().take(40).collect();
        let name = if words.is_empty() { "Outlines" } else { &words };
        match layers.len() {
            0 => layers,
            1 => layers.into_iter().map(|layer| NewLayer { name: name.to_owned(), ..layer }).collect(),
            _ => vec![self.add(self::group(name, layers))],
        }
    }
}

/// The outlines of words; none when a letter is a picture, or filled with what the kit does not have.
fn outlined(words: &Group, place: Affine) -> Option<Vec<NewLayer>> {
    let mut layers = Vec::new();
    for node in words.children() {
        let Node::Path(path) = node else { return None };
        if path.is_visible() {
            layers.extend(shapes(path, place * affine(path.abs_transform()))?);
        }
    }
    Some(layers)
}

/// A picture as a layer; none when it is mirrored, pulled out of its proportions or itself a drawing.
fn picture(image: &usvg::Image, place: Affine) -> Option<NewLayer> {
    let (ImageKind::JPEG(bytes) | ImageKind::PNG(bytes) | ImageKind::GIF(bytes) | ImageKind::WEBP(bytes)) = image.kind() else { return None };
    if Picture::read(bytes)?.orientation != 1 {
        return None;
    }
    let way = similar(place).filter(|way| !way.mirrored)?;
    let own = Size { width: f64::from(image.size().width()), height: f64::from(image.size().height()) };
    let (width, height) = (own.width * way.scale, own.height * way.scale);
    let middle = place * Point::new(own.width / 2.0, own.height / 2.0);
    let rect = Rect::from_center_size(middle, (width, height));
    let layer = NewLayer { picture: Some(bytes.to_vec()), ..layer(Kind::Image, "Picture", rect) };
    Some(if way.turn == 0.0 { layer } else { layer.with("rotation", degrees(way.turn)) })
}

fn degrees(turn: f64) -> serde_json::Value {
    json!((turn.to_degrees().rem_euclid(360.0) * 1e3).round() / 1e3)
}

/// An outline with what fills it and what is drawn along it; none when the kit has no such paint.
fn shapes(path: &usvg::Path, place: Affine) -> Option<Vec<NewLayer>> {
    let own = bez(path.data());
    let way = similar(place);
    // A box or an ellipse that is turned stays one, turned.
    let turned = way.filter(|way| !way.mirrored && way.turn != 0.0).and_then(|way| {
        let large = Affine::scale(way.scale) * own.clone();
        let form = outline::form(&large);
        (form != Form::Other).then_some((large, form, way))
    });
    let (outline, form, to_outline) = match &turned {
        Some((large, form, way)) => (large.clone(), form.clone(), Affine::scale(way.scale)),
        None => {
            let own = place * own.clone();
            let form = outline::form(&own);
            (own, form, place)
        }
    };
    let bounds = outline.bounding_box();
    let size = Size { width: bounds.width(), height: bounds.height() };
    if !(size.width.is_finite() && size.height.is_finite()) || size.width.max(size.height) < 1e-6 {
        return Some(Vec::new());
    }
    let to_box = Affine::translate(Vec2::new(-bounds.x0, -bounds.y0)) * to_outline;
    // One that is all clear is as good as none.
    let own_fill = path.fill().filter(|fill| fill.opacity().get() > 0.0);
    let fill = match own_fill {
        Some(fill) => Some(paint::fill(fill.paint(), fill.opacity().get(), to_box, size)?),
        None => None,
    };
    let is_filled = fill.is_some();
    let is_even_odd = own_fill.is_some_and(|fill| fill.rule() == FillRule::EvenOdd);
    let outline = if is_even_odd && form == Form::Other { outline::without_even_odd(&outline)? } else { outline };
    let name = given_name(path.id());
    let called = |usual: &str| name.clone().unwrap_or_else(|| usual.to_owned());

    let shape = |fill: Option<serde_json::Value>, line: Option<serde_json::Value>| {
        let usual = match form {
            Form::Box(_) => "Rectangle",
            Form::Ellipse => "Ellipse",
            Form::Other if fill.is_none() => "Line",
            Form::Other => "Shape",
        };
        let rect = match &turned {
            // About its middle, wherever that came to lie.
            Some((_, _, way)) => {
                let middle = place * (Affine::scale(1.0 / way.scale) * bounds.center());
                Rect::from_center_size(middle, (size.width, size.height))
            }
            None => bounds,
        };
        let mut layer = layer(Kind::Shape, &called(usual), rect);
        layer = match &form {
            Form::Box([0.0, 0.0, 0.0, 0.0]) => layer,
            Form::Box(corners) => layer.with("corners", outline::corners(*corners)),
            Form::Ellipse => layer.with("geometry", json!({ "preset": "ellipse" })),
            Form::Other => layer.with("geometry", outline::geometry(&outline, fill.is_some(), true)),
        };
        if let Some((_, _, way)) = &turned {
            layer = layer.with("rotation", degrees(way.turn));
        }
        if let Some(fill) = fill {
            layer = layer.with("fill", fill);
        }
        match line {
            Some(line) => layer.with("stroke", line),
            None => layer,
        }
    };
    let Some(line) = path.stroke().filter(|line| line.opacity().get() > 0.0) else {
        return Some(if is_filled { vec![shape(fill, None)] } else { Vec::new() });
    };

    // A line that is as wide everywhere is the stroke of the shape; one that a transform pulls, or whose dashes
    // start in the middle of one, is an outline of its own.
    let scale = way.map(|way| way.scale).filter(|_| line.dasharray().is_none() || line.dashoffset() == 0.0);
    if let Some(scale) = scale {
        let stroke = paint::stroke(line, scale, to_box, size)?;
        if is_filled && path.paint_order() == PaintOrder::StrokeAndFill {
            return Some(vec![shape(None, Some(stroke)), shape(fill, None)]);
        }
        return Some(vec![shape(fill, Some(stroke))]);
    }
    let [a, b, c, d, ..] = place.as_coeffs();
    let drawn = place * outline::of_a_line(&own, line, (a * d - b * c).abs().sqrt());
    let around = drawn.bounding_box();
    let its_size = Size { width: around.width(), height: around.height() };
    let to_its_box = Affine::translate(Vec2::new(-around.x0, -around.y0)) * place;
    let ink = paint::fill(line.paint(), line.opacity().get(), to_its_box, its_size)?;
    let line = layer(Kind::Shape, &called("Line"), around).with("geometry", outline::geometry(&drawn, true, false)).with("fill", ink);
    let mut all: Vec<NewLayer> = if is_filled { vec![shape(fill, None)] } else { Vec::new() };
    let at = if path.paint_order() == PaintOrder::StrokeAndFill { 0 } else { all.len() };
    all.insert(at, line);
    Some(all)
}
