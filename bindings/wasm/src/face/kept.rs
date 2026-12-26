//! The commands an agent runs, each the one way to do its thing (the agent interface standard,
//! kition-sdk `docs/standards/agent-interface.md`): what each takes from an agent, how it becomes
//! the engine's command, and what it answers. Every other command is the person's (`kit.json`
//! `agent.editorOnly`, which names the kept way for each).

use kition_design_doc::{Document, NodeId};
use kition_design_engine::{EngineError, Session};
use kition_design_geom::{Affine, Point};
use serde_json::{Map, Value, json};

use super::ids::{self, Names, typed};
use super::props::{self, Frame};
use crate::DesignDocument;

/// One kept command: its id, title, notation and one-sentence description (with the limits its
/// parameters put on each other, R13), and its parameters' schema.
pub(crate) struct Kept {
    pub id: &'static str,
    pub title: &'static str,
    pub notation: &'static str,
    pub description: &'static str,
    pub members: &'static [&'static str],
    pub required: &'static [&'static str],
    pub mutates: bool,
}

const LAYER_IDS: &str = "The layers, by their ids (`[\"shape:12\"]`), as design_inspect lists them.";

/// Every command an agent is offered, in the order `design_commands` lists them.
pub(crate) const KEPT: &[Kept] = &[
    Kept {
        id: "node.add",
        title: "Create layer",
        notation: "{kind: rectangle|ellipse|polygon|star|line|arrow|vector|text|frame|section|slice, parent (a page's or a frame's id), frame {x, y, width?, height?, rotation?, flipH?, flipV?} (px, in the parent's space; a text without width and height sizes itself), props? {node.set's members}} → {id}",
        description: "Creates one layer in `parent` at `frame`, with the look `props` gives (node.set's members: fills, strokes, stroke, corners, layout, text, d, …), on top of the parent's layers; answers its id. The one way to make a layer; a component, an instance and an image have their own commands.",
        members: &["kind", "parent", "frame", "props"],
        required: &["kind", "parent", "frame"],
        mutates: true,
    },
    Kept {
        id: "node.set",
        title: "Set layer values",
        notation: "{ids, props {name?, hidden?, locked?, opacity? (0-1), frame?, fills?, strokes?, stroke?, effects?, corners?, layout?, childLayout?, constraints?, kind?, props?, text?, d?}}",
        description: "Sets the layers' values, each member as design_query reads it in the layer's stored fields (`frame` as design_inspect lists it); a member left out stays. `frame` is for one layer: `{ids: [one id], props: {frame}}`. Text styles are text.style's.",
        members: &["ids", "props"],
        required: &["ids", "props"],
        mutates: true,
    },
    Kept {
        id: "text.style",
        title: "Style text",
        notation: "{id, start?, end? (Unicode characters from 0; left out: the whole text), fontFamily?, fontStyle?, fontSize?, lineHeight?, letterSpacing?, decoration?, decorationLook?, case?, fills?, link?, variations?}",
        description: "Styles a text layer's characters from `start` to `end` (counted in Unicode characters from 0, `end` excluded), or the whole text without them, in the mark names design_query reads in its `text`.",
        members: &[
            "id",
            "start",
            "end",
            "fontFamily",
            "fontStyle",
            "fontSize",
            "lineHeight",
            "letterSpacing",
            "decoration",
            "decorationLook",
            "case",
            "fills",
            "link",
            "variations",
        ],
        required: &["id"],
        mutates: true,
    },
    Kept {
        id: "node.transform",
        title: "Transform layers",
        notation: "{ids, dx?, dy? (px), rotate? (degrees, clockwise), scale? (a factor), flip?: horizontal|vertical}",
        description: "Moves, turns, scales or mirrors the layers by an amount, about the centre of the box around them all, in that order; a layer's own box is node.set's `frame`.",
        members: &["ids", "dx", "dy", "rotate", "scale", "flip"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "node.reparent",
        title: "Move layers into",
        notation: "{ids, parent (a page's or a frame's id), before? (a layer of parent: the layers go just under it; left out: on top)}",
        description: "Moves the layers into `parent`, another page's too, keeping where they are on the canvas; `before` names the layer of `parent` they go under, else they go on top.",
        members: &["ids", "parent", "before"],
        required: &["ids", "parent"],
        mutates: true,
    },
    Kept {
        id: "arrange.bringToFront",
        title: "Bring to front",
        notation: "{ids}",
        description: "Puts the layers on top of their siblings.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.bringForward",
        title: "Bring forward",
        notation: "{ids}",
        description: "Moves the layers one step up among their siblings.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.sendBackward",
        title: "Send backward",
        notation: "{ids}",
        description: "Moves the layers one step down among their siblings.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.sendToBack",
        title: "Send to back",
        notation: "{ids}",
        description: "Puts the layers under their siblings.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.group",
        title: "Group",
        notation: "{ids} → {id}",
        description: "Groups the layers (siblings, or layers of one page) where the topmost of them was; answers the group's id.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.ungroup",
        title: "Ungroup",
        notation: "{ids} → {ids}",
        description: "Takes the layers out of the groups (or frames) named and removes those; answers the ids of the layers that were in them.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.frame",
        title: "Frame layers",
        notation: "{ids} → {id}",
        description: "Wraps the layers in a new frame the size of the box around them; answers the frame's id.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "arrange.align",
        title: "Align",
        notation: "{ids, edge: left|center|right|top|middle|bottom}",
        description: "Lines the layers up on one edge or centre of the box around them; one layer lines up in its parent frame.",
        members: &["ids", "edge"],
        required: &["ids", "edge"],
        mutates: true,
    },
    Kept {
        id: "arrange.distribute",
        title: "Distribute",
        notation: "{ids, axis: horizontal|vertical, spacing? (px; left out: the space is shared evenly)}",
        description: "Spaces three or more layers out along one axis, evenly or `spacing` px apart.",
        members: &["ids", "axis", "spacing"],
        required: &["ids", "axis"],
        mutates: true,
    },
    Kept {
        id: "bool.combine",
        title: "Combine shapes",
        notation: "{ids, operation: union|subtract|intersect|exclude} → {id}",
        description: "Combines the layers into one live boolean group (the shapes stay editable inside it), or sets the operation of the boolean group named; answers the group's id.",
        members: &["ids", "operation"],
        required: &["ids", "operation"],
        mutates: true,
    },
    Kept {
        id: "edit.delete",
        title: "Delete",
        notation: "{ids}",
        description: "Deletes the layers and what is in them.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "edit.duplicate",
        title: "Duplicate",
        notation: "{ids, dx?, dy? (px; left out: 0, in place)} → {ids}",
        description: "Copies the layers next to the originals, moved by dx and dy; a main component's copy is an instance of it. Answers the copies' ids, in the order of `ids`.",
        members: &["ids", "dx", "dy"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "page.add",
        title: "Add page",
        notation: "{name?, before? (a page's id: the new page goes before it; left out: last)} → {id}",
        description: "Adds an empty page; answers its id.",
        members: &["name", "before"],
        required: &[],
        mutates: true,
    },
    Kept {
        id: "page.rename",
        title: "Rename page",
        notation: "{id, name}",
        description: "Renames the page `id` names; its layers and its id stay as they are.",
        members: &["id", "name"],
        required: &["id", "name"],
        mutates: true,
    },
    Kept {
        id: "page.move",
        title: "Move page",
        notation: "{id, before? (a page's id; left out: last)}",
        description: "Moves a page before another, or to the end.",
        members: &["id", "before"],
        required: &["id"],
        mutates: true,
    },
    Kept {
        id: "page.duplicate",
        title: "Duplicate page",
        notation: "{id} → {id}",
        description: "Copies a page and everything on it after the original; answers the copy's id.",
        members: &["id"],
        required: &["id"],
        mutates: true,
    },
    Kept {
        id: "page.delete",
        title: "Delete page",
        notation: "{id}",
        description: "Deletes a page and everything on it; the design keeps at least one page.",
        members: &["id"],
        required: &["id"],
        mutates: true,
    },
    Kept {
        id: "component.add",
        title: "Create component",
        notation: "{ids} → {id}",
        description: "Makes a frame or group a main component, or wraps several layers in a new one; answers the component's id.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "component.combineVariants",
        title: "Combine as variants",
        notation: "{ids (main components)} → {id}",
        description: "Puts main components in a new component set as its variants (`Property 1=…` from their names); answers the set's id.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "component.addProperty",
        title: "Add component property",
        notation: "{id (a main component or set), name, kind: boolean|text|instanceSwap|variant, default?, layer? (a layer inside it: bound to the property)}",
        description: "Adds a property to a main component or component set; a boolean property bound to `layer` shows or hides it, a text property sets its characters.",
        members: &["id", "name", "kind", "default", "layer"],
        required: &["id", "name", "kind"],
        mutates: true,
    },
    Kept {
        id: "instance.add",
        title: "Create instance",
        notation: "{component (a main component's or set's id), parent (a page's or a frame's id), frame {x, y}} → {id}",
        description: "Places an instance of a main component (a set: its default variant) in `parent` at `frame` {x, y}, at its component's size; answers its id. Its property values are node.set's `kind.props`.",
        members: &["component", "parent", "frame"],
        required: &["component", "parent", "frame"],
        mutates: true,
    },
    Kept {
        id: "instance.swap",
        title: "Swap instance",
        notation: "{ids (instances), component (a main component's or set's id)}",
        description: "Makes the instances instances of another main component, keeping what they override where it still applies.",
        members: &["ids", "component"],
        required: &["ids", "component"],
        mutates: true,
    },
    Kept {
        id: "component.detach",
        title: "Detach instance",
        notation: "{ids (instances)} → {ids}",
        description: "Turns the instances into plain frames; answers their ids.",
        members: &["ids"],
        required: &["ids"],
        mutates: true,
    },
    Kept {
        id: "style.add",
        title: "Create style",
        notation: "{kind: paint|text|effect|grid, name, from (a layer's id: its fills, text style, effects or grids)} → {id}",
        description: "Saves a layer's fills, text style, effects or layout grids as a style; answers the style's id (`S:<n>`).",
        members: &["kind", "name", "from"],
        required: &["kind", "name", "from"],
        mutates: true,
    },
    Kept {
        id: "style.apply",
        title: "Apply style",
        notation: "{ids, style (a style's id), target?: fill|stroke (paint styles; default fill)}",
        description: "Links the layers to a style: their values become the style's and follow it.",
        members: &["ids", "style", "target"],
        required: &["ids", "style"],
        mutates: true,
    },
    Kept {
        id: "image.place",
        title: "Place image",
        notation: "{path (a PNG, JPEG, GIF, WebP or BMP file of the workspace), parent (a page's or a frame's id), frame {x, y, width?, height?}, mode?: fill|fit|crop|tile} → {id}",
        description: "Places a picture from a workspace file as a new rectangle filled with it, at `frame`'s x and y, and at its own size unless `frame` gives a width and height; answers the layer's id.",
        members: &["path", "parent", "frame", "mode"],
        required: &["path", "parent", "frame"],
        mutates: true,
    },
    Kept {
        id: "edit.replace",
        title: "Replace text",
        notation: "{ids, text, replacement, matchCase? (default false), wholeWord? (default false)} → {count}",
        description: "Replaces every match of `text` in the text layers of `ids` (and in the layers inside them); answers how many it replaced.",
        members: &["ids", "text", "replacement", "matchCase", "wholeWord"],
        required: &["ids", "text", "replacement"],
        mutates: true,
    },
];

/// The kept command `id`, if it is one.
pub(crate) fn kept(id: &str) -> Option<&'static Kept> {
    KEPT.iter().find(|kept| kept.id == id)
}

/// The kept commands the engine has no command of its own for: the face runs them for everyone.
pub(crate) const OWN: &[&str] = &["node.transform", "arrange.frame", "arrange.align", "arrange.distribute", "bool.combine"];

fn object<'a>(command: &str, params: &'a Value) -> Result<&'a Map<String, Value>, String> {
    params.as_object().ok_or_else(|| format!("invalid-params: {command} takes an object"))
}

/// Refuses a member the command does not take and a required one left out, naming the notation.
fn members(kept: &Kept, given: &Map<String, Value>) -> Result<(), String> {
    if let Some(other) = given.keys().find(|key| !kept.members.contains(&key.as_str())) {
        return Err(format!("invalid-params: {} does not take `{other}`: it takes {}", kept.id, kept.notation));
    }
    if let Some(missing) = kept.required.iter().find(|key| given.get(**key).is_none_or(Value::is_null)) {
        return Err(format!("invalid-params: {} needs `{missing}`: {}", kept.id, kept.notation));
    }
    Ok(())
}

fn word<'a>(given: &'a Map<String, Value>, key: &str, words: &[&str], command: &str) -> Result<&'a str, String> {
    let value = &given[key];
    value
        .as_str()
        .filter(|w| words.contains(w))
        .ok_or_else(|| format!("invalid-params: {command}: `{key}` is {value}: it is one of {}", words.join(", ")))
}

fn optional_number(given: &Map<String, Value>, key: &str, command: &str) -> Result<Option<f64>, String> {
    match given.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            value.as_f64().filter(|v| v.is_finite()).map(Some).ok_or_else(|| format!("invalid-params: {command}: `{key}` is {value}: it is a number"))
        }
    }
}

fn numbers(list: &[NodeId]) -> Value {
    Value::from(list.iter().map(|id| id.0).collect::<Vec<_>>())
}

/// Runs engine command `command` for the agent, on the page its layers are on, the editor's state
/// put back afterwards.
fn engine(doc: &mut DesignDocument, command: &str, params: Value) -> Result<Value, String> {
    let named = params.clone();
    doc.bracketed(&named, |d| d.run_offered(command, params))
}

/// The layers an engine answer names (`id`, else `ids`).
fn answered(answer: &Value) -> Vec<NodeId> {
    match answer.get("id").and_then(Value::as_u64) {
        Some(id) => vec![NodeId(id)],
        None => {
            answer.get("ids").and_then(Value::as_array).map(|list| list.iter().filter_map(Value::as_u64).map(NodeId).collect()).unwrap_or_default()
        }
    }
}

/// `{id}` of the one layer or page an engine answer names, else of the one object the call made.
fn new_id(doc: &DesignDocument, before: &Document, answer: &Value) -> Result<Value, String> {
    let d = &doc.ds()?.doc;
    let made = answered(answer).into_iter().find(|id| d.contains(*id)).or_else(|| d.nodes().map(|n| n.id).find(|id| !before.contains(*id)));
    made.map(|id| json!({ "id": typed(d, id) })).ok_or_else(|| "internal: the command made nothing".to_owned())
}

fn ids_answer(doc: &DesignDocument, list: &[NodeId]) -> Result<Value, String> {
    let d = &doc.ds()?.doc;
    Ok(json!({ "ids": list.iter().filter(|id| d.contains(**id)).map(|id| typed(d, *id)).collect::<Vec<_>>() }))
}

/// Runs kept command `command` for an agent.
pub(crate) fn run(doc: &mut DesignDocument, command: &str, params: &Value) -> Result<Value, String> {
    let kept = kept(command).ok_or_else(|| format!("unknown-command: {command}"))?;
    let given = object(command, params)?;
    members(kept, given)?;
    let before = doc.ds()?.doc.clone();
    let d: &Document = &before;
    let layers = |key: &str| ids::engine_ids(d, &given[key], key, Names::Layer);
    match command {
        "node.add" => node_add(doc, d, given),
        "node.set" => node_set(doc, d, given),
        "text.style" => text_style(doc, d, given),
        "node.transform" => transform(doc, d, given),
        "node.reparent" => {
            let list = layers("ids")?;
            let parent = ids::engine_id(d, &given["parent"], "parent", Names::LayerOrPage)?;
            let mut params = json!({ "ids": numbers(&list), "parent": parent.0 });
            if let Some(before_id) = given.get("before").filter(|v| !v.is_null()) {
                let neighbour = ids::engine_id(d, before_id, "before", Names::Layer)?;
                let siblings: Vec<NodeId> =
                    d.node(parent).map(|p| p.children.iter().copied().filter(|c| !list.contains(c)).collect()).unwrap_or_default();
                let index = siblings.iter().position(|c| *c == neighbour).ok_or_else(|| {
                    format!(
                        "invalid-params: node.reparent: `before` is {}, which is not in {}: it is a layer of `parent`",
                        typed(d, neighbour),
                        typed(d, parent)
                    )
                })?;
                params["index"] = json!(index);
            }
            engine(doc, "node.reparent", params)?;
            Ok(json!({}))
        }
        "arrange.bringToFront" | "arrange.bringForward" | "arrange.sendBackward" | "arrange.sendToBack" | "edit.delete" | "component.detach" => {
            let list = layers("ids")?;
            let answer = engine(doc, command, json!({ "ids": numbers(&list) }))?;
            if command == "component.detach" { ids_answer(doc, &list) } else { Ok(answer).map(|_| json!({})) }
        }
        "arrange.group" | "component.add" | "component.combineVariants" => {
            let list = layers("ids")?;
            let answer = engine(doc, command, json!({ "ids": numbers(&list) }))?;
            new_id(doc, d, &answer)
        }
        "arrange.frame" => {
            let list = layers("ids")?;
            let answer = engine(doc, "object.frameSelection", json!({ "ids": numbers(&list) }))?;
            new_id(doc, d, &answer)
        }
        "arrange.ungroup" => {
            let list = layers("ids")?;
            let inside: Vec<NodeId> = list.iter().filter_map(|id| d.node(*id)).flat_map(|n| n.children.clone()).collect();
            engine(doc, "arrange.ungroup", json!({ "ids": numbers(&list) }))?;
            ids_answer(doc, &inside)
        }
        "arrange.align" => {
            let list = layers("ids")?;
            let edge = word(given, "edge", &["left", "center", "right", "top", "middle", "bottom"], command)?;
            let engine_command = match edge {
                "left" => "align.left",
                "center" => "align.hcenter",
                "right" => "align.right",
                "top" => "align.top",
                "middle" => "align.vcenter",
                _ => "align.bottom",
            };
            engine(doc, engine_command, json!({ "ids": numbers(&list) }))?;
            Ok(json!({}))
        }
        "arrange.distribute" => {
            let list = layers("ids")?;
            let axis = word(given, "axis", &["horizontal", "vertical"], command)?;
            let mut params = json!({ "ids": numbers(&list) });
            if let Some(spacing) = optional_number(given, "spacing", command)? {
                params["spacing"] = json!(spacing);
            }
            engine(doc, if axis == "horizontal" { "distribute.horizontal" } else { "distribute.vertical" }, params)?;
            Ok(json!({}))
        }
        "bool.combine" => {
            let list = layers("ids")?;
            let operation = word(given, "operation", &["union", "subtract", "intersect", "exclude"], command)?;
            let answer = engine(doc, &format!("bool.{operation}"), json!({ "ids": numbers(&list) }))?;
            new_id(doc, d, &answer).or_else(|_| Ok(json!({ "id": typed(&doc.ds()?.doc, list[0]) })))
        }
        "edit.duplicate" => {
            let list = layers("ids")?;
            let dx = optional_number(given, "dx", command)?.unwrap_or(0.0);
            let dy = optional_number(given, "dy", command)?.unwrap_or(0.0);
            let answer = engine(doc, "edit.duplicate", json!({ "ids": numbers(&list), "dx": dx, "dy": dy }))?;
            ids_answer(doc, &answered(&answer))
        }
        "page.add" => {
            let mut params = json!({});
            if let Some(name) = given.get("name").filter(|v| !v.is_null()) {
                params["name"] = name.clone();
            }
            let before_page = given.get("before").filter(|v| !v.is_null()).map(|v| ids::engine_id(d, v, "before", Names::Page)).transpose()?;
            let add = |doc: &mut DesignDocument| {
                let answer = engine(doc, "page.add", params)?;
                new_id(doc, d, &answer)
            };
            let Some(before_page) = before_page else { return add(doc) };
            as_one_step(doc, command, |doc| {
                let made = add(doc)?;
                let page = ids::engine_id(&doc.ds()?.doc, &made["id"], "id", Names::Page)?;
                let index = doc.ds()?.doc.pages.iter().filter(|p| **p != page).position(|p| *p == before_page).unwrap_or(0);
                engine(doc, "page.move", json!({ "id": page.0, "index": index }))?;
                Ok(made)
            })
        }
        "page.rename" | "page.delete" | "page.duplicate" => {
            let page = ids::engine_id(d, &given["id"], "id", Names::Page)?;
            let mut params = json!({ "id": page.0 });
            if let Some(name) = given.get("name") {
                params["name"] = name.clone();
            }
            let answer = engine(doc, command, params)?;
            if command == "page.duplicate" { new_id(doc, d, &answer) } else { Ok(json!({})) }
        }
        "page.move" => {
            let page = ids::engine_id(d, &given["id"], "id", Names::Page)?;
            let others: Vec<NodeId> = d.pages.iter().copied().filter(|p| *p != page).collect();
            let index = match given.get("before").filter(|v| !v.is_null()) {
                Some(v) => {
                    let before_page = ids::engine_id(d, v, "before", Names::Page)?;
                    others
                        .iter()
                        .position(|p| *p == before_page)
                        .ok_or_else(|| "invalid-params: page.move: `before` is the page itself".to_owned())?
                }
                None => others.len(),
            };
            engine(doc, "page.move", json!({ "id": page.0, "index": index }))?;
            Ok(json!({}))
        }
        "component.addProperty" => {
            let component = ids::engine_id(d, &given["id"], "id", Names::Layer)?;
            let mut params = json!({ "id": component.0, "name": given["name"], "kind": given["kind"] });
            word(given, "kind", &["boolean", "text", "instanceSwap", "variant"], command)?;
            if let Some(default) = given.get("default") {
                // An instance-swap property's default is a main component, named by its id.
                params["default"] = if given["kind"] == "instanceSwap" && !default.is_null() {
                    json!(ids::engine_id(d, default, "default", Names::Layer)?.0)
                } else {
                    default.clone()
                };
            }
            if let Some(layer) = given.get("layer").filter(|v| !v.is_null()) {
                params["layer"] = json!(ids::engine_id(d, layer, "layer", Names::Layer)?.0);
            }
            engine(doc, command, params)?;
            Ok(json!({}))
        }
        "instance.add" => {
            let component = ids::engine_id(d, &given["component"], "component", Names::Layer)?;
            let parent = ids::engine_id(d, &given["parent"], "parent", Names::LayerOrPage)?;
            let frame = props::frame_of(&given["frame"], "frame").map_err(|e| format!("invalid-params: instance.add: {e}"))?;
            if frame.width.is_some() || frame.height.is_some() || frame.rotation.is_some() || frame.flip_h.is_some() || frame.flip_v.is_some() {
                return Err(
                    "invalid-params: instance.add: `frame` is {x, y}: an instance takes its component's size; node.set's `frame` changes it after"
                        .to_owned(),
                );
            }
            let answer = engine(
                doc,
                "instance.add",
                json!({ "component": component.0, "parent": parent.0, "x": frame.x.unwrap_or(0.0), "y": frame.y.unwrap_or(0.0) }),
            )?;
            new_id(doc, d, &answer)
        }
        "instance.swap" => {
            let list = layers("ids")?;
            let component = ids::engine_id(d, &given["component"], "component", Names::Layer)?;
            engine(doc, command, json!({ "ids": numbers(&list), "component": component.0 }))?;
            Ok(json!({}))
        }
        "style.add" => {
            let from = ids::engine_id(d, &given["from"], "from", Names::Layer)?;
            word(given, "kind", &["paint", "text", "effect", "grid"], command)?;
            let answer = engine(doc, command, json!({ "kind": given["kind"], "name": given["name"], "from": from.0 }))?;
            Ok(json!({ "id": answer.get("id").cloned().unwrap_or(Value::Null) }))
        }
        "style.apply" => {
            let list = layers("ids")?;
            let style = given["style"]
                .as_str()
                .ok_or_else(|| format!("invalid-params: style.apply: `style` is {}: it is a style's id, as style.add answers it", given["style"]))?;
            if !d.styles.iter().any(|s| s.id == style) {
                return Err(format!("not-found: style.apply: the design has no style {style:?}; design_query lists `styles`"));
            }
            let mut params = json!({ "ids": numbers(&list), "style": style });
            if let Some(target) = given.get("target").filter(|v| !v.is_null()) {
                word(given, "target", &["fill", "stroke"], command)?;
                params["target"] = target.clone();
            }
            engine(doc, command, params)?;
            Ok(json!({}))
        }
        "image.place" => image_place(doc, d, given),
        "edit.replace" => {
            let list = layers("ids")?;
            let mut texts = Vec::new();
            for id in &list {
                texts.extend(d.subtree(*id).into_iter().filter(|n| d.node(*n).is_some_and(|node| node.kind.text().is_some())));
            }
            let mut params = json!({ "ids": numbers(&texts), "text": given["text"], "replacement": given["replacement"], "all": true });
            for key in ["matchCase", "wholeWord"] {
                if let Some(v) = given.get(key) {
                    params[key] = v.clone();
                }
            }
            let answer = engine(doc, command, params)?;
            Ok(json!({ "count": answer.get("replaced").cloned().unwrap_or(json!(0)) }))
        }
        other => Err(format!("unknown-command: {other}")),
    }
}

/// `node.add`: one layer of `kind` in `parent` at `frame`, with `props`.
fn node_add(doc: &mut DesignDocument, d: &Document, given: &Map<String, Value>) -> Result<Value, String> {
    let kinds = ["rectangle", "ellipse", "polygon", "star", "line", "arrow", "vector", "text", "frame", "section", "slice"];
    let kind = word(given, "kind", &kinds, "node.add")?;
    let parent = ids::engine_id(d, &given["parent"], "parent", Names::LayerOrPage)?;
    let frame = props::frame_of(&given["frame"], "frame").map_err(|e| format!("invalid-params: node.add: {e}"))?;
    if frame.x.is_none() || frame.y.is_none() {
        return Err("invalid-params: node.add: `frame` needs x and y: {x, y, width, height}".to_owned());
    }
    if kind != "text" && (frame.width.is_none() || frame.height.is_none()) {
        return Err(format!("invalid-params: node.add: a {kind} needs `frame.width` and `frame.height` (px); only a text sizes itself"));
    }
    let mut params = json!({ "kind": kind, "parent": parent.0, "x": frame.x, "y": frame.y, "select": false });
    if let Some(w) = frame.width {
        params["width"] = json!(w);
    }
    if let Some(h) = frame.height {
        params["height"] = json!(h);
    }
    let turned = frame.rotation.is_some() || frame.flip_h == Some(true) || frame.flip_v == Some(true);
    let mut look = given.get("props").and_then(Value::as_object).cloned().unwrap_or_default();
    if given.get("props").is_some_and(|p| !p.is_object() && !p.is_null()) {
        return Err(format!("invalid-params: node.add: `props` is {}: it is an object of node.set's members", given["props"]));
    }
    if look.contains_key("frame") {
        return Err("invalid-params: node.add: the box is node.add's own `frame`, not props.frame".to_owned());
    }
    if turned {
        look.insert("frame".into(), given["frame"].clone());
    }
    let command = shape_command(kind);
    if look.is_empty() {
        let answer = engine(doc, &command, params)?;
        return new_id(doc, d, &answer);
    }

    // Creating the layer and applying its properties are one agent edit. The person's
    // gesture, if any, has been set aside by execute_as. Cancel the entire edit on error
    // so undo cannot bring back a partially created layer.
    let label = kition_design_engine::find_command(&command).map_or("Create layer", |spec| spec.label);
    if !doc.begin_interaction(label)? {
        return Err("busy: node.add needs its own undo step".into());
    }
    let result = (|| {
        let answer = engine(doc, &command, params)?;
        let made = new_id(doc, d, &answer)?;
        let typed_id = &made["id"];
        let id = ids::engine_id(&doc.ds()?.doc, typed_id, "id", Names::Layer)?;
        set_one(doc, id, &look).map_err(|error| error.replace("node.set:", &format!("node.add (props, on the new layer {typed_id}):")))?;
        Ok(made)
    })();
    if result.is_ok() {
        doc.commit_interaction()?;
    } else {
        doc.cancel_interaction()?;
    }
    result
}

/// A place named by a neighbour (`before`) rests on the order of the siblings it goes among: where
/// "just under `before`" lands among them is what the agent saw. `params` has the engine's
/// numbers ([`super::hooks::engine_numbers`]).
pub(crate) fn neighbour_order(doc: &Document, command: &str, params: &Value) -> Option<kition_kit::RelativeOrder> {
    params.get("before").filter(|v| !v.is_null())?;
    let (parent, siblings): (Value, Vec<NodeId>) = match command {
        "page.move" | "page.add" => (json!("design"), doc.pages.clone()),
        "node.reparent" => {
            let parent = NodeId(params.get("parent")?.as_u64()?);
            (json!(parent.0), doc.node(parent)?.children.clone())
        }
        _ => return None,
    };
    Some(kition_kit::RelativeOrder { parent, field: "nodes".into(), objects: siblings.into_iter().map(|id| json!(id.0)).collect() })
}

/// The engine command `node.add` runs for a layer of `kind`: a shape's own command, so its undo
/// step is named for what it made ("Ellipse") as the person's is; `node.add` ("Create layer") for
/// the rest.
fn shape_command(kind: &str) -> String {
    match kind {
        "rectangle" | "ellipse" | "polygon" | "star" | "line" | "arrow" => format!("shape.{kind}"),
        _ => "node.add".to_owned(),
    }
}

/// `node.set` on each layer.
fn node_set(doc: &mut DesignDocument, d: &Document, given: &Map<String, Value>) -> Result<Value, String> {
    let list = ids::engine_ids(d, &given["ids"], "ids", Names::Layer)?;
    let look = given["props"]
        .as_object()
        .ok_or_else(|| format!("invalid-params: node.set: `props` is {}: it is an object of the members to set", given["props"]))?;
    if look.contains_key("frame") && list.len() > 1 {
        return Err("invalid-params: node.set: `frame` is for one layer: {ids: [one id], props: {frame}}; node.transform moves several".to_owned());
    }
    // Every layer's values are checked before any changes (R11).
    for id in &list {
        props::engine_set(d, *id, look)?;
    }
    as_one_step(doc, "node.set", |doc| list.into_iter().try_for_each(|id| set_one(doc, id, look)))?;
    Ok(json!({}))
}

/// Runs the engine commands of `run` as one undo step called as `command` is: whole, or none of them
/// when one is refused.
fn as_one_step<T>(doc: &mut DesignDocument, command: &str, run: impl FnOnce(&mut DesignDocument) -> Result<T, String>) -> Result<T, String> {
    let label =
        kition_design_engine::find_command(command).map(|spec| spec.label).or_else(|| kept(command).map(|kept| kept.title)).unwrap_or(command);
    // The engine groups its own session; the commands run on the document that holds it.
    let mut session = std::mem::replace(&mut doc.session, Session::empty());
    let result = session.grouped(label, |session| {
        std::mem::swap(session, &mut doc.session);
        let result = run(doc);
        std::mem::swap(session, &mut doc.session);
        result.map_err(EngineError::Other)
    });
    doc.session = session;
    result.map_err(crate::engine_error)
}

/// One layer's `node.set`: the engine's members, the text and the box together, then the box's place
/// again when the layer took another size than it was reckoned with.
fn set_one(doc: &mut DesignDocument, id: NodeId, look: &Map<String, Value>) -> Result<(), String> {
    let d = doc.ds()?.doc.clone();
    let set = props::engine_set(&d, id, look)?;
    let mut engine_props = set.props;
    if let Some(text) = set.text {
        engine_props.insert("characters".into(), Value::String(text));
    }
    if let Some(frame) = set.frame {
        let node = d.node(id).ok_or_else(|| format!("not-found: no layer {}", typed(&d, id)))?;
        let now = read_frame(&d, id);
        let flipped = now.flip_v.unwrap_or(false);
        let want_flip = frame.flip_v.unwrap_or(false) != frame.flip_h.unwrap_or(false);
        let flip_given = frame.flip_h.is_some() || frame.flip_v.is_some();
        if flip_given && want_flip != flipped {
            engine(doc, "object.flipV", json!({ "ids": [id.0] }))?;
        }
        // A size not given is not written: writing it would fix a text or a frame that sizes itself.
        engine_props.extend(frame.width.map(|w| ("width".to_owned(), json!(w))));
        engine_props.extend(frame.height.map(|h| ("height".to_owned(), json!(h))));
        // A flipH is a flipV turned half a turn (the engine keeps mirrors as flipV).
        let extra = if flip_given && frame.flip_h == Some(true) && frame.flip_v != Some(true) { 180.0 } else { 0.0 };
        let rotation = frame.rotation.map(|r| r + extra).or(if extra != 0.0 { Some(now.rotation.unwrap_or(0.0) + extra) } else { None });
        let rot = rotation.unwrap_or(now.rotation.unwrap_or(0.0));
        let x = frame.x.unwrap_or(now.x.unwrap_or(0.0));
        let y = frame.y.unwrap_or(now.y.unwrap_or(0.0));
        let mirrored = if flip_given { want_flip } else { flipped };
        let linear = Affine::rotate(rot.to_radians()) * if mirrored { Affine::FLIP_Y } else { Affine::IDENTITY };
        // Where the layer's own origin is when its unturned box of `w` by `h` is at `x`, `y`.
        let origin = |w: f64, h: f64| Point::new(x + w / 2.0, y + h / 2.0) - (linear * Point::new(w / 2.0, h / 2.0)).to_vec2();
        let reckoned = origin(frame.width.unwrap_or(node.width), frame.height.unwrap_or(node.height));
        if rotation.is_some() || flip_given {
            engine_props.insert("rotation".into(), json!(rot));
        }
        engine_props.insert("x".into(), json!(reckoned.x));
        engine_props.insert("y".into(), json!(reckoned.y));
        engine(doc, "node.set", json!({ "id": id.0, "props": engine_props }))?;
        // The side left out may have followed the one given (a text that wraps, a linked ratio): a
        // turned layer then goes by as much as that moves its origin.
        let d = &doc.ds()?.doc;
        let Some(got) = d.node(id) else { return Ok(()) };
        let by = origin(got.width, got.height) - reckoned;
        if by.hypot() > 1e-6 {
            let at = d.frame_relative(id).translation() + by;
            engine(doc, "node.set", json!({ "id": id.0, "props": { "x": at.x, "y": at.y } }))?;
        }
        return Ok(());
    }
    if engine_props.is_empty() {
        return Ok(());
    }
    engine(doc, "node.set", json!({ "id": id.0, "props": engine_props }))?;
    Ok(())
}

/// A layer's box as design_inspect lists it and node.set's `frame` writes it (decision D2): the
/// unturned box in the parent's space (its frame's; groups have none of their own), turned
/// clockwise about its centre by `rotation`, mirrored top to bottom about it by `flipV`; a
/// skewed layer's `shear` (degrees) is read only.
pub(crate) fn read_frame(doc: &Document, id: NodeId) -> Frame {
    let Some(node) = doc.node(id) else { return Frame::default() };
    let xf = doc.frame_relative(id);
    let [a, b, c, dd, e, f] = xf.as_coeffs();
    let (w, h) = (node.width, node.height);
    let centre = xf * Point::new(w / 2.0, h / 2.0);
    let rotation = kition_design_geom::rotation_degrees(xf);
    let flipped = a * dd - b * c < 0.0;
    let _ = (e, f);
    Frame {
        x: Some(round(centre.x - w / 2.0)),
        y: Some(round(centre.y - h / 2.0)),
        width: Some(round(w)),
        height: Some(round(h)),
        rotation: (rotation.abs() > 1e-9).then_some(round(rotation)),
        flip_h: None,
        flip_v: flipped.then_some(true),
    }
}

/// The shear of a layer's transform in degrees, when it has one (read only, D2).
pub(crate) fn shear(doc: &Document, id: NodeId) -> Option<f64> {
    let xf = doc.frame_relative(id);
    let [a, b, c, d, ..] = xf.as_coeffs();
    let angle = b.atan2(a);
    let (cos, sin) = (angle.cos(), angle.sin());
    // Undo the rotation: the column of y in the unturned box.
    let (c2, d2) = (cos * c + sin * d, -sin * c + cos * d);
    let skew = c2.atan2(d2.abs()).to_degrees();
    (skew.abs() > 1e-6).then_some(round(skew))
}

pub(crate) fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// A frame as JSON, the members it has.
pub(crate) fn frame_json(frame: &Frame, shear: Option<f64>) -> Value {
    let mut out = Map::new();
    for (key, value) in [("x", frame.x), ("y", frame.y), ("width", frame.width), ("height", frame.height), ("rotation", frame.rotation)] {
        if let Some(value) = value {
            out.insert(key.into(), json!(value));
        }
    }
    if frame.flip_v == Some(true) {
        out.insert("flipV".into(), json!(true));
    }
    if let Some(shear) = shear {
        out.insert("shear".into(), json!(shear));
    }
    Value::Object(out)
}

/// `text.style`: the stored mark names, turned into the engine's.
fn text_style(doc: &mut DesignDocument, d: &Document, given: &Map<String, Value>) -> Result<Value, String> {
    let id = ids::engine_id(d, &given["id"], "id", Names::Layer)?;
    let node = d.node(id).ok_or_else(|| "not-found: no such layer".to_owned())?;
    let Some(text) = node.kind.text() else {
        return Err(format!("invalid-params: text.style: {} is a {}, not a text layer", typed(d, id), node.kind.word()));
    };
    let length = text.char_count();
    let mut params = json!({ "id": id.0 });
    for key in ["start", "end"] {
        if let Some(value) = given.get(key) {
            let at = value.as_u64().filter(|n| *n as usize <= length).ok_or_else(|| {
                format!("invalid-params: text.style: `{key}` is {value}: it is a whole number from 0 to the text's {length} characters")
            })?;
            params[key] = json!(at);
        }
    }
    if let (Some(start), Some(end)) = (params.get("start").and_then(Value::as_u64), params.get("end").and_then(Value::as_u64))
        && start > end
    {
        return Err(format!("invalid-params: text.style: `start` ({start}) is after `end` ({end})"));
    }
    let marks = props::text_marks(given)?;
    if marks.is_empty() {
        return Err("invalid-params: text.style needs a style member: fontFamily, fontStyle, fontSize, lineHeight, letterSpacing, decoration, decorationLook, case, fills, link or variations".to_owned());
    }
    for (key, value) in marks {
        params[key] = value;
    }
    engine(doc, "text.style", params)?;
    Ok(json!({}))
}

/// `node.transform`: move, turn, scale, mirror, about the centre of the layers' box.
fn transform(doc: &mut DesignDocument, d: &Document, given: &Map<String, Value>) -> Result<Value, String> {
    let list = ids::engine_ids(d, &given["ids"], "ids", Names::Layer)?;
    let dx = optional_number(given, "dx", "node.transform")?;
    let dy = optional_number(given, "dy", "node.transform")?;
    let rotate = optional_number(given, "rotate", "node.transform")?;
    let scale = optional_number(given, "scale", "node.transform")?;
    if scale.is_some_and(|s| s <= 0.0) {
        return Err("invalid-params: node.transform: `scale` is a factor above 0 (2 doubles; mirror with `flip`)".to_owned());
    }
    let flip = match given.get("flip").filter(|v| !v.is_null()) {
        Some(_) => Some(word(given, "flip", &["horizontal", "vertical"], "node.transform")?),
        None => None,
    };
    if dx.is_none() && dy.is_none() && rotate.is_none() && scale.is_none() && flip.is_none() {
        return Err("invalid-params: node.transform needs dx, dy, rotate, scale or flip: {ids, dx?, dy?, rotate?, scale?, flip?}".to_owned());
    }
    let numbers = numbers(&list);
    let centre = |doc: &DesignDocument| -> Result<Point, String> {
        let d = &doc.ds()?.doc;
        let bounds = d.bounds_of(&list).ok_or_else(|| "invalid-params: node.transform: the layers have no box".to_owned())?;
        Ok(bounds.center())
    };
    let apply = |doc: &mut DesignDocument| -> Result<Value, String> {
        if dx.is_some() || dy.is_some() {
            engine(doc, "transform.move", json!({ "ids": numbers, "dx": dx.unwrap_or(0.0), "dy": dy.unwrap_or(0.0) }))?;
        }
        if let Some(degrees) = rotate {
            let c = centre(doc)?;
            engine(doc, "transform.rotate", json!({ "ids": numbers, "degrees": degrees, "cx": c.x, "cy": c.y }))?;
        }
        if let Some(factor) = scale {
            let c = centre(doc)?;
            engine(doc, "transform.scale", json!({ "ids": numbers, "factor": factor, "cx": c.x, "cy": c.y }))?;
        }
        if let Some(axis) = &flip {
            engine(doc, if *axis == "horizontal" { "object.flipH" } else { "object.flipV" }, json!({ "ids": numbers }))?;
        }
        Ok(json!({}))
    };
    let changes = [dx.is_some() || dy.is_some(), rotate.is_some(), scale.is_some(), flip.is_some()];
    // One of them is a step of its own, called as the engine calls it.
    if changes.into_iter().filter(|asked| *asked).count() == 1 { apply(doc) } else { as_one_step(doc, "node.transform", apply) }
}

/// `image.place`: a workspace picture as a new rectangle.
fn image_place(doc: &mut DesignDocument, d: &Document, given: &Map<String, Value>) -> Result<Value, String> {
    let parent = ids::engine_id(d, &given["parent"], "parent", Names::LayerOrPage)?;
    let frame = props::frame_of(&given["frame"], "frame").map_err(|e| format!("invalid-params: image.place: {e}"))?;
    if frame.rotation.is_some() || frame.flip_h.is_some() || frame.flip_v.is_some() {
        return Err("invalid-params: image.place: `frame` is {x, y, width?, height?}; node.set's `frame` turns it after".to_owned());
    }
    let path =
        given["path"].as_str().ok_or_else(|| format!("invalid-params: image.place: `path` is {}: it is a workspace file's path", given["path"]))?;
    let bytes = crate::files::read_lent(path)?;
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
    let mut params = json!({ "data": data, "name": name, "parent": parent.0, "x": frame.x.unwrap_or(0.0), "y": frame.y.unwrap_or(0.0) });
    for (key, value) in [("width", frame.width), ("height", frame.height)] {
        if let Some(value) = value {
            params[key] = json!(value);
        }
    }
    if let Some(mode) = given.get("mode").filter(|v| !v.is_null()) {
        word(given, "mode", &["fill", "fit", "crop", "tile"], "image.place")?;
        params["mode"] = mode.clone();
    }
    let answer = engine(doc, "image.place", params)?;
    new_id(doc, d, &answer)
}

/// The schema of one member of a kept command, as `design_commands` lists it.
fn member(command: &str, name: &str) -> Value {
    let ids = json!({ "type": "array", "items": { "type": "string" }, "description": LAYER_IDS });
    let layer_or_page = |what: &str| json!({ "type": "string", "description": what });
    match (command, name) {
        (_, "ids") => ids,
        ("node.add", "kind") => {
            json!({ "type": "string", "enum": ["rectangle", "ellipse", "polygon", "star", "line", "arrow", "vector", "text", "frame", "section", "slice"], "description": "What the layer is." })
        }
        (_, "parent") => {
            layer_or_page("Where the layer goes: a page's id (`page:<n>`) or a frame's, group's, section's or component's (`shape:<n>`).")
        }
        (_, "frame") => {
            json!({ "type": "object", "additionalProperties": false, "description": "The layer's box in px in the parent's space: the unturned box, turned clockwise about its centre by `rotation` (degrees), mirrored about it by flipH and flipV.",
            "properties": { "x": { "type": "number" }, "y": { "type": "number" }, "width": { "type": "number" }, "height": { "type": "number" }, "rotation": { "type": "number" }, "flipH": { "type": "boolean" }, "flipV": { "type": "boolean" } } })
        }
        ("node.set" | "node.add", "props") => props_schema(),
        ("text.style", "id") | ("component.addProperty", "id") => layer_or_page("The layer's id, `shape:<n>`."),
        (c, "id") if c.starts_with("page.") => layer_or_page("The page's id, `page:<n>`."),
        ("text.style", "start") | ("text.style", "end") => {
            json!({ "type": "integer", "description": "A place in the text, counted in Unicode characters from 0; `end` is not styled." })
        }
        ("text.style", "fills") => {
            json!({ "type": "array", "items": { "type": "object", "additionalProperties": true }, "description": "The characters' paints, as design_query reads a fill's `paint`." })
        }
        ("text.style", "lineHeight") | ("text.style", "letterSpacing") => {
            json!({ "type": "object", "additionalProperties": true, "description": "`{kind: \"auto\"}` (line height only), `{kind: \"pixels\", pixels}` or `{kind: \"ratio\", ratio}` (of the font size)." })
        }
        ("text.style", "decoration") => json!({ "type": "string", "enum": ["none", "underline", "strikethrough"] }),
        ("text.style", "case") => json!({ "type": "string", "enum": ["original", "upper", "lower", "title", "smallCaps"] }),
        ("text.style", "decorationLook") => {
            json!({ "type": "object", "additionalProperties": true, "description": "{style?: solid|dotted|wavy, thickness?, offset? (as lineHeight), skipInk?, color?}" })
        }
        ("text.style", "variations") => {
            json!({ "type": "object", "additionalProperties": true, "description": "Variable font axes by tag: {\"wght\": 550}." })
        }
        ("text.style", "fontSize") => json!({ "type": "number", "unit": "px" }),
        ("text.style", _) => json!({ "type": "string" }),
        ("node.transform", "flip") => json!({ "type": "string", "enum": ["horizontal", "vertical"] }),
        ("node.transform", "rotate") => json!({ "type": "number", "unit": "deg", "description": "Clockwise." }),
        ("node.transform", "scale") => json!({ "type": "number", "description": "A factor above 0." }),
        (_, "dx") | (_, "dy") | (_, "spacing") => json!({ "type": "number", "unit": "px" }),
        (_, "before") => layer_or_page("The neighbour the moved or new object goes before, by its id."),
        ("arrange.align", "edge") => json!({ "type": "string", "enum": ["left", "center", "right", "top", "middle", "bottom"] }),
        ("arrange.distribute", "axis") => json!({ "type": "string", "enum": ["horizontal", "vertical"] }),
        ("bool.combine", "operation") => json!({ "type": "string", "enum": ["union", "subtract", "intersect", "exclude"] }),
        (_, "component") => layer_or_page("A main component's or component set's id, `shape:<n>`."),
        ("component.addProperty", "kind") => json!({ "type": "string", "enum": ["boolean", "text", "instanceSwap", "variant"] }),
        ("component.addProperty", "default") => json!({ "type": "json", "description": "The property's default value." }),
        ("component.addProperty", "layer") => layer_or_page("A layer inside the component, bound to the property."),
        ("style.add", "kind") => json!({ "type": "string", "enum": ["paint", "text", "effect", "grid"] }),
        ("style.add", "from") => layer_or_page("The layer whose values the style takes, `shape:<n>`."),
        ("style.apply", "style") => layer_or_page("A style's id, as style.add answers it."),
        ("style.apply", "target") => json!({ "type": "string", "enum": ["fill", "stroke"] }),
        ("image.place", "path") => json!({ "type": "file", "description": "A picture file of the workspace." }),
        ("image.place", "mode") => json!({ "type": "string", "enum": ["fill", "fit", "crop", "tile"] }),
        (_, "matchCase") | (_, "wholeWord") => json!({ "type": "boolean" }),
        _ => json!({ "type": "string" }),
    }
}

/// `node.set`'s `props`, one row per member (R10).
fn props_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "description": "The layer's members, each as design_query reads it in the layer's stored fields; `frame` as design_inspect lists it. A member left out stays.",
        "properties": {
            "name": { "type": "string" },
            "hidden": { "type": "boolean" },
            "locked": { "type": "boolean" },
            "opacity": { "type": "number", "unit": "ratio", "description": "0 to 1." },
            "frame": { "type": "object", "additionalProperties": true, "description": "{x, y, width, height, rotation?, flipH?, flipV?} in px and degrees, in the parent's space; one layer only." },
            "fills": { "type": "array", "items": { "type": "object", "additionalProperties": true }, "description": "Paints, bottom first: {kind: \"solid\", color, opacity?, blend?, hidden?}, {kind: \"gradient\", shape: linear|radial|angular|diamond, stops: [{position (0-1), color}], from?, to?, width?}, {kind: \"image\", image, scaleMode?}, {kind: \"pattern\", source (a layer's id, `shape:…`), tile?, scale?, spacing?, align?}; [] for none." },
            "strokes": { "type": "array", "items": { "type": "object", "additionalProperties": true }, "description": "Paints of the stroke, as fills." },
            "stroke": { "type": "object", "additionalProperties": true, "description": "{weight (px), align: inside|center|outside, sides? {top, right, bottom, left}, capStart, capEnd: none|round|square|lineArrow|triangleArrow|reversedTriangle|circleFilled|diamondFilled, join: miter|bevel|round, miterLimit, dashes [px], widthProfile?, brush?}" },
            "effects": { "type": "array", "items": { "type": "object", "additionalProperties": true }, "description": "{kind: dropShadow|innerShadow, color, offset {x, y}, radius, spread, blend?, showBehind?}, {kind: layerBlur|backgroundBlur, radius}, …" },
            "corners": { "type": "json", "description": "{radii: {topLeft, topRight, bottomRight, bottomLeft}, smoothing?} in px, or one number for all four." },
            "layout": { "type": "json", "description": "Auto layout {mode: horizontal|vertical|grid, gap, crossGap, padding {top, right, bottom, left}, mainAlign: min|center|max|spaceBetween|spaceAround|spaceEvenly, crossAlign: min|center|max|baseline, contentAlign, wrap, gridColumns, gridRows, columnTracks, rowTracks, strokesIncluded, reverseZ}, or null for none." },
            "childLayout": { "type": "object", "additionalProperties": true, "description": "In an auto layout parent: {sizingH, sizingV: fixed|hug|fill, absolute, minWidth, maxWidth, minHeight, maxHeight, gridColumn, gridRow, gridColumnSpan, gridRowSpan, gridAlignH, gridAlignV}." },
            "constraints": { "type": "object", "additionalProperties": true, "description": "{horizontal: left|right|leftRight|center|scale, vertical: top|bottom|topBottom|center|scale}." },
            "kind": { "type": "object", "additionalProperties": true, "description": "The kind's own members: polygon {count}, star {count, innerRatio}, ellipse {start, sweep, inner}, text {align, verticalAlign, autoResize, paragraphSpacing, paragraphIndent, listSpacing, hangingPunctuation, hangingList, leadingTrim, maxLines, features}, section {contentsHidden}, component {description}." },
            "props": { "type": "object", "additionalProperties": true, "description": "{blend, clip, isMask, maskType, grids, exports, boolOp, constrainProportions, pluginData}." },
            "text": { "type": "string", "description": "A text layer's characters." },
            "d": { "type": "string", "description": "A vector's path as SVG path data, in its own box." },
        },
    })
}

/// The kept commands' catalogue entries: the engine's entry for an engine command, its
/// description, notation and schema replaced by the agent's; a new entry for the face's own.
pub(crate) fn catalogue(commands: &mut Vec<kition_kit::KitCommand>, open: bool) {
    for kept in KEPT {
        let schema: Map<String, Value> = kept
            .members
            .iter()
            .map(|name| {
                let mut node = member(kept.id, name);
                if kept.required.contains(name) {
                    node["required"] = json!(true);
                }
                ((*name).to_owned(), node)
            })
            .collect();
        let entry = match commands.iter_mut().find(|c| c.id == kept.id) {
            Some(entry) => entry,
            None => {
                commands.push(kition_kit::KitCommand {
                    id: kept.id.to_owned(),
                    title: kept.title.to_owned(),
                    enabled: open,
                    mutates: kept.mutates,
                    ..Default::default()
                });
                let last = commands.len() - 1;
                &mut commands[last]
            }
        };
        entry.description = kept.description.to_owned();
        entry.params = Some(kept.notation.to_owned());
        entry.schema = Some(Value::Object(schema));
        entry.output_schema = None;
        // What the code it runs reads besides its parameters and takes as its targets, as for
        // every command ([`crate::acts`]); the face's own commands are the binding's.
        entry.reads = crate::acts::reads_any(kept.id);
        entry.places = &[];
        entry.targets = crate::acts::targets_any(kept.id);
    }
}

/// The engine's command and parameters a kept command runs as, for the guard's premises
/// ([`crate::rests`]): `params` with its ids already the engine's numbers. A command that is no
/// kept command, or whose parameters the face would refuse, is asked about as it is.
pub(crate) fn plan(doc: &Document, command: &str, params: &Value) -> (String, Value) {
    let as_is = (command.to_owned(), params.clone());
    let Some(given) = params.as_object() else { return as_is };
    let ids = given.get("ids").cloned().unwrap_or(Value::Null);
    match command {
        // The engine's own form (the person's, `x`, `y`, `index`) is asked about as it is.
        "node.add" if given.contains_key("frame") => {
            let frame = given.get("frame").cloned().unwrap_or(Value::Null);
            let mut p = json!({ "kind": given.get("kind"), "parent": given.get("parent"), "x": frame["x"], "y": frame["y"], "select": false });
            for side in ["width", "height"] {
                if !frame[side].is_null() {
                    p[side] = frame[side].clone();
                }
            }
            (shape_command(given.get("kind").and_then(Value::as_str).unwrap_or("")), p)
        }
        "node.set" => {
            let first = ids.as_array().and_then(|l| l.first()).and_then(Value::as_u64).map(NodeId);
            let look = given.get("props").and_then(Value::as_object);
            match (first, look.map(|look| props::typed_sources(doc, look))) {
                (Some(id), Some(look)) => match props::engine_set(doc, id, &look) {
                    Ok(set) => {
                        let mut engine_props = set.props;
                        if let Some(text) = set.text {
                            engine_props.insert("characters".into(), Value::String(text));
                        }
                        if let Some(frame) = set.frame {
                            for (key, value) in
                                [("x", frame.x), ("y", frame.y), ("width", frame.width), ("height", frame.height), ("rotation", frame.rotation)]
                            {
                                if let Some(value) = value {
                                    engine_props.insert(key.into(), json!(value));
                                }
                            }
                        }
                        ("node.set".into(), json!({ "ids": ids, "props": engine_props }))
                    }
                    Err(_) => as_is,
                },
                _ => as_is,
            }
        }
        "node.transform" => {
            if given.get("rotate").is_some() {
                ("transform.rotate".into(), json!({ "ids": ids, "degrees": given["rotate"] }))
            } else if given.get("scale").is_some() {
                ("transform.scale".into(), json!({ "ids": ids, "factor": given["scale"] }))
            } else if given.get("flip").is_some() {
                (if given["flip"] == "vertical" { "object.flipV" } else { "object.flipH" }.into(), json!({ "ids": ids }))
            } else {
                (
                    "transform.move".into(),
                    json!({ "ids": ids, "dx": given.get("dx").cloned().unwrap_or(json!(0)), "dy": given.get("dy").cloned().unwrap_or(json!(0)) }),
                )
            }
        }
        // A place named by a neighbour is the index it names now, as the engine runs it: the
        // window the move lands in is held as the engine's own index is.
        "node.reparent" if given.contains_key("before") => {
            let mut p = json!({ "ids": ids, "parent": given.get("parent") });
            let moved: Vec<NodeId> = ids.as_array().into_iter().flatten().filter_map(Value::as_u64).map(NodeId).collect();
            if let (Some(parent), Some(before)) = (given.get("parent").and_then(Value::as_u64), given.get("before").and_then(Value::as_u64)) {
                let siblings = doc
                    .node(NodeId(parent))
                    .map(|n| n.children.iter().copied().filter(|c| !moved.contains(c)).collect::<Vec<_>>())
                    .unwrap_or_default();
                if let Some(index) = siblings.iter().position(|c| c.0 == before) {
                    p["index"] = json!(index);
                }
            }
            ("node.reparent".into(), p)
        }
        "page.move" if !given.contains_key("index") => {
            let page = given.get("id").and_then(Value::as_u64).map(NodeId);
            let others: Vec<NodeId> = doc.pages.iter().copied().filter(|p| Some(*p) != page).collect();
            let index = match given.get("before").and_then(Value::as_u64) {
                Some(before) => others.iter().position(|p| p.0 == before).unwrap_or(others.len()),
                None => others.len(),
            };
            ("page.move".into(), json!({ "id": given.get("id"), "index": index }))
        }
        "arrange.frame" => ("object.frameSelection".into(), json!({ "ids": ids })),
        "arrange.align" => {
            let edge = match given.get("edge").and_then(Value::as_str) {
                Some("center") => "hcenter",
                Some("middle") => "vcenter",
                Some(other) => other,
                None => "left",
            };
            (format!("align.{edge}"), json!({ "ids": ids }))
        }
        "arrange.distribute" => {
            let axis = if given.get("axis").and_then(Value::as_str) == Some("vertical") { "vertical" } else { "horizontal" };
            (format!("distribute.{axis}"), json!({ "ids": ids }))
        }
        "bool.combine" => (format!("bool.{}", given.get("operation").and_then(Value::as_str).unwrap_or("union")), json!({ "ids": ids })),
        "instance.add" if given.contains_key("frame") => {
            let frame = given.get("frame").cloned().unwrap_or(Value::Null);
            ("instance.add".into(), json!({ "component": given.get("component"), "parent": given.get("parent"), "x": frame["x"], "y": frame["y"] }))
        }
        "image.place" if given.contains_key("frame") => {
            let frame = given.get("frame").cloned().unwrap_or(Value::Null);
            ("image.place".into(), json!({ "parent": given.get("parent"), "x": frame["x"], "y": frame["y"] }))
        }
        _ => as_is,
    }
}

#[cfg(test)]
mod tests {
    use kition_kit::KitDocument;

    use super::*;

    /// When a later part of a command is refused, the parts before it are taken back: the design, its KDM
    /// state and both histories are as before the command (regressions/issue-agent-one-step).
    #[test]
    fn a_command_with_a_refused_part_changes_nothing() {
        let mut doc = DesignDocument::create("Design.kdesign", 400, 300).unwrap();
        doc.execute("shape.rectangle", json!({ "x": 40, "y": 40, "width": 120, "height": 80 })).unwrap();
        let id = doc.ds().unwrap().selection[0];
        doc.execute("transform.move", json!({ "ids": [id], "dx": 5, "dy": 0 })).unwrap();
        assert!(doc.undo().unwrap().0);
        let held = |doc: &mut DesignDocument| {
            let history = doc.query("history", &json!({})).unwrap();
            (doc.version().unwrap(), doc.state_json().unwrap(), history, doc.can_redo())
        };
        let before = held(&mut doc);
        let refused: Result<Value, String> = as_one_step(&mut doc, "node.transform", |doc| {
            engine(doc, "transform.move", json!({ "ids": [id], "dx": 30, "dy": 0 }))?;
            assert_eq!(doc.ds()?.doc.world_bounds(id).map(|bounds| bounds.x0), Some(70.0), "the first part ran");
            engine(doc, "transform.rotate", json!({ "ids": [id] }))
        });
        assert!(refused.is_err());
        assert_eq!(doc.ds().unwrap().doc.world_bounds(id).map(|bounds| bounds.x0), Some(40.0));
        assert_eq!(held(&mut doc), before);
        assert!(doc.redo().unwrap().0, "what was undone before can still be redone");
        assert_eq!(doc.ds().unwrap().doc.world_bounds(id).map(|bounds| bounds.x0), Some(45.0));
    }
}
