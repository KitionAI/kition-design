//! Files made of a page: JPEG, and PDF, whose shapes and words stay outlines. PNG is [`Drawing::png`], SVG is
//! [`crate::svg`] itself.

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder as _};
use krilla::geom::Size;
use krilla::page::PageSettings;
use krilla_svg::{SurfaceExt as _, SvgSettings};

use crate::raster::Drawing;

impl Drawing {
    /// The whole page as a JPEG file, `scale` pixels to a point, on white where nothing covers it: JPEG has
    /// nothing see-through. `quality` is 1 to 100.
    pub fn jpeg(&self, scale: f64, quality: u8) -> Result<Vec<u8>, String> {
        let (width, height) = self.pixel_size(scale)?;
        let pixels = self.pixels(0.0, 0.0, scale, width, height)?;
        // Premultiplied over white.
        let on_white = |color: u8, alpha: u8| color.saturating_add(255 - alpha);
        let rgb: Vec<u8> =
            pixels.pixels().iter().flat_map(|pixel| [pixel.red(), pixel.green(), pixel.blue()].map(|color| on_white(color, pixel.alpha()))).collect();
        written(&rgb, width, height, quality)
    }
}

fn written(rgb: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, quality.clamp(1, 100))
        .write_image(rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(|error| format!("the picture was not written: {error}"))?;
    Ok(file)
}

/// Pixels of RGBA that cover fully, as a JPEG file.
pub fn jpeg_of(rgba: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    let rgb: Vec<u8> = rgba.chunks(4).flat_map(|pixel| pixel.iter().take(3).copied()).collect();
    written(&rgb, width, height, quality)
}

/// Pixels of RGBA, premultiplied, as a PNG file.
pub fn png_of(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let size = resvg::tiny_skia::IntSize::from_wh(width, height);
    let pixels = size.and_then(|size| resvg::tiny_skia::Pixmap::from_vec(rgba.to_vec(), size)).ok_or("the picture has no pixels")?;
    pixels.encode_png().map_err(|error| format!("the picture was not written: {error}"))
}

/// One PDF with a page for each drawing, a point of it a point of the PDF.
pub fn pdf(drawings: &[Drawing]) -> Result<Vec<u8>, String> {
    let mut document = krilla::Document::new();
    for drawing in drawings {
        let size = Size::from_wh(drawing.size.width as f32, drawing.size.height as f32).ok_or("the page is too small for a PDF")?;
        let mut page = document.start_page_with(PageSettings::new(size));
        let mut surface = page.surface();
        surface.draw_svg(&drawing.tree, size, SvgSettings::default()).ok_or("the page was not drawn into the PDF")?;
        surface.finish();
        page.finish();
    }
    document.finish().map_err(|error| format!("the PDF was not written: {error:?}"))
}
