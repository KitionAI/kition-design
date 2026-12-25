//! The kit's large fonts are files its host brings (Kition platform E9c): a design asks for the file its
//! text needs, before anything is measured with it, since a text that sizes itself keeps its measured
//! box in the design (regressions/issue-package-fonts). A test binary of its own, in one test: the
//! fonts are the process's.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kition_design_kit::DesignDocument;
use kition_design_text::package;
use kition_kit::KitDocument;
use serde_json::{Value, json};

const DROID: &str = "droid-sans-fallback/DroidSansFallbackFull.ttf";
const NANUM: &str = "nanum-gothic/NanumGothic-Regular.ttf";
const ARABIC: &str = "noto-sans-arabic/NotoSansArabic-Variable.ttf";
const CHINESE: &str = "\u{5b63}\u{5ea6}\u{8ba1}\u{5212} Q3";
const KOREAN: &str = "\u{c548}\u{b155}";

/// The font files a document needs of the kit's package, by name.
trait FontsWanted {
    fn fonts_wanted(&self) -> Vec<String>;
}

impl FontsWanted for DesignDocument {
    fn fonts_wanted(&self) -> Vec<String> {
        font_files(self.package_resources())
    }
}

/// Those opening a file needs.
fn fonts_to_open(name: &str, bytes: &[u8]) -> Vec<String> {
    font_files(DesignDocument::package_resources_to_open(name, bytes))
}

fn font_files(paths: Vec<String>) -> Vec<String> {
    paths.iter().map(|path| kition_kit::resources::file_of(kition_kit::resources::FONTS, path).expect("a font of the package").to_owned()).collect()
}

/// Gives the engine a font file of the kit's package: whether it has something new.
fn give_font(file: &str, bytes: Vec<u8>) -> bool {
    DesignDocument::add_package_resource(&format!("{}/{file}", kition_kit::resources::FONTS), bytes)
}

/// A line centred on x = 100 by its width; its characters are references in the source.
const SVG: &[u8] =
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60"><text x="100" y="40" font-size="20" text-anchor="middle">&#x5b63;&#24230;</text></svg>"##;

fn read(file: &str) -> Option<Vec<u8>> {
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../kition-resources/fonts");
    std::fs::read(fonts.join(file)).ok()
}

fn give(file: &str) {
    assert!(give_font(file, read(file).unwrap()), "{file}");
}

/// Runs a command as the page's worker does: the fonts it needs are read before it runs.
fn run(doc: &mut DesignDocument, command: &str, params: Value) -> (Vec<String>, Value) {
    let families = doc.command_fonts(command, &params);
    let files = doc.fonts_wanted();
    assert_eq!(families.len(), files.len(), "the command waits for each of them");
    files.iter().for_each(|file| give(file));
    (files, doc.execute(command, params).unwrap())
}

/// The boxes the design stores for its layers, and the first page as drawn.
fn stored_and_drawn(doc: &DesignDocument) -> (Vec<Value>, Vec<u8>) {
    fn walk(layer: &Value, boxes: &mut Vec<Value>) {
        boxes.push(json!([layer["name"], layer["x"], layer["y"], layer["width"], layer["height"]]));
        layer["children"].as_array().into_iter().flatten().for_each(|child| walk(child, boxes));
    }
    let mut boxes = Vec::new();
    doc.inspect().unwrap()["tree"].as_array().unwrap().iter().for_each(|layer| walk(layer, &mut boxes));
    (boxes, doc.thumbnail().unwrap())
}

#[test]
fn a_design_asks_for_the_fonts_its_text_needs_before_it_measures_it() {
    if read(DROID).is_none() || read(NANUM).is_none() || kition_design_text::INTER.is_none() {
        eprintln!("skipped: no kition-resources checkout beside the repository, or built without it");
        return;
    }
    let none: [&str; 0] = [];
    let write = |texts: &[&str]| {
        let mut doc = DesignDocument::create("Fonts.kdesign", 400, 300).unwrap();
        let files: Vec<_> =
            texts.iter().enumerate().map(|(at, text)| run(&mut doc, "text.add", json!({ "text": text, "x": 20, "y": 20 + 40 * at })).0).collect();
        (doc, files)
    };

    // What an engine with every font from the start makes.
    package::fonts_from_package();
    [DROID, NANUM].into_iter().for_each(give);
    let (mut every, _) = write(&["Quarterly report", CHINESE]);
    let every_font = stored_and_drawn(&every);
    let file = every.save_file(None).unwrap();
    let every_svg = stored_and_drawn(&DesignDocument::open("a.svg", SVG).unwrap());

    // Latin text needs none of them; Chinese brings its file and no other, before it is measured.
    package::fonts_from_package();
    let (doc, files) = write(&["Quarterly report", CHINESE]);
    assert_eq!(files, [vec![], vec![DROID.to_owned()]]);
    assert_eq!(stored_and_drawn(&doc), every_font);

    // A design with Chinese text names the file once it is open, before it is drawn; a picture and
    // the design's own file need nothing to be read.
    package::fonts_from_package();
    assert_eq!(fonts_to_open("a.kdesign", &file), none);
    assert_eq!(fonts_to_open("a.png", CHINESE.as_bytes()), none);
    let opened = DesignDocument::open("a.kdesign", &file).unwrap();
    assert_eq!(opened.fonts_wanted(), [DROID]);
    let without = stored_and_drawn(&opened);
    assert_eq!(without.0, every_font.0, "the boxes are the file's");
    assert!(without.1 != every_font.1);
    give(DROID);
    assert_eq!(stored_and_drawn(&opened), every_font);

    // An SVG's text is placed by its width while it is read: its font is asked for before that.
    package::fonts_from_package();
    assert_eq!(fonts_to_open("a.svg", SVG), [DROID]);
    give(DROID);
    assert_eq!(stored_and_drawn(&DesignDocument::open("a.svg", SVG).unwrap()), every_svg);

    // So is that of a file a command brings in, of a batch's steps and of a batch's own operations.
    let data = |bytes: &[u8]| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    let cases = [
        ("file.import", json!({ "name": "a.svg", "data": data(SVG) }), vec![DROID]),
        ("file.import", json!({ "name": "a.fig", "data": data(b"any") }), vec![DROID, ARABIC, NANUM]),
        ("file.import", json!({ "name": "a.png", "data": data(b"any") }), vec![]),
        ("command.batch", json!({ "commands": [{ "command": "text.add", "params": { "text": KOREAN } }] }), vec![NANUM]),
        ("command.batch", json!({ "commands": [{ "command": "library.place", "params": { "id": 1 } }] }), vec![DROID, ARABIC, NANUM]),
        ("model.batch", json!({ "ops": [{ "op": "set", "id": "a", "props": { "text": KOREAN } }] }), vec![NANUM]),
        ("text.style", json!({ "fontFamily": "NanumGothic" }), vec![NANUM]),
        ("node.set", json!({ "id": 1, "name": "Caf\u{e9} \u{2014} \u{201C}x\u{201D}" }), vec![]),
    ];
    for (command, params, files) in cases {
        package::fonts_from_package();
        let doc = DesignDocument::create("Fonts.kdesign", 400, 300).unwrap();
        let families: Vec<String> = doc.command_fonts(command, &params).into_iter().map(|font| font.font_family).collect();
        let of = |file: &&str| match *file {
            DROID => "Droid Sans Fallback",
            ARABIC => "Noto Sans Arabic",
            _ => "NanumGothic",
        };
        assert_eq!(families, files.iter().map(of).collect::<Vec<_>>(), "{command} {params}");
        assert_eq!(doc.fonts_wanted(), files, "{command} {params}");
    }

    // A family's preview asks for its file, and is drawn once it came.
    package::fonts_from_package();
    let doc = DesignDocument::create("Fonts.kdesign", 400, 300).unwrap();
    let family = json!({ "family": "NanumGothic" });
    assert!(doc.text_preview(&family).unwrap_err().contains("has not come yet"));
    assert_eq!(doc.fonts_wanted(), [NANUM]);
    give(NANUM);
    assert!(doc.text_preview(&family).unwrap().starts_with(b"\x89PNG"));

    // Another person's text is looked through when it comes.
    package::fonts_from_package();
    let mut mine = DesignDocument::open("a.kdesign", &file).unwrap();
    assert_eq!(mine.fonts_wanted(), [DROID]);
    give(DROID);
    let version = mine.version().unwrap();
    let mut theirs = DesignDocument::open("a.kdesign", &file).unwrap();
    theirs.execute("text.add", json!({ "text": KOREAN, "x": 20, "y": 120 })).unwrap();
    let change = theirs.export_changes(&version).unwrap();
    // Their engine asked for it: this one starts again with the Chinese font alone.
    package::fonts_from_package();
    give(DROID);
    assert_eq!(mine.fonts_wanted(), none);
    mine.import_changes(&change).unwrap();
    assert_eq!(mine.fonts_wanted(), [NANUM]);
}
