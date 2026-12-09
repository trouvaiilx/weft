use std::fs;
use std::path::{Path, PathBuf};

use automerge::{ActorId, ChangeHash};
use serde_json::Value;
use uuid::Uuid;
use weft_core::{
    encode_peer_key_hex, DocumentId, FsLocalStore, InMemoryStore, LocalProfile, LocalStore,
    LocalUserId, ReviewState, SyncRoundHandler, WeftDocument, WeftError, WeftService,
    WEFT_ARCHIVE_FORMAT, WEFT_ARCHIVE_SCHEMA_VERSION,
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

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn sync_raw_docs(a: &mut WeftDocument, b: &mut WeftDocument) {
    let mut a_state = automerge::sync::State::new();
    let mut b_state = automerge::sync::State::new();
    for _ in 0..128 {
        let msg_a = a.generate_sync_message(&mut a_state);
        let sent_a = msg_a.is_some();
        if let Some(bytes) = msg_a {
            b.receive_sync_message(&mut b_state, &bytes)
                .expect("b receive");
        }

        let msg_b = b.generate_sync_message(&mut b_state);
        let sent_b = msg_b.is_some();
        if let Some(bytes) = msg_b {
            a.receive_sync_message(&mut a_state, &bytes)
                .expect("a receive");
        }

        if !sent_a && !sent_b {
            return;
        }
    }
    panic!("sync_raw_docs did not converge");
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

#[test]
fn weft_archive_export_strips_or_preserves_last_seen_and_roundtrips_clean_vs_backup() {
    let mut svc_a = WeftService::new(InMemoryStore::new()).expect("service a");
    let profile_a = svc_a.set_local_profile("Alice".into()).expect("profile a");
    let doc_id = svc_a.create_document("Architecture Notes").expect("create");
    let n1 = svc_a
        .add_node(
            doc_id,
            None,
            "Section 1".into(),
            "Initial body".into(),
            None,
        )
        .expect("add n1");
    let h0 = svc_a.flush_document(doc_id).expect("flush h0");
    svc_a.mark_reviewed(doc_id, &h0).expect("mark h0 reviewed");

    // Sync via service-level session with Peer B so Peer B adds a remote node.
    let mut svc_b = WeftService::new(InMemoryStore::new()).expect("service b");
    svc_b.set_local_profile("Bob".into()).expect("profile b");
    let archive_clean_for_b = svc_a.export_weft(doc_id, false).expect("export clean");
    svc_b.import_weft(&archive_clean_for_b).expect("import b");
    svc_b
        .add_node(
            doc_id,
            Some(n1),
            "Remote Child".into(),
            "From Bob".into(),
            None,
        )
        .expect("bob add child");
    svc_b.flush_document(doc_id).expect("flush b");
    svc_b.set_doc_shared(doc_id, true).expect("share on b");

    let svc_a_arc = std::sync::Arc::new(std::sync::Mutex::new(svc_a));
    let svc_b_arc = std::sync::Arc::new(std::sync::Mutex::new(svc_b));
    {
        let mut out = WeftService::open_outbound_sync_session(
            std::sync::Arc::clone(&svc_a_arc),
            "peer-b".into(),
            doc_id,
        )
        .expect("open out");
        let mut inb = WeftService::open_inbound_sync_session(
            std::sync::Arc::clone(&svc_b_arc),
            "peer-a".into(),
            doc_id,
        )
        .expect("open in");
        sync_sessions(&mut out, &mut inb);
    }

    let mut svc_a = std::sync::Arc::try_unwrap(svc_a_arc)
        .map_err(|_| "arc unwrap")
        .expect("unwrap svc_a")
        .into_inner()
        .expect("mutex inner");

    // Verify clean export strips `optional_local_last_seen_heads` (serializes as null).
    let clean_bytes = svc_a.export_weft(doc_id, false).expect("export clean");
    let clean_json: Value = serde_json::from_slice(&clean_bytes).expect("parse clean json");
    assert_eq!(clean_json["format"], WEFT_ARCHIVE_FORMAT);
    assert_eq!(clean_json["schema_version"], WEFT_ARCHIVE_SCHEMA_VERSION);
    assert_eq!(clean_json["doc_id"], doc_id.to_string());
    assert_eq!(clean_json["title"], "Architecture Notes");
    assert!(clean_json["exported_at_ms"].as_i64().is_some());
    assert!(clean_json["automerge_bytes_b64"].as_str().is_some());
    assert!(clean_json["optional_local_last_seen_heads"].is_null());

    // Direct `WeftDocument::export_weft(None)` / `import_weft` contract also matches.
    let (mut raw_doc, decoded_heads) =
        WeftDocument::import_weft(&clean_bytes, actor(0xCC)).expect("direct import");
    assert_eq!(decoded_heads, None);
    assert_eq!(raw_doc.title().expect("title"), "Architecture Notes");
    let direct_backup = raw_doc
        .export_weft(Some(&h0))
        .expect("direct export with heads");
    let direct_json: Value = serde_json::from_slice(&direct_backup).expect("parse direct json");
    assert_eq!(
        direct_json["optional_local_last_seen_heads"],
        Value::Array(h0.iter().map(|h| Value::String(h.to_string())).collect())
    );

    // Peer import initializes last_seen_heads = current_heads (ReviewState::Synced, 0 false unreads).
    let mut svc_c = WeftService::new(InMemoryStore::new()).expect("service c");
    svc_c.set_local_profile("Carol".into()).expect("profile c");
    let imported_id = svc_c
        .import_weft(&clean_bytes)
        .expect("import clean into c");
    assert_eq!(imported_id, doc_id);
    let summaries_c = svc_c.list_documents().expect("list c");
    assert_eq!(summaries_c.len(), 1);
    assert_eq!(summaries_c[0].review_state, ReviewState::Synced);
    let digest_c = svc_c.compute_digest(doc_id, None).expect("digest c");
    assert!(digest_c.entries.is_empty());
    assert_eq!(
        svc_c
            .project_tree(doc_id, None)
            .expect("tree c")
            .nodes
            .len(),
        2
    );

    // Backup export (`include_local_last_seen = true`) preserves Alice's `h0` frontier.
    let backup_bytes = svc_a.export_weft(doc_id, true).expect("export backup");
    let backup_json: Value = serde_json::from_slice(&backup_bytes).expect("parse backup json");
    let expected_h0_strs: Vec<Value> = h0.iter().map(|h| Value::String(h.to_string())).collect();
    assert_eq!(
        backup_json["optional_local_last_seen_heads"],
        Value::Array(expected_h0_strs)
    );

    // Restoring personal backup into Service D preserves the exact unreviewed frontier `(h0..h1]`.
    let mut svc_d = WeftService::new(InMemoryStore::new()).expect("service d");
    svc_d
        .set_local_profile("Alice Backup".into())
        .expect("profile d");
    svc_d
        .import_weft(&backup_bytes)
        .expect("import backup into d");
    let summaries_d = svc_d.list_documents().expect("list d");
    assert_eq!(summaries_d.len(), 1);
    assert!(matches!(
        summaries_d[0].review_state,
        ReviewState::Unreviewed {
            unreviewed_change_count: 1
        }
    ));
    let digest_d = svc_d.compute_digest(doc_id, None).expect("digest d");
    assert_eq!(digest_d.entries.len(), 1);
    assert_eq!(digest_d.entries[0].display_title, "Remote Child");
    let _ = profile_a;
}

#[test]
fn weft_archive_import_rejects_bad_format_version_heads_and_duplicate_without_touching_disk() {
    let dir = TempDir::new("weft-archive-guards");
    let store = FsLocalStore::new(dir.path()).expect("fs store");
    let mut service = WeftService::new(store).expect("service");
    let profile = service.set_local_profile("Alice".into()).expect("profile");

    let doc_id = service.create_document("Existing Doc").expect("create");
    let original_node = service
        .add_node(doc_id, None, "Keep Me".into(), "Local body".into(), None)
        .expect("add node");
    service.flush_document(doc_id).expect("flush");

    let exported = service.export_weft(doc_id, true).expect("export");
    let valid_json: Value = serde_json::from_slice(&exported).expect("valid json");

    // Mutate local doc after export so we can verify duplicate import does NOT overwrite disk.
    service
        .rename_node(doc_id, original_node, "Updated Local Title".into())
        .expect("rename");
    service.flush_document(doc_id).expect("flush update");

    let doc_path = dir
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("doc.automerge");
    let last_seen_path = dir
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("last_seen.json");
    let disk_doc_before = fs::read(&doc_path).expect("read doc bytes");
    let disk_seen_before = fs::read(&last_seen_path).expect("read last_seen bytes");

    // 1. Malformed JSON -> ArchiveDecodeError
    assert!(matches!(
        WeftDocument::import_weft(b"{not valid json", actor(0x01)),
        Err(WeftError::ArchiveDecodeError(_))
    ));
    assert!(matches!(
        service.import_weft(b"{not valid json"),
        Err(WeftError::ArchiveDecodeError(_))
    ));

    // 2. Wrong format -> ArchiveDecodeError
    let mut bad_format = valid_json.clone();
    bad_format["format"] = Value::String("other-format".into());
    let bad_format_bytes = serde_json::to_vec(&bad_format).unwrap();
    assert!(matches!(
        service.import_weft(&bad_format_bytes),
        Err(WeftError::ArchiveDecodeError(_))
    ));

    // 3. Unsupported schema_version -> UnsupportedArchiveVersion { found: 2, supported: 1 }
    let future_minimal = serde_json::json!({
        "format": WEFT_ARCHIVE_FORMAT,
        "schema_version": 2,
        "future_field": true
    });
    let future_bytes = serde_json::to_vec(&future_minimal).unwrap();
    assert_eq!(
        service.import_weft(&future_bytes),
        Err(WeftError::UnsupportedArchiveVersion {
            found: 2,
            supported: 1
        })
    );

    // 4. Corrupt Automerge payload -> ArchiveDecodeError
    let mut bad_b64 = valid_json.clone();
    bad_b64["doc_id"] = Value::String(DocumentId::new().to_string());
    bad_b64["automerge_bytes_b64"] = Value::String("bm90LWF1dG9tZXJnZQ==".into());
    let bad_b64_bytes = serde_json::to_vec(&bad_b64).unwrap();
    assert!(matches!(
        service.import_weft(&bad_b64_bytes),
        Err(WeftError::ArchiveDecodeError(_))
    ));

    // 5. Invalid embedded heads (malformed hex AND unknown ChangeHash) -> InvalidHeads
    let fresh_id = DocumentId::new();
    let mut fresh_doc =
        WeftDocument::create_document(fresh_id, actor(0x33), "Fresh").expect("fresh doc");
    let fresh_exported = fresh_doc.export_weft(None).expect("fresh export");
    let fresh_json: Value = serde_json::from_slice(&fresh_exported).expect("fresh json");

    let mut malformed_heads = fresh_json.clone();
    malformed_heads["optional_local_last_seen_heads"] =
        Value::Array(vec![Value::String("not-valid-hex".into())]);
    assert!(matches!(
        service.import_weft(&serde_json::to_vec(&malformed_heads).unwrap()),
        Err(WeftError::InvalidHeads { .. })
    ));

    let mut unknown_heads = fresh_json;
    unknown_heads["optional_local_last_seen_heads"] =
        Value::Array(vec![Value::String("ab".repeat(32))]);
    assert!(matches!(
        service.import_weft(&serde_json::to_vec(&unknown_heads).unwrap()),
        Err(WeftError::InvalidHeads { .. })
    ));

    // Verify zero partial entries were persisted for `fresh_id`!
    assert!(!dir.path().join("docs").join(fresh_id.to_string()).exists());

    // 6. Duplicate DocumentId -> DocumentAlreadyExists without overwriting disk
    assert_eq!(
        service.import_weft(&exported),
        Err(WeftError::DocumentAlreadyExists(doc_id))
    );
    assert_eq!(fs::read(&doc_path).expect("doc after dup"), disk_doc_before);
    assert_eq!(
        fs::read(&last_seen_path).expect("seen after dup"),
        disk_seen_before
    );
    let tree = service.project_tree(doc_id, None).expect("project");
    assert_eq!(tree.nodes[&original_node].title, "Updated Local Title");
    let _ = profile;
}

#[test]
fn fs_local_store_isolation_bijective_peer_key_and_temp_sweep() {
    let dir = TempDir::new("weft-fs-store");
    let store = FsLocalStore::new(dir.path()).expect("new store");

    let user_1 = LocalUserId::new();
    let user_2 = LocalUserId::new();
    let profile = LocalProfile {
        local_user_id: user_1,
        actor_id_hex: "aa11bb22".repeat(4),
        display_name: "Alice".into(),
        updated_at_ms: 1_700_000_000_000,
    };
    store.save_local_profile(&profile).expect("save profile");
    assert!(dir.path().join("local_profile.json").is_file());

    let doc_a = DocumentId(Uuid::parse_str("00000000-0000-4000-8000-00000000000a").unwrap());
    let doc_b = DocumentId(Uuid::parse_str("ffffffff-ffff-4fff-8fff-fffffffffffb").unwrap());
    let doc_uncommitted = DocumentId::new();

    store
        .save_doc_bytes(&doc_b, b"doc-b-v1")
        .expect("save doc b");
    store
        .save_doc_bytes(&doc_a, b"doc-a-v1")
        .expect("save doc a");

    let h_u1 = vec![ChangeHash([0x11; 32])];
    let h_u2 = vec![ChangeHash([0x22; 32])];
    store
        .save_last_seen(&doc_a, &user_1, &h_u1)
        .expect("save seen u1");
    store
        .save_last_seen(&doc_a, &user_2, &h_u2)
        .expect("save seen u2");

    let ipv6_peer = "[::1]:9000";
    let expected_hex = "5b3a3a315d3a39303030";
    assert_eq!(encode_peer_key_hex(ipv6_peer), expected_hex);
    assert_ne!(encode_peer_key_hex("a:b"), encode_peer_key_hex("a_b"));

    store
        .save_sync_state(&doc_a, ipv6_peer, b"sync-state-ipv6")
        .expect("save sync state ipv6");

    let sync_file = dir
        .path()
        .join("docs")
        .join(doc_a.to_string())
        .join("sync_states")
        .join(format!("{expected_hex}.bin"));
    assert!(sync_file.is_file());
    assert!(dir
        .path()
        .join("docs")
        .join(doc_a.to_string())
        .join("doc.automerge")
        .is_file());
    assert!(dir
        .path()
        .join("docs")
        .join(doc_a.to_string())
        .join("last_seen.json")
        .is_file());

    // DocB remained completely isolated without last_seen or sync_states.
    assert!(!dir
        .path()
        .join("docs")
        .join(doc_b.to_string())
        .join("last_seen.json")
        .exists());
    assert!(!dir
        .path()
        .join("docs")
        .join(doc_b.to_string())
        .join("sync_states")
        .exists());

    // Plant stale `*.tmp.*` leftovers across root, doc dirs, sync_states, and uncommitted doc dir.
    let stale_files = vec![
        dir.path().join("local_profile.json.tmp.99999.0"),
        dir.path()
            .join("docs")
            .join(doc_a.to_string())
            .join("doc.automerge.tmp.99999.1"),
        dir.path()
            .join("docs")
            .join(doc_a.to_string())
            .join("last_seen.json.tmp.99999.2"),
        dir.path()
            .join("docs")
            .join(doc_a.to_string())
            .join("sync_states")
            .join(format!("{expected_hex}.bin.tmp.99999.3")),
        dir.path()
            .join("docs")
            .join(doc_uncommitted.to_string())
            .join("doc.automerge.tmp.99999.4"),
    ];
    for path in &stale_files {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent for stale");
        }
        fs::write(path, b"partial crashed temp payload").expect("write stale tmp");
    }

    // Reopen fresh FsLocalStore -> sweeps stale `*.tmp.*`, preserves committed files.
    let reopened = FsLocalStore::new(dir.path()).expect("reopen store");
    for path in &stale_files {
        assert!(!path.exists(), "stale temp file should be swept: {path:?}");
    }
    assert_eq!(
        reopened.list_document_ids().expect("list ids"),
        vec![doc_a, doc_b]
    );
    assert_eq!(
        reopened.load_local_profile().expect("profile"),
        Some(profile)
    );
    assert_eq!(
        reopened.load_doc_bytes(&doc_a).expect("doc a"),
        Some(b"doc-a-v1".to_vec())
    );
    assert_eq!(
        reopened.load_doc_bytes(&doc_b).expect("doc b"),
        Some(b"doc-b-v1".to_vec())
    );
    assert_eq!(
        reopened.load_last_seen(&doc_a, &user_1).expect("seen u1"),
        Some(h_u1)
    );
    assert_eq!(
        reopened.load_last_seen(&doc_a, &user_2).expect("seen u2"),
        Some(h_u2)
    );
    assert_eq!(
        reopened
            .load_sync_state(&doc_a, ipv6_peer)
            .expect("sync state"),
        Some(b"sync-state-ipv6".to_vec())
    );
}

#[test]
fn fs_local_store_service_persistence_roundtrip_and_corrupted_sync_state_fallback() {
    let dir = TempDir::new("weft-fs-roundtrip");
    let peer_key = "[::1]:9000";

    let (doc_id, node_id, peer_doc_bytes) = {
        let store_a = FsLocalStore::new(dir.path()).expect("store a");
        let mut svc_a = WeftService::new(store_a).expect("svc a");
        svc_a.set_local_profile("Alice".into()).expect("profile a");
        let doc_id = svc_a.create_document("Persistent Spec").expect("create");
        let node_id = svc_a
            .add_node(
                doc_id,
                None,
                "Chapter 1".into(),
                "Original body".into(),
                None,
            )
            .expect("add node");
        svc_a
            .add_rationale_checkpoint(doc_id, None, None, "Initial draft".into())
            .expect("checkpoint");
        svc_a.set_doc_shared(doc_id, true).expect("share");

        // Sync once with Peer B so sync_states/<peer_key_hex>.bin is written on disk.
        let mut svc_b = WeftService::new(InMemoryStore::new()).expect("svc b");
        svc_b.set_local_profile("Bob".into()).expect("profile b");
        let svc_a_arc = std::sync::Arc::new(std::sync::Mutex::new(svc_a));
        let svc_b_arc = std::sync::Arc::new(std::sync::Mutex::new(svc_b));
        {
            let mut out = WeftService::open_outbound_sync_session(
                std::sync::Arc::clone(&svc_b_arc),
                "peer-a".into(),
                doc_id,
            )
            .expect("out b");
            let mut inb = WeftService::open_inbound_sync_session(
                std::sync::Arc::clone(&svc_a_arc),
                peer_key.into(),
                doc_id,
            )
            .expect("in a");
            sync_sessions(&mut out, &mut inb);
        }

        let mut svc_b = std::sync::Arc::try_unwrap(svc_b_arc)
            .map_err(|_| "unwrap b")
            .unwrap()
            .into_inner()
            .unwrap();
        // Peer B edits locally and exports raw automerge bytes to simulate Peer B's state later.
        svc_b
            .edit_node_body(doc_id, node_id, "Updated by Bob")
            .expect("bob edit");
        svc_b.flush_document(doc_id).expect("flush b");
        let b_export = svc_b.export_weft(doc_id, false).expect("export b");

        (doc_id, node_id, b_export)
    };

    // Fresh FsLocalStore + fresh WeftService verifies full disk roundtrip.
    let store_reloaded = FsLocalStore::new(dir.path()).expect("reload store");
    let mut svc_reloaded = WeftService::new(store_reloaded).expect("reload svc");
    assert_eq!(
        svc_reloaded
            .get_local_profile()
            .expect("profile")
            .expect("some")
            .display_name,
        "Alice"
    );
    let docs = svc_reloaded.list_documents().expect("list");
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].doc_id, doc_id);
    assert_eq!(docs[0].title, "Persistent Spec");
    let tree = svc_reloaded.open_document(doc_id).expect("open");
    assert_eq!(tree.nodes[&node_id].title, "Chapter 1");
    assert_eq!(tree.nodes[&node_id].body, "Original body");

    // Verify sync_state existed on disk, then corrupt it deliberately (`UC-014` 7b).
    let sync_state_path = dir
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("sync_states")
        .join(format!("{}.bin", encode_peer_key_hex(peer_key)));
    assert!(sync_state_path.is_file());
    let doc_path = dir
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("doc.automerge");
    let last_seen_path = dir
        .path()
        .join("docs")
        .join(doc_id.to_string())
        .join("last_seen.json");
    let last_seen_before = fs::read(&last_seen_path).expect("last_seen before");
    let doc_before = fs::read(&doc_path).expect("doc before");
    assert!(!doc_before.is_empty());

    fs::write(&sync_state_path, b"corrupt-non-automerge-sync-state").expect("corrupt sync_state");

    // Re-open service and sync with Peer B despite corrupted sync_state on disk.
    let store_after_corrupt = FsLocalStore::new(dir.path()).expect("store after corrupt");
    let svc_after = WeftService::new(store_after_corrupt).expect("svc after corrupt");
    let (mut bob_doc, _) =
        WeftDocument::import_weft(&peer_doc_bytes, actor(0xBB)).expect("bob doc");
    let mut bob_store_svc = WeftService::new(InMemoryStore::new()).expect("bob svc");
    bob_store_svc
        .set_local_profile("Bob".into())
        .expect("bob profile");
    let mut bob_state = automerge::sync::State::new();
    let _ = (&mut bob_doc, &mut bob_state);

    let svc_after_arc = std::sync::Arc::new(std::sync::Mutex::new(svc_after));
    let mut bob_svc = WeftService::new(InMemoryStore::new()).expect("bob svc2");
    bob_svc.set_local_profile("Bob".into()).expect("bob prof");
    bob_svc
        .import_weft(&peer_doc_bytes)
        .expect("import into bob");
    bob_svc.set_doc_shared(doc_id, true).expect("share bob");
    let bob_arc = std::sync::Arc::new(std::sync::Mutex::new(bob_svc));

    {
        let mut out = WeftService::open_outbound_sync_session(
            std::sync::Arc::clone(&svc_after_arc),
            peer_key.into(),
            doc_id,
        )
        .expect("open out despite corrupt sync_state");
        let mut inb = WeftService::open_inbound_sync_session(
            std::sync::Arc::clone(&bob_arc),
            "alice".into(),
            doc_id,
        )
        .expect("open in on bob");
        sync_sessions(&mut out, &mut inb);
    }

    // Converged cleanly, last_seen stayed untouched during incremental sync, and sync_state on disk is valid again.
    assert_eq!(
        fs::read(&last_seen_path).expect("seen after"),
        last_seen_before
    );
    let repaired_sync_bytes = fs::read(&sync_state_path).expect("repaired sync state");
    assert!(automerge::sync::State::decode(&repaired_sync_bytes).is_ok());

    let svc_after = std::sync::Arc::try_unwrap(svc_after_arc)
        .map_err(|_| "unwrap after")
        .unwrap()
        .into_inner()
        .unwrap();
    let converged_tree = svc_after.project_tree(doc_id, None).expect("tree after");
    assert_eq!(converged_tree.nodes[&node_id].body, "Updated by Bob");

    // Suppress unused helper warning if sync_raw_docs isn't called directly
    let _ = sync_raw_docs;
}
