//! Values the engine holds in one unit and a `.kdesign` stores in another (`KitModel` M29): an
//! ellipse's arc angles (radians here, degrees in the file) and a line height's or letter
//! spacing's share of the font size (a percentage here, a ratio in the file).
//!
//! The conversions are not exact in binary floating point (`60°` in radians and back is
//! `59.99999999999999`), so each stored number is chosen to read back as the engine's number and to
//! be saved again as itself (a file saved, opened and saved again holds the same bytes):
//!
//! - an angle is the shortest decimal (12 to 17 significant digits) whose radians are exactly the
//!   engine's, so a value a person types (`60`) is stored as typed and an opened file holds the
//!   radians that were saved. A few radians are the radians of no number of degrees; for those the
//!   file holds the degrees of the nearest radians that are.
//! - a ratio keeps 15 significant digits, and a stored ratio reads back as its percentage to 15
//!   significant digits (the shift by 100 is exact to half a unit in the 16th), so a percentage of
//!   up to 15 digits reads back as itself.

use serde::{Deserialize, Deserializer, Serializer};

/// The significant digits a stored ratio keeps.
const RATIO_DIGITS: usize = 15;

/// `v` rounded to `digits` significant decimal digits (`-0` is `0`; a non-finite value as it is).
pub fn significant(v: f64, digits: usize) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return if v == 0.0 { 0.0 } else { v };
    }
    let r: f64 = format!("{:.*e}", digits.saturating_sub(1), v).parse().unwrap_or(v);
    if r == 0.0 { 0.0 } else { r }
}

/// An angle in radians as a file stores it: degrees, the shortest decimal whose [`radians`] are
/// `radians` (else those of the nearest radians some degrees give). A non-finite value is kept.
pub fn degrees(radians: f64) -> f64 {
    if !radians.is_finite() {
        return radians;
    }
    if let Some(d) = exact_degrees(radians) {
        return d;
    }
    // No degrees give exactly these radians: store the degrees of the radians the plain
    // conversion reads back, which some degrees do give (their own), so the file is stable.
    let near = self::radians(radians.to_degrees());
    exact_degrees(near).unwrap_or_else(|| significant(radians.to_degrees(), 17))
}

/// The shortest degrees (12 to 17 significant digits, then the floats next to the conversion)
/// whose [`radians`] are exactly `r`.
fn exact_degrees(r: f64) -> Option<f64> {
    let d0 = r.to_degrees();
    if let Some(d) = (12..=17).map(|k| significant(d0, k)).find(|d| self::radians(*d) == r) {
        return Some(d);
    }
    let (mut up, mut down) = (d0, d0);
    for _ in 0..64 {
        up = next(up, true);
        down = next(down, false);
        if let Some(d) = [up, down].into_iter().find(|d| self::radians(*d) == r) {
            return Some(if d == 0.0 { 0.0 } else { d });
        }
    }
    None
}

/// The float next to a finite `v`, above or below.
fn next(v: f64, up: bool) -> f64 {
    if v == 0.0 {
        let tiny = f64::from_bits(1);
        return if up { tiny } else { -tiny };
    }
    let bits = v.to_bits();
    let away = (v > 0.0) == up;
    f64::from_bits(if away { bits + 1 } else { bits - 1 })
}

/// A stored angle (degrees) in radians (the plain conversion: [`degrees`] picks the degrees whose
/// conversion this is).
pub fn radians(degrees: f64) -> f64 {
    degrees.to_radians()
}

/// A percentage as a file stores it: a ratio (150 is 1.5), to [`RATIO_DIGITS`] significant digits.
pub fn ratio(percent: f64) -> f64 {
    significant(percent / 100.0, RATIO_DIGITS)
}

/// A stored ratio as a percentage, rounded to [`RATIO_DIGITS`] (1.5 is 150).
pub fn percent(ratio: f64) -> f64 {
    significant(ratio * 100.0, RATIO_DIGITS)
}

/// Serde: an angle held in radians, written in degrees.
pub fn ser_degrees<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(degrees(*v))
}

/// Serde: an angle written in degrees, held in radians.
pub fn de_degrees<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    f64::deserialize(d).map(radians)
}
