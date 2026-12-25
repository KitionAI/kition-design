//! Compiles in Inter: the font a new text is set in, and what a text is drawn with until the file of its
//! own font came. The kit's other fonts are files its host brings (`src/package.rs`); none of them is
//! in the page's engine or in the headless program.
//!
//! It comes from the kition-resources checkout `KITION_RESOURCES_DIR` names (`.cargo/config.toml`: the one beside this
//! repository). Without one the crate builds with a warning and has no font of its own; with
//! `KITION_RESOURCES_REQUIRED` set that is an error. Nothing is downloaded.

use std::path::PathBuf;

const INTER: &str = "fonts/inter/Inter-Variable.ttf";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=KITION_RESOURCES_DIR");
    println!("cargo::rerun-if-env-changed=KITION_RESOURCES_REQUIRED");
    let checkout = std::env::var_os("KITION_RESOURCES_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from);
    let font = checkout.ok_or("KITION_RESOURCES_DIR names no kition-resources checkout".to_owned());
    let font = font.map(|dir| dir.join(INTER)).and_then(|path| path.canonicalize().map_err(|error| format!("{}: {error}", path.display())));
    let inter = match font {
        Ok(path) => {
            // Only a file that is there is watched: cargo rebuilds each time for one that is not.
            println!("cargo::rerun-if-changed={}", path.display());
            format!("Some(include_bytes!({:?}))", path.display().to_string())
        }
        Err(error) => {
            let kind = if std::env::var_os("KITION_RESOURCES_REQUIRED").is_some() { "error" } else { "warning" };
            println!("cargo::{kind}=built without Inter: {error}");
            "None".to_owned()
        }
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("inter.rs");
    let source = format!("/// Inter's file; `None` in a build without a kition-resources checkout.\npub static INTER: Option<&[u8]> = {inter};\n");
    if let Err(error) = std::fs::write(&out, source) {
        println!("cargo::error=writing {}: {error}", out.display());
    }
}
