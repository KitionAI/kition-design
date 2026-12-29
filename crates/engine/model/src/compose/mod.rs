//! `arrangement.list`, `page.compose` and `page.recolor`: words, an arrangement and a look, made a page.
//!
//! What a design says, how it is arranged and how it looks are kept apart, so each can be changed alone. An
//! arrangement draws the words on a page of any size with the commands of this kit, and [`compose`] and [`recolor`]
//! answer those: the open document runs them as one step to undo. The arrangements, the looks and the marks are
//! told in `data/`, which the editor reads too.

use std::sync::LazyLock;

use kition_design_kdm::{DesignModel, Kind, Page, Size, types};
use kition_kit::kdm::ObjectId;
use serde_json::{Map, Value, json};

use crate::pages::first_of;
use crate::params::{Params, Result, invalid, missing, named};
use crate::values;

mod board;
mod cards;
mod color;
pub(crate) mod letters;
mod logos;
mod looks;
mod marks;
mod pages;
mod parts;
mod words;

use board::{Board, Given};
use color::Rgb;
use logos::Behind;
use looks::{Colors, LOOKS, Look, PAINTS, Paint, Paints, colors_of, look_now, paints_of};
use marks::{MARKS, Mark};
use words::{MOST_DETAILS, Said, Words, seen, texts_on, words_of};

/// The languages the layers and colors of a design are named in.
pub const LANGUAGES: [&str; 2] = ["en", "zh"];

/// The members of `words`.
pub const WORDS: [&str; 7] = ["title", "kicker", "subtitle", "details", "action", "figure", "brand"];

/// How a picture file is given, as `image.add` takes it.
const PICTURE: [&str; 4] = ["path", "data", "mimeType", "asset"];

/// A command the open document runs; `$n` in its parameters is the id the one at `n` answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub command: &'static str,
    pub params: Value,
}

/// What makes a page, and the names of the words it has no room for.
pub struct Composed {
    pub steps: Vec<Step>,
    pub left_out: Vec<&'static str>,
}

fn parsed(text: &'static str) -> Value {
    serde_json::from_str(text).unwrap_or_default()
}

static NAMES: LazyLock<Value> = LazyLock::new(|| parsed(include_str!("../../data/names.json")));

/// The entries of one of the lists in `data/`.
fn data(name: &str) -> &'static [Value] {
    static LISTS: LazyLock<[(&str, Value); 4]> = LazyLock::new(|| {
        [
            ("arrangements", parsed(include_str!("../../data/arrangements.json"))),
            ("kinds", parsed(include_str!("../../data/kinds.json"))),
            ("looks", parsed(include_str!("../../data/looks.json"))),
            ("marks", parsed(include_str!("../../data/marks.json"))),
        ]
    });
    LISTS.iter().find(|(list, _)| *list == name).and_then(|(_, list)| list.as_array()).map_or(&[], Vec::as_slice)
}

fn text_of<'v>(held: &'v Value, name: &str) -> Option<&'v str> {
    held.get(name).and_then(Value::as_str)
}

fn name_in(list: &str, language: &str, word: &str) -> &'static str {
    NAMES.get(list).and_then(|names| names.get(language)).and_then(|names| text_of(names, word)).unwrap_or_default()
}

struct Arrangement {
    id: &'static str,
    kinds: Vec<&'static str>,
    about: &'static str,
    /// What it cannot do without: `picture`, `figure` or `details`. `sentence`: it shows a title and a name alone.
    needs: Option<&'static str>,
    pictured: bool,
    marked: bool,
    /// How many facts it shows on a page of the usual size of each kind.
    details: Option<&'static Value>,
}

static ARRANGEMENTS: LazyLock<Vec<Arrangement>> = LazyLock::new(|| {
    let read = |held: &'static Value| {
        let flag = |name: &str| held.get(name).and_then(Value::as_bool).unwrap_or_default();
        Some(Arrangement {
            id: text_of(held, "id")?,
            kinds: held.get("kinds")?.as_array()?.iter().filter_map(Value::as_str).collect(),
            about: text_of(held, "about")?,
            needs: text_of(held, "needs"),
            pictured: flag("pictured"),
            marked: flag("marked"),
            details: held.get("details"),
        })
    };
    data("arrangements").iter().filter_map(read).collect()
});

fn all<T>(list: &'static [T], id: impl Fn(&'static T) -> &'static str) -> Vec<&'static str> {
    list.iter().map(id).collect()
}

/// What can be made, by its id.
pub fn kinds() -> Vec<&'static str> {
    all(data("kinds"), |kind| text_of(kind, "id").unwrap_or_default())
}

/// The arrangements by their ids.
pub fn arrangements() -> Vec<&'static str> {
    all(&ARRANGEMENTS, |one| one.id)
}

/// The looks by their ids.
pub fn looks() -> Vec<&'static str> {
    all(&LOOKS, |one| one.id)
}

/// The marks by their ids.
pub fn marks() -> Vec<&'static str> {
    all(&MARKS, |one| one.id)
}

/// What each color of a look is for, by its name.
pub fn paints() -> [&'static str; 5] {
    PAINTS.map(Paint::word)
}

/// `arrangement.list`: how words can be arranged, and in which looks.
pub fn list(given: Params<'_>) -> Result<Value> {
    let kind = given.word("kind", &kinds())?;
    let of_kind = |one: &&Arrangement| kind.is_none_or(|kind| one.kinds.contains(&kind));
    let told = |one: &Arrangement| {
        let mut told = json!({ "id": one.id, "kinds": one.kinds, "about": one.about });
        if let Some(told) = told.as_object_mut() {
            let most = kind.and_then(|kind| one.details?.get(kind));
            told.extend(most.map(|most| ("details".to_owned(), most.clone())));
            told.extend(one.needs.map(|needs| ("needs".to_owned(), json!(needs))));
            told.extend(
                [("pictured", one.pictured), ("marked", one.marked)].into_iter().filter(|(_, is)| *is).map(|(name, is)| (name.to_owned(), json!(is))),
            );
        }
        told
    };
    let mut answer = json!({
        "arrangements": ARRANGEMENTS.iter().filter(of_kind).map(told).collect::<Vec<_>>(),
        "looks": LOOKS.iter().map(|look| json!({ "id": look.id, "about": look.about })).collect::<Vec<_>>(),
    });
    if let Some(answer) = answer.as_object_mut().filter(|_| kind.is_none_or(|kind| kind == "logo")) {
        answer.insert("marks".into(), MARKS.iter().map(|mark| json!({ "id": mark.id, "about": mark.about })).collect());
    }
    Ok(answer)
}

/// Words, a look and an arrangement, each of which can be changed alone.
struct Plan {
    arrangement: &'static Arrangement,
    look: Look,
    words: Words,
    mark: Option<&'static Mark>,
    picture: Option<Map<String, Value>>,
}

/// Where a plan is drawn.
struct Place<'a> {
    page: &'a str,
    size: Size,
    language: &'static str,
    /// The brand colors the design has already; new ones are added without them.
    paints: Option<Paints<String>>,
    /// The brand colors stay as they are.
    keeps: bool,
    /// How many steps come before.
    after: usize,
}

/// The commands that draw `plan`.
fn drawn(plan: &Plan, place: Place<'_>) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut brand = |paint: Paint| {
        let color = json!({ "rgb": plan.look.colors.of(paint).to_string() });
        let there = place.paints.as_ref().map(|paints| paints.of(paint).clone());
        if let Some(id) = there {
            if !place.keeps {
                steps.push(Step { command: "swatch.set", params: json!({ "id": id, "color": color }) });
            }
            return Some(id);
        }
        steps.push(Step { command: "swatch.add", params: json!({ "name": paint.name(place.language), "color": color }) });
        Some(format!("${}", place.after + steps.len() - 1))
    };
    let Some(swatches) = Paints::each(&mut brand) else { return Vec::new() };
    let given = Given {
        page: place.page,
        size: place.size,
        look: &plan.look,
        words: &plan.words,
        swatches,
        language: place.language,
        picture: plan.picture.as_ref(),
        after: place.after + steps.len(),
    };
    let board = &mut Board::new(given);
    match (plan.arrangement.id, plan.mark) {
        ("sunrise", _) => pages::sunrise(board),
        ("bands", _) => pages::bands(board),
        ("loud", _) => pages::loud(board),
        ("label", _) => pages::label(board),
        ("figure", _) => pages::figure(board),
        ("list", _) => pages::list(board),
        ("blocks", _) => pages::blocks(board),
        ("hills", _) => pages::hills(board),
        ("quote", _) => pages::quote(board),
        ("invitation", _) => pages::invitation(board),
        ("arch", _) => pages::arch(board),
        ("photo", _) => pages::photo(board),
        ("gallery", _) => pages::gallery(board),
        ("cardPlain", _) => cards::plain(board),
        ("cardCenter", _) => cards::center(board),
        ("cardPattern", _) => cards::pattern(board),
        ("logoAbove", Some(mark)) => logos::above(board, mark, false),
        ("logoDark", Some(mark)) => logos::above(board, mark, true),
        ("logoBeside", Some(mark)) => logos::beside(board, mark, false),
        ("logoDarkBeside", Some(mark)) => logos::beside(board, mark, true),
        ("logoTile", Some(mark)) => logos::tile(board, mark),
        ("logoStamp", Some(mark)) => logos::stamp(board, mark),
        ("logoWord", _) => logos::word(board),
        ("logoArch", _) => logos::letter(board, Behind::Arch),
        ("logoDiamond", _) => logos::letter(board, Behind::Diamond),
        _ => logos::letter(board, Behind::Circle),
    }
    steps.append(&mut board.steps);
    steps
}

fn color(given: &Params<'_>, name: &str) -> Result<Option<Rgb>> {
    Ok(values::color(given, name)?.map(|color| Rgb::of(&color)))
}

/// The colors a call names, made to be read on each other.
fn own_colors(given: &Params<'_>) -> Result<Option<Colors>> {
    let Some(given) = given.object("colors")? else { return Ok(None) };
    given.only(&paints())?;
    let need = |name: &str| given.require(name, color(&given, name)?);
    let (paper, ink, main, accent) = (need("paper")?, need("ink")?, need("main")?, need("accent")?);
    let soft = color(&given, "soft")?.unwrap_or_else(|| paper.mixed(main, 0.14));
    Ok(Some(Paints { paper, ink, main, accent, soft }.sound()))
}

fn look_named(given: &Params<'_>) -> Result<Option<Look>> {
    let id = given.word("look", &looks())?;
    Ok(id.and_then(|id| LOOKS.iter().find(|look| look.id == id)).cloned())
}

/// The letters of the largest words.
fn largest(page: &Page) -> Option<(&str, u16)> {
    let words = seen(page).into_iter().filter_map(|layer| layer.words.as_ref());
    let largest = words.reduce(|largest, words| if words.look.size > largest.look.size { words } else { largest })?;
    Some((largest.look.family.as_str(), largest.look.weight))
}

/// The words a call names.
fn own_words(given: &Params<'_>) -> Result<Option<Words>> {
    let Some(given) = given.object("words")? else { return Ok(None) };
    given.only(&WORDS)?;
    let tidy = |text: &str| Some(text.replace("\r\n", "\n").replace('\r', "\n").trim().to_owned()).filter(|text| !text.is_empty());
    let one = |name: &str| -> Result<Option<String>> { Ok(given.opt_text(name)?.and_then(tidy)) };
    let mut details = Vec::new();
    if let Some(list) = given.given("details") {
        let wrong = || given.wrong("details", "must be a list of texts");
        for item in list.as_array().ok_or_else(wrong)? {
            details.extend(tidy(item.as_str().ok_or_else(wrong)?));
        }
    }
    if details.len() > MOST_DETAILS {
        return Err(given.wrong("details", format!("has {}: {MOST_DETAILS} is the most", details.len())));
    }
    Ok(Some(Words {
        title: given.require("title", one("title")?)?,
        kicker: one("kicker")?,
        subtitle: one("subtitle")?,
        details,
        action: one("action")?,
        figure: one("figure")?,
        brand: one("brand")?,
    }))
}

/// The picture a call names; else the one a page has that is arranged anew.
fn picture_of(given: &Params<'_>, page: Option<&Page>) -> Result<Option<Map<String, Value>>> {
    let own: Map<String, Value> = PICTURE.iter().filter_map(|name| Some(((*name).to_owned(), given.given(name)?.clone()))).collect();
    if !own.is_empty() {
        return Ok(Some(own));
    }
    let there = page.into_iter().flat_map(seen).find(|layer| layer.kind == Kind::Image).and_then(|layer| layer.asset.as_ref());
    let asset = there.map(serde_json::to_value).transpose().map_err(invalid)?;
    Ok(asset.map(|asset| Map::from_iter([("asset".to_owned(), asset)])))
}

/// What has to be otherwise for an arrangement to show all it is made for.
fn check(plan: &Plan, words_given: bool) -> Result<()> {
    let id = plan.arrangement.id;
    let refuse = |message: String| Err(invalid(format!("`arrangement` {id} {message}")));
    if plan.arrangement.marked && plan.mark.is_none() {
        return refuse("shows a mark: give `mark`, one of arrangement.list".into());
    }
    match plan.arrangement.needs {
        Some("picture") if plan.picture.is_none() => refuse("shows a picture: give it as `path` or `data`".into()),
        Some("figure") if plan.words.figure.is_none() => refuse("shows one number or price: give `words.figure`".into()),
        Some("details") if plan.words.details.len() < 3 => refuse("shows points: give at least 3 `words.details`".into()),
        _ if plan.picture.is_some() && !plan.arrangement.pictured => {
            let others: Vec<&str> = ARRANGEMENTS.iter().filter(|one| one.pictured).map(|one| one.id).collect();
            let without = if words_given { "leave the picture out" } else { "give `words` to leave the picture out" };
            refuse(format!("shows no picture: take one of {}, or {without}", others.join(", ")))
        }
        _ => Ok(()),
    }
}

/// The five brand colors of a design that has a look.
pub fn brand(model: &DesignModel) -> Vec<ObjectId> {
    paints_of(model).map(|paints| PAINTS.map(|paint| paints.of(paint).clone()).into()).unwrap_or_default()
}

/// `page.compose`: what makes `words` a page in place of all that is on it.
pub fn compose(model: &DesignModel, given: Params<'_>) -> Result<Composed> {
    let id = given.id("id")?;
    let page = model.page(&id).ok_or_else(|| missing(types::PAGE, &id))?;
    if let Some(source) = page.source.as_ref().filter(|_| !page.layers.is_empty()) {
        let (own, first) = (named(types::PAGE, &id), named(types::PAGE, source));
        return Err(invalid(format!("{own} is another size of {first}: compose that one, and this one is made again with it")));
    }
    let arrangement = given.require("arrangement", given.word("arrangement", &arrangements())?)?;
    let arrangement = ARRANGEMENTS.iter().find(|one| one.id == arrangement).ok_or_else(|| given.wrong("arrangement", "is not known"))?;
    let own = own_words(&given)?;
    let words_given = own.is_some();
    // Where the title breaks was right for the arrangement before.
    let there = || words_of(&texts_on(page)).map(|words| Words { title: letters::unbroken(&words.title), ..words });
    let words = own.or_else(there);
    let words = words.ok_or_else(|| invalid("`words` is required: the page says nothing yet"))?;
    let mark = given.word("mark", &marks())?.and_then(|id| MARKS.iter().find(|mark| mark.id == id));

    // The pages of other sizes go, and are made anew from what is put here.
    let followers: Vec<&Page> = model.sizes_of(&id).collect();
    let paints = paints_of(model);
    let shared = model.pages.iter().any(|other| other.id != id && other.source.as_ref() != Some(&id) && !other.layers.is_empty());
    let keeps = paints.is_some() && !given.flag("recolor")?.unwrap_or(!shared);
    let there = paints.as_ref().map(|paints| colors_of(model, paints));
    let look = look_named(&given)?.or_else(|| look_now(there.clone(), largest(page)));
    let look = look.ok_or_else(|| invalid("`look` is required"))?;
    let colors = if keeps { there } else { own_colors(&given)? };
    let look = Look { colors: colors.unwrap_or(look.colors), ..look };

    let picture = picture_of(&given, (!words_given).then_some(page))?;
    let plan = Plan { arrangement, look, words, mark, picture };
    check(&plan, words_given)?;
    let usual = if letters::is_wide(&plan.words.title) { "zh" } else { "en" };
    let language = given.word("language", &LANGUAGES)?.unwrap_or(usual);

    let mut steps = Vec::new();
    let typed = |ty: &str, id: &ObjectId| named(ty, id);
    let old: Vec<String> =
        followers.iter().map(|page| typed(types::PAGE, &page.id)).chain(page.layers.iter().map(|layer| typed(types::LAYER, &layer.id))).collect();
    if !old.is_empty() {
        steps.push(Step { command: "edit.delete", params: json!({ "ids": old }) });
    }
    let page_id = typed(types::PAGE, &id);
    let swatch = |id: &ObjectId| typed(types::SWATCH, id);
    let paints = paints.as_ref().and_then(|paints| Paints::each(|paint| Some(swatch(paints.of(paint)))));
    let made = drawn(&plan, Place { page: &page_id, size: page.size, language, paints, keeps, after: steps.len() });
    let texts: Vec<Said> = made.iter().filter(|step| step.command == "text.add").map(said).collect();
    let left_out = plan.words.left_out(&texts);
    steps.extend(made);
    for other in followers {
        let params = json!({ "id": page_id, "width": other.size.width, "height": other.size.height, "name": other.name });
        steps.push(Step { command: "page.adapt", params });
    }
    Ok(Composed { steps, left_out })
}

fn said(step: &Step) -> Said {
    let text = |name: &str| text_of(&step.params, name).unwrap_or_default().to_owned();
    Said { name: text("name"), text: text("text"), size: step.params.get("fontSize").and_then(Value::as_f64).unwrap_or_default() }
}

/// `page.recolor`: what gives a page the colors of a look. A page made by `page.compose` has them as brand colors, and
/// they change on every page that has them. On another page the largest words take the main color, the others that of
/// words, the shapes the accent and the quiet one, and the page its background.
pub fn recolor(model: &DesignModel, given: Params<'_>) -> Result<Vec<Step>> {
    let id = given.id("id")?;
    let page = model.page(&id).ok_or_else(|| missing(types::PAGE, &id))?;
    let page = model.page(first_of(page)).unwrap_or(page);
    let colors = match (look_named(&given)?, own_colors(&given)?) {
        (Some(_), Some(_)) => return Err(invalid("`look` and `colors` are both given: a page has the colors of one of them")),
        (Some(look), None) => look.colors,
        (None, Some(colors)) => colors,
        (None, None) => return Err(invalid("give `look` or `colors`")),
    };
    let told = |color: &Rgb| json!({ "rgb": color.to_string() });
    if let Some(paints) = paints_of(model) {
        let colors = colors.wearing(&colors_of(model, &paints));
        let set = |paint: Paint| Step {
            command: "swatch.set",
            params: json!({ "id": named(types::SWATCH, paints.of(paint)), "color": told(colors.of(paint)) }),
        };
        return Ok(PAINTS.map(set).into());
    }
    let colors = colors.sound();
    let title = words_of(&texts_on(page)).map(|words| words.title).unwrap_or_default();
    let usual = if letters::is_wide(&title) { "zh" } else { "en" };
    let language = given.word("language", &LANGUAGES)?.unwrap_or(usual);
    let add = |paint: Paint| Step { command: "swatch.add", params: json!({ "name": paint.name(language), "color": told(colors.of(paint)) }) };
    let mut steps: Vec<Step> = PAINTS.map(add).into();
    let [paper, ink, main, accent, soft] = ["$0", "$1", "$2", "$3", "$4"];
    steps.push(Step { command: "page.set", params: json!({ "id": named(types::PAGE, &page.id), "fillSwatch": paper }) });
    let layers = {
        let mut all = Vec::new();
        page.layers.iter().for_each(|layer| layer.each(&mut |layer| all.push(layer)));
        all
    };
    for (at, layer) in layers.iter().filter(|layer| layer.kind == Kind::Shape).enumerate() {
        let params = json!({ "ids": [named(types::LAYER, &layer.id)], "fillSwatch": if at % 2 == 1 { accent } else { soft } });
        steps.push(Step { command: "layer.set", params });
    }
    let texts = || layers.iter().filter(|layer| !layer.hidden).filter_map(|layer| Some((layer, layer.words.as_ref()?.look.size)));
    let largest = texts().map(|(_, size)| size).fold(0.0, f64::max);
    for (layer, size) in texts() {
        let params = json!({ "id": named(types::LAYER, &layer.id), "colorSwatch": if size == largest { main } else { ink } });
        steps.push(Step { command: "text.set", params });
    }
    Ok(steps)
}
