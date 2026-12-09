use super::*;
use kurbo::{PathEl, Shape};

/// Paths without arcs are read exactly as kurbo reads them; arcs land within a hair of kurbo's.
#[test]
fn reads_what_kurbo_reads() {
    for d in [
        "M3 19 L9 7 L13 14 L16 10 L21 19 Z",
        "M12 20 L4.5 12.5 C2.5 10.5 2.5 7.5 4.5 5.8 C6.5 4 9.5 4.5 12 7.5 S17.5 4 19.5 5.8 Z",
        "m1,2 l3-4 h5 v-6 H2 V1 q1 2 3 4 t5 6 T9 9 c1 1 2 2 3 3 s4 4 5 5 z m1 1 2 2",
        "M0 0 1e1 2E-1 -.5.5 z L3 3",
        "M4 6 H20 V20 H4 Z M4 10.5 H20",
    ] {
        let ours = path_from_svg(d).unwrap();
        assert_eq!(ours, BezPath::from_svg(d).unwrap(), "{d}");
    }
    for d in ["M5 11 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 M15.5 15.5 L20 20", "M0 0 A10 5 30 0 1 20 10 a3 3 0 1012 0", "M0 0 A1 1 0 0 1 10 0"] {
        let (ours, theirs) = (path_from_svg(d).unwrap(), BezPath::from_svg(d).unwrap());
        assert_eq!(ours.elements().len(), theirs.elements().len(), "{d}");
        for (a, b) in ours.elements().iter().zip(theirs.elements()) {
            let pts = |e: &PathEl| match *e {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
                PathEl::QuadTo(p, q) => vec![p, q],
                PathEl::CurveTo(p, q, r) => vec![p, q, r],
                PathEl::ClosePath => vec![],
            };
            for (p, q) in pts(a).into_iter().zip(pts(b)) {
                assert!(p.distance(q) < 1e-9, "{d}: {a:?} vs {b:?}");
            }
        }
        assert!((ours.area() - theirs.area()).abs() < 1e-6, "{d}");
    }
}

/// A circle drawn as two arcs is a circle: its points are on it, its area is π r².
#[test]
fn arcs_follow_the_ellipse() {
    let p = path_from_svg("M5 11 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0").unwrap();
    assert!((p.area().abs() - std::f64::consts::PI * 36.0).abs() < 0.05, "{}", p.area());
    for el in p.elements() {
        if let PathEl::CurveTo(_, _, end) = el {
            assert!((end.distance(Point::new(11.0, 11.0)) - 6.0).abs() < 1e-9, "{end:?}");
        }
    }
}

#[test]
fn bad_data_is_refused() {
    for d in ["L1 1", "M1", "M1 1 X", "M1 1 a1 1 0 2 0 3 3", "M1e 1"] {
        assert!(path_from_svg(d).is_err(), "{d}");
    }
    assert!(path_from_svg("").unwrap().elements().is_empty());
}
