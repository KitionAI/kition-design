//! Outlines: what of them are boxes and ellipses, which the kit has as such, and paths without holes that only
//! the even-odd rule makes.

use kition_office_core::kurbo::{Affine, BezPath, ParamCurve, PathEl, Point, Rect, Shape as _, Vec2};
use resvg::usvg::tiny_skia_path::{Path, PathSegment};
use resvg::usvg::{self, Transform};
use serde_json::{Value, json};

/// How exact lengths and areas are asked for.
const EXACT: f64 = 0.01;

pub fn affine(of: Transform) -> Affine {
    Affine::new([of.sx, of.ky, of.kx, of.sy, of.tx, of.ty].map(f64::from))
}

pub fn bez(path: &Path) -> BezPath {
    let at = |point: usvg::tiny_skia_path::Point| Point::new(f64::from(point.x), f64::from(point.y));
    let element = |segment| match segment {
        PathSegment::MoveTo(a) => PathEl::MoveTo(at(a)),
        PathSegment::LineTo(a) => PathEl::LineTo(at(a)),
        PathSegment::QuadTo(a, b) => PathEl::QuadTo(at(a), at(b)),
        PathSegment::CubicTo(a, b, c) => PathEl::CurveTo(at(a), at(b), at(c)),
        PathSegment::Close => PathEl::ClosePath,
    };
    path.segments().map(element).collect()
}

/// A transform that keeps every shape: larger or smaller by `scale`, turned by `turn` radians, mirrored or not.
#[derive(Clone, Copy, Debug)]
pub struct Similar {
    pub scale: f64,
    pub turn: f64,
    pub mirrored: bool,
}

pub fn similar(of: Affine) -> Option<Similar> {
    let [a, b, c, d, ..] = of.as_coeffs();
    let (one, other) = (a.hypot(b), c.hypot(d));
    let most = one.max(other);
    if !most.is_finite() || most < 1e-9 || (one - other).abs() > most * 1e-3 || (a * c + b * d).abs() > most * most * 1e-3 {
        return None;
    }
    let turn = b.atan2(a);
    Some(Similar { scale: (one + other) / 2.0, turn: if turn.abs() < 1e-4 { 0.0 } else { turn }, mirrored: a * d - b * c < 0.0 })
}

/// What an outline is.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// A box with how round its corners are: top left, top right, bottom right, bottom left.
    Box([f64; 4]),
    Ellipse,
    Other,
}

/// An outline that cuts what is in it.
#[derive(Clone, Debug)]
pub struct Clip {
    pub path: BezPath,
    pub bounds: Rect,
    /// When it is a box: how round its corners are.
    pub corners: Option<[f64; 4]>,
}

/// Points of the outline, enough to tell a box or an ellipse by.
fn sampled(path: &BezPath) -> Vec<Point> {
    path.segments().flat_map(|segment| [0.0, 0.2, 0.4, 0.6, 0.8].map(|at| segment.eval(at))).collect()
}

/// How far `point` is from the outline of the box, whose corners are `radii`.
fn from_box(point: Point, bounds: Rect, [top_left, top_right, bottom_right, bottom_left]: [f64; 4]) -> f64 {
    let (left, top) = (point.x - bounds.x0, point.y - bounds.y0);
    let (right, bottom) = (bounds.x1 - point.x, bounds.y1 - point.y);
    for (across, down, radius) in [(left, top, top_left), (right, top, top_right), (right, bottom, bottom_right), (left, bottom, bottom_left)] {
        if across < radius && down < radius {
            return ((radius - across).hypot(radius - down) - radius).abs();
        }
    }
    left.min(top).min(right).min(bottom).abs()
}

/// How large the corners of a box are cut off that has these radii.
fn cut_by(radii: [f64; 4]) -> f64 {
    radii.iter().map(|radius| radius * radius * (1.0 - std::f64::consts::FRAC_PI_4)).sum()
}

fn is_one_piece(path: &BezPath) -> bool {
    path.elements().iter().filter(|element| matches!(element, PathEl::MoveTo(_))).count() == 1
}

fn is_closed(path: &BezPath) -> bool {
    matches!(path.elements().last(), Some(PathEl::ClosePath))
}

/// Whether the path ends where it began, said to be closed or not. That shows only at a corner.
fn comes_round(path: &BezPath, near: f64) -> bool {
    let ends = path.segments().next().zip(path.segments().last());
    is_closed(path) || ends.is_some_and(|(first, last)| (first.eval(0.0) - last.eval(1.0)).hypot() <= near)
}

/// Whether the outline is a box, its corners round or not.
pub fn as_box(path: &BezPath) -> Option<[f64; 4]> {
    let bounds = path.bounding_box();
    let (width, height) = (bounds.width(), bounds.height());
    if path.elements().len() > 24 || !is_one_piece(path) || !is_closed(path) || width.min(height) < 1e-3 {
        return None;
    }
    let near = width.max(height) * 1e-3 + 0.01;
    let points = sampled(path);
    // A corner starts to be round where the straight edge ends.
    let along = |on_edge: fn(Point, Rect) -> f64, from: fn(Point, Rect) -> f64| {
        points.iter().filter(|point| on_edge(**point, bounds).abs() <= near / 4.0).map(|point| from(*point, bounds)).fold(f64::INFINITY, f64::min)
    };
    let round = |radius: f64| if radius <= near { 0.0 } else { radius };
    let radii = [
        along(|at, of| at.y - of.y0, |at, of| at.x - of.x0),
        along(|at, of| at.y - of.y0, |at, of| of.x1 - at.x),
        along(|at, of| of.y1 - at.y, |at, of| of.x1 - at.x),
        along(|at, of| of.y1 - at.y, |at, of| at.x - of.x0),
    ]
    .map(round);
    let most = width.min(height) / 2.0 + near;
    let area = width * height - cut_by(radii);
    let is_box = radii.iter().all(|radius| *radius <= most)
        && points.iter().all(|point| from_box(*point, bounds, radii) <= near.max(width.min(height) * 4e-3))
        && (path.area().abs() - area).abs() <= width * height * 0.01;
    is_box.then_some(radii)
}

pub fn form(path: &BezPath) -> Form {
    let bounds = path.bounding_box();
    let (width, height) = (bounds.width(), bounds.height());
    if path.elements().len() <= 24 && is_one_piece(path) && comes_round(path, width.max(height) * 1e-4) && width.min(height) >= 1e-3 {
        let middle = bounds.center();
        let off = |point: &Point| ((point.x - middle.x) / (width / 2.0)).hypot((point.y - middle.y) / (height / 2.0)) - 1.0;
        let area = std::f64::consts::FRAC_PI_4 * width * height;
        if sampled(path).iter().all(|point| off(point).abs() <= 0.005) && (path.area().abs() - area).abs() <= area * 0.01 {
            return Form::Ellipse;
        }
    }
    as_box(path).map_or(Form::Other, Form::Box)
}

/// `corners` as they are stored.
pub fn corners([top_left, top_right, bottom_right, bottom_left]: [f64; 4]) -> Value {
    json!({ "topLeft": top_left, "topRight": top_right, "bottomRight": bottom_right, "bottomLeft": bottom_left })
}

/// The outline as the geometry of a layer as large as it is.
pub fn geometry(path: &BezPath, filled: bool, stroked: bool) -> Value {
    let bounds = path.bounding_box();
    let from_corner = Affine::translate(Vec2::new(-bounds.x0, -bounds.y0)) * path.clone();
    // Small things keep more places after the point.
    let places = if bounds.width().max(bounds.height()) < 10.0 { 1e5 } else { 1e3 };
    let short = |at: Point| Point::new((at.x * places).round() / places, (at.y * places).round() / places);
    let element = |element: &PathEl| match *element {
        PathEl::MoveTo(a) => PathEl::MoveTo(short(a)),
        PathEl::LineTo(a) => PathEl::LineTo(short(a)),
        PathEl::QuadTo(a, b) => PathEl::QuadTo(short(a), short(b)),
        PathEl::CurveTo(a, b, c) => PathEl::CurveTo(short(a), short(b), short(c)),
        PathEl::ClosePath => PathEl::ClosePath,
    };
    let d = from_corner.elements().iter().map(element).collect::<BezPath>().to_svg();
    json!({ "paths": [{ "width": bounds.width(), "height": bounds.height(), "d": d, "filled": filled, "stroked": stroked }] })
}

/// The separate pieces of a path.
fn pieces(path: &BezPath) -> Vec<BezPath> {
    let mut all: Vec<Vec<PathEl>> = Vec::new();
    for element in path.elements() {
        match (element, all.last_mut()) {
            (PathEl::MoveTo(_), _) | (_, None) => all.push(vec![*element]),
            (_, Some(piece)) => piece.push(*element),
        }
    }
    all.into_iter().filter(|piece| piece.len() > 1).map(BezPath::from_vec).collect()
}

/// Points spread over the box of a path: more where that costs little.
fn spread(path: &BezPath) -> Vec<Point> {
    let side = (200_000.0 / path.elements().len().max(1) as f64).sqrt().clamp(8.0, 40.0) as usize;
    let bounds = path.bounding_box();
    let at = |step: usize, start: f64, long: f64| start + long * (step as f64 + 0.503) / side as f64;
    (0..side * side).map(|step| Point::new(at(step % side, bounds.x0, bounds.width()), at(step / side, bounds.y0, bounds.height()))).collect()
}

/// The path with each of its pieces closed, as it is when it is filled.
fn closed(path: &BezPath) -> BezPath {
    let close = |piece: BezPath| {
        let is_open = !is_closed(&piece);
        piece.elements().iter().copied().chain(is_open.then_some(PathEl::ClosePath)).collect::<Vec<_>>()
    };
    pieces(path).into_iter().flat_map(close).collect()
}

/// A path that looks with the usual rule as `path` does with the even-odd one; none when it crosses itself in a
/// way that turning its pieces round does not tell.
pub fn without_even_odd(path: &BezPath) -> Option<BezPath> {
    let points = spread(path);
    let filled = closed(path);
    if points.iter().all(|point| (-1..=1).contains(&filled.winding(*point))) {
        return Some(path.clone());
    }
    let pieces = pieces(path);
    if pieces.len() > 400 {
        return None;
    }
    // A piece in an even number of others is filled, and runs one way; a hole runs the other.
    let shapes: Vec<BezPath> = pieces.iter().map(closed).collect();
    let turned = pieces.iter().zip(&shapes).enumerate().map(|(own, (piece, shape))| {
        let on_it = shape.segments().next().map_or(Point::ZERO, |segment| segment.eval(0.5));
        let around = shapes.iter().enumerate().filter(|(other, _)| *other != own).filter(|(_, other)| other.winding(on_it) != 0).count();
        if (shape.area() > 0.0) == (around % 2 == 0) { piece.clone() } else { piece.reverse_subpaths() }
    });
    let turned: BezPath = turned.flat_map(|piece| piece.elements().to_vec()).collect();
    let same = closed(&turned);
    points.iter().all(|point| (filled.winding(*point) % 2 != 0) == (same.winding(*point) != 0)).then_some(turned)
}

/// The outline of a line drawn along `path`.
pub fn of_a_line(path: &BezPath, line: &usvg::Stroke, scale: f64) -> BezPath {
    use kition_office_core::kurbo::{Cap, Join, Stroke, StrokeOpts, stroke};
    let cap = match line.linecap() {
        usvg::LineCap::Butt => Cap::Butt,
        usvg::LineCap::Round => Cap::Round,
        usvg::LineCap::Square => Cap::Square,
    };
    let join = match line.linejoin() {
        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => Join::Miter,
        usvg::LineJoin::Round => Join::Round,
        usvg::LineJoin::Bevel => Join::Bevel,
    };
    let style = Stroke::new(f64::from(line.width().get())).with_caps(cap).with_join(join).with_miter_limit(f64::from(line.miterlimit().get()));
    let style = match line.dasharray() {
        Some(dashes) => style.with_dashes(f64::from(line.dashoffset()), dashes.iter().map(|dash| f64::from(*dash))),
        None => style,
    };
    stroke(path.elements().iter().copied(), &style, &StrokeOpts::default(), EXACT / scale.max(1e-6))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use kition_office_core::kurbo::{Circle, Ellipse, RoundedRect};

    use super::*;

    fn path(d: &str) -> BezPath {
        BezPath::from_svg(d).unwrap()
    }

    #[test]
    fn a_box_an_ellipse_and_round_corners_are_known() {
        assert_eq!(form(&path("M10 10H110V60H10Z")), Form::Box([0.0; 4]));
        assert_eq!(form(&Ellipse::new((50.0, 30.0), (50.0, 30.0), 0.0).to_path(0.01)), Form::Ellipse);
        assert_eq!(form(&Circle::new((50.0, 30.0), 12.0).to_path(0.01)), Form::Ellipse);
        let Form::Box(radii) = form(&RoundedRect::new(0.0, 0.0, 200.0, 80.0, (10.0, 20.0, 0.0, 40.0)).to_path(0.01)) else {
            panic!("a box with round corners")
        };
        assert!(radii.iter().zip([10.0, 20.0, 0.0, 40.0]).all(|(radius, right)| (radius - right).abs() < 0.5), "{radii:?}");
        for other in ["M0 0L100 0L50 80Z", "M0 0H100V100H60V40H0Z", "M0 0H100V100", "M0 0H100V100H0Z M20 20H40V40H20Z", "M20 0H100V80L80 100H0V20Z"] {
            assert_eq!(form(&path(other)), Form::Other, "{other}");
        }
    }

    #[test]
    fn a_hole_stays_a_hole_without_the_even_odd_rule() {
        // Both boxes run the same way: only the even-odd rule leaves a hole.
        let ring = path("M0 0H100V100H0Z M20 20H80V80H20Z");
        let turned = without_even_odd(&ring).unwrap();
        assert_eq!((turned.winding(Point::new(50.0, 50.0)), turned.winding(Point::new(10.0, 50.0)).abs()), (0, 1));
        // An island in the hole is filled.
        let island = without_even_odd(&path("M0 0H100V100H0Z M20 20H80V80H20Z M40 40H60V60H40Z")).unwrap();
        assert_ne!(island.winding(Point::new(50.0, 50.0)), 0);
        // A star drawn in one go crosses itself.
        assert!(without_even_odd(&path("M50 0L79 90L2 35H98L21 90Z")).is_none());
    }

    #[test]
    fn a_turn_a_mirror_and_a_skew_are_told_apart() {
        let turned = similar(Affine::rotate(0.5) * Affine::scale(3.0)).unwrap();
        assert!((turned.scale - 3.0).abs() < 1e-9 && (turned.turn - 0.5).abs() < 1e-9 && !turned.mirrored);
        assert!(similar(Affine::scale_non_uniform(-2.0, 2.0)).unwrap().mirrored);
        assert!(similar(Affine::scale_non_uniform(2.0, 1.0)).is_none() && similar(Affine::skew(0.3, 0.0)).is_none());
    }
}
