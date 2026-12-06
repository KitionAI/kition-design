//! Writes the kit's example designs and the development host's sample, each built with the kit's
//! own code (synthetic content: invented names and figures, shapes and icons drawn in code, no
//! images or embedded fonts):
//!
//! - `examples/<template>.kdesign`: each starter template (`template.list`, the engine's
//!   `templates` module) as a file: mobile-app, landing-page, dashboard, design-system,
//!   wireframe-kit, social-posts, slides and icon-set;
//! - `web/public/sample/Sample.kdesign`, the design `dev.html` opens: the mobile-app template (four
//!   screens built with auto layout from a button, a trail card and a tab bar component set, linked
//!   into a prototype flow, with colour and text styles and variables) on a dark page, with a
//!   frame "Shapes" beside the screens holding the basic layers: a rectangle, an ellipse, a polygon,
//!   a star, a line, an arrow, a vector path and a text.
//!
//! Text is measured with the embedded fonts only, as the editor on the web measures it, so a build
//! writes the same layers on every machine. Each file is in the form the kit saves after opening it
//! (`tests/samples.rs`), and `tests/example_designs.rs` checks that the committed files are these
//! designs. With `KITION_REPRODUCIBLE_IDS` and `SOURCE_DATE_EPOCH` set, two builds write the same
//! bytes.
//!
//! `KITION_REPRODUCIBLE_IDS=1794182400 SOURCE_DATE_EPOCH=1794182400 cargo run -p kition-design-kit --example designs -- <repository>`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_color::Color;
use kition_design_engine::Session;
use kition_design_engine::templates::{TEMPLATES, find};
use serde_json::{Value, json};

/// The sample's frame of basic layers, to the right of the template's four screens (390 wide, 80
/// apart).
const SHAPES_X: f64 = 4.0 * (390.0 + 80.0);

/// The files, by their path from the repository root, and the bytes the kit saves for each.
pub fn files() -> Result<Vec<(String, Vec<u8>)>, String> {
    kition_design_text::opt_out_of_system_fonts();
    let mut files = Vec::new();
    for template in TEMPLATES {
        let doc = template.build(Color::DEFAULT_PAGE).map_err(|error| format!("{}: {error}", template.id))?;
        files.push((format!("examples/{}.kdesign", template.id), saved(&doc)?));
    }
    files.push(("web/public/sample/Sample.kdesign".to_owned(), sample()?));
    Ok(files)
}

fn run(session: &mut Session, command: &str, params: Value) -> Result<Value, String> {
    session.execute(command, &params).map_err(|error| format!("{command}: {error}"))
}

fn id(answer: &Value) -> Result<u64, String> {
    answer["id"].as_u64().or_else(|| answer["result"]["id"].as_u64()).ok_or_else(|| format!("no id in {answer}"))
}

/// The sample: the mobile-app template on the dark page, named Sample, with the frame Shapes.
fn sample() -> Result<Vec<u8>, String> {
    let template = find("mobile-app").ok_or("no mobile-app template")?;
    let mut doc = template.build(Color::DARK_PAGE).map_err(|error| format!("mobile-app: {error}"))?;
    doc.name = "Sample".to_owned();
    let page = doc.first_page().ok_or("no page")?.0;
    let mut session = Session::with_document(doc);
    let frame = id(&run(
        &mut session,
        "frame.add",
        json!({ "x": SHAPES_X, "y": 0, "width": 600, "height": 844, "parent": page, "name": "Shapes", "props": { "fills": ["#FFFFFF"], "cornerRadius": 24 } }),
    )?)?;
    run(&mut session, "text.add", json!({ "text": "Shapes", "x": 40, "y": 40, "parent": frame, "props": { "fontSize": 32, "fills": ["#1B2A24"] } }))?;
    let shapes = [
        ("shape.rectangle", json!({ "x": 40, "y": 120, "width": 240, "height": 160, "props": { "fills": ["#2F6B55"], "cornerRadius": 16 } })),
        ("shape.ellipse", json!({ "x": 320, "y": 120, "width": 160, "height": 160, "props": { "fills": ["#E0A458"] } })),
        ("shape.polygon", json!({ "x": 40, "y": 320, "width": 160, "height": 160, "props": { "fills": ["#5B8DB8"], "pointCount": 6 } })),
        (
            "shape.star",
            json!({ "x": 240, "y": 320, "width": 160, "height": 160, "props": { "fills": ["#D96C4F"], "pointCount": 5, "innerRadius": 0.45 } }),
        ),
        ("shape.line", json!({ "x": 40, "y": 540, "width": 240 })),
        ("shape.arrow", json!({ "x": 320, "y": 540, "width": 200 })),
    ];
    for (command, mut params) in shapes {
        params["parent"] = json!(frame);
        run(&mut session, command, params)?;
    }
    let ridge = "M 0 160 L 80 60 L 130 110 L 210 20 L 320 160 Z";
    run(
        &mut session,
        "vector.add",
        json!({ "path": ridge, "x": 40, "y": 600, "parent": frame, "props": { "name": "Ridge", "fills": ["#7FA38F"] } }),
    )?;
    run(&mut session, "edit.deselectAll", json!({}))?;
    saved(session.doc().map_err(|error| error.to_string())?)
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
fn resaved(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let loaded = kition_design_format::load_with_replica(bytes).map_err(|error| error.to_string())?;
    let content = loaded
        .replica
        .iter()
        .find(|(name, _)| name == kition_design_kdm::file::CONTENT)
        .map(|(_, content)| content.as_slice())
        .ok_or("the saved design has no content")?;
    let entries = kition_design_kdm::file::fork_entries(content).map_err(|error| error.to_string())?;
    kition_design_format::save_bytes_with_replica(&loaded.doc, &entries).map_err(|error| error.to_string())
}

fn main() -> Result<(), String> {
    let repo = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: designs <repository>")?);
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
