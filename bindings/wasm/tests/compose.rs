//! Pages made of words, an arrangement and a look: `arrangement.list`, `page.compose` and `page.recolor`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeSet;

use common::*;
use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kit::diagnostics::{Diagnostic, Severity};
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
    texts_on(doc, 0)
}

fn texts_on(doc: &DesignDocument, page: usize) -> Vec<String> {
    fn each(layers: &Value, all: &mut Vec<String>) {
        for layer in layers.as_array().into_iter().flatten() {
            all.extend(layer["text"].as_str().map(|text| text.replace('\n', " ")));
            each(&layer["layers"], all);
        }
    }
    let mut all = Vec::new();
    each(&doc.inspect().unwrap()["pages"][page]["layers"], &mut all);
    all
}

fn colors(doc: &DesignDocument) -> Vec<String> {
    let design = doc.inspect().unwrap();
    design["swatches"].as_array().unwrap().iter().map(|swatch| swatch["color"]["rgb"].as_str().unwrap().to_owned()).collect()
}

const HARVEST: [&str; 5] = ["#F6EFE2", "#23302A", "#1F5C45", "#E8742A", "#E7DABF"];
const SVG: &str =
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><rect x="20" y="20" width="90" height="60" fill="#C8102E"/></svg>"##;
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

fn pages(doc: &DesignDocument) -> Vec<Value> {
    doc.inspect().unwrap()["pages"].as_array().unwrap().clone()
}

fn ids_on(doc: &DesignDocument, page: usize) -> Vec<Value> {
    pages(doc)[page]["layers"].as_array().unwrap().iter().map(|layer| layer["id"].clone()).collect()
}

fn opened_again(doc: &DesignDocument) -> DesignDocument {
    DesignDocument::open("Design.kdesign", &doc.save(None).unwrap()).unwrap()
}

#[test]
fn a_page_that_was_worked_on_stays_and_the_design_goes_on_a_new_one() {
    let (mut doc, made) = poster();
    let before = pages(&doc);
    let words = json!({ "id": made.page, "arrangement": "bands", "look": "harvest", "words": { "title": "Winter market" } });
    let first = run(&mut doc, "page.compose", words.clone());
    let there = pages(&doc);
    assert_eq!((there.len(), &there[0], &there[1]["id"]), (2, &before[0], &first["id"]));
    assert_eq!((&first["ids"], &there[1]["size"]), (&json!(ids_on(&doc, 1)), &before[0]["size"]));
    // It is one step, and what was made is still as it was made: the next design takes its place.
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(pages(&doc), before);
    let second = id(&run(&mut doc, "page.compose", words));
    let again = |doc: &mut DesignDocument, title: &str| {
        id(&run(doc, "page.compose", json!({ "id": second, "arrangement": "sunrise", "look": "harvest", "words": { "title": title } })))
    };
    assert_eq!((again(&mut doc, "Spring market"), pages(&doc).len()), (second.clone(), 2));

    // Any change counts, and none is told by how many layers or letters there are.
    let layer = pages(&doc)[1]["layers"][0].clone();
    let moved = json!({ "ids": [layer["id"]], "frame": { "x": layer["frame"]["x"].as_f64().unwrap() + 1.0 } });
    let title = json!({ "text": "Spring", "replacement": "Autumn", "all": true });
    let ground = json!({ "id": second, "fill": { "color": { "rgb": "#FFFFFF" } } });
    for (command, params) in [("layer.set", moved), ("edit.replace", title), ("page.set", ground)] {
        run(&mut doc, command, params);
        let worked = pages(&doc);
        assert_ne!(again(&mut doc, "Harbour market"), second, "{command}");
        let there = pages(&doc);
        assert_eq!((there.len(), &there[..2]), (3, &worked[..]), "{command}");
        // Without the change the page is as it was made.
        run(&mut doc, "edit.undo", json!({}));
        run(&mut doc, "edit.undo", json!({}));
        assert_eq!((again(&mut doc, "Spring market"), pages(&doc).len()), (second.clone(), 2), "{command}");
    }

    // Nothing in a file says that a page is as it was made.
    let mut doc = opened_again(&doc);
    let there = pages(&doc);
    assert_ne!(again(&mut doc, "Summer market"), second);
    assert_eq!(pages(&doc)[..2], there[..]);
}

#[test]
fn what_a_person_added_stays_when_a_page_is_arranged_another_way() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let given = json!({ "id": page, "arrangement": "gallery", "look": "lagoon", "words": some(), "data": picture(800, 600) });
    let made = run(&mut doc, "page.compose", given);
    assert!(made.get("kept").is_none(), "{made}");
    let at = |x: u32| json!({ "x": x, "y": 40, "width": 120, "height": 120 });
    let mut own = Vec::new();
    for (command, params) in [
        ("code.add", json!({ "parent": page, "text": "https://market.town", "frame": { "x": 40, "y": 40, "width": 160 } })),
        ("shape.add", json!({ "parent": page, "geometry": { "preset": "star5" }, "frame": at(300), "fill": red() })),
        ("image.add", json!({ "parent": page, "data": picture(40, 40), "frame": at(500) })),
        ("text.add", json!({ "parent": page, "text": "Sold out", "frame": { "x": 700, "y": 40, "width": 200 } })),
    ] {
        own.push(id(&run(&mut doc, command, params)));
    }
    let had: Vec<Value> = own.iter().map(|layer| get(&mut doc, layer)).collect();
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "photo" }));
    assert_eq!((pages(&doc).len(), &made["id"], &made["kept"]), (1, &json!(page), &json!(own)));
    assert_eq!(own.iter().map(|layer| get(&mut doc, layer)).collect::<Vec<_>>(), had);
    // They lie in front of the new layers, as they lay in front of the old ones.
    let (new, there) = (made["ids"].as_array().unwrap(), ids_on(&doc, 0));
    assert_eq!((&there[..new.len()], &there[new.len()..]), (&new[..], &had.iter().map(|layer| layer["id"].clone()).collect::<Vec<_>>()[..]));
    assert_eq!(texts(&doc).iter().filter(|text| *text == "Autumn market").count(), 1);
    // The page has work on it still: a design with other words goes on a page of its own.
    let there = pages(&doc);
    let other = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "words": some() }));
    assert_ne!(other["id"], json!(page));
    assert_eq!(pages(&doc)[0], there[0]);
}

#[test]
fn what_lies_in_a_frame_that_goes_stays_where_it_was() {
    let mut doc = new(1050, 600);
    let page = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "cardPattern", "look": "harvest", "words": some() }));
    let is_free = |layer: &&Value| layer["kind"] == "frame" && layer.get("layout").is_none();
    let held = pages(&doc)[0]["layers"].as_array().unwrap().iter().find(is_free).unwrap().clone();
    let star =
        json!({ "parent": held["id"], "geometry": { "preset": "star5" }, "frame": { "x": 10, "y": 20, "width": 90, "height": 90 }, "fill": red() });
    let star = id(&run(&mut doc, "shape.add", star));
    let holder = frame(&mut doc, held["id"].as_str().unwrap());
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "cardPlain" }));
    assert_eq!(made["kept"], json!([star]));
    assert!(ids_on(&doc, 0).contains(&json!(star)) && !ids_on(&doc, 0).contains(&held["id"]));
    assert_eq!(frame(&mut doc, &star), [holder[0] + 10.0, holder[1] + 20.0, 90.0, 90.0]);
}

#[test]
fn a_page_made_by_hand_keeps_every_word_when_it_is_arranged() {
    let (mut doc, made) = poster();
    for at in 1..=9 {
        run(&mut doc, "text.add", json!({ "parent": made.page, "text": format!("Stand {at}"), "fontSize": 20, "frame": { "x": 700, "y": at * 40 } }));
    }
    let before = pages(&doc);
    let answer = run(&mut doc, "page.compose", json!({ "id": made.page, "arrangement": "bands", "look": "harvest" }));
    let there = pages(&doc);
    assert_eq!((there.len(), &there[0], &there[1]["id"]), (2, &before[0], &answer["id"]));
    assert!(there[1].to_string().contains("Autumn market"), "{}", there[1]);
    assert!(answer["leftOut"].as_array().unwrap().contains(&json!("details")), "{answer}");
}

#[test]
fn what_is_hidden_stays_hidden() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let secret = |doc: &mut DesignDocument| {
        let frame = id(&run(doc, "frame.add", json!({ "parent": page, "name": "Later", "frame": { "x": 0, "y": 0, "width": 400, "height": 400 } })));
        // It says of itself that it is shown.
        run(doc, "text.add", json!({ "parent": frame, "text": "Closing down sale", "fontSize": 300 }));
        run(doc, "layer.set", json!({ "ids": [frame], "hidden": true }));
        frame
    };
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "look": "harvest", "words": some() }));
    let frame = secret(&mut doc);
    let had = get(&mut doc, &frame);
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "sunrise" }));
    assert_eq!((&made["kept"], get(&mut doc, &frame)), (&json!([frame]), had));
    assert_eq!(texts(&doc).iter().filter(|text| *text == "Closing down sale").count(), 1);

    // Nor does a page that was made by hand say it on the new one.
    let mut doc = new(1080, 1440);
    let page = crate::page(&doc);
    let frame = id(&run(&mut doc, "frame.add", json!({ "parent": page, "frame": { "x": 0, "y": 0, "width": 400, "height": 400 } })));
    run(&mut doc, "text.add", json!({ "parent": frame, "text": "Closing down sale", "fontSize": 300 }));
    run(&mut doc, "layer.set", json!({ "ids": [frame], "hidden": true }));
    run(&mut doc, "text.add", json!({ "parent": page, "text": "Autumn market", "fontSize": 90 }));
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "look": "harvest" }));
    // Its title is set in two lines.
    let new = pages(&doc)[1].to_string().replace("\\n", " ");
    assert!(new.contains("Autumn market") && !new.contains("Closing down"), "{new}");
}

#[test]
fn a_page_of_another_size_that_was_worked_on_stays() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "hills", "look": "meadow", "words": some() }));
    let size = |name: &str, side: u32| json!({ "id": page, "width": side, "height": side, "name": name });
    let square = id(&run(&mut doc, "page.adapt", size("Square", 1080)));
    let small = id(&run(&mut doc, "page.adapt", size("Small", 640)));
    run(
        &mut doc,
        "shape.add",
        json!({ "parent": square, "geometry": { "preset": "star5" }, "frame": { "x": 40, "y": 40, "width": 90, "height": 90 }, "fill": red() }),
    );
    let drawn = |doc: &mut DesignDocument, page: &str| run(doc, "file.render", json!({ "target": { "objectId": page } }))["png"].clone();
    let had = drawn(&mut doc, &square);
    // Other words go on a page of their own: the ones that are there would change this size too.
    let there = pages(&doc);
    let other = id(&run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "words": { "title": "Winter market" } })));
    assert_eq!((pages(&doc).len(), &pages(&doc)[0]), (4, &there[0]));
    run(&mut doc, "edit.undo", json!({}));
    assert!(other != page);
    // Arranged another way, the size that was worked on looks as it did and is a page of its own; the other is made again.
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands" }));
    assert_eq!((&made["id"], &made["kept"]), (&json!(page), &json!([square])));
    assert_eq!(drawn(&mut doc, &square), had);
    let there = pages(&doc);
    let named = |name: &str| there.iter().find(|page| page["name"] == name).unwrap();
    assert!(named("Square").get("source").is_none(), "{there:?}");
    assert_eq!((&named("Small")["source"], there.len()), (&json!(page), 3));
    assert_ne!(named("Small")["id"], json!(small));
}

/// What a layer is called and which color it has does not say who made it, and the file does not either.
#[test]
fn a_design_that_was_opened_is_a_persons_own() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let first = json!({ "id": page, "arrangement": "photo", "look": "harvest", "words": some(), "data": picture(400, 400) });
    run(&mut doc, "page.compose", first);
    // As a person draws them: a star of a brand color that is called what it was called for them, and a shade.
    let main = doc.inspect().unwrap()["swatches"][2]["id"].clone();
    let at = |x: u32| json!({ "x": x, "y": 40, "width": 90, "height": 90 });
    let star = json!({ "parent": page, "geometry": { "preset": "star5" }, "frame": at(40), "fillSwatch": main });
    let stops = json!([{ "position": 0, "color": { "rgb": "#000000" } }, { "position": 1, "color": { "rgb": "#000000", "alpha": 0 } }]);
    let shade = json!({ "parent": page, "name": "Shade", "frame": at(200), "fill": { "gradient": { "angle": 90, "stops": stops } } });
    let own = [star, shade].map(|shape| id(&run(&mut doc, "shape.add", shape)));
    assert_eq!(get(&mut doc, &own[0])["name"], "Shape");

    let mut doc = opened_again(&doc);
    let (there, bare) = (pages(&doc), json!({ "id": page, "arrangement": "gallery" }));
    assert_eq!(doc.page_made(&page, &json!({})).unwrap()["composed"], false);
    let made = run(&mut doc, "page.compose", bare);
    assert_ne!(made["id"], json!(page));
    assert_eq!((pages(&doc).len(), &pages(&doc)[0]), (2, &there[0]));
    assert!(texts_on(&doc, 1).contains(&"Autumn market".to_owned()), "{:?}", texts_on(&doc, 1));

    // An SVG has no other page. While it is open what was made is known, and once more it is not.
    let mut doc = DesignDocument::open("Harbour.svg", SVG.as_bytes()).unwrap();
    let page = crate::page(&doc);
    let ids = ids_on(&doc, 0);
    run(&mut doc, "edit.delete", json!({ "ids": ids }));
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "look": "harvest", "words": some() }));
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "sunrise" }));
    let mut doc = DesignDocument::open("Harbour.svg", &doc.save(None).unwrap()).unwrap();
    let (page, there) = (crate::page(&doc), pages(&doc));
    assert_eq!(doc.page_made(&page, &json!({})).unwrap()["composed"], false);
    let error = refused(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "look": "harvest" }));
    assert!(error.contains("edit.delete"), "{error}");
    assert_eq!(pages(&doc), there);
}

/// A page that was only made another size was worked on. The size a design is to have comes with it, so it is given to the
/// page that is replaced and to no other.
#[test]
fn a_page_that_was_made_another_size_stays() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let compose = |arrangement: &str, title: &str, (width, height): (u32, u32)| json!({ "id": page, "arrangement": arrangement, "look": "harvest", "words": { "title": title }, "width": width, "height": height });
    let size = |doc: &DesignDocument, at: usize| pages(doc)[at]["size"].clone();
    let is = |width: f64, height: f64| json!({ "width": width, "height": height });
    // One that is as it was made is replaced, and has the size of the new design.
    run(&mut doc, "page.compose", compose("bands", "Autumn market", (1080, 1440)));
    assert_eq!(run(&mut doc, "page.compose", compose("bands", "Winter market", (1080, 1080)))["id"], json!(page));
    assert_eq!((pages(&doc).len(), size(&doc, 0)), (1, is(1080.0, 1080.0)));
    run(&mut doc, "page.set", json!({ "id": page, "width": 1080, "height": 700 }));
    let there = pages(&doc);
    let made = run(&mut doc, "page.compose", compose("bands", "Spring market", (1080, 1920)));
    assert_eq!((pages(&doc).len(), &pages(&doc)[0], &made["id"]), (2, &there[0], &pages(&doc)[1]["id"]));
    assert_eq!(size(&doc, 1), is(1080.0, 1920.0));
    // Without the change it is as it was made.
    run(&mut doc, "edit.undo", json!({}));
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(run(&mut doc, "page.compose", compose("sunrise", "Spring market", (1080, 1440)))["id"], json!(page));
    let error = refused(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands", "words": some(), "width": 600 }));
    assert!(error.contains("given together"), "{error}");

    // So does one that follows it.
    let square = id(&run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080, "name": "Square" })));
    run(&mut doc, "page.set", json!({ "id": square, "width": 1080, "height": 700 }));
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands" }));
    assert_eq!((&made["id"], &made["kept"]), (&json!(page), &json!([square])));
    let square = pages(&doc).into_iter().find(|one| one["id"] == json!(square)).unwrap();
    assert_eq!(square["size"], is(1080.0, 700.0));
}

/// Two prices that are the same: the one that is meant is told by its layer.
#[test]
fn a_text_that_is_wanted_otherwise_is_told_by_its_layer() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let mut text = |text: &str, size: u32, y: u32| {
        id(&run(&mut doc, "text.add", json!({ "parent": page, "text": text, "fontSize": size, "frame": { "x": 40, "y": y } })))
    };
    let ids = [("Menu", 90, 40), ("All day", 50, 200), ("$5", 30, 300), ("$5", 30, 400)].map(|(words, size, y)| text(words, size, y));
    let words = |wanted: Value| doc.page_made(&page, &wanted).unwrap()["words"].clone();
    let said = |title: &str, details: &[&str]| json!({ "title": title, "subtitle": "All day", "details": details });
    assert_eq!(words(json!({})), said("Menu", &["$5", "$5"]));
    assert_eq!(words(json!({ &ids[3]: "$7" })), said("Menu", &["$5", "$7"]));
    assert_eq!(words(json!({ &ids[2]: "$7", &ids[0]: "Lunch" })), said("Lunch", &["$7", "$5"]));
    assert_eq!(words(json!({ &ids[2]: null })), said("Menu", &["$5"]));
    let all = json!({ &ids[0]: null, &ids[1]: null, &ids[2]: null, &ids[3]: null });
    let print = |wanted: Value| doc.page_made(&page, &wanted).unwrap()["print"].clone();
    assert_eq!((words(all.clone()), print(all)), (json!(null), print(json!({}))));
}

/// A group is a person's, whatever was put in it: it goes on with its look and with what else is in it.
#[test]
fn a_group_that_a_person_made_stays() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "label", "look": "harvest", "words": some() }));
    let circle = pages(&doc)[0]["layers"].as_array().unwrap().iter().find(|layer| layer["kind"] == "shape").unwrap()["id"].clone();
    let star = json!({ "parent": page, "geometry": { "preset": "star5" }, "frame": { "x": 40, "y": 40, "width": 90, "height": 90 }, "fill": red() });
    let star = id(&run(&mut doc, "shape.add", star));
    let group = id(&run(&mut doc, "arrange.group", json!({ "ids": [circle, star], "name": "Corner" })));
    run(&mut doc, "layer.set", json!({ "ids": [group], "opacity": 0.3 }));
    let bounds = |doc: &mut DesignDocument| get(doc, &star)["bounds"].clone();
    let had = bounds(&mut doc);
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands" }));
    assert_eq!((&made["id"], &made["kept"]), (&json!(page), &json!([group])));
    let there = get(&mut doc, &group);
    assert_eq!((&there["name"], &there["opacity"], &there["layers"]), (&json!("Corner"), &json!(0.3), &json!([star])));
    assert_eq!((bounds(&mut doc), ids_on(&doc, 0).last()), (had, Some(&json!(group))));
}

/// A frame that is as large as what is in it goes when a person deletes the last layer there. When that layer goes with
/// the design, the frame is still the person's, whether it lies in a group, on the page or in what goes as well.
#[test]
fn a_frame_that_a_person_made_stays_when_it_is_emptied() {
    for lies_in in ["group", "page", "design"] {
        let mut doc = new(1080, 1440);
        let page = page(&doc);
        run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "label", "look": "harvest", "words": some() }));
        let made = |kind: &str| pages(&doc)[0]["layers"].as_array().unwrap().iter().find(|layer| layer["kind"] == kind).unwrap()["id"].clone();
        let (circle, column) = (made("shape"), made("frame"));
        let frame = json!({
            "parent": page, "name": "Shelf", "frame": { "x": 60, "y": 60, "width": 300 }, "fill": red(),
            "corners": { "topLeft": 16, "topRight": 16, "bottomRight": 16, "bottomLeft": 16 },
            "layout": { "direction": "vertical", "gap": 12, "padding": { "left": 8, "top": 8, "right": 8, "bottom": 8 } },
        });
        let frame = id(&run(&mut doc, "frame.add", frame));
        run(&mut doc, "layer.move", json!({ "ids": [circle], "parent": frame }));
        if lies_in == "design" {
            run(&mut doc, "layer.move", json!({ "ids": [frame], "parent": column }));
        }
        let star =
            json!({ "parent": page, "geometry": { "preset": "star5" }, "frame": { "x": 700, "y": 40, "width": 90, "height": 90 }, "fill": red() });
        let star = id(&run(&mut doc, "shape.add", star));
        let mut stays = BTreeSet::from([frame.clone(), star.clone()]);
        if lies_in == "group" {
            stays = BTreeSet::from([id(&run(&mut doc, "arrange.group", json!({ "ids": [frame, star] })))]);
        }
        let look = |doc: &mut DesignDocument| {
            let there = get(doc, &frame);
            ["name", "fill", "corners", "layout", "sizing"].map(|field| there[field].clone())
        };
        let had = look(&mut doc);
        assert_eq!((&had[0], &had[4]["vertical"], &get(&mut doc, &frame)["layers"]), (&json!("Shelf"), &json!("hug"), &json!([circle])));
        assert!(had.iter().all(|value| !value.is_null()), "{had:?}");

        let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands" }));
        let kept = made["kept"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_owned()).collect();
        assert_eq!((&made["id"], stays), (&json!(page), kept), "{lies_in}");
        assert_eq!((look(&mut doc), &get(&mut doc, &frame)["layers"]), (had, &json!([])), "{lies_in}");
        assert!(!json!(pages(&doc)).to_string().contains(circle.as_str().unwrap()), "{lies_in}");
        // When a person deletes the last layer there, it goes as before.
        let last = id(&run(&mut doc, "shape.add", json!({ "parent": frame, "frame": { "width": 40, "height": 40 } })));
        run(&mut doc, "edit.delete", json!({ "ids": [last] }));
        assert!(!json!(pages(&doc)).to_string().contains(&frame), "{lies_in}");
    }
}

/// What an undo took back is not what the page was made of, also when the page was changed since.
#[test]
fn words_of_a_design_that_was_undone_do_not_come_back() {
    let (mut doc, page) = {
        let doc = new(1000, 1000);
        let page = page(&doc);
        (doc, page)
    };
    let compose = |arrangement: &str, words: Value| json!({ "id": page, "arrangement": arrangement, "look": "harvest", "words": words });
    run(&mut doc, "page.compose", compose("label", some()));
    let mut words = some();
    words["action"] = json!("Private sale Monday");
    let made = run(&mut doc, "page.compose", compose("logoWord", words));
    assert!(made["leftOut"].as_array().unwrap().contains(&json!("action")), "{made}");
    run(&mut doc, "edit.undo", json!({}));
    let star = json!({ "parent": page, "geometry": { "preset": "star5" }, "frame": { "x": 40, "y": 40, "width": 90, "height": 90 }, "fill": red() });
    run(&mut doc, "shape.add", star);
    assert_eq!(doc.page_made(&page, &json!({})).unwrap()["words"], some());
    let made = run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "bands" }));
    assert_eq!(made["id"], json!(page));
    assert!(!texts(&doc).contains(&"Private sale Monday".to_owned()), "{:?}", texts(&doc));
}

#[test]
fn an_svg_with_work_on_it_is_not_replaced() {
    with_fonts();
    let mut doc = DesignDocument::open("Harbour.svg", SVG.as_bytes()).unwrap();
    let (page, before) = (page(&doc), pages(&doc));
    let words = json!({ "id": page, "arrangement": "bands", "look": "harvest", "words": some() });
    let error = refused(&mut doc, "page.compose", words.clone());
    assert!(error.contains("edit.delete") && error.contains(".kdesign"), "{error}");
    assert_eq!(pages(&doc), before);
    let ids = ids_on(&doc, 0);
    run(&mut doc, "edit.delete", json!({ "ids": ids }));
    assert_eq!(run(&mut doc, "page.compose", words.clone())["id"], json!(page));
    assert_eq!(run(&mut doc, "page.compose", words)["id"], json!(page));
}

#[test]
fn a_page_of_any_size_is_done() {
    let list = listed(&mut new(100, 100), None);
    let said = "a\nb\nc";
    let words = json!({
        "title": "One\ntwo\nthree", "kicker": said, "subtitle": said, "details": [said, "Second line of it", "三行\n文字\n在此"],
        "action": said, "figure": "5\n0", "brand": said,
    });
    for side in 1..=40 {
        for (width, height) in [(side, side), (side, 40), (40, side), (side, 20_000), (20_000, side)] {
            for arrangement in list["arrangements"].as_array().unwrap() {
                let mut doc = new(width, height);
                let mut params = json!({ "id": page(&doc), "arrangement": arrangement["id"], "look": "harvest", "words": words, "mark": "leaf" });
                if arrangement["needs"] == "picture" {
                    params["data"] = json!(picture(4, 4));
                }
                // That it ends is what is asked here.
                let _ = doc.execute("page.compose", params);
            }
        }
    }
}

#[test]
fn a_price_stays_a_price() {
    let mut doc = new(1080, 1440);
    let page = page(&doc);
    let words = json!({ "title": "$0", "kicker": "$5", "subtitle": "$3", "details": ["$1", "$20"], "figure": "$2" });
    run(&mut doc, "page.compose", json!({ "id": page, "arrangement": "figure", "look": "harvest", "words": words }));
    let there = texts(&doc);
    for price in ["$0", "$3", "$1", "$20", "$5", "$2"] {
        assert!(there.contains(&price.to_owned()), "{price}: {there:?}");
    }
}

#[test]
fn a_page_without_the_brand_colors_takes_others_alone() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": first, "arrangement": "bands", "look": "harvest", "words": some() }));
    let second = id(&run(&mut doc, "page.insert", json!({ "width": 600, "height": 600 })));
    let title = id(&run(&mut doc, "text.add", json!({ "parent": second, "text": "Made by hand", "fontSize": 80 })));
    let small =
        id(&run(&mut doc, "text.add", json!({ "parent": second, "text": "On a page of its own", "fontSize": 30, "frame": { "x": 0, "y": 200 } })));
    let there = pages(&doc);
    run(&mut doc, "page.recolor", json!({ "id": second, "look": "signal" }));
    assert_eq!((colors(&doc), &pages(&doc)[0]), (HARVEST.map(str::to_owned).to_vec(), &there[0]));
    assert_eq!(pages(&doc)[1]["fill"]["color"]["rgb"], SIGNAL[0]);
    assert_eq!([title, small].map(|layer| get(&mut doc, &layer)["color"]["rgb"].clone()), [json!(SIGNAL[2]), json!(SIGNAL[1])]);
    // A page that has them changes them for all that have them.
    run(&mut doc, "page.recolor", json!({ "id": first, "look": "signal" }));
    assert_eq!(colors(&doc), SIGNAL);
}

/// A page that was composed is composed at another size too: it keeps its margins, its large title and its reading
/// order there, and every word follows the first page's.
#[test]
fn another_size_of_a_composed_page_is_composed_as_well() {
    let list = listed(&mut new(100, 100), None);
    let photo = picture(1600, 1600);
    let mut said = Vec::new();
    for arrangement in list["arrangements"].as_array().unwrap() {
        let kinds = arrangement["kinds"].as_array().unwrap();
        if kinds.iter().any(|kind| kind == "logo" || kind == "card") {
            continue;
        }
        let mut doc = new(1080, 1440);
        let first = page(&doc);
        let mut params = json!({ "id": first, "arrangement": arrangement["id"], "look": "harvest", "words": few("en", &arrangement["needs"]) });
        if arrangement["needs"] == "picture" {
            params["data"] = json!(photo);
        }
        run(&mut doc, "page.compose", params);
        for (width, height) in [(1080, 1080), (1080, 1920), (1200, 630)] {
            run(&mut doc, "page.adapt", json!({ "id": first, "width": width, "height": height }));
        }
        let name = &arrangement["id"];
        let is_detached = |one: &Diagnostic| one.code == "design.detached-from-source";
        for one in doc.check().iter().filter(|one| one.severity != Severity::Info || is_detached(one)) {
            said.push(format!("{name}: {} {}", one.code, one.message));
        }
        let title = pages(&doc)[0]["layers"].as_array().unwrap().iter().find_map(titled).unwrap();
        run(&mut doc, "text.set", json!({ "id": title, "text": "Another title" }));
        for at in 0..4 {
            let words = texts_on(&doc, at);
            if words.iter().filter(|text| *text == "Another title").count() != 1 {
                said.push(format!("{name}: page {at} says {words:?}"));
            }
            assert_eq!(pages(&doc)[at]["source"].as_str(), (at > 0).then_some(first.as_str()), "{name}");
        }
        // Words that are said on one size alone are told.
        let title = pages(&doc)[1]["layers"].as_array().unwrap().iter().find_map(titled).unwrap();
        run(&mut doc, "text.set", json!({ "id": title, "text": "Here alone" }));
        if doc.check().iter().filter(|one| is_detached(one) && one.message.contains("text")).count() != 1 {
            said.push(format!("{name}: words of one size are not told"));
        }
    }
    assert!(said.is_empty(), "{}", said.join("\n"));
}

/// A title that is set in two parts on another size is not in one part that follows and one that does not.
#[test]
fn a_title_that_breaks_otherwise_on_another_size_follows() {
    let mut doc = new(1920, 500);
    let first = page(&doc);
    let compose = |arrangement: &str| json!({ "id": first, "arrangement": arrangement, "look": "harvest", "words": { "title": "Autumn market" } });
    run(&mut doc, "page.compose", compose("label"));
    run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1440, "name": "Tall" }));
    assert_eq!(texts(&doc), ["Autumn market"]);
    let title = pages(&doc)[0]["layers"].as_array().unwrap().iter().find_map(titled).unwrap();
    run(&mut doc, "text.set", json!({ "id": title, "text": "Winter fair" }));
    assert_eq!((texts_on(&doc, 0), texts_on(&doc, 1)), (vec!["Winter fair".to_owned()], vec!["Winter fair".to_owned()]));
    // A look that is meant to be there is not told; words of its own are, also then.
    let own = pages(&doc)[1]["layers"].as_array().unwrap().iter().find_map(titled).unwrap();
    let detached = |doc: &DesignDocument| -> Vec<String> {
        doc.check().iter().filter(|one| one.code == "design.detached-from-source").map(|one| one.message.clone()).collect()
    };
    run(&mut doc, "layer.set", json!({ "ids": [own], "opacity": 0.5, "ignoredChecks": ["design.detached-from-source"] }));
    assert_eq!(detached(&doc), Vec::<String>::new());
    run(&mut doc, "text.set", json!({ "id": own, "text": "Here alone" }));
    let told = detached(&doc);
    assert!(told.len() == 1 && told[0].contains("has text of its own"), "{told:?}");
    for _ in 0..3 {
        run(&mut doc, "edit.undo", json!({}));
    }
    // Nobody worked on it, so it is made again with the first.
    let made = run(&mut doc, "page.compose", compose("bands"));
    assert_eq!((&made["id"], made.get("kept"), pages(&doc).len()), (&json!(first), None, 2));
    assert_eq!(pages(&doc)[1]["source"], json!(first));
}

/// The id of the title in a layer or within it.
fn titled(layer: &Value) -> Option<String> {
    if layer["name"] == "Title" {
        return layer["id"].as_str().map(str::to_owned);
    }
    layer["layers"].as_array()?.iter().find_map(titled)
}

/// What a person put on the page has to come along, which an arrangement knows nothing of.
#[test]
fn another_size_of_a_page_with_layers_of_its_own_has_them_too() {
    let mut doc = new(1080, 1440);
    let first = page(&doc);
    run(&mut doc, "page.compose", json!({ "id": first, "arrangement": "sunrise", "words": some() }));
    run(
        &mut doc,
        "code.add",
        json!({ "parent": first, "name": "Tickets", "text": "https://kition.ai", "frame": { "x": 800, "y": 1100, "width": 200 } }),
    );
    let square = run(&mut doc, "page.adapt", json!({ "id": first, "width": 1080, "height": 1080 }));
    assert_eq!(square["id"], pages(&doc)[1]["id"]);
    let names = |at: usize| pages(&doc)[at]["layers"].as_array().unwrap().iter().map(|layer| layer["name"].clone()).collect::<Vec<_>>();
    assert_eq!(names(0), names(1));
    assert!(names(1).contains(&json!("Tickets")));
}
