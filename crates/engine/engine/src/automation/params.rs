//! Parameter parsing helpers shared by commands (lenient: agents send numbers as strings, ids as
//! "12" or "0:12"). A colour is the shared `kdm.Color` object, never a bare string.

use kition_design_color::{BlendMode, Color, Paint};
use kition_design_doc::NodeId;
use serde_json::{Value, json};

use crate::{EngineError, Result, Session, bad};

pub fn get<'a>(p: &'a Value, key: &str) -> Option<&'a Value> {
    p.get(key).filter(|v| !v.is_null())
}

pub fn f64_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        Value::String(s) => s.trim().trim_end_matches("px").trim_end_matches('%').trim().parse::<f64>().ok().filter(|f| f.is_finite()),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

pub fn num(p: &Value, key: &str) -> Option<f64> {
    get(p, key).and_then(f64_of)
}

/// `key` when it is there: a number (or its digits as text), or an error naming it, what it got
/// and the form to send. Missing and `null` mean "none", so the caller's default applies only to a
/// parameter left out, never to one given in a form the command does not read.
pub fn num_opt(p: &Value, key: &str) -> Result<Option<f64>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => f64_of(v).map(Some).ok_or_else(|| misread(key, v, "a number")),
    }
}

/// `key`, or `d` when it is left out ([`num_opt`]: a value that is no number is refused).
pub fn num_or(p: &Value, key: &str, d: f64) -> Result<f64> {
    Ok(num_opt(p, key)?.unwrap_or(d))
}

/// `key` when it is there: a boolean (`true`, `1`, `"yes"`, `"on"`, … as [`bool_of`] reads it),
/// or an error naming it. Missing and `null` mean "none".
pub fn bool_opt(p: &Value, key: &str) -> Result<Option<bool>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => bool_of(v).map(Some).ok_or_else(|| misread(key, v, "true or false")),
    }
}

/// The refusal of parameter `key`, given as `v`, which is not `form`. It names no command: the
/// session names the command it refuses ([`EngineError::named`]).
pub fn misread(key: &str, v: &Value, form: &str) -> EngineError {
    EngineError::BadParams { cmd: String::new(), msg: format!("`{key}` must be {form} (got {})", shown(v)) }
}

pub fn req_num(cmd: &str, p: &Value, key: &str) -> Result<f64> {
    num(p, key).ok_or_else(|| bad(cmd, format!("`{key}` must be a number")))
}

/// A list index from params: a whole number, never negative (no casting -1 to 0).
pub fn req_index(cmd: &str, p: &Value, key: &str) -> Result<usize> {
    let k = req_num(cmd, p, key)?;
    if !(0.0..1e9).contains(&k) || k.fract() != 0.0 {
        return Err(bad(cmd, format!("`{key}` out of range")));
    }
    Ok(k as usize)
}

pub fn string(p: &Value, key: &str) -> Option<String> {
    match get(p, key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub fn req_string(cmd: &str, p: &Value, key: &str) -> Result<String> {
    string(p, key).ok_or_else(|| bad(cmd, format!("`{key}` must be a string")))
}

pub fn boolean(p: &Value, key: &str) -> Option<bool> {
    bool_of(get(p, key)?)
}

/// A lenient boolean: `true`, `1`, `"yes"`, `"on"`…
pub fn bool_of(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_f64().map(|f| f != 0.0),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Some(true),
            "false" | "no" | "off" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

pub fn id_of(v: &Value) -> Option<NodeId> {
    match v {
        Value::Number(n) => n.as_u64().map(NodeId),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

pub fn id(p: &Value, key: &str) -> Option<NodeId> {
    get(p, key).and_then(id_of)
}

pub fn req_id(cmd: &str, p: &Value, key: &str) -> Result<NodeId> {
    id(p, key).ok_or_else(|| bad(cmd, format!("`{key}` must be a node id")))
}

/// The offending value for an error message, cut to a few dozen characters so a huge param
/// doesn't end up in the error whole.
pub fn shown(v: &Value) -> String {
    const MAX: usize = 40;
    let text = v.to_string();
    match text.char_indices().nth(MAX) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

/// `key` when it is there: a layer id, or an error naming it. Missing and `null` mean "none", so a
/// command can tell "no parent given" (use the page) from "a parent was given that isn't an id" —
/// which is a mistake, not the default. Without this, `{"$step": 0}` reaching a param that isn't
/// resolved yet silently becomes "no parent" and the layer lands on the page.
pub fn opt_id(cmd: &str, p: &Value, key: &str) -> Result<Option<NodeId>> {
    match get(p, key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => id_of(v).map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be a node id (got {})", shown(v)))),
    }
}

/// `key` when it is there: a whole, non-negative number, or an error. Missing means "none".
pub fn opt_index(cmd: &str, p: &Value, key: &str) -> Result<Option<usize>> {
    match get(p, key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => req_index(cmd, p, key).map(Some),
    }
}

/// `ids` (array), `id` (single), or the current selection.
pub fn targets(s: &Session, p: &Value) -> Vec<NodeId> {
    if let Some(Value::Array(a)) = get(p, "ids") {
        return a.iter().filter_map(id_of).collect();
    }
    if let Some(i) = id(p, "id") {
        return vec![i];
    }
    s.selection()
}

/// Like [`targets`] but an unparseable `ids` entry, an unparseable `id`, or an empty result is an
/// error: naming something that isn't a layer is a mistake, not an empty selection. An explicit
/// `null` says the same as leaving the key out.
pub fn req_targets(cmd: &str, s: &Session, p: &Value) -> Result<Vec<NodeId>> {
    match get(p, "ids") {
        Some(Value::Array(a)) => {
            if let Some(v) = a.iter().find(|v| id_of(v).is_none()) {
                return Err(bad(cmd, format!("`ids`: every entry must be a node id (got {})", shown(v))));
            }
        }
        Some(Value::Null) | None => {
            if let Some(v) = get(p, "id").filter(|v| !v.is_null())
                && id_of(v).is_none()
            {
                return Err(bad(cmd, format!("`id` must be a node id (got {})", shown(v))));
            }
        }
        Some(v) => return Err(bad(cmd, format!("`ids` must be an array (got {})", shown(v)))),
    }
    let t = targets(s, p);
    if t.is_empty() {
        return Err(EngineError::Disabled(cmd.to_string(), "nothing is selected (pass `ids`)".into()));
    }
    if let Ok(doc) = s.doc() {
        for i in &t {
            if !doc.contains(*i) {
                return Err(EngineError::NoNode(*i));
            }
        }
    }
    Ok(t)
}

/// The variety parameter `kind` (`None` when it is left out). A `type` parameter is refused with
/// the name to use.
pub fn kind(cmd: &str, p: &Value) -> Result<Option<String>> {
    if get(p, "type").is_some() {
        return Err(bad(cmd, "`type` is not a parameter: the variety is `kind`"));
    }
    Ok(string(p, "kind"))
}

/// The required variety parameter `kind` ([`kind`]).
pub fn req_kind(cmd: &str, p: &Value) -> Result<String> {
    kind(cmd, p)?.ok_or_else(|| bad(cmd, "`kind` is required"))
}

/// A colour parameter: a `kdm.Color` object (`{"rgb": "#RRGGBB"}`, `alpha` 0 to 1 when not opaque).
pub fn color_of(v: &Value) -> Option<Color> {
    kition_design_color::kdm::from_json(v).ok()
}

pub fn color(p: &Value, key: &str) -> Option<Color> {
    get(p, key).and_then(color_of)
}

/// The colour `v` given as parameter `key`, or an error that names the parameter, what it got and
/// how to write a colour.
pub fn color_res(cmd: &str, key: &str, v: &Value) -> Result<Color> {
    kition_design_color::kdm::from_json(v).map_err(|e| bad(cmd, format!("`{key}`: {e}")))
}

/// Required colour parameter `key` ([`color_res`]).
pub fn req_color(cmd: &str, p: &Value, key: &str) -> Result<Color> {
    match get(p, key) {
        Some(v) => color_res(cmd, key, v),
        None => Err(bad(cmd, format!("`{key}` is required; {}", kition_design_color::kdm::HOW))),
    }
}

/// Read the friendlier paint/effect JSON that the docs and MCP tools describe as the engine's own
/// form: `{"kind":"linearGradient"}` becomes `{"kind":"gradient","shape":"linear"}`, gradients get default
/// handles (top to bottom) when `from`/`to`/`width` are missing, and stops given as plain colours
/// (`kdm.Color` objects) are spread evenly. Anything else is left for serde to refuse.
pub fn normalize_paint(v: &mut Value) {
    normalize_paintish(v, 0);
}

fn normalize_paintish(v: &mut Value, depth: usize) {
    if depth > 16 {
        return;
    }
    match v {
        Value::Array(a) => {
            for x in a {
                normalize_paintish(x, depth + 1);
            }
        }
        Value::Object(o) => {
            let is_gradient = o.get("kind").and_then(Value::as_str).is_some_and(|t| t.to_ascii_lowercase().contains("gradient"));
            if is_gradient {
                // Accept {"kind":"linearGradient"} as well as {"kind":"gradient","shape":"linear"}.
                if let Some(t) = o.get("kind").and_then(Value::as_str).map(str::to_ascii_lowercase)
                    && t != "gradient"
                {
                    let shape = t.trim_end_matches("gradient").to_string();
                    o.insert("kind".into(), json!("gradient"));
                    o.entry("shape").or_insert(json!(if shape.is_empty() { "linear".to_string() } else { shape }));
                }
                o.entry("shape").or_insert(json!("linear"));
                let linear = o.get("shape").and_then(Value::as_str) == Some("linear");
                let xy = |(x, y): (f64, f64)| json!({"x": x, "y": y});
                let (from, to, width) = if linear { ((0.5, 0.0), (0.5, 1.0), (-0.5, 0.0)) } else { ((0.5, 0.5), (0.5, 1.0), (1.0, 0.5)) };
                o.entry("from").or_insert(xy(from));
                o.entry("to").or_insert(xy(to));
                // A linear gradient's width handle goes square to its axis (else its bands skew,
                // or vanish when the handle lies on the axis).
                let pt = |k: &str| o.get(k).and_then(|p| Some((p.get("x")?.as_f64()?, p.get("y")?.as_f64()?)));
                if linear
                    && !o.contains_key("width")
                    && let (Some(f), Some(t)) = (pt("from"), pt("to"))
                {
                    o.insert("width".into(), xy((f.0 - (t.1 - f.1), f.1 + (t.0 - f.0))));
                }
                o.entry("width").or_insert(xy(width));
                if let Some(Value::Array(stops)) = o.get_mut("stops") {
                    let n = stops.len();
                    for (i, s) in stops.iter_mut().enumerate() {
                        if let Some(c) = color_of(s).filter(|_| s.get("color").is_none()) {
                            let pos = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
                            *s = json!({"position": pos, "color": c});
                        } else {
                            normalize_paintish(s, depth + 1);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// The refusal of `key`'s value `v` that is no paint: what was given and how a colour is written.
pub fn not_paints(key: &str, what: &str, v: &Value) -> String {
    let mut got = v.to_string();
    if got.chars().count() > 120 {
        got = got.chars().take(120).collect::<String>() + "…";
    }
    format!(
        "`{key}` must be {what}; got {got}; a paint is {{\"kind\": \"solid\", \"color\": …}}, a gradient, an image or a pattern, and {}",
        kition_design_color::kdm::HOW
    )
}

/// A paint from JSON: a colour (`kdm.Color`, solid), a full paint object or its shorthand
/// ([`normalize_paint`]). `None` for anything else, a paint with a member it does not read or a
/// list in place of a point among them ([`paint_at`] says which).
pub fn paint_of(v: &Value) -> Option<Paint> {
    paint_in("paint", v).ok().flatten()
}

/// The paint `v` is, `Ok(None)` when it is none, or `Err` with the part of it that is not read as
/// given ([`unread`], `at` names it).
fn paint_in(at: &str, v: &Value) -> std::result::Result<Option<Paint>, String> {
    if let Some(c) = color_of(v) {
        return Ok(Some(Paint::solid(c)));
    }
    let mut v = v.clone();
    normalize_paint(&mut v);
    let reread = |given: &Value| serde_json::from_value::<Paint>(given.clone()).ok().and_then(|p| serde_json::to_value(p).ok());
    if let Some(why) = unread(at, &v, &reread) {
        return Err(why);
    }
    let Ok(mut p) = serde_json::from_value::<Paint>(v) else { return Ok(None) };
    p.opacity = if p.opacity.is_finite() { p.opacity.clamp(0.0, 1.0) } else { 1.0 };
    Ok(Some(p))
}

pub fn paints_of(v: &Value) -> Option<Vec<Paint>> {
    match v {
        Value::Array(a) => a.iter().map(paint_of).collect(),
        other => paint_of(other).map(|p| vec![p]),
    }
}

/// Parameter `key`'s value `v` as a paint ([`paint_of`]), or a refusal naming the part of it that
/// is not read as given, else saying it must be `what` and how a paint is written ([`not_paints`]).
pub fn paint_at(cmd: &str, key: &str, what: &str, v: &Value) -> Result<Paint> {
    match paint_in(key, v) {
        Ok(Some(p)) => Ok(p),
        Ok(None) => Err(bad(cmd, not_paints(key, what, v))),
        Err(why) => Err(bad(cmd, why)),
    }
}

/// Parameter `key`'s value `v` as paints: a list of them or one ([`paint_at`]).
pub fn paints_at(cmd: &str, key: &str, what: &str, v: &Value) -> Result<Vec<Paint>> {
    match v {
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, item)| match paint_in(&format!("{key}[{i}]"), item) {
                Ok(Some(p)) => Ok(p),
                Ok(None) => Err(bad(cmd, not_paints(key, what, v))),
                Err(why) => Err(bad(cmd, why)),
            })
            .collect(),
        other => paint_at(cmd, key, what, other).map(|p| vec![p]),
    }
}

pub fn blend(p: &Value, key: &str) -> Option<BlendMode> {
    string(p, key).and_then(|s| BlendMode::from_name(&s))
}

/// `key` read into `T` ([`read_as`]); `None` when it is left out.
pub fn parse<T: serde::de::DeserializeOwned + serde::Serialize>(cmd: &str, p: &Value, key: &str) -> Result<Option<T>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => read_as(cmd, key, v).map(Some),
    }
}

/// `v`, the value of parameter `at`, read into `T`; refused when serde refuses it, and also when
/// serde would read it other than as given ([`unread`]): a list where `T` holds an object, or a
/// member `T` does not read.
pub fn read_as<T: serde::de::DeserializeOwned + serde::Serialize>(cmd: &str, at: &str, v: &Value) -> Result<T> {
    let value: T = serde_json::from_value(v.clone()).map_err(|e| bad(cmd, format!("`{at}`: {e}")))?;
    let reread = |given: &Value| serde_json::from_value::<T>(given.clone()).ok().and_then(|t| serde_json::to_value(t).ok());
    match unread(at, v, &reread) {
        Some(why) => Err(bad(cmd, why)),
        None => Ok(value),
    }
}

/// What reading `given` (the value of parameter `at`) with `reread` does not keep as given, in the
/// words of a refusal, or `None` when it reads every part. `reread` answers the value read, written
/// back as JSON. Serde reads a struct from a list by position and drops a member it does not know,
/// both without a word; a command takes neither:
/// - a list where the value read is an object: "`offset` is [3,4]: it is an object {x, y}";
/// - a member the value read ignores (`null` for it reads the same): "`paint.opacty` is no member
///   of `paint`: it takes …".
pub fn unread(at: &str, given: &Value, reread: &dyn Fn(&Value) -> Option<Value>) -> Option<String> {
    let base = reread(given)?;
    unread_in(at, "", given, &base, given, &base, reread)
}

fn unread_in(
    at: &str,
    pointer: &str,
    given: &Value,
    read_back: &Value,
    root: &Value,
    base: &Value,
    reread: &dyn Fn(&Value) -> Option<Value>,
) -> Option<String> {
    match (given, read_back) {
        (Value::Array(_), Value::Object(members)) => {
            let names: Vec<&str> = members.keys().map(String::as_str).collect();
            Some(format!("`{at}` is {}: it is an object {{{}}}", shown(given), names.join(", ")))
        }
        (Value::Object(given_members), Value::Object(members)) => {
            for (key, value) in given_members.iter().filter(|(_, value)| !value.is_null()) {
                let path = format!("{at}.{key}");
                let pointer = format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"));
                match members.get(key) {
                    Some(read_member) => {
                        if let Some(why) = unread_in(&path, &pointer, value, read_member, root, base, reread) {
                            return Some(why);
                        }
                    }
                    None => {
                        let mut probe = root.clone();
                        if let Some(slot) = probe.pointer_mut(&pointer) {
                            *slot = Value::Null;
                        }
                        if reread(&probe).as_ref() == Some(base) {
                            let names: Vec<&str> = members.keys().map(String::as_str).collect();
                            return Some(format!("`{path}` is no member of `{at}`: it takes {}", names.join(", ")));
                        }
                    }
                }
            }
            None
        }
        (Value::Array(items), Value::Array(read_items)) if items.len() == read_items.len() => items
            .iter()
            .zip(read_items)
            .enumerate()
            .find_map(|(i, (item, read_item))| unread_in(&format!("{at}[{i}]"), &format!("{pointer}/{i}"), item, read_item, root, base, reread)),
        _ => None,
    }
}
