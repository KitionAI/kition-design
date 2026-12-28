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
        let (width, height) = self.pixel_size(scale);
        let pixels = self.pixels(0.0, 0.0, scale, width, height)?;
        // Premultiplied over white.
        let on_white = |color: u8, alpha: u8| color.saturating_add(255 - alpha);
        let rgb: Vec<u8> =
            pixels.pixels().iter().flat_map(|pixel| [pixel.red(), pixel.green(), pixel.blue()].map(|color| on_white(color, pixel.alpha()))).collect();
        let mut file = Vec::new();
        JpegEncoder::new_with_quality(&mut file, quality.clamp(1, 100))
            .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
            .map_err(|error| format!("the picture was not written: {error}"))?;
        Ok(file)
    }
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
