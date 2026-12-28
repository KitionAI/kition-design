//! Lines of words: where they break, how wide they are, and what is said of a font that is not there.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::path::PathBuf;
use std::sync::Once;

use kition_visual_text::{Align, Laid, Style, Words, fonts, lay_out};

fn with_fonts() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let beside = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../kition-resources");
        let folder = std::env::var_os("KITION_RESOURCES_DIR").map_or(beside, PathBuf::from).join("fonts");
        for font in fonts::PACKAGE {
            let bytes = std::fs::read(folder.join(font.file)).unwrap_or_else(|error| panic!("{}: {error}", font.file));
            fonts::book().unpack(font.file, bytes);
        }
    });
}

fn style(family: &str, size: f64) -> Style {
    Style { family: family.to_owned(), weight: 400, size, letter_spacing: 0.0 }
}

fn laid(text: &str, width: Option<f64>, align: Align) -> Laid {
    with_fonts();
    lay_out(&Words { text, spans: &[(usize::MAX, style("Noto Sans SC", 100.0))], width, align, line_spacing: 1.2 })
}

fn lines(text: &str, width: f64) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    laid(text, Some(width), Align::Left).lines.iter().map(|line| chars[line.start..line.end].iter().collect()).collect()
}

#[test]
fn ideographs_break_anywhere_but_not_before_a_full_stop() {
    assert_eq!(lines("今天开业大吉", 300.0), ["今天开", "业大吉"]);
    assert_eq!(lines("今天开。业大吉", 300.0), ["今天", "开。业", "大吉"]);
    assert!(lines("今天「开业」", 300.0).iter().all(|line| !line.starts_with('」') && !line.ends_with('「')));
}

#[test]
fn words_break_at_spaces_and_a_long_one_is_cut_and_said() {
    let laid = laid("Grand opening", Some(400.0), Align::Left);
    assert_eq!(laid.lines.len(), 2);
    assert!(!laid.cut);
    assert!(self::laid("Supercalifragilistic", Some(300.0), Align::Left).cut);
}

#[test]
fn lines_are_as_high_as_the_spacing_says_and_the_baseline_does_not_ask_the_font() {
    let laid = laid("一\n二\n", None, Align::Left);
    assert_eq!((laid.lines.len(), laid.height), (3, 360.0));
    assert_eq!((laid.lines[0].top, laid.lines[0].baseline, laid.lines[1].baseline), (0.0, 98.0, 218.0));
    assert_eq!(laid.lines[0].width, 100.0);
}

#[test]
fn a_text_put_into_the_box_it_measured_does_not_break_anew() {
    for text in ["Grand opening tomorrow", "今天开业 50% off", "AVAVA Tomorrow"] {
        let natural = laid(text, None, Align::Left);
        assert_eq!(laid(text, Some(natural.width), Align::Left).lines.len(), 1, "{text}");
    }
}

#[test]
fn lines_are_aligned_and_justified() {
    let right = laid("一二", Some(500.0), Align::Right);
    assert_eq!(right.lines[0].left, 300.0);
    assert_eq!(right.lines[0].stops, [300.0, 400.0]);
    let justified = laid("一二三四五", Some(350.0), Align::Justify);
    assert_eq!((justified.lines[0].width, justified.lines[1].width), (350.0, 200.0));
}

#[test]
fn letters_stand_apart_without_room_after_the_last() {
    with_fonts();
    let spaced = Style { letter_spacing: 0.1, ..style("Noto Sans SC", 100.0) };
    let laid = lay_out(&Words { text: "一二三", spans: &[(3, spaced)], width: None, align: Align::Left, line_spacing: 1.0 });
    assert!((laid.width - 320.0).abs() < 1e-6, "{}", laid.width);
}

#[test]
fn a_family_there_is_not_and_a_character_no_font_has_are_named() {
    with_fonts();
    let words = Words { text: "一\u{13080}", spans: &[(2, style("Nowhere Sans", 10.0))], width: None, align: Align::Left, line_spacing: 1.0 };
    let laid = lay_out(&words);
    assert_eq!(laid.substituted.iter().collect::<Vec<_>>(), ["Nowhere Sans"]);
    assert_eq!(laid.missing.iter().collect::<Vec<_>>(), [&'\u{13080}']);
}

#[test]
fn the_larger_part_of_a_line_sets_its_baseline() {
    with_fonts();
    let spans = [(1, style("Noto Sans SC", 50.0)), (4, style("Noto Sans SC", 200.0))];
    let laid = lay_out(&Words { text: "¥128", spans: &spans, width: None, align: Align::Left, line_spacing: 1.0 });
    assert_eq!((laid.lines.len(), laid.height, laid.lines[0].baseline), (1, 200.0, 176.0));
    assert_eq!(laid.lines[0].runs.len(), 2);
}

#[test]
fn right_to_left_words_are_in_the_order_they_are_seen() {
    with_fonts();
    // The package has no letters for these: the places are what counts here.
    let laid = lay_out(&Words { text: "ab אב", spans: &[(5, style("Inter", 10.0))], width: None, align: Align::Left, line_spacing: 1.0 });
    let stops = &laid.lines[0].stops;
    assert!(stops[0] < stops[1] && stops[3] > stops[4], "{stops:?}");
}
