//! The stored forms of the engine's number pairs, four-side values and matrices: each is written
//! as an object with named members (`{x, y}`, `{width, height}`, `{top, right, bottom, left}`,
//! `{topLeft, topRight, bottomRight, bottomLeft}`, `{a, b, c, d, e, f}`), never as an array whose
//! order is a convention. The engine keeps its own tuples and arrays; these modules are its
//! `#[serde(with = ...)]` adaptors.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A pair of numbers the engine holds as a tuple or a two-element array.
pub trait Pair: Copy {
    fn pair(self) -> (f64, f64);
    fn from_pair(pair: (f64, f64)) -> Self;
}

impl Pair for (f64, f64) {
    fn pair(self) -> (f64, f64) {
        self
    }
    fn from_pair(pair: (f64, f64)) -> Self {
        pair
    }
}

impl Pair for [f64; 2] {
    fn pair(self) -> (f64, f64) {
        (self[0], self[1])
    }
    fn from_pair(pair: (f64, f64)) -> Self {
        [pair.0, pair.1]
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Xy {
    x: f64,
    y: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sides {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Corners {
    top_left: f64,
    top_right: f64,
    bottom_right: f64,
    bottom_left: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

/// An offset or a point: `{x, y}`.
pub mod xy {
    use super::*;

    pub fn serialize<T: Pair, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
        let (x, y) = v.pair();
        Xy { x, y }.serialize(s)
    }

    pub fn deserialize<'de, T: Pair, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
        Xy::deserialize(d).map(|v| T::from_pair((v.x, v.y)))
    }
}

/// An optional [`xy`].
pub mod opt_xy {
    use super::*;

    pub fn serialize<T: Pair, S: Serializer>(v: &Option<T>, s: S) -> Result<S::Ok, S::Error> {
        v.map(|v| {
            let (x, y) = v.pair();
            Xy { x, y }
        })
        .serialize(s)
    }

    pub fn deserialize<'de, T: Pair, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
        Option::<Xy>::deserialize(d).map(|v| v.map(|v| T::from_pair((v.x, v.y))))
    }
}

/// A size: `{width, height}`.
pub mod size {
    use super::*;

    pub fn serialize<T: Pair, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
        let (width, height) = v.pair();
        Size { width, height }.serialize(s)
    }

    pub fn deserialize<'de, T: Pair, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
        Size::deserialize(d).map(|v| T::from_pair((v.width, v.height)))
    }
}

/// Four sides `[top, right, bottom, left]`: `{top, right, bottom, left}`.
pub mod sides {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[f64; 4], s: S) -> Result<S::Ok, S::Error> {
        Sides { top: v[0], right: v[1], bottom: v[2], left: v[3] }.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 4], D::Error> {
        Sides::deserialize(d).map(|v| [v.top, v.right, v.bottom, v.left])
    }
}

/// An optional [`sides`].
pub mod opt_sides {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<[f64; 4]>, s: S) -> Result<S::Ok, S::Error> {
        v.map(|v| Sides { top: v[0], right: v[1], bottom: v[2], left: v[3] }).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<[f64; 4]>, D::Error> {
        Option::<Sides>::deserialize(d).map(|v| v.map(|v| [v.top, v.right, v.bottom, v.left]))
    }
}

/// Four corners `[topLeft, topRight, bottomRight, bottomLeft]`: `{topLeft, topRight, bottomRight,
/// bottomLeft}`.
pub mod corners {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[f64; 4], s: S) -> Result<S::Ok, S::Error> {
        Corners { top_left: v[0], top_right: v[1], bottom_right: v[2], bottom_left: v[3] }.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 4], D::Error> {
        Corners::deserialize(d).map(|v| [v.top_left, v.top_right, v.bottom_right, v.bottom_left])
    }
}

/// An affine matrix `[a, b, c, d, e, f]` (`x' = a·x + c·y + e`, `y' = b·x + d·y + f`):
/// `{a, b, c, d, e, f}`.
pub mod matrix {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[f64; 6], s: S) -> Result<S::Ok, S::Error> {
        Matrix { a: v[0], b: v[1], c: v[2], d: v[3], e: v[4], f: v[5] }.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 6], D::Error> {
        Matrix::deserialize(d).map(|m| [m.a, m.b, m.c, m.d, m.e, m.f])
    }
}

/// An optional [`matrix`].
pub mod opt_matrix {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<[f64; 6]>, s: S) -> Result<S::Ok, S::Error> {
        v.map(|v| Matrix { a: v[0], b: v[1], c: v[2], d: v[3], e: v[4], f: v[5] }).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<[f64; 6]>, D::Error> {
        Option::<Matrix>::deserialize(d).map(|v| v.map(|m| [m.a, m.b, m.c, m.d, m.e, m.f]))
    }
}
