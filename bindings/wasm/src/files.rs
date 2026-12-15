//! The parameters of this kit's commands that name files or folders on disk (KHP A28), declared
//! as typed files in the commands' schemas (`kition_kit::files`): a host lends them, and a
//! headless kit keeps those commands from agents (the host opens, saves and exports documents).

use kition_kit::files::FileParam;

/// Every file or folder parameter of the kit's commands.
pub const FILES: &[FileParam] = &[
    FileParam::read("file.import", "path", &[]),
    // A `.kdesign` published as a library; a share link is not a file and goes through the host.
    FileParam::read("library.add", "path", &["kdesign"]),
    // A picture of the workspace an agent places (`face::kept`), read through the host.
    FileParam::read("image.place", "path", &["png", "jpg", "jpeg", "gif", "webp", "bmp", "mp4", "mov", "webm"]),
];

/// What a path outside the workspace answers, whatever its form and whether or not a file is
/// there.
const NOT_LENT: &str = "this file is not available to the kit: give a path in the workspace, relative to the design's folder";

/// The largest picture a command reads through the host, in bytes (256 MiB).
const MAX_LENT: u64 = 256 << 20;

/// A workspace file a command names by `path`, as the host lends it (`kition_kit::host`): a path
/// in the workspace, relative to the design's folder; any other is refused with one sentence before
/// the host is asked, so the answer never tells whether a file is there.
pub(crate) fn read_lent(path: &str) -> Result<Vec<u8>, String> {
    let trimmed = path.trim_start();
    let drive = trimmed.as_bytes().get(1) == Some(&b':') && trimmed.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || drive || trimmed.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:")) {
        return Err(format!("invalid-params: {NOT_LENT}"));
    }
    let lent = |error: String| {
        if error.contains("not available") || error.contains("outside the workspace") {
            format!("invalid-params: {NOT_LENT}")
        } else {
            format!("not-found: {error}")
        }
    };
    let size = kition_kit::host::size(path).map_err(lent)?;
    if size > MAX_LENT {
        return Err(format!("invalid-params: {path} is larger than {} MiB", MAX_LENT >> 20));
    }
    kition_kit::host::read(path).map_err(lent)
}

#[cfg(test)]
mod tests {
    use kition_kit::KitDocument;

    use super::*;

    /// Parameters whose names read like files but are not: ids, property paths, directions,
    /// folders of the kit's own panels, in-memory data.
    const NOT_FILES: &[(&str, &str)] = &[
        // A node path inside the prototype (where the action sits), not a file.
        ("proto.action.set", "path"),
        // The position of an action in an interaction.
        ("proto.action.remove", "path"),
        ("proto.action.move", "path"),
        ("proto.action.add", "path"),
        ("proto.conditional.addBlock", "path"),
        ("proto.conditional.setCondition", "path"),
        ("proto.conditional.removeBlock", "path"),
        // SVG path data (an agent's `node.add` takes it as `props.d`).
        ("vector.add", "path"),
        ("board.ink", "path"),
        // The vector or shape layer the text follows.
        ("text.onPath", "path"),
        // A style folder's name ("Brand/Blog").
        ("style.move", "folder"),
        ("style.renameFolder", "folder"),
        // A direction.
        ("data.fill", "dir"),
    ];

    #[test]
    fn every_file_parameter_is_declared() {
        let doc = crate::DesignDocument::create("Untitled.kdesign", 64, 64).unwrap_or_else(|error| panic!("{error}"));
        let problems = kition_kit::files::check(&doc.agent_commands(), FILES, NOT_FILES);
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
