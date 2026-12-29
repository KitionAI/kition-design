//! Words that keep to the room they have (`text.set` with `fit`): broken between words, and in smaller letters where
//! a line would be too long.

use kition_design_kdm::view::Sizing;
use kition_design_kdm::{Layer, Page};
use kition_design_text::{Align, Style, Words, lay_out};

use crate::compose::letters::{unbroken, ways};
use crate::layers::placed;

/// The most lines a heading is broken into.
const LINES: usize = 4;

/// What the words are to be.
pub struct Wish {
    /// The words as they were given; `None` for those the layer has.
    pub text: Option<String>,
    /// The size that is asked for; the words may then take the lines they need.
    pub size: Option<f64>,
    pub family: Option<String>,
    pub weight: Option<u16>,
    pub width: Option<f64>,
    /// Whether it lies in a row or a column, which puts it in the middle again when it gets wider.
    pub is_laid: bool,
    /// Whether lines may be broken elsewhere: parts that look otherwise are counted in letters.
    pub breaks: bool,
}

/// The words with their breaks and the size of their letters, as the layer has room for them.
pub fn fitted(page: &Page, layer: &Layer, wish: Wish) -> Option<(String, f64)> {
    let words = layer.words.as_ref()?;
    let text = wish.text.unwrap_or_else(|| words.text.clone());
    let wanted = wish.size.unwrap_or(words.look.size);
    let hugs = layer.sizing[0] == Sizing::Hug && wish.width.is_none();
    let width = wish.width.unwrap_or_else(|| room(page, layer, hugs, wish.is_laid));
    // Small words in a box that has a width are no heading: they go on in the next line by themselves.
    if text.trim().is_empty() || !hugs && wanted * 14.0 < width {
        return None;
    }
    let style = Style {
        family: wish.family.unwrap_or_else(|| words.look.family.clone()),
        weight: wish.weight.unwrap_or(words.look.weight),
        size: 100.0,
        letter_spacing: words.look.letter_spacing,
    };
    let measure = |line: &str| {
        let spans = [(line.chars().count(), style.clone())];
        lay_out(&Words { text: line, spans: &spans, width: None, align: Align::Left, line_spacing: 1.0 }).width / 100.0
    };
    let held = words.text.split('\n').count();
    let most = if wish.size.is_some() { LINES } else { (held + 1).min(LINES.max(held)) };
    let mut all = vec![text.split('\n').map(str::to_owned).collect::<Vec<_>>()];
    if wish.breaks {
        all.extend(ways(&text, most));
        all.extend(ways(&unbroken(&text), most));
    }
    // One line more has to be worth it, the more so where nobody asked for a size.
    let gain = if wish.size.is_some() { 1.06 } else { 1.35 };
    let mut best: Option<(String, f64)> = None;
    for way in all {
        let widest = way.iter().map(|line| measure(line)).fold(0.0, f64::max);
        let size = if widest > 0.0 { wanted.min(width * 0.995 / widest) } else { wanted };
        if best.as_ref().is_none_or(|(_, held)| size > held * gain) {
            best = Some((way.join("\n"), size));
        }
    }
    best.map(|(text, size)| (text, if size < wanted { (size * 10.0).floor() / 10.0 } else { size }))
}

/// How wide a layer's words may be: its box, or up to the far margin of the page when it is as wide as they are.
fn room(page: &Page, layer: &Layer, hugs: bool, is_laid: bool) -> f64 {
    let Some((at, spot)) = placed(page, &layer.id) else { return layer.size.width };
    if !hugs {
        return at.size.width;
    }
    let whole = page.size.width;
    let [left, _, right, _] = spot.bounds(at.size);
    let middle = (left + right) / 2.0;
    let margin = whole * 0.075;
    let free = if is_laid && (middle - whole / 2.0).abs() < whole * 0.02 { whole - 2.0 * margin } else { whole - left - margin.min(left) };
    free.max(whole * 0.2)
}
