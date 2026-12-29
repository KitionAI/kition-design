//! `kition-design`: the Design kit for Kition's agent, the document of the in-page editor served over
//! the Kit Protocol.

fn main() -> std::process::ExitCode {
    match kition_design::info() {
        Ok(kit) => kition_headless::serve_backend(&kit, kition_design::backend(kit.clone())),
        Err(error) => {
            eprintln!("kit: {error}");
            std::process::ExitCode::from(2)
        }
    }
}
