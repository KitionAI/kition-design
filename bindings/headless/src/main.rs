//! `kition-visual`: the Visual kit for Kition's agent, the document of the in-page editor served over
//! the Kit Protocol.

fn main() -> std::process::ExitCode {
    match kition_visual::info() {
        Ok(kit) => kition_headless::serve_backend(&kit, kition_visual::backend(kit.clone())),
        Err(error) => {
            eprintln!("kit: {error}");
            std::process::ExitCode::from(2)
        }
    }
}
