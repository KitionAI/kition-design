//! What a design says, apart from how it looks: every arrangement takes the same words.

use kition_design_kdm::{Kind, Layer, Page};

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

/// What the count before a point is called: words of the arrangement, not of the person.
pub fn count_name(language: &str) -> &'static str {
    super::NAMES.get("count").and_then(|names| super::text_of(names, language)).unwrap_or_default()
}

/// A text on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub name: String,
    pub text: String,
    pub size: f64,
}

/// The words of a page that was arranged here, by what its texts are called; those of any other page, by how large
/// they are. None for a page that says nothing.
pub fn words_of(texts: &[Said]) -> Option<Words> {
    let counts = ["en", "zh"].map(count_name);
    let said: Vec<&Said> = texts.iter().filter(|one| !one.text.trim().is_empty() && !counts.contains(&one.name.as_str())).collect();
    let by = |role: Role| said.iter().filter(move |one| Role::of(&one.name) == Some(role)).map(|one| one.text.clone());
    let first = |role: Role| by(role).next();
    // An arrangement may set the title in two layers, each with lines of it.
    let title = by(Role::Title).collect::<Vec<_>>().join("\n");
    if !title.is_empty() {
        let others = said.iter().filter(|one| Role::of(&one.name).is_none()).map(|one| one.text.clone());
        return Some(Words {
            title,
            kicker: first(Role::Kicker),
            subtitle: first(Role::Subtitle),
            details: by(Role::Detail).chain(others).take(MOST_DETAILS).collect(),
            action: first(Role::Action),
            figure: first(Role::Figure),
            brand: first(Role::Brand),
        });
    }
    let mut by_size: Vec<(usize, &Said)> = said.iter().copied().enumerate().collect();
    by_size.sort_by(|(_, one), (_, other)| other.size.total_cmp(&one.size));
    let mut largest = by_size.into_iter();
    let (_, title) = largest.next()?;
    let subtitle = largest.next().map(|(_, one)| one.text.clone());
    let mut rest: Vec<(usize, &Said)> = largest.collect();
    rest.sort_by_key(|(at, _)| *at);
    let details = rest.into_iter().map(|(_, one)| one.text.clone()).take(MOST_DETAILS).collect();
    Some(Words { title: title.text.clone(), subtitle, details, ..Words::default() })
}

/// The layers of a page that are seen, as far as each says itself, with all in them.
pub fn seen(page: &Page) -> Vec<&Layer> {
    let mut all = Vec::new();
    for layer in &page.layers {
        layer.each(&mut |layer| all.push(layer));
    }
    all.retain(|layer| !layer.hidden);
    all
}

/// The texts of a page that are seen.
pub fn texts_on(page: &Page) -> Vec<Said> {
    let texts = seen(page).into_iter().filter(|layer| layer.kind == Kind::Text);
    texts
        .filter_map(|layer| layer.words.as_ref().map(|words| Said { name: layer.name.clone(), text: words.text.clone(), size: words.look.size }))
        .collect()
}

impl Words {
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
