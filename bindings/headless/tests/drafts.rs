//! The agent's drafts without an open editor (KHP A12 to A15; kition-kits `drafts.rs`, the path
//! `kition mcp` and `kition gateway` take): `kit.json` declares `agent.drafts`, so the kit offers
//! the draft tools, and the `kition-design` executable holds the draft over the Kit Process
//! Protocol. The draft forks from the file's KDM state (`model.export`, then `model.open`), takes
//! the agent's commands while the file stays as it was, is compared object by object
//! (`model.describe`) with both sides drawn, and is merged (`model.save` of the draft) or
//! discarded; a draft whose file changed since it forked is not merged over that change.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::PathBuf;

use kition_design_kit::DesignDocument;
use kition_kit::KitDocument;
use kition_kits::tools::{self, CallOptions};
use kition_kits::{KitDefinition, KitManager, drafts};
use serde_json::{Value, json};

const ME: &str = "agent-me";
const FILE: &str = "App.kdesign";

fn kit() -> &'static KitDefinition {
    KitDefinition::from_manifest_text(include_str!("../../../kit.json")).unwrap()
}

/// A design with pages `Home` and `Second`, saved with the person on `Home`.
fn design() -> Vec<u8> {
    let mut doc = DesignDocument::create(FILE, 800, 600).unwrap();
    let home = doc.inspect().unwrap()["pages"][0]["id"].as_u64().unwrap();
    doc.execute("page.rename", json!({ "id": home, "name": "Home" })).unwrap();
    doc.execute("page.add", json!({ "name": "Second" })).unwrap();
    doc.execute("page.select", json!({ "id": home })).unwrap();
    doc.save_file(None).unwrap()
}

/// The pages' names, by id, as a new engine reads `bytes`.
fn page_names(bytes: &[u8]) -> Vec<(u64, String)> {
    let inspected = DesignDocument::open(FILE, bytes).unwrap().inspect().unwrap();
    inspected["pages"].as_array().unwrap().iter().map(|page| (page["id"].as_u64().unwrap(), page["name"].as_str().unwrap().to_owned())).collect()
}

fn name_of(pages: &[(u64, String)], id: u64) -> &str {
    pages.iter().find(|(page, _)| *page == id).map(|(_, name)| name.as_str()).unwrap_or_else(|| panic!("no page {id} in {pages:?}"))
}

/// The id a receipt or a comparison names an object by, as text.
fn id_text(id: &Value) -> Option<String> {
    id.as_str().map(str::to_owned).or_else(|| id.as_u64().map(|id| id.to_string()))
}

struct Drafts {
    kits: KitManager,
    workspace: tempfile::TempDir,
}

impl Drafts {
    fn new() -> Self {
        let workspace = tempfile::tempdir().unwrap();
        std::fs::write(workspace.path().join(FILE), design()).unwrap();
        let kits = KitManager::new(Some(workspace.path().to_path_buf()), vec![(kit(), Some(PathBuf::from(env!("CARGO_BIN_EXE_kition-design"))))])
            .with_headless_drafts();
        Self { kits, workspace }
    }

    fn file(&self) -> Vec<u8> {
        std::fs::read(self.workspace.path().join(FILE)).unwrap()
    }

    async fn ok(&self, action: &str, mut input: Value) -> Value {
        input["path"] = json!(FILE);
        match tools::call_as(&self.kits, &format!("design_{action}"), &input, CallOptions::default(), ME).await {
            Some(Ok(output)) => output.output,
            Some(Err(error)) => panic!("design_{action}: {}", error.structured()),
            None => panic!("design_{action} is no tool"),
        }
    }

    /// Renames page `id` in the agent's draft.
    async fn rename_in_draft(&self, id: u64, name: &str) -> Value {
        self.ok("run", json!({ "draft": true, "steps": [{ "command": "page.rename", "params": { "id": format!("page:{id}"), "name": name } }] }))
            .await
    }

    /// The page names `design_inspect` lists, of the draft or of the file.
    async fn inspected_names(&self, draft: bool) -> Vec<(u64, String)> {
        let seen = self.ok("inspect", json!({ "draft": draft })).await;
        let pages = seen["details"]["pages"].as_array().unwrap_or_else(|| panic!("pages: {seen}"));
        pages
            .iter()
            .map(|page| (kition_design_kdm::text_node(page["id"].as_str().unwrap()).unwrap().0, page["name"].as_str().unwrap().to_owned()))
            .collect()
    }

    async fn compare(&self) -> Value {
        drafts::compare(&self.kits, FILE, true).await.unwrap_or_else(|error| panic!("compare: {}", error.message))
    }
}

#[test]
fn the_kit_offers_the_draft_tools() {
    let names = tools::tool_names(kit());
    for tool in ["design_draft_ready", "design_draft_reopen"] {
        assert!(names.iter().any(|name| name == tool), "{tool} in {names:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_forks_compares_merges_and_discards_through_the_headless_kit() {
    let f = Drafts::new();
    let original = f.file();
    let home = page_names(&original).iter().find(|(_, name)| name == "Home").map(|(id, _)| *id).unwrap();
    let second = page_names(&original).iter().find(|(_, name)| name == "Second").map(|(id, _)| *id).unwrap();

    // The agent's edit goes to its draft, a KDM state the headless kit forked; the file is as it was.
    let ran = f.rename_in_draft(home, "Drafted").await;
    assert_eq!(ran["draft"]["state"], "open", "{ran}");
    assert!(ran["draft"]["version"].as_str().is_some_and(|version| !version.is_empty()), "{ran}");
    assert_eq!(f.file(), original, "a draft leaves the file as it is");
    let listed = drafts::list(f.workspace.path());
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["mode"], "kdmState", "the draft is a fork of the file's KDM state: {listed:?}");
    assert_eq!(listed[0]["stale"], false, "{listed:?}");
    assert_eq!(name_of(&f.inspected_names(true).await, home), "Drafted");
    assert_eq!(name_of(&f.inspected_names(false).await, home), "Home", "the file's design is unchanged");

    // The review: object by object, by the ids inspect lists, with both sides drawn.
    let compared = f.compare().await;
    assert_eq!(compared["mode"], "kdmState", "{compared}");
    assert_eq!(compared["stale"], false, "{compared}");
    assert!(compared.get("diffUnavailable").is_none(), "{compared}");
    let changed = compared["diff"]["changed"].as_array().unwrap_or_else(|| panic!("a changed list: {compared}"));
    let page = changed
        .iter()
        .find(|entry| id_text(&entry["id"]) == Some(format!("page:{home}")))
        .unwrap_or_else(|| panic!("page {home} changed: {compared}"));
    assert!(page["edits"].to_string().contains("Drafted"), "the rename is the change: {compared}");
    for list in ["created", "deleted"] {
        assert!(compared["diff"][list].as_array().is_none_or(Vec::is_empty), "{list}: {compared}");
    }
    for side in ["base", "draft"] {
        assert!(compared["previews"][side].as_str().is_some_and(|png| !png.is_empty()), "the {side} is drawn: {}", compared["previews"]);
        assert!(compared["summary"][side].is_string(), "{compared}");
    }

    // Ready for review, then merged: the file holds the draft, and the draft is gone.
    assert_eq!(f.ok("draft_ready", json!({})).await["state"], "ready");
    assert_eq!(f.compare().await["state"], "ready");
    let merged = drafts::merge(&f.kits, FILE, false, None).await.unwrap_or_else(|error| panic!("merge: {}", error.message));
    assert_eq!(merged["merged"], true, "{merged}");
    assert_eq!(name_of(&page_names(&f.file()), home), "Drafted", "the merged file holds the draft's rename");
    assert!(drafts::list(f.workspace.path()).is_empty());
    assert_eq!(name_of(&f.inspected_names(false).await, home), "Drafted", "the kit reads the merged file");

    // A discarded draft leaves the file as it is.
    let merged_bytes = f.file();
    f.rename_in_draft(home, "Discarded").await;
    let discarded = drafts::discard(&f.kits, FILE).await.unwrap_or_else(|error| panic!("discard: {}", error.message));
    assert_eq!(discarded["discarded"], true, "{discarded}");
    assert_eq!(f.file(), merged_bytes, "discarding changes nothing in the file");
    assert!(drafts::list(f.workspace.path()).is_empty());

    // A draft whose file another program changed since it forked is not merged over that change.
    f.rename_in_draft(home, "Late").await;
    let mut colleague = DesignDocument::open(FILE, &f.file()).unwrap();
    colleague.execute("page.rename", json!({ "id": second, "name": "Theirs" })).unwrap();
    std::fs::write(f.workspace.path().join(FILE), colleague.save_file(Some(FILE)).unwrap()).unwrap();
    let changed = f.file();
    let refused = drafts::merge(&f.kits, FILE, false, None).await.expect_err("a stale draft is not merged");
    assert_eq!(refused.code, "stale", "{}", refused.message);
    assert_eq!(f.file(), changed, "the refused merge leaves the file as it is");
    drafts::discard(&f.kits, FILE).await.unwrap_or_else(|error| panic!("discard: {}", error.message));

    f.kits.shutdown().await;
}
