//! `arrangement.list`, `page.compose` and `page.recolor`: words, an arrangement and a look, made a page.
//!
//! What a design says, how it is arranged and how it looks are kept apart, so each can be changed alone. An
//! arrangement draws the words on a page of any size with the commands of this kit, and [`compose`] and [`recolor`]
//! answer those: the open document runs them as one step to undo. The arrangements, the looks and the marks are
//! told in `data/`, which the editor reads too.

use std::sync::LazyLock;

use kition_design_kdm::{DesignModel, Kind, Layer, Page, Size, types};
use kition_kit::kdm::ObjectId;
use kition_kit::kdm::asset::AssetRef;
use serde_json::{Map, Value, json};

use crate::pages::{first_of, names, size};
use crate::params::{Params, Result, invalid, missing, named};
use crate::values;

mod apart;
mod board;
mod cards;
mod color;
mod left;
pub(crate) mod letters;
mod logos;
mod looks;
mod marks;
mod pages;
mod parts;
mod sized;
mod words;

use apart::Apart;
use board::{Board, Given};
use color::Rgb;
use logos::Behind;
use looks::{Colors, LOOKS, Look, PAINTS, Paint, Paints, colors_of, look_now, paints_of};
use marks::{MARKS, Mark};
use words::{MOST_DETAILS, Said, Words, seen};

pub use apart::is_decoration;
pub use left::{Left, print};
pub use sized::{Sized, follow, sized};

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

/// What makes a page, and what becomes of what was there.
pub struct Composed {
    pub steps: Vec<Step>,
    /// The pages of other sizes that are made of it afterwards, as `page.adapt` takes them without the `id` of the page.
    pub sizes: Vec<Value>,
    /// The names of the words it has no room for.
    pub left_out: Vec<&'static str>,
    /// The page it goes on; none for a new one, whose id the first step answers.
    pub page: Option<ObjectId>,
    /// Pages of other sizes that a person worked on: they follow no more from now on, before the first step.
    pub alone: Vec<ObjectId>,
    /// The layers on the page that are a person's own, and stay.
    pub kept: Vec<ObjectId>,
    /// Whether nothing of a person's own is on the page then.
    is_clean: bool,
    plan: Plan,
}

impl Left {
    /// Remembers what a page was just made of.
    pub fn remember(&mut self, model: &DesignModel, page: &ObjectId, composed: &Composed) {
        // The picture is on the page by now.
        self.put(model, page, &composed.kept, Plan { picture: None, ..composed.plan.clone() });
        if composed.is_clean {
            self.note(model, std::slice::from_ref(page));
        }
    }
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
#[derive(Clone)]
struct Plan {
    arrangement: &'static Arrangement,
    look: Look,
    words: Words,
    mark: Option<&'static Mark>,
    picture: Option<Map<String, Value>>,
    /// What the layers are named in.
    language: &'static str,
}

/// Where a plan is drawn.
struct Place<'a> {
    page: &'a str,
    size: Size,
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
        steps.push(Step { command: "swatch.add", params: json!({ "name": paint.name(plan.language), "color": color }) });
        Some(format!("${}", place.after + steps.len() - 1))
    };
    let Some(swatches) = Paints::each(&mut brand) else { return Vec::new() };
    let given = Given {
        page: place.page,
        size: place.size,
        look: &plan.look,
        words: &plan.words,
        swatches,
        language: plan.language,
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

/// The picture a call names; else the one that is `there`.
fn picture_of(given: &Params<'_>, there: Option<&AssetRef>) -> Result<Option<Map<String, Value>>> {
    let own: Map<String, Value> = PICTURE.iter().filter_map(|name| Some(((*name).to_owned(), given.given(name)?.clone()))).collect();
    if !own.is_empty() {
        return Ok(Some(own));
    }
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

/// The words a page has, as `page.compose` arranges them: with those it was given and had no room for.
fn words_there(page: &Page, left: &Left, apart: &Apart) -> Option<Words> {
    let now = apart.words.clone()?;
    // Where the title breaks was right for the arrangement before, but for breaks it was given.
    let made = left.composition(page).map(|made| (&made.shown, &made.plan.words));
    let title = match made {
        Some((shown, given)) if shown.title == now.title => given.title.clone(),
        _ => letters::unbroken(&now.title),
    };
    let words = if let Some((shown, given)) = made { now.with_given(shown, given) } else { now };
    Some(Words { title, ..words })
}

/// What the editor asks of a page to offer other arrangements of it: `free`, whether a new design may take its place;
/// `composed`, whether it was made by `page.compose`, which then arranges it where it is; the `words` and the `picture`
/// that are arranged; and `print`, which is another when anything on the page or on another size of it is. `wanted`:
/// other texts by the ids of their layers, null for one that goes, which `words` then has as they are wanted.
pub fn told(model: &DesignModel, left: &Left, page: &Page, wanted: &Map<String, Value>) -> Value {
    let apart = Apart::of(page, left, wanted);
    let prints: Vec<String> = [page].into_iter().chain(model.sizes_of(&page.id)).map(|page| format!("{:016x}", print(model, page))).collect();
    let mut told = json!({ "free": left.is_free(model, page), "composed": apart.is_composed, "print": prints.join(" ") });
    if let Some(told) = told.as_object_mut() {
        told.extend(words_there(page, left, &apart).map(|words| ("words".to_owned(), words.told())));
        told.extend(apart.picture.and_then(|asset| Some(("picture".to_owned(), serde_json::to_value(asset).ok()?))));
    }
    told
}

/// `page.compose`: what makes `words` a page. The design takes the place of a page that is empty, or still as it was
/// made here. One that a person worked on stays, and the design goes on a new page after it. Without `words` a page
/// that was made here since the design was opened is arranged another way where it is, and what a person put on it stays.
pub fn compose(model: &DesignModel, left: &Left, given: Params<'_>) -> Result<Composed> {
    let id = given.id("id")?;
    let page = model.page(&id).ok_or_else(|| missing(types::PAGE, &id))?;
    if let Some(source) = page.source.as_ref().filter(|_| !page.layers.is_empty()) {
        let (own, first) = (named(types::PAGE, &id), named(types::PAGE, source));
        return Err(invalid(format!("{own} is another size of {first}: compose that one, and this one is made again with it")));
    }
    let arrangement = given.require("arrangement", given.word("arrangement", &arrangements())?)?;
    let arrangement = ARRANGEMENTS.iter().find(|one| one.id == arrangement).ok_or_else(|| given.wrong("arrangement", "is not known"))?;
    let paints = paints_of(model);
    let own = own_words(&given)?;
    let words_given = own.is_some();
    let apart = Apart::of(page, left, &Map::new());
    let words = own.or_else(|| words_there(page, left, &apart));
    let words = words.ok_or_else(|| invalid("`words` is required: the page says nothing yet"))?;
    let mark = given.word("mark", &marks())?.and_then(|id| MARKS.iter().find(|mark| mark.id == id));

    let is_free = left.is_free(model, page);
    let is_here = is_free || (!words_given && apart.is_composed);
    // The pages of other sizes go, and are made anew from what is put here; not those that somebody worked on.
    let (followers, alone): (Vec<&Page>, Vec<&Page>) =
        model.sizes_of(&id).filter(|_| is_here).partition(|other| other.layers.is_empty() || left.is_as_left(model, other));
    let goes = |other: &Page| is_here && (other.id == id || other.source.as_ref() == Some(&id));
    let shared = !alone.is_empty() || model.pages.iter().any(|other| !goes(other) && !other.layers.is_empty());
    let keeps = paints.is_some() && !given.flag("recolor")?.unwrap_or(!shared);
    let there = paints.as_ref().map(|paints| colors_of(model, paints));
    let look = look_named(&given)?.or_else(|| look_now(there.clone(), largest(page)));
    let look = look.ok_or_else(|| invalid("`look` is required"))?;
    let colors = if keeps { there } else { own_colors(&given)? };
    let look = Look { colors: colors.unwrap_or(look.colors), ..look };

    let picture = picture_of(&given, apart.picture.as_ref().filter(|_| !words_given))?;
    let usual = if letters::is_wide(&words.title) { "zh" } else { "en" };
    let language = given.word("language", &LANGUAGES)?.unwrap_or(usual);
    let plan = Plan { arrangement, look, words, mark, picture, language };
    check(&plan, words_given)?;

    let size = size(&given)?.map_or(page.size, |(width, height)| Size { width, height });
    let mut steps = Vec::new();
    let all = |ids: &[ObjectId]| ids.iter().map(|id| named(types::LAYER, id)).collect::<Vec<_>>();
    // On a free page nothing stays, and on a new one there is nothing.
    let [out, front, kept] = if is_here && !is_free { [apart.out, apart.front, apart.kept] } else { Default::default() };
    let page_id = if is_here { named(types::PAGE, &id) } else { "$0".to_owned() };
    if is_here {
        // `edit.delete` takes a frame that is as large as what is in it along with the last layer there. A person's own is
        // to stay: what goes out of one is put on the page first, once that one is out of what goes itself.
        let within: Vec<ObjectId> =
            if is_free { Vec::new() } else { apart.gone.iter().filter(|gone| model.holder_of(gone) != Some(&id)).cloned().collect() };
        for ids in [&out, &within].into_iter().filter(|ids| !ids.is_empty()) {
            steps.push(Step { command: "layer.move", params: json!({ "ids": all(ids), "parent": page_id }) });
        }
        let mut old: Vec<String> = followers.iter().map(|page| named(types::PAGE, &page.id)).collect();
        old.extend(if is_free { page.layers.iter().map(|layer| named(types::LAYER, &layer.id)).collect() } else { all(&apart.gone) });
        if !old.is_empty() {
            steps.push(Step { command: "edit.delete", params: json!({ "ids": old }) });
        }
        if size != page.size {
            steps.push(Step { command: "page.set", params: json!({ "id": page_id, "width": size.width, "height": size.height }) });
        }
    } else {
        let at = model.pages.iter().position(|other| other.id == id).map_or(model.pages.len(), |at| at + 1);
        let params = json!({ "width": size.width, "height": size.height, "index": at });
        steps.push(Step { command: "page.insert", params });
    }
    let swatch = |id: &ObjectId| named(types::SWATCH, id);
    let paints = paints.as_ref().and_then(|paints| Paints::each(|paint| Some(swatch(paints.of(paint)))));
    let made = drawn(&plan, Place { page: &page_id, size, paints, keeps, after: steps.len() });
    let texts: Vec<Said> = made.iter().filter(|step| step.command == "text.add").map(said).collect();
    let mut left_out = plan.words.left_out(&texts);
    if !words_given && apart.says_more && !left_out.contains(&"details") {
        left_out.push("details");
    }
    steps.extend(made);
    if !front.is_empty() {
        steps.push(Step { command: "layer.move", params: json!({ "ids": all(&front), "parent": page_id }) });
    }
    let sizes = followers.iter().map(|other| json!({ "width": other.size.width, "height": other.size.height, "name": other.name })).collect();
    let alone = alone.into_iter().map(|page| page.id.clone()).collect();
    Ok(Composed { steps, sizes, left_out, page: is_here.then_some(id), alone, kept, is_clean: is_free || !is_here, plan })
}

fn said(step: &Step) -> Said {
    let text = |name: &str| text_of(&step.params, name).unwrap_or_default().to_owned();
    Said { name: text("name"), text: text("text"), size: step.params.get("fontSize").and_then(Value::as_f64).unwrap_or_default() }
}

fn words_of_page(page: &Page) -> Option<Words> {
    apart::words_on(page, &|_| true)
}

/// Whether anything on the page, or its background, has one of the brand colors of a look.
fn wears(model: &DesignModel, page: &Page, paints: &Paints<ObjectId>) -> bool {
    let has = |fields: &Map<String, Value>| paints.all().iter().any(|paint| names(fields, paint));
    let style = |layer: &Layer| {
        let style = layer.own.get("textStyle").and_then(Value::as_str);
        style.and_then(|id| model.text_styles.iter().find(|style| style.id.as_str() == id)).is_some_and(|style| has(&style.own))
    };
    let mut is_worn = has(&page.own);
    page.layers.iter().for_each(|layer| layer.each(&mut |layer| is_worn |= has(&layer.own) || style(layer)));
    is_worn
}

/// The brand colors that `page.recolor` changes for a page; none for one that has none of them on it, whose own colors
/// change.
pub fn worn(model: &DesignModel, page: &Page) -> Option<Paints<ObjectId>> {
    paints_of(model).filter(|paints| wears(model, page, paints))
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
    if let Some(paints) = worn(model, page) {
        let colors = colors.wearing(&colors_of(model, &paints));
        let set = |paint: Paint| Step {
            command: "swatch.set",
            params: json!({ "id": named(types::SWATCH, paints.of(paint)), "color": told(colors.of(paint)) }),
        };
        return Ok(PAINTS.map(set).into());
    }
    let colors = colors.sound();
    let there = paints_of(model);
    let mut steps: Vec<Step> = Vec::new();
    // The brand colors are those of other pages where there are any, and stay as they are: this page has its own.
    let paint = |paint: Paint, swatch: &str, own: &str| match (&there, own) {
        (None, _) => (swatch.to_owned(), json!(format!("${}", PAINTS.iter().position(|one| *one == paint).unwrap_or_default()))),
        (Some(_), "fill") => ("fill".to_owned(), json!({ "color": told(colors.of(paint)) })),
        (Some(_), own) => (own.to_owned(), told(colors.of(paint))),
    };
    let with = |(name, value): (String, Value), mut params: Value| {
        if let Some(params) = params.as_object_mut() {
            params.insert(name, value);
        }
        params
    };
    if there.is_none() {
        let title = words_of_page(page).map(|words| words.title).unwrap_or_default();
        let usual = if letters::is_wide(&title) { "zh" } else { "en" };
        let language = given.word("language", &LANGUAGES)?.unwrap_or(usual);
        let add = |paint: Paint| Step { command: "swatch.add", params: json!({ "name": paint.name(language), "color": told(colors.of(paint)) }) };
        steps.extend(PAINTS.map(add));
    }
    let ground = with(paint(Paint::Paper, "fillSwatch", "fill"), json!({ "id": named(types::PAGE, &page.id) }));
    steps.push(Step { command: "page.set", params: ground });
    let layers = {
        let mut all = Vec::new();
        page.layers.iter().for_each(|layer| layer.each(&mut |layer| all.push(layer)));
        all
    };
    for (at, layer) in layers.iter().filter(|layer| layer.kind == Kind::Shape).enumerate() {
        let its = paint(if at % 2 == 1 { Paint::Accent } else { Paint::Soft }, "fillSwatch", "fill");
        steps.push(Step { command: "layer.set", params: with(its, json!({ "ids": [named(types::LAYER, &layer.id)] })) });
    }
    let texts = || layers.iter().filter(|layer| !layer.hidden).filter_map(|layer| Some((layer, layer.words.as_ref()?.look.size)));
    let largest = texts().map(|(_, size)| size).fold(0.0, f64::max);
    for (layer, size) in texts() {
        let its = paint(if size == largest { Paint::Main } else { Paint::Ink }, "colorSwatch", "color");
        steps.push(Step { command: "text.set", params: with(its, json!({ "id": named(types::LAYER, &layer.id) })) });
    }
    Ok(steps)
}
