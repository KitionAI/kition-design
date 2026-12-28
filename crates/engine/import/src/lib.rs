//! `kition-design-import`: the files `file.import` reads, as layers of a design, and the SVG files that are opened
//! themselves and saved as what they were ([`native`]).
//!
//! - [`svg`]: shapes, words and pictures, each a layer. What the kit has nothing like (a mask, a filter, a
//!   pattern) comes as a picture of what it looks like, in its place.
//! - [`pdf`]: each page a picture on a page of its size; also what Illustrator saves with a PDF in it.
//! - A picture file: a page as large as the picture.
//!
//! A file never names another file that is then read: what it does not hold itself is counted as missing.

use std::borrow::Cow;

use kition_design_kdm::{Kind, Point, Size};
use kition_design_model::brought::{Brought, NewLayer, NewPage};
use kition_design_scene::Picture;

pub mod native;
pub mod pdf;
pub mod svg;

mod css;
mod outline;
mod paint;
mod words;

/// The files that are read.
pub const FILES: &[&str] = &["svg", "pdf", "ai", "png", "jpg", "jpeg", "webp", "gif"];

/// The most bytes of a file: those of a picture may be more.
pub const MOST_BYTES: u64 = 100 << 20;
/// The most of an SVG, which is text and is read as a whole several times as large.
const MOST_SVG: usize = 64 << 20;

/// What the first bytes say a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Svg,
    Pdf,
    Picture,
}

fn of(bytes: &[u8]) -> Result<Of, String> {
    let start = bytes.get(..bytes.len().min(1024)).unwrap_or_default();
    let has = |mark: &[u8]| start.windows(mark.len()).any(|part| part == mark);
    if Picture::read(bytes).is_some() {
        return Ok(Of::Picture);
    }
    if has(b"%PDF-") {
        return Ok(Of::Pdf);
    }
    let instead = if has(b"%!PS") {
        "is PostScript (EPS, or an AI file saved without its PDF): save it as PDF or SVG"
    } else if start.starts_with(b"8BPS") {
        "is a Photoshop document: save it as PNG or PDF"
    } else if start.starts_with(&[0x1F, 0x8B]) {
        "is packed, such as an SVGZ: unpack it first"
    } else if start.starts_with(b"PK\x03\x04") {
        "is an Office or another packed document: save it as PDF"
    } else {
        let text = start.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(start);
        let first = text.iter().find(|byte| !byte.is_ascii_whitespace());
        if first == Some(&b'<') {
            return Ok(Of::Svg);
        }
        "is none this kit reads: SVG, PDF, AI with a PDF in it, PNG, JPEG, WebP or GIF"
    };
    Err(format!("unsupported-format: the file {instead}"))
}

/// Reads a file called `name`. `pages` answers which of so many pages are wanted, by their place from 0.
///
/// # Errors
///
/// When the file is of no kind that is read (`unsupported-format`), is damaged, or `pages` refuses.
pub fn read(name: &str, bytes: &[u8], pages: &dyn Fn(usize) -> Result<Vec<usize>, String>) -> Result<Brought, String> {
    match of(bytes)? {
        Of::Svg => {
            pages(1)?;
            svg::read(name, &svg_text(bytes)?)
        }
        Of::Pdf => pdf::read(name, bytes, pages),
        Of::Picture => {
            pages(1)?;
            let picture = Picture::read(bytes).ok_or("unsupported-format: the picture is damaged")?;
            let size = picture.size();
            let layer = NewLayer { picture: Some(bytes.to_vec()), ..NewLayer::new(Kind::Image, name, Point::default(), size) };
            Ok(Brought { pages: vec![NewPage { name: name.to_owned(), size, fill: None, layers: vec![layer] }], missing_images: 0 })
        }
    }
}

fn text_of(bytes: &[u8]) -> Result<&str, String> {
    if bytes.len() > MOST_SVG {
        return Err(format!("invalid-params: the SVG has {} MB, and {} MB is the most", bytes.len() >> 20, MOST_SVG >> 20));
    }
    std::str::from_utf8(bytes).map_err(|_| "unsupported-format: the SVG is not UTF-8: save it again".to_owned())
}

fn svg_text(bytes: &[u8]) -> Result<Cow<'_, str>, String> {
    Ok(css::plain(text_of(bytes)?.trim_start_matches('\u{FEFF}')))
}

/// Has the kit's fonts read that the words of a file need, before it is imported: which of them stay words, and
/// how wide they are, depends on it. Answers the families the file names.
pub fn want_fonts(bytes: &[u8]) -> Vec<String> {
    match (of(bytes), svg_text(bytes)) {
        (Ok(Of::Svg), Ok(text)) => words::want(&text),
        _ => Vec::new(),
    }
}

/// A box, as the size and the place of a layer.
fn boxed(left: f64, top: f64, width: f64, height: f64) -> (Point, Size) {
    (Point { x: left, y: top }, Size { width, height })
}
