//! What a design looks like. [`place`] says where every layer lies, [`svg`] draws it, and [`raster`] makes
//! pixels of that, as [`export`] makes files: the editor, a preview and an exported file are all drawn from the same SVG.

pub mod export;
pub mod paint;
pub mod picture;
pub mod place;
pub mod raster;
pub mod svg;

pub use picture::Picture;
pub use place::{Placed, Sheet, Spot, sheet, sheets};
pub use raster::Drawing;
pub use svg::{Behind, Letters, Options, Pictures, layer_svg, page_svg};
