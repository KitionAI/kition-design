//! Where each engine object lives in the KDM state: its KDM object (and, for a layer, its tree
//! node). The engine's ids are data in the KDM state (`key` registers), so every KDM state has the
//! same keys; these maps are local and rebuilt on every read.

use std::collections::{HashMap, HashSet};

use kition_design_doc::NodeId;
use kition_kit::kdm::{NodeRef, ObjectId};

/// The prefix of a page's id (`page:12`) in `Node.key`, the id every tool answers and takes.
pub const PAGE: &str = "page:";
/// The prefix of every other layer's id (`shape:12`): a frame, a group, a shape, a text, an
/// instance; the kind is the layer's `kind`, not its prefix.
pub const SHAPE: &str = "shape:";

/// A layer's id as `Node.key` holds it and every tool names it: `page:<n>` for a page,
/// `shape:<n>` for every other layer, `n` the engine's id of it.
pub fn node_key(id: NodeId, page: bool) -> String {
    format!("{}{}", if page { PAGE } else { SHAPE }, id.0)
}

/// The engine's id of the layer `key` names (`shape:<n>` or `page:<n>`), whichever prefix it
/// has; `None` for any other value.
pub fn key_node(key: &serde_json::Value) -> Option<NodeId> {
    key.as_str().and_then(text_node)
}

/// [`key_node`] of a string.
pub fn text_node(text: &str) -> Option<NodeId> {
    let digits = text.strip_prefix(SHAPE).or_else(|| text.strip_prefix(PAGE))?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok().map(NodeId)).flatten()
}

/// One comment thread: its object and its messages' objects, in order.
#[derive(Clone, Debug, Default)]
pub struct Thread {
    pub object: ObjectId,
    pub messages: Vec<ObjectId>,
}

/// One variable collection: its object and its modes' objects by mode id.
#[derive(Clone, Debug, Default)]
pub struct CollectionIds {
    pub object: ObjectId,
    pub modes: HashMap<String, ObjectId>,
}

#[derive(Clone, Debug, Default)]
pub struct Ids {
    /// Layers: object and tree node.
    pub nodes: HashMap<NodeId, (ObjectId, NodeRef)>,
    /// Object to layer, for reads.
    pub objects: HashMap<ObjectId, NodeId>,
    pub styles: HashMap<String, ObjectId>,
    pub collections: HashMap<String, CollectionIds>,
    pub variables: HashMap<String, ObjectId>,
    /// Images by content hash.
    pub images: HashMap<String, ObjectId>,
    /// Comment threads by comment id.
    pub threads: HashMap<u64, Thread>,
    /// Library links by library id.
    pub libraries: HashMap<String, ObjectId>,
    /// The layers of the library store (`Design.libraryStore`'s nodes; every other layer is
    /// `Design.nodes`').
    pub store: HashSet<NodeId>,
    /// Library copy records (`Design.libraryCopies`) by kind and local id.
    pub copies: HashMap<(String, String), ObjectId>,
    /// Each layer's paint and effect objects, in the order of its `fills`, `strokes` and
    /// `effects` (as [`crate::items::LISTS`]), one per item of the view.
    pub items: HashMap<NodeId, [Vec<ObjectId>; 3]>,
    /// Item object to its layer, for reads.
    pub item_owner: HashMap<ObjectId, NodeId>,
}

impl Ids {
    pub fn node_object(&self, id: NodeId) -> Option<&ObjectId> {
        self.nodes.get(&id).map(|(o, _)| o)
    }

    pub fn node_of(&self, object: &ObjectId) -> Option<NodeId> {
        self.objects.get(object).copied()
    }

    pub(crate) fn insert_node(&mut self, id: NodeId, object: ObjectId, node: NodeRef, in_store: bool) {
        self.objects.insert(object.clone(), id);
        self.nodes.insert(id, (object, node));
        if in_store {
            self.store.insert(id);
        } else {
            self.store.remove(&id);
        }
    }

    pub(crate) fn remove_node(&mut self, id: NodeId) {
        if let Some((object, _)) = self.nodes.remove(&id) {
            self.objects.remove(&object);
        }
        self.store.remove(&id);
        self.set_items(id, Default::default());
    }

    /// A layer's item objects (empty lists when it has none).
    pub fn items_of(&self, id: NodeId) -> [Vec<ObjectId>; 3] {
        self.items.get(&id).cloned().unwrap_or_default()
    }

    pub(crate) fn set_items(&mut self, id: NodeId, items: [Vec<ObjectId>; 3]) {
        if let Some(old) = self.items.remove(&id) {
            for o in old.iter().flatten() {
                self.item_owner.remove(o);
            }
        }
        if items.iter().all(Vec::is_empty) {
            return;
        }
        for o in items.iter().flatten() {
            self.item_owner.insert(o.clone(), id);
        }
        self.items.insert(id, items);
    }
}
