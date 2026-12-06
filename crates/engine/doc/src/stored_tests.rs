//! The stored units of an arc's angles and a text's percentages (`stored.rs`): what a file holds,
//! and that saving what was opened gives the same number.

use crate::node::NodeKind;
use crate::stored::{degrees, percent, radians, ratio, significant};
use crate::text::{LetterSpacing, LineHeight};
use serde_json::json;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[test]
fn an_arc_is_stored_in_degrees() {
    let arc = NodeKind::Ellipse { start: FRAC_PI_2, sweep: TAU, inner: 0.25 };
    let v = serde_json::to_value(&arc).unwrap();
    assert_eq!(v, json!({ "kind": "ellipse", "start": 90.0, "sweep": 360.0, "inner": 0.25 }));
    let back: NodeKind = serde_json::from_value(v).unwrap();
    assert_eq!(back, arc, "a quarter turn and a whole turn read back as the same radians");
    // Degrees a person types (the Arc fields take degrees) are stored as typed.
    let typed = NodeKind::Ellipse { start: 60f64.to_radians(), sweep: (-123.4f64).to_radians(), inner: 0.0 };
    let v = serde_json::to_value(&typed).unwrap();
    assert_eq!((v["start"].as_f64(), v["sweep"].as_f64()), (Some(60.0), Some(-123.4)), "{v}");
    assert_eq!(serde_json::from_value::<NodeKind>(v).unwrap(), typed);
}

#[test]
fn a_stored_angle_saves_to_the_same_number() {
    // Radians a drag gives: saved, opened and saved again, the file holds the same degrees, and
    // the radians opened are the radians saved, or the nearest ones some degrees give.
    let mut x: f64 = 0.123_456_789_012_345_67;
    let mut same = 0;
    for _ in 0..2000 {
        x = (x * 7.389_056_098_930_65 + 0.345_678_912_345_678_9).rem_euclid(2.0 * TAU) - TAU;
        let d = degrees(x);
        assert_eq!(degrees(radians(d)), d, "{x} rad");
        assert!((radians(d) - x).abs() <= 4.0 * f64::EPSILON * x.abs().max(1.0), "{x} rad reads back as {}", radians(d));
        same += usize::from(radians(d) == x);
    }
    assert!(same > 1600, "most radians read back exactly: {same} of 2000");
    // Radians of whole and short numbers read back exactly.
    for x in [0.0, 0.5, 1.0, 3.0, 0.25, FRAC_PI_2, PI, TAU, -PI] {
        assert_eq!(radians(degrees(x)), x, "{x} rad");
    }
    for d in [0.0, 1.0, 45.0, 90.0, 180.0, 270.0, 360.0, -360.0, 0.1, 33.3, 359.99, 1e-7] {
        assert_eq!(degrees(radians(d)), d, "{d}°");
    }
    assert_eq!(degrees(PI), 180.0);
    assert_eq!(radians(360.0), TAU);
    assert!(degrees(f64::NAN).is_nan());
}

#[test]
fn a_percentage_is_stored_as_a_ratio() {
    let v = serde_json::to_value(LineHeight::Percent(150.0)).unwrap();
    assert_eq!(v, json!({ "kind": "ratio", "ratio": 1.5 }));
    assert_eq!(serde_json::from_value::<LineHeight>(v).unwrap(), LineHeight::Percent(150.0));
    let v = serde_json::to_value(LetterSpacing::Percent(-2.5)).unwrap();
    assert_eq!(v, json!({ "kind": "ratio", "ratio": -0.025 }));
    assert_eq!(serde_json::from_value::<LetterSpacing>(v).unwrap(), LetterSpacing::Percent(-2.5));
    assert_eq!(serde_json::to_value(LetterSpacing::Percent(0.0)).unwrap(), json!({ "kind": "ratio", "ratio": 0.0 }));
    assert_eq!(serde_json::to_value(LineHeight::Pixels(24.0)).unwrap(), json!({ "kind": "pixels", "pixels": 24.0 }));
    assert_eq!(serde_json::to_value(LineHeight::Auto).unwrap(), json!({ "kind": "auto" }));
    for p in [7.0, 0.07, 33.3, 120.0, 130.0, 8.0, -1.5, 99.999, 1234.5678] {
        let r = ratio(p);
        assert_eq!(percent(r), p, "{p}% reads back");
        assert_eq!(ratio(percent(r)), r, "{p}% saves to the same ratio");
    }
    assert_eq!(ratio(7.0), 0.07);
}

#[test]
fn significant_digits_round_and_keep_non_finite_values() {
    assert_eq!(significant(59.999_999_999_999_99, 12), 60.0);
    assert_eq!(significant(-0.0, 12), 0.0);
    assert!(significant(-0.0, 12).is_sign_positive());
    assert!(significant(f64::NAN, 12).is_nan());
    assert_eq!(significant(f64::INFINITY, 12), f64::INFINITY);
    assert_eq!(significant(1.234_567_890_123_456, 4), 1.235);
}
