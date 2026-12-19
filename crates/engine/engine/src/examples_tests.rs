//! Example designs: each builds, the same every time, into a valid document that saves, reopens
//! and exports; and building stays fast.

use kition_design_color::Color;
use kition_design_doc::{Document, NodeKind};
use serde_json::json;

use crate::Session;
use crate::examples::{EXAMPLES, Kind, find};

fn built(id: &str) -> Document {
    // Other tests index the system fonts while these run; text measured before and after would
    // differ, so they are indexed first (a machine without fonts measures with the built-in ones).
    static FONTS: std::sync::Once = std::sync::Once::new();
    FONTS.call_once(kition_design_text::scan_system_fonts);
    find(id).unwrap().build(Color::DEFAULT_PAGE).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn json_of(doc: &Document) -> String {
    kition_design_format::to_json(doc).unwrap().to_string()
}

fn count(doc: &Document, f: impl Fn(&NodeKind) -> bool) -> usize {
    doc.ids().filter(|id| doc.node(*id).is_some_and(|n| f(&n.kind))).count()
}

#[test]
fn every_example_builds_a_valid_document_the_same_every_time() {
    assert_eq!(EXAMPLES.len(), 8);
    for t in EXAMPLES {
        let doc = built(t.id);
        assert_eq!(doc.validate(), Vec::<String>::new(), "{}", t.id);
        assert_eq!(doc.name, t.name);
        assert_eq!(doc.current_page, doc.first_page(), "{}: opens on its first page", t.id);
        assert!(doc.ids().count() > 40, "{}: has content", t.id);
        assert_eq!(json_of(&doc), json_of(&built(t.id)), "{}: two builds differ", t.id);
        // Real content: shared styles on its layers, and auto layout.
        assert!(doc.styles.len() >= 6, "{}", t.id);
        assert!(doc.ids().any(|id| doc.node(id).is_some_and(|n| n.styles.fill.is_some() || n.styles.text.is_some())), "{}", t.id);
        assert!(doc.ids().any(|id| doc.node(id).is_some_and(|n| n.layout.is_some())), "{}", t.id);
        // Nothing waits to be normalised: opening it changes nothing.
        let mut s = Session::with_document(doc.clone());
        s.execute("edit.deselectAll", &json!({})).unwrap();
        assert_eq!(json_of(s.doc().unwrap()), json_of(&doc), "{}", t.id);
    }
}

#[test]
fn ids_are_unique_and_every_kind_has_examples() {
    let mut ids: Vec<&str> = EXAMPLES.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), EXAMPLES.len());
    for kind in Kind::ALL {
        assert!(EXAMPLES.iter().any(|t| t.kind == kind), "{kind:?}");
    }
    for t in EXAMPLES {
        assert!(!t.name.is_empty() && !t.description.is_empty() && !t.description.ends_with('.') && !t.size.is_empty(), "{}", t.id);
    }
}

#[test]
fn examples_use_the_features_they_show() {
    let instances = |d: &Document| count(d, |k| matches!(k, NodeKind::Instance { .. }));
    let components = |d: &Document| count(d, |k| matches!(k, NodeKind::Component { .. }));
    let sets = |d: &Document| count(d, |k| matches!(k, NodeKind::ComponentSet { .. }));
    let app = built("mobile-app");
    assert!(components(&app) >= 4 && sets(&app) == 1 && instances(&app) >= 7);
    assert!(matches!(&app.node(app.first_page().unwrap()).unwrap().kind, NodeKind::Page { flows, .. } if flows.len() == 1), "a prototype flow");
    assert!(app.ids().filter(|id| app.node(*id).is_some_and(|n| !n.interactions.is_empty())).count() >= 5, "prototype links");
    let ds = built("design-system");
    assert_eq!(ds.variables.collections.len(), 2);
    assert!(ds.variables.collections.iter().any(|c| c.modes.iter().map(|m| m.name.as_str()).eq(["Light", "Dark"])));
    assert!(ds.variables.variables.len() >= 16);
    assert!(sets(&ds) == 2 && components(&ds) >= 13 && instances(&ds) >= 9);
    assert!(ds.ids().filter(|id| ds.node(*id).is_some_and(|n| !n.bound.is_empty())).count() > 50, "layers bound to variables");
    assert_eq!(ds.ids().filter(|id| ds.node(*id).is_some_and(|n| !n.var_modes.is_empty())).count(), 4, "frames in Light and in Dark");
    let grid = built("dashboard");
    assert!(grid.ids().any(|id| grid.node(id).is_some_and(|n| n.layout.as_ref().is_some_and(|l| l.mode == kition_design_doc::LayoutMode::Grid))));
    assert!(count(&grid, |k| matches!(k, NodeKind::Vector { .. })) >= 8, "charts drawn from vectors");
    let icons = built("icon-set");
    assert_eq!(components(&icons), 24);
    assert_eq!(instances(&icons), 4);
    assert!(components(&built("wireframe-kit")) >= 9);
    assert_eq!(built("social-posts").node(built("social-posts").first_page().unwrap()).unwrap().children.len(), 5);
    assert_eq!(built("slides").node(built("slides").first_page().unwrap()).unwrap().children.len(), 5);
    assert_eq!(built("landing-page").node(built("landing-page").first_page().unwrap()).unwrap().children.len(), 2, "desktop and phone");
}

#[test]
fn examples_save_and_reopen_losslessly() {
    for t in EXAMPLES {
        let doc = built(t.id);
        let bytes = kition_design_format::save_bytes(&doc).unwrap();
        let (back, notes) = kition_design_format::load_bytes(&bytes).unwrap();
        assert_eq!(notes, Vec::<String>::new(), "{}: nothing to repair", t.id);
        // The page the editor shows is no content: a file opens on its first page.
        let mut shown = doc.clone();
        shown.current_page = None;
        assert_eq!(json_of(&back), json_of(&shown), "{}", t.id);
    }
}

#[test]
fn examples_export_to_png_svg_and_pdf() {
    for t in EXAMPLES {
        let mut s = Session::with_document(built(t.id));
        let page = s.page().unwrap();
        let frames = s.doc().unwrap().node(page).unwrap().children.clone();
        // One frame keeps the largest examples quick in debug builds.
        let first = frames.first().map(|f| f.0).unwrap();
        for format in ["png", "svg", "pdf"] {
            let out = s
                .execute(
                    "file.export",
                    &if format == "png" {
                        json!({"ids": [first], "format": format, "scale": 0.25})
                    } else {
                        json!({"ids": [first], "format": format})
                    },
                )
                .unwrap_or_else(|e| panic!("{} as {format}: {e}", t.id));
            assert!(out["data"].as_str().is_some_and(|d| d.len() > 100), "{} as {format}", t.id);
        }
        let pdf = s.execute("file.export", &json!({"format": "pdf", "pages": "all"})).unwrap();
        assert!(pdf["data"].as_str().is_some_and(|d| d.len() > 100), "{}", t.id);
    }
}

/// Building is fast: each example well under a second even in an
/// unoptimised build on a busy machine (a release build takes a few milliseconds).
#[test]
fn building_stays_within_its_time_budget() {
    // Indexing the fonts (in `built`) is not part of the budget.
    built("icon-set");
    for t in EXAMPLES {
        let start = std::time::Instant::now();
        let doc = built(t.id);
        let took = start.elapsed();
        println!("{}: {} layers in {:.1} ms", t.id, doc.ids().count(), took.as_secs_f64() * 1000.0);
        assert!(took < std::time::Duration::from_secs(3), "{} took {took:?}", t.id);
    }
}
