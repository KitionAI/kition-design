//! Writes the kit's example designs, each built with the kit's own code (synthetic content:
//! invented names and figures, shapes and icons drawn in code, no images or embedded fonts):
//! `examples/<template>.kdesign` for each starter template (`template.list`, the engine's
//! `templates` module): mobile-app, landing-page, dashboard, design-system, wireframe-kit,
//! social-posts, slides and icon-set.
//!
//! Text is measured with the embedded fonts only, as the editor on the web measures it, so a build
//! writes the same layers on every machine. Each file is in the form the kit saves after opening it
//! (`tests/samples.rs`), and `tests/example_designs.rs` checks that the committed files are these
//! designs. With `KITION_REPRODUCIBLE_IDS` and `SOURCE_DATE_EPOCH` set, two builds write the same
//! bytes.
//!
//! `KITION_REPRODUCIBLE_IDS=1794182400 SOURCE_DATE_EPOCH=1794182400 cargo run -p kition-design-kit --example designs -- <repository>`
//!
//! With `--settle`, it writes the file the kit saves for a design given as a folder holding its
//! `meta.json` and `content.json` (or as a `.kdesign` file): the design opened with the kit's code
//! and saved, then opened and saved again until the bytes no longer change. A value the kit does not
//! read is not kept. This is how the development host's sample (`web/public/sample/Sample.kdesign`)
//! is written.
//!
//! `KITION_REPRODUCIBLE_IDS=1794182400 SOURCE_DATE_EPOCH=1794182400 cargo run -p kition-design-kit --example designs -- --settle <folder or .kdesign> <file>`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use kition_design_color::Color;
use kition_design_engine::templates::TEMPLATES;

/// The files, by their path from the repository root, and the bytes the kit saves for each.
pub fn files() -> Result<Vec<(String, Vec<u8>)>, String> {
    kition_design_text::opt_out_of_system_fonts();
    let mut files = Vec::new();
    for template in TEMPLATES {
        let doc = template.build(Color::DEFAULT_PAGE).map_err(|error| format!("{}: {error}", template.id))?;
        files.push((format!("examples/{}.kdesign", template.id), saved(&doc)?));
    }
    Ok(files)
}

/// The bytes the kit saves for the design at `from`: a folder holding its `meta.json` and
/// `content.json`, or a `.kdesign` file. The design is read with the kit's code (what it does not
/// read is not kept) and saved in the form opening and saving keeps ([`saved`]).
pub fn settle(from: &Path) -> Result<Vec<u8>, String> {
    kition_design_text::opt_out_of_system_fonts();
    let bytes = if from.is_dir() {
        let read = |name: &str| std::fs::read(from.join(name)).map_err(|error| format!("{name}: {error}"));
        let meta = serde_json::from_slice(&read(kition_design_kdm::file::META)?).map_err(|error| format!("meta.json: {error}"))?;
        let container = kition_design_format::container::Container { meta, content: read(kition_design_kdm::file::CONTENT)?, extra: Vec::new() };
        kition_design_format::container::write(&container).map_err(|error| error.to_string())?
    } else {
        std::fs::read(from).map_err(|error| format!("{}: {error}", from.display()))?
    };
    let loaded = kition_design_format::load_with_kdm_state(&bytes).map_err(|error| error.to_string())?;
    for issue in &loaded.issues {
        eprintln!("on opening: {issue}");
    }
    saved(&loaded.doc)
}

/// The bytes the kit saves for `doc`, in the form opening and saving them again keeps: what the
/// kit writes back for a file it opened (`tests/samples.rs`), repeated until it no longer changes.
fn saved(doc: &kition_design_doc::Document) -> Result<Vec<u8>, String> {
    let mut bytes = kition_design_format::save_bytes(doc).map_err(|error| error.to_string())?;
    for _ in 0..4 {
        let again = resaved(&bytes)?;
        if again == bytes {
            return Ok(bytes);
        }
        bytes = again;
    }
    Err("the saved design keeps changing when it is opened and saved again".to_owned())
}

/// The file the kit saves for `bytes` after opening them: their content written by the KDM (which
/// keeps the document id), with the published library the file holds.
pub fn resaved(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let loaded = kition_design_format::load_with_kdm_state(bytes).map_err(|error| error.to_string())?;
    let content = loaded
        .kdm_state
        .iter()
        .find(|(name, _)| name == kition_design_kdm::file::CONTENT)
        .map(|(_, content)| content.as_slice())
        .ok_or("the saved design has no content")?;
    let entries = kition_design_kdm::file::fork_entries(content).map_err(|error| error.to_string())?;
    kition_design_format::save_bytes_with_kdm_state(&loaded.doc, &entries).map_err(|error| error.to_string())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, from, to] = &args[..]
        && flag == "--settle"
    {
        std::fs::write(to, settle(Path::new(from))?).map_err(|error| format!("{to}: {error}"))?;
        println!("wrote {to}");
        return Ok(());
    }
    let repo = std::path::PathBuf::from(args.first().ok_or("usage: designs <repository> | designs --settle <folder or .kdesign> <file>")?);
    for (path, bytes) in files()? {
        let at = repo.join(&path);
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder).map_err(|error| format!("{path}: {error}"))?;
        }
        std::fs::write(&at, bytes).map_err(|error| format!("{path}: {error}"))?;
        println!("wrote {path}");
    }
    Ok(())
}
