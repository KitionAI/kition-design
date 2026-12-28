//! The words of a design: broken into lines, and each line as the outlines of its glyphs. The same lines are
//! drawn in the editor, in a picture and in an exported file, so words never move from one to another.
//!
//! A line is as high as its line spacing times its largest font size, and its baseline lies where an
//! ideograph's square of that size is centered in it. No font's own metrics are used, so words stay where
//! they are when their font is not there and another stands in for it.

use std::collections::BTreeSet;
use std::ops::Range;

use kition_fontbook::Found;
use unicode_bidi::{BidiInfo, Level};
use unicode_linebreak::{BreakOpportunity, linebreaks};

pub mod fonts;
mod shape;

/// How far the baseline is below the top of an ideograph's square, in font sizes.
pub const ASCENT: f64 = 0.88;

/// How a part of the text is set.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub family: String,
    pub weight: u16,
    pub size: f64,
    /// Added after each letter, in font sizes.
    pub letter_spacing: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Words to lay out. `spans` are in order, each up to the character the next starts at.
pub struct Words<'a> {
    pub text: &'a str,
    /// Where each part ends (a count of characters) and its style; the last one goes on to the end.
    pub spans: &'a [(usize, Style)],
    /// How wide a line may be; none: a line ends only where the text says so.
    pub width: Option<f64>,
    pub align: Align,
    pub line_spacing: f64,
}

/// The letters of one span and one face beside each other in a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub span: usize,
    /// SVG path data: across from `left`, down from the top of the words.
    pub outline: String,
    /// The face has no letters as bold as were asked for: the outline is drawn this much wider.
    pub embolden: f64,
    pub left: f64,
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The characters it shows, without the line feed that ends it.
    pub start: usize,
    pub end: usize,
    pub left: f64,
    pub top: f64,
    pub baseline: f64,
    pub width: f64,
    pub height: f64,
    /// The largest font size in it.
    pub size: f64,
    pub runs: Vec<Run>,
    /// Where each character starts, from the left of the text, in the order they are read.
    pub stops: Vec<f64>,
}

/// Words laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub lines: Vec<Line>,
    pub width: f64,
    pub height: f64,
    /// Characters no font has.
    pub missing: BTreeSet<char>,
    /// Families there is no font of: another stands in.
    pub substituted: BTreeSet<String>,
    /// A word was longer than a line and is cut in two.
    pub cut: bool,
}

/// Characters of one span, one face and one direction.
struct Item {
    span: usize,
    bytes: Range<usize>,
    found: Found,
    level: Level,
}

/// What characters `bytes` take: a cluster of the text that is never cut.
#[derive(Clone)]
struct Cluster {
    bytes: Range<usize>,
    item: usize,
    advance: f64,
    space: bool,
}

fn style_at(spans: &[(usize, Style)], at: usize) -> Option<(usize, &Style)> {
    let span = spans.iter().position(|(end, _)| at < *end).or(spans.len().checked_sub(1))?;
    Some((span, &spans.get(span)?.1))
}

/// Lays `words` out from (0, 0).
pub fn lay_out(words: &Words<'_>) -> Laid {
    let mut laid = Laid::default();
    if words.spans.is_empty() {
        return laid;
    }
    for (_, style) in words.spans {
        if !fonts::book().has(&style.family) {
            laid.substituted.insert(style.family.clone());
        }
    }
    let (mut top, mut first) = (0.0, 0);
    for paragraph in words.text.split('\n') {
        top = lay_paragraph(words, paragraph.trim_end_matches('\r'), first, top, &mut laid);
        first += paragraph.chars().count() + 1;
    }
    laid.height = top;
    laid.width = laid.lines.iter().map(|line| line.width).fold(0.0, f64::max);
    let room = words.width.unwrap_or(laid.width);
    for line in &mut laid.lines {
        let left = match words.align {
            Align::Left | Align::Justify => 0.0,
            Align::Center => (room - line.width) / 2.0,
            Align::Right => room - line.width,
        };
        line.left += left;
        line.stops.iter_mut().for_each(|stop| *stop += left);
        line.runs.iter_mut().for_each(|run| run.left += left);
    }
    laid
}

/// Splits a paragraph where the span, the face or the direction changes.
fn items(words: &Words<'_>, text: &str, first: usize, missing: &mut BTreeSet<char>) -> (Vec<Item>, Vec<Level>) {
    let bidi = BidiInfo::new(text, None);
    let mut items: Vec<Item> = Vec::new();
    for (index, (at, c)) in text.char_indices().enumerate() {
        let Some((span, style)) = style_at(words.spans, first + index) else { continue };
        let level = bidi.levels.get(at).copied().unwrap_or(Level::ltr());
        let end = at + c.len_utf8();
        if let Some(last) = items.last_mut().filter(|last| last.span == span && last.level == level && fonts::is_unseen(c)) {
            last.bytes.end = end;
            continue;
        }
        let Some((found, _)) = fonts::face_for(c, &style.family, style.weight) else {
            missing.insert(c);
            continue;
        };
        if !found.face.covers(c) && !fonts::is_unseen(c) {
            missing.insert(c);
        }
        match items.last_mut().filter(|last| last.span == span && last.level == level && last.found == found && last.bytes.end == at) {
            Some(last) => last.bytes.end = end,
            None => items.push(Item { span, bytes: at..end, found, level }),
        }
    }
    (items, bidi.levels)
}

fn size_of(words: &Words<'_>, item: &Item) -> (f64, f64) {
    words.spans.get(item.span).map_or((0.0, 0.0), |(_, style)| (style.size, style.letter_spacing))
}

/// What each cluster of an item takes, in the order they are read.
fn clusters(words: &Words<'_>, text: &str, at: usize, item: &Item) -> Vec<Cluster> {
    let (size, spacing) = size_of(words, item);
    let glyphs = shape::shape(&item.found, text, item.bytes.start, item.bytes.end, item.level.is_rtl(), spacing != 0.0);
    let mut starts: Vec<(usize, f64)> = Vec::new();
    for glyph in &glyphs {
        match starts.iter_mut().rev().take(4).find(|(start, _)| *start == glyph.cluster) {
            Some((_, advance)) => *advance += glyph.advance,
            None => starts.push((glyph.cluster, glyph.advance)),
        }
    }
    starts.sort_by_key(|(start, _)| *start);
    let ends: Vec<usize> = starts.iter().skip(1).map(|(start, _)| *start).chain([item.bytes.end]).collect();
    let cluster = |((start, advance), end): ((usize, f64), usize)| Cluster {
        space: text.get(start..end).is_some_and(|part| part.chars().all(char::is_whitespace)),
        bytes: start..end,
        item: at,
        advance: (advance + spacing) * size,
    };
    starts.into_iter().zip(ends).map(cluster).collect()
}

/// Where the lines of a paragraph start and end, as places in `all`; and whether a word was cut.
fn broken(all: &[Cluster], text: &str, width: Option<f64>) -> (Vec<Range<usize>>, bool) {
    let Some(width) = width else { return (std::iter::once(0..all.len()).collect(), false) };
    let may: BTreeSet<usize> = linebreaks(text).filter(|(_, kind)| *kind == BreakOpportunity::Allowed).map(|(at, _)| at).collect();
    // A hair more than the width, so a text put into the box it measured does not break anew.
    let width = width + 0.01;
    let (mut lines, mut cut) = (Vec::new(), false);
    let (mut start, mut last, mut used) = (0, None, 0.0);
    let mut at = 0;
    while let Some(cluster) = all.get(at) {
        if at > start && may.contains(&cluster.bytes.start) {
            last = Some(at);
        }
        // Spaces at the end of a line take no room.
        if !cluster.space && used + cluster.advance > width && at > start {
            let end = last.unwrap_or(at);
            cut |= last.is_none();
            lines.push(start..end);
            (start, last, used, at) = (end, None, 0.0, end);
            continue;
        }
        used += cluster.advance;
        at += 1;
    }
    lines.push(start..all.len());
    (lines, cut)
}

/// Lays out one paragraph whose first character is the text's `first`; answers where the next one starts.
fn lay_paragraph(words: &Words<'_>, text: &str, first: usize, mut top: f64, laid: &mut Laid) -> f64 {
    let (items, levels) = items(words, text, first, &mut laid.missing);
    let all: Vec<Cluster> = items.iter().enumerate().flat_map(|(at, item)| clusters(words, text, at, item)).collect();
    let (lines, cut) = broken(&all, text, words.width);
    laid.cut |= cut;
    let last = lines.len().saturating_sub(1);
    for (index, range) in lines.into_iter().enumerate() {
        let part = all.get(range).unwrap_or_default();
        let shown = part.iter().rposition(|cluster| !cluster.space).map_or(0, |at| at + 1);
        let shown = part.get(..shown).unwrap_or_default();
        let bytes = part.first().map_or(0, |first| first.bytes.start)..part.last().map_or(0, |last| last.bytes.end);
        let char_at = |byte: usize| first + text.get(..byte).map_or(0, |before| before.chars().count());
        let (start, end) = (char_at(bytes.start), char_at(bytes.end));
        let of_item = |cluster: &Cluster| items.get(cluster.item).map_or(0.0, |item| size_of(words, item).0);
        let empty = || style_at(words.spans, start).map_or(0.0, |(_, style)| style.size);
        let size = if part.is_empty() { empty() } else { part.iter().map(of_item).fold(0.0, f64::max) };
        let height = size * words.line_spacing;
        let baseline = top + (height - size) / 2.0 + size * ASCENT;
        // The room after the last letter is not part of the line.
        let after = shown.last().and_then(|last| items.get(last.item)).map_or(0.0, |item| {
            let (size, spacing) = size_of(words, item);
            size * spacing
        });
        let natural = (shown.iter().map(|cluster| cluster.advance).sum::<f64>() - after).max(0.0);
        let gaps = gaps(shown, text);
        let stretch = match words.width {
            Some(room) if words.align == Align::Justify && index < last && !gaps.is_empty() => ((room - natural) / gaps.len() as f64).max(0.0),
            _ => 0.0,
        };
        let line = Line {
            start,
            end,
            left: 0.0,
            top,
            baseline,
            width: natural + stretch * gaps.len() as f64,
            height,
            size,
            runs: Vec::new(),
            stops: Vec::new(),
        };
        laid.lines.push(draw(words, text, line, &items, &levels, shown, part, &gaps, stretch));
        top += height;
    }
    top
}

/// After which clusters a justified line is stretched: after spaces, and between ideographs.
fn gaps(shown: &[Cluster], text: &str) -> BTreeSet<usize> {
    let wide = |cluster: &Cluster| {
        text.get(cluster.bytes.clone())
            .and_then(|part| part.chars().next())
            .is_some_and(|c| ('\u{2E80}'..='\u{9FFF}').contains(&c) || ('\u{F900}'..='\u{FFEF}').contains(&c))
    };
    let pairs = shown.iter().zip(shown.iter().skip(1));
    pairs.filter(|(one, next)| one.space || wide(one) || wide(next)).map(|(one, _)| one.bytes.start).collect()
}

/// Puts the glyphs of a line where they are seen.
#[allow(clippy::too_many_arguments)]
fn draw(
    words: &Words<'_>,
    text: &str,
    mut line: Line,
    items: &[Item],
    levels: &[Level],
    shown: &[Cluster],
    part: &[Cluster],
    gaps: &BTreeSet<usize>,
    stretch: f64,
) -> Line {
    let mut starts: Vec<(usize, f64)> = Vec::new();
    let mut x = 0.0;
    for (item, bytes) in seen(items, levels, shown) {
        let (size, spacing) = size_of(words, item);
        let face = shape::weighted(&item.found);
        let mut run =
            Run { span: item.span, outline: String::new(), embolden: if item.found.embolden { size * 0.03 } else { 0.0 }, left: x, width: 0.0 };
        let glyphs = shape::shape(&item.found, text, bytes.start, bytes.end, item.level.is_rtl(), spacing != 0.0);
        for (index, glyph) in glyphs.iter().enumerate() {
            let (from, next) = (x, glyphs.get(index + 1).map(|next| next.cluster));
            shape::outline(
                &mut run.outline,
                &face,
                glyph.id,
                x - run.left + glyph.dx * size,
                line.baseline - glyph.dy * size,
                size,
                item.found.slant,
            );
            x += glyph.advance * size;
            if next != Some(glyph.cluster) {
                x += spacing * size + if gaps.contains(&glyph.cluster) { stretch } else { 0.0 };
            }
            if !starts.iter().rev().take(4).any(|(at, _)| *at == glyph.cluster) {
                starts.push((glyph.cluster, from));
            }
        }
        run.width = x - run.left;
        line.runs.push(run);
    }
    // Characters drawn as one share its place; the spaces at the end stand where the line ends.
    starts.sort_by_key(|(at, _)| *at);
    let bytes = part.first().map_or(0, |first| first.bytes.start)..part.last().map_or(0, |last| last.bytes.end);
    let end = shown.last().map_or(bytes.start, |last| last.bytes.end);
    for (at, _) in text.get(bytes.clone()).unwrap_or_default().char_indices() {
        let at = bytes.start + at;
        let place = starts.iter().rev().find(|(start, _)| *start <= at).map_or(0.0, |(_, x)| *x);
        line.stops.push(if at >= end { line.width } else { place });
    }
    line
}

/// The parts of the items a line shows, from left to right.
fn seen<'a>(items: &'a [Item], levels: &[Level], shown: &[Cluster]) -> Vec<(&'a Item, Range<usize>)> {
    let mut parts: Vec<(usize, Range<usize>)> = Vec::new();
    for cluster in shown {
        match parts.last_mut().filter(|(item, bytes)| *item == cluster.item && bytes.end == cluster.bytes.start) {
            Some((_, bytes)) => bytes.end = cluster.bytes.end,
            None => parts.push((cluster.item, cluster.bytes.clone())),
        }
    }
    let level = |part: &(usize, Range<usize>)| levels.get(part.1.start).copied().unwrap_or(Level::ltr());
    let order = BidiInfo::reorder_visual(&parts.iter().map(level).collect::<Vec<_>>());
    order.into_iter().filter_map(|at| parts.get(at)).filter_map(|(item, bytes)| Some((items.get(*item)?, bytes.clone()))).collect()
}
