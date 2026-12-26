//! A file encoded on another thread is saved as of its snapshot (`FileSnapshot`). (Automatic
//! checkpoints are the host's, recorded with its saves: Kit UI protocol section 7m.)

use serde_json::json;

use crate::Session;

fn rect(s: &mut Session, x: f64) {
    s.execute("shape.rectangle", &json!({"x": x, "y": 0, "width": 10, "height": 10})).unwrap();
}

#[test]
fn a_file_encoded_elsewhere_is_saved_as_of_its_snapshot() {
    use crate::cmd::file::FileSnapshot;
    let dir = std::env::temp_dir().join(format!("kition-design-snapshot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snap.kdesign").to_string_lossy().to_string();
    let mut s = Session::new();
    s.execute("file.save", &json!({"path": path})).unwrap();
    rect(&mut s, 0.0);
    let file = FileSnapshot::of(s.ds().unwrap()).unwrap();
    let bytes = file.encode().unwrap();
    rect(&mut s, 50.0);
    assert!(file.save(&mut s, &bytes).unwrap());
    assert!(s.ds().unwrap().is_dirty(), "the edit since the snapshot is still unsaved");
    let mut t = Session::empty();
    t.execute("file.open", &json!({"path": path})).unwrap();
    assert_eq!(t.ds().unwrap().doc.page_content_bounds(t.ds().unwrap().page).unwrap().x1, 10.0, "the file is the snapshot");
    // Saved meanwhile: the older bytes never overwrite the newer file.
    let file = FileSnapshot::of(s.ds().unwrap()).unwrap();
    let bytes = file.encode().unwrap();
    rect(&mut s, 100.0);
    s.execute("file.save", &json!({})).unwrap();
    assert!(!file.save(&mut s, &bytes).unwrap());
    assert!(!s.ds().unwrap().is_dirty());
    let mut t = Session::empty();
    t.execute("file.open", &json!({"path": path})).unwrap();
    assert_eq!(t.ds().unwrap().doc.page_content_bounds(t.ds().unwrap().page).unwrap().x1, 110.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Saved while a gesture is open, with and without the KDM state: the file holds the design before
/// the gesture, the gesture goes on, and what it changed is unsaved until the next save
/// (regressions/issue-save-during-edit).
#[test]
fn a_save_during_a_gesture_keeps_the_gesture_unsaved() {
    let dir = std::env::temp_dir().join(format!("kition-design-snapshot-gesture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let right = |s: &Session| s.doc().unwrap().page_content_bounds(s.ds().unwrap().page).unwrap().x1;
    let on_disk = |path: &str| {
        let mut t = Session::empty();
        t.execute("file.open", &json!({"path": path})).unwrap();
        right(&t)
    };
    for bridged in [false, true] {
        let path = |name: &str| dir.join(format!("{name}-{bridged}.kdesign")).to_string_lossy().to_string();
        let (first, second) = (path("first"), path("second"));
        let mut s = Session::new();
        if bridged {
            s.enable_kdm();
        }
        rect(&mut s, 0.0);
        let id = s.selection()[0];
        s.execute("file.save", &json!({"path": first})).unwrap();
        s.begin_interaction("Move").unwrap();
        s.execute("node.set", &json!({"ids": [id], "props": {"x": 30}})).unwrap();
        // Under another name too, which the design takes, the gesture still open.
        s.execute("file.saveAs", &json!({"path": second})).unwrap();
        assert_eq!(on_disk(&second), 10.0);
        assert_eq!(right(&s), 40.0, "the gesture goes on");
        assert_eq!(s.doc().unwrap().name, format!("second-{bridged}"));
        assert!(s.ds().unwrap().is_dirty(), "what it changed is not in the file");
        s.commit_interaction().unwrap();
        assert!(s.ds().unwrap().is_dirty());
        s.execute("file.save", &json!({})).unwrap();
        assert!(!s.ds().unwrap().is_dirty());
        assert_eq!(on_disk(&second), 40.0);
        assert!(s.undo().unwrap());
        assert_eq!(right(&s), 10.0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The browser's download (`file.saveAs` with `data`): what is marked saved is the design the bytes
/// hold, with and without the KDM state. A gesture released before the mark is not in them and
/// stays unsaved; one given up leaves the design as it is in them
/// (regressions/issue-save-during-edit).
#[test]
fn a_gesture_released_before_the_file_is_marked_saved_is_unsaved() {
    let right = |s: &Session| s.doc().unwrap().page_content_bounds(s.ds().unwrap().page).unwrap().x1;
    let download = |s: &mut Session| {
        let file = s.execute("file.saveAs", &json!({"data": true})).unwrap();
        let mut t = Session::empty();
        t.execute("file.open", &json!({"data": file["data"], "name": file["name"]})).unwrap();
        right(&t)
    };
    for (bridged, released) in [(false, true), (true, true), (false, false), (true, false)] {
        let mut s = Session::new();
        if bridged {
            s.enable_kdm();
        }
        rect(&mut s, 0.0);
        let id = s.selection()[0];
        s.begin_interaction("Move").unwrap();
        s.execute("node.set", &json!({"ids": [id], "props": {"x": 30}})).unwrap();
        assert_eq!(download(&mut s), 10.0);
        if released {
            s.commit_interaction().unwrap();
        } else {
            s.cancel_interaction().unwrap();
        }
        s.execute("file.markSaved", &json!({})).unwrap();
        assert_eq!(s.ds().unwrap().is_dirty(), released, "bridged: {bridged}");
        assert_eq!(download(&mut s), if released { 40.0 } else { 10.0 });
        s.execute("file.markSaved", &json!({})).unwrap();
        assert!(!s.ds().unwrap().is_dirty());
    }
}
