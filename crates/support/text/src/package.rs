//! The kit's fonts beside Inter, files its host brings (Kition platform E9c; `fonts/<group>/<file>` in
//! `resources.lock.json`), the same in a page and in the headless program: Droid Sans Fallback for Chinese
//! and Japanese, Noto Sans Arabic, and Nanum Gothic for Korean. The engine knows their names, their
//! characters and their measures before it has them, picks a face as if it had them all, and asks for the
//! file of the one a text needs ([`wanted`]). Until it came the text takes the room its characters have
//! ([`PackagedFont::room_for`]) and is not drawn.
//!
//! A text that sizes itself keeps its measured box in the design, so what is stored by a command, or
//! read from another app's file, waits for the file itself: [`want_for`] finds what a command's text,
//! or a file about to be opened, needs before it is measured. A person's typing does not wait.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use kition_fontbook::kition_fonts::{DROID_SANS_FALLBACK_FULL, NANUM_GOTHIC_REGULAR, NOTO_SANS_ARABIC_VARIABLE};
use kition_fontbook::{Package, PackagedFont};

use crate::fontdb::{Axis, Face, FontBytes, FontDb, NamedInstance, axis_label, raw_db};

/// An axis of a variable font: its tag, and the values it goes from and to with its default between
/// them.
type AxisRange = (&'static str, [f64; 3]);

/// A font of the kit with the measures its file has, so the lines of a text set in its family do
/// not move when it comes.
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
    /// The axes of a variable font, and the styles it names with their values on them.
    axes: &'static [AxisRange],
    instances: &'static [(&'static str, &'static [f64])],
}

impl Shipped {
    /// The axes, as the file lists them.
    pub(crate) fn axes(&self) -> Vec<Axis> {
        let axis = |(tag, [min, default, max]): &AxisRange| {
            let name = axis_label(tag).to_owned();
            Axis { tag: (*tag).to_owned(), name, min: *min, default: *default, max: *max, hidden: false }
        };
        self.axes.iter().map(axis).collect()
    }

    /// The styles, as the file lists them.
    pub(crate) fn instances(&self) -> Vec<NamedInstance> {
        self.instances.iter().map(|(name, coords)| NamedInstance { name: (*name).to_owned(), coords: coords.to_vec() }).collect()
    }
}

pub(crate) static PACKAGE: [Shipped; 3] = [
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
        axes: &[],
        instances: &[],
    },
    Shipped {
        font: &NOTO_SANS_ARABIC_VARIABLE,
        upem: 1000.0,
        ascent: 1374.0,
        descent: 738.0,
        line_gap: 0.0,
        cap_height: 714.0,
        x_height: 536.0,
        underline: (-100.0, 50.0),
        strike_pos: 322.0,
        axes: &[("wght", [100.0, 400.0, 900.0]), ("wdth", [62.5, 100.0, 100.0])],
        instances: &[
            ("Thin", &[100.0, 100.0]),
            ("ExtraLight", &[200.0, 100.0]),
            ("Light", &[300.0, 100.0]),
            ("Regular", &[400.0, 100.0]),
            ("Medium", &[500.0, 100.0]),
            ("SemiBold", &[600.0, 100.0]),
            ("Bold", &[700.0, 100.0]),
            ("ExtraBold", &[800.0, 100.0]),
            ("Black", &[900.0, 100.0]),
        ],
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
        axes: &[],
        instances: &[],
    },
];

static FONTS: [&PackagedFont; 3] = [&DROID_SANS_FALLBACK_FULL, &NOTO_SANS_ARABIC_VARIABLE, &NANUM_GOTHIC_REGULAR];
static FILES: Mutex<Package> = Mutex::new(Package::new(&FONTS));
/// Whether the fonts are the files a host brings: in a page and in the headless program. Known before
/// the database is made, since a new design's first command asks for its fonts before anything looked
/// one up.
static IN_USE: AtomicBool = AtomicBool::new(cfg!(target_arch = "wasm32"));

fn files() -> MutexGuard<'static, Package> {
    FILES.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn in_use() -> bool {
    IN_USE.load(Ordering::Relaxed)
}

/// A text is measured or drawn with the font at `at`, whose file is still to come.
pub(crate) fn want(at: usize) {
    files().want(at);
}

/// The files that text needs and that have not come, each `<group>/<file>`.
pub fn wanted() -> Vec<String> {
    files().wanted().into_iter().map(str::to_owned).collect()
}

/// Whether a file is still to come; false in a process that does not take the files ([`fonts_from_package`]).
pub fn awaits() -> bool {
    in_use() && files().fonts().any(|(_, _, to_come)| to_come)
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

/// Has this process draw with Inter and the files its host brings, as a page does, and never with the
/// machine's fonts: call it before anything is laid out.
pub fn fonts_from_package() {
    crate::opt_out_of_system_fonts();
    IN_USE.store(true, Ordering::Relaxed);
    *raw_db().write().unwrap_or_else(PoisonError::into_inner) = FontDb::of_kit();
    *files() = Package::new(&FONTS);
    crate::clear_layout_cache();
}

/// The kit's files in a process that takes none from a host: what the tests of the crates that draw
/// text draw it with (feature `testing`), from the kition-resources checkout `KITION_RESOURCES_DIR` names or the
/// one beside the repository. Each with its font; none without a checkout.
#[cfg(any(test, feature = "testing"))]
pub fn checkout() -> &'static [(&'static PackagedFont, &'static [u8])] {
    static FILES: std::sync::OnceLock<Vec<(&'static PackagedFont, &'static [u8])>> = std::sync::OnceLock::new();
    FILES.get_or_init(|| {
        let named = std::env::var_os("KITION_RESOURCES_DIR").filter(|dir| !dir.is_empty()).map(std::path::PathBuf::from);
        let fonts = named.unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../kition-resources").into()).join("fonts");
        FONTS.iter().filter_map(|font| Some((*font, &*std::fs::read(fonts.join(font.file)).ok()?.leak()))).collect()
    })
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
