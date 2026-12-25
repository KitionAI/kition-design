//! The fonts of a page (Kition platform E9c): a text asks for the file of the font it needs and no
//! other, takes room until it came, and is then laid out as with every font there from the start. A
//! test binary of its own, in one test: the faces are the process's.
#![allow(clippy::unwrap_used, clippy::panic)]

use kition_design_doc::{TextData, TextStyle};
use kition_design_text::{TextLayout, family_names, family_styles, has_family, layout, package};

const DROID: &str = "droid-sans-fallback/DroidSansFallbackFull.ttf";
const NANUM: &str = "nanum-gothic/NanumGothic-Regular.ttf";
const ARABIC: &str = "noto-sans-arabic/NotoSansArabic-Variable.ttf";

fn read(file: &str) -> Option<Vec<u8>> {
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../kition-resources/fonts");
    std::fs::read(fonts.join(file)).ok()
}

fn laid(characters: &str, font_family: &str) -> TextLayout {
    let style = TextStyle { font_family: font_family.into(), font_size: 20.0, ..TextStyle::default() };
    layout(&TextData { characters: characters.into(), style, ..TextData::default() }, None, None)
}

/// The font each glyph is drawn with, and how many of them draw anything.
fn drawn(text: &TextLayout) -> (Vec<String>, usize) {
    let mut faces: Vec<String> = text.glyphs.iter().map(|glyph| glyph.face.family.clone()).collect();
    faces.dedup();
    (faces, text.glyphs.iter().filter(|glyph| !glyph.path().is_empty()).count())
}

#[test]
fn a_text_asks_for_the_file_of_its_font_and_no_other() {
    let (Some(droid), Some(nanum), Some(arabic)) = (read(DROID), read(NANUM), read(ARABIC)) else {
        eprintln!("skipped: no kition-resources checkout beside the repository");
        return;
    };
    if kition_design_text::INTER.is_none() {
        eprintln!("skipped: built without kition-resources");
        return;
    }
    package::fonts_from_package();

    // The font menu lists them, and nothing is read for that.
    assert!(has_family("Droid Sans Fallback") && family_names().contains(&"NanumGothic".to_owned()));
    assert_eq!(family_styles("NanumGothic"), ["Regular"]);
    laid("Quarterly report: \u{201C}fine\u{201D} \u{2014} caf\u{e9}", "Inter");
    package::want_for(["Quarterly report", "caf\u{e9} \u{2014}", "Inter"]);
    assert!(package::wanted().is_empty());

    // Chinese takes a square each and is not drawn; the Latin beside it is.
    let coming = laid("AB\u{4f60}\u{597d}", "Inter");
    assert_eq!(drawn(&coming), (vec!["Inter".into(), "Droid Sans Fallback".into()], 2));
    assert_eq!(package::wanted(), [DROID]);
    let height = coming.height;

    // Without it (it could not be read) the characters are Inter's box, and it is not asked for again.
    // That is what a design had when its editor's font was missing.
    assert_eq!(package::add(DROID, Vec::new()), 0);
    assert_eq!(drawn(&laid("\u{4f60}\u{597d}", "Inter")).0, ["Inter"]);
    assert!(package::wanted().is_empty() && !has_family("Droid Sans Fallback"));

    // A page whose files come: a command's text and family are asked about before it is measured.
    package::fonts_from_package();
    package::want_for(["droid sans fallback"]);
    assert_eq!(package::wanted(), [DROID], "a family of the package by its name");
    let generation = kition_design_text::layout_generation();
    assert_eq!(package::add(DROID, droid.clone()), 1);
    assert_eq!(package::add(DROID, droid), 0, "once");
    assert!(kition_design_text::layout_generation() > generation, "what was laid out before is laid out again");
    let there = laid("AB\u{4f60}\u{597d}", "Inter");
    assert_eq!(drawn(&there), (vec!["Inter".into(), "Droid Sans Fallback".into()], 4));
    assert_eq!(there.height.to_bits(), height.to_bits(), "a line keeps its height when the font comes");
    assert!(package::awaits());
    package::want_for(["\u{4f60}", "\u{c548}\u{b155}"]);
    assert_eq!(package::wanted(), [NANUM]);
    // What a person types is measured and kept before the font came: the measure is the font's.
    let typed = [laid("\u{4f60}\u{597d}", "Inter").width, laid("\u{c548}\u{b155}", "Inter").width];
    assert_eq!(package::add(NANUM, nanum), 1);
    assert_eq!(typed, [laid("\u{4f60}\u{597d}", "Inter").width, laid("\u{c548}\u{b155}", "Inter").width]);
    assert!(typed[1] < typed[0], "a Korean syllable is narrower than a square: {typed:?}");
    assert_eq!(drawn(&laid("\u{c548}\u{b155}", "Inter")), (vec!["NanumGothic".into()], 2));
    assert!(package::wanted().is_empty());

    // Arabic is drawn in the font for it, whose styles the font menu has before its file came.
    let styles = family_styles("Noto Sans Arabic");
    assert_eq!((styles.len(), styles.first().map(String::as_str)), (9, Some("Thin")));
    let word = "\u{645}\u{631}\u{62d}\u{628}\u{627}";
    let coming = laid(word, "Inter");
    assert_eq!((drawn(&coming), package::wanted()), ((vec!["Noto Sans Arabic".into()], 0), vec![ARABIC.to_owned()]));
    assert_eq!(package::add(ARABIC, arabic), 1);
    let there = laid(word, "Inter");
    assert_eq!(there.height.to_bits(), coming.height.to_bits());
    assert_eq!(drawn(&there), (vec!["Noto Sans Arabic".into()], there.glyphs.len()));
    assert!(there.width < coming.width, "its letters are joined");
    assert_eq!(family_styles("Noto Sans Arabic"), styles);
    assert!(!package::awaits() && package::wanted().is_empty());
}
