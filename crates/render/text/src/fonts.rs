//! The fonts words are drawn with: those of the kit's package, read when a text needs them, and those
//! the host lends.

use std::sync::OnceLock;

use kition_fontbook::kition_fonts::{
    BRICOLAGE_GROTESQUE_VARIABLE, INTER_VARIABLE, JET_BRAINS_MONO_VARIABLE, LORA_VARIABLE, MA_SHAN_ZHENG_REGULAR, NANUM_GOTHIC_REGULAR,
    NOTO_SANS_SC_REGULAR, SCREEN_SANS_SC_BOLD, SCREEN_SANS_SC_REGULAR, SHIPPORI_MINCHO_REGULAR, SMILEY_SANS_OBLIQUE, SOURCE_SERIF4_BOLD,
    SOURCE_SERIF4_REGULAR,
};
use kition_fontbook::{Face, Fontbook, Found, PackagedFont};

/// In the order they are tried in for a character the font of its text has not got: Latin letters
/// first, then Chinese, Japanese and Korean, then the faces that are for titles.
pub static PACKAGE: [&PackagedFont; 13] = [
    &INTER_VARIABLE,
    &NOTO_SANS_SC_REGULAR,
    &NANUM_GOTHIC_REGULAR,
    &SHIPPORI_MINCHO_REGULAR,
    &SCREEN_SANS_SC_REGULAR,
    &SCREEN_SANS_SC_BOLD,
    &SMILEY_SANS_OBLIQUE,
    &MA_SHAN_ZHENG_REGULAR,
    &LORA_VARIABLE,
    &SOURCE_SERIF4_REGULAR,
    &SOURCE_SERIF4_BOLD,
    &BRICOLAGE_GROTESQUE_VARIABLE,
    &JET_BRAINS_MONO_VARIABLE,
];

/// The fonts of this process.
pub fn book() -> &'static Fontbook {
    static BOOK: OnceLock<Fontbook> = OnceLock::new();
    BOOK.get_or_init(|| {
        let book = Fontbook::default();
        book.package(&PACKAGE);
        book
    })
}

/// The families of the package, each once, in its order.
pub fn families() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Vec::new();
    for font in PACKAGE {
        if !all.contains(&font.family) {
            all.push(font.family);
        }
    }
    all
}

/// Has the files of the package read that `text` needs in `family`, which [`book`] then wants.
pub fn want(text: &str, family: &str, weight: u16) {
    let letters: std::collections::BTreeSet<char> = text.chars().collect();
    for letter in letters {
        face_for(letter, family, weight);
    }
}

/// The face `c` is drawn with in text of `family`, and whether it is one of that family.
pub(crate) fn face_for(c: char, family: &str, weight: u16) -> Option<(Found, bool)> {
    let own = book().find(family, weight, false);
    if let Some(found) = own.filter(|found| found.face.covers(c) || is_unseen(c)) {
        return Some((found, true));
    }
    let face = book().shipped_for(c).or_else(|| book().faces().into_iter().find(|face| face.covers(c)));
    // The same family as the one it stands in for, in the weight nearest to what is asked for.
    let found = face.map(|face| styled(face, weight));
    found.or(own).or_else(|| book().faces().into_iter().next().map(|face| styled(face, weight))).map(|found| (found, false))
}

/// The font file `c` is drawn from in text of `family`.
pub fn face_of(c: char, family: &str, weight: u16) -> Option<&'static Face> {
    face_for(c, family, weight).map(|(found, _)| found.face)
}

fn styled(face: &'static Face, weight: u16) -> Found {
    let family = book().find(face.family(), weight, false);
    family.unwrap_or(Found { face, weight: face.weights().map(|(least, most)| weight.clamp(least, most)), embolden: false, slant: false })
}

/// A character that shows nothing: any face will do.
pub(crate) fn is_unseen(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}')
}
