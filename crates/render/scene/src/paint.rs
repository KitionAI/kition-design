//! Colors, gradients and outlines, as SVG has them.

use std::fmt::Write as _;

use kition_kit::kdm::color::{Color, Rgb};
use kition_office_core::display::shown_rgb;
use kition_office_core::stored::{Dash, Fill, Gradient, Line, LineCap, LineJoin};
use kition_visual_kdm::Size;
use serde_json::Value;

/// A number in SVG: at most three decimals, no `-0`.
pub fn num(value: f64) -> f64 {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 || !rounded.is_finite() { 0.0 } else { rounded }
}

/// The color as `#RRGGBB` and its opacity; black for one that has no value here.
pub fn color(color: &Color) -> (String, f64) {
    let Rgb(r, g, b) = shown_rgb(color, &|_| None).unwrap_or(Rgb(0, 0, 0));
    (format!("#{r:02X}{g:02X}{b:02X}"), color.opacity().clamp(0.0, 1.0))
}

pub fn stored_color(value: &Value) -> Option<Color> {
    serde_json::from_value(value.clone()).ok()
}

pub fn stored_fill(value: &Value) -> Option<Fill> {
    serde_json::from_value(value.clone()).ok()
}

pub fn stored_line(value: &Value) -> Option<Line> {
    serde_json::from_value(value.clone()).ok()
}

/// Names what is drawn once and used by others in one SVG document.
#[derive(Debug, Default)]
pub struct Names {
    pub prefix: String,
    next: usize,
}

impl Names {
    pub fn new(prefix: &str) -> Self {
        Self { prefix: prefix.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect(), next: 0 }
    }

    pub fn name(&mut self) -> String {
        self.next += 1;
        format!("{}-{}", self.prefix, self.next)
    }
}

/// ` name="…" name-opacity="…"` for `fill` or `stroke`; writes the gradient it needs to `out` first.
pub fn paint(out: &mut String, names: &mut Names, attribute: &str, fill: &Fill, size: Size) -> String {
    let solid = |of: &Color| {
        let (rgb, opacity) = color(of);
        let opacity = if opacity < 1.0 { format!(r#" {attribute}-opacity="{}""#, num(opacity)) } else { String::new() };
        format!(r#" {attribute}="{rgb}"{opacity}"#)
    };
    match fill {
        Fill::Solid(of) => solid(of),
        Fill::Gradient(of) => {
            let name = names.name();
            gradient(out, &name, of, size);
            format!(r##" {attribute}="url(#{name})""##)
        }
        Fill::Pattern(of) => solid(&of.bg),
        Fill::None | Fill::Picture(_) | Fill::Group | Fill::Background => format!(r#" {attribute}="none""#),
    }
}

fn gradient(out: &mut String, name: &str, of: &Gradient, size: Size) {
    let (w, h) = (size.width, size.height);
    let kind = if of.path.is_some() {
        // Out from the middle of its focus to the farthest corner.
        let [left, top, right, bottom] = of.focus;
        let (x, y) = ((left + 1.0 - right) / 2.0 * w, (top + 1.0 - bottom) / 2.0 * h);
        let radius = x.max(w - x).hypot(y.max(h - y));
        let _ = write!(out, r#"<radialGradient id="{name}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">"#, num(x), num(y), num(radius));
        "radialGradient"
    } else {
        // The line through the middle at that angle, as long as the corners need.
        let (sin, cos) = of.angle.to_radians().sin_cos();
        let half = (w * cos.abs() + h * sin.abs()) / 2.0;
        let [x1, y1, x2, y2] = [w / 2.0 - cos * half, h / 2.0 - sin * half, w / 2.0 + cos * half, h / 2.0 + sin * half].map(num);
        let _ = write!(out, r#"<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">"#);
        "linearGradient"
    };
    let mut stops: Vec<_> = of.stops.iter().collect();
    stops.sort_by(|one, other| one.pos.total_cmp(&other.pos));
    for stop in stops {
        let (rgb, opacity) = color(&stop.color);
        let _ = write!(out, r#"<stop offset="{}" stop-color="{rgb}" stop-opacity="{}"/>"#, num(stop.pos.clamp(0.0, 1.0)), num(opacity));
    }
    let _ = write!(out, "</{kind}>");
}

/// How wide a line that says nothing of it is.
pub const LINE_WIDTH: f64 = 1.0;

/// The attributes of an outline drawn `times` as wide as it is; none when nothing is drawn.
pub fn stroke(out: &mut String, names: &mut Names, line: &Line, size: Size, times: f64) -> Option<String> {
    let fill = line.fill.as_ref().filter(|fill| !fill.is_none())?;
    let width = line.width.unwrap_or(LINE_WIDTH);
    if width <= 0.0 {
        return None;
    }
    let mut attributes = paint(out, names, "stroke", fill, size);
    let _ = write!(attributes, r#" stroke-width="{}""#, num(width * times));
    match line.cap.unwrap_or_default() {
        LineCap::Flat => {}
        LineCap::Round => attributes.push_str(r#" stroke-linecap="round""#),
        LineCap::Square => attributes.push_str(r#" stroke-linecap="square""#),
    }
    match line.join.unwrap_or(LineJoin::Miter) {
        LineJoin::Miter => {
            let _ = write!(attributes, r#" stroke-miterlimit="{}""#, num(line.miter_limit.unwrap_or(8.0).max(1.0)));
        }
        LineJoin::Round => attributes.push_str(r#" stroke-linejoin="round""#),
        LineJoin::Bevel => attributes.push_str(r#" stroke-linejoin="bevel""#),
    }
    let dashes = line.dash.as_ref().map(Dash::pattern).unwrap_or_default();
    if !dashes.is_empty() {
        let dashes: Vec<String> = dashes.iter().map(|dash| num(dash.max(0.0) * width).to_string()).collect();
        let _ = write!(attributes, r#" stroke-dasharray="{}""#, dashes.join(" "));
    }
    Some(attributes)
}
