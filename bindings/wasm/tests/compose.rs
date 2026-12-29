//! Pages made of words, an arrangement and a look: `arrangement.list`, `page.compose` and `page.recolor`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::diagnostics::Severity;
use serde_json::{Value, json};

/// Words with everything an arrangement may ask for.
fn words(language: &str) -> Value {
    if language == "zh" {
        json!({
            "title": "城市夜跑活动", "kicker": "本周六", "subtitle": "和两百个人一起，跑过七座桥",
            "details": ["7 月 12 日 20:00", "滨江公园南门集合", "五公里或十公里"], "action": "马上报名", "figure": "5折", "brand": "北岸跑团"
        })
    } else {
        json!({
            "title": "The city runs at night", "kicker": "This Saturday", "subtitle": "Two hundred people, seven bridges",
            "details": ["12 July, 20:00", "South gate of the park", "Five or ten kilometers"], "action": "Sign up", "figure": "50%", "brand": "Northbank"
        })
    }
}

/// What a square or a flat page has room for in letters that are read on a phone, with what an arrangement `needs`.
fn few(language: &str, needs: &Value) -> Value {
    let all = words(language);
    let mut few = json!({ "title": all["title"], "subtitle": all["subtitle"], "details": [all["details"][0]] });
    match needs.as_str() {
        Some("figure") => few["figure"] = all["figure"].clone(),
        Some("details") => few = json!({ "title": all["title"], "details": all["details"] }),
        _ => {}
    }
    few
}

fn some() -> Value {
    json!({ "title": "Autumn market", "subtitle": "Down by the river", "details": ["10 October"] })
}

fn listed(doc: &mut DesignDocument, kind: Option<&str>) -> Value {
    run(doc, "arrangement.list", kind.map_or_else(|| json!({}), |kind| json!({ "kind": kind })))
}

/// What is on the first page, and the brand colors.
fn texts(doc: &DesignDocument) -> Vec<String> {
    fn each(layers: &Value, all: &mut Vec<String>) {
        for layer in layers.as_array().into_iter().flatten() {
            all.extend(layer["text"].as_str().map(|text| text.replace('\n', " ")));
            each(&layer["layers"], all);
        }
    }
    let mut all = Vec::new();
    each(&doc.inspect().unwrap()["pages"][0]["layers"], &mut all);
    all
}

fn colors(doc: &DesignDocument) -> Vec<String> {
    let design = doc.inspect().unwrap();
    design["swatches"].as_array().unwrap().iter().map(|swatch| swatch["color"]["rgb"].as_str().unwrap().to_owned()).collect()
}

const HARVEST: [&str; 5] = ["#F6EFE2", "#23302A", "#1F5C45", "#E8742A", "#E7DABF"];
const SIGNAL: [&str; 5] = ["#F1EEE7", "#141414", "#C62E22", "#F2B705", "#DDD7CA"];

#[test]
fn every_arrangement_makes_a_page_that_can_be_read() {
    let list = listed(&mut new(100, 100), None);
    let photo = picture(1600, 1600);
    let looks: Vec<&str> = list["looks"].as_array().unwrap().iter().map(|look| look["id"].as_str().unwrap()).collect();
    let marks: Vec<&str> = list["marks"].as_array().unwrap().iter().map(|mark| mark["id"].as_str().unwrap()).collect();
    let arrangements = list["arrangements"].as_array().unwrap();
    assert_eq!((arrangements.len(), looks.len(), marks.len()), (26, 12, 32));
    let mut said = Vec::new();
    for (at, arrangement) in arrangements.iter().enumerate() {
        let kinds: Vec<&str> = arrangement["kinds"].as_array().unwrap().iter().map(|kind| kind.as_str().unwrap()).collect();
        let sizes: &[(u32, u32)] = match kinds[0] {
            "logo" => &[(1000, 1000), (600, 1200)],
            "card" => &[(1050, 600)],
            _ => &[(1080, 1440), (1080, 1920), (1080, 1080), (1200, 630)],
        };
        for (step, ((width, height), language)) in sizes.iter().flat_map(|size| [(size, "zh"), (size, "en")]).enumerate() {
            let mut doc = new(*width, *height);
            let is_page = !["logo", "card"].contains(&kinds[0]);
            let its = if is_page && height * 5 <= width * 6 { few(language, &arrangement["needs"]) } else { words(language) };
            let mut params = json!({
                "id": page(&doc), "arrangement": arrangement["id"], "look": looks[(at + step) % looks.len()], "words": its,
            });
            if arrangement["marked"] == true {
                params["mark"] = json!(marks[(at * 7 + step) % marks.len()]);
            }
            if arrangement["needs"] == "picture" {
                params["data"] = json!(photo);
            }
            let made = run(&mut doc, "page.compose", params);
            assert!(!made["ids"].as_array().unwrap().is_empty());
            for one in doc.check().iter().filter(|one| one.severity != Severity::Info) {
                said.push(format!("{} {width}x{height} {language}: {} {}", arrangement["id"], one.code, one.message));
            }
        }
    }
    assert!(said.is_empty(), "{}", said.join("\n"));
}

#[test]
fn every_arrangement_can_be_put_on_a_page_of_any_size() {
    let list = listed(&mut new(100, 100), None);
    let mut failed = Vec::new();
    // The shapes of screens and papers, and those no arrangement was drawn for.
    let sizes = [(1080, 1440), (1440, 1080), (1050, 600), (1920, 1080), (1584, 396), (2560, 200), (200, 2560), (600, 1800), (40, 40), (8000, 6000)];
    for (width, height) in sizes {
        for arrangement in list["arrangements"].as_array().unwrap() {
            let flag = |name: &str| arrangement[name] == true;
            for pictured in [false, true].into_iter().filter(|with| if *with { flag("pictured") } else { arrangement["needs"] != "picture" }) {
                let mut doc = new(width, height);
                let mut params = json!({ "id": page(&doc), "arrangement": arrangement["id"], "words": words("en") });
                if pictured {
                    params["data"] = json!(picture(40, 30));
                }
                if flag("marked") {
                    params["mark"] = json!("leaf");
                }
                if arrangement["needs"] == "sentence" {
                    params["words"] = json!({ "title": "One sentence that says it all" });
                }
                if let Err(error) = doc.execute("page.compose", params) {
                    failed.push(format!("{} {width}x{height} {pictured}: {error}", arrangement["id"]));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn an_arrangement_says_how_many_details_it_shows() {
    let sizes: Vec<Value> = serde_json::from_str(include_str!("../../../crates/engine/model/data/kinds.json")).unwrap();
    for size in sizes.iter().filter(|size| size["id"] != "logo") {
        let side = |name: &str| u32::try_from(size[name].as_u64().unwrap()).unwrap();
        let mut doc = new(side("width"), side("height"));
        let page = page(&doc);
        for arrangement in listed(&mut doc, size["id"].as_str())["arrangements"].as_array().unwrap() {
            let Some(most) = arrangement["details"].as_u64().and_then(|most| usize::try_from(most).ok()) else {
                assert_eq!(arrangement["needs"], "sentence");
                continue;
            };
            let mut composed = |count: usize| {
                let details: Vec<String> = (1..=count).map(|at| format!("Fact {at}")).collect();
                let mut params =
                    json!({ "id": page, "arrangement": arrangement["id"], "words": { "title": "One title", "figure": "50%", "details": details } });
                if arrangement["needs"] == "picture" {
                    params["data"] = json!(picture(400, 400));
                }
                run(&mut doc, "page.compose", params)
            };
            // The number has a place of its own or none on these, and that of a fact elsewhere.
            let own = usize::from(size["id"] != "card" && !["figure", "list"].contains(&arrangement["id"].as_str().unwrap()));
            let is_whole = |answer: &Value| !answer["leftOut"].as_array().into_iter().flatten().any(|name| name == "details");
            let all = composed(most - own);
            assert!(is_whole(&all), "{} on a {}: {all}", arrangement["id"], size["id"]);
            // A command takes no more than six.
            assert!(most == 6 || !is_whole(&composed(most - own + 1)), "{} on a {} has room for more than {most}", arrangement["id"], size["id"]);
        }
    }
}

#[test]
fn a_number_and_a_sender_are_said_wherever_the_words_go() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    for (id, figure) in [("sunrise", "Half price"), ("loud", "Half price"), ("label", "Half price"), ("figure", "50%")] {
        let words = json!({ "title": "New here", "figure": figure, "brand": "Corner Tea", "details": ["All week"] });
        let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": id, "look": "berry", "words": words }));
        assert!(made.get("leftOut").is_none(), "{id}: {made}");
        // Arranged another way the number is a number again.
        run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "figure" }));
        assert!(texts(&doc).contains(&figure.to_owned()), "{id}");
    }
    let words = json!({ "title": "Ada Lind", "subtitle": "Architect", "brand": "Northbank Studio", "details": ["+46 555 0100"] });
    for id in ["cardPlain", "cardCenter", "cardPattern"] {
        let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": id, "words": words }));
        assert!(made.get("leftOut").is_none(), "{id}: {made}");
    }
    // One that other words say is not said twice.
    let words = json!({ "title": "Flea market", "figure": "free", "details": ["Stands are free"] });
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "sunrise", "words": words }));
    assert_eq!((texts(&doc), made.get("leftOut")), (vec!["Flea market".to_owned(), "Stands are free".to_owned()], None));
}

#[test]
fn a_composed_page_says_its_words_and_is_one_step() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let before = doc.inspect().unwrap()["pages"].clone();
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "sunrise", "look": "harvest", "words": some() }));
    assert!(made.get("leftOut").is_none(), "{made}");
    let on_page: Vec<Value> = doc.inspect().unwrap()["pages"][0]["layers"].as_array().unwrap().iter().map(|layer| layer["id"].clone()).collect();
    assert_eq!(made["ids"], json!(on_page));
    assert_eq!(texts(&doc), ["Autumn market", "Down by the river", "10 October"]);
    assert_eq!(colors(&doc), HARVEST);
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(doc.inspect().unwrap()["pages"], before);
    assert_eq!(doc.inspect().unwrap()["swatches"], json!([]));
}

#[test]
fn words_without_room_are_named() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "quote", "look": "ivory", "words": words("en") }));
    assert_eq!(made["leftOut"], json!(["kicker", "subtitle", "action", "figure", "details"]));
}

#[test]
fn a_page_is_arranged_another_way_with_the_words_and_the_picture_it_has() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let first =
        json!({ "id": page, "arrangement": "gallery", "look": "lagoon", "words": some(), "data": picture(800, 600), "mimeType": "image/png" });
    run(&mut doc, "page.compose", first);
    let (said, worn) = (texts(&doc), colors(&doc));
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "photo" }));
    assert_eq!((texts(&doc), colors(&doc)), (said, worn));
    let layers = doc.inspect().unwrap()["pages"][0]["layers"].clone();
    assert!(layers.as_array().unwrap().iter().any(|layer| layer["kind"] == "image"), "{layers}");
    // One that shows no picture does not lose it without a word.
    let error = refused(&mut doc, "page.compose", json!({ "id": page, "arrangement": "loud" }));
    assert!(error.contains("shows no picture") && error.contains("gallery"), "{error}");
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "loud", "words": some() }));
}

#[test]
fn a_new_page_takes_the_colors_the_others_have() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": first, "arrangement": "bands", "look": "harvest", "words": some() }));
    // Alone in the design, the page may have other colors.
    run(&mut doc, "page.compose", json!({ "id": first, "arrangement": "bands", "look": "signal", "words": some() }));
    assert_eq!(colors(&doc), SIGNAL);
    let steps = json!([
        { "command": "page.insert", "params": { "width": 1080, "height": 1080 } },
        { "command": "page.compose", "params": { "id": "$0", "arrangement": "label", "look": "harvest", "words": some() } },
    ]);
    let second = id(&run(&mut doc, "edit.steps", json!({ "steps": steps }))["results"][0]);
    assert_eq!(colors(&doc), SIGNAL);
    run(&mut doc, "page.compose", json!({ "id": second, "arrangement": "label", "look": "harvest", "words": some(), "recolor": true }));
    assert_eq!(colors(&doc), HARVEST);
    run(&mut doc, "page.compose", json!({ "id": second, "arrangement": "label", "look": "signal", "words": some(), "recolor": false }));
    assert_eq!(colors(&doc), HARVEST);
    // The steps were one: the page goes with what is on it.
    for _ in 0..3 {
        run(&mut doc, "edit.undo", json!({}));
    }
    assert_eq!(doc.inspect().unwrap()["pages"].as_array().unwrap().len(), 1);
}

#[test]
fn pages_of_other_sizes_are_made_again() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "hills", "look": "meadow", "words": some() }));
    let square = id(&run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080, "name": "Square" })));
    let error = refused(&mut doc, "page.compose", json!({ "id": square, "arrangement": "bands", "words": some() }));
    assert!(error.contains("another size of") && error.contains(&page), "{error}");
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "words": { "title": "Winter market" } }));
    let pages = doc.inspect().unwrap()["pages"].clone();
    assert_eq!(pages.as_array().unwrap().len(), 2);
    assert_eq!((&pages[1]["name"], &pages[1]["source"], &pages[1]["size"]["height"]), (&json!("Square"), &json!(page), &json!(1080.0)));
    assert!(pages[1].to_string().contains("Winter"), "{pages}");
}

#[test]
fn colors_of_your_own_are_made_readable() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let pale = |rgb: &str| json!({ "rgb": rgb });
    let own = json!({ "paper": pale("#FFFFFF"), "ink": pale("#CCCCCC"), "main": pale("#DDDD99"), "accent": pale("#FF8800") });
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "sunrise", "look": "berry", "colors": own, "words": some() }));
    // The pale words are darker; the pale color of the brand stays, and the title is not written in it.
    let [paper, ink, main, accent, _] = colors(&doc).try_into().unwrap();
    assert_eq!([paper, main, accent], ["#FFFFFF", "#DDDD99", "#FF8800"]);
    assert_ne!(ink, "#CCCCCC");
    assert!(doc.check().iter().all(|one| one.severity == Severity::Info), "{:?}", doc.check());
}

#[test]
fn a_page_takes_other_colors_and_keeps_its_words() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "look": "harvest", "words": some() }));
    let before = doc.inspect().unwrap()["pages"][0]["layers"].clone();
    assert_eq!(run(&mut doc, "page.recolor", json!({ "id": page, "look": "signal" })), json!({}));
    assert_eq!(colors(&doc), SIGNAL);
    let names = |layers: &Value| layers.as_array().unwrap().iter().map(|layer| layer["id"].clone()).collect::<Vec<_>>();
    assert_eq!(names(&doc.inspect().unwrap()["pages"][0]["layers"]), names(&before));
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(colors(&doc), HARVEST);

    // A page that was made by hand gets the five colors, its largest words the main one.
    let (mut doc, made) = poster();
    let had = colors(&doc).len();
    run(&mut doc, "page.recolor", json!({ "id": made.page, "look": "lagoon", "language": "en" }));
    let design = doc.inspect().unwrap();
    let brand = &design["swatches"].as_array().unwrap()[had..];
    assert_eq!(brand.iter().map(|swatch| swatch["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Background", "Words", "Main", "Accent", "Quiet"]);
    assert_eq!(get(&mut doc, &made.title)["colorSwatch"], brand[2]["id"]);
    assert_eq!(get(&mut doc, &made.first)["colorSwatch"], brand[1]["id"]);
}

#[test]
fn what_an_arrangement_needs_is_asked_for() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let (revision, before) = (doc.revision(), doc.inspect().unwrap()["pages"].clone());
    for (more, said) in [
        (json!({ "arrangement": "sunrise" }), "`words` is required"),
        (json!({ "arrangement": "sunrise", "words": { "title": " " } }), "`words.title` is required"),
        (json!({ "arrangement": "sunrise", "words": { "title": "A", "text": "B" } }), "words.text"),
        (json!({ "arrangement": "sunset", "words": some() }), "sunrise, bands"),
        (json!({ "arrangement": "bands", "look": "brown", "words": some() }), "harvest, signal"),
        (json!({ "arrangement": "figure", "words": some() }), "`words.figure`"),
        (json!({ "arrangement": "list", "words": some() }), "at least 3 `words.details`"),
        (json!({ "arrangement": "logoAbove", "words": some() }), "give `mark`"),
        (json!({ "arrangement": "photo", "words": some() }), "shows a picture"),
        (json!({ "arrangement": "hills", "words": some(), "data": picture(80, 80) }), "shows no picture"),
        (json!({ "arrangement": "photo", "words": some(), "data": "bm8gcGljdHVyZQ==" }), "is no picture"),
        (json!({ "arrangement": "bands", "words": { "title": "A", "details": ["1", "2", "3", "4", "5", "6", "7"] } }), "6 is the most"),
        (json!({ "arrangement": "bands", "words": some(), "colors": { "paper": { "rgb": "#FFFFFF" } } }), "`colors.ink` is required"),
    ] {
        let mut params = more;
        params["id"] = json!(page);
        let error = refused(&mut doc, "page.compose", params.clone());
        assert!(error.contains(said), "{params}: {error}");
        assert_eq!(doc.inspect().unwrap()["pages"], before);
    }
    assert!(refused(&mut doc, "page.recolor", json!({ "id": page })).contains("`look` or `colors`"));
    assert_eq!((doc.revision(), colors(&doc).len()), (revision, 0));
}

#[test]
fn the_list_can_be_asked_for_one_kind() {
    let mut doc = new(100, 100);
    let ids = |list: &Value| list.as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let cards = listed(&mut doc, Some("card"));
    assert_eq!(ids(&cards["arrangements"]), ["cardPlain", "cardCenter", "cardPattern"]);
    assert!(cards.get("marks").is_none());
    let logos = listed(&mut doc, Some("logo"));
    assert!(ids(&logos["arrangements"]).iter().all(|id| id.starts_with("logo")) && !ids(&logos["marks"]).is_empty());
}
