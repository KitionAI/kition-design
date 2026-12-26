//! A file that does not open beside the KDM state a host stored for it: the stored state stands in
//! only for the file it was stored with. A file a newer Kition Design wrote, or one changed since,
//! is refused with the reason, so nothing is saved over it (regressions/issue-newer-file-kept).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Read, Write};

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use serde_json::json;

const FILE: &str = "Shared.kdesign";

/// `file` with entry `name` written as `change` makes it.
fn with_entry(file: &[u8], name: &str, change: impl Fn(Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(file)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let (this, method) = (entry.name().to_owned(), entry.compression());
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        out.start_file(this.as_str(), zip::write::SimpleFileOptions::default().compression_method(method)).unwrap();
        out.write_all(&if this == name { change(bytes) } else { bytes }).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// A saved design: its file, and the KDM state a host stored with it.
fn stored() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut doc = DesignDocument::create(FILE, 400, 300).unwrap();
    doc.execute("shape.rectangle", json!({ "x": 20, "y": 20, "width": 30, "height": 30 })).unwrap();
    let file = doc.save_file(None).unwrap();
    (file, doc.snapshot().unwrap(), doc.blobs().unwrap())
}

fn refusal(opened: Result<DesignDocument, String>) -> String {
    match opened {
        Ok(_) => panic!("the stored state stands in for a file that is not its own"),
        Err(error) => error,
    }
}

#[test]
fn a_file_a_newer_design_wrote_is_refused_as_that() {
    let (file, snapshot, blobs) = stored();
    // Of the container, and of the content in it.
    for (entry, member) in [("meta.json", "\"formatVersion\": 1"), ("content.json", "\"schemaVersion\":1")] {
        let newer = with_entry(&file, entry, |bytes| {
            let text = String::from_utf8(bytes).unwrap();
            assert!(text.contains(member), "{entry}: {}", &text[..200.min(text.len())]);
            text.replacen(member, &member.replace('1', "99"), 1).into_bytes()
        });
        // The first reading says so, and the file is not read again to find out.
        let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &newer);
        let read = kition_design_engine::Session::empty().execute("file.open", &json!({ "name": FILE, "data": data }));
        assert!(matches!(read, Err(kition_design_engine::EngineError::NewerFile(_))), "{entry}: {read:?}");
        for unchanged in [false, true] {
            let error = refusal(DesignDocument::open_with_kdm_state_keeping(FILE, &newer, &snapshot, &blobs, unchanged));
            assert!(error.contains("newer Kition Design"), "{entry}, unchanged {unchanged}: {error}");
        }
        let error = refusal(DesignDocument::open_with_kdm_state(FILE, &newer, &snapshot, &blobs));
        assert!(error.contains("newer Kition Design"), "{entry}: {error}");
    }
}

#[test]
fn a_file_changed_since_that_does_not_open_is_refused() {
    let (file, snapshot, blobs) = stored();
    let damaged = with_entry(&file, "content.json", |_| b"not json".to_vec());
    let alone = DesignDocument::open(FILE, &damaged).err().unwrap();
    let error = refusal(DesignDocument::open_with_kdm_state_keeping(FILE, &damaged, &snapshot, &blobs, false));
    assert_eq!(error, alone, "the reason is the file's own");
    // The file the state was stored with: the state holds what the damaged file had.
    let doc = DesignDocument::open_with_kdm_state_keeping(FILE, &damaged, &snapshot, &blobs, true).unwrap();
    assert_eq!(doc.inspect().unwrap()["layers"], DesignDocument::open(FILE, &file).unwrap().inspect().unwrap()["layers"]);
}
