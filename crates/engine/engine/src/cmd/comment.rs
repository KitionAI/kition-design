//! Comments: add, reply, edit, react, resolve, read state, delete, find and reveal comment threads.
//!
//! The commands are KitCommon 1.0's (section 3): a message is addressed by `comment`, its id as
//! `comment.list` gives it (omitted: the thread's first message), and an anchor is `{ids, page,
//! point}` (CM-C3). `author` is who is acting, the identity the host gives (CM-C5): only a message's
//! author edits its text. Deleting and moving follow the one permission rule by the person's role
//! (KitCommon CM-C12, [`Session::comment_role`]): one who may edit deletes any message or thread and
//! moves any thread; one who may only comment deletes only their own messages, and deletes or moves
//! a thread only when every message in it is theirs; one who may only view changes nothing
//! (`read-only`).
//!
//! `comment.add`, `comment.reply` and `comment.edit` take the people the text mentions (`mentions`,
//! `kdm.CommentMentions`, CM-C13), checked against the text as the SDK checks them; an edit replaces
//! them. `comment.list` gives them back.

use kition_design_doc::*;
use kition_design_kdm::kition_kit::comments::{Caller, Role, is_own, mentions_problem};
use kition_design_kdm::kition_kit::kdm::comment::CommentMention;
use serde_json::{Value, json};

use super::{CommandSpec, ok};
use crate::params::*;
use crate::{Session, bad, spec};

/// Links to a thread: `kition-design://comment/<id>`.
const LINK_PREFIX: &str = "kition-design://comment/";

/// Longest accepted reaction (bytes): one emoji with its modifiers.
const MAX_EMOJI: usize = 32;

pub fn now_secs() -> u64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A thread's link (`comment.goto` takes it).
pub fn link(id: u64) -> String {
    format!("{LINK_PREFIX}{id}")
}

/// The thread id in a link (or a bare id).
pub fn parse_link(s: &str) -> Option<u64> {
    let s = s.trim();
    s.strip_prefix(LINK_PREFIX).unwrap_or(s).trim_end_matches('/').parse().ok()
}

/// Which threads a list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    /// Not resolved.
    Open,
    Resolved,
    /// Threads you wrote in or are @mentioned in.
    Mine,
    Unread,
}

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::Open, Filter::Resolved, Filter::Mine, Filter::Unread, Filter::All];

    pub fn id(self) -> &'static str {
        match self {
            Filter::All => "all",
            Filter::Open => "open",
            Filter::Resolved => "resolved",
            Filter::Mine => "mine",
            Filter::Unread => "unread",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All comments",
            Filter::Open => "Open",
            Filter::Resolved => "Resolved",
            Filter::Mine => "Only your threads",
            Filter::Unread => "Unread",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id().eq_ignore_ascii_case(s.trim()))
    }

    pub fn keeps(self, c: &Comment, user: &str) -> bool {
        match self {
            Filter::All => true,
            Filter::Open => !c.resolved,
            Filter::Resolved => c.resolved,
            Filter::Mine => c.involves(user),
            Filter::Unread => c.is_unread(user),
        }
    }
}

/// How a list is ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// Latest activity first.
    #[default]
    Date,
    /// By page (in the file's page order), then latest activity first.
    Page,
}

impl Sort {
    pub const ALL: [Sort; 2] = [Sort::Date, Sort::Page];

    pub fn id(self) -> &'static str {
        match self {
            Sort::Date => "date",
            Sort::Page => "page",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Sort::Date => "Sort by date",
            Sort::Page => "Sort by page",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id().eq_ignore_ascii_case(s.trim()))
    }
}

/// What a comment list shows (the Comments panel, the canvas pins, `comment.list`).
#[derive(Clone, Debug)]
pub struct Query<'a> {
    /// Only this page (None: every page).
    pub page: Option<NodeId>,
    /// Only comments on this top-level frame.
    pub frame: Option<NodeId>,
    pub filter: Filter,
    pub sort: Sort,
    /// Search text (messages, names, the frame's name), any case.
    pub text: &'a str,
}

impl Default for Query<'_> {
    fn default() -> Self {
        Self { page: None, frame: None, filter: Filter::All, sort: Sort::Date, text: "" }
    }
}

/// The comments `q` asks for, as `user` sees them, in order.
pub fn query<'a>(doc: &'a Document, q: &Query, user: &str) -> Vec<&'a Comment> {
    let needle = q.text.trim().to_lowercase();
    let mut out: Vec<&Comment> = doc
        .comments
        .iter()
        .filter(|c| doc.pages.contains(&c.page))
        .filter(|c| q.page.is_none_or(|p| c.page == p))
        .filter(|c| q.filter.keeps(c, user))
        .filter(|c| q.frame.is_none_or(|f| frame_of(doc, c) == Some(f)))
        .filter(|c| needle.is_empty() || matches_text(doc, c, &needle))
        .collect();
    let page_index = |c: &Comment| doc.pages.iter().position(|p| *p == c.page).unwrap_or(usize::MAX);
    match q.sort {
        Sort::Date => out.sort_by_key(|c| (std::cmp::Reverse(c.last_activity()), std::cmp::Reverse(c.id))),
        Sort::Page => out.sort_by_key(|c| (page_index(c), std::cmp::Reverse(c.last_activity()), std::cmp::Reverse(c.id))),
    }
    out
}

fn matches_text(doc: &Document, c: &Comment, needle: &str) -> bool {
    let has = |s: &str| s.to_lowercase().contains(needle);
    c.messages().any(|m| has(&m.text) || has(&m.author)) || frame_of(doc, c).and_then(|f| doc.node(f)).is_some_and(|n| has(&n.name))
}

/// The top-level frame (or section) a comment is on: its anchor's, else the one under its pin.
pub fn frame_of(doc: &Document, c: &Comment) -> Option<NodeId> {
    if let Some(a) = c.anchor.filter(|a| doc.contains(*a)) {
        return top_level_of(doc, a).filter(|t| is_frame_or_section(doc, *t));
    }
    let (x, y) = c.position(doc);
    let page = doc.node(c.page)?;
    page.children.iter().rev().copied().find(|f| {
        is_frame_or_section(doc, *f)
            && doc.node(*f).is_some_and(|n| n.visible)
            && doc.world_bounds(*f).is_some_and(|b| b.contains(geom::Point::new(x, y)))
    })
}

fn is_frame_or_section(doc: &Document, id: NodeId) -> bool {
    doc.node(id).is_some_and(|n| n.kind.is_frame_like() || matches!(n.kind, NodeKind::Section { .. }))
}

/// The page child that holds `id` (or `id` itself at the top level).
fn top_level_of(doc: &Document, id: NodeId) -> Option<NodeId> {
    let mut chain = vec![id];
    chain.extend(doc.ancestors(id));
    let page = chain.iter().position(|c| doc.node(*c).is_some_and(Node::is_page))?;
    chain.get(page.checked_sub(1)?).copied()
}

/// After an edit: pins move to the page their layer moved to (with a parent, too), and a pin whose
/// layer was deleted stays where it was, pinned to the nearest surviving parent (or to the page).
pub fn follow_anchors(doc: &mut Document, before: &Document) {
    let mut moves: Vec<(usize, Comment)> = Vec::new();
    for (i, c) in doc.comments.iter().enumerate() {
        let Some(a) = c.anchor else { continue };
        let mut next = c.clone();
        if doc.contains(a) {
            match doc.page_of(a) {
                Some(pg) if pg != c.page => next.page = pg,
                _ => continue,
            }
        } else {
            if before.node(a).is_none() {
                continue;
            }
            let pt = before.world_transform(a) * geom::Point::new(c.x, c.y);
            let parent = before.ancestors(a).into_iter().find(|p| doc.node(*p).is_some_and(|n| !n.is_page()) && doc.page_of(*p) == Some(c.page));
            let (x, y) = local(doc, parent, pt.x, pt.y);
            (next.x, next.y, next.anchor) = (x, y, parent);
        }
        moves.push((i, next));
    }
    for (i, c) in moves {
        if let Some(slot) = doc.comments.get_mut(i) {
            *slot = c;
        }
    }
}

fn req_comment(cmd: &str, s: &Session, p: &Value) -> crate::Result<u64> {
    let id = match get(p, "link").and_then(Value::as_str) {
        Some(l) => parse_link(l).ok_or_else(|| bad(cmd, format!("not a comment link: {l}")))?,
        // Ids made in a live session sit in their creator's id space, far above small indexes.
        None => id(p, "id").map(|i| i.0).ok_or_else(|| bad(cmd, "`id` must be a comment id"))?,
    };
    if s.doc()?.comment(id).is_none() {
        return Err(bad(cmd, format!("no comment {id}")));
    }
    Ok(id)
}

/// A message's id as `comment.list` gives it: its own id, or for a message from a file without
/// ids its place in the thread (`m0` the first message, `m1` the first reply, …).
pub fn comment_id(m: &Message, index: usize) -> String {
    if m.id == 0 { format!("m{index}") } else { m.id.to_string() }
}

/// The thread index of the message `comment` names (its id from `comment.list`; absent: the first
/// message, 0).
fn message_index(cmd: &str, c: &Comment, p: &Value) -> crate::Result<usize> {
    let key = match get(p, "comment") {
        None | Some(Value::Null) => return Ok(0),
        Some(Value::String(t)) => t.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(_) => return Err(bad(cmd, "`comment` must be a comment's id, as comment.list gives it")),
    };
    c.messages().enumerate().position(|(i, m)| comment_id(m, i) == key).ok_or_else(|| bad(cmd, format!("no comment {key} in this thread")))
}

/// Most characters of an author's identity or name.
const MAX_NAME: usize = 200;

fn person(p: &Value, key: &str) -> String {
    string(p, key).map(|a| a.trim().chars().filter(|c| !c.is_control()).take(MAX_NAME).collect()).unwrap_or_default()
}

/// Who is acting: the identity the host gives as `author` (KitCommon CM-C5). The kit has no
/// author of its own: without one the comment has none.
fn author(p: &Value) -> String {
    person(p, "author")
}

fn text(cmd: &str, p: &Value) -> crate::Result<String> {
    let t = req_string(cmd, p, "body")?;
    if t.trim().is_empty() {
        return Err(bad(cmd, "comment text is empty"));
    }
    Ok(t.trim().to_string())
}

/// A new message from the `author` and `name` of `p`. Left out, an agent writes as itself (its
/// principal, `kition_kit::comments::author_of`) and the display name is the caller's
/// (`Caller::serving`): the person's the session serves, also on a step the editor runs for them
/// (an `ai/run` origin); any other agent's own label.
fn new_message(cmd: &str, s: &mut Session, p: &Value, text: String) -> crate::Result<Message> {
    let mentions = mentions(cmd, p, &text)?;
    let caller = Caller::serving(&s.origin(), s.comment_role, s.comment_name.as_deref());
    let author = Some(author(p)).filter(|a| !a.is_empty() || caller.person).unwrap_or(caller.principal);
    let mut m = Message::new(author, text, now_secs());
    m.name = Some(person(p, "name")).filter(|n| !n.is_empty()).or(caller.name).unwrap_or_default();
    m.mentions = mentions;
    m.id = s.doc_mut()?.new_message_id();
    Ok(m)
}

/// Refuses a comment write to one who may only view (KitCommon CM-C12).
fn writable(cmd: &str, s: &Session) -> crate::Result<()> {
    if s.comment_role == Role::View {
        return Err(crate::EngineError::Other(format!("read-only: {cmd} changes comments, and this document is open to view only")));
    }
    Ok(())
}

/// Refuses a thread to one who may only comment unless every message in it is `who`'s (KitCommon
/// CM-C12); one who may edit deletes and moves any. `what` is what they tried.
fn own_thread(cmd: &str, s: &Session, c: &Comment, who: &str, what: &str) -> crate::Result<()> {
    if s.comment_role == Role::Edit {
        return Ok(());
    }
    match c.messages().find(|m| !mine(s, m, who)) {
        None => Ok(()),
        Some(m) => Err(bad(cmd, format!("one who may only comment can {what} only when every message in it is theirs; {} wrote one", m.author))),
    }
}

/// The people `text` mentions (`mentions`, `kdm.CommentMentions`), checked against it as the SDK
/// checks them; `null` when left out or empty.
fn mentions(cmd: &str, p: &Value, text: &str) -> crate::Result<Value> {
    let list: Vec<CommentMention> = match get(p, "mentions") {
        None | Some(Value::Null) => return Ok(Value::Null),
        Some(value @ Value::Array(_)) => serde_json::from_value(value.clone()).map_err(|error| {
            bad(cmd, format!("`mentions` is a list of {{person, name, start, length}} (start and length in UTF-16 units of `body`): {error}"))
        })?,
        Some(other) => return Err(bad(cmd, format!("`mentions` is {other}: a list of {{person, name, start, length}}"))),
    };
    if let Some(problem) = mentions_problem(text, &list) {
        return Err(bad(cmd, format!("`mentions`: {problem} (the body as kept: its spaces at either end taken off)")));
    }
    if list.is_empty() {
        return Ok(Value::Null);
    }
    let mut sorted = list;
    sorted.sort_by_key(|mention| mention.start);
    serde_json::to_value(sorted).map_err(|error| bad(cmd, error.to_string()))
}

/// Whether `m` is the own message of `who` (KitCommon CM-C12): by id, or for an author that is only
/// a name (a file's), by the display name of the person the session serves ([`Session::comment_name`]);
/// an agent has none.
fn mine(s: &Session, m: &Message, who: &str) -> bool {
    let person = s.origin().kind == kition_design_kdm::kition_kit::kdm::OriginKind::Person;
    is_own(&m.author, Some(&m.name), who, s.comment_name.as_deref().filter(|_| person))
}

/// Refuse to change someone else's message.
fn own(cmd: &str, s: &Session, m: &Message, who: &str, what: &str) -> crate::Result<()> {
    if mine(s, m, who) {
        return Ok(());
    }
    Err(bad(cmd, format!("only {} can {what} (acting as {who:?}; pass `author` to act as someone else)", m.author)))
}

/// A page point in `anchor`'s local space (as is without one).
fn local(doc: &Document, anchor: Option<NodeId>, x: f64, y: f64) -> (f64, f64) {
    match anchor {
        Some(a) => {
            let l = doc.world_transform(a).inverse() * geom::Point::new(x, y);
            (l.x, l.y)
        }
        None => (x, y),
    }
}

/// Most characters of a thread's quote.
const MAX_QUOTE: usize = 2000;

/// The anchor's `quote` (KitCommon CM-C3): the words of the layer's text the thread is about, at
/// most [`MAX_QUOTE`] characters; empty without one.
fn quote(p: &Value) -> String {
    get(p, "anchor")
        .and_then(|a| a.get("quote"))
        .and_then(Value::as_str)
        .map(|q| q.chars().filter(|c| !c.is_control() || *c == '\n').take(MAX_QUOTE).collect())
        .unwrap_or_default()
}

/// Where a thread goes: its page, the layer it is pinned to, and the pin in that layer's space
/// (the page's without one).
struct Place {
    page: NodeId,
    node: Option<NodeId>,
    x: f64,
    y: f64,
}

/// The place an `anchor` names (KitCommon CM-C3, `{ids?, page?, point?}`): `ids` the layer it is on
/// (an empty list, or a layer not on the page: the page itself; absent: the innermost frame under
/// the point), `page` its page (default: the layer's, else `page`), `point` the pin, in the layer's
/// space when `ids` names one, else on the page (default: the layer's top right corner). None
/// without an anchor.
fn anchor_place(cmd: &str, doc: &Document, p: &Value, page: NodeId) -> crate::Result<Option<Place>> {
    let a = match get(p, "anchor") {
        None | Some(Value::Null) => return Ok(None),
        Some(a @ Value::Object(_)) => a,
        Some(_) => return Err(bad(cmd, "`anchor` is {ids?, page?, point?: {x, y}}")),
    };
    let ids: Option<Vec<NodeId>> = match a.get("ids") {
        None | Some(Value::Null) => None,
        Some(Value::Array(list)) => Some(list.iter().map(id_of).collect::<Option<_>>().ok_or_else(|| bad(cmd, "`anchor.ids` lists layer ids"))?),
        Some(_) => return Err(bad(cmd, "`anchor.ids` lists layer ids")),
    };
    let listed = ids.as_ref().and_then(|ids| ids.first().copied());
    let page = match a.get("page") {
        None | Some(Value::Null) => listed.and_then(|l| doc.page_of(l)).filter(|p| doc.pages.contains(p)).unwrap_or(page),
        Some(v) => id_of(v).ok_or_else(|| bad(cmd, "`anchor.page` must be a page id"))?,
    };
    if !doc.pages.contains(&page) {
        return Err(bad(cmd, format!("{page} is not a page")));
    }
    // A layer that is not on the page pins nothing: the pin goes on the page.
    let layer = listed.filter(|l| *l != page && doc.page_of(*l) == Some(page));
    let point = match a.get("point") {
        None | Some(Value::Null) => None,
        Some(pt) => {
            let num = |key: &str| pt.get(key).and_then(Value::as_f64).filter(|v| v.is_finite());
            Some(num("x").zip(num("y")).ok_or_else(|| bad(cmd, "`anchor.point` is {x, y}, numbers"))?)
        }
    };
    let place = match (layer, point) {
        (Some(l), Some((x, y))) => Place { page, node: Some(l), x, y },
        (Some(l), None) => Place { page, node: Some(l), x: doc.node(l).map_or(0.0, |n| n.width), y: 0.0 },
        (None, Some((x, y))) => {
            let node = if ids.is_some() { None } else { frame_at(doc, page, x, y) };
            let (x, y) = local(doc, node, x, y);
            Place { page, node, x, y }
        }
        (None, None) => return Err(bad(cmd, "`anchor` needs a point or a layer")),
    };
    Ok(Some(place))
}

/// The place of a new thread on the selection: the first selected layer's top right corner.
fn selection_place(cmd: &str, s: &Session) -> crate::Result<Place> {
    let page = s.page()?;
    let doc = s.doc()?;
    let node = s.ds()?.selection.iter().copied().find(|n| *n != page && doc.page_of(*n) == Some(page));
    let Some(node) = node else { return Err(bad(cmd, "select a layer, or give an `anchor`")) };
    Ok(Place { page, node: Some(node), x: doc.node(node).map_or(0.0, |n| n.width), y: 0.0 })
}

/// Unix seconds as ISO 8601 UTC (`created`, KitModel M23).
pub fn iso_time(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

fn message_json(m: &Message, index: usize) -> Value {
    let mut v = json!({
        "id": comment_id(m, index), "author": m.author, "body": m.text, "created": iso_time(m.created),
        "reactions": m.reactions.iter().map(|r| json!({"emoji": r.emoji, "users": r.users})).collect::<Vec<_>>(),
    });
    if !m.name.is_empty() {
        v["name"] = json!(m.name);
    }
    if m.edited > 0 {
        v["edited"] = json!(iso_time(m.edited));
    }
    if !m.mentions.is_null() {
        v["mentions"] = m.mentions.clone();
    }
    v
}

/// The comments of `doc` with ids of their own, as `comment.list {}` gives them (`{ threads: [{
/// comments: [{ id, author, name?, body, mentions? }] }] }`), for `kition_kit::comments::OwnComments`:
/// a message from a file without ids (`m<index>`, its place in its thread, the same in every
/// thread) names no one comment, so it is left out.
pub fn own_comments(doc: &Document) -> Value {
    let threads: Vec<Value> = doc
        .comments
        .iter()
        .map(|c| json!({ "comments": c.messages().enumerate().filter(|(_, m)| m.id != 0).map(|(i, m)| message_json(m, i)).collect::<Vec<_>>() }))
        .collect();
    json!({ "threads": threads })
}

/// A thread as `comment.list` answers it (KitCommon 3.1): `id`, `anchor` (CM-C3: `ids`, `page`,
/// `point` in the anchor layer's space, else the page's, `quote`, the words of the layer's text it
/// is about, if any, and `label`, the frame's or the page's name), `resolved` and `comments`; and design's own keys, as `user` sees it: the pin on its page
/// (`x`, `y`), the page and frame with their names, whether it is unread, and its link.
pub fn comment_json(doc: &Document, c: &Comment, user: &str) -> Value {
    let (x, y) = c.position(doc);
    let frame = frame_of(doc, c);
    let page_name = doc.node(c.page).map(|n| n.name.as_str());
    let frame_name = frame.and_then(|f| doc.node(f)).map(|n| n.name.as_str());
    let mut anchor = json!({"page": c.page.0.to_string(), "point": {"x": c.x, "y": c.y}});
    if let Some(a) = c.anchor {
        anchor["ids"] = json!([a.0.to_string()]);
    }
    if !c.quote.is_empty() {
        anchor["quote"] = json!(c.quote);
    }
    if let Some(label) = frame_name.or(page_name) {
        anchor["label"] = json!(label);
    }
    json!({
        "id": c.id.to_string(), "anchor": anchor, "resolved": c.resolved,
        "comments": c.messages().enumerate().map(|(i, m)| message_json(m, i)).collect::<Vec<_>>(),
        "x": x, "y": y, "page": c.page, "pageName": page_name, "frame": frame, "frameName": frame_name,
        "unread": c.is_unread(user), "link": link(c.id),
    })
}

/// Bring a thread into view (`comment.goto`): its page, then `how` (fit, center or keep).
fn reveal(s: &mut Session, id: u64, how: &str) -> crate::Result<()> {
    let doc = s.doc()?;
    let c = doc.comment(id).ok_or_else(|| bad("comment.goto", format!("no comment {id}")))?;
    if !doc.pages.contains(&c.page) {
        return Err(bad("comment.goto", format!("comment {id} is on a deleted page")));
    }
    let (x, y) = c.position(doc);
    let frame = frame_of(doc, c).and_then(|f| doc.world_bounds(f));
    let page = c.page;
    let ds = s.ds_mut()?;
    let switched = ds.page != page;
    if switched {
        ds.page = page;
        ds.selection.clear();
        ds.text_edit = None;
        ds.zoom_to_fit();
    }
    match (how, frame) {
        ("fit", Some(b)) => ds.view.fit(b.union_pt(geom::Point::new(x, y)), 1.0),
        ("fit", None) => {
            ds.view.set_zoom_at(ds.view.zoom.max(1.0), (ds.view.cx, ds.view.cy));
            (ds.view.cx, ds.view.cy) = (x, y);
        }
        ("center", _) => (ds.view.cx, ds.view.cy) = (x, y),
        _ if switched => (ds.view.cx, ds.view.cy) = (x, y),
        _ => {}
    }
    Ok(())
}

/// Reveal a thread (`how`: fit, center or keep), mark it read for `who` and ask the UI to open it.
fn open(s: &mut Session, id: u64, how: &str, who: &str) -> crate::Result<Value> {
    reveal(s, id, how)?;
    if s.doc()?.comment(id).is_some_and(|c| c.is_unread(who))
        && let Some(c) = s.doc_mut()?.comment_mut(id)
    {
        c.set_read(who, true);
    }
    s.request_ui("comment.goto", json!({"id": id}));
    let doc = s.doc()?;
    let c = doc.comment(id).ok_or_else(|| bad("comment.goto", "no comment"))?;
    Ok(comment_json(doc, c, who))
}

/// A list's page (None: every page), filter, sort and search text from params.
fn list_params(cmd: &str, s: &Session, p: &Value) -> crate::Result<(Option<NodeId>, Filter, Sort, String)> {
    let page = if string(p, "page").is_some_and(|v| v == "all") { None } else { Some(id(p, "page").unwrap_or(s.page()?)) };
    let filter = match string(p, "filter") {
        Some(f) => Filter::parse(&f).ok_or_else(|| bad(cmd, "`filter` must be all, open, resolved, mine or unread"))?,
        None => match boolean(p, "resolved") {
            Some(false) => Filter::Open,
            Some(true) => Filter::Resolved,
            None => Filter::All,
        },
    };
    let sort = match string(p, "sort") {
        Some(v) => Sort::parse(&v).ok_or_else(|| bad(cmd, "`sort` must be date or page"))?,
        None => Sort::Date,
    };
    Ok((page, filter, sort, string(p, "query").unwrap_or_default()))
}

/// Open the thread after (`dir` 1) or before (-1) `id` in the list `p` describes.
fn step_thread(s: &mut Session, p: &Value, cmd: &str, dir: i32) -> crate::Result<Value> {
    let doc = s.doc()?;
    let who = author(p);
    let (page, filter, sort, text) = list_params(cmd, s, p)?;
    let ids: Vec<u64> = query(doc, &Query { page, frame: id(p, "frame"), filter, sort, text: &text }, &who).iter().map(|c| c.id).collect();
    let at = id(p, "id").and_then(|i| ids.iter().position(|x| *x == i.0));
    let next = match at {
        Some(i) if dir < 0 => ids.get(i.saturating_sub(1)),
        Some(i) => ids.get(i + 1).or(ids.get(i)),
        None if dir < 0 => ids.last(),
        None => ids.first(),
    };
    let Some(&next) = next else { return Err(bad(cmd, "no comments in the list")) };
    open(s, next, "center", &who)
}

/// Zoom the view to the pins of the threads `ids` names on the current page, at least doubling
/// the zoom so pins at one spot come apart.
fn zoom_to_threads(s: &mut Session, p: &Value) -> crate::Result<Value> {
    let doc = s.doc()?;
    let page = s.page()?;
    let ids: Vec<u64> = get(p, "ids").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| id_of(v).map(|i| i.0)).collect()).unwrap_or_default();
    let pts: Vec<geom::Point> =
        ids.iter().filter_map(|i| doc.comment(*i)).filter(|c| c.page == page).map(|c| geom::Point::from(c.position(doc))).collect();
    let Some(first) = pts.first() else { return Err(bad("comment.goto", "`ids` names no comment on this page")) };
    let r = pts.iter().fold(geom::Rect::from_points(*first, *first), |r, pt| r.union_pt(*pt));
    let v = &mut s.ds_mut()?.view;
    let zoom = v.zoom;
    v.fit(r, crate::ViewState::MAX_ZOOM);
    if v.zoom < zoom * 2.0 {
        v.set_zoom_at(zoom * 2.0, (v.cx, v.cy));
    }
    Ok(json!({"zoom": v.zoom}))
}

/// The anchor parameter's notation (KitCommon CM-C3).
macro_rules! anchor_notation {
    () => {
        "anchor? (where the thread is, KitCommon's anchor: ids, the layer it is on, [] for the page itself, absent for the innermost frame under the point; page, a page id, the layer's or else the current page by default; point, x and y of the pin, in the layer's space with ids, else on the page, the layer's top right corner by default; quote, the words of the layer's text the thread is about)"
    };
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!(
            "comment.add",
            "Add comment",
            concat!(
                "{body, ",
                anchor_notation!(),
                " (default: the selection's first layer), author? (who writes it: the host's identity), name? (the author's display name), mentions? (the people the text mentions: [{person, name, start, length}], UTF-16 units of body)}  a new thread; answers {id, comment, link}"
            ),
            true,
            |s, p| {
                writable("comment.add", s)?;
                let text = text("comment.add", p)?;
                let page = s.page()?;
                let place = match anchor_place("comment.add", s.doc()?, p, page)? {
                    Some(place) => place,
                    None => selection_place("comment.add", s)?,
                };
                let first = new_message("comment.add", s, p, text)?;
                let (who, message) = (first.author.clone(), first.id);
                let id = s.doc_mut()?.new_comment_id();
                let mut c = Comment {
                    id,
                    page: place.page,
                    x: place.x,
                    y: place.y,
                    anchor: place.node,
                    quote: quote(p),
                    first,
                    resolved: false,
                    replies: Vec::new(),
                    read_by: None,
                };
                c.touched_by(&who);
                s.doc_mut()?.comments.push(c);
                Ok(json!({"id": id, "comment": message.to_string(), "link": link(id)}))
            }
        ),
        spec!("comment.reply", "Reply to comment", "{id, body, author?, name?, mentions?}  answers {comment} (the reply's id)", true, |s, p| {
            writable("comment.reply", s)?;
            let id = req_comment("comment.reply", s, p)?;
            let r = new_message("comment.reply", s, p, text("comment.reply", p)?)?;
            let (who, message) = (r.author.clone(), r.id);
            let c = s.doc_mut()?.comment_mut(id).ok_or_else(|| bad("comment.reply", "no comment"))?;
            c.replies.push(r);
            c.resolved = false;
            c.touched_by(&who);
            Ok(json!({"comment": message.to_string()}))
        }),
        spec!(
            "comment.edit",
            "Edit comment",
            "{id, body, comment? (the comment's id, as comment.list gives it; omit for the first one), author?, name?, mentions? (replace its mentions; left out: none)}",
            true,
            |s, p| {
                writable("comment.edit", s)?;
                let id = req_comment("comment.edit", s, p)?;
                let t = text("comment.edit", p)?;
                // The new text's mentions replace the old ones: none when left out.
                let mentions = mentions("comment.edit", p, &t)?;
                let who = author(p);
                let (i, same) = {
                    let c = s.doc()?.comment(id).ok_or_else(|| bad("comment.edit", "no comment"))?;
                    let i = message_index("comment.edit", c, p)?;
                    let m = c.message(i).ok_or_else(|| bad("comment.edit", "no message"))?;
                    own("comment.edit", s, m, &who, "edit this message")?;
                    (i, m.text == t && m.mentions == mentions)
                };
                // The same text and mentions are no edit (and no undo step).
                if !same && let Some(m) = s.doc_mut()?.comment_mut(id).and_then(|c| c.message_mut(i)) {
                    m.text = t;
                    m.mentions = mentions;
                    m.edited = now_secs().max(1);
                }
                ok()
            }
        ),
        spec!(
            "comment.react",
            "React to comment",
            "{id, emoji, comment? (the comment's id, as comment.list gives it; omit for the first one), on? (default: toggle), author?}",
            true,
            |s, p| {
                writable("comment.react", s)?;
                let id = req_comment("comment.react", s, p)?;
                let emoji = req_string("comment.react", p, "emoji")?.trim().to_string();
                if emoji.is_empty() || emoji.len() > MAX_EMOJI || emoji.chars().any(|c| c.is_whitespace() || c.is_control()) {
                    return Err(bad("comment.react", "`emoji` must be one emoji"));
                }
                let who = author(p);
                let c = s.doc()?.comment(id).ok_or_else(|| bad("comment.react", "no comment"))?;
                let i = message_index("comment.react", c, p)?;
                let has = c.message(i).is_some_and(|m| m.reacted(&emoji, &who));
                let on = bool_opt(p, "on")?.unwrap_or(!has);
                // Already so: no edit (and no undo step).
                if on != has
                    && let Some(m) = s.doc_mut()?.comment_mut(id).and_then(|c| c.message_mut(i))
                {
                    m.react(&emoji, &who, Some(on));
                }
                Ok(json!({"on": on}))
            }
        ),
        spec!("comment.resolve", "Resolve comment", "{id, resolved? (default true; false reopens the thread)}", true, |s, p| {
            writable("comment.resolve", s)?;
            let id = req_comment("comment.resolve", s, p)?;
            let v = bool_opt(p, "resolved")?.unwrap_or(true);
            if let Some(c) = s.doc_mut()?.comment_mut(id) {
                c.resolved = v;
            }
            ok()
        }),
        spec!("comment.move", "Move comment", concat!("{id, ", anchor_notation!(), ", author?}"), true, |s, p| {
            writable("comment.move", s)?;
            let id = req_comment("comment.move", s, p)?;
            let c = s.doc()?.comment(id).ok_or_else(|| bad("comment.move", "no comment"))?;
            own_thread("comment.move", s, c, &author(p), "move this thread")?;
            let doc = s.doc()?;
            let page = doc.comment(id).map(|c| c.page).ok_or_else(|| bad("comment.move", "no comment"))?;
            let place = anchor_place("comment.move", doc, p, page)?.ok_or_else(|| bad("comment.move", "`anchor` is required"))?;
            let quote = get(p, "anchor").and_then(|a| a.get("quote")).is_some().then(|| quote(p));
            if let Some(c) = s.doc_mut()?.comment_mut(id) {
                (c.page, c.x, c.y, c.anchor) = (place.page, place.x, place.y, place.node);
                if let Some(quote) = quote {
                    c.quote = quote;
                }
            }
            ok()
        }),
        spec!(
            "comment.delete",
            "Delete comment",
            "{id, comment? (the comment's id, as comment.list gives it: delete that reply; the first one or none: the thread), author?}",
            true,
            |s, p| {
                writable("comment.delete", s)?;
                let id = req_comment("comment.delete", s, p)?;
                let who = author(p);
                let c = s.doc()?.comment(id).ok_or_else(|| bad("comment.delete", "no comment"))?;
                let i = message_index("comment.delete", c, p)?;
                if i == 0 {
                    own_thread("comment.delete", s, c, &who, "delete this thread")?;
                } else if s.comment_role != Role::Edit {
                    let m = c.message(i).ok_or_else(|| bad("comment.delete", "no message"))?;
                    own("comment.delete", s, m, &who, "delete this reply")?;
                }
                let doc = s.doc_mut()?;
                match i {
                    0 => doc.comments.retain(|c| c.id != id),
                    i => {
                        let c = doc.comment_mut(id).ok_or_else(|| bad("comment.delete", "no comment"))?;
                        c.replies.remove(i - 1);
                    }
                }
                ok()
            }
        ),
        spec!(
            "comment.markRead",
            "Mark comment as read",
            "{id? | link? (omit: every thread), read? (default true; false marks it unread), author?}",
            false,
            |s, p| {
                let read = bool_opt(p, "read")?.unwrap_or(true);
                let who = author(p);
                let only = if get(p, "id").is_some() || get(p, "link").is_some() { Some(req_comment("comment.markRead", s, p)?) } else { None };
                let wants = |c: &Comment| only.is_none_or(|i| c.id == i) && c.is_unread(&who) == read;
                // The document is left alone when nothing changes (no unsaved changes for nothing).
                if !s.doc()?.comments.iter().any(wants) {
                    return Ok(json!({"changed": 0}));
                }
                let mut n = 0;
                for c in s.doc_mut()?.comments.iter_mut().filter(|c| only.is_none_or(|i| c.id == i)) {
                    n += usize::from(c.set_read(&who, read));
                }
                Ok(json!({"changed": n}))
            }
        ),
        spec!(
            "comment.goto",
            "Go to comment",
            "{id | link | ids (several threads on the current page, to zoom until their pins come apart, opening none), view? (fit: zoom to the thread's frame, default; center: centre the pin; keep), author?}  shows the thread's page and pin and opens the thread",
            false,
            |s, p| {
                if get(p, "id").is_none() && get(p, "link").is_none() && get(p, "ids").is_some() {
                    return zoom_to_threads(s, p);
                }
                let id = req_comment("comment.goto", s, p)?;
                let how = string(p, "view").unwrap_or_else(|| "fit".into());
                if !matches!(how.as_str(), "fit" | "center" | "keep") {
                    return Err(bad("comment.goto", "`view` must be fit, center or keep"));
                }
                open(s, id, &how, &author(p))
            }
        ),
        spec!(
            "comment.next",
            "Next comment",
            "{id? (the thread to step from; omitted: the first), page?, frame?, filter?, sort?, query? (the list, as comment.list), author?}  opens the next thread of the list",
            false,
            |s, p| step_thread(s, p, "comment.next", 1)
        ),
        spec!(
            "comment.previous",
            "Previous comment",
            "{id? (the thread to step from; omitted: the last), page?, frame?, filter?, sort?, query? (the list, as comment.list), author?}  opens the previous thread of the list",
            false,
            |s, p| step_thread(s, p, "comment.previous", -1)
        ),
        spec!("comment.link", "Copy link to comment", "{id}", false, |s, p| {
            let id = req_comment("comment.link", s, p)?;
            Ok(json!({"link": link(id)}))
        }),
        spec!("comment.people", "People in comments", "{author? (who is asking)}", false, |s, p| {
            Ok(json!({"people": s.doc()?.comment_people(), "you": author(p)}))
        }),
        spec!(
            "comment.list",
            "List comments",
            "{page? (default: current; \"all\" for every page), filter? (all|open|resolved|mine|unread; default all), sort? (date|page; default date), query? (search text), frame? (a top-level frame id), resolved? (false: open threads only; true: resolved ones only), author? (whose threads and read state)}  answers {threads: [{id, anchor, resolved, comments: [{id, author, name?, body, created, edited?, mentions?}]}]}",
            false,
            |s, p| {
                let doc = s.doc()?;
                let (page, filter, sort, text) = list_params("comment.list", s, p)?;
                let who = author(p);
                let q = Query { page, frame: id(p, "frame"), filter, sort, text: &text };
                let list: Vec<Value> = query(doc, &q, &who).into_iter().map(|c| comment_json(doc, c, &who)).collect();
                Ok(json!({"threads": list}))
            }
        ),
    ]
}

/// Innermost frame (or component/instance/section) under a page point, for anchoring.
fn frame_at(doc: &Document, page: NodeId, x: f64, y: f64) -> Option<NodeId> {
    let pt = geom::Point::new(x, y);
    let mut found = None;
    let mut stack = vec![page];
    while let Some(parent) = stack.pop() {
        let Some(n) = doc.node(parent) else { continue };
        for c in n.children.iter().rev() {
            let Some(cn) = doc.node(*c) else { continue };
            if !cn.visible || !cn.kind.is_container() {
                continue;
            }
            let l = doc.world_transform(*c).inverse() * pt;
            if l.x >= 0.0 && l.y >= 0.0 && l.x <= cn.width && l.y <= cn.height {
                if cn.kind.is_frame_like() || matches!(cn.kind, NodeKind::Section { .. }) {
                    found = Some(*c);
                }
                stack.push(*c);
                break;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn comment_thread_lifecycle_and_anchoring() {
        let mut s = Session::new();
        let f = s.execute("node.add", &json!({"kind": "frame", "x": 100, "y": 100, "width": 200, "height": 200})).unwrap();
        let fid = crate::params::id_of(&f["id"]).unwrap();
        let c = s.execute("comment.add", &json!({"anchor": {"point": {"x": 150, "y": 160}}, "body": "Tighten this", "author": "You"})).unwrap();
        let cid = c["id"].as_u64().unwrap();
        assert_eq!(s.doc().unwrap().comment(cid).unwrap().anchor, Some(fid));
        // The pin follows its frame.
        s.execute("node.set", &json!({"id": fid, "props": {"x": 300}})).unwrap();
        let l = s.execute("comment.list", &json!({})).unwrap();
        assert_eq!(l["threads"][0]["x"].as_f64().unwrap(), 350.0);
        s.execute("comment.reply", &json!({"id": cid, "body": "Done", "author": "Sam"})).unwrap();
        s.execute("comment.resolve", &json!({"id": cid})).unwrap();
        let open = s.execute("comment.list", &json!({"resolved": false})).unwrap();
        assert!(open["threads"].as_array().unwrap().is_empty());
        assert_eq!(s.doc().unwrap().comment(cid).unwrap().participants(), vec!["You", "Sam"]);
        assert!(s.execute("comment.add", &json!({"anchor": {"ids": [], "point": {"x": 0, "y": 0}}, "body": "  "})).is_err());
        assert!(s.execute("comment.reply", &json!({"id": 999, "body": "x"})).is_err());
        s.execute("comment.delete", &json!({"id": cid, "author": "You"})).unwrap();
        assert!(s.doc().unwrap().comments.is_empty());
        assert!(s.undo().unwrap());
        assert_eq!(s.doc().unwrap().comments.len(), 1);
    }

    #[test]
    fn a_step_the_editor_runs_for_the_person_carries_their_name() {
        use kition_design_kdm::kition_kit::comments::RUN_LABEL;
        use kition_design_kdm::kition_kit::kdm::Origin;
        let mut s = Session::new();
        s.comment_name = Some("Robin".into());
        let add = |s: &mut Session, origin: Origin| {
            s.set_origin(Some(origin));
            let id = s.execute("comment.add", &json!({"anchor": {"point": {"x": 0, "y": 0}}, "body": "Look"})).unwrap()["id"].as_u64().unwrap();
            let first = s.doc().unwrap().comment(id).unwrap().first.clone();
            (first.author, first.name)
        };
        // An `ai/run` step names no agent: its comment takes the person's name.
        assert_eq!(add(&mut s, Origin::agent("person:local").with_label(RUN_LABEL)), ("agent:local".to_owned(), "Robin".to_owned()));
        // Any other agent keeps its own name.
        assert_eq!(
            add(&mut s, Origin::agent("person:local").with_label("claude-code-x3k9")),
            ("agent:local".to_owned(), "claude-code-x3k9".to_owned())
        );
    }
}
