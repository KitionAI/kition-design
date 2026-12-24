use super::*;

/// The package's files, from the kition-fonts checkout beside the repository.
fn read(file: &str) -> Option<Vec<u8>> {
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../kition-fonts/fonts");
    ["droid-sans-fallback", "nanum-gothic"].iter().find_map(|folder| std::fs::read(fonts.join(folder).join(file)).ok())
}

#[test]
fn a_font_to_come_measures_as_its_file_does() {
    for (at, shipped) in PACKAGE.iter().enumerate() {
        let font = shipped.font;
        let Some(bytes) = read(font.file) else { return };
        let (own, stands) = (Face::from_bytes(FontBytes::Shared(bytes.into()), 0, None, None).unwrap(), Face::to_come(at, shipped));
        assert_eq!((&own.family, &own.style, own.weight, own.italic), (&stands.family, &stands.style, stands.weight, stands.italic));
        let measures = |face: &Face| {
            let under = [face.underline_pos, face.underline_thickness, face.strike_pos];
            ([face.upem, face.ascent, face.descent, face.line_gap, face.cap_height, face.x_height], under)
        };
        assert_eq!(measures(&own), measures(&stands), "{}", font.family);
        for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
            assert_eq!(own.has_char(c), stands.has_char(c), "{} {c:?}", font.family);
        }
        assert!(!own.has_color() && own.axes.is_empty(), "{}", font.family);
    }
}
