//! The text of an SVG file with where its elements are in it, so that a change is written into the text and
//! everything else stays as it was.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;

use resvg::usvg::roxmltree::{Document, Node, NodeId, ParsingOptions};

/// What the names start with that elements without one have while the file is read.
pub const MARK: &str = "kition-element-";
/// The name of the box that tells where the file's own coordinates lie on the page.
pub const PROBE: &str = "kition-element-probe";

/// The file is the root's.
pub const ROOT: usize = 0;

/// Elements that are drawn where they stand.
const DRAWN: [&str; 14] = ["g", "a", "use", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "image", "svg", "switch"];
/// Elements that hold what is drawn elsewhere, or never.
const ELSEWHERE: [&str; 12] =
    ["defs", "clipPath", "mask", "pattern", "marker", "symbol", "linearGradient", "radialGradient", "filter", "text", "foreignObject", "metadata"];

#[derive(Clone, Debug)]
pub struct Element {
    pub range: Range<usize>,
    /// Where its start tag ends.
    pub tag_end: usize,
    pub parent: usize,
    /// As it is written, `svg:g`.
    pub written: String,
    /// `g`.
    pub name: String,
    pub id: Option<String>,
    /// It is drawn where it stands, unless something hides it.
    pub is_drawn: bool,
    /// It says itself that it is not displayed.
    pub is_hidden: bool,
}

impl Element {
    /// It is a tag of its own, `<g/>`.
    pub fn is_closed(&self) -> bool {
        self.tag_end == self.range.end
    }

    /// What is in it can be taken apart; the inside of others is one with them.
    pub fn is_open(&self) -> bool {
        matches!(self.name.as_str(), "g" | "a")
    }
}

#[derive(Clone, Debug)]
pub struct Source {
    pub text: Arc<str>,
    /// In the order of the file, the root first.
    pub elements: Vec<Element>,
    /// The style sheets of the file, one after the other.
    pub sheet: String,
    /// It has a style sheet, in it or elsewhere, which may say anything of what is drawn.
    pub has_sheet: bool,
    /// Something in it is `!important`: a `style` does not have the last word.
    pub is_firm: bool,
}

/// An attribute in the text of a start tag.
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute<'a> {
    pub name: &'a str,
    /// As it is written, without its quotes.
    pub value: &'a str,
    /// From its name to its closing quote.
    pub range: Range<usize>,
}

/// Where the start tag at the start of `text` ends.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (at, byte) in text.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), _) if open == byte => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return Some(at + 1),
            _ => {}
        }
    }
    None
}

fn written_name(tag: &str) -> &str {
    let name = tag.strip_prefix('<').unwrap_or(tag);
    name.split(|c: char| c.is_whitespace() || matches!(c, '/' | '>')).next().unwrap_or_default()
}

/// The attributes of a start tag.
pub fn attributes(tag: &str) -> Vec<Attribute<'_>> {
    let mut all = Vec::new();
    let mut at = 1 + written_name(tag).len();
    while let Some(rest) = tag.get(at..) {
        let start = at + (rest.len() - rest.trim_start().len());
        let Some((name, after)) = tag.get(start..).and_then(|rest| rest.split_once('=')) else { break };
        let open = start + name.len() + 1 + (after.len() - after.trim_start().len());
        let Some(quote) = tag.get(open..).and_then(|rest| rest.chars().next()).filter(|quote| matches!(quote, '"' | '\'')) else { break };
        let Some(length) = tag.get(open + 1..).and_then(|rest| rest.find(quote)) else { break };
        let end = open + 1 + length + 1;
        all.push(Attribute { name: name.trim_end(), value: tag.get(open + 1..end - 1).unwrap_or_default(), range: start..end });
        at = end;
    }
    all
}

pub fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    attributes(tag).into_iter().find(|own| own.name == name).map(|own| own.value)
}

/// Text in an attribute.
pub fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// What [`escaped`] text says, and what other programs escape besides.
pub fn unescaped(text: &str) -> String {
    text.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The attribute of a group that is a QR code: what the code says.
pub const CODE: &str = "data-code";

/// The start tag with `value`, which is escaped, as its attribute `name`; without that attribute for none.
pub fn with_attribute(tag: &str, name: &str, value: Option<&str>) -> String {
    let held = attributes(tag).into_iter().find(|own| own.name == name).map(|own| own.range);
    let (start, end) = match &held {
        Some(range) => (range.start, range.end),
        None => (1 + written_name(tag).len(), 1 + written_name(tag).len()),
    };
    let (before, after) = (tag.get(..start).unwrap_or_default(), tag.get(end..).unwrap_or_default());
    match (value, held) {
        (Some(value), Some(_)) => format!(r#"{before}{name}="{value}"{after}"#),
        (Some(value), None) => format!(r#"{before} {name}="{value}"{after}"#),
        (None, Some(_)) => format!("{}{after}", before.trim_end()),
        (None, None) => tag.to_owned(),
    }
}

/// What a `style` says, one property after the other.
pub fn declarations(style: &str) -> Vec<(&str, &str)> {
    // A `;` in `url(data:…;base64,…)` or in quotes ends nothing.
    let (mut parts, mut depth, mut from) = (Vec::new(), 0_usize, 0);
    for (at, letter) in style.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ';' if depth == 0 && !ends_in_entity(style.get(from..at).unwrap_or_default()) => {
                parts.push(style.get(from..at).unwrap_or_default());
                from = at + 1;
            }
            _ => {}
        }
    }
    parts.push(style.get(from..).unwrap_or_default());
    parts.into_iter().filter_map(|part| part.split_once(':')).map(|(name, value)| (name.trim(), value.trim())).collect()
}

/// `&quot` and the like, whose `;` is their own.
fn ends_in_entity(text: &str) -> bool {
    text.rsplit_once('&').is_some_and(|(_, name)| !name.is_empty() && name.len() < 8 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#'))
}

/// The start tag with these properties in its `style`, in place of what it said of them.
pub fn with_style(tag: &str, properties: &[(&str, String)]) -> String {
    if properties.is_empty() {
        return tag.to_owned();
    }
    let style = attribute(tag, "style").unwrap_or_default().replace('"', "&quot;");
    let mut all: Vec<String> = declarations(&style)
        .into_iter()
        .filter(|(name, _)| !properties.iter().any(|(other, _)| other == name))
        .map(|(name, value)| format!("{name}:{value}"))
        .collect();
    all.extend(properties.iter().map(|(name, value)| format!("{name}:{value}")));
    with_attribute(tag, "style", Some(&all.join(";")))
}

fn is_hidden(tag: &str) -> bool {
    let styled =
        attribute(tag, "style").and_then(|style| declarations(style).into_iter().rev().find(|(name, _)| *name == "display").map(|(_, value)| value));
    styled.or_else(|| attribute(tag, "display")).is_some_and(|display| display.trim() == "none")
}

impl Source {
    /// Takes the text of an SVG apart.
    ///
    /// # Errors
    ///
    /// When it is not well formed, or its root is no `svg`.
    pub fn read(text: &str) -> Result<Self, String> {
        let options = ParsingOptions { allow_dtd: true, ..Default::default() };
        let document = Document::parse_with_options(text, options).map_err(|error| format!("unsupported-format: the SVG cannot be read: {error}"))?;
        let mut elements: Vec<Element> = Vec::new();
        let mut places: HashMap<NodeId, usize> = HashMap::new();
        let element = |node: &Node<'_, '_>, places: &HashMap<NodeId, usize>, elements: &[Element]| {
            let range = node.range();
            let own = text.get(range.clone()).filter(|own| own.starts_with('<'))?;
            let written = written_name(own).to_owned();
            let name = node.tag_name().name().to_owned();
            if written.rsplit(':').next() != Some(name.as_str()) {
                return None;
            }
            let parent = node.parent_element().and_then(|parent| places.get(&parent.id())).copied();
            let above = parent.and_then(|parent| elements.get(parent));
            // What an entity of the file's head stands for is not where it is drawn.
            if above.is_some_and(|above| !(above.tag_end <= range.start && range.end <= above.range.end)) {
                return None;
            }
            let end = tag_end(own)?;
            let tag = own.get(..end)?;
            let is_drawn = DRAWN.contains(&name.as_str()) && above.is_none_or(|above| above.is_drawn && !ELSEWHERE.contains(&above.name.as_str()));
            Some(Element {
                tag_end: range.start + end,
                parent: parent.unwrap_or(ROOT),
                written,
                id: node.attribute("id").map(str::to_owned),
                is_hidden: is_drawn && is_hidden(tag),
                is_drawn,
                name,
                range,
            })
        };
        for node in document.descendants().filter(Node::is_element) {
            if node.parent_element().is_some_and(|parent| !places.contains_key(&parent.id())) {
                continue;
            }
            let Some(element) = element(&node, &places, &elements) else {
                if elements.is_empty() {
                    return Err("unsupported-format: the SVG cannot be read".to_owned());
                }
                continue;
            };
            places.insert(node.id(), elements.len());
            elements.push(element);
        }
        if elements.first().is_none_or(|root| root.name != "svg") {
            return Err("unsupported-format: the file is no SVG".to_owned());
        }
        let sheet: String = document.descendants().filter(|node| node.tag_name().name() == "style").filter_map(|node| node.text()).collect();
        let has_link = text.contains("<?xml-stylesheet") || document.descendants().any(|node| node.tag_name().name() == "link");
        Ok(Self { has_sheet: !sheet.trim().is_empty() || has_link, is_firm: text.contains("!important"), sheet, text: Arc::from(text), elements })
    }

    pub fn element(&self, at: usize) -> Option<&Element> {
        self.elements.get(at)
    }

    pub fn cut(&self, range: Range<usize>) -> &str {
        self.text.get(range).unwrap_or_default()
    }

    /// The start tag of an element.
    pub fn tag(&self, at: usize) -> &str {
        self.element(at).map_or("", |element| self.cut(element.range.start..element.tag_end))
    }

    /// All of an element.
    pub fn of(&self, at: usize) -> &str {
        self.element(at).map_or("", |element| self.cut(element.range.clone()))
    }

    /// The elements an element lies in, from the one that holds it up to the root.
    pub fn above(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        let next = |at: usize| (at != ROOT).then(|| self.element(at).map_or(ROOT, |element| element.parent));
        std::iter::successors(next(at), move |at| next(*at))
    }

    pub fn holds(&self, outer: usize, inner: usize) -> bool {
        outer == inner || self.above(inner).any(|above| above == outer)
    }

    /// The outermost element around `at`, or itself, that is drawn as one.
    pub fn one_with(&self, at: usize) -> usize {
        let closed = |at: &usize| *at != ROOT && self.element(*at).is_some_and(|element| !element.is_open());
        self.above(at).filter(closed).last().unwrap_or(at)
    }

    /// Where what an element holds ends.
    pub fn inner_end(&self, at: usize) -> usize {
        let Some(element) = self.element(at) else { return self.text.len() };
        if element.is_closed() { element.tag_end } else { element.tag_end + self.cut(element.tag_end..element.range.end).rfind("</").unwrap_or(0) }
    }

    /// The text to read what is drawn from: every element that is drawn has a name of its own, and none is
    /// hidden by itself. Answers which name is whose, too.
    pub fn marked(&self) -> (String, HashMap<String, usize>) {
        let mut names: HashMap<String, usize> = HashMap::new();
        let taken: BTreeSet<&str> = self.elements.iter().filter(|element| !element.is_drawn).filter_map(|element| element.id.as_deref()).collect();
        let mut text = String::with_capacity(self.text.len() + self.elements.len() * 24);
        let mut from = 0;
        for (at, element) in self.elements.iter().enumerate().filter(|(at, element)| *at != ROOT && element.is_drawn) {
            let own = element.id.as_deref().filter(|id| !id.is_empty() && !taken.contains(id) && !names.contains_key(*id) && !id.starts_with(MARK));
            let mut tag = None;
            match own {
                Some(id) => names.insert(id.to_owned(), at),
                None => {
                    let id = format!("{MARK}{at}");
                    tag = Some(with_attribute(self.tag(at), "id", Some(&id)));
                    names.insert(id, at)
                }
            };
            if element.is_hidden {
                let held = tag.unwrap_or_else(|| self.tag(at).to_owned());
                tag = Some(with_style(&held, &[("display", "inline".to_owned())]));
            }
            if let Some(tag) = tag {
                text.push_str(self.cut(from..element.range.start));
                text.push_str(&tag);
                from = element.tag_end;
            }
        }
        let root = self.element(ROOT);
        if root.is_some_and(|root| !root.is_closed()) && attribute(self.tag(ROOT), "viewBox").is_some() {
            let end = self.inner_end(ROOT);
            let prefix = root.and_then(|root| root.written.rsplit_once(':')).map(|(prefix, _)| format!("{prefix}:")).unwrap_or_default();
            text.push_str(self.cut(from..end));
            text.push_str(&format!(
                r##"<{prefix}path id="{PROBE}" d="M0 0H1V1H0Z" style="display:inline;visibility:visible;fill:#000;fill-opacity:0;stroke:none;transform:none"/>"##
            ));
            from = end;
        }
        text.push_str(self.cut(from..self.text.len()));
        (text, names)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const FILE: &str = r##"<?xml version="1.0"?>
<!-- made by hand -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><defs><path id="p" d="M0 0"/></defs>
  <g class='a > b'><rect id="r" width="4"/><use href="#p"/><path d="M1 1" style="display : none"/></g>
</svg>
"##;

    #[test]
    fn elements_are_where_they_are_written() {
        let source = Source::read(FILE).unwrap();
        let names: Vec<&str> = source.elements.iter().map(|element| element.name.as_str()).collect();
        assert_eq!(names, ["svg", "defs", "path", "g", "rect", "use", "path"]);
        assert_eq!(source.tag(3), "<g class='a > b'>");
        assert_eq!(source.of(4), r#"<rect id="r" width="4"/>"#);
        assert_eq!(source.above(4).collect::<Vec<_>>(), [3, ROOT]);
        assert_eq!(source.elements.iter().map(|element| element.is_drawn).collect::<Vec<_>>(), [true, false, false, true, true, true, true]);
        assert!(source.elements[6].is_hidden && !source.elements[4].is_hidden);
        assert_eq!(source.cut(source.inner_end(ROOT)..FILE.len()), "</svg>\n");
        let (marked, marks) = source.marked();
        assert_eq!((marks["r"], marks[&format!("{MARK}3")]), (4, 3));
        assert!(marked.contains("display:inline") && marked.contains(PROBE) && marked.starts_with("<?xml version"), "{marked}");
    }

    #[test]
    fn attributes_change_and_the_rest_stays() {
        let tag = r#"<path  d = 'M0 0' style="fill:red; stroke : url(data:a;b) ;opacity:.5" />"#;
        assert_eq!(attribute(tag, "d"), Some("M0 0"));
        assert_eq!(with_style(tag, &[("fill", "#00FF00".into())]), r##"<path  d = 'M0 0' style="stroke:url(data:a;b);opacity:.5;fill:#00FF00" />"##);
        assert_eq!(with_attribute(tag, "transform", Some("scale(2)")).matches(r#"<path transform="scale(2)"  d"#).count(), 1);
        assert_eq!(with_attribute(r#"<g id="a" class="b">"#, "id", None), r#"<g class="b">"#);
        assert_eq!(with_attribute("<g/>", "id", Some("x")), r#"<g id="x"/>"#);
        assert_eq!(
            with_style(r#"<g style="font-family:&quot;A&quot;;fill:red">"#, &[("fill", "none".into())]),
            r#"<g style="font-family:&quot;A&quot;;fill:none">"#
        );
    }
}
