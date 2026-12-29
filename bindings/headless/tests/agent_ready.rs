//! The KHP Agent-ready phases (KHP `spec/conformance.md`) through Kition Base's shared check, against
//! the backend `kition-design` serves, on the designs in `conformance/`.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::Path;

#[test]
fn passes_the_shared_agent_ready_check() {
    let repo = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    kition_design_kit::fonts_from_package();
    kition_headless::give_resources::<kition_design_kit::DesignDocument>(repo).unwrap();
    let checked = kition_headless::agent_ready::check(kition_design::MANIFEST, repo, || kition_design::backend(kition_design::info().unwrap()));
    if let Err(failures) = checked {
        panic!("{failures:#?}");
    }
}
