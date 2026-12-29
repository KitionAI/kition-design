//! What each command does to a design, asked the way agents and the editor ask.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::*;
use kition_kit::KitDocument;
use serde_json::json;

#[test]
fn a_text_is_as_large_as_its_words_or_breaks_in_its_box() {
    let mut doc = new(1080, 1080);
    let page = page(&doc);
    let one = run(
        &mut doc,
        "text.add",
        json!({ "parent": page, "text": "Hello wide world", "fontFamily": "Inter", "fontSize": 80, "frame": { "x": 40, "y": 40 } }),
    );
    let (width, height) = (one["frame"]["width"].as_f64().unwrap(), one["frame"]["height"].as_f64().unwrap());
    assert!((500.0..800.0).contains(&width), "{one}");
    let two = run(
        &mut doc,
        "text.add",
        json!({ "parent": page, "text": "Hello wide world", "fontFamily": "Inter", "fontSize": 80, "frame": { "x": 40, "y": 300, "width": 400 } }),
    );
    assert_eq!(two["frame"]["width"], 400.0);
    assert_eq!(two["frame"]["height"].as_f64().unwrap(), height * 2.0, "two lines");
    let layer = id(&two);
    assert_eq!(get(&mut doc, &layer)["drawn"]["lines"], 2);
    // A height of its own stays, whatever the words are.
    assert_eq!(run(&mut doc, "text.set", json!({ "id": layer, "frame": { "height": 50 } }))["frame"]["height"], 50.0);
    assert_eq!(
        run(&mut doc, "text.set", json!({ "id": layer, "sizing": { "horizontal": "fixed", "vertical": "hug" }, "text": "Hi" }))["frame"]["height"],
        height
    );
}

#[test]
fn a_frame_lays_out_its_layers_and_grows_with_them() {
    let (mut doc, made) = poster();
    let [_, _, width, height] = frame(&mut doc, &made.card);
    let [x, y, inner, line] = frame(&mut doc, &made.first);
    assert_eq!((width, x, y, inner), (600.0, 32.0, 32.0, 536.0));
    assert_eq!(height, 32.0 + line + 16.0 + line + 32.0);
    let error = refused(&mut doc, "text.set", json!({ "id": made.first, "frame": { "x": 0 } }));
    assert!(error.starts_with("invalid-params") && error.contains("frame.set"), "{error}");
    run(&mut doc, "edit.delete", json!({ "ids": [made.second] }));
    assert_eq!(frame(&mut doc, &made.card)[3], 64.0 + line);
    run(&mut doc, "frame.set", json!({ "id": made.card, "layout": null }));
    assert_eq!(get(&mut doc, &made.card)["sizing"]["vertical"], "hug", "it still holds what is in it");
}

#[test]
fn a_brand_color_and_a_style_change_everywhere() {
    let (mut doc, made) = poster();
    let used = run(&mut doc, "swatch.set", json!({ "id": made.red, "color": { "rgb": "#005BBB" } }));
    assert_eq!(used["used"], json!([made.heading]));
    let title = get(&mut doc, &made.title);
    assert_eq!(title["drawn"]["color"]["rgb"], "#005BBB");
    assert!(title.get("color").is_none() && title["textStyle"] == made.heading.as_str(), "{title}");
    let used = run(&mut doc, "style.set", json!({ "id": made.heading, "fontSize": 60 }));
    assert_eq!(used["used"], json!([made.title]));
    assert_eq!(get(&mut doc, &made.title)["drawn"]["fontSize"], 60.0);
    // In use: not deleted, and told by whom.
    assert!(refused(&mut doc, "edit.delete", json!({ "ids": [made.heading] })).contains(&made.title));
    run(&mut doc, "edit.delete", json!({ "ids": [made.title, made.heading, made.red] }));
    assert_eq!(doc.inspect().unwrap()["swatches"], json!([]));
}

#[test]
fn other_words_clear_the_parts_that_looked_otherwise() {
    let (mut doc, made) = poster();
    run(&mut doc, "text.set", json!({ "id": made.title, "ranges": [{ "start": 0, "end": 6, "color": { "rgb": "#111111" } }] }));
    assert_eq!(get(&mut doc, &made.title)["ranges"][0]["end"], 6);
    run(&mut doc, "text.set", json!({ "id": made.title, "text": "Spring" }));
    assert!(get(&mut doc, &made.title).get("ranges").is_none());
    let error = refused(&mut doc, "text.set", json!({ "id": made.title, "ranges": [{ "start": 2, "end": 9 }] }));
    assert!(error.contains("ranges") || error.contains("end"), "{error}");
}

#[test]
fn a_picture_keeps_its_proportions_and_its_file() {
    let mut doc = new(1080, 1080);
    let page = page(&doc);
    let data = picture(400, 200);
    let own = run(&mut doc, "image.add", json!({ "parent": page, "data": data, "name": "Sea" }));
    assert_eq!((own["frame"]["width"].as_f64(), own["frame"]["height"].as_f64()), (Some(400.0), Some(200.0)));
    let wide = run(&mut doc, "image.add", json!({ "parent": page, "data": data, "frame": { "width": 800 } }));
    assert_eq!(wide["frame"]["height"], 400.0);
    assert_eq!(doc.held_assets().as_array().unwrap().len(), 1, "one file for both");
    // The file carries it, and opens with it.
    let saved = doc.save(None).unwrap();
    let again = kition_design_kit::DesignDocument::open("Design.kdesign", &saved).unwrap();
    assert_eq!(again.missing_assets(), json!([]));
    // Another file in the same place.
    let layer = id(&own);
    run(&mut doc, "image.set", json!({ "id": layer, "data": picture(100, 100), "focus": { "x": 0, "y": 0.5 } }));
    assert_eq!(frame(&mut doc, &layer), [0.0, 0.0, 400.0, 200.0]);
    assert_eq!(doc.held_assets().as_array().unwrap().len(), 2);
    for wrong in [json!({ "parent": page }), json!({ "parent": page, "data": "aGVsbG8=" }), json!({ "parent": page, "data": "%" })] {
        refused(&mut doc, "image.add", wrong);
    }
    assert!(refused(&mut doc, "image.add", json!({ "parent": "page:none", "data": picture(30, 30) })).starts_with("not-found"));
    assert_eq!(doc.held_assets().as_array().unwrap().len(), 2, "nothing of a refused one is kept");
}

#[test]
fn layers_move_between_frames_and_stay_where_they_are() {
    let (mut doc, made) = poster();
    let group = id(&run(&mut doc, "arrange.group", json!({ "ids": [made.title, made.photo] })));
    assert_eq!(frame(&mut doc, &group), [80.0, 80.0, 920.0, 1280.0]);
    let before = get(&mut doc, &made.photo)["bounds"].clone();
    run(&mut doc, "layer.set", json!({ "ids": [group], "rotation": 30 }));
    let turned = get(&mut doc, &made.photo)["bounds"].clone();
    assert_ne!(before, turned);
    run(&mut doc, "layer.move", json!({ "ids": [made.photo], "parent": made.page, "index": 0 }));
    let photo = get(&mut doc, &made.photo);
    assert_eq!((&photo["bounds"], &photo["parent"]), (&turned, &json!(made.page)));
    run(&mut doc, "arrange.ungroup", json!({ "ids": [group] }));
    assert_eq!(get(&mut doc, &made.title)["rotation"], 30.0);
    let order: Vec<String> =
        doc.inspect().unwrap()["pages"][0]["layers"].as_array().unwrap().iter().map(|layer| layer["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(order, [made.photo.clone(), made.title.clone(), made.card.clone()], "what was in the group is where the group was");
    run(&mut doc, "arrange.bringToFront", json!({ "ids": [made.photo] }));
    assert_eq!(doc.inspect().unwrap()["pages"][0]["layers"][2]["id"], made.photo.as_str());
    assert!(refused(&mut doc, "layer.move", json!({ "ids": [made.card], "parent": made.card })).contains("itself"));
}

#[test]
fn a_layer_that_filled_its_column_keeps_its_size_when_it_leaves() {
    let mut doc = new(1000, 1000);
    let page = page(&doc);
    let column = id(&run(
        &mut doc,
        "frame.add",
        json!({ "parent": page, "frame": { "x": 100, "y": 200, "width": 600 }, "layout": { "direction": "vertical", "gap": 20 } }),
    ));
    let mut words = |text: &str| {
        id(&run(
            &mut doc,
            "text.add",
            json!({ "parent": column, "text": text, "fontSize": 40, "sizing": { "horizontal": "fill", "vertical": "hug" } }),
        ))
    };
    let (one, two) = (words("Saturday"), words("The hall behind the station"));
    let (first, second) = (frame(&mut doc, &one), get(&mut doc, &two)["bounds"].clone());
    run(&mut doc, "layer.move", json!({ "ids": [one], "parent": page }));
    assert_eq!(frame(&mut doc, &one), [100.0, 200.0, 600.0, first[3]]);
    run(&mut doc, "edit.undo", json!({}));
    run(&mut doc, "arrange.ungroup", json!({ "ids": [column] }));
    assert_eq!(frame(&mut doc, &one), [100.0, 200.0, 600.0, first[3]]);
    assert_eq!(get(&mut doc, &two)["bounds"], second);
}

#[test]
fn layers_are_put_in_line_and_apart() {
    let mut doc = new(1000, 1000);
    let page = page(&doc);
    let mut shape = |x: f64, width: f64| {
        id(&run(&mut doc, "shape.add", json!({ "parent": page, "frame": { "x": x, "y": x, "width": width, "height": 100 }, "fill": red() })))
    };
    let (one, two, three) = (shape(100.0, 100.0), shape(230.0, 200.0), shape(700.0, 100.0));
    run(&mut doc, "arrange.align", json!({ "ids": [one, two, three], "vertical": "top" }));
    run(&mut doc, "arrange.distribute", json!({ "ids": [one, two, three], "axis": "horizontal" }));
    assert_eq!(
        [frame(&mut doc, &one), frame(&mut doc, &two), frame(&mut doc, &three)].map(|at| (at[0], at[1])),
        [(100.0, 100.0), (350.0, 100.0), (700.0, 100.0)]
    );
    run(&mut doc, "arrange.align", json!({ "ids": [two], "horizontal": "center", "vertical": "bottom" }));
    assert_eq!(frame(&mut doc, &two)[..2], [400.0, 900.0]);
    refused(&mut doc, "arrange.distribute", json!({ "ids": [one, two], "axis": "vertical" }));
    refused(&mut doc, "arrange.align", json!({ "ids": [one, two] }));
}

#[test]
fn a_layer_is_scaled_with_all_that_is_in_it() {
    let (mut doc, made) = poster();
    let before = [frame(&mut doc, &made.card), frame(&mut doc, &made.second)];
    let answer = run(&mut doc, "layer.resize", json!({ "id": made.card, "width": 300 }));
    assert_eq!(answer["frame"]["width"], 300.0);
    let after = [frame(&mut doc, &made.card), frame(&mut doc, &made.second)];
    assert!((after[0][3] - before[0][3] / 2.0).abs() < 1.0 && (after[1][1] - before[1][1] / 2.0).abs() < 1.0, "{before:?} {after:?}");
    assert_eq!(get(&mut doc, &made.second)["fontSize"], 20.0);
    refused(&mut doc, "layer.resize", json!({ "id": made.card, "width": 300, "height": 300 }));
}

/// The promise of a page in another size: it follows the first, except where it says something itself.
#[test]
fn another_size_follows_the_page_it_came_from() {
    let (mut doc, made) = poster();
    let made_page = run(&mut doc, "page.adapt", json!({ "id": made.page, "width": 1080, "height": 1080, "name": "Square" }));
    let square = id(&made_page);
    let find = |doc: &kition_design_kit::DesignDocument, source: &str| {
        let design = doc.inspect().unwrap();
        let page = design["pages"].as_array().unwrap().iter().find(|page| page["id"] == square.as_str()).unwrap().clone();
        page["layers"].as_array().unwrap().iter().find(|layer| layer["source"] == source).unwrap()["id"].as_str().unwrap().to_owned()
    };
    let title = find(&doc, &made.title);
    let card = find(&doc, &made.card);
    for layer in doc.inspect().unwrap()["pages"][1]["layers"].as_array().unwrap() {
        let bounds = get(&mut doc, layer["id"].as_str().unwrap())["bounds"].clone();
        let [x, y, w, h] = ["x", "y", "width", "height"].map(|side| bounds[side].as_f64().unwrap());
        assert!(x >= -1.0 && y >= -1.0 && x + w <= 1081.0 && y + h <= 1081.0, "{layer} lies at {bounds}");
    }
    run(&mut doc, "text.set", json!({ "id": made.title, "text": "Winter market" }));
    run(&mut doc, "frame.set", json!({ "id": made.card, "fill": red() }));
    assert_eq!(get(&mut doc, &title)["drawn"]["text"], "Winter market");
    assert_eq!(get(&mut doc, &card)["drawn"]["fill"], red());
    run(&mut doc, "text.set", json!({ "id": title, "text": "Market" }));
    run(&mut doc, "text.set", json!({ "id": made.title, "text": "Night market" }));
    assert_eq!(get(&mut doc, &title)["drawn"]["text"], "Market", "what was set here stays");
    // It lives on when the page it came from goes, and looks the same.
    let before = get(&mut doc, &card)["drawn"].clone();
    let drawn = run(&mut doc, "file.render", json!({ "target": { "objectId": square } }))["png"].clone();
    run(&mut doc, "edit.delete", json!({ "ids": [made.page] }));
    assert_eq!(get(&mut doc, &card)["drawn"], before);
    assert!(get(&mut doc, &card).get("source").is_none());
    assert_eq!(run(&mut doc, "file.render", json!({ "target": { "objectId": square } }))["png"], drawn);
    refused(&mut doc, "edit.delete", json!({ "ids": [square] }));
}

#[test]
fn copies_are_theirs_alone() {
    let (mut doc, made) = poster();
    let copies = run(&mut doc, "edit.duplicate", json!({ "ids": [made.card], "offset": { "x": 20, "y": 30 } }));
    let copy = copies["ids"][0].as_str().unwrap().to_owned();
    assert_eq!(frame(&mut doc, &copy)[..2], [100.0, 450.0]);
    run(&mut doc, "frame.set", json!({ "id": copy, "fill": red() }));
    assert_ne!(get(&mut doc, &made.card)["fill"], red());
    let page = run(&mut doc, "edit.duplicate", json!({ "ids": [made.page] }))["ids"][0].as_str().unwrap().to_owned();
    let design = doc.inspect().unwrap();
    assert_eq!((design["pages"][1]["id"].as_str().unwrap(), design["pages"][1]["layers"].as_array().unwrap().len()), (page.as_str(), 4));
}

#[test]
fn several_steps_are_one_or_none() {
    let mut doc = new(1080, 1080);
    let page = page(&doc);
    let step = |command: &str, params: serde_json::Value| json!({ "command": command, "params": params });
    let good = [
        step("frame.add", json!({ "parent": page, "frame": { "x": 0, "y": 0, "width": 400, "height": 400 } })),
        step("image.add", json!({ "parent": "$0", "data": picture(20, 20) })),
        step("layer.rename", json!({ "id": "$1", "name": "Inside" })),
    ];
    let saved = doc.revision();
    let bad = [good[0].clone(), good[1].clone(), step("text.set", json!({ "id": "$0", "text": "no" }))];
    let error = refused(&mut doc, "edit.steps", json!({ "steps": bad }));
    assert!(error.starts_with("invalid-params") && error.contains("steps[2]"), "{error}");
    assert_eq!((doc.revision(), doc.model().every_layer().len(), doc.held_assets()), (saved, 0, json!([])));
    run(&mut doc, "edit.steps", json!({ "steps": good }));
    assert_eq!(doc.model().every_layer().len(), 2);
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(doc.model().every_layer().len(), 0);
    run(&mut doc, "edit.redo", json!({}));
    assert_eq!((doc.model().every_layer()[1].1.name.as_str(), doc.missing_assets()), ("Inside", json!([])), "the file came back with it");
}

#[test]
fn wrong_values_are_refused_with_the_right_form() {
    let (mut doc, made) = poster();
    let page = made.page.clone();
    for (command, params, says) in [
        ("shape.add", json!({ "parent": page }), "frame.width"),
        ("shape.add", json!({ "parent": page, "frame": { "width": 10, "height": 10 }, "fill": "#FF0000" }), "#RRGGBB"),
        ("shape.add", json!({ "parent": page, "frame": { "width": 10, "height": 10 }, "geometry": { "preset": "blob" } }), "ellipse"),
        ("shape.add", json!({ "parent": made.title, "frame": { "width": 10, "height": 10 } }), "text"),
        ("shape.set", json!({ "id": made.title, "opacity": 0.5 }), "text.set"),
        ("shape.set", json!({ "id": made.photo }), "nothing"),
        ("layer.set", json!({ "ids": [made.title], "opacity": 3 }), "opacity"),
        ("layer.set", json!({ "ids": [made.title], "fill": red(), "fillSwatch": made.red }), "one of them"),
        ("layer.set", json!({ "ids": [made.title], "sourceScale": 2 }), "page.adapt"),
        ("text.add", json!({ "parent": page, "text": "a", "colorSwatch": "swatch:none" }), "swatch:none"),
        ("code.add", json!({ "parent": page, "text": "", "frame": { "width": 100 } }), "empty"),
        ("page.insert", json!({ "width": 0, "height": 10 }), "width"),
        ("page.set", json!({ "id": page, "width": 100 }), "height"),
        ("page.move", json!({ "id": page, "index": 4 }), "index"),
        ("file.export", json!({ "format": "gif" }), "png"),
        ("file.export", json!({ "format": "png", "quality": 50 }), "jpg"),
        ("file.export", json!({ "format": "jpg", "background": "transparent" }), "PNG"),
        ("file.export", json!({ "format": "png", "pages": "9" }), "pages"),
    ] {
        let revision = doc.revision();
        let error = refused(&mut doc, command, params.clone());
        assert!(error.contains(says), "{command} {params}: {error}");
        assert_eq!(doc.revision(), revision, "{command} {params} changed something");
    }
}

#[test]
fn a_design_is_exported_as_each_kind_of_file() {
    let (mut doc, made) = poster();
    let one = run(&mut doc, "file.export", json!({ "format": "png", "scale": 0.5 }));
    let png = bytes(&one["base64"]);
    assert_eq!((one["name"].as_str(), &png[..4], &png[16..24]), (Some("Design.png"), b"\x89PNG".as_slice(), [0, 0, 2, 28, 0, 0, 2, 208].as_slice()));
    let [large, small] = [100, 10].map(|quality| bytes(&run(&mut doc, "file.export", json!({ "format": "jpg", "quality": quality }))["base64"]));
    assert!(large.starts_with(b"\xff\xd8") && small.len() < large.len());
    let svg = String::from_utf8(bytes(&run(&mut doc, "file.export", json!({ "format": "svg" }))["base64"])).unwrap();
    assert!(svg.starts_with("<svg") && !svg.contains("<text"), "words are outlines");
    let square = id(&run(&mut doc, "page.adapt", json!({ "id": made.page, "width": 1080, "height": 1080, "name": "Square" })));
    let pdf = bytes(&run(&mut doc, "file.export", json!({ "format": "pdf" }))["base64"]);
    assert!(pdf.starts_with(b"%PDF"));
    // Several files are left for the host to take.
    let both = run(&mut doc, "file.export", json!({ "format": "png", "pages": "1-2" }));
    let outputs = both["outputs"].as_array().unwrap();
    assert_eq!(
        outputs.iter().map(|output| output["suggestedName"].as_str().unwrap()).collect::<Vec<_>>(),
        ["Design Page 1.png", "Design Square.png"]
    );
    let id = outputs[1]["id"].as_str().unwrap();
    assert_eq!(doc.take_output(id, None).unwrap().len() as u64, outputs[1]["size"].as_u64().unwrap());
    // Layers alone, together and each for itself.
    let together = run(&mut doc, "file.export", json!({ "format": "png", "ids": [made.title, made.card] }));
    assert!(together["base64"].is_string());
    let each = run(&mut doc, "file.export", json!({ "format": "png", "ids": [made.title, made.card, square], "perObject": true }));
    assert_eq!(each["outputs"].as_array().unwrap().len(), 3);
}

/// What lies behind a layer shows through where it is asked to.
#[test]
fn a_picture_is_seen_through_or_on_a_color() {
    let mut doc = new(10, 10);
    let page = page(&doc);
    run(&mut doc, "shape.add", json!({ "parent": page, "frame": { "x": 5, "y": 0, "width": 5, "height": 10 }, "fill": red() }));
    let mut left = |background: serde_json::Value| {
        let mut params = json!({ "format": "svg" });
        if !background.is_null() {
            params["background"] = background;
        }
        String::from_utf8(bytes(&run(&mut doc, "file.export", params)["base64"])).unwrap()
    };
    assert!(left(json!(null)).contains("#FFFFFF"));
    assert!(!left(json!("transparent")).contains("<rect"));
    assert!(left(json!({ "rgb": "#00FF00" })).contains("#00FF00"));
}

/// A part of a page, for an agent to look closer.
#[test]
fn a_layer_is_drawn_with_what_lies_around_it() {
    let (mut doc, made) = poster();
    let whole = run(&mut doc, "file.render", json!({ "maxSize": 720 }));
    assert_eq!((whole["width"].as_u64(), whole["height"].as_u64(), whole["scale"].as_f64()), (Some(540), Some(720), Some(0.5)));
    let near = run(&mut doc, "file.render", json!({ "target": { "objectId": made.card }, "scale": 2 }));
    assert_eq!((near["page"].as_str().unwrap(), near["x"].as_f64(), near["y"].as_f64()), (made.page.as_str(), Some(20.0), Some(360.0)));
    assert!(refused(&mut doc, "file.render", json!({ "target": { "objectId": "layer:none" } })).starts_with("not-found"));
}

/// The editor asks for the layers it has not drawn yet, and for where letters are.
#[test]
fn the_editor_is_told_only_what_changed() {
    let (mut doc, made) = poster();
    let view = doc.page_view(&made.page, &json!({})).unwrap();
    assert_eq!(view["order"], json!([made.photo, made.title, made.card]));
    let known: serde_json::Map<String, serde_json::Value> =
        view["layers"].as_object().unwrap().iter().map(|(id, layer)| (id.clone(), layer["print"].clone())).collect();
    run(&mut doc, "text.set", json!({ "id": made.first, "text": "Sunday" }));
    let next = doc.page_view(&made.page, &json!(known)).unwrap();
    assert_eq!(next["layers"].as_object().unwrap().keys().collect::<Vec<_>>(), [&made.card]);
    assert_eq!(next["frames"].as_object().unwrap().len(), 5);
    let lines = doc.text_lines(&made.first).unwrap();
    assert_eq!((lines["lines"][0]["end"].as_u64(), lines["lines"][0]["stops"].as_array().unwrap().len()), (Some(6), 6));
    assert!(doc.text_lines(&made.card).is_err());
}

/// The editor lets a hand reach through a column that only lays out its words.
#[test]
fn the_editor_is_told_which_frames_are_not_seen() {
    let mut doc = new(1000, 1000);
    let page = page(&doc);
    let mut column = |more: serde_json::Value| {
        let mut params = json!({ "parent": page, "layout": { "direction": "vertical" } });
        params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        id(&run(&mut doc, "frame.add", params))
    };
    let (plain, _filled) = (column(json!({})), column(json!({ "fill": red() })));
    let _lined = column(json!({ "stroke": { "color": { "rgb": "#C8102E" }, "width": 2 } }));
    run(&mut doc, "frame.add", json!({ "parent": page, "frame": { "width": 100, "height": 100 } }));
    assert_eq!(doc.page_view(&page, &json!({})).unwrap()["plain"], json!([plain]));
}

/// What is in line at the margins of a poster is in line on a page of another size.
#[test]
fn another_size_keeps_its_margins() {
    let (mut doc, made) = poster();
    for (width, height) in [(1080, 1080), (1080, 1920), (1200, 630)] {
        let page = id(&run(&mut doc, "page.adapt", json!({ "id": made.page, "width": width, "height": height })));
        let design = doc.inspect().unwrap();
        let of = design["pages"].as_array().unwrap().iter().find(|one| one["id"] == page.as_str()).unwrap().clone();
        let mut left = |source: &str| {
            let layer = of["layers"].as_array().unwrap().iter().find(|layer| layer["source"] == source).unwrap()["id"].as_str().unwrap().to_owned();
            let bounds = get(&mut doc, &layer)["bounds"].clone();
            let [x, wide] = ["x", "width"].map(|side| bounds[side].as_f64().unwrap());
            (x, f64::from(width) - x - wide)
        };
        let (photo, title) = (left(&made.photo), left(&made.title));
        assert!((photo.0 - photo.1).abs() < 1.0, "{width} × {height}: the picture lies between {photo:?}");
        assert!((photo.0 - title.0).abs() < 1.0 || height == 630, "{width} × {height}: the picture starts at {photo:?}, the title at {title:?}");
    }
}

/// A drag shows many values and leaves one step to undo.
#[test]
fn a_value_under_the_hand_is_taken_back_alone() {
    let mut doc = new(200, 100);
    let page = page(&doc);
    let shape = json!({ "parent": page, "frame": { "x": 0, "y": 0, "width": 40, "height": 40 }, "fill": red() });
    let id = id(&run(&mut doc, "shape.add", shape));
    // Another value each time, so that each is a step of its own.
    let mut opacity = 1.0;
    kition_kit::testing::check_take_back(
        &mut doc,
        |doc| {
            opacity /= 2.0;
            doc.execute("shape.set", json!({ "id": id, "opacity": opacity })).map(|_| ())
        },
        |doc| doc.execute("layer.set", json!({ "ids": [id], "frame": { "x": 60 } })).map(|_| ()),
    )
    .unwrap();
}

/// The boxes of the layers of `page`, by the name each has: left, top, right, bottom.
fn boxes(doc: &mut kition_design_kit::DesignDocument, page: &str) -> std::collections::BTreeMap<String, [f64; 4]> {
    let design = doc.inspect().unwrap();
    let of = design["pages"].as_array().unwrap().iter().find(|one| one["id"] == page).unwrap().clone();
    let layers = of["layers"].as_array().unwrap().clone();
    let one = |layer: &serde_json::Value| {
        let bounds = get(doc, layer["id"].as_str().unwrap())["bounds"].clone();
        let [x, y, width, height] = ["x", "y", "width", "height"].map(|side| bounds[side].as_f64().unwrap());
        (layer["name"].as_str().unwrap().to_owned(), [x, y, x + width, y + height])
    };
    layers.iter().map(one).collect()
}

fn near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1.0
}

/// A poster with a picture from edge to edge between a title and a band with words.
#[test]
fn a_picture_across_the_page_takes_up_the_difference() {
    let mut doc = new(1000, 1500);
    let page = page(&doc);
    let words =
        json!({ "parent": page, "name": "Title", "text": "Open now", "fontFamily": "Inter", "fontSize": 160, "frame": { "x": 80, "y": 100 } });
    run(&mut doc, "text.add", words);
    run(
        &mut doc,
        "image.add",
        json!({ "parent": page, "name": "Photo", "data": picture(400, 200), "frame": { "x": 0, "y": 600, "width": 1000, "height": 500 } }),
    );
    let foot = json!({
        "parent": page, "name": "Foot", "fill": red(), "frame": { "x": 0, "y": 1100, "width": 1000, "height": 400 },
        "layout": { "direction": "vertical", "padding": { "left": 80, "right": 80, "top": 60, "bottom": 60 } },
    });
    let foot = id(&run(&mut doc, "frame.add", foot));
    run(&mut doc, "text.add", json!({ "parent": foot, "text": "Second cup half price", "fontFamily": "Inter", "fontSize": 64 }));
    for (width, height) in [(1000, 1900), (1000, 1300)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        assert_eq!(made["needsReview"], false);
        let is = boxes(&mut doc, &id(&made));
        let high = f64::from(height);
        assert!(is["Photo"].into_iter().zip([0.0, 600.0, 1000.0, high - 400.0]).all(|(one, other)| near(one, other)), "{height}: {is:?}");
        assert!(is["Foot"].into_iter().zip([0.0, high - 400.0, 1000.0, high]).all(|(one, other)| near(one, other)), "{height}: {is:?}");
        assert!(near(is["Title"][0], 80.0) && near(is["Title"][1], 100.0), "{height}: {is:?}");
    }
}

/// A cover with an area of color at its side: on a square the title does not come to lie on it.
#[test]
fn words_stay_beside_an_area_of_color() {
    let mut doc = new(900, 383);
    let page = page(&doc);
    run(&mut doc, "shape.add", json!({ "parent": page, "name": "Side", "fill": red(), "frame": { "x": 690, "y": 0, "width": 210, "height": 383 } }));
    let words =
        json!({ "parent": page, "name": "Title", "text": "Why we stopped", "fontFamily": "Inter", "fontSize": 72, "frame": { "x": 40, "y": 120 } });
    run(&mut doc, "text.add", words);
    for (width, height) in [(1200, 1200), (1920, 480)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        let is = boxes(&mut doc, &id(&made));
        let (side, title) = (is["Side"], is["Title"]);
        assert!(near(side[1], 0.0) && near(side[2], f64::from(width)) && near(side[3], f64::from(height)), "{width}: {is:?}");
        assert!(title[2] <= side[0] && title[0] < f64::from(width) * 0.1, "{width}: {is:?}");
    }
}

/// A screenshot that the foot of the page cuts off is cut off there on another size too, with its proportions.
#[test]
fn what_an_edge_cuts_off_is_cut_off_again() {
    let mut doc = new(1080, 1080);
    let page = page(&doc);
    let words =
        json!({ "parent": page, "name": "Title", "text": "New today", "fontFamily": "Inter", "fontSize": 150, "frame": { "x": 72, "y": 120 } });
    run(&mut doc, "text.add", words);
    run(&mut doc, "image.add", json!({ "parent": page, "name": "Screen", "data": picture(936, 620), "frame": { "x": 72, "y": 590, "width": 936 } }));
    for (width, height) in [(1080, 1350), (1600, 900)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        let is = boxes(&mut doc, &id(&made));
        let [left, top, right, bottom] = is["Screen"];
        assert!(((right - left) / (bottom - top) - 936.0 / 620.0).abs() < 0.01, "{width} × {height}: {is:?}");
        assert!(bottom > f64::from(height) + 1.0 && top >= is["Title"][3], "{width} × {height}: {is:?}");
    }
}

/// A square that says less than the long page it is made of.
#[test]
fn another_size_may_have_only_some_layers() {
    let mut doc = new(1080, 3240);
    let page = page(&doc);
    let mut add = |name: &str, y: i32| {
        let words = json!({ "parent": page, "name": name, "text": name, "fontFamily": "Inter", "fontSize": 160, "frame": { "x": 80, "y": y } });
        id(&run(&mut doc, "text.add", words))
    };
    let (year, distance, _) = (add("Year", 80), add("Distance", 600), add("Thanks", 2800));
    let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": 1080, "height": 1080, "ids": [year, distance] }));
    let design = doc.inspect().unwrap();
    let hidden = |name: &str| {
        let layers = design["pages"][1]["layers"].as_array().unwrap();
        layers.iter().find(|layer| layer["name"] == name).unwrap()["hidden"] == true
    };
    assert_eq!(["Year", "Distance", "Thanks"].map(hidden), [false, false, true]);
    let is = boxes(&mut doc, &id(&made));
    assert!(is["Distance"][3] > 700.0 && is["Distance"][3] <= 1080.0, "the room below is closed: {is:?}");
    let error = refused(&mut doc, "page.adapt", json!({ "id": page, "width": 100, "height": 100, "ids": ["layer:none"] }));
    assert!(error.starts_with("invalid-params") && error.contains("layer:none"), "{error}");
}

#[test]
fn words_are_found_one_after_the_other_on_every_page() {
    let (mut doc, made) = poster();
    let page = id(&run(&mut doc, "page.adapt", json!({ "id": made.page, "width": 1080, "height": 1080 })));
    let more = id(&run(&mut doc, "text.add", json!({ "parent": page, "text": "Market day, market hall", "fontFamily": "Inter", "fontSize": 40 })));
    let mut find = |params: serde_json::Value| {
        let found = run(&mut doc, "edit.find", params);
        (found["count"].as_u64().unwrap(), found["current"].as_u64().unwrap(), found["id"].as_str().map(str::to_owned), found["start"].as_u64())
    };
    let any = || json!({ "text": "market" });
    // The heading of the other size follows the first, and is not found for itself.
    assert_eq!(find(any()), (3, 1, Some(made.title.clone()), Some(7)));
    assert_eq!(find(any()), (3, 2, Some(more.clone()), Some(0)));
    assert_eq!(find(any()), (3, 3, Some(more.clone()), Some(12)));
    assert_eq!(find(any()).1, 1, "after the last comes the first");
    assert_eq!(find(json!({ "text": "market", "backward": true })).1, 3);
    assert_eq!(find(json!({ "text": "market h" })).3, Some(12), "a longer text is looked for from where that was");
    assert_eq!(find(json!({ "text": "Market", "matchCase": true })).0, 1);
    assert_eq!(find(json!({ "text": "mark", "wholeWord": true })), (0, 0, None, None));
    assert!(refused(&mut doc, "edit.find", json!({ "text": "" })).starts_with("invalid-params"));
}

/// A price changed on all pages of a design made earlier: nothing else is touched.
#[test]
fn a_price_is_replaced_everywhere_in_one_step() {
    let (mut doc, made) = poster();
    let square = id(&run(&mut doc, "page.adapt", json!({ "id": made.page, "width": 1080, "height": 1080 })));
    let big = json!([{ "start": 0, "end": 4, "fontSize": 20 }, { "start": 4, "end": 8, "fontWeight": 700 }]);
    run(&mut doc, "text.set", json!({ "id": made.first, "text": "Now ¥129 or ¥129", "ranges": big }));
    run(&mut doc, "text.set", json!({ "id": made.second, "text": "¥1290" }));
    let own = {
        let design = doc.inspect().unwrap();
        let layers = design["pages"][1]["layers"].as_array().unwrap().clone();
        layers.iter().find(|layer| layer["source"] == made.title.as_str()).unwrap()["id"].as_str().unwrap().to_owned()
    };
    run(&mut doc, "text.set", json!({ "id": own, "text": "Only here" }));
    let price = |all: bool| json!({ "text": "¥129", "replacement": "¥99", "wholeWord": true, "all": all });
    let done = run(&mut doc, "edit.replace", price(true));
    assert_eq!((&done["replaced"], &done["count"], &done["current"]), (&json!(2), &json!(0), &json!(0)), "{done}");
    let first = get(&mut doc, &made.first);
    assert_eq!(first["text"], "Now ¥99 or ¥99");
    let parts: Vec<_> = first["ranges"].as_array().unwrap().iter().map(|range| (range["start"].as_u64(), range["end"].as_u64())).collect();
    assert_eq!(parts, [(Some(0), Some(4)), (Some(4), Some(7))]);
    assert_eq!(get(&mut doc, &made.second)["text"], "¥1290");
    assert_eq!(get(&mut doc, &own)["text"], "Only here");
    assert_eq!(doc.inspect().unwrap()["pages"][1]["id"], square.as_str());
    run(&mut doc, "edit.undo", json!({}));
    assert_eq!(get(&mut doc, &made.first)["text"], "Now ¥129 or ¥129", "one step to undo");
    // One at a time: the match that was found, then the next.
    run(&mut doc, "edit.find", json!({ "text": "¥129", "wholeWord": true }));
    let one = run(&mut doc, "edit.replace", price(false));
    assert_eq!((&one["replaced"], &one["count"], &one["current"], &one["start"]), (&json!(1), &json!(1), &json!(1), &json!(11)), "{one}");
    assert_eq!(get(&mut doc, &made.first)["text"], "Now ¥99 or ¥129");
}

/// A short word all over a long text, in place of which a long one would make a text no design can hold.
#[test]
fn a_replacement_that_makes_a_text_too_long_is_refused() {
    let mut doc = new(400, 400);
    let page = page(&doc);
    let text = "a".repeat(20_000);
    let long = id(&run(&mut doc, "text.add", json!({ "parent": page, "text": text, "frame": { "x": 0, "y": 0, "width": 400 } })));
    let revision = doc.revision();
    let said = refused(&mut doc, "edit.replace", json!({ "text": "a", "replacement": "b".repeat(20_000), "all": true }));
    assert!(said.contains("400000000 characters") && said.contains("at most 20000"), "{said}");
    assert_eq!((doc.revision(), get(&mut doc, &long)["text"].as_str().unwrap().len()), (revision, 20_000));
    // As long as before is as good.
    run(&mut doc, "edit.replace", json!({ "text": "a", "replacement": "b", "all": true }));
    assert!(get(&mut doc, &long)["text"].as_str().unwrap().starts_with("bbb"));
}

/// A bottle that stands on a band across the foot of the page: the price beside it stays above the band.
#[test]
fn words_stay_above_a_band_that_something_stands_on() {
    let mut doc = new(800, 800);
    let page = page(&doc);
    let mut shape = |name: &str, x: i32, y: i32, width: i32, height: i32| {
        let frame = json!({ "x": x, "y": y, "width": width, "height": height });
        run(&mut doc, "shape.add", json!({ "parent": page, "name": name, "fill": red(), "frame": frame }))
    };
    shape("Floor", 0, 700, 800, 100);
    shape("Bottle", 500, 60, 200, 665);
    for (name, y, size) in [("Title", 80, 100), ("Price", 540, 110)] {
        let words = json!({ "parent": page, "name": name, "text": name, "fontFamily": "Inter", "fontSize": size, "frame": { "x": 48, "y": y } });
        run(&mut doc, "text.add", words);
    }
    for (width, height) in [(1200, 628), (750, 1000)] {
        let made = run(&mut doc, "page.adapt", json!({ "id": page, "width": width, "height": height }));
        let is = boxes(&mut doc, &id(&made));
        let (floor, bottle, price) = (is["Floor"], is["Bottle"], is["Price"]);
        assert!(price[3] <= floor[1] + 1.0 && price[2] <= bottle[0], "{width} × {height}: {is:?}");
        assert!(bottle[3] > floor[1] && near(floor[3], f64::from(height)), "it stands on it: {is:?}");
    }
}

/// `$1` names what a step made only where an object is named; in words it is a price.
#[test]
fn a_price_in_the_steps_stays_one() {
    let mut doc = new(400, 300);
    let page = page(&doc);
    let steps = json!([
        { "command": "swatch.add", "params": { "name": "$0", "color": { "rgb": "#C8102E" } } },
        { "command": "frame.add", "params": { "parent": page, "name": "$1", "frame": { "x": 0, "y": 0, "width": 200, "height": 100 }, "fillSwatch": "$0" } },
        { "command": "text.add", "params": { "parent": "$1", "text": "$1", "ranges": [{ "start": 0, "end": 1, "colorSwatch": "$0" }] } },
        { "command": "code.add", "params": { "parent": page, "text": "$2", "frame": { "x": 220, "y": 0, "width": 100 } } },
        { "command": "layer.set", "params": { "ids": ["$1", "$3"], "opacity": 0.5 } },
    ]);
    let made = run(&mut doc, "edit.steps", json!({ "steps": steps }));
    let ids: Vec<String> = made["results"].as_array().unwrap().iter().take(4).map(id).collect();
    let [frame, text, code] = [1, 2, 3].map(|at: usize| get(&mut doc, &ids[at]));
    assert_eq!((&frame["name"], &frame["fillSwatch"], &frame["opacity"]), (&json!("$1"), &json!(ids[0]), &json!(0.5)));
    assert_eq!((&text["text"], &text["parent"], &text["ranges"][0]["colorSwatch"]), (&json!("$1"), &json!(ids[1]), &json!(ids[0])));
    assert_eq!((&code["text"], &code["opacity"]), (&json!("$2"), &json!(0.5)));
    assert_eq!(doc.inspect().unwrap()["swatches"][0]["name"], "$0");
}

/// A frame in a frame, `deep` of them; their ids from the outer one in.
fn nested(doc: &mut kition_design_kit::DesignDocument, page: &str, deep: usize) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for _ in 0..deep {
        let parent = all.last().cloned().unwrap_or_else(|| page.to_owned());
        let frame = json!({ "parent": parent, "frame": { "x": 0, "y": 0, "width": 100, "height": 100 } });
        all.push(id(&run(doc, "frame.add", frame)));
    }
    all
}

#[test]
fn a_layer_is_not_copied_into_itself_nor_too_deep() {
    let mut doc = new(400, 300);
    let page = page(&doc);
    let frames = nested(&mut doc, &page, 3);
    let (revision, before) = (doc.revision(), doc.inspect().unwrap());
    for parent in &frames {
        let error = refused(&mut doc, "edit.duplicate", json!({ "ids": [frames[0]], "parent": parent }));
        assert!(error.contains(&frames[0]) && error.contains("into itself"), "{error}");
    }
    let error = refused(&mut doc, "edit.duplicate", json!({ "ids": [frames[2], frames[1]], "parent": frames[2] }));
    assert!(error.contains(&frames[2]) && error.contains("into itself"), "{error}");
    assert_eq!((doc.revision(), doc.inspect().unwrap()), (revision, before));
    // Beside itself and in what holds it there is a place.
    run(&mut doc, "edit.duplicate", json!({ "ids": [frames[2]], "parent": frames[0] }));

    let deep = nested(&mut doc, &page, 30);
    let error = refused(&mut doc, "edit.duplicate", json!({ "ids": [frames[0]], "parent": deep[29] }));
    assert!(error.contains("33 deep") && error.contains("32 is the most"), "{error}");
    run(&mut doc, "edit.duplicate", json!({ "ids": [frames[1]], "parent": deep[29] }));
    assert!(doc.check().iter().all(|one| !one.message.contains("deep")));
}

/// What takes its width from a column has it still when the column does not give it any more.
#[test]
fn a_layer_that_fills_a_column_keeps_its_size() {
    let mut doc = new(800, 800);
    let page = page(&doc);
    let column = json!({ "parent": page, "frame": { "x": 50, "y": 50, "width": 600 }, "layout": { "direction": "vertical", "gap": 20 } });
    let column = id(&run(&mut doc, "frame.add", column));
    let mut bar = || {
        let bar = json!({ "parent": column, "shape": "rect", "frame": { "height": 40 }, "fill": red(), "sizing": { "horizontal": "fill", "vertical": "fixed" } });
        id(&run(&mut doc, "shape.add", bar))
    };
    let [first, second, third] = [bar(), bar(), bar()];
    let drawn = |doc: &mut kition_design_kit::DesignDocument, layer: &str| {
        let target = json!({ "target": { "objectId": layer }, "scale": 1 });
        let seen = run(doc, "file.render", target);
        [seen["width"].as_u64().unwrap(), seen["height"].as_u64().unwrap()]
    };
    let had = drawn(&mut doc, &first);
    let group = id(&run(&mut doc, "arrange.group", json!({ "ids": [first, second] })));
    assert_eq!([frame(&mut doc, &first), frame(&mut doc, &second)], [[0.0, 0.0, 600.0, 40.0], [0.0, 60.0, 600.0, 40.0]]);
    assert_eq!((drawn(&mut doc, &first), frame(&mut doc, &group)[2]), (had, 600.0));

    // Smaller, it is as wide as was asked for.
    run(&mut doc, "layer.resize", json!({ "id": third, "width": 300 }));
    assert_eq!(frame(&mut doc, &third)[2..], [300.0, 20.0]);
    // A copy on the page is as large as what it is a copy of.
    let fourth = json!({ "parent": column, "shape": "rect", "frame": { "height": 40 }, "fill": red(), "sizing": { "horizontal": "fill", "vertical": "fixed" } });
    let fourth = id(&run(&mut doc, "shape.add", fourth));
    let copy = run(&mut doc, "edit.duplicate", json!({ "ids": [fourth], "parent": page }))["ids"][0].as_str().unwrap().to_owned();
    assert_eq!(frame(&mut doc, &copy)[2..], [600.0, 40.0]);
}

#[test]
fn a_group_does_not_put_layers_deeper_than_they_lie() {
    let mut doc = new(400, 300);
    let page = page(&doc);
    let frames = nested(&mut doc, &page, 32);
    let layers = doc.inspect().unwrap()["pages"].clone();
    let error = refused(&mut doc, "arrange.group", json!({ "ids": [frames[0]] }));
    assert!(error.contains("33 deep") && error.contains("32 is the most"), "{error}");
    assert_eq!(doc.inspect().unwrap()["pages"], layers);
    let again = kition_design_kit::DesignDocument::open("Design.kdesign", &doc.save(None).unwrap()).unwrap();
    assert_eq!(again.inspect().unwrap()["pages"], layers);
}

#[test]
fn a_picture_that_would_be_cut_off_is_refused() {
    let mut doc = new(10_000, 100);
    let page = page(&doc);
    run(
        &mut doc,
        "shape.add",
        json!({ "parent": page, "shape": "rect", "frame": { "x": 9_990, "y": 0, "width": 10, "height": 100 }, "fill": red() }),
    );
    for format in ["png", "jpg"] {
        let error = refused(&mut doc, "file.export", json!({ "format": format, "scale": 8 }));
        assert!(error.contains("80000 × 800") && error.contains("`scale`"), "{error}");
    }
    let png = bytes(&run(&mut doc, "file.export", json!({ "format": "png", "scale": 2 }))["base64"]);
    let drawn = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    let last = drawn.pixel(19_999, 100).unwrap();
    assert_eq!((drawn.width(), [last.red(), last.green(), last.blue()]), (20_000, [0xC8, 0x10, 0x2E]));
}

#[test]
fn each_object_is_a_pdf_of_its_own_where_that_is_asked_for() {
    let (mut doc, made) = poster();
    let ids = json!([made.title, made.card]);
    let each = run(&mut doc, "file.export", json!({ "format": "pdf", "ids": ids, "perObject": true }));
    let outputs = each["outputs"].as_array().unwrap().clone();
    assert_eq!(outputs.len(), 2);
    for output in &outputs {
        assert!(output["suggestedName"].as_str().unwrap().ends_with(".pdf"), "{output}");
        assert!(doc.take_output(output["id"].as_str().unwrap(), None).unwrap().starts_with(b"%PDF"));
    }
    assert!(run(&mut doc, "file.export", json!({ "format": "pdf", "ids": ids }))["base64"].is_string());
}
