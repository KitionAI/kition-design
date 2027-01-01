//! `kition-design-check`: `design_check`, what is wrong with a design, so an agent can check its own work and a
//! host can show it. It tells what is technically wrong; whether a design looks good is for who looks at it.
//!
//! | Code | Severity | What |
//! | --- | --- | --- |
//! | `design.text-overflow` | error | Words go over the edge of their box, or are cut off by the frame they are in |
//! | `design.covered-text` | error | Another layer lies on words |
//! | `design.unscannable-code` | error | A QR code is too small, too pale, or covered |
//! | `design.missing-image` | error | The file of a picture is not there, or cannot be read |
//! | `design.placeholder-text` | error | Words that were to be replaced are still there |
//! | `design.missing-from-size` | warning | A layer of the page this one is another size of is not on it |
//! | `design.low-contrast` | warning | Words are hard to tell from what is behind them |
//! | `design.text-too-small` | warning | Words are smaller than 12 pixels on a phone |
//! | `design.low-resolution` | warning | A picture is drawn much larger than it is |
//! | `design.outside-page` | warning | Words go over the edge of the page, or a layer lies beside it |
//! | `design.overlap-text` | warning | Words lie on other words |
//! | `design.missing-font` | warning | A font is not there, or no font has a character |
//! | `design.weak-heading` | info | The largest words are hardly larger than the others |
//! | `design.near-alignment` | info | Two layers are nearly in line |
//! | `design.near-edge` | info | Words are very close to the edge of the page |
//! | `design.empty-area` | info | An area or one side is empty, or a band stops short on another size |
//! | `design.too-many-fonts` | info | More than three fonts |
//! | `design.too-many-colors` | info | More than eight colors on a page |
//! | `design.off-brand-color` | info | A color that is not one of the brand's |
//! | `design.uneven-spacing` | info | The room between layers below or beside each other is nearly the same, not quite |
//! | `design.detached-from-source` | info | A layer of another size has words or a look of its own, which no longer follow |
//!
//! A layer that names a code in its `ignoredChecks` is not told of it, but for words of its own on another size: those are
//! always told.

mod bands;
mod design;
mod review;
mod seen;
mod words;

pub use review::needs_review;

use kition_design_kdm::{DesignModel, types};
use kition_design_model::params::named;
use kition_design_scene::sheet;
use kition_kit::diagnostics::{Diagnostic, Fix, Severity, Target};
use kition_kit::kdm::ObjectId;
use kition_kit::session::BlobSource;
use serde_json::Value;

/// The most diagnostics of one code for a page.
pub const MOST_EACH: usize = 5;

/// What was found on one page, or in the whole design.
pub(crate) struct Found {
    page: Option<ObjectId>,
    all: Vec<Diagnostic>,
}

impl Found {
    fn target(&self, layer: Option<&ObjectId>) -> Target {
        let id = layer.map(|id| named(types::LAYER, id)).or_else(|| self.page.as_ref().map(|id| named(types::PAGE, id)));
        Target { object_id: id.map(Into::into), ..Target::default() }
    }

    /// Something about a layer, unless that layer says it is meant to be so.
    pub(crate) fn layer(&mut self, code: &str, severity: Severity, layer: &kition_design_kdm::Layer, message: String) -> Option<&mut Diagnostic> {
        if layer.ignored.contains(&format!("design.{code}")) {
            return None;
        }
        self.always(code, severity, layer, message)
    }

    /// Something about a layer, whatever that says.
    pub(crate) fn always(&mut self, code: &str, severity: Severity, layer: &kition_design_kdm::Layer, message: String) -> Option<&mut Diagnostic> {
        self.all.push(Diagnostic::new(format!("design.{code}"), severity, message).on(self.target(Some(&layer.id))));
        self.all.last_mut()
    }

    /// Something about the page, or about the whole design.
    pub(crate) fn whole(&mut self, code: &str, severity: Severity, message: String) {
        self.all.push(Diagnostic::new(format!("design.{code}"), severity, message).on(self.target(None)));
    }

    /// At most [`MOST_EACH`] of a code; the last one says how many more there are.
    fn short(self) -> Vec<Diagnostic> {
        let mut told: Vec<(Diagnostic, usize)> = Vec::new();
        for one in self.all {
            let same = told.iter().filter(|(held, _)| held.code == one.code).count();
            if same < MOST_EACH {
                told.push((one, 0));
            } else if let Some((_, more)) = told.iter_mut().rev().find(|(held, _)| held.code == one.code) {
                *more += 1;
            }
        }
        let with_count = |(mut one, more): (Diagnostic, usize)| {
            if more > 0 {
                one.message.push_str(&format!(" There are {more} more like it on this page."));
            }
            one
        };
        told.into_iter().map(with_count).collect()
    }
}

/// What would fix a diagnostic without changing what the design is meant to be.
pub(crate) fn fix(found: Option<&mut Diagnostic>, command: &str, params: Value) {
    if let Some(found) = found {
        found.fix = Some(Fix { command: command.to_owned(), params: Some(params) });
    }
}

/// How a message calls a layer: its name in quotes.
pub(crate) fn called(layer: &kition_design_kdm::Layer) -> String {
    let short: String = layer.name.chars().take(40).collect();
    format!("{short:?}")
}

/// What is wrong with the design, errors first. `blobs` has the files of its pictures.
pub fn check(model: &DesignModel, blobs: &dyn BlobSource) -> Vec<Diagnostic> {
    let mut all = Vec::new();
    for page in &model.pages {
        let sheet = sheet(page);
        let seen = seen::Seen::of(&sheet);
        let mut found = Found { page: Some(page.id.clone()), all: Vec::new() };
        words::check(&seen, blobs, &mut found);
        design::check(model, &seen, blobs, &mut found);
        bands::check(model, &seen, &mut found);
        all.extend(found.short());
    }
    let mut found = Found { page: None, all: Vec::new() };
    design::fonts(model, &mut found);
    all.extend(found.short());
    // Stable: within a severity, page by page.
    let rank = |severity: Severity| match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        _ => 2,
    };
    all.sort_by_key(|one| rank(one.severity));
    all
}
