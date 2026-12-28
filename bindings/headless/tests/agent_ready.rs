//! The KHP Agent-ready phases (KHP `spec/conformance.md`) through kition-sdk's shared check, against
//! the backend `kition-visual` serves, on the designs in `conformance/`.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::Path;

#[test]
fn passes_the_shared_agent_ready_check() {
    let repo = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let checked = kition_headless::agent_ready::check(kition_visual::MANIFEST, repo, || kition_visual::backend(kition_visual::info().unwrap()));
    if let Err(failures) = checked {
        panic!("{failures:#?}");
    }
}
