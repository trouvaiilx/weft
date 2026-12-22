//! Stage 6d document lifecycle: attributed rename and local-only delete
//! (`FR-033`, `FR-034`, `ADR-0009`, `TEST-049`, `TEST-050`, `TEST-052`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use automerge::{ActorId, ChangeHash, ObjType, ReadDoc, ROOT};
use uuid::Uuid;
use weft_core::{
    DocumentId, FsLocalStore, InMemoryStore, LocalStore, LocalUserId, ReviewState,
    SyncRoundHandler, WeftDocument, WeftError, WeftService,
};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{prefix}-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

type FsService = Arc<Mutex<WeftService<FsLocalStore>>>;

fn fs_service(root: &Path, display_name: &str) -> FsService {
    let store = FsLocalStore::new(root).expect("fs store");
    let mut svc = WeftService::new(store).expect("service");
    svc.set_local_profile(display_name.into())
        .expect("local profile");
    Arc::new(Mutex::new(svc))
}

fn actor_of(svc: &FsService) -> ActorId {
    let profile = svc
        .lock()
        .unwrap()
        .get_local_profile()
        .unwrap()
        .expect("profile");
    ActorId::from(hex_bytes(&profile.actor_id_hex))
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

fn parse_heads(strs: &[String]) -> Vec<ChangeHash> {
    strs.iter()
        .map(|s| s.parse::<ChangeHash>().expect("valid change hash hex"))
        .collect()
}

fn sync_sessions(
    outbound: &mut impl SyncRoundHandler,
    inbound: &mut impl SyncRoundHandler,
) -> Vec<String> {
    let mut peer_quiescent = false;
    for _ in 0..128 {
        if let Some(bytes) = outbound.generate_next_message().expect("out gen") {
            peer_quiescent = false;
            inbound.receive_message(&bytes).expect("in recv");
        } else if peer_quiescent && outbound.is_converged() {
            let _ = inbound.finalize(true).expect("in finalize");
            return outbound.finalize(true).expect("out finalize");
        } else {
            peer_quiescent = true;
        }

        if let Some(bytes) = inbound.generate_next_message().expect("in gen") {
            peer_quiescent = false;
            outbound.receive_message(&bytes).expect("out recv");
        } else if peer_quiescent && inbound.is_converged() {
            let _ = inbound.finalize(true).expect("in finalize");
            return outbound.finalize(true).expect("out finalize");
        } else {
            peer_quiescent = true;
        }
    }
    panic!("sync_sessions did not converge");
}

/// `puller` runs an outbound session against `sharer`'s inbound session for `doc_id`.
fn pull(
    puller: &FsService,
    puller_key: &str,
    sharer: &FsService,
    sharer_key: &str,
    doc: DocumentId,
) {
    let mut outbound =
        WeftService::open_outbound_sync_session(Arc::clone(puller), sharer_key.into(), doc)
            .expect("open outbound");
    let mut inbound =
        WeftService::open_inbound_sync_session(Arc::clone(sharer), puller_key.into(), doc)
            .expect("open inbound");
    let _ = sync_sessions(&mut outbound, &mut inbound);
}

fn title_of(svc: &FsService, doc: DocumentId) -> String {
    svc.lock()
        .unwrap()
        .list_documents()
        .unwrap()
        .into_iter()
        .find(|s| s.doc_id == doc)
        .expect("document listed")
        .title
}

fn saved_heads(root: &Path, doc: DocumentId) -> Vec<ChangeHash> {
    let bytes = fs::read(
        root.join("docs")
            .join(doc.to_string())
            .join("doc.automerge"),
    )
    .expect("doc.automerge on disk");
    let mut reopened =
        WeftDocument::open_document(doc, &bytes, ActorId::from([0xEE; 16])).expect("reopen");
    reopened.heads()
}

fn docs_dir_entries(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join("docs"))
        .expect("read docs dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn display_name_in_actors(bytes: &[u8], actor: &ActorId) -> Option<String> {
    let raw = automerge::AutoCommit::load(bytes).expect("load raw");
    let actors_obj = match raw.get(ROOT, "actors").expect("get actors") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("unexpected actors root: {other:?}"),
    };
    let actor_obj = match raw
        .get(&actors_obj, actor.to_hex_string())
        .expect("get actor entry")
    {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        _ => return None,
    };
    raw.get(&actor_obj, "display_name")
        .expect("get display_name")
        .and_then(|(v, _)| v.as_str().map(ToOwned::to_owned))
}

// ---------------------------------------------------------------------------
// TEST-049: rename
// ---------------------------------------------------------------------------

#[test]
fn rename_document_is_an_attributed_trimmed_commit_that_persists() {
    let dir = TempDir::new("weft-rename-attr");
    let svc = fs_service(dir.path(), "Ana");
    let ana = actor_of(&svc);

    let doc = svc.lock().unwrap().create_document("Draft").unwrap();
    let before = saved_heads(dir.path(), doc);

    // A pending (debounced) section edit must land in its own change before the rename.
    let node = svc
        .lock()
        .unwrap()
        .add_node(doc, None, "Intro".into(), String::new(), None)
        .unwrap();

    let stored = svc
        .lock()
        .unwrap()
        .rename_document(doc, "  Final plan  ")
        .unwrap();
    assert_eq!(stored, "Final plan");
    assert_eq!(title_of(&svc, doc), "Final plan");

    // Persisted: a fresh store over the same directory sees the new title.
    drop(svc);
    let reopened = fs_service(dir.path(), "Ana");
    assert_eq!(title_of(&reopened, doc), "Final plan");

    let after = saved_heads(dir.path(), doc);
    let bytes = fs::read(
        dir.path()
            .join("docs")
            .join(doc.to_string())
            .join("doc.automerge"),
    )
    .unwrap();
    let mut replica = WeftDocument::open_document(doc, &bytes, ActorId::from([0xEE; 16])).unwrap();
    let delta = replica.changes_between(&before, &after).unwrap();
    assert_eq!(
        delta.len(),
        2,
        "section edit and rename are separate changes"
    );
    assert!(delta.iter().all(|c| c.actor_id() == &ana));

    // The rename change sits after the node-add change: the node is live at its parent.
    let rename_change = delta.last().unwrap();
    let parent_tree = replica.project_tree(Some(rename_change.deps())).unwrap();
    assert!(parent_tree.nodes.contains_key(&node));
    let raw = automerge::AutoCommit::load(&bytes).unwrap();
    let title_before = raw
        .get_at(ROOT, "title", rename_change.deps())
        .unwrap()
        .and_then(|(v, _)| v.as_str().map(ToOwned::to_owned));
    assert_eq!(title_before.as_deref(), Some("Draft"));
    assert_eq!(display_name_in_actors(&bytes, &ana).as_deref(), Some("Ana"));
}

#[test]
fn rename_by_a_peer_is_attributed_to_that_peer_after_sync() {
    let dir_a = TempDir::new("weft-rename-peer-a");
    let dir_b = TempDir::new("weft-rename-peer-b");
    let svc_a = fs_service(dir_a.path(), "Ana");
    let svc_b = fs_service(dir_b.path(), "Ben");

    let doc = svc_a
        .lock()
        .unwrap()
        .create_document("Shared notes")
        .unwrap();
    svc_a.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_b, "ben", &svc_a, "ana", doc);
    assert_eq!(title_of(&svc_b, doc), "Shared notes");
    // The copy Ben received has an actor of its own (`ADR-0009` §6).
    let ben = fs::read_to_string(
        dir_b
            .path()
            .join("docs")
            .join(doc.to_string())
            .join("actor"),
    );
    let ben: ActorId = ben.unwrap().parse().unwrap();
    assert_ne!(ben, actor_of(&svc_b));

    let before = saved_heads(dir_b.path(), doc);
    svc_b
        .lock()
        .unwrap()
        .rename_document(doc, "Team notes")
        .unwrap();
    svc_b.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_a, "ana", &svc_b, "ben", doc);

    assert_eq!(title_of(&svc_a, doc), "Team notes");
    let bytes = fs::read(
        dir_a
            .path()
            .join("docs")
            .join(doc.to_string())
            .join("doc.automerge"),
    )
    .unwrap();
    let mut replica = WeftDocument::open_document(doc, &bytes, ActorId::from([0xEE; 16])).unwrap();
    let after = saved_heads(dir_a.path(), doc);
    let delta = replica.changes_between(&before, &after).unwrap();
    assert_eq!(delta.len(), 1);
    assert_eq!(delta[0].actor_id(), &ben);
    assert_eq!(display_name_in_actors(&bytes, &ben).as_deref(), Some("Ben"));
}

#[test]
fn rename_rejects_blank_unknown_and_unprofiled_and_same_title_commits_nothing() {
    let mut svc = WeftService::new(InMemoryStore::new()).unwrap();
    let unknown = DocumentId::new();
    assert_eq!(
        svc.rename_document(unknown, "Secret plan"),
        Err(WeftError::MissingLocalProfile)
    );

    svc.set_local_profile("Ana".into()).unwrap();
    let doc = svc.create_document("Roadmap").unwrap();
    let heads_before = svc.flush_document(doc).unwrap();

    for blank in ["", "   ", "\t\n"] {
        assert_eq!(
            svc.rename_document(doc, blank),
            Err(WeftError::InvalidOperation(
                "document title cannot be blank".into()
            ))
        );
    }

    let err = svc
        .rename_document(unknown, "Secret plan")
        .expect_err("unknown document");
    assert_eq!(err, WeftError::DocumentNotFound(unknown));
    assert!(
        !err.to_string().contains("Secret plan"),
        "errors never carry document titles (NFR-010)"
    );

    // Same title (after trimming) is a no-op: no new change, no new heads.
    assert_eq!(svc.rename_document(doc, "  Roadmap ").unwrap(), "Roadmap");
    assert_eq!(svc.flush_document(doc).unwrap(), heads_before);

    let summary = svc.list_documents().unwrap();
    assert_eq!(summary.len(), 1);
    assert_eq!(summary[0].title, "Roadmap");
    assert_eq!(summary[0].review_state, ReviewState::Synced);
}

// ---------------------------------------------------------------------------
// TEST-050: concurrent renames converge
// ---------------------------------------------------------------------------

#[test]
fn concurrent_renames_converge_to_one_last_writer_wins_title() {
    let dir_a = TempDir::new("weft-rename-lww-a");
    let dir_b = TempDir::new("weft-rename-lww-b");
    let svc_a = fs_service(dir_a.path(), "Ana");
    let svc_b = fs_service(dir_b.path(), "Ben");

    let doc = svc_a.lock().unwrap().create_document("Plan").unwrap();
    svc_a.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_b, "ben", &svc_a, "ana", doc);
    svc_b.lock().unwrap().set_doc_shared(doc, true).unwrap();

    // Concurrent: both rename, and Ana also edits a section.
    svc_a.lock().unwrap().rename_document(doc, "Alpha").unwrap();
    let node = svc_a
        .lock()
        .unwrap()
        .add_node(doc, None, "Scope".into(), "Body".into(), None)
        .unwrap();
    svc_a.lock().unwrap().flush_document(doc).unwrap();
    svc_b.lock().unwrap().rename_document(doc, "Beta").unwrap();

    pull(&svc_a, "ana", &svc_b, "ben", doc);
    pull(&svc_b, "ben", &svc_a, "ana", doc);

    let title_a = title_of(&svc_a, doc);
    let title_b = title_of(&svc_b, doc);
    assert_eq!(title_a, title_b, "replicas converge on one title (NFR-001)");
    assert!(title_a == "Alpha" || title_a == "Beta");
    assert_eq!(
        saved_heads(dir_a.path(), doc),
        saved_heads(dir_b.path(), doc)
    );

    // The concurrent section edit survives on both sides.
    for svc in [&svc_a, &svc_b] {
        let tree = svc.lock().unwrap().open_document(doc).unwrap();
        assert!(tree.nodes.contains_key(&node));
    }

    // Both values are retained as an Automerge conflict and the visible winner is the same
    // deterministic LWW value on both replicas.
    let bytes = fs::read(
        dir_a
            .path()
            .join("docs")
            .join(doc.to_string())
            .join("doc.automerge"),
    )
    .unwrap();
    let raw = automerge::AutoCommit::load(&bytes).unwrap();
    let values: Vec<String> = raw
        .get_all(ROOT, "title")
        .unwrap()
        .into_iter()
        .filter_map(|(v, _)| v.as_str().map(ToOwned::to_owned))
        .collect();
    assert_eq!(values.len(), 2);
    assert!(values.contains(&"Alpha".to_string()) && values.contains(&"Beta".to_string()));

    // A later rename resolves the conflict for everyone.
    svc_b.lock().unwrap().rename_document(doc, "Gamma").unwrap();
    pull(&svc_a, "ana", &svc_b, "ben", doc);
    assert_eq!(title_of(&svc_a, doc), "Gamma");
    assert_eq!(title_of(&svc_b, doc), "Gamma");
}

// ---------------------------------------------------------------------------
// TEST-049 / TEST-052: list and summaries after rename and delete
// ---------------------------------------------------------------------------

#[test]
fn list_and_shared_summaries_follow_rename_and_delete() {
    let mut svc = WeftService::new(InMemoryStore::new()).unwrap();
    svc.set_local_profile("Ana".into()).unwrap();
    let keep = svc.create_document("Keep").unwrap();
    let gone = svc.create_document("Gone").unwrap();
    svc.set_doc_shared(keep, true).unwrap();
    svc.set_doc_shared(gone, true).unwrap();

    svc.rename_document(keep, "Kept and renamed").unwrap();
    let titles: Vec<(DocumentId, String)> = svc
        .list_documents()
        .unwrap()
        .into_iter()
        .map(|s| (s.doc_id, s.title))
        .collect();
    assert!(titles.contains(&(keep, "Kept and renamed".to_string())));
    let shared: Vec<(DocumentId, String)> = svc
        .shared_doc_summaries()
        .unwrap()
        .into_iter()
        .map(|s| (s.doc_id, s.title))
        .collect();
    assert!(shared.contains(&(keep, "Kept and renamed".to_string())));
    assert!(shared.contains(&(gone, "Gone".to_string())));

    // Pending edits do not block delete.
    svc.add_node(gone, None, "Unsaved".into(), String::new(), None)
        .unwrap();
    svc.delete_document(gone).unwrap();

    let listed: Vec<DocumentId> = svc
        .list_documents()
        .unwrap()
        .into_iter()
        .map(|s| s.doc_id)
        .collect();
    assert_eq!(listed, vec![keep]);
    assert!(!svc.is_doc_shared(gone));
    let shared_ids: Vec<DocumentId> = svc
        .shared_doc_summaries()
        .unwrap()
        .into_iter()
        .map(|s| s.doc_id)
        .collect();
    assert_eq!(shared_ids, vec![keep]);
    assert!(svc.is_doc_shared(keep));

    let not_found = Err(WeftError::DocumentNotFound(gone));
    assert_eq!(svc.open_document(gone).map(|_| ()), not_found);
    assert_eq!(svc.project_tree(gone, None).map(|_| ()), not_found);
    assert_eq!(svc.flush_document(gone).map(|_| ()), not_found);
    assert_eq!(svc.compute_digest(gone, None).map(|_| ()), not_found);
    assert_eq!(svc.export_weft(gone, false).map(|_| ()), not_found);
    assert_eq!(svc.rename_document(gone, "Back").map(|_| ()), not_found);
    assert_eq!(svc.set_doc_shared(gone, true), not_found);
    assert_eq!(svc.delete_document(gone), not_found);
    assert!(svc.checkpoint_baseline_heads(gone).is_none());
}

// ---------------------------------------------------------------------------
// TEST-052: delete removes every file and never resurrects
// ---------------------------------------------------------------------------

#[test]
fn delete_removes_doc_bytes_last_seen_and_every_sync_state_on_disk() {
    let dir_a = TempDir::new("weft-delete-files-a");
    let dir_b = TempDir::new("weft-delete-files-b");
    let svc_a = fs_service(dir_a.path(), "Ana");
    let svc_b = fs_service(dir_b.path(), "Ben");

    let doc = svc_a.lock().unwrap().create_document("Doomed").unwrap();
    let other = svc_a.lock().unwrap().create_document("Bystander").unwrap();
    svc_a.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_b, "ben", &svc_a, "ana", doc);
    svc_b.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_a, "ana", &svc_b, "ben", doc);

    let doc_dir = dir_a.path().join("docs").join(doc.to_string());
    assert!(doc_dir.join("doc.automerge").is_file());
    assert!(doc_dir.join("last_seen.json").is_file());
    let sync_files = fs::read_dir(doc_dir.join("sync_states")).unwrap().count();
    assert!(sync_files >= 1, "a sync state exists before delete");

    let heads = parse_heads(
        &svc_a
            .lock()
            .unwrap()
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|s| s.doc_id == doc)
            .unwrap()
            .current_heads,
    );

    // Pending edit at delete time.
    svc_a
        .lock()
        .unwrap()
        .add_node(doc, None, "Unsaved".into(), String::new(), None)
        .unwrap();
    svc_a.lock().unwrap().delete_document(doc).unwrap();

    assert!(!doc_dir.exists());
    assert_eq!(docs_dir_entries(dir_a.path()), vec![other.to_string()]);
    assert!(dir_a.path().join("local_profile.json").is_file());

    // Later writes through the service never recreate the directory.
    {
        let mut a = svc_a.lock().unwrap();
        assert_eq!(
            a.mark_reviewed(doc, &heads),
            Err(WeftError::DocumentNotFound(doc))
        );
        assert_eq!(
            a.add_node(doc, None, "Late".into(), String::new(), None)
                .map(|_| ()),
            Err(WeftError::DocumentNotFound(doc))
        );
        assert_eq!(
            a.add_rationale_checkpoint(doc, None, None, "late".into())
                .map(|_| ()),
            Err(WeftError::DocumentNotFound(doc))
        );
    }
    assert!(!doc_dir.exists());

    // A fresh store over the same root agrees.
    let store = FsLocalStore::new(dir_a.path()).unwrap();
    assert_eq!(store.list_document_ids().unwrap(), vec![other]);
    assert_eq!(store.load_doc_bytes(&doc).unwrap(), None);
    assert_eq!(store.load_sync_state(&doc, "ben").unwrap(), None);

    // The peer keeps its copy.
    assert_eq!(title_of(&svc_b, doc), "Doomed");
}

#[test]
fn deleting_a_shared_document_refuses_inbound_and_a_later_sync_is_a_fresh_join() {
    let dir_a = TempDir::new("weft-delete-shared-a");
    let dir_b = TempDir::new("weft-delete-shared-b");
    let svc_a = fs_service(dir_a.path(), "Ana");
    let svc_b = fs_service(dir_b.path(), "Ben");

    let doc = svc_a.lock().unwrap().create_document("Shared").unwrap();
    svc_a.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_b, "ben", &svc_a, "ana", doc);

    svc_a.lock().unwrap().delete_document(doc).unwrap();
    assert!(!svc_a.lock().unwrap().is_doc_shared(doc));
    let refused = WeftService::open_inbound_sync_session(Arc::clone(&svc_a), "ben".into(), doc)
        .map(|_| ())
        .expect_err("inbound refused after delete");
    assert_eq!(
        refused,
        WeftError::ProtocolError("document not shared".into())
    );

    // Ben keeps working on his copy and shares it.
    let node = svc_b
        .lock()
        .unwrap()
        .add_node(doc, None, "Ben's section".into(), String::new(), None)
        .unwrap();
    svc_b
        .lock()
        .unwrap()
        .rename_document(doc, "Shared (Ben)")
        .unwrap();
    svc_b.lock().unwrap().set_doc_shared(doc, true).unwrap();

    // Ana chooses Sync again: the document comes back with full history as a fresh join.
    pull(&svc_a, "ana", &svc_b, "ben", doc);
    let summary = svc_a
        .lock()
        .unwrap()
        .list_documents()
        .unwrap()
        .into_iter()
        .find(|s| s.doc_id == doc)
        .expect("re-downloaded");
    assert_eq!(summary.title, "Shared (Ben)");
    assert_eq!(summary.review_state, ReviewState::Synced);
    assert_eq!(summary.last_seen_heads, Some(summary.current_heads.clone()));
    assert!(svc_a
        .lock()
        .unwrap()
        .open_document(doc)
        .unwrap()
        .nodes
        .contains_key(&node));
    assert!(svc_a
        .lock()
        .unwrap()
        .compute_digest(doc, None)
        .unwrap()
        .entries
        .is_empty());
    assert!(
        !svc_a.lock().unwrap().is_doc_shared(doc),
        "re-join does not re-share"
    );
}

#[test]
fn delete_during_an_in_flight_sync_session_writes_nothing() {
    let dir_a = TempDir::new("weft-delete-inflight-a");
    let dir_b = TempDir::new("weft-delete-inflight-b");
    let svc_a = fs_service(dir_a.path(), "Ana");
    let svc_b = fs_service(dir_b.path(), "Ben");

    let doc = svc_a.lock().unwrap().create_document("Racing").unwrap();
    svc_a.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_b, "ben", &svc_a, "ana", doc);
    svc_b
        .lock()
        .unwrap()
        .add_node(doc, None, "From Ben".into(), "x".repeat(64), None)
        .unwrap();
    svc_b.lock().unwrap().flush_document(doc).unwrap();
    svc_b.lock().unwrap().set_doc_shared(doc, true).unwrap();

    let mut outbound =
        WeftService::open_outbound_sync_session(Arc::clone(&svc_a), "ben".into(), doc).unwrap();
    let mut inbound =
        WeftService::open_inbound_sync_session(Arc::clone(&svc_b), "ana".into(), doc).unwrap();
    let first = outbound
        .generate_next_message()
        .unwrap()
        .expect("first frame");
    inbound.receive_message(&first).unwrap();
    let reply = inbound
        .generate_next_message()
        .unwrap()
        .expect("reply frame");

    svc_a.lock().unwrap().delete_document(doc).unwrap();

    assert_eq!(
        outbound.receive_message(&reply),
        Err(WeftError::DocumentNotFound(doc))
    );
    assert_eq!(outbound.finalize(false).unwrap(), Vec::<String>::new());
    drop(outbound);
    let _ = inbound.finalize(false);

    assert!(!dir_a.path().join("docs").join(doc.to_string()).exists());
    assert!(docs_dir_entries(dir_a.path()).is_empty());
}

// ---------------------------------------------------------------------------
// TEST-052: store-level crash ordering
// ---------------------------------------------------------------------------

#[test]
fn fs_store_delete_crash_ordering_never_leaves_a_half_loadable_document() {
    let dir = TempDir::new("weft-delete-crash");
    let store = FsLocalStore::new(dir.path()).unwrap();
    let user_a = LocalUserId::new();
    let user_b = LocalUserId::new();
    let heads = vec![ChangeHash([0x11; 32])];
    let doomed = DocumentId::new();
    let survivor = DocumentId::new();
    for doc in [doomed, survivor] {
        store.save_doc_bytes(&doc, b"bytes").unwrap();
        store.save_last_seen(&doc, &user_a, &heads).unwrap();
        store.save_last_seen(&doc, &user_b, &heads).unwrap();
        store.save_sync_state(&doc, "10.0.0.2:7878", b"s1").unwrap();
        store
            .save_sync_state(&doc, "inbound:10.0.0.3", b"s2")
            .unwrap();
    }

    // Crash after the commit point (directory renamed, not yet removed).
    let docs = dir.path().join("docs");
    let leftover = docs.join(format!("{doomed}.deleting.4242.7"));
    fs::rename(docs.join(doomed.to_string()), &leftover).unwrap();
    assert_eq!(store.load_doc_bytes(&doomed).unwrap(), None);
    assert_eq!(store.load_last_seen(&doomed, &user_a).unwrap(), None);
    assert_eq!(
        store.load_sync_state(&doomed, "10.0.0.2:7878").unwrap(),
        None
    );
    assert_eq!(store.list_document_ids().unwrap(), vec![survivor]);
    assert!(!leftover.exists(), "list_document_ids sweeps the leftover");

    // A leftover found at start-up is swept by `FsLocalStore::new`.
    let stale = docs.join(format!("{}.deleting.1.0", DocumentId::new()));
    fs::create_dir_all(stale.join("sync_states")).unwrap();
    fs::write(stale.join("doc.automerge"), b"old").unwrap();
    drop(store);
    let store = FsLocalStore::new(dir.path()).unwrap();
    assert!(!stale.exists());

    // Full delete removes every file for the id and nothing else.
    store.delete_document(&survivor).unwrap();
    assert_eq!(store.list_document_ids().unwrap(), Vec::<DocumentId>::new());
    assert_eq!(store.load_doc_bytes(&survivor).unwrap(), None);
    assert_eq!(store.load_last_seen(&survivor, &user_b).unwrap(), None);
    assert_eq!(
        store
            .load_sync_state(&survivor, "inbound:10.0.0.3")
            .unwrap(),
        None
    );
    assert!(fs::read_dir(&docs).unwrap().next().is_none());

    // Idempotent at store level.
    store.delete_document(&survivor).unwrap();
    store.delete_document(&DocumentId::new()).unwrap();
}

#[test]
fn in_memory_store_delete_removes_every_entry_for_the_id_only() {
    let store = InMemoryStore::new();
    let user_a = LocalUserId::new();
    let user_b = LocalUserId::new();
    let heads = vec![ChangeHash([0x22; 32])];
    let doomed = DocumentId::new();
    let survivor = DocumentId::new();
    for doc in [doomed, survivor] {
        store.save_doc_bytes(&doc, b"bytes").unwrap();
        store.save_doc_actor(&doc, "ab12").unwrap();
        store.save_last_seen(&doc, &user_a, &heads).unwrap();
        store.save_last_seen(&doc, &user_b, &heads).unwrap();
        store.save_sync_state(&doc, "peer-1", b"s1").unwrap();
        store.save_sync_state(&doc, "peer-2", b"s2").unwrap();
    }

    store.delete_document(&doomed).unwrap();
    assert_eq!(store.list_document_ids().unwrap(), vec![survivor]);
    assert_eq!(store.load_doc_bytes(&doomed).unwrap(), None);
    assert_eq!(store.load_doc_actor(&doomed).unwrap(), None);
    assert!(store.load_doc_actor(&survivor).unwrap().is_some());
    for user in [&user_a, &user_b] {
        assert_eq!(store.load_last_seen(&doomed, user).unwrap(), None);
        assert_eq!(
            store.load_last_seen(&survivor, user).unwrap(),
            Some(heads.clone())
        );
    }
    for peer in ["peer-1", "peer-2"] {
        assert_eq!(store.load_sync_state(&doomed, peer).unwrap(), None);
        assert!(store.load_sync_state(&survivor, peer).unwrap().is_some());
    }
    store.delete_document(&doomed).unwrap();
}

// ---------------------------------------------------------------------------
// TEST-051: a peer's rename is reviewed like any change
// ---------------------------------------------------------------------------

#[test]
fn a_peer_rename_counts_as_unreviewed_until_marked_reviewed() {
    let dir_a = TempDir::new("weft-rename-review-a");
    let dir_b = TempDir::new("weft-rename-review-b");
    let svc_a = fs_service(dir_a.path(), "Ana");
    let svc_b = fs_service(dir_b.path(), "Ben");

    let doc = svc_a.lock().unwrap().create_document("Plan").unwrap();
    svc_a.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_b, "ben", &svc_a, "ana", doc);
    svc_b
        .lock()
        .unwrap()
        .rename_document(doc, "Plan v2")
        .unwrap();
    svc_b.lock().unwrap().set_doc_shared(doc, true).unwrap();
    pull(&svc_a, "ana", &svc_b, "ben", doc);

    let summary = |svc: &FsService| {
        svc.lock()
            .unwrap()
            .list_documents()
            .unwrap()
            .into_iter()
            .find(|s| s.doc_id == doc)
            .unwrap()
    };
    assert_eq!(
        summary(&svc_a).review_state,
        ReviewState::Unreviewed {
            unreviewed_change_count: 1
        }
    );
    let digest = svc_a.lock().unwrap().compute_digest(doc, None).unwrap();
    let rename = digest.document_rename.clone().expect("rename entry");
    assert_eq!(
        (rename.old_title.as_str(), rename.new_title.as_str()),
        ("Plan", "Plan v2")
    );

    let target = parse_heads(&digest.target_heads);
    svc_a.lock().unwrap().mark_reviewed(doc, &target).unwrap();
    assert_eq!(summary(&svc_a).review_state, ReviewState::Reviewed);
    assert!(svc_a
        .lock()
        .unwrap()
        .compute_digest(doc, None)
        .unwrap()
        .is_empty());

    // Ben's own rename never shows up for Ben.
    assert!(svc_b
        .lock()
        .unwrap()
        .compute_digest(doc, None)
        .unwrap()
        .document_rename
        .is_none());
}
