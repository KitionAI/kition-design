//! What a build takes from the kition-resources checkout (`build.rs`: Inter) and what the kit brings
//! (`resources.lock.json`) are fonts the renderer draws. Case: `regressions/issue-colr-v1-emoji`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

/// Whether a font file's glyphs are colour the renderer does not draw: a `COLR` table without
/// version 0 layers (only COLR v1 paint graphs) and no bitmap strikes (`sbix`, `CBDT`, `EBDT`).
/// kition-resources' Noto Color Emoji is such a font: its outlines are empty, so it draws nothing, and it
/// takes the place of the system's own Noto Color Emoji (CBDT strikes on Linux), which the system font
/// scan does not load beside a face of the same name and style.
fn undrawable_colour_font(bytes: &[u8]) -> bool {
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let records = (0..usize::from(u16_at(4).unwrap())).map(|i| 12 + 16 * i);
    let tables: Vec<(&[u8], u32)> = records.map(|at| (&bytes[at..at + 4], u32_at(at + 8).unwrap())).collect();
    if tables.iter().any(|(tag, _)| [b"sbix", b"CBDT", b"EBDT"].iter().any(|strikes| tag == strikes)) {
        return false;
    }
    // COLR: version (u16), then numBaseGlyphRecords (u16), the version 0 layers' count.
    let colr = tables.iter().find(|(tag, _)| tag == b"COLR");
    colr.is_some_and(|(_, at)| u16_at(*at as usize + 2) == Some(0))
}

/// A synthetic OpenType file holding `tables`, each with the given bytes.
fn font_with(tables: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut out = vec![0, 1, 0, 0];
    out.extend((tables.len() as u16).to_be_bytes());
    out.extend([0; 6]);
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in tables {
        out.extend(tag.iter());
        out.extend([0; 4]);
        out.extend((at as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        at += data.len();
    }
    for (_, data) in tables {
        out.extend(data.iter());
    }
    out
}

#[test]
fn colour_fonts_the_renderer_does_not_draw_are_not_embedded() {
    let colr_v1 = [0u8, 1, 0, 0];
    let colr_v0 = [0u8, 0, 0, 3];
    for (tables, drawn) in [
        (vec![(b"glyf", &[0u8; 4][..]), (b"COLR", &colr_v1[..])], false),
        (vec![(b"glyf", &[0u8; 4][..]), (b"COLR", &colr_v0[..])], true),
        (vec![(b"CBDT", &[0u8; 4][..]), (b"COLR", &colr_v1[..])], true),
        (vec![(b"glyf", &[0u8; 4][..])], true),
    ] {
        assert_eq!(!undrawable_colour_font(&font_with(&tables)), drawn, "{tables:?}");
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let lock: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("resources.lock.json")).unwrap()).unwrap();
    // A file with a licence of its own is a font; the others are licence texts.
    let fonts: Vec<&str> =
        lock["files"].as_array().unwrap().iter().filter(|file| file.get("license").is_some()).map(|file| file["path"].as_str().unwrap()).collect();
    assert!(fonts.contains(&"fonts/inter/Inter-Variable.ttf"), "{fonts:?}");
    let checkout = root.join("../kition-resources");
    if !checkout.is_dir() {
        eprintln!("skipped: no kition-resources checkout beside the repository");
        return;
    }
    for font in fonts {
        assert!(!undrawable_colour_font(&std::fs::read(checkout.join(font)).unwrap()), "{font}");
    }
}
