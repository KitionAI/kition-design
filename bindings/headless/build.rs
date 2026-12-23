//! Compiles in the font the headless kit draws Chinese text with: the one the editor gives its
//! engine for it (`web/src/engine.ts`, `ENGINE_FONTS`), from the kition-fonts checkout, so an
//! agent's pictures show such text as the person's editor does. No host gives this process fonts.
//! The editor's Korean font needs nothing here: a native build of the text crate has it
//! (`crates/support/text/build.rs`, which leaves the Chinese ones out).
//!
//! The checkout is the folder `KITION_FONTS_DIR` names, else `kition-fonts` beside this repository.
//! Without one the kit builds with a warning and draws those characters as missing-glyph boxes;
//! with `KITION_FONTS_REQUIRED` set that is a build error. Nothing is downloaded.
//!
//! Only this executable carries it: compiled into the text crate it would be in every test's list
//! of fonts too.

use std::path::{Path, PathBuf};

const FONT: &str = "fonts/droid-sans-fallback/DroidSansFallbackFull.ttf";

fn main() {
    println!("cargo::rerun-if-env-changed=KITION_FONTS_DIR");
    println!("cargo::rerun-if-env-changed=KITION_FONTS_REQUIRED");
    let repository = Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default()).join("../..");
    let given = std::env::var_os("KITION_FONTS_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from);
    let checkout = repository.join(given.unwrap_or_else(|| "../kition-fonts".into()));
    let font = match checkout.join(FONT).canonicalize() {
        Ok(path) => {
            // Only a file that is there is watched: cargo rebuilds each time for one that is not.
            println!("cargo::rerun-if-changed={}", path.display());
            format!("Some(include_bytes!({:?}))", path.display().to_string())
        }
        Err(error) => {
            let kind = if std::env::var_os("KITION_FONTS_REQUIRED").is_some() { "error" } else { "warning" };
            println!("cargo::{kind}=the headless kit draws Chinese text as boxes: {}/{FONT}: {error}", checkout.display());
            "None".to_owned()
        }
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("font.rs");
    if let Err(error) = std::fs::write(&out, format!("static CHINESE_FONT: Option<&[u8]> = {font};\n")) {
        println!("cargo::error=writing {}: {error}", out.display());
    }
}
