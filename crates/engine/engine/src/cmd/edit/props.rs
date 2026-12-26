use super::*;

pub(super) fn batch_rename(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "object.batchRename";
    let ids = req_targets(cmd, s, p)?;
    let find = string(p, "find");
    let replace = string(p, "replace").unwrap_or_default();
    let pattern = string(p, "name");
    let rename =
        crate::rename::BatchRename::new(find.as_deref(), bool_opt(p, "regex")?.unwrap_or(false), &replace, pattern.as_deref(), num(p, "start"))
            .map_err(|e| bad(cmd, e))?;
    let doc = s.doc_mut()?;
    let names = rename.plan(doc, &ids);
    for (i, name) in &names {
        doc.get_mut(*i)?.name = name.clone();
    }
    Ok(json!({"names": names.iter().map(|(i, n)| json!({"id": i, "name": n})).collect::<Vec<_>>()}))
}

/// How `edit.find` and `edit.replace` match (KitCommon CM-S7): `text`, `matchCase`, `wholeWord`,
/// and design's own `layerNames` (layer names too, besides the text of text layers).
#[derive(Clone)]
struct Search {
    needle: Vec<char>,
    match_case: bool,
    whole_word: bool,
    names: bool,
}

impl Search {
    /// `names`: whether layer names are searched when `layerNames` is not given.
    fn of(cmd: &str, p: &Value, names: bool) -> Result<Self> {
        let text = req_string(cmd, p, "text")?;
        if text.is_empty() {
            return Err(bad(cmd, "`text` is empty"));
        }
        Ok(Self {
            needle: text.chars().collect(),
            match_case: bool_opt(p, "matchCase")?.unwrap_or(false),
            whole_word: bool_opt(p, "wholeWord")?.unwrap_or(false),
            names: bool_opt(p, "layerNames")?.unwrap_or(names),
        })
    }

    /// The search as `Session::found` keeps it.
    fn key(&self) -> String {
        format!("{}\u{0}{}{}{}", self.needle.iter().collect::<String>(), self.match_case, self.whole_word, self.names)
    }

    /// Char index of the first occurrence of the needle in `hay` at or after `from`. Works on char
    /// indices (what `replace_range` takes), so lowercasing never shifts offsets.
    fn find(&self, hay: &[char], from: usize) -> Option<usize> {
        let n = self.needle.len();
        let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
        (from..hay.len()).find(|&i| {
            hay.get(i..i + n)
                .is_some_and(|w| w.iter().zip(&self.needle).all(|(a, b)| a == b || (!self.match_case && a.to_lowercase().eq(b.to_lowercase()))))
                && (!self.whole_word || (!word(i.checked_sub(1).and_then(|j| hay.get(j))) && !word(hay.get(i + n))))
        })
    }

    /// `hay` with every occurrence replaced by `with`.
    fn replace_in(&self, hay: &[char], with: &[char]) -> Option<String> {
        let mut out = String::new();
        let mut at = 0;
        let mut found = false;
        while let Some(pos) = self.find(hay, at) {
            found = true;
            out.extend(hay.get(at..pos).unwrap_or_default());
            out.extend(with);
            at = pos + self.needle.len();
        }
        found.then(|| {
            out.extend(hay.get(at..).unwrap_or_default());
            out
        })
    }
}

/// The layers of `page` the search matches (the text of text layers, and with `layerNames` the
/// names), in document order.
fn hits(doc: &Document, page: NodeId, search: &Search) -> Vec<NodeId> {
    doc.subtree(page)
        .into_iter()
        .filter(|i| {
            doc.node(*i).is_some_and(|n| {
                let text = matches!(&n.kind, NodeKind::Text(t) if search.find(&t.characters.chars().collect::<Vec<_>>(), 0).is_some());
                !n.is_page() && (text || (search.names && search.find(&n.name.chars().collect::<Vec<_>>(), 0).is_some()))
            })
        })
        .collect()
}

/// The match `found` holds for this search in the active document, if it still is one.
fn shown(s: &Session, search: &Search, hits: &[NodeId]) -> Option<usize> {
    let (key, uid) = (search.key(), s.ds().ok()?.uid);
    s.found.as_ref().filter(|(k, doc, _)| *k == key && *doc == uid).and_then(|(.., n)| hits.iter().position(|h| h == n))
}

/// Shows match `i` of `hits` (selects it) and answers `{count, current}` (KitCommon 3.1).
fn show(s: &mut Session, search: &Search, hits: &[NodeId], i: Option<usize>) -> Result<Value> {
    let Some((i, node)) = i.and_then(|i| hits.get(i).map(|n| (i, *n))) else {
        return clear_find(s);
    };
    s.found = Some((search.key(), s.ds()?.uid, node));
    s.set_selection(vec![node]);
    Ok(json!({"count": hits.len(), "current": i + 1, "id": node}))
}

/// Clear only the selection that still shows the last find result.
fn clear_find(s: &mut Session) -> Result<Value> {
    if let Some((_, uid, previous)) = s.found.take()
        && s.ds().is_ok_and(|ds| ds.uid == uid && ds.selection == [previous])
    {
        s.set_selection(vec![]);
    }
    Ok(json!({"count": 0, "current": 0}))
}

/// `edit.find`: the next match on the current page after the one shown (`backward`: the one
/// before), going round; a new search starts at the first.
pub(super) fn find(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("text").and_then(Value::as_str) == Some("") {
        return clear_find(s);
    }
    let search = Search::of("edit.find", p, true)?;
    let list = hits(s.doc()?, s.page()?, &search);
    if boolean(p, "all") == Some(true) {
        s.found = None;
        s.set_selection(list.clone());
        return Ok(json!({"count": list.len(), "current": 0, "ids": list}));
    }
    let n = list.len();
    let next = match (shown(s, &search, &list), bool_opt(p, "backward")?.unwrap_or(false)) {
        _ if n == 0 => None,
        (Some(i), false) => Some((i + 1) % n),
        (Some(i), true) => Some((i + n - 1) % n),
        (None, false) => Some(0),
        (None, true) => Some(n - 1),
    };
    show(s, &search, &list, next)
}

/// Replaces the search in one layer (its text, and with `layerNames` its name): how many matches
/// it replaced (a name counts as one).
fn replace_layer(doc: &mut Document, i: NodeId, search: &Search, with: &str) -> Result<usize> {
    let w: Vec<char> = with.chars().collect();
    let n = doc.get_mut(i)?;
    let mut done = 0;
    if search.names
        && let Some(name) = search.replace_in(&n.name.chars().collect::<Vec<_>>(), &w)
    {
        n.name = name;
        done += 1;
    }
    if let NodeKind::Text(t) = &mut n.kind {
        // Occurrence by occurrence so styles shift correctly. The search resumes after each
        // inserted replacement, so a replacement that matches the text neither loops forever nor
        // stops the other occurrences.
        let mut chars: Vec<char> = t.characters.chars().collect();
        let mut cursor = 0;
        for _ in 0..10_000 {
            let Some(start) = search.find(&chars, cursor) else { break };
            t.replace_range(start, start + search.needle.len(), with);
            chars.splice(start..start + search.needle.len(), w.iter().copied());
            cursor = start + w.len();
            done += 1;
        }
    }
    Ok(done)
}

/// The search `edit.find` shows a match of, when it is `search` whatever it says of layer names:
/// find has them unless told otherwise, replace changes them only when told to.
fn stepping(s: &Session, search: &Search) -> Option<Search> {
    let (key, ..) = s.found.as_ref()?;
    [true, false].into_iter().map(|names| Search { names, ..search.clone() }).find(|search| search.key() == *key)
}

/// `edit.replace`: `replacement` for the search in the match shown, then the next match is shown. A
/// match it does not replace (a layer's name, without `layerNames`) stays as it is. A match is shown
/// while it is the selection: with none, or once the person selected something else, the first one is
/// shown and nothing is replaced. With `all`, in every match of the current page, or of the layers
/// `ids` names on any page, and `replaced` answers how many matches that were.
pub(super) fn replace(s: &mut Session, p: &Value) -> Result<Value> {
    let search = Search::of("edit.replace", p, false)?;
    // Line breaks stored as the editor stores them (CRLF, CR, U+2028 and U+2029 become LF).
    let with = get(p, "replacement").map_or_else(|| Ok(String::new()), |_| req_string("edit.replace", p, "replacement"))?;
    let with = crate::cmd::props::normalize_line_endings(&with);
    let page = s.page()?;
    if bool_opt(p, "all")?.unwrap_or(false) {
        let list = match get(p, "ids") {
            None => hits(s.doc()?, page, &search),
            Some(within) => {
                let within = within
                    .as_array()
                    .and_then(|ids| ids.iter().map(id_of).collect::<Option<BTreeSet<NodeId>>>())
                    .ok_or_else(|| bad("edit.replace", "`ids` must be a list of layer ids"))?;
                let doc = s.doc()?;
                let on: BTreeSet<NodeId> = within.iter().filter_map(|id| doc.page_of(*id)).collect();
                let pages = doc.pages.iter().filter(|page| on.contains(*page));
                pages.flat_map(|page| hits(doc, *page, &search)).filter(|hit| within.contains(hit)).collect()
            }
        };
        if list.is_empty() {
            return show(s, &search, &list, None);
        }
        let doc = s.doc_mut()?;
        let (mut changed, mut replaced) = (Vec::new(), 0);
        for i in &list {
            let here = replace_layer(doc, *i, &search, &with)?;
            if here > 0 {
                changed.push(*i);
                replaced += here;
            }
        }
        s.found = None;
        let left = hits(s.doc()?, page, &search);
        return Ok(json!({"count": left.len(), "current": 0, "ids": changed, "replaced": replaced}));
    }
    let steps = stepping(s, &search).unwrap_or_else(|| search.clone());
    let list = hits(s.doc()?, page, &steps);
    let selection = s.selection();
    let Some((at, &node)) = shown(s, &steps, &list).and_then(|at| Some((at, list.get(at)?))).filter(|(_, node)| selection == [**node]) else {
        let mut r = show(s, &steps, &list, (!list.is_empty()).then_some(0))?;
        r["ids"] = json!([]);
        return Ok(r);
    };
    let replaces = hits(s.doc()?, page, &search).contains(&node);
    if replaces {
        replace_layer(s.doc_mut()?, node, &search, &with)?;
    }
    // The next match: the first one after this layer, going round.
    let left = hits(s.doc()?, page, &steps);
    let next = left.iter().position(|h| list.iter().position(|o| o == h).is_some_and(|o| o > at)).or((!left.is_empty()).then_some(0));
    let mut r = show(s, &steps, &left, next)?;
    r["ids"] = if replaces { json!([node]) } else { json!([]) };
    Ok(r)
}

/// Keys only some layer types take, the test for those layers, and why the others skip them.
type TypedKeys<'a> = (&'a [&'a str], &'a dyn Fn(&Node) -> bool, &'a str);

pub(super) fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = req_targets("node.set", s, p)?;
    let props = match get(p, "props") {
        Some(Value::Object(m)) => m.clone(),
        _ => {
            // Allow flat params: {"id": 3, "fill": "#f00"}.
            let mut m = p.as_object().cloned().unwrap_or_default();
            m.remove("id");
            m.remove("ids");
            m
        }
    };
    if props.is_empty() {
        return Err(bad("node.set", "no properties given"));
    }
    // A new rotation for the selection turns it about its moved rotation origin: each layer's
    // point under the origin stays put.
    let ds = s.ds()?;
    let pivot =
        ds.moved_origin().filter(|_| props.contains_key("rotation") && !props.contains_key("x") && !props.contains_key("y") && ds.selection == ids);
    let pinned: Vec<(NodeId, kition_design_geom::Point)> = match pivot {
        Some(o) => roots(&ds.doc, &ids)
            .into_iter()
            .map(|i| (i, ds.doc.world_transform(i)))
            .filter(|(_, w)| w.determinant().abs() > 1e-12)
            .map(|(i, w)| (i, w.inverse() * o))
            .collect(),
        None => Vec::new(),
    };
    let mut warnings = font_style_warnings(&s.ds()?.doc, &ids, &props);
    // Type-specific keys go to the layers that take them and are skipped, with a warning, on the
    // others: auto layout keys to frame-like layers, `path` to vectors. With none among the targets
    // that take them, the first refuses them (`props::layout_mut`, `props::apply`).
    let doc = &s.ds()?.doc;
    let layout_keys: Vec<&str> = props.keys().map(String::as_str).filter(|k| crate::cmd::props::LAYOUT_KEYS.contains(k)).collect();
    let path_keys: Vec<&str> = props.keys().map(String::as_str).filter(|k| *k == "path").collect();
    let frame_like = |n: &Node| n.kind.is_frame_like();
    let vector = |n: &Node| matches!(n.kind, NodeKind::Vector { .. });
    let typed: [TypedKeys; 2] = [
        (&layout_keys, &frame_like, "only frames, components and instances have auto layout"),
        (&path_keys, &vector, "only vector layers have a path"),
    ];
    let mut skipped: BTreeMap<NodeId, Map<String, Value>> = BTreeMap::new();
    for (keys, takes, why) in typed {
        let takes = |i: &NodeId| doc.node(*i).is_some_and(takes);
        if keys.is_empty() || !ids.iter().any(takes) {
            continue;
        }
        let others: Vec<NodeId> = ids.iter().copied().filter(|i| !takes(i)).collect();
        if others.is_empty() {
            continue;
        }
        for i in &others {
            skipped.entry(*i).or_insert_with(|| props.clone()).retain(|k, _| !keys.contains(&k.as_str()));
        }
        let names: Vec<String> =
            others.iter().take(10).filter_map(|i| doc.node(*i)).map(|n| format!("{} “{}” ({})", n.id, n.name, n.kind.word())).collect();
        let more = if others.len() > names.len() { format!(" and {} more", others.len() - names.len()) } else { String::new() };
        warnings.push(format!(
            "{} skipped on {}{more}: {why}",
            keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", "),
            names.join(", ")
        ));
    }
    let doc = s.doc_mut()?;
    let before = crate::cmd::styles::bound_before(doc, &ids);
    for i in ids {
        crate::cmd::props::apply("node.set", doc, i, skipped.get(&i).unwrap_or(&props))?;
    }
    crate::cmd::styles::detach_edited(doc, &before);
    if let Some(o) = pivot {
        for (i, q) in pinned {
            let d = o - doc.world_transform(i) * q;
            if d.hypot().is_finite() {
                crate::cmd::arrange::move_world(doc, i, d.x, d.y)?;
            }
        }
    }
    if warnings.is_empty() { ok() } else { Ok(json!({"ok": true, "warnings": warnings})) }
}

/// A `fontStyle` draws in the family's face nearest to it, as a text layer resolves it. When that
/// face has another weight or slant than the name asks for ("Black" on a family whose heaviest is
/// Bold), say which face it is. Families that aren't installed, and names that match a style or a
/// named instance (spelled any way: "SemiBold", "Semi Bold"), say nothing.
fn font_style_warnings(doc: &kition_design_doc::Document, ids: &[NodeId], props: &serde_json::Map<String, Value>) -> Vec<String> {
    let Some(style) = props.get("fontStyle").and_then(Value::as_str) else { return Vec::new() };
    let mut families: Vec<String> = match props.get("fontFamily").and_then(Value::as_str) {
        Some(f) => vec![f.to_string()],
        None => ids
            .iter()
            .filter_map(|i| doc.node(*i))
            .filter_map(|n| n.kind.text())
            .flat_map(|t| t.spans().into_iter().map(|(_, _, st)| st.font_family.clone()).collect::<Vec<_>>())
            .collect(),
    };
    families.sort();
    families.dedup();
    let norm = |s: &str| s.to_lowercase().replace([' ', '-', '_'], "");
    let (want_w, want_i) = (i32::from(kition_design_doc::style_weight(style)), style.to_lowercase().contains("italic"));
    families
        .into_iter()
        .filter_map(|family| {
            let styles = kition_design_text::family_styles(&family);
            if styles.is_empty() || styles.iter().any(|x| norm(x) == norm(style)) {
                return None;
            }
            let face = kition_design_text::find_face(&family, style).filter(|f| f.family.eq_ignore_ascii_case(&family))?;
            let w = face.axis("wght").map_or(i32::from(face.weight), |a| a.clamp(f64::from(want_w)).round() as i32);
            if face.instance(style).is_some() || (w == want_w && face.italic == want_i) {
                return None;
            }
            Some(format!("{family} has no `{style}` style: it draws in {}, the nearest (it has: {})", face.style, styles.join(", ")))
        })
        .collect()
}

/// `stroke.widthProfile`: a preset or points (through `node.set`'s `widthProfile`, so instances
/// record the override).
pub(super) fn width_profile(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "stroke.widthProfile";
    let v = get(p, "preset").or_else(|| get(p, "points")).cloned().unwrap_or(Value::Null);
    let ids = req_targets(cmd, s, p)?;
    let props = serde_json::Map::from_iter([("widthProfile".to_string(), v)]);
    let doc = s.doc_mut()?;
    for i in ids {
        crate::cmd::props::apply(cmd, doc, i, &props)?;
    }
    ok()
}

pub(super) fn stroke_brush(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "stroke.brush";
    let v = if get(p, "preset").is_none_or(Value::is_null) { Value::Null } else { p.clone() };
    let brush = crate::cmd::props::brush_of(&v).ok_or_else(|| bad(cmd, crate::cmd::props::BRUSH_HELP))?;
    let ids = req_targets(cmd, s, p)?;
    let doc = s.doc_mut()?;
    for i in ids {
        let n = doc.get_mut(i)?;
        if brush.is_some() && n.strokes.is_empty() {
            n.strokes.push(kition_design_color::Paint::solid(kition_design_color::Color::BLACK));
        }
        n.stroke.brush = brush.clone();
    }
    ok()
}

pub(super) fn reparent(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = req_targets("node.reparent", s, p)?;
    let parent = req_id("node.reparent", p, "parent")?;
    let index = num(p, "index").map(|i| i.max(0.0) as usize);
    let doc = s.doc_mut()?;
    let ids = z_sorted(doc, &roots(doc, &ids));
    // `index` is where the first moved layer ends up among the parent's children (bottom first),
    // counted after the move, the way `node.reorder` counts it. The layers land together, keeping
    // their order, under the sibling that stays put and ends up just after them (none: on top).
    let above = index.and_then(|at| doc.get(parent).ok()?.children.iter().filter(|c| !ids.contains(c)).nth(at).copied());
    for i in &ids {
        // Counted with the layer still in place, as `reparent` expects.
        let at = above.and_then(|a| doc.node(parent)?.children.iter().position(|c| *c == a));
        doc.reparent(*i, parent, at)?;
    }
    ok()
}

pub(super) fn paint_list(s: &mut Session, p: &Value, fills: bool, add: bool) -> Result<Value> {
    let cmd = if fills { "fill" } else { "stroke" };
    let ids = req_targets(cmd, s, p)?;
    let index = if add || get(p, "index").is_none() { None } else { Some(req_index(cmd, p, "index")?) };
    let doc = s.doc_mut()?;
    for i in ids {
        let n = doc.get_mut(i)?;
        let frameish = n.kind.is_frame_like();
        let list = if fills { &mut n.fills } else { &mut n.strokes };
        if add {
            let paint = match get(p, "paint").or_else(|| get(p, "color")) {
                Some(v) => crate::params::paint_at(cmd, "paint", "a paint or a colour", v)?,
                None if fills && frameish => kition_design_color::Paint::solid(kition_design_color::Color::WHITE),
                None if fills => kition_design_color::Paint::solid(kition_design_color::Color::DEFAULT_SHAPE),
                None => kition_design_color::Paint::solid(kition_design_color::Color::BLACK),
            };
            list.push(paint);
        } else {
            let idx = index.unwrap_or(list.len().saturating_sub(1));
            // The paint's colour binding goes with it; later paints' move down one.
            crate::cmd::lists::remove_item(n, if fills { crate::cmd::lists::BoundList::Fills } else { crate::cmd::lists::BoundList::Strokes }, idx);
        }
    }
    ok()
}

pub(super) fn paint_set(s: &mut Session, p: &Value, fills: bool) -> Result<Value> {
    let cmd = if fills { "fill.set" } else { "stroke.set" };
    let ids = req_targets(cmd, s, p)?;
    let idx = opt_index(cmd, p, "index")?;
    let new_paint = match get(p, "paint") {
        Some(v) => Some(crate::params::paint_at(cmd, "paint", "a paint or a colour", v)?),
        None => None,
    };
    let col = match get(p, "color") {
        Some(v) => Some(crate::params::color_res(cmd, "color", v)?),
        None => None,
    };
    // An opacity is a ratio, 0 to 1 (never a percentage).
    let opacity = match num(p, "opacity") {
        Some(o) if (0.0..=1.0).contains(&o) => Some(o as f32),
        Some(o) => return Err(bad(cmd, format!("`opacity` is {o}: it is a ratio from 0 to 1 (0.5 is half)"))),
        None => None,
    };
    let doc = s.doc_mut()?;
    for i in ids {
        let n = doc.get_mut(i)?;
        let list = if fills { &mut n.fills } else { &mut n.strokes };
        let at = idx.unwrap_or(list.len().saturating_sub(1));
        if list.is_empty() {
            list.push(kition_design_color::Paint::solid(if fills {
                kition_design_color::Color::DEFAULT_SHAPE
            } else {
                kition_design_color::Color::BLACK
            }));
        }
        let Some(slot) = list.get_mut(at) else { return Err(bad(cmd, format!("no paint at index {at}"))) };
        let old = slot.clone();
        if let Some(np) = &new_paint {
            *slot = np.clone();
        }
        if let Some(c) = col {
            slot.kind = kition_design_color::PaintKind::Solid { color: c.with_alpha(1.0) };
            if c.a < 1.0 {
                slot.opacity = c.a;
                slot.color_alpha = c.a;
            }
        }
        if let Some(o) = opacity {
            slot.opacity = o;
            slot.color_alpha = 1.0;
        }
        if let Some(v) = boolean(p, "hidden") {
            slot.visible = !v;
        }
        if let Some(b) = blend(p, "blend") {
            slot.blend = b;
        }
        crate::cmd::lists::rebind_edited_paint(n, fills, at, &old);
        if fills {
            n.styles.fill = None;
        } else {
            n.styles.stroke = None;
        }
    }
    ok()
}

/// Copy paint `index` (the top one by default) of the first target into the clipboard. A stroke
/// takes its node-wide settings (weight, alignment, sides, caps, joins, dashes) along.
pub(super) fn paint_copy(s: &mut Session, p: &Value, fills: bool) -> Result<Value> {
    let cmd = if fills { "fill.copy" } else { "stroke.copy" };
    let id = targets(s, p).first().copied().ok_or_else(|| bad(cmd, "select a layer"))?;
    let at = opt_index(cmd, p, "index")?;
    let (paint, stroke) = {
        let doc = s.doc()?;
        let n = doc.get(id)?;
        let list = if fills { &n.fills } else { &n.strokes };
        let at = at.unwrap_or(list.len().saturating_sub(1));
        let paint = list.get(at).cloned().ok_or_else(|| bad(cmd, format!("no {} at index {at}", if fills { "fill" } else { "stroke" })))?;
        (paint, (!fills).then(|| n.stroke.clone()))
    };
    s.clipboard.paint = Some((fills, paint.clone()));
    s.clipboard.stroke = stroke;
    serde_json::to_value(&paint).map_err(|e| bad(cmd, e.to_string()))
}

/// Paste the copied paint onto the targets: replacing paint `index` there, or adding one. A
/// stroke's copied settings go onto each target too.
pub(super) fn paint_paste(s: &mut Session, p: &Value, fills: bool) -> Result<Value> {
    let cmd = if fills { "fill.paste" } else { "stroke.paste" };
    let Some((copied_fills, paint)) = s.clipboard.paint.clone() else {
        return Err(EngineError::Disabled(cmd.into(), "no copied fill or stroke".into()));
    };
    if copied_fills != fills {
        let what = if fills { "stroke" } else { "fill" };
        return Err(EngineError::Disabled(cmd.into(), format!("the copied paint is a {what}")));
    }
    let ids = req_targets(cmd, s, p)?;
    // A copied pattern pointing at a target or a layer inside it would make the layer pattern
    // itself; `fill.pattern` refuses the same, and the renderer would drop the pattern.
    if let kition_design_color::PaintKind::Pattern(pt) = &paint.kind {
        let doc = s.doc()?;
        if ids.iter().any(|t| doc.is_ancestor(*t, NodeId(pt.source))) {
            return Err(bad(cmd, "a layer can't be filled with itself or a layer inside it"));
        }
    }
    let mut q = json!({"ids": ids, "paint": serde_json::to_value(paint).map_err(|e| bad(cmd, e.to_string()))?});
    let out = match opt_index(cmd, p, "index")? {
        Some(at) => {
            q["index"] = json!(at);
            paint_set(s, &q, fills)?
        }
        None => paint_list(s, &q, fills, true)?,
    };
    if let Some(stroke) = s.clipboard.stroke.clone().filter(|_| !fills) {
        for id in ids {
            s.doc_mut()?.get_mut(id)?.stroke = stroke.clone();
        }
    }
    Ok(out)
}

pub(super) fn pattern_fill(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "fill.pattern";
    let src = req_id(CMD, p, "source")?;
    let doc = s.doc()?;
    if doc.node(src).is_none_or(|n| n.is_page()) {
        return Err(bad(CMD, "`source` must be a layer"));
    }
    if req_targets(CMD, s, p)?.iter().any(|t| doc.is_ancestor(*t, src)) {
        return Err(bad(CMD, "a layer can't be filled with itself or a layer inside it"));
    }
    let mut pt = kition_design_color::PatternPaint::new(src.0);
    pt.tile = parse(CMD, p, "tile")?.unwrap_or_default();
    pt.align = parse(CMD, p, "align")?.unwrap_or_default();
    /// The gap between tiles as stored: `{x, y}`.
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Spacing(#[serde(with = "kition_design_color::forms::xy")] (f64, f64));
    pt.spacing = parse::<Spacing>(CMD, p, "spacing")?.map(|s| s.0).unwrap_or_default();
    let (lo, hi) = kition_design_color::PatternPaint::SCALE_RANGE;
    pt.scale = num(p, "scale").filter(|v| v.is_finite()).unwrap_or(1.0).clamp(lo, hi);
    let mut q = if p.is_object() { p.clone() } else { json!({}) };
    q["paint"] = serde_json::to_value(kition_design_color::Paint {
        kind: kition_design_color::PaintKind::Pattern(pt),
        ..kition_design_color::Paint::pattern(src.0)
    })
    .map_err(|e| bad(CMD, e.to_string()))?;
    paint_set(s, &q, true)
}

pub(super) fn effect_add(s: &mut Session, p: &Value) -> Result<Value> {
    let e: Effect = match crate::cmd::props::effect_from("effect.add", p, "effect")? {
        Some(e) => e,
        None => {
            let ty = crate::params::kind("effect.add", p)?.unwrap_or_else(|| "dropShadow".into());
            Effect::of_type(&ty).ok_or_else(|| bad("effect.add", format!("unknown effect kind `{ty}`")))?
        }
    };
    for i in req_targets("effect.add", s, p)? {
        s.doc_mut()?.get_mut(i)?.effects.push(e.clone());
    }
    ok()
}

/// Copy effect `index` (the top one by default) of the first target into the clipboard.
pub(super) fn effect_copy(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "effect.copy";
    let id = targets(s, p).first().copied().ok_or_else(|| bad(CMD, "select a layer"))?;
    let at = opt_index(CMD, p, "index")?;
    let e = {
        let doc = s.doc()?;
        let list = &doc.get(id)?.effects;
        let at = at.unwrap_or(list.len().saturating_sub(1));
        list.get(at).cloned().ok_or_else(|| bad(CMD, format!("no effect at index {at}")))?
    };
    s.clipboard.effect = Some(e.clone());
    serde_json::to_value(&e).map_err(|err| bad(CMD, err.to_string()))
}

/// Paste the copied effect onto the targets: replacing effect `index` there, or adding one.
pub(super) fn effect_paste(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "effect.paste";
    let Some(e) = s.clipboard.effect.clone() else {
        return Err(EngineError::Disabled(CMD.into(), "no copied effect".into()));
    };
    let at = opt_index(CMD, p, "index")?;
    for id in req_targets(CMD, s, p)? {
        let n = s.doc_mut()?.get_mut(id)?;
        match at {
            Some(i) => {
                if let Some(slot) = n.effects.get_mut(i) {
                    *slot = e.clone();
                }
            }
            None => n.effects.push(e.clone()),
        }
    }
    ok()
}
