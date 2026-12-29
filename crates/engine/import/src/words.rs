//! The words of an SVG. Words set in lines stay words that can be written over; those that follow a path, stand
//! letter by letter or are drawn in a way the kit does not have come as their outlines.

use std::collections::BTreeSet;
use std::sync::Arc;

use kition_design_kdm::Kind;
use kition_design_kdm::view::{DEFAULT_FAMILY, DEFAULT_LINE_SPACING};
use kition_design_model::brought::NewLayer;
use kition_design_text::{ASCENT, Align, Style, Words, fonts, lay_out};
use kition_office_core::kurbo::{Affine, Point as At};
use resvg::usvg::fontdb::{Database, ID, Source};
use resvg::usvg::{
    self, AlignmentBaseline, BaselineShift, DominantBaseline, Font, FontFamily, FontResolver, Text, TextAnchor, TextFlow, WritingMode,
};
use serde_json::{Map, Value, json};

use crate::boxed;
use crate::outline::similar;
use crate::paint::color;

/// The family the kit has a name for, and the weight that is part of the name: `Inter-Bold` is Inter, 700.
fn known(name: &str) -> Option<(String, Option<u16>)> {
    let ours = |name: &str| fonts::PACKAGE.iter().find(|font| font.is_named(name)).map(|font| font.family.to_owned());
    let here = |name: &str| ours(name).or_else(|| (fonts::book().has(name) || fonts::book().can_lend(name)).then(|| name.to_owned()));
    if let Some(name) = here(name) {
        return Some((name, None));
    }
    let close = |name: &str| name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let (family, style) = name.split_once('-').unwrap_or((name, ""));
    let family =
        here(family).or_else(|| fonts::PACKAGE.iter().find(|font| close(font.family) == close(family)).map(|font| font.family.to_owned()))?;
    const WEIGHTS: [(&str, u16); 11] = [
        ("thin", 100),
        ("extralight", 200),
        ("light", 300),
        ("medium", 500),
        ("semibold", 600),
        ("demibold", 600),
        ("extrabold", 800),
        ("bold", 700),
        ("black", 900),
        ("heavy", 900),
        ("regular", 400),
    ];
    let style = style.to_lowercase();
    Some((family, WEIGHTS.iter().find(|(word, _)| style.contains(word)).map(|(_, weight)| *weight)))
}

/// What programs call the font of whichever system they run on: no font of that name is anywhere.
const OF_THE_SYSTEM: [&str; 5] = ["-apple-system", "BlinkMacSystemFont", "system-ui", "ui-sans-serif", "ui-rounded"];

/// The family and the weight words of `font` are set in: the first it names that is here. When none is, the first
/// name stays, for somebody who has that font.
fn set_in(font: &Font) -> (String, u16) {
    let named = || font.families().iter().filter_map(|family| if let FontFamily::Named(name) = family { Some(name.trim()) } else { None });
    if let Some((family, weight)) = named().find_map(known) {
        return (family, weight.filter(|_| font.weight() == 400).unwrap_or(font.weight()));
    }
    let instead = match font.families().first() {
        Some(FontFamily::Serif) => "Source Serif 4",
        Some(FontFamily::Monospace) => "JetBrains Mono",
        _ => DEFAULT_FAMILY,
    };
    (named().find(|name| !name.is_empty() && !OF_THE_SYSTEM.contains(name)).unwrap_or(instead).chars().take(200).collect(), font.weight())
}

/// Gives the reader of an SVG the kit's fonts and those the host lends.
pub fn resolver() -> FontResolver<'static> {
    fn id_of(c: char, family: &str, weight: u16, held: &mut Arc<Database>) -> Option<ID> {
        let face = fonts::face_of(c, family, weight)?;
        let is_it = |source: &Source| {
            let Source::Binary(data) = source else { return false };
            let bytes: &[u8] = (**data).as_ref();
            bytes.as_ptr() == face.data().as_ptr()
        };
        let find = |held: &Database| held.faces().find(|own| own.index == face.index() && is_it(&own.source)).map(|own| own.id);
        find(held).or_else(|| {
            Arc::make_mut(held).load_font_source(Source::Binary(Arc::new(face.data())));
            find(held)
        })
    }
    FontResolver {
        select_font: Box::new(|font, held| {
            let (family, weight) = set_in(font);
            id_of(' ', &family, weight, held)
        }),
        select_fallback: Box::new(|c, used, held| id_of(c, DEFAULT_FAMILY, 400, held).filter(|id| !used.contains(id))),
    }
}

/// Asks for the fonts of the kit that the words of an SVG are set in, and answers every family it names, for a host
/// that has more.
pub fn want(svg: &str) -> Vec<String> {
    let options = usvg::roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let Ok(document) = usvg::roxmltree::Document::parse_with_options(svg, options) else { return Vec::new() };
    let texts = document.descendants().filter(|node| node.is_element() && node.tag_name().name() == "text");
    let letters: BTreeSet<char> = texts.flat_map(|text| text.descendants()).filter_map(|node| node.text()).flat_map(str::chars).collect();
    if letters.is_empty() {
        return Vec::new();
    }
    let letters: String = letters.into_iter().take(20_000).collect();
    fonts::want(&letters, DEFAULT_FAMILY, 400);
    // Named in an attribute, in `style` or in a style sheet: always after `font-family`.
    let lists = svg.match_indices("font-family").filter_map(|(at, word)| svg.get(at + word.len()..));
    let lists = lists.map(|rest| rest.trim_start_matches([' ', ':', '=', '"', '\'']));
    let lists: BTreeSet<&str> = lists.filter_map(|rest| rest.split([';', '}', '<', '>', '=']).next()).take(2_000).collect();
    let names = lists.iter().flat_map(|list| list.split([',', '"', '\''])).map(str::trim).filter(|name| !name.is_empty() && name.len() < 200);
    let names: BTreeSet<&str> = names.collect();
    let families: BTreeSet<String> = names.iter().filter_map(|name| known(name)).map(|(family, _)| family).collect();
    for family in families {
        [400, 700].into_iter().for_each(|weight| fonts::want(&letters, &family, weight));
    }
    names.into_iter().chain([DEFAULT_FAMILY]).take(100).map(str::to_owned).collect()
}

/// How a part of a line is set, at the size it has on the page.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    family: String,
    weight: u16,
    size: f64,
    color: Value,
    spacing: f64,
}

impl Look {
    fn fields(&self) -> [(&'static str, Value); 5] {
        [
            ("fontFamily", json!(self.family)),
            ("fontWeight", json!(self.weight.clamp(100, 900))),
            ("fontSize", json!(self.size)),
            ("color", self.color.clone()),
            ("letterSpacing", json!(self.spacing)),
        ]
    }
}

/// A line of words where the file has it.
#[derive(Clone, Debug)]
struct Line {
    x: f64,
    baseline: f64,
    anchor: TextAnchor,
    /// The words with how they are set, in order.
    parts: Vec<(String, Look)>,
}

impl Line {
    fn size(&self) -> f64 {
        self.parts.iter().map(|(_, look)| look.size).fold(0.0, f64::max)
    }

    /// Without the spaces at its end.
    fn trimmed(mut self) -> Self {
        while let Some((words, _)) = self.parts.last_mut() {
            words.truncate(words.trim_end().len());
            if !words.is_empty() {
                break;
            }
            self.parts.pop();
        }
        self
    }
}

/// How far below what the file gives as its height the baseline of the words is, in font sizes.
fn lowered(span: &usvg::TextSpan) -> f64 {
    match (span.alignment_baseline(), span.dominant_baseline()) {
        (AlignmentBaseline::Middle, _) | (AlignmentBaseline::Auto | AlignmentBaseline::Baseline, DominantBaseline::Middle) => 0.27,
        (AlignmentBaseline::Central, _) | (AlignmentBaseline::Auto | AlignmentBaseline::Baseline, DominantBaseline::Central) => 0.35,
        (AlignmentBaseline::Hanging, _) | (AlignmentBaseline::Auto | AlignmentBaseline::Baseline, DominantBaseline::Hanging) => 0.78,
        (AlignmentBaseline::BeforeEdge | AlignmentBaseline::TextBeforeEdge, _)
        | (AlignmentBaseline::Auto | AlignmentBaseline::Baseline, DominantBaseline::TextBeforeEdge) => 0.9,
        (AlignmentBaseline::AfterEdge | AlignmentBaseline::TextAfterEdge, _)
        | (AlignmentBaseline::Auto | AlignmentBaseline::Baseline, DominantBaseline::TextAfterEdge) => -0.22,
        _ => 0.0,
    }
}

/// How a span is set, when the kit can set words so.
fn look(span: &usvg::TextSpan, scale: f64) -> Option<Look> {
    let decorated = span.decoration();
    let is_plain = span.is_visible()
        && span.stroke().is_none()
        && !span.small_caps()
        && span.baseline_shift().iter().all(|shift| matches!(shift, BaselineShift::Baseline))
        && decorated.underline().or(decorated.overline()).or(decorated.line_through()).is_none();
    let fill = span.fill().filter(|_| is_plain)?;
    let own = f64::from(span.font_size().get());
    let size = own * scale;
    let (family, weight) = set_in(span.font());
    let short = |value: f64| (value * 1e3).round() / 1e3;
    (1.0..=5_000.0).contains(&size).then_some(Look {
        family,
        weight,
        size: short(size),
        color: color(fill.paint(), fill.opacity().get())?,
        spacing: short((f64::from(span.letter_spacing()) / own).clamp(-0.5, 2.0)),
    })
}

/// The lines of a text, `scale` times as large; none when they are no such lines.
fn lines(text: &Text, scale: f64) -> Option<Vec<Line>> {
    if text.writing_mode() != WritingMode::LeftToRight || text.rotate().iter().any(|turn| *turn != 0.0) {
        return None;
    }
    let chunks = text.chunks();
    let few = chunks.iter().filter(|chunk| chunk.text().chars().count() <= 2).count();
    let letter_by_letter = chunks.len() > 3 && few * 10 >= chunks.len() * 7;
    let mut lines: Vec<Line> = Vec::new();
    let (mut first, mut last_y) = (0, 0.0);
    for (at, chunk) in chunks.iter().enumerate() {
        let count = chunk.text().chars().count();
        let moved = |list: &[f32], step: usize| list.get(first + step).map_or(0.0, |by| f64::from(*by));
        if !matches!(chunk.text_flow(), TextFlow::Linear) || (1..count).any(|step| moved(text.dx(), step) != 0.0 || moved(text.dy(), step) != 0.0) {
            return None;
        }
        // Words that go on where the last ones ended have no place that is known here.
        let x = chunk.x().map(f64::from).or((at == 0).then_some(0.0))? + moved(text.dx(), 0);
        let y = chunk.y().map_or(last_y, f64::from) + moved(text.dy(), 0);
        (first, last_y) = (first + count, y);
        if chunk.text().trim().is_empty() && !letter_by_letter {
            continue;
        }
        let mut parts: Vec<(String, Look)> = Vec::new();
        for span in chunk.spans() {
            let words = chunk.text().get(span.start()..span.end())?;
            let look = look(span, scale)?;
            match parts.last_mut().filter(|(_, last)| *last == look) {
                Some((held, _)) => held.push_str(words),
                None => parts.push((words.to_owned(), look)),
            }
        }
        let size = parts.first().map_or(0.0, |(_, look)| look.size);
        let baseline = y * scale + chunk.spans().first().map_or(0.0, lowered) * size;
        let line = Line { x: x * scale, baseline, anchor: chunk.anchor(), parts };
        let goes_on = |last: &&mut Line| letter_by_letter && last.anchor == TextAnchor::Start && (last.baseline - baseline).abs() < size * 0.01;
        match lines.last_mut().filter(goes_on) {
            Some(last) => {
                for (words, look) in line.parts {
                    match last.parts.last_mut().filter(|(_, last)| *last == look) {
                        Some((held, _)) => held.push_str(&words),
                        None => last.parts.push((words, look)),
                    }
                }
            }
            None => lines.push(line),
        }
    }
    Some(lines.into_iter().map(Line::trimmed).filter(|line| !line.parts.is_empty()).collect())
}

/// Lines below each other at the same distance, which are one text, and that distance in font sizes.
fn paragraphs(lines: Vec<Line>) -> Vec<(Vec<Line>, f64)> {
    let mut all: Vec<(Vec<Line>, Option<f64>)> = Vec::new();
    for line in lines {
        let size = line.size();
        let goes_on = |(held, spacing): &&mut (Vec<Line>, Option<f64>)| {
            let Some(last) = held.last() else { return false };
            let own = (line.baseline - last.baseline) / size.max(1e-6);
            (last.x - line.x).abs() < size * 0.02
                && last.anchor == line.anchor
                && (last.size() - size).abs() < size * 0.01
                && (0.7..=3.0).contains(&own)
                && spacing.is_none_or(|spacing| (spacing - own).abs() < 0.02)
        };
        match all.last_mut().filter(goes_on) {
            Some((held, spacing)) => {
                let last = held.last().map_or(line.baseline, |last| last.baseline);
                spacing.get_or_insert((line.baseline - last) / size.max(1e-6));
                held.push(line);
            }
            None => all.push((vec![line], None)),
        }
    }
    all.into_iter().map(|(lines, spacing)| (lines, spacing.unwrap_or(DEFAULT_LINE_SPACING))).collect()
}

/// A text as layers whose words can be written over; none when it has to come as outlines. `around` leads from
/// where the text is said to the page.
pub fn texts(text: &Text, around: Affine) -> Option<Vec<NewLayer>> {
    let way = similar(around).filter(|way| !way.mirrored)?;
    let mut layers = Vec::new();
    for (lines, spacing) in paragraphs(lines(text, way.scale)?) {
        layers.push(one(&lines, (spacing * 1e4).round() / 1e4, around, way.turn)?);
    }
    Some(layers)
}

fn one(lines: &[Line], spacing: f64, around: Affine, turn: f64) -> Option<NewLayer> {
    let first = lines.first()?;
    let base = &first.parts.first()?.1;
    let (mut text, mut count, mut ranges, mut spans) = (String::new(), 0, Vec::new(), Vec::new());
    for (at, line) in lines.iter().enumerate() {
        if at > 0 {
            text.push('\n');
            count += 1;
        }
        for (words, look) in &line.parts {
            let end = count + words.chars().count();
            if look != base {
                let other = look.fields().into_iter().zip(base.fields()).filter(|(own, usual)| own != usual).map(|(own, _)| own);
                let mut range: Map<String, Value> = other.map(|(name, value)| (name.to_owned(), value)).collect();
                range.insert("start".into(), json!(count));
                range.insert("end".into(), json!(end));
                ranges.push(Value::Object(range));
            }
            let Look { family, weight, size, spacing: letter_spacing, .. } = look.clone();
            spans.push((end, Style { family, weight, size, letter_spacing }));
            text.push_str(words);
            count = end;
        }
    }
    if count > kition_design_model::values::MAX_TEXT {
        return None;
    }
    let laid = lay_out(&Words { text: &text, spans: &spans, width: None, align: Align::Left, line_spacing: spacing });
    // One line starts where its words do and is as wide as they are. What is centered, ends at a place or is
    // turned about its middle has a width of its own, a little more than its words take.
    let hugs = first.anchor == TextAnchor::Start && turn == 0.0;
    let width = if hugs { laid.width } else { laid.width * 1.04 + base.size * 0.2 };
    let left = match first.anchor {
        TextAnchor::Start => first.x,
        TextAnchor::Middle => first.x - width / 2.0,
        TextAnchor::End => first.x - width,
    };
    let size = first.size();
    let top = first.baseline - ((spacing - 1.0) / 2.0 + ASCENT) * size;
    let height = laid.height;
    let [.., x, y] = around.as_coeffs();
    let middle = Affine::rotate(turn) * At::new(left + width / 2.0, top + height / 2.0);
    let (position, size) = boxed(middle.x + x - width / 2.0, middle.y + y - height / 2.0, width, height);
    let name: String = text.split('\n').next().unwrap_or_default().trim().chars().take(40).collect();
    let mut layer = NewLayer::new(Kind::Text, &name, position, size)
        .with("text", json!(text))
        .with("lineSpacing", json!(spacing))
        .with("sizing", json!({ "horizontal": if hugs { "hug" } else { "fixed" }, "vertical": "hug" }));
    for (name, value) in base.fields() {
        if name != "letterSpacing" || value != json!(0.0) {
            layer = layer.with(name, value);
        }
    }
    match first.anchor {
        TextAnchor::Start => {}
        TextAnchor::Middle => layer = layer.with("align", json!("center")),
        TextAnchor::End => layer = layer.with("align", json!("right")),
    }
    if turn != 0.0 {
        layer = layer.with("rotation", json!((turn.to_degrees().rem_euclid(360.0) * 1e3).round() / 1e3));
    }
    Some(if ranges.is_empty() { layer } else { layer.with("ranges", Value::Array(ranges)) })
}
