//! From characters to glyphs, and from glyphs to outlines.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

use harfrust::{Direction, Feature, FontRef, ShapeOptions, ShaperData, ShaperInstance, Tag, UnicodeBuffer, Variation};
use kition_fontbook::{Face, Found};
use ttf_parser::{GlyphId, OutlineBuilder};

/// A glyph, in font sizes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glyph {
    pub id: u16,
    /// The byte of the text it starts at.
    pub cluster: usize,
    pub advance: f64,
    pub dx: f64,
    pub dy: f64,
}

type Shapers = HashMap<(usize, u32), Arc<ShaperData>>;

/// The tables shaping needs of a face, read once. A face lives as long as the process.
fn shaper(face: &'static Face, font: &FontRef<'_>) -> Arc<ShaperData> {
    static READ: Mutex<Option<Shapers>> = Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (face.data().as_ptr() as usize, face.index());
    read.get_or_insert_with(HashMap::new).entry(key).or_insert_with(|| Arc::new(ShaperData::new(font))).clone()
}

/// The glyphs of `text[from..to]` in the order they are seen in. `spaced`: letters stand apart, so none are
/// drawn joined that need not be.
pub(crate) fn shape(found: &Found, text: &str, from: usize, to: usize, backwards: bool, spaced: bool) -> Vec<Glyph> {
    let (Some(before), Some(part), Some(after)) = (text.get(..from), text.get(from..to), text.get(to..)) else { return Vec::new() };
    let Ok(font) = FontRef::from_index(found.face.data(), found.face.index()) else { return Vec::new() };
    let data = shaper(found.face, &font);
    let instance =
        found.weight.map(|weight| ShaperInstance::from_variations(&font, [Variation { tag: Tag::new(b"wght"), value: f32::from(weight) }]));
    let shaper = data.shaper(&font).instance(instance.as_ref()).build();
    let mut buffer = UnicodeBuffer::new();
    buffer.set_pre_context(before);
    buffer.set_post_context(after);
    for (at, c) in part.char_indices() {
        buffer.add(c, (from + at) as u32);
    }
    buffer.guess_segment_properties();
    buffer.set_direction(if backwards { Direction::RightToLeft } else { Direction::LeftToRight });
    let off = [Feature::new(Tag::new(b"liga"), 0, ..), Feature::new(Tag::new(b"clig"), 0, ..)];
    let shaped = shaper.shape(buffer, ShapeOptions::new().features(if spaced { &off } else { &[] }));
    let em = f64::from(found.face.parsed().units_per_em()).max(1.0);
    let glyphs = shaped.glyph_infos().iter().zip(shaped.glyph_positions());
    glyphs
        .map(|(info, at)| Glyph {
            id: u16::try_from(info.glyph_id).unwrap_or(0),
            cluster: info.cluster as usize,
            advance: f64::from(at.x_advance) / em,
            dx: f64::from(at.x_offset) / em,
            dy: f64::from(at.y_offset) / em,
        })
        .collect()
}

/// Writes outlines as SVG path data, moved and scaled.
struct Pen<'a> {
    out: &'a mut String,
    x: f64,
    y: f64,
    scale: f64,
    slant: f64,
}

/// A coordinate: at most three decimals, no `-0`.
fn number(value: f64) -> f64 {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 || !rounded.is_finite() { 0.0 } else { rounded }
}

impl Pen<'_> {
    fn write(&mut self, command: char, points: &[(f32, f32)]) {
        self.out.push(command);
        for (index, (x, y)) in points.iter().enumerate() {
            let (x, y) = (f64::from(*x), f64::from(*y));
            let (px, py) = (self.x + (x + y * self.slant) * self.scale, self.y - y * self.scale);
            let gap = if index == 0 { "" } else { " " };
            let _ = write!(self.out, "{gap}{} {}", number(px), number(py));
        }
    }
}

impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.write('M', &[(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.write('L', &[(x, y)]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.write('Q', &[(x1, y1), (x, y)]);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.write('C', &[(x1, y1), (x2, y2), (x, y)]);
    }
    fn close(&mut self) {
        self.out.push('Z');
    }
}

/// The face set to the weight it is drawn with.
pub(crate) fn weighted(found: &Found) -> ttf_parser::Face<'static> {
    let mut face = found.face.parsed().clone();
    if let Some(weight) = found.weight {
        let _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), f32::from(weight));
    }
    face
}

/// Adds the outline of a glyph whose origin is (`x`, `y`) at `size` to SVG path data.
pub(crate) fn outline(out: &mut String, face: &ttf_parser::Face<'_>, glyph: u16, x: f64, y: f64, size: f64, slant: bool) {
    let scale = size / f64::from(face.units_per_em()).max(1.0);
    let mut pen = Pen { out, x, y, scale, slant: if slant { 0.2126 } else { 0.0 } };
    face.outline_glyph(GlyphId(glyph), &mut pen);
}
