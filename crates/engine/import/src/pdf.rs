//! A PDF, and a file of Illustrator that has one in it: each page as a picture on a page of its size. A length of
//! the design is a point, as in a PDF, so an A4 page is as large as one and is exported as one.

use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{RenderCache, RenderSettings};
use kition_design_kdm::{Kind, Point, Size};
use kition_design_model::brought::{Brought, NewLayer, NewPage};
use kition_design_scene::export::{jpeg_of, png_of};

/// How many pixels the longer side of a page has at least, how many a point has at least, and the most of a side.
const LONG: f32 = 2_400.0;
const FINE: f32 = 2.0;
const MOST_SIDE: f32 = 4_096.0;
/// The most pages one call reads: each is a picture of its own.
const MOST_PAGES: usize = 100;
/// A page that takes more than this as a PNG is a photo, and is kept as a JPEG.
const MOST_PNG: usize = 3 << 20;

/// Reads the pages of a PDF that `pages` names, by their place from 0.
///
/// # Errors
///
/// When it cannot be read, is locked, or `pages` refuses.
pub fn read(name: &str, bytes: &[u8], pages: &dyn Fn(usize) -> Result<Vec<usize>, String>) -> Result<Brought, String> {
    let refused = "unsupported-format: the PDF cannot be read: it is damaged or locked with a password";
    let pdf = Pdf::new(Arc::new(bytes.to_vec())).map_err(|_| refused)?;
    let all = pdf.pages();
    if all.is_empty() {
        return Err(refused.to_owned());
    }
    let wanted = pages(all.len())?;
    if wanted.len() > MOST_PAGES {
        return Err(format!("invalid-params: the file has {} pages, and {MOST_PAGES} is the most at once: name some with `pages`", all.len()));
    }
    let cache = RenderCache::new();
    let mut brought = Brought::default();
    for at in &wanted {
        let page = all.get(*at).ok_or(refused)?;
        let (width, height) = page.render_dimensions();
        let long = width.max(height);
        if !(long.is_finite() && width.min(height) > 0.0) {
            return Err(refused.to_owned());
        }
        let scale = (LONG / long).max(FINE).min(MOST_SIDE / long);
        let side = |side: f32| (side * scale).round().clamp(1.0, MOST_SIDE) as u16;
        let settings = RenderSettings { x_scale: scale, y_scale: scale, width: Some(side(width)), height: Some(side(height)), bg_color: WHITE };
        let drawn = hayro::render(page, &cache, &InterpreterSettings::default(), &settings);
        // It lies on white, so no pixel is seen through.
        let (across, down) = (u32::from(drawn.width()), u32::from(drawn.height()));
        let png = png_of(drawn.data_as_u8_slice(), across, down)?;
        let picture = if png.len() > MOST_PNG { jpeg_of(drawn.data_as_u8_slice(), across, down, 92)? } else { png };
        let size = Size { width: f64::from(width), height: f64::from(height) };
        let title = if all.len() > 1 { format!("{name} {}", at + 1) } else { name.to_owned() };
        let layer = NewLayer { picture: Some(picture), is_drawn: true, ..NewLayer::new(Kind::Image, &title, Point::default(), size) };
        brought.pages.push(NewPage { name: title, size, fill: None, layers: vec![layer] });
    }
    Ok(brought)
}
