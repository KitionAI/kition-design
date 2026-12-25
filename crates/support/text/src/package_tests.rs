use super::*;

#[test]
fn a_font_to_come_measures_as_its_file_does() {
    for (at, shipped) in PACKAGE.iter().enumerate() {
        let font = shipped.font;
        let Some((_, bytes)) = checkout().iter().find(|(of, _)| of.file == font.file) else { return };
        let (own, stands) = (Face::from_bytes(FontBytes::Static(bytes), 0, None, None).unwrap(), Face::to_come(at, shipped));
        assert_eq!((&own.family, &own.style, own.weight, own.italic), (&stands.family, &stands.style, stands.weight, stands.italic));
        let measures = |face: &Face| {
            let under = [face.underline_pos, face.underline_thickness, face.strike_pos];
            ([face.upem, face.ascent, face.descent, face.line_gap, face.cap_height, face.x_height], under)
        };
        assert_eq!(measures(&own), measures(&stands), "{}", font.family);
        for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
            assert_eq!(own.has_char(c), stands.has_char(c), "{} {c:?}", font.family);
        }
        assert_eq!((&own.axes, &own.instances), (&stands.axes, &stands.instances), "{}", font.family);
        assert!(!own.has_color(), "{}", font.family);
    }
}
