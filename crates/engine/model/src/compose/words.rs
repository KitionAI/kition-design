//! What a design says, apart from how it looks: every arrangement takes the same words.

use kition_design_kdm::{Kind, Layer, Page};
use serde_json::{Map, Value, json};

use super::name_in;

/// The most facts an arrangement takes: more would not be read, and would not fit.
pub const MOST_DETAILS: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    /// A small line over the title: what it is, or for whom.
    pub kicker: Option<String>,
    pub subtitle: Option<String>,
    /// Facts, each a line of its own: a date, a place, a point.
    pub details: Vec<String>,
    /// What to do: "Book a seat".
    pub action: Option<String>,
    /// A price or a number that is the message: `¥99`, `50%`.
    pub figure: Option<String>,
    /// Who it is from.
    pub brand: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Title,
    Kicker,
    Subtitle,
    Detail,
    Action,
    Figure,
    Brand,
}

const ROLES: [Role; 7] = [Role::Title, Role::Kicker, Role::Subtitle, Role::Detail, Role::Action, Role::Figure, Role::Brand];

impl Role {
    const fn word(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Kicker => "kicker",
            Self::Subtitle => "subtitle",
            Self::Detail => "detail",
            Self::Action => "action",
            Self::Figure => "figure",
            Self::Brand => "brand",
        }
    }

    /// What a layer with these words is called. The words are found again by it, in either language.
    pub fn name(self, language: &str) -> &'static str {
        name_in("roles", language, self.word())
    }

    /// The role of a layer by its name, whose number does not count: `Detail 2`.
    fn of(name: &str) -> Option<Self> {
        let bare = name.rsplit_once(' ').filter(|(_, number)| !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit()));
        let bare = bare.map_or(name, |(bare, _)| bare);
        ROLES.into_iter().find(|role| ["en", "zh"].iter().any(|language| role.name(language) == bare))
    }
}

/// Whether a text of this name says a part of the words.
pub fn is_role(name: &str) -> bool {
    Role::of(name).is_some()
}

/// Texts an arrangement draws for itself, not words of the person: the count before a point, the first letter of a name.
const DRAWN: [&str; 2] = ["count", "first"];

fn drawn_name(of: &str, language: &str) -> &'static str {
    super::NAMES.get(of).and_then(|names| super::text_of(names, language)).unwrap_or_default()
}

/// What the count before a point is called.
pub fn count_name(language: &str) -> &'static str {
    drawn_name("count", language)
}

/// What the first letter of a name is called where it stands for the mark of a logo.
pub fn first_name(language: &str) -> &'static str {
    drawn_name("first", language)
}

/// Whether a text of this name is drawn by the arrangement itself.
pub fn is_drawn(name: &str) -> bool {
    DRAWN.iter().any(|of| ["en", "zh"].iter().any(|language| drawn_name(of, language) == name))
}

/// A text on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub name: String,
    pub text: String,
    pub size: f64,
}

/// The words of a page that was arranged here, by what its texts are called; those of any other page, by how large
/// they are. With them, which of `texts` they are taken from. None for a page that says nothing.
pub fn words_of(texts: &[Said]) -> Option<(Words, Vec<usize>)> {
    let said: Vec<(usize, &Said)> = texts.iter().enumerate().filter(|(_, one)| !one.text.trim().is_empty() && !is_drawn(&one.name)).collect();
    let by = |role: Role| said.iter().copied().filter(move |(_, one)| Role::of(&one.name) == Some(role));
    let mut taken = Vec::new();
    // An arrangement may set the title in two layers, each with lines of it.
    let title: Vec<(usize, &Said)> = by(Role::Title).collect();
    if !title.is_empty() {
        taken.extend(title.iter().map(|(at, _)| *at));
        let mut first = |role: Role| {
            let (at, one) = by(role).next()?;
            taken.push(at);
            Some(one.text.clone())
        };
        let (kicker, subtitle) = (first(Role::Kicker), first(Role::Subtitle));
        let (action, figure, brand) = (first(Role::Action), first(Role::Figure), first(Role::Brand));
        let others = said.iter().copied().filter(|(_, one)| Role::of(&one.name).is_none());
        let details: Vec<(usize, &Said)> = by(Role::Detail).chain(others).take(MOST_DETAILS).collect();
        taken.extend(details.iter().map(|(at, _)| *at));
        let title = title.into_iter().map(|(_, one)| one.text.as_str()).collect::<Vec<_>>().join("\n");
        let details = details.into_iter().map(|(_, one)| one.text.clone()).collect();
        return Some((Words { title, kicker, subtitle, details, action, figure, brand }, taken));
    }
    let mut by_size = said;
    by_size.sort_by(|(_, one), (_, other)| other.size.total_cmp(&one.size));
    let mut largest = by_size.into_iter();
    let (at, title) = largest.next()?;
    taken.push(at);
    let subtitle = largest.next().map(|(at, one)| {
        taken.push(at);
        one.text.clone()
    });
    let mut rest: Vec<(usize, &Said)> = largest.collect();
    rest.sort_by_key(|(at, _)| *at);
    rest.truncate(MOST_DETAILS);
    taken.extend(rest.iter().map(|(at, _)| *at));
    let details = rest.into_iter().map(|(_, one)| one.text.clone()).collect();
    Some((Words { title: title.text.clone(), subtitle, details, ..Words::default() }, taken))
}

/// The layers of a page that are seen, with all in them: what lies in a hidden one is not.
pub fn seen(page: &Page) -> Vec<&Layer> {
    fn each<'a>(layers: &'a [Layer], all: &mut Vec<&'a Layer>) {
        for layer in layers.iter().filter(|layer| !layer.hidden) {
            all.push(layer);
            each(&layer.layers, all);
        }
    }
    let mut all = Vec::new();
    each(&page.layers, &mut all);
    all
}

/// What a text says; none for a layer of another kind.
pub fn said_by(layer: &Layer) -> Option<Said> {
    let words = layer.words.as_ref().filter(|_| layer.kind == Kind::Text)?;
    Some(Said { name: layer.name.clone(), text: words.text.clone(), size: words.look.size })
}

impl Words {
    /// The words a page says `now`, with those it was given and had no room for: what it still says as it was `shown`
    /// is what it was `given`.
    #[must_use]
    pub fn with_given(self, shown: &Self, given: &Self) -> Self {
        fn back<T: Clone + PartialEq>(now: T, shown: &T, given: &T) -> T {
            if now == *shown { given.clone() } else { now }
        }
        Self {
            title: back(self.title, &shown.title, &given.title),
            kicker: back(self.kicker, &shown.kicker, &given.kicker),
            subtitle: back(self.subtitle, &shown.subtitle, &given.subtitle),
            details: back(self.details, &shown.details, &given.details),
            action: back(self.action, &shown.action, &given.action),
            figure: back(self.figure, &shown.figure, &given.figure),
            brand: back(self.brand, &shown.brand, &given.brand),
        }
    }

    /// As `page.compose` takes them.
    pub fn told(&self) -> Value {
        let mut told: Map<String, Value> = Map::new();
        for (name, text) in self.members().filter(|(name, _)| *name != "details") {
            told.insert(name.to_owned(), json!(text));
        }
        if !self.details.is_empty() {
            told.insert("details".into(), json!(self.details));
        }
        Value::Object(told)
    }

    /// Its members by their names, those that are given.
    fn members(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let single =
            [("kicker", &self.kicker), ("subtitle", &self.subtitle), ("action", &self.action), ("figure", &self.figure), ("brand", &self.brand)];
        let single = single.into_iter().filter_map(|(name, held)| Some((name, held.as_deref()?)));
        [("title", self.title.as_str())].into_iter().chain(single).chain(self.details.iter().map(|one| ("details", one.as_str())))
    }

    /// What goes over the title: the small line, or who it is from where there is none.
    pub fn over(&self) -> Option<(Role, &String)> {
        self.kicker.as_ref().map(|text| (Role::Kicker, text)).or_else(|| self.brand.as_ref().map(|text| (Role::Brand, text)))
    }

    /// What goes below each other, the most important first: the number, unless other words say it, the details, and
    /// who it is from where that is not over the title.
    pub fn facts(&self) -> Vec<(Role, &String)> {
        let says = |text: &str| self.members().any(|(name, other)| name != "figure" && other.contains(text));
        let number = self.figure.as_ref().filter(|text| !says(text)).map(|text| (Role::Figure, text));
        let brand = self.brand.as_ref().filter(|_| self.kicker.is_some()).map(|text| (Role::Brand, text));
        number.into_iter().chain(self.details.iter().map(|text| (Role::Detail, text))).chain(brand).collect()
    }

    /// The names of the members that `texts` do not say: an arrangement has no room for them.
    pub fn left_out(&self, texts: &[Said]) -> Vec<&'static str> {
        let bare = |text: &str| text.chars().filter(|letter| !letter.is_whitespace()).collect::<String>();
        let shown = texts.iter().map(|one| bare(&one.text)).collect::<Vec<_>>().join("\n");
        let title = texts.iter().filter(|one| Role::of(&one.name) == Some(Role::Title)).map(|one| bare(&one.text)).collect::<String>();
        let mut names: Vec<&str> =
            self.members().filter(|(_, text)| !shown.contains(&bare(text)) && !title.contains(&bare(text))).map(|(name, _)| name).collect();
        names.dedup();
        names
    }
}
