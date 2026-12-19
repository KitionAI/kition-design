//! Example designs: the documents of `examples/*.kdesign` (written by the wasm binding's
//! `designs` example), built in code by running commands. Everything in them is original and
//! synthetic: the Ridgeline names, people and figures are invented, the pictures are drawn from
//! shapes and the icons are Kition Design's own ([`glyphs`]).
//!
//! Each example is real, editable content: shared colour and text styles, auto layout,
//! components with properties and instances of them, variables with modes, constraints and
//! prototype links. Building one is deterministic: the same document every time.

mod dashboard;
mod design_system;
mod glyphs;
mod icon_set;
mod kit;
mod landing;
mod mobile;
mod slides;
mod social;
mod wireframe;

use kition_design_color::Color;
use kition_design_doc::Document;

use crate::Result;

/// What an example is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Website,
    Kit,
    Media,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::App, Kind::Website, Kind::Kit, Kind::Media];

    pub fn id(self) -> &'static str {
        match self {
            Kind::App => "app",
            Kind::Website => "website",
            Kind::Kit => "kit",
            Kind::Media => "media",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "Apps",
            Kind::Website => "Websites",
            Kind::Kit => "Kits",
            Kind::Media => "Social and slides",
        }
    }
}

/// An example design.
pub struct Example {
    pub id: &'static str,
    pub name: &'static str,
    /// One line about what is in it.
    pub description: &'static str,
    pub kind: Kind,
    /// The size of its frames, as a tag ("390 × 844").
    pub size: &'static str,
    make: fn(&mut kit::Kit) -> Result<()>,
}

pub static EXAMPLES: &[Example] = &[
    Example {
        id: "mobile-app",
        name: "Mobile app",
        description: "Four screens of a trail app with components and a prototype flow",
        kind: Kind::App,
        size: "390 × 844",
        make: mobile::build,
    },
    Example {
        id: "landing-page",
        name: "Landing page",
        description: "A responsive product page: hero, features, figures, a quote and a footer",
        kind: Kind::Website,
        size: "1440 wide",
        make: landing::build,
    },
    Example {
        id: "dashboard",
        name: "Dashboard",
        description: "An analytics screen on a grid: figures, charts drawn from vectors and a table",
        kind: Kind::App,
        size: "1440 × 960",
        make: dashboard::build,
    },
    Example {
        id: "design-system",
        name: "Design system starter",
        description: "Colour and text styles, Light and Dark variables, buttons, inputs and cards",
        kind: Kind::Kit,
        size: "2 pages",
        make: design_system::build,
    },
    Example {
        id: "wireframe-kit",
        name: "Wireframe kit",
        description: "Greyscale components and two example screens to sketch a flow with",
        kind: Kind::Kit,
        size: "390 and 1280 wide",
        make: wireframe::build,
    },
    Example {
        id: "social-posts",
        name: "Social post sizes",
        description: "One announcement in five common sizes: square, portrait, story, link and banner",
        kind: Kind::Media,
        size: "5 sizes",
        make: social::build,
    },
    Example {
        id: "slides",
        name: "Presentation slides",
        description: "A title, an agenda, a big figure, a chart and a closing slide",
        kind: Kind::Media,
        size: "1920 × 1080",
        make: slides::build,
    },
    Example {
        id: "icon-set",
        name: "Icon set starter",
        description: "Icon components on a 24 px grid with keylines and a size preview",
        kind: Kind::Kit,
        size: "24 × 24",
        make: icon_set::build,
    },
];

pub fn find(id: &str) -> Option<&'static Example> {
    EXAMPLES.iter().find(|t| t.id == id)
}

impl Example {
    /// A new document made from the example, its pages on `background`.
    pub fn build(&self, background: Color) -> Result<Document> {
        let mut kit = kit::Kit::new(self.name);
        (self.make)(&mut kit)?;
        kit.finish(background)
    }
}
