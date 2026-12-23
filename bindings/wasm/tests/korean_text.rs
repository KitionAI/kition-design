//! Korean text of a design draws with the kit's own fonts, as the headless kit draws previews and
//! exports: this machine's fonts are never read (regressions/issue-korean-text). A test binary of its
//! own: fonts are the process's.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::json;

/// `text` in a new text layer (Inter, which has no Hangul), as an export draws it.
fn drawn(text: &str) -> Vec<u8> {
    let mut doc = DesignDocument::create("Korean.kdesign", 400, 300).unwrap();
    let id = doc.execute("text.add", json!({ "text": text, "x": 20, "y": 20 })).unwrap()["id"].clone();
    doc.export_node(&id.to_string(), "png", 2.0).unwrap()
}

#[test]
fn korean_text_draws_with_the_kits_own_fonts() {
    kition_design_kit::pin_fonts();
    if !kition_design_text::KITION_FONTS.iter().any(|font| font.family == "NanumGothic") {
        eprintln!("built without kition-fonts: the kit has no Korean face to draw with");
        return;
    }
    // Characters no face has are all the same box; two syllables that differ are not.
    let missing = ["\u{F8F0}", "\u{F8F1}"].map(drawn);
    assert!(missing[0] == missing[1], "the missing-glyph box");
    let syllables = ["안", "녕"].map(drawn);
    assert!(syllables[0] != syllables[1], "each syllable is its own glyph");
    assert!(!syllables.contains(&missing[0]), "neither is the box");
}
