//! Images in a `.kdesign` are references to the host's assets (the kit asset standard, K3): the
//! file holds no image bytes, and an image comes back by its hash and size.

use std::io::Read;

use kition_design_doc::color::{ImageScaleMode, Paint};
use kition_design_doc::{Document, NodeKind};

use crate::{add_image, load_bytes, save_bytes};

fn png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(5, 3, image::Rgba([10, 200, 30, 255]));
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn with_image() -> (Document, String) {
    let mut d = Document::new("Assets");
    let p = d.first_page().unwrap();
    let r = d.create(p, NodeKind::Rectangle, "Photo", 0.0, 0.0, 50.0, 30.0).unwrap();
    let (hash, _, _) = add_image(&mut d, png()).unwrap();
    d.get_mut(r).unwrap().fills = vec![Paint::image(hash.clone(), ImageScaleMode::Fill)];
    (d, hash)
}

#[test]
fn the_file_holds_a_reference_and_no_image_bytes() {
    let (d, hash) = with_image();
    let bytes = save_bytes(&d).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let names: Vec<String> = z.file_names().map(str::to_owned).collect();
    assert!(names.iter().all(|n| !n.contains("images/")), "{names:?}");
    let mut content = String::new();
    z.by_name(kition_design_kdm::file::CONTENT).unwrap().read_to_string(&mut content).unwrap();
    assert!(content.contains(&format!("kition-asset:{hash}")), "the image is named by its reference");
    assert!(content.contains("image/png"), "with its MIME type");
    let image = png();
    let marker = &image[image.len() - 16..];
    assert!(!bytes.windows(marker.len()).any(|w| w == marker), "no image bytes in the file");
    // It opens with the image by hash and size; its bytes come from the host.
    let (back, issues) = load_bytes(&bytes).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    let img = back.images.get(&hash).unwrap();
    assert_eq!((img.pixel_width, img.pixel_height), (5, 3));
    assert!(img.bytes.is_empty());
}

#[test]
fn an_image_no_layer_uses_is_not_in_the_file() {
    let (mut d, hash) = with_image();
    for id in d.nodes().map(|n| n.id).collect::<Vec<_>>() {
        if let Ok(n) = d.get_mut(id) {
            n.fills.clear();
        }
    }
    assert!(d.images.contains_key(&hash), "the session still holds it");
    let (back, _) = load_bytes(&save_bytes(&d).unwrap()).unwrap();
    assert!(back.images.is_empty(), "{:?}", back.images.keys());
}
