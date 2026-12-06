//! Writes the `.kdesign` inputs of the `design.agent.*` eval cases, each made with the kit's own
//! commands from a new design:
//!
//! - `design.agent.act/auto-layout`, `design.agent.conversation/card-component` and
//!   `design.agent.observe/widest-layer` (`input/screen.kdesign`): the conformance fixture
//!   `basic.kdesign` (`examples/conformance.rs`), each a document of its own;
//! - `design.agent.recover/text-overflow` (`input/note.kdesign`): the conformance fixture
//!   `check-text-overflow.kdesign`;
//! - `design.agent.context/two-pages-one-run` (`input/app.kdesign`): a design whose Home page holds
//!   the frame Card (the new design's, 400 × 300) with the rectangle Box (160 × 100 at 40, 40,
//!   `#5645D4`), and whose Pricing page holds the frame Plan (320 × 200) with the text Pro (at 20,
//!   20). The case names Box, Pricing and Plan by their ids, so those are made in the id space
//!   [`APP_CLIENT`] (ids `0x1EF1E2_0000_0001` and on), as a live session in that space makes them.
//!
//! `bindings/wasm/tests/case_inputs.rs` checks that the committed files are these designs.
//!
//! `cargo run -p kition-design-kit --example inputs -- <repository>` (after the `conformance`
//! example, whose builders it uses).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "conformance.rs"]
#[allow(dead_code)]
mod conformance;

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::{Value, json};

/// The id space the two-pages case's layers were made in: Box is `0x1EF1E2_0000_0001`, Pricing
/// `…0002`, Plan `…0003` and Pro `…0004`.
pub const APP_CLIENT: u32 = 0x1E_F1E2;

/// The case inputs, by their path under `cases/`, and the bytes the kit saves for each.
pub fn files() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let basic = || conformance::fixture("Basic.kdesign", conformance::basic, None);
    Ok(vec![
        ("design.agent.act/auto-layout/input/screen.kdesign", basic()?),
        ("design.agent.conversation/card-component/input/screen.kdesign", basic()?),
        ("design.agent.observe/widest-layer/input/screen.kdesign", basic()?),
        ("design.agent.recover/text-overflow/input/note.kdesign", conformance::fixture("text-overflow.kdesign", conformance::text_overflow, None)?),
        ("design.agent.context/two-pages-one-run/input/app.kdesign", two_pages()?),
    ])
}

fn run(session: &mut kition_design_engine::Session, command: &str, params: Value) -> Result<Value, String> {
    session.execute(command, &params).map_err(|error| format!("{command}: {error}"))
}

fn id(answer: &Value) -> Result<u64, String> {
    answer["id"].as_u64().or_else(|| answer["result"]["id"].as_u64()).ok_or_else(|| format!("no id in {answer}"))
}

/// The two-pages case's design: the new design's page and frame (ids 1 and 2) renamed Home and
/// Card, then, in the id space [`APP_CLIENT`], Box in Card, the page Pricing, Plan on it and Pro in
/// Plan.
fn two_pages() -> Result<Vec<u8>, String> {
    let created = DesignDocument::create("app.kdesign", 400, 300)?;
    let mut doc = created.session().doc().map_err(|error| error.to_string())?.clone();
    doc.set_client_id(APP_CLIENT);
    let mut session = kition_design_engine::Session::with_document(doc);
    let home = session.doc().map_err(|error| error.to_string())?.first_page().ok_or("no page")?.0;
    let card = session.doc().map_err(|error| error.to_string())?.node(kition_design_doc::NodeId(home)).ok_or("no page")?.children[0].0;
    run(&mut session, "page.rename", json!({ "name": "Home" }))?;
    run(&mut session, "node.set", json!({ "id": card, "props": { "name": "Card" } }))?;
    let rectangle = json!({ "x": 40, "y": 40, "width": 160, "height": 100, "parent": card, "props": { "fills": ["#5645D4"] } });
    let boxed = id(&run(&mut session, "shape.rectangle", rectangle)?)?;
    run(&mut session, "node.set", json!({ "id": boxed, "props": { "name": "Box" } }))?;
    let pricing = id(&run(&mut session, "page.add", json!({ "name": "Pricing" }))?)?;
    let plan = id(&run(&mut session, "frame.add", json!({ "x": 0, "y": 0, "width": 320, "height": 200, "parent": pricing, "name": "Plan" }))?)?;
    run(&mut session, "text.add", json!({ "text": "Pro", "x": 20, "y": 20, "parent": plan }))?;
    kition_design_format::save_bytes(session.doc().map_err(|error| error.to_string())?).map_err(|error| error.to_string())
}

fn main() -> Result<(), String> {
    let repo = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: inputs <repository>")?);
    for (path, bytes) in files()? {
        std::fs::write(repo.join("cases").join(path), bytes).map_err(|error| format!("{path}: {error}"))?;
        println!("wrote cases/{path}");
    }
    Ok(())
}
