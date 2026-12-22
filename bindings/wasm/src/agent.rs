//! The binding's own commands for agents, beside the engine's catalog: `file.render`, the preview
//! KHP A39 asks for; `page.go` and `page.inspect`, which go to a page and list one without going
//! there; and the screening of `command.batch` steps, so a batch runs only
//! commands the kit offers (never the upstream app's live sessions, servers (team libraries on a
//! server among them) or plug-in directory, which the kit leaves out; libraries from files are read
//! through the lent files, `crate::libraries`).
//!
//! `file.render` is a function of the design and the call: its view is `target` (a page or a layer
//! by its id, `page:<n>` or `shape:<n>`, or an `area` of a page; or a check's target as the check
//! answers it, `{part, objectId}`), the first page without one,
//! never the current page, the selection or the view. It draws on the calling thread, never in
//! bands across threads, so the bytes do not depend on the host's thread count, with the fonts
//! built into the kit. It never changes the document.

use base64::Engine as _;
use kition_design_doc::{Document, NodeId};
use kition_design_geom::Rect;
use kition_design_render::{Options, View};
use kition_kit::KitCommand;
use serde_json::{Value, json};

use crate::DesignDocument;
use crate::face::ids::{self, Names, typed};

/// The preview command's id.
pub const RENDER: &str = "file.render";

/// The largest `scale` (device pixels per canvas unit) and `maxSize` (pixels on the longer side).
pub const MAX_SCALE: f64 = 2.0;
pub const MAX_SIZE: u32 = 4096;
/// `maxSize` when none is given.
pub const DEFAULT_SIZE: u32 = 2048;
/// What an empty page shows: one 1920 x 1080 view of its background at the canvas origin.
const EMPTY: (f64, f64) = (1920.0, 1080.0);

/// What `file.render` answers, as a `ValueSchemaSpec` (KHP A1), for hosts that carry output
/// schemas.
pub fn output() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "png": { "type": "string", "required": true, "description": "The picture as base64 PNG." },
            "mimeType": { "type": "string", "required": true },
            "width": { "type": "integer", "required": true },
            "height": { "type": "integer", "required": true },
            "scale": { "type": "number", "required": true, "description": "The scale drawn at, after the size budget." },
            "page": { "type": "string", "required": true, "description": "The page drawn, by its id (`page:<n>`)." },
            "pageName": { "type": "string", "required": true },
            "drew": { "type": "string", "required": true, "description": "What the view is: `page` (its content), `layer` (one layer where it is on its page) or `area` (an area of the page)." },
            "id": { "type": "json", "required": true, "description": "The layer drawn (a layer view), by its id; else null." },
            "area": { "type": "json", "required": true, "description": "The canvas area drawn, in page coordinates: {x, y, width, height} (what `target.area` takes)." },
        },
    })
}

/// The command that goes to a page (navigation: the current page moves), and the one that lists a
/// page's layers, or one layer's, without going there.
pub const GO: &str = "page.go";
pub const INSPECT: &str = "page.inspect";

/// The most layers [`INSPECT`] lists.
const MAX_LISTED: usize = 500;

/// Whether `id` is one of the binding's own commands.
pub fn owns(id: &str) -> bool {
    matches!(id, RENDER | GO | INSPECT)
}

/// The binding's commands, as the catalog lists them.
pub fn commands(open: bool) -> Vec<KitCommand> {
    let id = |what: &str| json!({ "id": { "type": "string", "required": true, "description": what } });
    vec![
        KitCommand {
            id: GO.to_owned(),
            title: "Go to page".to_owned(),
            description: "Makes a page the current one, as clicking it in the Pages list does; answers its id and name.".to_owned(),
            params: Some("{id (a page's id, page:<n>)} → {id, name}".to_owned()),
            schema: Some(id("The page to go to, by its id (`page:<n>`), as design_inspect lists it.")),
            output_schema: Some(json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "id": { "type": "string", "required": true },
                    "name": { "type": "string", "required": true },
                },
            })),
            mutates: false,
            enabled: open,
            ..KitCommand::default()
        },
        KitCommand {
            id: INSPECT.to_owned(),
            title: "List page layers".to_owned(),
            description: "Lists the layers of a page, or one layer and the layers in it, without going to that page: each with its id, name, kind and frame (node.set's `frame`), topmost first as the Layers panel shows them; without `id`, the page the call is on.".to_owned(),
            params: Some("{id? (a page's id, page:<n>, or a layer's, shape:<n>)} → {id, name, page, layers: [{id, name, kind, frame {x, y, width, height, rotation?, flipV?, shear?}, hidden?, children?, childCount?}], truncated}".to_owned()),
            schema: Some(json!({ "id": { "type": "string", "description": "A page's id (`page:<n>`): its layers; or a layer's id (`shape:<n>`): that layer and the layers in it." } })),
            output_schema: Some(json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "id": { "type": "string", "required": true, "description": "The page's id, or the layer's." },
                    "name": { "type": "string", "required": true },
                    "page": { "type": "string", "required": true, "description": "The id of the page listed, or of the layer's page." },
                    "layers": { "type": "array", "required": true, "items": { "type": "json" }, "description": "The page's top-level layers (a layer: itself), topmost first, each with its children." },
                    "truncated": { "type": "boolean", "required": true, "description": "Whether more layers than the 500 listed are there." },
                },
            })),
            mutates: false,
            enabled: open,
            ..KitCommand::default()
        },
        KitCommand {
        id: RENDER.to_owned(),
        title: "Render preview".to_owned(),
        description: "Draws a view of the design as a PNG preview, a function of the design and the call alone: a page or a layer by its id, or an area of a page, framed to it; without a target the first page. Never the current page, the selection or the view, and never a change.".to_owned(),
        menu: None,
        shortcut: None,
        params: Some(
            "{target? {id? (a page's id, page:<n>, or a layer's, shape:<n>), area? {x, y, width, height} (page coordinates, on the page `id` or `part` names), part? (a page's id), objectId? (a layer's id): a check's target as it is}, scale? (up to 2, default 1), maxSize? (pixels on the longer side, up to 4096, default 2048)} → {png (base64), mimeType, width, height, scale, page, pageName, drew, id, area}".to_owned(),
        ),
        schema: Some(json!({
            "target": {
                "type": "object",
                "additionalProperties": false,
                "description": "The view: a page or a layer by its `id`, or an `area` of a page (the page `id` or `part` names, else the first); a design_check diagnostic's `target` (`{part, objectId}`) as it is. Without one, the first page.",
                "properties": {
                    "id": { "type": "string", "description": "A page's id (`page:<n>`) or a layer's (`shape:<n>`), as design_inspect lists it." },
                    "area": { "type": "object", "additionalProperties": false, "description": "An area in page coordinates {x, y, width, height}.", "properties": {
                        "x": { "type": "number" }, "y": { "type": "number" }, "width": { "type": "number" }, "height": { "type": "number" }
                    } },
                    "part": { "type": "string", "description": "The page (`page:<n>`), as a design_check diagnostic's `target.part` gives it; the layer `objectId` names is on it." },
                    "objectId": { "type": "string", "description": "A layer (`shape:<n>`), as a design_check diagnostic's `target.objectId` gives it." },
                },
            },
            "scale": { "type": "number", "description": "Device pixels per canvas unit, above 0 and up to 2; default 1." },
            "maxSize": { "type": "integer", "description": "The most pixels on the longer side, 1 to 4096; default 2048. A larger view is drawn at a smaller scale." },
        })),
        // The answer's shape is in `params` and [`output`]: Kition's Kit Process Protocol schema has no
        // `output` member on a command yet, so the catalog carries none.
        output_schema: None,
        keywords: Vec::new(),
        mutates: false,
        enabled: open,
        ..KitCommand::default()
    },
    ]
}

/// Runs one of the binding's commands.
pub fn run(doc: &mut DesignDocument, command: &str, params: &Value) -> Result<Value, String> {
    match command {
        RENDER => render(doc, params),
        GO => go(doc, params),
        INSPECT => list(doc, params),
        other => Err(format!("unknown command {other}")),
    }
}

/// How deep `command.batch` steps may nest batches before [`screen_batch`] refuses them.
const MAX_BATCH_DEPTH: usize = 32;

/// Refuses a `command.batch` whose steps name commands the kit does not offer, in its nested
/// batches too (a step that is a `command.batch` runs its own steps).
pub fn screen_batch(params: &Value) -> Result<(), String> {
    screen_steps(params, "", 0)
}

fn screen_steps(params: &Value, at: &str, depth: usize) -> Result<(), String> {
    if depth > MAX_BATCH_DEPTH {
        return Err(format!("invalid-params: command.batch nests batches deeper than {MAX_BATCH_DEPTH} levels"));
    }
    let Some(steps) = params.get("commands").and_then(Value::as_array) else { return Ok(()) };
    for (index, step) in steps.iter().enumerate() {
        let Some(command) = step.get("command").and_then(Value::as_str) else { continue };
        let path = format!("{at}{index}");
        if !crate::commands::offered(command) {
            return Err(format!("invalid-params: step {path} of command.batch runs {command}, which this kit does not offer"));
        }
        if command == "command.batch"
            && let Some(inner) = step.get("params")
        {
            screen_steps(inner, &format!("{path}."), depth + 1)?;
        }
    }
    Ok(())
}

fn integer(params: &Value, key: &str) -> Result<Option<i64>, String> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .or_else(|| value.as_f64().filter(|v| v.fract() == 0.0 && v.abs() < 1e15).map(|v| v as i64))
            .map(Some)
            .ok_or_else(|| format!("invalid-params: `{key}` must be a whole number, not {value}")),
    }
}

/// The members a view (`target`) takes: `id` and `area`, and a check's target (`part`, `objectId`).
const VIEW_MEMBERS: [&str; 4] = ["id", "area", "part", "objectId"];

/// What to draw: a page's content, one layer where it is on its page, or an area of a page.
enum Subject {
    Page(NodeId),
    Layer(NodeId, NodeId),
    Area(NodeId, Rect),
}

/// An area of a page, `{x, y, width, height}` in page coordinates.
fn area(value: &Value) -> Result<Rect, String> {
    let side = |key: &str| value.get(key).and_then(Value::as_f64).filter(|v| v.is_finite() && v.abs() < crate::area::MAX_SIDE);
    match (side("x"), side("y"), side("width"), side("height")) {
        (Some(x), Some(y), Some(w), Some(h)) if w > 0.0 && h > 0.0 => Ok(Rect::new(x, y, x + w, y + h)),
        _ => Err(format!("invalid-params: target.area is {value}: an area is {{x, y, width, height}} in page coordinates, its sides above 0")),
    }
}

/// The page layer `id` is on.
fn page_of(doc: &Document, id: NodeId) -> Result<NodeId, String> {
    doc.page_of(id).filter(|page| doc.pages.contains(page)).ok_or_else(|| format!("not-found: layer {} is on no page", typed(doc, id)))
}

/// The view a call names (module docs): the first page without one.
fn subject(doc: &Document, params: &Value) -> Result<Subject, String> {
    let first = || doc.pages.first().copied().ok_or_else(|| "not-found: the design has no page".to_owned());
    let Some(target) = params.get("target").filter(|t| !t.is_null()) else { return Ok(Subject::Page(first()?)) };
    let Some(members) = target.as_object() else { return Err(format!("invalid-params: `target` must be an object, not {target}")) };
    if let Some(other) = members.keys().find(|key| !VIEW_MEMBERS.contains(&key.as_str())) {
        return Err(format!(
            "invalid-params: `target.{other}` is no view of a design: a view is `{{\"id\": \"page:…\"}}`, `{{\"id\": \"shape:…\"}}`, `{{\"id\": \"page:…\", \"area\": {{x, y, width, height}}}}` or a check's target, `{{\"part\": \"page:…\", \"objectId\": \"shape:…\"}}`"
        ));
    }
    if members.contains_key("id") && (members.contains_key("part") || members.contains_key("objectId")) {
        return Err("invalid-params: `target` names its view twice: give `id`, or a check's `part` and `objectId`, not both".to_owned());
    }
    let part = members.get("part").map(|part| ids::engine_id(doc, part, "target.part", Names::Page)).transpose()?;
    let object = members.get("objectId").map(|object| ids::engine_id(doc, object, "target.objectId", Names::Layer)).transpose()?;
    // A check's target names a layer by its `objectId` on the page its `part` names: the same view as
    // the layer's `id`, or the page's when it names a page alone.
    if let (Some(part), Some(layer)) = (part, object) {
        let on = page_of(doc, layer)?;
        if on != part {
            return Err(format!(
                "invalid-params: `target.objectId` {} is on page {}, not on `target.part` {}",
                typed(doc, layer),
                typed(doc, on),
                typed(doc, part)
            ));
        }
    }
    let named = match members.get("id") {
        Some(id) => Some(ids::engine_id(doc, id, "target.id", Names::LayerOrPage)?),
        None => object.or(part),
    };
    match (named, members.get("area")) {
        (Some(id), None) if doc.pages.contains(&id) => Ok(Subject::Page(id)),
        (Some(id), None) => Ok(Subject::Layer(id, page_of(doc, id)?)),
        (Some(id), Some(value)) if doc.pages.contains(&id) => Ok(Subject::Area(id, area(value)?)),
        (Some(id), Some(_)) => {
            Err(format!("invalid-params: `target.area` is on a page: give the page's id with it, not the layer {}", typed(doc, id)))
        }
        (None, Some(value)) => Ok(Subject::Area(first()?, area(value)?)),
        (None, None) => Err("invalid-params: `target` names no page, layer or area: `{\"id\": \"page:…\"}`".to_owned()),
    }
}

/// The page's content: its visible top-level layers as they paint (shadows and strokes included).
fn content(doc: &Document, page: NodeId) -> Option<Rect> {
    let finite = |r: &Rect| [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite() && v.abs() < crate::area::MAX_SIDE);
    doc.node(page)?
        .children
        .iter()
        .filter(|c| doc.node(**c).is_some_and(|n| n.visible))
        .filter_map(|c| doc.world_render_bounds(*c).or_else(|| doc.world_bounds(*c)))
        .filter(finite)
        .reduce(|a, b| a.union(b))
}

/// `file.render`: the view the call names, at its scale within its size budget. Pure: it reads the
/// design and the call alone, and draws on the calling thread (one band) with the fonts built into
/// the kit, so the same call answers the same bytes whatever the editor shows and however many
/// threads the host runs.
fn render(doc: &DesignDocument, params: &Value) -> Result<Value, String> {
    let ds = doc.ds()?;
    let d: &Document = &ds.doc;
    let scale = match params.get("scale") {
        None | Some(Value::Null) => 1.0,
        Some(value) => value
            .as_f64()
            .filter(|s| s.is_finite() && *s > 0.0 && *s <= MAX_SCALE)
            .ok_or_else(|| format!("invalid-params: `scale` must be above 0 and at most {MAX_SCALE}, not {value}"))?,
    };
    let max_size = match integer(params, "maxSize")? {
        None => DEFAULT_SIZE,
        Some(size) => u32::try_from(size)
            .ok()
            .filter(|s| (1..=MAX_SIZE).contains(s))
            .ok_or_else(|| format!("invalid-params: `maxSize` must be 1 to {MAX_SIZE}, not {size}"))?,
    };
    let (page, area, drew, object) = match subject(d, params)? {
        Subject::Page(page) => (page, content(d, page).unwrap_or_else(|| Rect::new(0.0, 0.0, EMPTY.0, EMPTY.1)), "page", None),
        Subject::Layer(id, page) => {
            let bounds = d
                .world_render_bounds(id)
                .or_else(|| d.world_bounds(id))
                .ok_or_else(|| format!("invalid-params: layer {} draws nothing", typed(d, id)))?;
            (page, bounds, "layer", Some(id))
        }
        Subject::Area(page, area) => (page, area, "area", None),
    };
    // Whole canvas units, so the picture lines up with the pixel grid.
    let area = Rect::new(area.x0.floor(), area.y0.floor(), area.x1.ceil().max(area.x0.floor() + 1.0), area.y1.ceil().max(area.y0.floor() + 1.0));
    let longest = area.width().max(area.height());
    let scale = scale.min(f64::from(max_size) / longest);
    let pixels = |side: f64| ((side * scale).round().clamp(1.0, f64::from(MAX_SIZE))) as u32;
    let (width, height) = (pixels(area.width()), pixels(area.height()));
    let view = View { origin: (area.x0, area.y0), scale, width, height };
    let options = Options::default();
    let mut pixmap = kition_design_render::render_view_single(d, page, &view, &options).ok_or_else(|| format!("cannot render {width} x {height}"))?;
    kition_design_render::to_srgb(&mut pixmap, d.color_profile);
    let png = kition_design_render::encode_png(&pixmap)?;
    let mut answer = json!({
        "png": base64::engine::general_purpose::STANDARD.encode(png),
        "mimeType": "image/png",
        "width": width,
        "height": height,
        "scale": scale,
        "page": typed(d, page),
        "pageName": d.node(page).map(|node| node.name.clone()).unwrap_or_default(),
        "drew": drew,
        "area": { "x": area.x0, "y": area.y0, "width": area.width(), "height": area.height() },
    });
    answer["id"] = object.map_or(Value::Null, |id| Value::String(typed(d, id)));
    Ok(answer)
}

/// The page `params.id` names (a page's id).
fn named_page(d: &Document, params: &Value) -> Result<NodeId, String> {
    let id = params
        .get("id")
        .filter(|v| !v.is_null())
        .ok_or_else(|| format!("invalid-params: give the page by its `id`, \"page:<n>\"; {}", ids::LISTED))?;
    ids::engine_id(d, id, "id", Names::Page)
}

/// `page.go`: makes the page current, as the Pages list does.
fn go(doc: &mut DesignDocument, params: &Value) -> Result<Value, String> {
    let page = named_page(&doc.ds()?.doc, params)?;
    doc.run_offered("page.select", json!({ "id": page.0 }))?;
    let d = &doc.ds()?.doc;
    let name = d.node(page).map(|node| node.name.clone()).unwrap_or_default();
    Ok(json!({ "id": typed(d, page), "name": name }))
}

/// One layer and the layers in it, topmost first, at most `left` in all.
fn layer_json(d: &Document, id: NodeId, left: &mut usize, cut: &mut bool) -> Option<Value> {
    let node = d.node(id)?;
    if *left == 0 {
        *cut = true;
        return None;
    }
    *left -= 1;
    let mut out = json!({ "id": typed(d, id), "name": node.name, "kind": node.kind.word() });
    if !node.is_page() {
        out["frame"] = crate::face::kept::frame_json(&crate::face::kept::read_frame(d, id), crate::face::kept::shear(d, id));
    }
    if !node.visible {
        out["hidden"] = json!(true);
    }
    if !node.children.is_empty() {
        let children = children_json(d, id, left, cut);
        if children.len() < node.children.len() {
            out["childCount"] = json!(node.children.len());
        }
        out["children"] = Value::Array(children);
    }
    Some(out)
}

/// The children of `parent`, topmost first (the Layers panel's order: the last child first; a
/// frame that stacks its first child on top lists them in paint order the same way).
fn children_json(d: &Document, parent: NodeId, left: &mut usize, cut: &mut bool) -> Vec<Value> {
    let Some(node) = d.node(parent) else { return Vec::new() };
    let painted: Vec<NodeId> = node.paint_order().collect();
    painted.iter().rev().filter_map(|child| layer_json(d, *child, left, cut)).collect()
}

/// `page.inspect`: a page's layers, or one layer's, without going there; without `id`, the current
/// page (the one a call's part goes to).
fn list(doc: &mut DesignDocument, params: &Value) -> Result<Value, String> {
    let d: &Document = &doc.ds()?.doc;
    let named = match params.get("id").filter(|v| !v.is_null()) {
        Some(id) => ids::engine_id(d, id, "id", Names::LayerOrPage)?,
        None => doc.ds()?.page,
    };
    let (mut left, mut cut) = (MAX_LISTED, false);
    if !d.pages.contains(&named) {
        let node = d.node(named).ok_or_else(|| format!("not-found: the design has no layer {}", typed(d, named)))?;
        let page = page_of(d, named)?;
        let listed = layer_json(d, named, &mut left, &mut cut).into_iter().collect::<Vec<_>>();
        return Ok(json!({ "id": typed(d, named), "name": node.name, "page": typed(d, page), "layers": listed, "truncated": cut }));
    }
    let name = d.node(named).map(|node| node.name.clone()).unwrap_or_default();
    let layers = children_json(d, named, &mut left, &mut cut);
    Ok(json!({ "id": typed(d, named), "name": name, "page": typed(d, named), "layers": layers, "truncated": cut }))
}
