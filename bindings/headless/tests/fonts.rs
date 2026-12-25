//! `kition-design` holds no font the kit brings but Inter, which every text can be drawn with before the
//! file of its own font came: the others are files the kit's lock lists, beside the executable or in the
//! machine's folder for all kits (`cjk_text.rs` draws with them).
//!
//! Case: `regressions/issue-package-fonts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;

#[test]
fn the_executable_holds_inter_and_no_other_font() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_kition-design")).unwrap();
    let files = kition_resources::RepositoryFiles::of(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    for path in files.paths() {
        let font = files.read(path).unwrap();
        // A stretch from its middle, where outlines are: no other file has the same.
        let part = &font[font.len() / 2..font.len() / 2 + 64];
        let held = program.windows(part.len()).any(|window| window == part);
        assert_eq!(held, path.starts_with("fonts/inter/"), "{path}");
    }
}
