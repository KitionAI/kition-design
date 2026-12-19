//! Writes the `.kdesign` inputs of the `design.agent.*` eval cases, each made with the kit's own
//! commands from a new design (`DesignDocument::create`, its page 1 and frame 2):
//!
//! - `design.agent.act/auto-layout`, `design.agent.conversation/card-component` and
//!   `design.agent.observe/widest-layer` (`input/screen.kdesign`): the design of the conformance
//!   fixture `basic.kdesign` (`examples/conformance.rs`: a rectangle, an ellipse and a bar in the
//!   frame), each a document of its own;
//! - `design.agent.recover/text-overflow` (`input/note.kdesign`): the design of the conformance
//!   fixture `check-text-overflow.kdesign` (a long text in a 160 × 20 box);
//! - `design.agent.context/two-pages-one-run` (`input/app.kdesign`): a design whose Home page holds
//!   the frame Card (the new design's, 400 × 300) with the rectangle Box (160 × 100 at 40, 40,
//!   `#5645D4`), and whose Pricing page holds the frame Plan (320 × 200) with the text Pro (at 20,
//!   20).
//!
//! The cases name layers by their ids, so the commands run on the engine's session of the new
//! design, without the KDM state a `DesignDocument` makes, and in a fixed id space (the created
//! design comes with its session's random one):
//! the screens' layers are 3, 4 and 5, the note's text is 3, and the app's are made in the id space
//! [`APP_CLIENT`] (Box `0x1EF1E2_0000_0001`, Pricing `…0002`, Plan `…0003`, Pro `…0004`).
//!
//! `bindings/wasm/tests/case_inputs.rs` checks that the committed files are these designs.
//!
//! `cargo run -p kition-design-kit --example inputs -- <repository>`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_engine::Session;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

/// The id space the two-pages case's layers were made in: Box is `0x1EF1E2_0000_0001`, Pricing
/// `…0002`, Plan `…0003` and Pro `…0004`.
pub const APP_CLIENT: u32 = 0x1E_F1E2;

/// The sentence of the text-overflow design (as `examples/conformance.rs` writes it).
const LONG: &str = "Kition Design lays this sentence out in a narrow box, so it needs several lines to fit.";

/// The case inputs, by their path under `cases/`, and the bytes the kit saves for each.
pub fn files() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let basic = || design("Basic.kdesign", None, basic);
    Ok(vec![
        ("design.agent.act/auto-layout/input/screen.kdesign", basic()?),
        ("design.agent.conversation/card-component/input/screen.kdesign", basic()?),
        ("design.agent.observe/widest-layer/input/screen.kdesign", basic()?),
        ("design.agent.recover/text-overflow/input/note.kdesign", design("text-overflow.kdesign", None, text_overflow)?),
        ("design.agent.context/two-pages-one-run/input/app.kdesign", design("app.kdesign", Some(APP_CLIENT), two_pages)?),
    ])
}

fn run(session: &mut Session, command: &str, params: Value) -> Result<Value, String> {
    session.execute(command, &params).map_err(|error| format!("{command}: {error}"))
}

fn id(answer: &Value) -> Result<u64, String> {
    answer["id"].as_u64().or_else(|| answer["result"]["id"].as_u64()).ok_or_else(|| format!("no id in {answer}"))
}

/// A new design named `name` (400 × 300), built by `build` on the engine's session (in the id
/// space `client`, when given; `build` gets the frame's id), and saved.
fn design(name: &str, client: Option<u32>, build: fn(&mut Session, u64) -> Result<(), String>) -> Result<Vec<u8>, String> {
    let created = DesignDocument::create(name, 400, 300)?;
    let mut doc = created.session().doc().map_err(|error| error.to_string())?.clone();
    // The created design already has its session's random id space; ids continue in the given
    // one, or after the highest id (3, 4, …) in the plain space 0.
    doc.set_client_id(client.unwrap_or(0));
    let page = doc.first_page().ok_or("no page")?;
    let frame = doc.node(page).ok_or("no page")?.children[0].0;
    let mut session = Session::with_document(doc);
    build(&mut session, frame)?;
    run(&mut session, "edit.deselectAll", json!({}))?;
    kition_design_format::save_bytes(session.doc().map_err(|error| error.to_string())?).map_err(|error| error.to_string())
}

/// `examples/conformance.rs`'s `basic`: a violet rectangle, an orange ellipse and a dark bar.
fn basic(session: &mut Session, frame: u64) -> Result<(), String> {
    for (command, x, y, w, h, fill) in [
        ("shape.rectangle", 40, 40, 160, 100, "#5645D4"),
        ("shape.ellipse", 240, 60, 120, 120, "#F2A541"),
        ("shape.rectangle", 40, 180, 320, 80, "#1F2937"),
    ] {
        let params = json!({ "x": x, "y": y, "width": w, "height": h, "parent": frame, "props": { "fills": [{ "rgb": fill }] } });
        run(session, command, params)?;
    }
    Ok(())
}

/// `examples/conformance.rs`'s `text_overflow`: a long text in a box too short for it.
fn text_overflow(session: &mut Session, frame: u64) -> Result<(), String> {
    let params = json!({ "text": LONG, "x": 40, "y": 40, "parent": frame, "props": { "fontSize": 16, "fills": [{"rgb": "#111111"}] } });
    let text = id(&run(session, "text.add", params)?)?;
    run(session, "node.set", json!({ "id": text, "props": { "textAutoResize": "none", "width": 160, "height": 20 } })).map(drop)
}

/// The two-pages design: the new design's page and frame renamed Home and Card, then Box in Card,
/// the page Pricing, Plan on it and Pro in Plan.
fn two_pages(session: &mut Session, card: u64) -> Result<(), String> {
    run(session, "page.rename", json!({ "name": "Home" }))?;
    run(session, "node.set", json!({ "id": card, "props": { "name": "Card" } }))?;
    let rectangle = json!({ "x": 40, "y": 40, "width": 160, "height": 100, "parent": card, "props": { "fills": [{"rgb": "#5645D4"}] } });
    let boxed = id(&run(session, "shape.rectangle", rectangle)?)?;
    run(session, "node.set", json!({ "id": boxed, "props": { "name": "Box" } }))?;
    let pricing = id(&run(session, "page.add", json!({ "name": "Pricing" }))?)?;
    let plan = id(&run(session, "frame.add", json!({ "x": 0, "y": 0, "width": 320, "height": 200, "parent": pricing, "name": "Plan" }))?)?;
    run(session, "text.add", json!({ "text": "Pro", "x": 20, "y": 20, "parent": plan })).map(drop)
}

fn main() -> Result<(), String> {
    let repo = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: inputs <repository>")?);
    for (path, bytes) in files()? {
        std::fs::write(repo.join("cases").join(path), bytes).map_err(|error| format!("{path}: {error}"))?;
        println!("wrote cases/{path}");
    }
    Ok(())
}
