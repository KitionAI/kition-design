//! Marks for logos: plain figures drawn for this kit, in 100 × 100 (`data/marks.json`).

use std::sync::LazyLock;

use serde_json::Value;

use super::{data, text_of};

pub struct Part {
    pub d: &'static str,
    /// `main` or `accent`, or `hole`: the color of what is behind the mark.
    pub paint: &'static str,
    pub turn: f64,
}

pub struct Mark {
    pub id: &'static str,
    /// Words it is found by.
    pub about: &'static str,
    pub parts: Vec<Part>,
}

pub static MARKS: LazyLock<Vec<Mark>> = LazyLock::new(|| {
    let part = |held: &'static Value| {
        Some(Part { d: text_of(held, "d")?, paint: text_of(held, "paint")?, turn: held.get("turn").and_then(Value::as_f64).unwrap_or_default() })
    };
    let read = |held: &'static Value| {
        let parts = held.get("parts")?.as_array()?.iter().map(part).collect::<Option<_>>()?;
        Some(Mark { id: text_of(held, "id")?, about: text_of(held.get("about")?, "en")?, parts })
    };
    data("marks").iter().filter_map(read).collect()
});
