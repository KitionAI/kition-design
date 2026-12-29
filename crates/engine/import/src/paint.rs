//! What outlines are filled and drawn with, as the kit stores it: colors, and gradients said anew by the box of
//! the layer they are on.

use kition_design_kdm::Size;
use kition_office_core::kurbo::{Affine, Point, Vec2};
use resvg::usvg::{self, BlendMode, Paint, SpreadMethod};
use serde_json::{Map, Value, json};

use crate::outline::{affine, similar};

/// A color with its opacity, from 0 to 1 each: red, green, blue, opacity.
type Ink = [f64; 4];

fn ink(color: usvg::Color, opacity: f32) -> Ink {
    [f64::from(color.red) / 255.0, f64::from(color.green) / 255.0, f64::from(color.blue) / 255.0, f64::from(opacity)]
}

fn stored([red, green, blue, opacity]: Ink) -> Value {
    let part = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut color = json!({ "rgb": format!("#{:02X}{:02X}{:02X}", part(red), part(green), part(blue)) });
    if opacity < 0.9995
        && let Some(color) = color.as_object_mut()
    {
        color.insert("alpha".into(), json!((opacity * 1e3).round() / 1e3));
    }
    color
}

/// One color as it is stored; none for anything else.
pub fn color(paint: &Paint, opacity: f32) -> Option<Value> {
    if let Paint::Color(color) = paint { Some(stored(ink(*color, opacity))) } else { None }
}

/// The colors along a gradient from `from` to `to`, as the parts of its own way: 0 is its start, 1 its end.
/// Beyond them it goes on in its first and its last color.
fn stops(base: &usvg::BaseGradient, opacity: f32, from: f64, to: f64) -> Vec<Value> {
    let own: Vec<(f64, Ink)> =
        base.stops().iter().map(|stop| (f64::from(stop.offset().get()), ink(stop.color(), stop.opacity().get() * opacity))).collect();
    let at = |place: f64| -> Ink {
        let after = own.iter().position(|(offset, _)| *offset >= place);
        let next = after.and_then(|at| own.get(at)).or(own.last());
        let before = after.map_or(own.last(), |at| own.get(at.saturating_sub(1)));
        match (before, next) {
            (Some((start, one)), Some((end, other))) if end - start > 1e-9 && place > *start => {
                let part = ((place - start) / (end - start)).clamp(0.0, 1.0);
                let mut mixed = *one;
                mixed.iter_mut().zip(other).for_each(|(mixed, other)| *mixed += (other - *mixed) * part);
                mixed
            }
            (_, Some((_, ink))) => *ink,
            _ => [0.0; 4],
        }
    };
    let stop = |place: f64, ink: Ink| json!({ "position": (place * 1e5).round() / 1e5, "color": stored(ink) });
    let between = own.iter().filter(|(offset, _)| *offset > from && *offset < to).map(|(offset, ink)| stop((offset - from) / (to - from), *ink));
    std::iter::once(stop(0.0, at(from))).chain(between).chain([stop(1.0, at(to))]).collect()
}

/// A gradient from side to side as the kit says it: an angle, and stops along the line through the middle of the
/// box that its corners end.
fn linear(gradient: &usvg::LinearGradient, opacity: f32, to_box: Affine, size: Size) -> Option<Value> {
    let place = to_box * affine(gradient.transform());
    let (start, end) =
        (Point::new(f64::from(gradient.x1()), f64::from(gradient.y1())), Point::new(f64::from(gradient.x2()), f64::from(gradient.y2())));
    // Lines of one color run across its way, and still are such lines when it is skewed.
    let way = end - start;
    let origin = place * start;
    let same = place * (start + Vec2::new(-way.y, way.x)) - origin;
    let normal = Vec2::new(same.y, -same.x);
    let whole = place * end - origin;
    let normal = if normal.dot(whole) < 0.0 { -normal } else { normal };
    let normal = normal / normal.hypot().max(1e-12);
    let span = whole.dot(normal);
    if !span.is_finite() || span < 1e-9 {
        return None;
    }
    let half = (size.width * normal.x.abs() + size.height * normal.y.abs()) / 2.0;
    let middle = (Point::new(size.width / 2.0, size.height / 2.0) - origin).dot(normal);
    let angle = normal.y.atan2(normal.x).to_degrees().rem_euclid(360.0);
    let angle = (angle * 1e3).round() / 1e3;
    let stops = stops(gradient, opacity, (middle - half) / span, (middle + half) / span);
    Some(json!({ "gradient": { "angle": if angle >= 360.0 { 0.0 } else { angle }, "stops": stops } }))
}

/// A gradient out from a point, when it is round and starts at its middle.
fn radial(gradient: &usvg::RadialGradient, opacity: f32, to_box: Affine, size: Size) -> Option<Value> {
    let place = to_box * affine(gradient.transform());
    let radius = f64::from(gradient.r().get());
    let off = f64::from(gradient.fx() - gradient.cx()).hypot(f64::from(gradient.fy() - gradient.cy()));
    if off > radius * 0.01 || f64::from(gradient.fr().get()) > radius * 0.01 || size.width.min(size.height) < 1e-6 {
        return None;
    }
    let own = radius * similar(place)?.scale;
    let Point { x, y } = place * Point::new(f64::from(gradient.cx()), f64::from(gradient.cy()));
    // The kit's goes from there to the farthest corner.
    let far = x.max(size.width - x).hypot(y.max(size.height - y));
    let (across, down) = (x / size.width, y / size.height);
    let focus = json!({ "left": across, "top": down, "right": 1.0 - across, "bottom": 1.0 - down });
    Some(json!({ "gradient": { "angle": 0.0, "path": "circle", "focus": focus, "stops": stops(gradient, opacity, 0.0, far / own.max(1e-9)) } }))
}

/// `office.Fill` for a layer of `size`, whose box `to_box` leads to from where the paint is said. None for what the
/// kit does not have: patterns, gradients that start again, those that are oval.
pub fn fill(paint: &Paint, opacity: f32, to_box: Affine, size: Size) -> Option<Value> {
    match paint {
        Paint::Color(color) => Some(json!({ "color": stored(ink(*color, opacity)) })),
        Paint::LinearGradient(of) if of.spread_method() == SpreadMethod::Pad => linear(of, opacity, to_box, size),
        Paint::RadialGradient(of) if of.spread_method() == SpreadMethod::Pad => radial(of, opacity, to_box, size),
        _ => None,
    }
}

/// `office.Stroke`, for a line `scale` times as wide as it says.
pub fn stroke(line: &usvg::Stroke, scale: f64, to_box: Affine, size: Size) -> Option<Value> {
    let paint = fill(line.paint(), line.opacity().get(), to_box, size)?;
    let mut members = Map::new();
    match paint.get("color") {
        Some(color) => members.insert("color".into(), color.clone()),
        None => members.insert("fill".into(), paint),
    };
    let width = f64::from(line.width().get());
    members.insert("width".into(), json!(((width * scale) * 1e4).round() / 1e4));
    let cap = match line.linecap() {
        usvg::LineCap::Butt => None,
        usvg::LineCap::Round => Some("round"),
        usvg::LineCap::Square => Some("square"),
    };
    if let Some(cap) = cap {
        members.insert("cap".into(), json!(cap));
    }
    match line.linejoin() {
        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => {
            members.insert("join".into(), json!("miter"));
            members.insert("miterLimit".into(), json!(f64::from(line.miterlimit().get())));
        }
        usvg::LineJoin::Round => {
            members.insert("join".into(), json!("round"));
        }
        usvg::LineJoin::Bevel => {
            members.insert("join".into(), json!("bevel"));
        }
    }
    if let Some(dashes) = line.dasharray().filter(|dashes| !dashes.is_empty()) {
        // An odd count is gone through twice, so that each dash has a space.
        let all: Vec<f64> = dashes.iter().chain(dashes.iter().filter(|_| dashes.len() % 2 == 1)).map(|dash| f64::from(*dash) / width).collect();
        let pairs = all.chunks(2).map(|pair| json!({ "dash": pair.first(), "space": pair.last() }));
        members.insert("dash".into(), pairs.collect());
    }
    Some(Value::Object(members))
}

pub fn blend(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "normal",
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Overlay => "overlay",
        BlendMode::Darken => "darken",
        BlendMode::Lighten => "lighten",
        BlendMode::ColorDodge => "colorDodge",
        BlendMode::ColorBurn => "colorBurn",
        BlendMode::HardLight => "hardLight",
        BlendMode::SoftLight => "softLight",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
    }
}
