//! An SVG as layers. Each shape, each text and each picture is a layer where it lies; a group with a name or a
//! look of its own stays a group, and a box that cuts what is in it becomes a frame. What the kit has nothing
//! like is drawn, twice as fine as it is shown, and put in its place as a picture.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use kition_design_kdm::{Kind, Size};
use kition_design_model::brought::{Brought, NewLayer, NewPage, Origin, group};
use kition_design_scene::Picture;
use kition_office_core::kurbo::{Affine, Point, Rect, Shape as _, Vec2};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{self, BlendMode, FillRule, Group, ImageHrefResolver, ImageKind, Node, PaintOrder, Transform, Tree};
use serde_json::json;

use crate::native::source::{self, MARK, PROBE, ROOT, Source};
use crate::outline::{self, Form, affine, bez, similar};
use crate::{boxed, css, paint, words};

/// More layers than this are more than a person arranges: the whole comes as one picture.
const MOST_LAYERS: usize = 5_000;
/// How deep groups stay groups. Deeper ones are drawn.
const MOST_DEEP: usize = 20;
/// How many pixels a point has in what is drawn, and the most a side and all pictures together have.
const FINE: f64 = 2.0;
const MOST_SIDE: f64 = 4_096.0;
const MOST_DRAWN: f64 = 200_000_000.0;

/// Of a file that is opened itself: which element is which, and what of them a save asks for.
struct Marks<'a> {
    source: &'a Source,
    names: HashMap<String, usize>,
    /// Where what an element holds has its coordinates on the page.
    places: HashMap<usize, Affine>,
    /// Elements that cut, but nothing of what they hold now.
    loose: Vec<usize>,
    /// The element that what is read now is one with, wherever in the file it is written.
    within: Option<usize>,
    /// The innermost element that is read now. A picture's own name is on the group the parser puts around it.
    inner: Option<usize>,
}

/// What a file that is opened itself holds.
pub struct Read {
    pub page: NewPage,
    /// The box behind everything, which fills the page.
    pub background: Option<Origin>,
    pub places: HashMap<usize, Affine>,
    pub loose: Vec<usize>,
}

struct Reader<'a> {
    /// The page the file shows.
    page: Rect,
    count: usize,
    /// How many layers there may be.
    most: usize,
    drawn: f64,
    /// There is more than is taken apart.
    too_much: bool,
    marks: Option<Marks<'a>>,
}

/// Reads the text of an SVG. Answers how many pictures it names and does not hold, too.
fn parsed(svg: &str) -> Result<(Tree, usize), String> {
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
    Ok((tree, missing.load(Ordering::Relaxed)))
}

fn size_of(tree: &Tree) -> Size {
    Size { width: f64::from(tree.size().width()), height: f64::from(tree.size().height()) }
}

/// Reads an SVG called `name`.
///
/// # Errors
///
/// When it is no SVG, or nothing can be seen in it.
pub fn read(name: &str, svg: &str) -> Result<Brought, String> {
    let (tree, missing_images) = parsed(svg)?;
    let size = size_of(&tree);
    let page = Rect::new(0.0, 0.0, size.width, size.height);
    let mut reader = Reader { page, count: 0, most: MOST_LAYERS, drawn: 0.0, too_much: false, marks: None };
    let mut layers = reader.children(tree.root(), 0);
    if reader.too_much {
        layers = whole(&tree, size).into_iter().collect();
    }
    let mut page = NewPage { name: name.to_owned(), size, fill: None, layers };
    background(&mut page);
    Ok(Brought { pages: vec![page], missing_images })
}

/// Reads an SVG that is opened itself: every layer says which element of `source` it is.
///
/// # Errors
///
/// When it cannot be read.
pub fn read_native(name: &str, source: &Source) -> Result<Read, String> {
    let (text, names) = source.marked();
    let (tree, _) = parsed(&css::plain(&text))?;
    let size = size_of(&tree);
    let page = Rect::new(0.0, 0.0, size.width, size.height);
    let marks = Marks { source, names, places: HashMap::from([(ROOT, Affine::IDENTITY)]), loose: Vec::new(), within: None, inner: None };
    let most = kition_design_kdm::MAX_LAYERS * 3 / 4;
    let mut reader = Reader { page, count: 0, most, drawn: 0.0, too_much: false, marks: Some(marks) };
    let mut layers = reader.children(tree.root(), 0);
    if reader.too_much {
        let origin = Origin { unit: ROOT, leaf: None, holds: false, opacity: None, is_wrapped: false, hidden: Vec::new() };
        layers = whole(&tree, size).map(|layer| NewLayer { origin: Some(origin), ..layer }).into_iter().collect();
    }
    let mut page = NewPage { name: name.to_owned(), size, fill: None, layers };
    let background = background(&mut page).and_then(|layer| layer.origin);
    let (places, loose) = reader.marks.map(|marks| (marks.places, marks.loose)).unwrap_or_default();
    Ok(Read { page, background, places, loose })
}

/// A plain box behind everything, as large as the page, is what the page is filled with; not one that is seen
/// through, which lies on white as any page does. Answers that box, which is no layer then.
fn background(page: &mut NewPage) -> Option<NewLayer> {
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
    if !page.layers.first().is_some_and(covers) {
        return None;
    }
    let mut layer = page.layers.remove(0);
    page.fill = layer.fields.remove("fill");
    Some(layer)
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

impl Reader<'_> {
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
        if self.marks.is_some() {
            self.too_much |= !with_origins(&mut layers);
        }
        layers
    }

    fn add(&mut self, layer: NewLayer) -> NewLayer {
        self.count += 1;
        self.too_much |= self.count > self.most;
        layer
    }

    fn marked(&self, id: &str) -> Option<usize> {
        self.marks.as_ref().and_then(|marks| marks.names.get(id)).copied()
    }

    /// The name somebody gave an element: said as such, or its id.
    fn name(&self, id: &str) -> Option<String> {
        self.marked(id).and_then(|at| self.said_name(at)).or_else(|| given_name(id).filter(|_| !id.starts_with(MARK)))
    }

    /// The name of a node, or of the one thing in it: what is drawn with a filter is in a group without a name.
    fn name_of(&self, node: &Node) -> Option<String> {
        self.name(node.id()).or_else(|| match node {
            Node::Group(group) => match group.children() {
                [only] => self.name_of(only),
                _ => None,
            },
            _ => None,
        })
    }

    fn said_name(&self, at: usize) -> Option<String> {
        let tag = self.marks.as_ref()?.source.tag(at);
        let said = source::attribute(tag, "data-name").or_else(|| source::attribute(tag, "inkscape:label"))?;
        let name = source::unescaped(said);
        (!name.trim().is_empty()).then_some(name)
    }

    /// The element all of a node is.
    fn element_of(&self, node: &Node) -> Option<usize> {
        let source = self.marks.as_ref()?.source;
        if let Some(at) = self.marked(node.id()) {
            return Some(at);
        }
        let group = match node {
            Node::Group(group) => group,
            Node::Image(_) => return self.marks.as_ref()?.inner,
            _ => return None,
        };
        let around = |one: usize, other: usize| {
            if source.holds(one, other) { one } else { source.above(one).find(|at| source.holds(*at, other)).unwrap_or(ROOT) }
        };
        group.children().iter().filter_map(|node| self.element_of(node)).reduce(around)
    }

    /// The elements that hide `at`, of those `unit` is one with.
    fn hidden_by(source: &Source, at: usize, unit: usize) -> Vec<usize> {
        let around = source.above(at).filter(|above| *above != ROOT && source.holds(unit, *above));
        std::iter::once(at).chain(around).filter(|at| source.element(*at).is_some_and(|element| element.is_hidden)).collect()
    }

    /// Says of layers that they, and nothing else, are the element `at`, which says it is so opaque.
    fn credit(&self, mut layers: Vec<NewLayer>, at: Option<usize>, opacity: f64) -> Vec<NewLayer> {
        let (Some(marks), Some(at)) = (&self.marks, at) else { return layers };
        let unit = marks.within.unwrap_or_else(|| marks.source.one_with(at));
        let (is_own, is_one) = (unit == at, layers.len() == 1);
        let hidden = Self::hidden_by(marks.source, at, unit);
        let name = self.said_name(at).filter(|_| is_one);
        for layer in &mut layers {
            layer.origin = Some(Origin {
                unit,
                leaf: (is_own && is_one && layer.kind == Kind::Shape).then_some(at),
                holds: false,
                opacity: is_own.then_some(opacity),
                is_wrapped: false,
                hidden: hidden.clone(),
            });
            layer.layers.iter_mut().for_each(without_origin);
            if !hidden.is_empty() {
                layer.fields.insert("hidden".into(), json!(true));
            }
            if let Some(name) = &name {
                layer.name.clone_from(name);
            }
        }
        layers
    }

    /// Says of a layer that holds others which element it is: one that holds theirs, when it can be taken apart.
    fn credit_holder(&self, mut layer: NewLayer, node: &Node) -> NewLayer {
        let own = self.marked(node.id());
        let Some(marks) = &self.marks else { return layer };
        match own.filter(|at| marks.within.is_none() && marks.source.one_with(*at) == *at) {
            Some(unit) => {
                layer.origin = Some(Origin { unit, leaf: None, holds: true, opacity: Some(1.0), is_wrapped: false, hidden: Vec::new() });
                layer
            }
            None => {
                let at = self.element_of(node);
                self.credit(vec![layer.clone()], at, 1.0).pop().unwrap_or(layer)
            }
        }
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
        let name = self.name_of(node).unwrap_or_else(|| "Picture".to_owned());
        let rect = Rect::from_origin_size(seen.origin(), (width / fine, height / fine));
        let layers: Vec<NewLayer> = png(&name, rect, &pixels).map(|layer| self.add(layer)).into_iter().collect();
        let opacity = if let Node::Group(group) = node { f64::from(group.opacity().get()) } else { 1.0 };
        self.credit(layers, self.element_of(node), opacity)
    }

    fn group(&mut self, node: &Node, group: &Group, held: Transform, depth: usize) -> Vec<NewLayer> {
        let own = self.marked(group.id());
        // What is written elsewhere and used here is one with the element that uses it.
        let mut enters = false;
        let around = self.marks.as_ref().and_then(|marks| marks.inner);
        if let (Some(marks), Some(at)) = (&mut self.marks, own) {
            marks.inner = Some(at);
        }
        if let (Some(marks), Some(at)) = (&mut self.marks, own)
            && marks.within.is_none()
        {
            marks.places.insert(at, affine(group.abs_transform()));
            if marks.source.element(at).is_some_and(|element| !element.is_open()) {
                (marks.within, enters) = (Some(marks.source.one_with(at)), true);
            }
        }
        let layers = self.group_within(node, group, held, depth);
        if let Some(marks) = &mut self.marks {
            marks.inner = around;
            if enters {
                marks.within = None;
            }
        }
        layers
    }

    fn group_within(&mut self, node: &Node, group: &Group, held: Transform, depth: usize) -> Vec<NewLayer> {
        if !group.filters().is_empty() || group.mask().is_some() || depth >= MOST_DEEP {
            return self.drawn(node, held);
        }
        let own = self.marked(group.id());
        let name = self.name(group.id());
        let opacity = f64::from(group.opacity().get());
        let (is_seen_through, is_mixed) = (opacity < 0.9995, group.blend_mode() != BlendMode::Normal);
        // Every group of a file that is opened itself is here, and most of them only put things together.
        let is_layer = self.marks.is_none() || name.is_some() || is_seen_through || is_mixed || group.clip_path().is_some();
        let mut layers = self.children(group, depth + usize::from(is_layer));
        if let Some(code) = own.and_then(|at| self.code(at, group, &layers)) {
            layers = self.credit(vec![code], own, 1.0);
        }
        if layers.is_empty() {
            return layers;
        }
        if let Some(clip) = group.clip_path() {
            let bounds = bounds_of(group.abs_stroke_bounding_box());
            let clip = clip_outline(clip, affine(group.abs_transform()));
            let covers = |clip: &outline::Clip| clip.bounds.union(self.page) == clip.bounds;
            let covers_all = clip.as_ref().is_some_and(covers);
            match clip.and_then(|clip| self.clipped(clip, &layers, bounds)) {
                Some(None) => {
                    if let (Some(marks), Some(at), false) = (&mut self.marks, own, covers_all) {
                        marks.loose.push(at);
                    }
                }
                Some(Some(cut)) if cut.kind == Kind::Frame => layers = vec![self.credit_holder(cut, node)],
                Some(Some(cut)) => {
                    let at = own.or_else(|| self.element_of(node));
                    let hidden = cut.fields.get("hidden").cloned();
                    let by = cut.origin.as_ref().map(|origin| origin.hidden.clone()).unwrap_or_default();
                    layers = self.credit(vec![cut], at, 1.0);
                    if let (Some(layer), Some(hidden)) = (layers.first_mut(), hidden) {
                        layer.fields.insert("hidden".into(), hidden);
                        layer.origin.iter_mut().for_each(|origin| origin.hidden.extend(by.iter().filter(|at| **at != origin.unit)));
                    }
                }
                None => return self.drawn(node, held),
            }
        }
        let is_hidden = own.is_some_and(|at| self.marks.as_ref().and_then(|marks| marks.source.element(at)).is_some_and(|element| element.is_hidden));
        let mut look = Vec::new();
        if is_mixed {
            look.push(("blendMode", json!(paint::blend(group.blend_mode()))));
        }
        if is_hidden {
            look.push(("hidden", json!(true)));
        }
        if let [only] = layers.as_mut_slice()
            && !(is_mixed && only.fields.contains_key("blendMode"))
        {
            if is_seen_through {
                let own = only.fields.get("opacity").and_then(serde_json::Value::as_f64).unwrap_or(1.0);
                look.push(("opacity", json!((own * opacity * 1e3).round() / 1e3)));
            }
            only.fields.extend(look.into_iter().map(|(name, value)| (name.to_owned(), value)));
            if let Some(origin) = &mut only.origin {
                let is_its = own.is_none_or(|at| at == origin.unit);
                match &mut origin.opacity {
                    Some(held) if is_its => *held *= opacity,
                    _ => origin.is_wrapped |= is_seen_through || is_mixed,
                }
                if let Some(at) = own.filter(|at| is_hidden && !origin.hidden.contains(at)) {
                    origin.hidden.push(at);
                }
            }
            let says = only.origin.as_ref().and_then(|origin| self.said_name(origin.unit)).is_some();
            // The words of a text say more than what a program called it.
            if let Some(name) = name.filter(|_| only.kind != Kind::Text && !says) {
                only.name = name;
            }
            return layers;
        }
        if look.is_empty() && !is_seen_through && (name.is_none() || layers.len() == 1) {
            return layers;
        }
        if is_seen_through {
            look.push(("opacity", json!((opacity * 1e3).round() / 1e3)));
        }
        let mut one = self::group(name.as_deref().unwrap_or("Group"), layers);
        one = self.credit_holder(one, node);
        one.fields.extend(look.into_iter().map(|(name, value)| (name.to_owned(), value)));
        if let Some(origin) = &mut one.origin {
            origin.opacity = origin.opacity.map(|own| own * opacity);
            origin.hidden.extend(own.filter(|at| is_hidden && !origin.hidden.contains(at)));
        }
        vec![self.add(one)]
    }

    /// The QR code that the element `at`, read as `layers`, says it is. None when what it draws is another one, or it
    /// is filled with more than a color: it is the shapes it is drawn with then.
    fn code(&self, at: usize, group: &Group, layers: &[NewLayer]) -> Option<NewLayer> {
        let source = self.marks.as_ref()?.source;
        let content = source::unescaped(source::attribute(source.tag(at), source::CODE)?);
        let ([Node::Path(behind), Node::Path(_)], [back, front]) = (group.children(), layers) else { return None };
        let has_only =
            |layer: &NewLayer, fields: &[&str]| layer.kind == Kind::Shape && layer.fields.keys().all(|field| fields.contains(&field.as_str()));
        let is_plain = has_only(back, &["fill", "corners", "rotation"]) && has_only(front, &["fill", "geometry", "rotation"]);
        let ink = front.fields.get("fill").filter(|fill| is_plain && fill.get("color").is_some())?;
        let own = behind.data().bounds();
        let drawn = kition_design_scene::svg::code(&content, Size { width: f64::from(own.width()), height: f64::from(own.height()) })?;
        let text = source.cut(source.element(at)?.range.clone());
        text.contains(&format!("\"{drawn}\"")).then(|| {
            let code = NewLayer { kind: Kind::Code, name: "QR code".to_owned(), ..back.clone() };
            code.with("text", json!(content)).with("fill", ink.clone())
        })
    }

    /// Layers that an outline cuts: a picture has the outline itself, others go in a frame. The inner none when it cuts
    /// nothing of them, the outer when that cannot say it.
    fn clipped(&mut self, clip: outline::Clip, layers: &[NewLayer], content: Rect) -> Option<Option<NewLayer>> {
        let near = 0.5;
        let within = |inner: Rect, outer: Rect| {
            inner.x0 >= outer.x0 - near && inner.y0 >= outer.y0 - near && inner.x1 <= outer.x1 + near && inner.y1 <= outer.y1 + near
        };
        if clip.corners == Some([0.0; 4]) && within(content, clip.bounds) {
            return Some(None);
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
                return Some(Some(cut));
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
        Some(Some(self.add(frame)))
    }

    fn path(&mut self, node: &Node, path: &usvg::Path, held: Transform) -> Vec<NewLayer> {
        if !path.is_visible() {
            return Vec::new();
        }
        if path.id() == PROBE {
            if let Some(marks) = &mut self.marks {
                marks.places.insert(ROOT, affine(path.abs_transform()));
            }
            return Vec::new();
        }
        match shapes(path, affine(path.abs_transform()), self.name(path.id())) {
            Some(layers) => {
                let layers = layers.into_iter().map(|layer| self.add(layer)).collect();
                self.credit(layers, self.marked(path.id()), 1.0)
            }
            None => self.drawn(node, held),
        }
    }

    fn image(&mut self, node: &Node, image: &usvg::Image, held: Transform) -> Vec<NewLayer> {
        if !image.is_visible() {
            return Vec::new();
        }
        match picture(image, affine(image.abs_transform())) {
            Some(layer) => {
                let layer = self.add(layer);
                self.credit(vec![layer], self.element_of(node), 1.0)
            }
            None => self.drawn(node, held),
        }
    }

    fn text(&mut self, node: &Node, text: &usvg::Text, held: Transform) -> Vec<NewLayer> {
        let (place, own) = (affine(text.abs_transform()), self.marked(text.id()));
        if let Some(layers) = words::texts(text, place) {
            let layers = layers.into_iter().map(|layer| self.add(layer)).collect();
            return self.credit(layers, own, 1.0);
        }
        let Some(layers) = outlined(text.flattened(), place) else { return self.drawn(node, held) };
        let layers: Vec<NewLayer> = layers.into_iter().map(|layer| self.add(layer)).collect();
        let words: String = text.chunks().iter().map(|chunk| chunk.text()).collect::<String>().trim().chars().take(40).collect();
        let name = if words.is_empty() { "Outlines" } else { &words };
        let layers = match layers.len() {
            0 => layers,
            1 => layers.into_iter().map(|layer| NewLayer { name: name.to_owned(), ..layer }).collect(),
            _ => vec![self.add(self::group(name, layers))],
        };
        self.credit(layers, own, 1.0)
    }
}

/// What has no element of its own, such as the head of an arrow, is one with the outline next to it. Answers whether
/// every layer has an element then.
fn with_origins(layers: &mut [NewLayer]) -> bool {
    let shared = |near: Option<Origin>| near.map(|origin| Origin { leaf: None, holds: false, opacity: None, ..origin });
    let mut last = None;
    for layer in layers.iter_mut() {
        if layer.origin.is_none() {
            layer.origin = shared(last);
            layer.layers.iter_mut().for_each(without_origin);
        }
        last = layer.origin.clone().filter(|origin| !origin.holds);
    }
    let mut next = None;
    for layer in layers.iter_mut().rev() {
        if layer.origin.is_none() {
            layer.origin = shared(next);
            layer.layers.iter_mut().for_each(without_origin);
        }
        next = layer.origin.clone().filter(|origin| !origin.holds);
    }
    layers.iter().all(|layer| layer.origin.is_some())
}

/// The layer is one with what holds it, and so is all in it.
fn without_origin(layer: &mut NewLayer) {
    layer.origin = None;
    layer.layers.iter_mut().for_each(without_origin);
}

/// The outlines of words; none when a letter is a picture, or filled with what the kit does not have.
fn outlined(words: &Group, place: Affine) -> Option<Vec<NewLayer>> {
    let mut layers = Vec::new();
    for node in words.children() {
        let Node::Path(path) = node else { return None };
        if path.is_visible() {
            layers.extend(shapes(path, place * affine(path.abs_transform()), None)?);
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
fn shapes(path: &usvg::Path, place: Affine, name: Option<String>) -> Option<Vec<NewLayer>> {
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
