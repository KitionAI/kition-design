//! How well one color is read on another, and the nearest one that is.

use std::fmt;

use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb([u8; 3]);

const BLACK: Rgb = Rgb([0; 3]);
const WHITE: Rgb = Rgb([255; 3]);

impl fmt::Display for Rgb {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self([red, green, blue]) = self;
        write!(out, "#{red:02X}{green:02X}{blue:02X}")
    }
}

impl Rgb {
    /// `#RRGGBB`.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit()))?;
        let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
        Some(Self([red, green, blue]))
    }

    /// The color of a value as it is stored; black for one that is said otherwise.
    pub fn of(value: &Value) -> Self {
        value.get("rgb").and_then(Value::as_str).and_then(Self::parse).unwrap_or_default()
    }

    /// How bright it is, 0 to 1 (WCAG 2).
    fn brightness(self) -> f64 {
        let [red, green, blue] = self.0.map(|part| {
            let share = f64::from(part) / 255.0;
            if share <= 0.04045 { share / 12.92 } else { ((share + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    /// How well it is read on the other, 1 to 21 (WCAG 2).
    pub fn contrast(self, other: Self) -> f64 {
        let (one, other) = (self.brightness(), other.brightness());
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// `share` of the way to the other.
    pub fn mixed(self, other: Self, share: f64) -> Self {
        let (Self([red, green, blue]), Self([to_red, to_green, to_blue])) = (self, other);
        let part = |from: u8, to: u8| (f64::from(from) + (f64::from(to) - f64::from(from)) * share).clamp(0.0, 255.0).round() as u8;
        Self([part(red, to_red), part(green, to_green), part(blue, to_blue)])
    }

    /// Itself, or the nearest color towards black or white that is read on `ground` at least so well.
    #[must_use]
    pub fn readable(self, ground: Self, least: f64) -> Self {
        if self.contrast(ground) >= least {
            return self;
        }
        let end = if BLACK.contrast(ground) > WHITE.contrast(ground) { BLACK } else { WHITE };
        let nearer = (1..10).map(|tenths| self.mixed(end, f64::from(tenths) / 10.0));
        nearer.into_iter().find(|nearer| nearer.contrast(ground) >= least).unwrap_or(end)
    }
}
