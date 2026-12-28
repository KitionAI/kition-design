//! A page as pixels: its SVG drawn by resvg. Words are outlines in it, so no font is needed here.

use kition_kit::session::BlobSource;
use resvg::{tiny_skia, usvg};

use crate::place::Sheet;
use crate::svg::{Options, Pictures, page_svg};

/// The most pixels a picture has.
pub const MOST_PIXELS: f64 = 100_000_000.0;

/// A page ready to be drawn at any size.
pub struct Drawing {
    tree: usvg::Tree,
    pub width: f64,
    pub height: f64,
}

impl Drawing {
    /// `background`: what is behind the layers is drawn too.
    pub fn of(sheet: &Sheet<'_>, blobs: &dyn BlobSource, background: bool) -> Result<Self, String> {
        let svg = page_svg(sheet, &Options { pictures: Pictures::Inline, blobs, marks: false, background });
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).map_err(|error| format!("the page was not drawn: {error}"))?;
        Ok(Self { tree, width: sheet.page.size.width, height: sheet.page.size.height })
    }

    fn pixels(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<tiny_skia::Pixmap, String> {
        let most = f64::from(width) * f64::from(height) > MOST_PIXELS;
        let mut pixels = tiny_skia::Pixmap::new(width.max(1), height.max(1)).filter(|_| !most).ok_or("the picture is too large")?;
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let [x, y] = [x, y].map(|at| if at.is_finite() { at } else { 0.0 });
        let turn = tiny_skia::Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, (-x * scale) as f32, (-y * scale) as f32);
        resvg::render(&self.tree, turn, &mut pixels.as_mut());
        Ok(pixels)
    }

    /// The page from (`x`, `y`) at `scale` pixels to a point: `width` × `height` pixels of RGBA, not premultiplied.
    pub fn rgba(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let pixels = self.pixels(x, y, scale, width, height)?;
        let straight = pixels.pixels().iter().map(|pixel| pixel.demultiply());
        Ok(straight.flat_map(|color| [color.red(), color.green(), color.blue(), color.alpha()]).collect())
    }

    /// The whole page as a PNG file, `scale` pixels to a point.
    pub fn png(&self, scale: f64) -> Result<Vec<u8>, String> {
        let side = |side: f64| (side * scale).round().clamp(1.0, 65_535.0) as u32;
        let pixels = self.pixels(0.0, 0.0, scale, side(self.width), side(self.height))?;
        pixels.encode_png().map_err(|error| format!("the picture was not written: {error}"))
    }
}
