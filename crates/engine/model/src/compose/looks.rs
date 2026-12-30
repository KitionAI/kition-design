//! Looks: five colors that go together and the letters for them (`data/looks.json`). A look becomes the brand of
//! the design.

use std::sync::LazyLock;

use kition_design_kdm::DesignModel;
use kition_kit::kdm::ObjectId;
use serde_json::Value;

use super::color::Rgb;
use super::letters::is_wide;
use super::{data, name_in, text_of};

/// What a color is for: behind everything, for words, to carry the design, for small things, for quiet areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Paper,
    Ink,
    Main,
    Accent,
    Soft,
}

pub const PAINTS: [Paint; 5] = [Paint::Paper, Paint::Ink, Paint::Main, Paint::Accent, Paint::Soft];

impl Paint {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Ink => "ink",
            Self::Main => "main",
            Self::Accent => "accent",
            Self::Soft => "soft",
        }
    }

    /// What the brand color of a look is called in a design. It is found again by it, in either language.
    pub fn name(self, language: &str) -> &'static str {
        name_in("paints", language, self.word())
    }
}

/// Something for each paint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paints<T> {
    pub paper: T,
    pub ink: T,
    pub main: T,
    pub accent: T,
    pub soft: T,
}

pub type Colors = Paints<Rgb>;

impl<T> Paints<T> {
    pub fn each(mut of: impl FnMut(Paint) -> Option<T>) -> Option<Self> {
        Some(Self { paper: of(Paint::Paper)?, ink: of(Paint::Ink)?, main: of(Paint::Main)?, accent: of(Paint::Accent)?, soft: of(Paint::Soft)? })
    }

    pub const fn of(&self, paint: Paint) -> &T {
        match paint {
            Paint::Paper => &self.paper,
            Paint::Ink => &self.ink,
            Paint::Main => &self.main,
            Paint::Accent => &self.accent,
            Paint::Soft => &self.soft,
        }
    }

    pub fn all(&self) -> [&T; 5] {
        PAINTS.map(|paint| self.of(paint))
    }
}

impl Colors {
    /// How well two of them are read on each other.
    pub fn contrast(&self, one: Paint, other: Paint) -> f64 {
        self.of(one).contrast(*self.of(other))
    }

    /// Made to be read: words on the paper, and the paper's or the ink's color on the main one.
    #[must_use]
    pub fn sound(self) -> Self {
        let ink = self.ink.readable(self.paper, 7.0);
        let main = if self.main.contrast(self.paper).max(self.main.contrast(ink)) >= 4.5 { self.main } else { self.main.readable(self.paper, 4.5) };
        Self { ink, main, ..self }
    }

    /// The same for a design that has `before`: what was read there is read with these too, so nothing has to be
    /// arranged again.
    #[must_use]
    pub fn wearing(self, before: &Self) -> Self {
        let mut now = self.sound();
        for paint in [Paint::Main, Paint::Accent, Paint::Soft] {
            let mut color = *now.of(paint);
            if paint != Paint::Soft && before.contrast(paint, Paint::Paper) >= 4.5 {
                color = color.readable(now.paper, 4.5);
            }
            let over = if before.contrast(Paint::Paper, paint) >= before.contrast(Paint::Ink, paint) { now.paper } else { now.ink };
            color = color.readable(over, 4.5);
            match paint {
                Paint::Main => now.main = color,
                Paint::Accent => now.accent = color,
                _ => now.soft = color,
            }
        }
        now
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub family: &'static str,
    pub weight: u16,
}

/// The letters of titles and those of the rest, each for Latin and for Chinese.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faces {
    display: [Face; 2],
    text: [Face; 2],
}

impl Faces {
    pub fn display(&self, text: &str) -> Face {
        let [latin, wide] = self.display;
        if is_wide(text) { wide } else { latin }
    }

    pub fn text(&self, text: &str) -> Face {
        let [latin, wide] = self.text;
        if is_wide(text) { wide } else { latin }
    }

    /// Whether titles are set in these letters.
    fn titles(&self, family: &str, weight: u16) -> bool {
        self.display.iter().any(|face| face.family == family && face.weight == weight)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub id: &'static str,
    pub about: &'static str,
    pub colors: Colors,
    pub faces: Faces,
}

fn face(held: Option<&'static Value>) -> Option<Face> {
    let held = held?;
    let weight = held.get("fontWeight").and_then(Value::as_u64).and_then(|weight| u16::try_from(weight).ok())?;
    Some(Face { family: text_of(held, "fontFamily")?, weight })
}

pub static LOOKS: LazyLock<Vec<Look>> = LazyLock::new(|| {
    let read = |held: &'static Value| {
        let faces = held.get("faces")?;
        let pair = |of: &str| Some([face(faces.get(of)?.get("latin"))?, face(faces.get(of)?.get("wide"))?]);
        Some(Look {
            id: text_of(held, "id")?,
            about: text_of(held, "about")?,
            colors: Colors::each(|paint| held.get("colors").and_then(|colors| text_of(colors, paint.word())).and_then(Rgb::parse))?,
            faces: Faces { display: pair("display")?, text: pair("text")? },
        })
    };
    data("looks").iter().filter_map(read).collect()
});

/// The brand colors of a design that has a look already; none when it lacks one of them.
pub fn paints_of(model: &DesignModel) -> Option<Paints<ObjectId>> {
    Paints::each(|paint| {
        let names = ["en", "zh"].map(|language| paint.name(language));
        model.swatches.iter().find(|swatch| names.contains(&swatch.name.as_str())).map(|swatch| swatch.id.clone())
    })
}

/// The colors of a design by its brand colors.
pub fn colors_of(model: &DesignModel, paints: &Paints<ObjectId>) -> Colors {
    let color = |id: &ObjectId| model.swatches.iter().find(|swatch| swatch.id == *id).map(|swatch| Rgb::of(&swatch.color)).unwrap_or_default();
    Paints {
        paper: color(&paints.paper),
        ink: color(&paints.ink),
        main: color(&paints.main),
        accent: color(&paints.accent),
        soft: color(&paints.soft),
    }
}

/// The look a design has: that of its colors, else one with the letters of its largest words, else the first.
pub fn look_now(colors: Option<Colors>, largest: Option<(&str, u16)>) -> Option<Look> {
    let by_colors = LOOKS.iter().find(|look| Some(&look.colors) == colors.as_ref());
    let by_letters = || largest.and_then(|(family, weight)| LOOKS.iter().find(|look| look.faces.titles(family, weight)));
    let look = by_colors.or_else(by_letters).or_else(|| LOOKS.first())?.clone();
    Some(match colors {
        Some(colors) => Look { colors, ..look },
        None => look,
    })
}
