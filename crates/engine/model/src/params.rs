//! Reading command parameters: what is missing or wrong is an `invalid-params` that names it.

use kition_kit::kdm::ObjectId;
use kition_kit::session::KitError;
use kition_visual_kdm::types;
use serde_json::{Map, Value};

pub type Result<T> = std::result::Result<T, KitError>;

/// The most objects one command changes: all the layers a design has.
pub const MAX_OBJECTS: usize = kition_visual_kdm::MAX_LAYERS;

pub fn invalid(message: impl std::fmt::Display) -> KitError {
    KitError::new(format!("invalid-params: {message}"))
}

pub fn not_found(message: impl std::fmt::Display) -> KitError {
    KitError::new(format!("not-found: {message}"))
}

/// There is no object of the type `ty` with this id.
pub fn missing(ty: &str, id: &ObjectId) -> KitError {
    not_found(format!("there is no {}", named(ty, id)))
}

/// What is written before the id of an object where it is read and written: `layer:…`.
pub const PREFIXES: [(&str, &str); 4] =
    [(types::PAGE, "page:"), (types::LAYER, "layer:"), (types::SWATCH, "swatch:"), (types::TEXT_STYLE, "textStyle:")];

/// An id as it is read and written: `page:…` for the page `…`.
pub fn typed(ty: &str, id: &ObjectId) -> Value {
    Value::String(named(ty, id))
}

/// The id as commands and answers name the object: `page:…`.
pub fn named(ty: &str, id: &ObjectId) -> String {
    let prefix = PREFIXES.iter().find(|(of, _)| *of == ty).map_or("", |(_, prefix)| prefix);
    format!("{prefix}{}", id.as_str())
}

/// The object an id names, with or without what is written before it.
pub fn bare(text: &str) -> ObjectId {
    ObjectId::from_string(PREFIXES.iter().find_map(|(_, prefix)| text.strip_prefix(prefix)).unwrap_or(text))
}

/// A command's parameters, or one object among them.
#[derive(Clone, Copy)]
pub struct Params<'a> {
    map: &'a Map<String, Value>,
    /// The parameter the object is, for messages: `frame.`.
    at: Option<&'a str>,
}

impl<'a> Params<'a> {
    pub fn new(value: &'a Value) -> Result<Self> {
        Ok(Self { map: value.as_object().ok_or_else(|| invalid("params must be an object"))?, at: None })
    }

    fn name(&self, key: &str) -> String {
        self.at.map_or_else(|| format!("`{key}`"), |of| format!("`{of}.{key}`"))
    }

    /// What is given for `key`; `null` is not given.
    pub fn given(&self, key: &str) -> Option<&'a Value> {
        self.map.get(key).filter(|value| !value.is_null())
    }

    /// Whether `key` is `null`: an optional value to take away.
    pub fn cleared(&self, key: &str) -> bool {
        self.map.get(key).is_some_and(Value::is_null)
    }

    pub fn wrong(&self, key: &str, is: impl std::fmt::Display) -> KitError {
        invalid(format!("{} {is}", self.name(key)))
    }

    fn need<T>(&self, key: &str, found: Option<T>, what: &str) -> Result<T> {
        found.ok_or_else(|| self.wrong(key, format!("is required: {what}")))
    }

    pub fn opt_text(&self, key: &str) -> Result<Option<&'a str>> {
        self.given(key).map(|value| value.as_str().ok_or_else(|| self.wrong(key, "must be a string"))).transpose()
    }

    pub fn text(&self, key: &str) -> Result<&'a str> {
        self.need(key, self.opt_text(key)?, "a string")
    }

    /// A name: 1 to 200 characters, not blank.
    pub fn title(&self, key: &str) -> Result<&'a str> {
        let name = self.text(key)?;
        if name.trim().is_empty() || name.chars().count() > 200 { Err(self.wrong(key, "must be 1 to 200 characters, not blank")) } else { Ok(name) }
    }

    pub fn word(&self, key: &str, words: &[&'static str]) -> Result<Option<&'static str>> {
        let Some(text) = self.opt_text(key)? else { return Ok(None) };
        words
            .iter()
            .find(|word| **word == text)
            .copied()
            .map(Some)
            .ok_or_else(|| self.wrong(key, format!("is one of {}, not {text:?}", words.join(", "))))
    }

    pub fn flag(&self, key: &str) -> Result<Option<bool>> {
        self.given(key).map(|value| value.as_bool().ok_or_else(|| self.wrong(key, "must be true or false"))).transpose()
    }

    pub fn number(&self, key: &str, least: f64, most: f64) -> Result<Option<f64>> {
        let Some(value) = self.given(key) else { return Ok(None) };
        value
            .as_f64()
            .filter(|number| (least..=most).contains(number))
            .map(Some)
            .ok_or_else(|| self.wrong(key, format!("is {value}: it is a number from {least} to {most}")))
    }

    pub fn whole(&self, key: &str, least: i64, most: i64) -> Result<Option<i64>> {
        let Some(value) = self.given(key) else { return Ok(None) };
        value
            .as_i64()
            .or_else(|| value.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64))
            .filter(|number| (least..=most).contains(number))
            .map(Some)
            .ok_or_else(|| self.wrong(key, format!("is {value}: it is a whole number from {least} to {most}")))
    }

    pub fn require<T>(&self, key: &str, found: Option<T>) -> Result<T> {
        found.ok_or_else(|| self.wrong(key, "is required"))
    }

    pub fn opt_id(&self, key: &str) -> Result<Option<ObjectId>> {
        Ok(self.opt_text(key)?.map(bare))
    }

    pub fn id(&self, key: &str) -> Result<ObjectId> {
        Ok(bare(self.text(key)?))
    }

    /// Ids, each once, at least one.
    pub fn ids(&self, key: &str) -> Result<Vec<ObjectId>> {
        let list = self.given(key).and_then(Value::as_array).ok_or_else(|| self.wrong(key, "must be a list of ids"))?;
        if list.is_empty() || list.len() > MAX_OBJECTS {
            return Err(self.wrong(key, format!("holds {} ids: it is 1 to {MAX_OBJECTS}", list.len())));
        }
        let mut seen = std::collections::HashSet::with_capacity(list.len());
        let mut ids = Vec::with_capacity(list.len());
        for (index, item) in list.iter().enumerate() {
            let id = item.as_str().map(bare).ok_or_else(|| invalid(format!("`{key}[{index}]` must be an id, a string")))?;
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    /// An object among them, to be read with these same functions.
    pub fn object(&self, key: &'a str) -> Result<Option<Params<'a>>> {
        let read = |value: &'a Value| value.as_object().map(|map| Params { map, at: Some(key) }).ok_or_else(|| self.wrong(key, "must be an object"));
        self.given(key).map(read).transpose()
    }

    /// Every member that is written, `null` or not.
    pub fn names(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.map.keys().map(String::as_str)
    }

    /// Refuses a member that is not one of `known`.
    pub fn only(&self, known: &[&str]) -> Result<()> {
        match self.map.keys().filter(|key| !known.contains(&key.as_str())).min() {
            Some(key) => Err(self.wrong(key, format!("is not known here: {} are", known.join(", ")))),
            None => Ok(()),
        }
    }
}
