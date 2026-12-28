//! What a picture file says of itself: its kind, its size and which way up it is.

use kition_visual_kdm::Size;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub mime: &'static str,
    /// As it is stored, in pixels.
    pub width: u32,
    pub height: u32,
    /// The EXIF orientation, 1 to 8: how the stored picture is turned to be seen.
    pub orientation: u8,
}

fn number(bytes: &[u8], at: usize, length: usize, little: bool) -> Option<u32> {
    let part = bytes.get(at..at.checked_add(length)?)?;
    let add = |sum: u32, byte: &u8| (sum << 8) | u32::from(*byte);
    Some(if little { part.iter().rev().fold(0, add) } else { part.iter().fold(0, add) })
}

impl Picture {
    /// PNG, JPEG, WebP and GIF; none for anything else, or for one that is damaged.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let picture = |mime, width, height| Some(Self { mime, width, height, orientation: 1 });
        let picture = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            picture("image/png", number(bytes, 16, 4, false)?, number(bytes, 20, 4, false)?)
        } else if bytes.starts_with(b"GIF8") {
            picture("image/gif", number(bytes, 6, 2, true)?, number(bytes, 8, 2, true)?)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            webp(bytes)
        } else if bytes.starts_with(b"\xff\xd8") {
            jpeg(bytes)
        } else {
            None
        };
        picture.filter(|picture| picture.width > 0 && picture.height > 0)
    }

    /// Its size as it is seen.
    pub fn size(&self) -> Size {
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        if self.orientation >= 5 { Size { width: height, height: width } } else { Size { width, height } }
    }

    /// The SVG transform that turns the stored picture as it is seen, in pixels.
    pub fn upright(&self) -> Option<String> {
        let (w, h) = (self.width, self.height);
        Some(match self.orientation {
            2 => format!("matrix(-1 0 0 1 {w} 0)"),
            3 => format!("matrix(-1 0 0 -1 {w} {h})"),
            4 => format!("matrix(1 0 0 -1 0 {h})"),
            5 => "matrix(0 1 1 0 0 0)".to_owned(),
            6 => format!("matrix(0 1 -1 0 {h} 0)"),
            7 => format!("matrix(0 -1 -1 0 {h} {w})"),
            8 => format!("matrix(0 -1 1 0 0 {w})"),
            _ => return None,
        })
    }
}

fn webp(bytes: &[u8]) -> Option<Picture> {
    let (width, height) = match bytes.get(12..16)? {
        b"VP8X" => (number(bytes, 24, 3, true)? + 1, number(bytes, 27, 3, true)? + 1),
        b"VP8L" => {
            let bits = number(bytes, 21, 4, true)?;
            ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1)
        }
        b"VP8 " => (number(bytes, 26, 2, true)? & 0x3FFF, number(bytes, 28, 2, true)? & 0x3FFF),
        _ => return None,
    };
    Some(Picture { mime: "image/webp", width, height, orientation: 1 })
}

fn jpeg(bytes: &[u8]) -> Option<Picture> {
    let (mut at, mut orientation) = (2, 1);
    loop {
        while bytes.get(at) == Some(&0xFF) && bytes.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        let marker = *bytes.get(at + 1).filter(|_| bytes.get(at) == Some(&0xFF))?;
        if matches!(marker, 0x01 | 0xD0..=0xD8) {
            at += 2;
            continue;
        }
        let length = number(bytes, at + 2, 2, false)? as usize;
        let part = bytes.get(at + 4..at + 2 + length)?;
        match marker {
            0xE1 if part.starts_with(b"Exif\0\0") => orientation = exif(part.get(6..)?).unwrap_or(1),
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                return Some(Picture { mime: "image/jpeg", width: number(part, 3, 2, false)?, height: number(part, 1, 2, false)?, orientation });
            }
            0xD9 | 0xDA => return None,
            _ => {}
        }
        at += 2 + length;
    }
}

fn exif(tiff: &[u8]) -> Option<u8> {
    let little = tiff.starts_with(b"II");
    let directory = number(tiff, 4, 4, little)? as usize;
    let count = number(tiff, directory, 2, little)? as usize;
    let entry = (0..count).map(|entry| directory + 2 + entry * 12).find(|at| number(tiff, *at, 2, little) == Some(0x0112))?;
    u8::try_from(number(tiff, entry + 8, 2, little)?).ok().filter(|orientation| (1..=8).contains(orientation))
}
