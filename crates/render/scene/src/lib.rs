//! What a design looks like. [`place`] says where every layer lies, [`svg`] draws it, and [`raster`] makes
//! pixels of that: the editor, a preview and an exported file are all drawn from the same SVG.

pub mod paint;
pub mod picture;
pub mod place;
pub mod raster;
pub mod svg;

pub use picture::Picture;
pub use place::{Placed, Sheet, Spot, sheet, sheets};
pub use raster::Drawing;
pub use svg::{Options, Pictures, layer_svg, page_svg};
