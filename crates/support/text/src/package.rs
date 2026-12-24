//! The fonts that are files of the kit's package in a page, not compiled in: Droid Sans Fallback for
//! Chinese and Japanese and Nanum Gothic for Korean, 5.8 MB together (Kition platform E9c). The
//! engine knows their names, their characters and their measures before it has them, picks a face as
//! if it had both, and asks for the file of the one a text needs ([`wanted`]). Until it came the text
//! takes a guessed room and is not drawn.
//!
//! A text that sizes itself keeps its measured box in the design, so nothing that is stored may be
//! measured with a guess: [`want_for`] finds what a command's text, or a file about to be opened,
//! needs before it is measured.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use kition_fontbook::kition_fonts::{DROID_SANS_FALLBACK_FULL, NANUM_GOTHIC_REGULAR};
use kition_fontbook::{Package, PackagedFont};

use crate::fontdb::{Face, FontBytes, FontDb, raw_db};

/// A font of the package with the measures its file has, so the lines of a text set in its family
/// do not move when it comes.
pub(crate) struct Shipped {
    pub(crate) font: &'static PackagedFont,
    pub(crate) upem: f64,
    pub(crate) ascent: f64,
    pub(crate) descent: f64,
    pub(crate) line_gap: f64,
    pub(crate) cap_height: f64,
    pub(crate) x_height: f64,
    /// Its offset and thickness.
    pub(crate) underline: (f64, f64),
    pub(crate) strike_pos: f64,
}

pub(crate) static PACKAGE: [Shipped; 2] = [
    Shipped {
        font: &DROID_SANS_FALLBACK_FULL,
        upem: 256.0,
        ascent: 267.0,
        descent: 68.0,
        line_gap: 0.0,
        cap_height: 183.0,
        x_height: 137.0,
        underline: (-20.0, 13.0),
        strike_pos: 62.0,
    },
    Shipped {
        font: &NANUM_GOTHIC_REGULAR,
        upem: 1000.0,
        ascent: 856.0,
        descent: 144.0,
        line_gap: 250.0,
        cap_height: 743.0,
        x_height: 542.0,
        underline: (-260.0, 58.0),
        strike_pos: 512.0,
    },
];

static FONTS: [&PackagedFont; 2] = [&DROID_SANS_FALLBACK_FULL, &NANUM_GOTHIC_REGULAR];
static FILES: Mutex<Package> = Mutex::new(Package::new(&FONTS));
/// Whether the package's fonts are files still to come: in a page. Known before the database is made,
/// since a new design's first command asks for its fonts before anything looked one up.
pub(crate) static IN_USE: AtomicBool = AtomicBool::new(cfg!(target_arch = "wasm32"));

fn files() -> MutexGuard<'static, Package> {
    FILES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A text is measured or drawn with the font at `at`, whose file is still to come.
pub(crate) fn want(at: usize) {
    files().want(at);
}

/// The width a character gets until its font came, in ems: a full one for the scripts whose
/// characters fill a square, half a one for the others.
pub(crate) fn guessed_width(c: u32) -> f64 {
    if c >= 0x1100 && !(0xFF61..=0xFFDC).contains(&c) { 1.0 } else { 0.5 }
}

/// The files of the package that text needs and that have not come, by name.
pub fn wanted() -> Vec<String> {
    files().wanted().into_iter().map(str::to_owned).collect()
}

/// Whether a file of the package is still to come; false in a build with every font compiled in.
pub fn awaits() -> bool {
    IN_USE.load(Ordering::Relaxed) && files().fonts().any(|(_, _, to_come)| to_come)
}

/// Asks for the files text needs whose characters are among those of `texts`: for each the first of
/// the fallback faces that has it, as [`crate::layout`] picks one. A text that is the name of a
/// family of the package (a command's `fontFamily`) asks for that one. Answers their families; cheap
/// for text that needs none.
pub fn want_for<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    if !awaits() {
        return Vec::new();
    }
    let mut characters = BTreeSet::new();
    let mut needed = BTreeSet::new();
    for text in texts {
        if !text.is_ascii() {
            characters.extend(text.chars().filter(|c| !c.is_ascii()));
        } else if let Some(at) = FONTS.iter().position(|font| font.family.eq_ignore_ascii_case(text)) {
            needed.insert(at);
        }
    }
    if !characters.is_empty() {
        let fallbacks = raw_db().write().unwrap_or_else(PoisonError::into_inner).fallbacks();
        needed.extend(characters.into_iter().filter_map(|c| fallbacks.iter().find(|face| face.has_char(c))?.place_to_come()));
    }
    want_each(needed)
}

/// Asks for the files of the fonts at `places` that have not come; answers their families.
fn want_each(places: impl IntoIterator<Item = usize>) -> Vec<&'static str> {
    let mut files = files();
    let to_come: Vec<usize> = files.fonts().filter(|(_, _, to_come)| *to_come).map(|(at, _, _)| at).collect();
    let asked = places.into_iter().filter(|at| to_come.contains(at));
    asked
        .filter_map(|at| {
            files.want(at);
            Some(FONTS.get(at)?.family)
        })
        .collect()
}

/// Asks for every file of the package: for text that cannot be looked through before it is measured.
/// Answers the families of those that have not come.
pub fn want_all() -> Vec<&'static str> {
    if awaits() { want_each(0..FONTS.len()) } else { Vec::new() }
}

/// Adds a file of the package; `bytes` is empty when it could not be read, and the engine does
/// without it then. Answers how many faces it added.
pub fn add(file: &str, bytes: Vec<u8>) -> usize {
    let Some(at) = files().settle(file) else { return 0 };
    let face = FONTS.get(at).and_then(|font| Face::from_bytes(FontBytes::Shared(bytes.into()), 0, Some(font.family), Some(font.style)));
    let added = usize::from(face.is_some());
    raw_db().write().unwrap_or_else(PoisonError::into_inner).settle_package(at, face);
    crate::clear_layout_cache();
    added
}

/// Has this process use the fonts a page has: those compiled into the web build, and the package's
/// as files still to come. For the tests, before anything is laid out.
#[doc(hidden)]
pub fn as_in_a_page() {
    crate::opt_out_of_system_fonts();
    let web = |family: &str, style: &str| matches!(family, "Inter" | "Noto Sans Georgian") || (family == "Archivo" && style == "SemiBold");
    let mut db = FontDb::embedded(|font| web(font.family, font.style));
    db.add_package();
    *raw_db().write().unwrap_or_else(PoisonError::into_inner) = db;
    *files() = Package::new(&FONTS);
    crate::clear_layout_cache();
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
