//! What an agent sees of the kit, and nothing else (the agent interface standard, kition-sdk
//! `docs/standards/agent-interface.md`): one id for each object ([`ids`]) in every parameter,
//! answer, read and diagnostic. The engine and the person's editor keep their own numbers and
//! words; an agent's call is turned into the engine's here, and the engine's answer back.

use kition_design_doc::{Document, NodeId};
use serde_json::{Map, Value, json};

pub(crate) mod fixes;
pub(crate) mod hooks;
pub(crate) mod ids;
pub(crate) mod kept;
pub(crate) mod props;

use ids::Names;

/// The commands an agent runs as the engine has them, ids aside ([`engine_params`]): the comments,
/// undo and redo, the file's properties, and the reads Kition's tools run for it.
pub(crate) const PASSED: &[&str] = &[
    "comment.list",
    "comment.add",
    "comment.reply",
    "comment.edit",
    "comment.resolve",
    "comment.react",
    "comment.markRead",
    "comment.link",
    "comment.people",
    "edit.undo",
    "edit.redo",
    "file.properties",
    "file.inspect",
    "file.render",
    "file.export",
];

/// What `kit.json` keeps for the person (`agent.editorOnly`): each command or `command#param` with
/// what an agent uses instead.
pub(crate) fn editor_only() -> &'static Map<String, Value> {
    static TABLE: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let manifest: Value = serde_json::from_str(include_str!("../../../../kit.json")).unwrap_or(Value::Null);
        manifest.pointer("/agent/editorOnly").and_then(Value::as_object).cloned().unwrap_or_default()
    })
}

/// The editor's state `kit.json` names (`engine.editorState`): the current page, the selection, the
/// view, the edit modes. The headless kit leaves them out of what its agent reads
/// (`kition_kit::document_content`); the open editor's agent reads ([`crate::DesignDocument`]'s
/// `agent_inspect`) leave them out the same way.
pub(crate) fn editor_state() -> &'static [String] {
    static KEYS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let manifest: Value = serde_json::from_str(include_str!("../../../../kit.json")).unwrap_or(Value::Null);
        manifest
            .pointer("/engine/editorState")
            .and_then(Value::as_array)
            .map(|keys| keys.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default()
    })
}

/// The refusal of a command or parameter `kit.json` keeps for the person, worded as Kition's
/// tools word it.
pub(crate) fn refuse_editor_only(command: &str, params: &Value) -> Result<(), String> {
    let table = editor_only();
    if let Some(instead) = table.get(command).and_then(Value::as_str) {
        return Err(format!("unknown-command: `{command}` is the editor's, not an agent's command (agent.editorOnly): use {instead}"));
    }
    for key in params.as_object().into_iter().flat_map(|p| p.keys()) {
        if let Some(instead) = table.get(&format!("{command}#{key}")).and_then(Value::as_str) {
            return Err(format!("invalid-params: `{command}` `{key}` is the editor's, not an agent's (agent.editorOnly): use {instead}"));
        }
    }
    Ok(())
}

/// Parameters that always name a layer or a page, at the top of a command's parameters: a number
/// there is refused, an id is turned into the engine's number.
const NAMING: &[(&str, Names)] = &[
    ("ids", Names::Layer),
    ("parent", Names::LayerOrPage),
    ("node", Names::Layer),
    ("component", Names::Layer),
    ("dest", Names::Layer),
    ("layer", Names::Layer),
    ("source", Names::Layer),
];

/// Parameters that name a layer or a page when they hold an id, and are something else otherwise
/// (`"all"`, a word, an index): only an id there is turned into the engine's number.
const MAYBE_NAMING: &[&str] = &["page", "target", "frame", "from", "to", "start", "text", "path"];

/// An agent's parameters for engine command `command`, the ids turned into the engine's numbers.
pub(crate) fn engine_params(doc: &Document, command: &str, params: &Value) -> Result<Value, String> {
    let Some(given) = params.as_object().filter(|_| !crate::agent::owns(command)) else { return Ok(params.clone()) };
    let mut out = given.clone();
    if command.starts_with("comment.") {
        return comment_params(doc, command, out);
    }
    if let Some(id) = given.get("id") {
        let names = if command.starts_with("page.") { Names::Page } else { Names::LayerOrPage };
        out.insert("id".into(), Value::from(ids::engine_id(doc, id, "id", names)?.0));
    }
    for (key, names) in NAMING {
        let Some(value) = given.get(*key).filter(|v| !v.is_null()) else { continue };
        // The tools' own export of the whole page (`agent.export.params`).
        if command == "file.export" && *key == "ids" && value.as_array().is_some_and(Vec::is_empty) {
            continue;
        }
        let converted = match value {
            Value::Array(_) => Value::from(ids::engine_ids(doc, value, key, *names)?.into_iter().map(|id| id.0).collect::<Vec<_>>()),
            one => Value::from(ids::engine_id(doc, one, key, *names)?.0),
        };
        out.insert((*key).to_owned(), converted);
    }
    for key in MAYBE_NAMING {
        if let Some(text) = given.get(*key).and_then(Value::as_str)
            && kition_design_kdm::text_node(text).is_some()
        {
            out.insert((*key).to_owned(), Value::from(ids::engine_id(doc, &Value::String(text.to_owned()), key, Names::LayerOrPage)?.0));
        }
    }
    Ok(Value::Object(out))
}

/// The members an agent writes for each shared comment command, as `design_commands` lists them:
/// ids as `thread:…`, `comment:…`, `page:…` and `shape:…`, never a number.
pub(crate) fn comment_schema(command: &str) -> Option<Map<String, Value>> {
    let thread = json!({ "type": "string", "description": "A thread's id, `thread:…`, as comment.list reads it.", "required": true });
    let comment = json!({ "type": "string", "description": "A comment's id, `comment:…` (a thread's first comment or a reply), as comment.list reads it.", "required": true });
    let body = json!({ "type": "string", "required": true });
    let name = json!({ "type": "string", "description": "The author's display name." });
    let mentions = json!({ "type": "array", "x-khp-type": "kdm.CommentMentions", "description": "The people `body` mentions, in the order they appear: each one's `person` id (the host's), `name`, and the `@Name` it covers in `body` (`start`, `length`, in UTF-16 code units, inside the body, not overlapping)", "items": { "type": "object", "additionalProperties": false, "properties": {
        "person": { "type": "string", "required": true },
        "name": { "type": "string", "required": true },
        "start": { "type": "integer", "required": true },
        "length": { "type": "integer", "required": true },
    } } });
    let members: Vec<(&str, Value)> = match command {
        "comment.list" => vec![
            ("page", json!({ "type": "string", "description": "A page's id, `page:…`, or \"all\" for every page." })),
            ("frame", json!({ "type": "string", "description": "A top-level frame's id, `shape:…`: only the threads in it." })),
            ("filter", json!({ "type": "string", "enum": ["all", "open", "resolved", "mine", "unread"] })),
            ("resolved", json!({ "type": "boolean" })),
            ("sort", json!({ "type": "string", "enum": ["date", "page"] })),
            ("query", json!({ "type": "string", "description": "Only the threads whose comments hold these words." })),
            ("author", json!({ "type": "string", "description": "Who is asking, for `mine` and `unread`." })),
        ],
        "comment.add" => vec![
            (
                "anchor",
                json!({
                    "type": "object",
                    "required": true,
                    "additionalProperties": false,
                    "description": "Where the thread is: {page: \"page:…\", point: {x, y}} on a page, or {ids: [\"shape:…\"], point: {x, y}} on a layer, in px; on words of a text layer, {ids, quote}.",
                    "properties": {
                        "page": { "type": "string", "description": "A page's id, `page:…`." },
                        "ids": { "type": "array", "items": { "type": "string" }, "description": "The layer it is on, `[\"shape:…\"]`." },
                        "quote": { "type": "string", "description": "The words of the layer's text the thread is about." },
                        "point": {
                            "type": "object",
                            "additionalProperties": false,
                            "properties": { "x": { "type": "number", "unit": "px" }, "y": { "type": "number", "unit": "px" } }
                        }
                    }
                }),
            ),
            ("body", body),
            ("name", name),
            ("mentions", mentions),
        ],
        "comment.reply" => vec![("id", thread), ("body", body), ("name", name), ("mentions", mentions)],
        "comment.edit" => vec![("id", comment), ("body", body), ("name", name), ("mentions", mentions)],
        "comment.resolve" => vec![("id", thread), ("resolved", json!({ "type": "boolean", "description": "false reopens the thread." }))],
        "comment.react" => vec![("id", comment), ("emoji", json!({ "type": "string", "required": true })), ("on", json!({ "type": "boolean" }))],
        "comment.markRead" => {
            vec![
                ("id", json!({ "type": "string", "description": "A thread's id, `thread:…`; left out: every thread." })),
                ("read", json!({ "type": "boolean" })),
            ]
        }
        "comment.link" => vec![("id", thread)],
        "comment.people" => vec![("author", json!({ "type": "string", "description": "Who is asking." }))],
        _ => return None,
    };
    Some(members.into_iter().map(|(member, node)| (member.to_owned(), node)).collect())
}

/// A comment command's parameters: `id` a thread (`thread:<n>`), or a comment for `comment.edit`
/// and `comment.react` (`comment:<n>`, which names its thread too); an anchor's `page` and `ids` the page's and the
/// layers' ids.
fn comment_params(doc: &Document, command: &str, mut out: Map<String, Value>) -> Result<Value, String> {
    if let Some(schema) = comment_schema(command)
        && let Some(unknown) = out.keys().find(|key| !schema.contains_key(*key))
    {
        let takes = schema.keys().map(String::as_str).collect::<Vec<_>>().join(", ");
        return Err(format!("invalid-params: {command} takes no `{unknown}`: it takes {}", if takes.is_empty() { "nothing" } else { &takes }));
    }
    if command == "comment.list" {
        if let Some(page) = out.get("page").cloned().filter(|page| page != "all") {
            out.insert("page".into(), Value::from(ids::engine_id(doc, &page, "page", Names::Page)?.0));
        }
        if let Some(frame) = out.get("frame").cloned() {
            out.insert("frame".into(), Value::from(ids::engine_id(doc, &frame, "frame", Names::Layer)?.0));
        }
    }
    if let Some(id) = out.get("id").cloned() {
        if matches!(command, "comment.edit" | "comment.react") {
            let message = ids::comment_id(&id, "id")?;
            let (thread, first) =
                thread_of_message(doc, message).ok_or_else(|| format!("not-found: the design has no comment {id}; comment.list lists them"))?;
            out.insert("id".into(), Value::from(thread));
            if !first {
                out.insert("comment".into(), Value::from(message.to_string()));
            }
        } else {
            out.insert("id".into(), Value::from(ids::thread_id(&id, "id")?));
        }
    }
    if let Some(Value::Object(anchor)) = out.get_mut("anchor") {
        if let Some(page) = anchor.get("page").cloned() {
            anchor.insert("page".into(), Value::String(ids::engine_id(doc, &page, "anchor.page", Names::Page)?.0.to_string()));
        }
        if let Some(layers) = anchor.get("ids").cloned() {
            let list = ids::engine_ids(doc, &layers, "anchor.ids", Names::Layer)?;
            anchor.insert("ids".into(), Value::from(list.into_iter().map(|id| id.0.to_string()).collect::<Vec<_>>()));
        }
    }
    Ok(Value::Object(out))
}

/// The thread holding message `message`, and whether it is the thread's first message.
fn thread_of_message(doc: &Document, message: u64) -> Option<(u64, bool)> {
    doc.comments.iter().find_map(|thread| {
        let index = thread.messages().position(|m| m.id == message || (m.id == 0 && thread.id == message))?;
        Some((thread.id, index == 0))
    })
}

/// Answer members that hold a layer's or a page's engine number.
const ANSWERED: &[&str] = &["id", "ids", "parent", "page", "pageId", "objectId", "component", "node", "frame", "layers"];

/// The engine's answer to an agent's command, its layers and pages named by their ids. `before`
/// is the design before the call, for the ids of what the call deleted.
pub(crate) fn agent_answer(doc: &Document, before: Option<&Document>, command: &str, answer: Value) -> Value {
    if command.starts_with("comment.") {
        return comment_answer(doc, command, answer);
    }
    let mut answer = answer;
    if let Value::Object(members) = &mut answer {
        for key in ANSWERED {
            if let Some(value) = members.get_mut(*key) {
                type_numbers(doc, before, value);
            }
        }
    }
    answer
}

/// Every whole number in `value` (a number or a list of them) that is a layer or page of `doc` (or
/// of `before`), as its id.
fn type_numbers(doc: &Document, before: Option<&Document>, value: &mut Value) {
    match value {
        Value::Number(number) => {
            if let Some(n) = number.as_u64().map(NodeId)
                && let Some(known) = [Some(doc), before].into_iter().flatten().find(|d| d.contains(n))
            {
                *value = ids::typed_value(known, n);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| type_numbers(doc, before, item)),
        _ => {}
    }
}

/// A comment command's answer: threads `thread:<n>`, comments `comment:<n>`, an anchor's page and
/// layers by their ids; a new thread or reply answers `{id}`.
fn comment_answer(doc: &Document, command: &str, answer: Value) -> Value {
    match command {
        "comment.add" => {
            let id = answer.get("id").and_then(Value::as_u64).map(|n| Value::String(format!("{}{n}", ids::THREAD)));
            return id.map_or(answer, |id| serde_json::json!({ "id": id }));
        }
        "comment.reply" => {
            let id = answer.get("comment").and_then(|c| c.as_u64().or_else(|| c.as_str()?.parse().ok()));
            return id.map_or(answer, |n| serde_json::json!({ "id": format!("{}{n}", ids::COMMENT) }));
        }
        _ => {}
    }
    let mut answer = answer;
    if let Some(threads) = answer.get_mut("threads").and_then(Value::as_array_mut) {
        for thread in threads {
            comment_thread(doc, thread);
        }
    }
    answer
}

/// One thread as `comment.list` reads it, in the agent's ids.
fn comment_thread(doc: &Document, thread: &mut Value) {
    let Some(members) = thread.as_object_mut() else { return };
    let number = members.get("id").and_then(|id| id.as_u64().or_else(|| id.as_str()?.parse().ok()));
    if let Some(n) = number {
        members.insert("id".into(), Value::String(format!("{}{n}", ids::THREAD)));
    }
    if let Some(Value::Object(anchor)) = members.get_mut("anchor") {
        if let Some(page) = anchor.get("page").and_then(Value::as_str).and_then(|t| t.parse().ok()) {
            anchor.insert("page".into(), ids::typed_value(doc, NodeId(page)));
        }
        if let Some(Value::Array(layers)) = anchor.get_mut("ids") {
            for layer in layers.iter_mut() {
                if let Some(n) = layer.as_str().and_then(|t| t.parse().ok()) {
                    *layer = ids::typed_value(doc, NodeId(n));
                }
            }
        }
    }
    for key in ["page", "frame"] {
        if let Some(value) = members.get_mut(key) {
            type_numbers(doc, None, value);
        }
    }
    if let Some(Value::Array(comments)) = members.get_mut("comments") {
        for (index, comment) in comments.iter_mut().enumerate() {
            let own = comment.get("id").and_then(|id| id.as_str()).and_then(|t| t.parse::<u64>().ok());
            // The first message's id is the thread's when it has none of its own (a file's).
            let id = own.or(if index == 0 { number } else { None });
            if let (Some(id), Some(slot)) = (id, comment.get_mut("id")) {
                *slot = Value::String(format!("{}{id}", ids::COMMENT));
            }
        }
    }
}
