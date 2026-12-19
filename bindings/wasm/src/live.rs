//! Durable identities and canvas geometry for the host's ordered editing session.
use std::collections::BTreeSet;

use kition_design_doc::{Document, NodeId};
use kition_design_engine::params::id_of;
use kition_design_geom::{Point, Rect};
use kition_kit::KitDocument;
use kition_kit::kdm::ObjectId;
use kition_kit::tools::{KitTools, PointerAction, ToolMods, ToolPointer};
use serde::Serialize;
use serde_json::{Value, json};

use crate::DesignDocument;

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Scope<'a> {
    Page { page: &'a str },
    Object { page: &'a str, id: &'a str },
}

fn scope(value: Scope<'_>) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "*".to_owned())
}

/// Whether a command changes only the characters of text layers. Like typing (`text.edit.*`), it
/// takes no lease: the characters merge in the layer's `text` field, where the bridge writes the
/// least edit from the old characters to the new. A command that also changes another property
/// (or renames layers through find and replace) leases the layer as any edit does.
fn characters_only(command: &str, params: &Value) -> bool {
    match command {
        "text.set" => true,
        "node.set" => {
            let props = params.get("props").filter(|p| p.is_object()).unwrap_or(params);
            let keys: Vec<&str> = props.as_object().map(|m| m.keys().map(String::as_str).collect()).unwrap_or_default();
            keys.iter().any(|k| matches!(*k, "characters" | "text")) && keys.iter().all(|k| matches!(*k, "characters" | "text" | "id" | "ids"))
        }
        "edit.replace" => params["layerNames"].as_bool() != Some(true),
        _ => false,
    }
}

struct Scopes<'a> {
    kit: &'a DesignDocument,
    doc: &'a Document,
    scopes: BTreeSet<String>,
    /// The trial run writes what no scope names: the edit cannot be leased and is refused.
    unplanned: bool,
}

/// Whether the library store's own children were removed or reordered (adding one is independent).
fn store_order_changed(before: &Document, after: &Document) -> bool {
    let children = |doc: &Document| doc.library_store().and_then(|s| doc.node(s)).map(|n| n.children.clone()).unwrap_or_default();
    let (old, new) = (children(before), children(after));
    let kept: Vec<_> = new.iter().copied().filter(|c| old.contains(c)).collect();
    kept != old
}

impl Scopes<'_> {
    fn object(&self, id: NodeId) -> Option<&str> {
        self.kit.session.kdm()?.ids().node_object(id).map(ObjectId::as_str)
    }

    // A container is also a page-shaped conflict domain. Distinct children hold distinct
    // memberships, so siblings never exclude each other. A grant survives new descendants.
    fn memberships(&mut self, id: NodeId, member: &str) {
        for ancestor in self.doc.ancestors(id) {
            if let Some(parent) = self.object(ancestor) {
                let page = format!("tree:{parent}");
                self.scopes.insert(scope(Scope::Object { page: &page, id: member }));
            }
        }
    }

    fn tree(&mut self, id: NodeId) {
        let Some(page) = self.doc.page_of(id).and_then(|id| self.object(id)).map(str::to_owned) else { return };
        let Some(object) = self.object(id).map(str::to_owned) else { return };
        self.memberships(id, &object);
        if self.doc.node(id).is_some_and(|n| n.kind.is_container()) {
            self.scopes.insert(scope(Scope::Page { page: &format!("tree:{object}") }));
        }
        if self.doc.pages.contains(&id) {
            self.scopes.insert(scope(Scope::Page { page: &page }));
        }
        for child in self.doc.subtree(id) {
            if let Some(object) = self.object(child) {
                let lease = scope(Scope::Object { page: &page, id: object });
                self.scopes.insert(lease);
            }
        }
    }

    fn order(&mut self, container: Option<NodeId>) {
        let page = container.and_then(|id| self.doc.page_of(id)).and_then(|id| self.object(id)).unwrap_or("design");
        let id = format!("order:{}", container.and_then(|id| self.object(id)).unwrap_or("design"));
        self.scopes.insert(scope(Scope::Object { page, id: &id }));
        if let Some(container) = container {
            self.memberships(container, &id);
            if let Some(parent) = self.object(container) {
                let page = format!("tree:{parent}");
                self.scopes.insert(scope(Scope::Object { page: &page, id: &id }));
            }
        }
    }

    fn targets(&self, params: &Value) -> Vec<NodeId> {
        if let Some(ids) = params["ids"].as_array() {
            return ids.iter().filter_map(id_of).collect();
        }
        if let Some(id) = id_of(&params["id"]) {
            return vec![id];
        }
        self.kit.session.selection()
    }

    fn command(&mut self, command: &str, params: &Value) -> Result<(), String> {
        if command.starts_with("text.edit.") || matches!(command, "edit.undo" | "edit.redo") || characters_only(command, params) {
            return Ok(());
        }
        let structural = matches!(
            command,
            "edit.delete"
                | "edit.cut"
                | "arrange.group"
                | "arrange.ungroup"
                | "arrange.reorder"
                | "arrange.bringForward"
                | "arrange.bringToFront"
                | "arrange.sendBackward"
                | "arrange.sendToBack"
                | "object.reparent"
        );
        if structural {
            for id in self.targets(params) {
                self.tree(id);
                self.order(self.doc.node(id).and_then(|n| n.parent));
            }
        }
        if matches!(command, "page.add" | "page.delete" | "page.move" | "page.duplicate") {
            self.order(None);
            if matches!(command, "page.delete" | "page.move") {
                self.tree(id_of(&params["id"]).unwrap_or(self.kit.ds()?.page));
            }
        }
        if command == "vector.edit.begin" {
            for id in self.targets(params) {
                self.tree(id);
            }
            return Ok(());
        }
        if !kition_design_engine::find_command(command).is_some_and(|s| crate::commands::mutates(&self.kit.session, s)) && command != "command.batch"
        {
            return Ok(());
        }
        // The planning copy uses the same selection, clipboard and command handlers. Its scene
        // diff includes implicit targets, reparenting and multi-step commands.
        let mut planned = crate::rests::scratch(self.kit)?;
        planned.execute(command, params.clone())?;
        self.changes(&planned.ds()?.doc);
        Ok(())
    }

    fn changes(&mut self, after: &Document) {
        if self.doc.pages != after.pages {
            self.order(None);
        }
        for id in after.changed_ids(self.doc, usize::MAX).unwrap_or_default() {
            match (self.doc.node(id), after.node(id)) {
                (Some(old), Some(new)) => {
                    if old.parent != new.parent {
                        self.order(old.parent);
                        self.order(new.parent);
                        self.tree(id);
                    }
                    if old.children == new.children {
                        if old != new {
                            self.tree(id);
                        }
                    } else {
                        // Adding a fresh shape is independent of other shapes. Moving or deleting
                        // existing children and adding a frame changes the container's order.
                        let old_order: Vec<_> = new.children.iter().copied().filter(|c| self.doc.contains(*c)).collect();
                        if old_order != old.children
                            || new.children.iter().any(|c| !self.doc.contains(*c) && after.node(*c).is_some_and(|n| n.kind.is_container()))
                        {
                            self.order(Some(id));
                        }
                        let mut fields = old.clone();
                        fields.children.clone_from(&new.children);
                        if fields != *new {
                            self.tree(id);
                        }
                    }
                }
                (Some(old), None) => {
                    self.tree(id);
                    self.order(old.parent);
                }
                _ => {}
            }
        }
        self.planned(after);
        if let Some(kdm) = self.kit.session.kdm() {
            let ids = kdm.ids();
            for thread in &self.doc.comments {
                if after.comments.iter().find(|c| c.id == thread.id) != Some(thread)
                    && let Some(t) = ids.threads.get(&thread.id)
                {
                    let page = self.object(thread.page).unwrap_or("design");
                    self.scopes.insert(scope(Scope::Object { page, id: t.object.as_str() }));
                }
            }
            for style in &self.doc.styles {
                if after.styles.iter().find(|s| s.id == style.id) != Some(style)
                    && let Some(id) = ids.styles.get(&style.id)
                {
                    self.scopes.insert(scope(Scope::Object { page: "design", id: id.as_str() }));
                }
            }
            for var in &self.doc.variables.variables {
                if after.variables.variables.iter().find(|v| v.id == var.id) != Some(var)
                    && let Some(id) = ids.variables.get(&var.id)
                {
                    self.scopes.insert(scope(Scope::Object { page: "design", id: id.as_str() }));
                }
            }
        }
    }

    /// The scopes of everything else the command's transaction would write (G9): what the KDM state
    /// would record from `after` ([`kition_design_kdm::DesignSession::planned_writes`]). Layers,
    /// their paints and effects, and comment threads take the scopes above (their page, their
    /// containers); every other existing object takes `object("design", id)` (styles, variables,
    /// variable collections and their modes, images, library links and library copies, and the
    /// library store's layers), and every document setting the command sets or deletes takes
    /// `object("design", "settings/<key>")`. A command whose transaction writes an existing object
    /// none of these name has no plan: [`Scopes::unplanned`] is set and the edit is refused.
    fn planned(&mut self, after: &Document) {
        let Some(kdm) = self.kit.session.kdm() else { return };
        let planned = match kdm.planned_writes(after) {
            Ok(planned) => planned,
            Err(_) => {
                self.unplanned = true;
                return;
            }
        };
        let ids = kdm.ids();
        for key in &planned.settings {
            self.scopes.insert(scope(Scope::Object { page: "design", id: &format!("settings/{key}") }));
        }
        let before = self.scopes.len();
        let mut unnamed = false;
        for (object, ty) in &planned.objects {
            match ty.as_str() {
                "Design" | "CommentThread" | "Comment" => {}
                "Node" | "Paint" | "Effect" => {
                    let layer = if ty == "Node" { ids.node_of(object) } else { ids.item_owner.get(object).copied() };
                    match layer {
                        Some(layer) if ids.store.contains(&layer) => {
                            if let Some(id) = ids.node_object(layer) {
                                self.scopes.insert(scope(Scope::Object { page: "design", id: id.as_str() }));
                            }
                        }
                        Some(_) => {}
                        None => unnamed = true,
                    }
                }
                _ => {
                    self.scopes.insert(scope(Scope::Object { page: "design", id: object.as_str() }));
                }
            }
        }
        if store_order_changed(self.doc, after) {
            self.scopes.insert(scope(Scope::Object { page: "design", id: "order:libraryStore" }));
        }
        if unnamed && self.scopes.len() == before {
            self.unplanned = true;
        }
    }

    fn pointer(&mut self, value: &Value) -> Result<(), String> {
        let event: ToolPointer = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        let mut scratch = crate::rests::scratch(self.kit)?;
        scratch.pointer(&event)?;
        let next = scratch.ds()?;
        if matches!(event.action, PointerAction::Drag | PointerAction::Up) {
            self.changes(&next.doc);
            return Ok(());
        }
        if next.text_edit.is_some() {
            return Ok(());
        }
        if event.action == PointerAction::DoubleClick {
            if let Some(edit) = &next.vector_edit {
                self.tree(edit.id);
            }
        } else if matches!(self.kit.tool().as_str(), "frame" | "section") {
            let hit = crate::lists::hit_test(self.kit, value)?;
            self.order(Some(id_of(&hit["frame"]).unwrap_or(next.page)));
        } else if next.interaction.is_some() || next.vector_edit.is_some() || scratch.session.tool.busy() {
            for id in &next.selection {
                self.tree(*id);
            }
        }
        Ok(())
    }
}

impl DesignDocument {
    pub fn collaboration_scopes(&self, request: &Value) -> Result<Vec<String>, String> {
        let mut out = Scopes { kit: self, doc: &self.ds()?.doc, scopes: BTreeSet::new(), unplanned: false };
        if let Some(command) = request["command"].as_str() {
            out.command(command, &request["params"])?;
        } else if let Some(key) = request["key"].as_str() {
            let mut scratch = crate::rests::scratch(self)?;
            let mods: ToolMods = serde_json::from_str(request["mods"].as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
            scratch.key(key, mods, self.zoom)?;
            let next = scratch.ds()?;
            if let Some(edit) = &next.vector_edit {
                out.tree(edit.id);
            }
            out.changes(&next.doc);
        } else if let Some(pointer) = request.get("pointer") {
            out.pointer(pointer)?;
        } else {
            for id in out.targets(request) {
                out.tree(id);
            }
        }
        if out.unplanned {
            return Err("unplanned: the edit writes what no lease names, so it cannot be coordinated".to_owned());
        }
        Ok(out.scopes.into_iter().collect())
    }

    pub fn collaboration_presence(&self) -> Value {
        let (Ok(ds), Some(kdm)) = (self.ds(), self.session.kdm()) else { return json!({"selection":[]}) };
        let ids = kdm.ids();
        let selection: Vec<_> = ds.selection.iter().filter_map(|id| ids.node_object(*id).map(ObjectId::as_str)).collect();
        let mut presence = json!({ "selection": selection });
        if let Some(edit) = &ds.text_edit
            && let Some(id) = ids.node_object(edit.id)
        {
            let position = |offset| json!({ "object": id.as_str(), "field": "text", "offset": offset });
            presence["caret"] = position(edit.caret);
            if edit.anchor != edit.caret {
                presence["textRange"] = json!({"anchor":position(edit.anchor), "focus":position(edit.caret)});
            }
        }
        presence
    }

    pub fn collaboration_places(&self, target: &Value) -> Vec<Value> {
        let (Ok(ds), Some(kdm)) = (self.ds(), self.session.kdm()) else { return vec![] };
        let ids = kdm.ids();
        let end = target.get("focus").unwrap_or(target);
        let Some(raw) = target.as_str().or_else(|| end["object"].as_str()) else { return vec![] };
        let scope: Option<Value> = raw.starts_with('{').then(|| serde_json::from_str(raw).ok()).flatten();
        if scope.as_ref().is_some_and(|s| s["page"].as_str().is_some_and(|p| p.starts_with("tree:"))) {
            return vec![];
        }
        let key = scope.as_ref().and_then(|v| v["id"].as_str().or_else(|| v["page"].as_str())).unwrap_or(raw);
        let key = key.strip_prefix("order:").unwrap_or(key);
        let object = ObjectId::from_string(key);
        let area = self.area();
        if key == "design" || ids.node_of(&object) == Some(ds.page) {
            return vec![json!({"x":0,"y":0,"width":area.width,"height":area.height})];
        }
        let Some(id) = ids.node_of(&object).or_else(|| ids.item_owner.get(&object).copied()) else {
            for thread in &ds.doc.comments {
                if thread.page == ds.page && ids.threads.get(&thread.id).is_some_and(|t| t.object == object || t.messages.contains(&object)) {
                    let (x, y) = thread.position(&ds.doc);
                    return vec![area.rect_json(Rect::new(x - 6., y - 6., x + 6., y + 6.))];
                }
            }
            return vec![];
        };
        if ds.doc.page_of(id) != Some(ds.page) {
            return vec![];
        }
        if target.is_string() {
            return ds.doc.world_bounds(id).map(|b| area.rect_json(b)).into_iter().collect();
        }
        let Some(node) = ds.doc.node(id) else { return vec![] };
        let Some((layout, dy)) = kition_design_text::layout_node(node) else { return vec![] };
        let offset = |v: &Value| v["offset"].as_u64().and_then(|n| usize::try_from(n).ok());
        let Some(focus) = offset(end) else { return vec![] };
        let world = ds.doc.world_transform(id);
        let at = |x, y| {
            let p = layout.warp_point(x, y);
            world * Point::new(p.x, p.y + dy)
        };
        let rect = |r: Rect| {
            let bounds = Rect::from_points(at(r.x0, r.y0), at(r.x1, r.y1)).union(Rect::from_points(at(r.x0, r.y1), at(r.x1, r.y0)));
            area.rect_json(bounds)
        };
        if let Some(anchor) = offset(&target["anchor"]) {
            return layout.selection_rects(anchor.min(focus), anchor.max(focus)).into_iter().map(rect).collect();
        }
        let (x, line) = layout.caret(focus);
        let (y, h) = layout.lines.get(line).map_or((0., 14.), |l| (l.top, l.height));
        vec![rect(Rect::new(x, y, x + 1., y + h))]
    }
}
