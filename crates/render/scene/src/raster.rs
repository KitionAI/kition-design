//! A page as pixels: its SVG drawn by resvg. Words are outlines in it, so no font is needed here.

use kition_design_kdm::Size;
use kition_kit::session::BlobSource;
use resvg::{tiny_skia, usvg};

use crate::place::Sheet;
use crate::svg::{Behind, Letters, Options, Pictures, page_svg, reach};

/// The most pixels a picture has.
pub const MOST_PIXELS: f64 = 100_000_000.0;
/// The most pixels a JPEG has on a side; a PNG that is larger is opened by few programs.
const MOST_SIDE: f64 = 65_535.0;
/// The most pixels drawn around a picture and cut off again, on each side.
const MOST_AROUND: f64 = 2_000.0;

/// A page, or layers of one, ready to be drawn at any size.
pub struct Drawing {
    pub(crate) tree: usvg::Tree,
    /// In points.
    pub size: Size,
    /// How far outside a part of the page something may lie that is seen in it: a shadow, for one.
    reach: f64,
}

impl Drawing {
    pub fn of(sheet: &Sheet<'_>, blobs: &dyn BlobSource, behind: Behind<'_>) -> Result<Self, String> {
        let svg = page_svg(sheet, &Options { pictures: Pictures::Inline, blobs, marks: false, behind, letters: Letters::Outlines, hole: false });
        Self::read(&svg, sheet.page.size).map(|drawing| drawing.with_effects(sheet))
    }

    /// The page without the words of its texts: what they are read against.
    pub fn without_words(sheet: &Sheet<'_>, blobs: &dyn BlobSource) -> Result<Self, String> {
        let options = Options { pictures: Pictures::Inline, blobs, marks: false, behind: Behind::Page, letters: Letters::None, hole: false };
        Self::read(&page_svg(sheet, &options), sheet.page.size).map(|drawing| drawing.with_effects(sheet))
    }

    fn with_effects(self, sheet: &Sheet<'_>) -> Self {
        Self { reach: sheet.every().iter().map(|(placed, _)| reach(placed.layer)).fold(0.0, f64::max), ..self }
    }

    /// An SVG document of this kit, `size` points large.
    pub fn read(svg: &str, size: Size) -> Result<Self, String> {
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).map_err(|error| format!("the page was not drawn: {error}"))?;
        Ok(Self { tree, size, reach: 0.0 })
    }

    /// Whether a picture file can be drawn: one that cannot is left out of a page without a word.
    pub fn draws(bytes: &[u8], mime: &str) -> bool {
        use base64::Engine as _;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="4" height="4"><image width="4" height="4" preserveAspectRatio="none" xlink:href="data:{mime};base64,{data}"/></svg>"#
        );
        // A picture that is clear all over cannot be told from none, so its data is looked at instead.
        let Ok(drawing) = Self::read(&svg, Size { width: 4.0, height: 4.0 }) else { return false };
        fn has_image(group: &usvg::Group) -> bool {
            group.children().iter().any(|node| match node {
                usvg::Node::Image(_) => true,
                usvg::Node::Group(group) => has_image(group),
                _ => false,
            })
        }
        has_image(drawing.tree.root())
            && (mime != "image/jpeg" || drawing.rgba(0.0, 0.0, 1.0, 4, 4).is_ok_and(|pixels| pixels.iter().any(|part| *part != 0)))
    }

    pub(crate) fn pixels(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<tiny_skia::Pixmap, String> {
        let (width, height) = (width.max(1), height.max(1));
        let most = f64::from(width) * f64::from(height) > MOST_PIXELS;
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        // An effect is made of what is in the picture alone, so what is around it is drawn too.
        let around = (self.reach * scale).ceil().clamp(0.0, MOST_AROUND) as u32;
        let with_around = |side: u32| side.saturating_add(around.saturating_mul(2));
        let mut pixels = (!most)
            .then_some((with_around(width), with_around(height)))
            .and_then(|(width, height)| tiny_skia::Pixmap::new(width, height))
            .ok_or("the picture is too large: give a smaller `scale`")?;
        let [x, y] = [x, y].map(|at| if at.is_finite() { at } else { 0.0 });
        let [left, top] = [x, y].map(|at| (f64::from(around) - at * scale) as f32);
        let turn = tiny_skia::Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, left, top);
        resvg::render(&self.tree, turn, &mut pixels.as_mut());
        if around == 0 {
            return Ok(pixels);
        }
        let part = tiny_skia::IntRect::from_xywh(around as i32, around as i32, width, height);
        part.and_then(|part| pixels.clone_rect(part)).ok_or_else(|| "the picture was not cut".to_owned())
    }

    /// The page from (`x`, `y`) at `scale` pixels to a point: `width` × `height` pixels of RGBA, not premultiplied.
    pub fn rgba(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let pixels = self.pixels(x, y, scale, width, height)?;
        let straight = pixels.pixels().iter().map(|pixel| pixel.demultiply());
        Ok(straight.flat_map(|color| [color.red(), color.green(), color.blue(), color.alpha()]).collect())
    }

    /// The part of the page from (`x`, `y`) as a PNG file of `width` × `height` pixels.
    pub fn png_of(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<Vec<u8>, String> {
        self.pixels(x, y, scale, width, height)?.encode_png().map_err(|error| format!("the picture was not written: {error}"))
    }

    /// How many pixels it has at `scale`; refused when that is more than a picture has on a side.
    pub fn pixel_size(&self, scale: f64) -> Result<(u32, u32), String> {
        let [width, height] = [self.size.width, self.size.height].map(|side| (side * scale).round().max(1.0));
        if width.max(height) > MOST_SIDE {
            return Err(format!("the picture would be {width} × {height} pixels, and {MOST_SIDE} is the most on a side: give a smaller `scale`"));
        }
        Ok((width as u32, height as u32))
    }

    /// The whole page as a PNG file, `scale` pixels to a point.
    pub fn png(&self, scale: f64) -> Result<Vec<u8>, String> {
        let (width, height) = self.pixel_size(scale)?;
        self.png_of(0.0, 0.0, scale, width, height)
    }
}
