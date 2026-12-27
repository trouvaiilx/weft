use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use uuid::Uuid;
use weft_core::{
    BlockType, BodyBlock, CellStart, ClashChoice, DocumentId, FsLocalStore, InlineMarks,
    InlineSpan, ParentKind, PeerAddress, RationaleStatus, ReviewState, SemanticFacet, WeftError,
    WeftService,
};
use weft_desktop::commands::{
    add_node_impl, add_rationale_checkpoint_impl, compute_digest_impl, create_document_impl,
    delete_document_impl, delete_node_subtree_impl, edit_node_body_blocks_impl,
    edit_node_body_impl, export_weft_archive_impl, fetch_peer_catalog_impl, get_document_view_impl,
    get_workspace_snapshot_impl, import_weft_archive_impl, list_discovered_peers_impl,
    list_documents_impl, mark_reviewed_impl, move_node_impl, open_document_impl,
    rename_document_impl, rename_node_impl, reorder_node_impl, set_doc_shared_impl,
    set_local_profile_impl, set_study_mode_impl, settle_clash_impl, sync_with_peer_impl,
    toggle_mdns_impl,
};
use weft_desktop::{parse_heads_hex, AppState, IpcError, StudyMode};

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

/// Split view (`FR-047`): each pane reads its own document, whichever was opened last.
#[tokio::test]
async fn document_view_reads_any_document_without_opening_or_committing() {
    let dir = TempDir::new("weft-desktop-view");
    let state = AppState::bootstrap(
        dir.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap AppState");
    set_local_profile_impl(&state, "Alice".into()).expect("set profile");

    let left = create_document_impl(&state, "Left".into()).expect("create left");
    let section = add_node_impl(&state, left, None, "Overview".into(), "Draft".into(), None)
        .expect("add section");
    let right = create_document_impl(&state, "Right".into()).expect("create right");
    edit_node_body_impl(&state, left, section, "Still typing".into()).expect("edit left");

    let view = get_document_view_impl(&state, left).expect("view of the document not open last");
    assert_eq!(
        view.projected_tree.nodes[&section].body, "Still typing",
        "text not committed yet is in the view"
    );
    assert!(
        view.projected_tree.has_uncommitted_ops,
        "reading a view must not commit"
    );
    assert_eq!(
        view.review_digest.expect("Review has a digest").doc_id,
        left
    );
    assert!(view.checkpoint_baseline_heads.is_some());

    let snapshot = get_workspace_snapshot_impl(&state).expect("snapshot");
    assert_eq!(
        snapshot.active_doc_id,
        Some(right),
        "reading a view must not open the document"
    );

    // The open document reads the same either way.
    let same = get_document_view_impl(&state, right).expect("view of the open document");
    assert_eq!(
        same.projected_tree.heads,
        snapshot.projected_tree.expect("tree").heads
    );

    // The control condition has no digest to leak (`FR-031`).
    set_study_mode_impl(&state, StudyMode::SilentMerge).expect("SilentMerge");
    let silent = get_document_view_impl(&state, left).expect("view in SilentMerge");
    assert!(silent.review_digest.is_none());

    let missing =
        get_document_view_impl(&state, DocumentId(Uuid::new_v4())).expect_err("unknown document");
    assert_eq!(missing.code, "DocumentNotFound");
}

#[tokio::test]
async fn local_lifecycle_debounced_flush_and_tree_mutations() {
    let dir = TempDir::new("weft-desktop-local");
    let state = AppState::bootstrap(
        dir.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap AppState");

    let initial = get_workspace_snapshot_impl(&state).expect("initial snapshot");
    assert!(initial.local_profile.is_none());
    assert!(initial.active_doc_id.is_none());
    assert!(initial.projected_tree.is_none());
    assert!(initial.review_digest.is_none());
    assert!(initial.checkpoint_baseline_heads.is_none());
    assert_eq!(initial.study_mode, StudyMode::Review);
    assert!(!initial.mdns_enabled);
    // Nothing listens on the network before something is shared.
    assert_eq!(initial.local_listen_addr, None);

    // Document creation before local profile returns MissingLocalProfile.
    let missing_err = create_document_impl(&state, "Early Doc".into())
        .expect_err("create_document requires LocalProfile");
    assert_eq!(missing_err.code, "MissingLocalProfile");
    assert!(missing_err.recoverable);

    let profile = set_local_profile_impl(&state, "  Alice  ".into()).expect("set profile");
    assert_eq!(profile.display_name, "Alice");

    let doc_id = create_document_impl(&state, "Architecture Spec".into()).expect("create doc");
    let snap_after_create = get_workspace_snapshot_impl(&state).expect("snapshot after create");
    assert_eq!(snap_after_create.active_doc_id, Some(doc_id));
    assert!(snap_after_create.projected_tree.is_some());
    assert!(snap_after_create.checkpoint_baseline_heads.is_some());

    // Tree creation & structural mutations.
    let n1 = add_node_impl(
        &state,
        doc_id,
        None,
        "Overview".into(),
        "First draft".into(),
        None,
    )
    .expect("add n1");
    let n2 = add_node_impl(
        &state,
        doc_id,
        None,
        "Design".into(),
        "Second draft".into(),
        Some(n1),
    )
    .expect("add n2");
    let c1 = add_node_impl(
        &state,
        doc_id,
        Some(n1),
        "Scope".into(),
        "Subtree text".into(),
        None,
    )
    .expect("add c1");

    // Debounced auto-commit on edit_node_body (FR-011): uncommitted immediately, flushed after ~600ms.
    edit_node_body_impl(&state, doc_id, n1, "Typing rapidly...".into()).expect("edit 1");
    let snap_pending = get_workspace_snapshot_impl(&state).expect("pending snapshot");
    let tree_pending = snap_pending.projected_tree.expect("tree");
    assert!(tree_pending.has_uncommitted_ops);
    assert_eq!(tree_pending.nodes[&n1].body, "Typing rapidly...");

    tokio::time::sleep(Duration::from_millis(150)).await;
    edit_node_body_impl(&state, doc_id, n1, "Final debounced body".into()).expect("edit 2");
    let snap_still_pending = get_workspace_snapshot_impl(&state).expect("still pending");
    assert!(
        snap_still_pending
            .projected_tree
            .expect("tree")
            .has_uncommitted_ops
    );

    tokio::time::sleep(Duration::from_millis(850)).await;
    let snap_flushed = get_workspace_snapshot_impl(&state).expect("flushed snapshot");
    let tree_flushed = snap_flushed.projected_tree.expect("flushed tree");
    assert!(!tree_flushed.has_uncommitted_ops);
    assert_eq!(tree_flushed.nodes[&n1].body, "Final debounced body");

    // Verify debounced commit actually persisted to FsLocalStore on disk.
    {
        let disk_store = FsLocalStore::new(dir.path()).expect("open disk store");
        let mut disk_svc = WeftService::new(disk_store).expect("disk service");
        let disk_tree = disk_svc.open_document(doc_id).expect("open from disk");
        assert_eq!(disk_tree.nodes[&n1].body, "Final debounced body");
    }

    // Rename, move, reorder, delete subtree.
    rename_node_impl(&state, doc_id, n2, "Detailed Design".into()).expect("rename n2");
    move_node_impl(&state, doc_id, c1, Some(n2), None).expect("move c1 under n2");
    reorder_node_impl(&state, doc_id, n2, None, Some(n1)).expect("reorder n2 before n1");

    let tree_reordered = open_document_impl(&state, doc_id).expect("open tree");
    assert_eq!(tree_reordered.roots, vec![n2, n1]);
    assert_eq!(tree_reordered.nodes[&n2].title, "Detailed Design");
    assert_eq!(tree_reordered.nodes[&c1].parent_id, Some(n2));

    delete_node_subtree_impl(&state, doc_id, n2).expect("delete n2 subtree");
    let tree_deleted = open_document_impl(&state, doc_id).expect("open after delete");
    assert_eq!(tree_deleted.roots, vec![n1]);
    assert!(tree_deleted.tombstones.contains_key(&n2));
    assert!(tree_deleted.tombstones.contains_key(&c1));

    // Pending edit flushed automatically on document switch.
    edit_node_body_impl(&state, doc_id, n1, "Flushed on doc switch".into())
        .expect("edit before switch");
    let doc_2 = create_document_impl(&state, "Second Workspace Doc".into()).expect("create doc 2");
    assert_ne!(doc_id, doc_2);
    let docs = list_documents_impl(&state).expect("list docs");
    assert_eq!(docs.len(), 2);

    let reopened = open_document_impl(&state, doc_id).expect("reopen doc 1");
    assert!(!reopened.has_uncommitted_ops);
    assert_eq!(reopened.nodes[&n1].body, "Flushed on doc switch");

    // Pending edit flushed automatically on clean shutdown.
    edit_node_body_impl(&state, doc_id, n1, "Flushed on shutdown".into())
        .expect("edit before shutdown");
    state.shutdown();

    let disk_store = FsLocalStore::new(dir.path()).expect("reopen store after shutdown");
    let mut disk_svc = WeftService::new(disk_store).expect("reopen svc");
    let persisted = disk_svc.open_document(doc_id).expect("read persisted");
    assert_eq!(persisted.nodes[&n1].body, "Flushed on shutdown");
}

#[tokio::test]
async fn loopback_peer_sync_review_checkpoints_weft_archive_mdns_and_error_redaction() {
    let dir_a = TempDir::new("weft-desktop-peer-a");
    let dir_b = TempDir::new("weft-desktop-peer-b");
    let dir_c = TempDir::new("weft-desktop-peer-c");
    let export_dir = TempDir::new("weft-desktop-export");

    let state_a = AppState::bootstrap(
        dir_a.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap A");
    let state_b = AppState::bootstrap(
        dir_b.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap B");
    let state_c = AppState::bootstrap(
        dir_c.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap C");

    set_local_profile_impl(&state_a, "Alice".into()).expect("profile A");
    set_local_profile_impl(&state_b, "Bob".into()).expect("profile B");
    set_local_profile_impl(&state_c, "Charlie".into()).expect("profile C");

    let addr_a = state_a.listen().expect("listen A");
    let shown = get_workspace_snapshot_impl(&state_a)
        .expect("snap A")
        .local_listen_addr;
    assert_eq!(shown, Some(format!("127.0.0.1:{}", addr_a.port)));

    // Author initial document on A.
    let doc_id = create_document_impl(&state_a, "Shared Architecture".into()).expect("create doc");
    let n1 = add_node_impl(
        &state_a,
        doc_id,
        None,
        "Core Model".into(),
        "Initial specification".into(),
        None,
    )
    .expect("add n1");

    // Initially not shared: catalog is empty and direct sync is rejected.
    let empty_catalog = fetch_peer_catalog_impl(&state_b, addr_a.clone())
        .await
        .expect("fetch empty catalog");
    assert!(empty_catalog.is_empty());

    let unshared_err = sync_with_peer_impl(&state_b, addr_a.clone(), doc_id)
        .await
        .expect_err("unshared doc rejected");
    assert_eq!(unshared_err.code, "NotShared");

    // Share doc on A, fetch catalog from B, and run initial pull.
    set_doc_shared_impl(&state_a, doc_id, true).expect("share doc");
    let catalog = fetch_peer_catalog_impl(&state_b, addr_a.clone())
        .await
        .expect("fetch catalog");
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].doc_id, doc_id);
    assert_eq!(catalog[0].title, "Shared Architecture");

    let initial_sync = sync_with_peer_impl(&state_b, addr_a.clone(), doc_id)
        .await
        .expect("initial sync B <- A");
    assert!(initial_sync.converged);
    assert!(!initial_sync.new_heads.is_empty());

    let tree_b0 = open_document_impl(&state_b, doc_id).expect("open doc on B");
    assert_eq!(tree_b0.nodes[&n1].body, "Initial specification");
    let docs_b0 = list_documents_impl(&state_b).expect("list docs B");
    assert_eq!(docs_b0[0].review_state, ReviewState::Synced);

    // Alice authors batch 1 with explicit rationale checkpoint using default checkpoint_baselines (None, None).
    edit_node_body_impl(&state_a, doc_id, n1, "Updated with sync semantics".into())
        .expect("edit n1 on A");
    let n2 = add_node_impl(
        &state_a,
        doc_id,
        None,
        "Sync Section".into(),
        "LAN protocol notes".into(),
        Some(n1),
    )
    .expect("add n2 on A");
    let baseline_before_cp = get_workspace_snapshot_impl(&state_a)
        .expect("snap A before cp")
        .checkpoint_baseline_heads
        .expect("baseline before cp");
    let cp_id = add_rationale_checkpoint_impl(
        &state_a,
        doc_id,
        None,
        None,
        "Documented LAN sync protocol".into(),
    )
    .expect("add rationale checkpoint");
    let baseline_after_cp = get_workspace_snapshot_impl(&state_a)
        .expect("snap A after cp")
        .checkpoint_baseline_heads
        .expect("baseline after cp");
    assert_ne!(baseline_before_cp, baseline_after_cp);

    // Bob syncs batch 1 (`h1`).
    let sync_1 = sync_with_peer_impl(&state_b, addr_a.clone(), doc_id)
        .await
        .expect("sync 1 B <- A");
    assert!(sync_1.converged);
    let h1 = sync_1.new_heads.clone();

    // Alice authors batch 2 (`h2`) and Bob syncs it BEFORE marking `h1` reviewed (FR-030 snapshot lock).
    let n3 = add_node_impl(
        &state_a,
        doc_id,
        None,
        "Follow-up Note".into(),
        "Arrived mid-review".into(),
        Some(n2),
    )
    .expect("add n3 on A");
    let sync_2 = sync_with_peer_impl(&state_b, addr_a.clone(), doc_id)
        .await
        .expect("sync 2 B <- A");
    assert!(sync_2.converged);
    let h2 = sync_2.new_heads.clone();
    assert_ne!(h1, h2);

    // Bob computes snapshot-locked digest at `h1` only.
    let digest_h1 = compute_digest_impl(&state_b, doc_id, Some(h1.clone())).expect("digest h1");
    assert_eq!(digest_h1.target_heads, h1);
    assert!(digest_h1.entries.iter().any(|e| {
        e.node_id == n1
            && e.facets
                .iter()
                .any(|f| matches!(f, SemanticFacet::Edit { .. }))
            && e.rationales.iter().any(|r| {
                matches!(
                    r,
                    RationaleStatus::Provided { checkpoint_id, note, .. }
                    if *checkpoint_id == cp_id && note == "Documented LAN sync protocol"
                )
            })
    }));
    assert!(digest_h1.entries.iter().all(|e| e.node_id != n3));

    // Mark reviewed strictly to `h1`; `h2` (`n3`) remains unreviewed!
    mark_reviewed_impl(&state_b, doc_id, h1.clone()).expect("mark reviewed h1");
    let snap_b_after_h1 = get_workspace_snapshot_impl(&state_b).expect("snap B after h1");
    let digest_remaining = snap_b_after_h1
        .review_digest
        .expect("digest remaining in Review mode");
    assert!(digest_remaining.entries.iter().any(|e| e.node_id == n3));
    assert_eq!(digest_remaining.target_heads, h2);

    // Toggle StudyMode: SilentMerge hides review_digest while preserving tree/sync, Review restores it.
    let silent = set_study_mode_impl(&state_b, StudyMode::SilentMerge).expect("set SilentMerge");
    assert_eq!(silent, StudyMode::SilentMerge);
    let snap_silent = get_workspace_snapshot_impl(&state_b).expect("snap silent");
    assert_eq!(snap_silent.study_mode, StudyMode::SilentMerge);
    assert!(snap_silent.review_digest.is_none());
    assert!(snap_silent.projected_tree.is_some());

    let review = set_study_mode_impl(&state_b, StudyMode::Review).expect("restore Review");
    assert_eq!(review, StudyMode::Review);
    let snap_review = get_workspace_snapshot_impl(&state_b).expect("snap review");
    assert!(snap_review.review_digest.is_some());

    mark_reviewed_impl(&state_b, doc_id, h2.clone()).expect("mark reviewed h2");
    let digest_empty = compute_digest_impl(&state_b, doc_id, None).expect("empty digest");
    assert!(digest_empty.entries.is_empty());

    // Portable .weft archive export & import (FR-031).
    let archive_path = export_dir.path().join("shared-arch.weft");
    let archive_path_str = archive_path.to_string_lossy().to_string();
    export_weft_archive_impl(&state_a, doc_id, archive_path_str.clone(), false)
        .expect("export .weft");
    assert!(archive_path.is_file());

    let imported_id =
        import_weft_archive_impl(&state_c, archive_path_str.clone()).expect("import .weft");
    assert_eq!(imported_id, doc_id);
    let snap_c = get_workspace_snapshot_impl(&state_c).expect("snap C");
    assert_eq!(snap_c.active_doc_id, Some(doc_id));
    assert!(snap_c
        .projected_tree
        .expect("tree C")
        .nodes
        .contains_key(&n3));

    // Re-importing existing DocumentId fails with DocumentAlreadyExists.
    let dup_err = import_weft_archive_impl(&state_c, archive_path_str)
        .expect_err("duplicate import rejected");
    assert_eq!(dup_err.code, "DocumentAlreadyExists");

    // Optional mDNS toggle & peer listing never panic even if multicast is blocked.
    let _mdns_on = toggle_mdns_impl(&state_a, true).expect("toggle mdns on");
    let _peers = list_discovered_peers_impl(&state_a).expect("list discovered peers");
    let mdns_off = toggle_mdns_impl(&state_a, false).expect("toggle mdns off");
    assert!(!mdns_off);

    // parse_heads_hex rejects malformed hex with WeftError::InvalidHeads -> IpcError { code: "InvalidHeads" }.
    assert!(matches!(
        parse_heads_hex(&["not-hex".into()]),
        Err(WeftError::InvalidHeads { .. })
    ));
    let invalid_heads_err = mark_reviewed_impl(&state_b, doc_id, vec!["not-hex".into()])
        .expect_err("malformed head hex rejected");
    assert_eq!(invalid_heads_err.code, "InvalidHeads");
    assert!(invalid_heads_err.recoverable);

    // Unreachable peer fails cleanly without blocking local authoring (FR-013).
    state_a.shutdown();
    let unreachable_err = fetch_peer_catalog_impl(&state_b, addr_a)
        .await
        .expect_err("stopped server is unreachable");
    assert_eq!(unreachable_err.code, "PeerUnreachable");
    assert!(unreachable_err.recoverable);

    let local_doc_b = create_document_impl(&state_b, "Offline Local Doc".into())
        .expect("local authoring still responsive after PeerUnreachable");
    add_node_impl(
        &state_b,
        local_doc_b,
        None,
        "Offline Node".into(),
        "Works offline".into(),
        None,
    )
    .expect("offline add_node succeeds");

    // NFR-010 redaction: canary secrets and full OS paths never leak in IpcError text.
    let canary_title = "CANARY_SECRET_TITLE_991";
    let canary_body = "CANARY_SECRET_BODY_882";
    let canary_note = "CANARY_SECRET_NOTE_773";
    let canary_name = "CANARY_DISPLAY_NAME_664";
    let canary_path = export_dir
        .path()
        .join("CANARY_PATH_555")
        .join("missing.weft");
    let canary_path_str = canary_path.to_string_lossy().to_string();

    let bad_archive_path = export_dir.path().join("corrupt.weft");
    fs::write(
        &bad_archive_path,
        format!(r#"{{"format":"{canary_title}","body":"{canary_body}","note":"{canary_note}"}}"#),
    )
    .expect("write corrupt archive");

    let errors_to_check = vec![
        import_weft_archive_impl(&state_c, canary_path_str.clone()).expect_err("missing path"),
        export_weft_archive_impl(&state_c, DocumentId::new(), canary_path_str.clone(), false)
            .expect_err("missing doc export"),
        import_weft_archive_impl(&state_c, bad_archive_path.to_string_lossy().to_string())
            .expect_err("corrupt archive"),
        mark_reviewed_impl(&state_c, doc_id, vec![canary_note.into()]).expect_err("canary hex"),
        IpcError::from(&WeftError::InvalidOperation(canary_title.into())),
        IpcError::from(&WeftError::CrdtError(canary_body.into())),
        IpcError::from(&WeftError::ProtocolError(canary_note.into())),
        IpcError::from(&WeftError::PersistenceError {
            operation: "save_doc_bytes".into(),
            detail: canary_path_str.clone(),
        }),
        IpcError::from(&WeftError::PeerUnreachable {
            endpoint: canary_name.into(),
            detail: canary_body.into(),
        }),
        IpcError::from(&WeftError::TransportInterrupted {
            endpoint: canary_name.into(),
            partial_state_saved: true,
            detail: canary_note.into(),
        }),
    ];

    for err in errors_to_check {
        let combined = format!("{} | {}", err.code, err.message);
        assert!(
            !combined.contains(canary_title),
            "leaked canary_title in {combined}"
        );
        assert!(
            !combined.contains(canary_body),
            "leaked canary_body in {combined}"
        );
        assert!(
            !combined.contains(canary_note),
            "leaked canary_note in {combined}"
        );
        assert!(
            !combined.contains(canary_name),
            "leaked canary_name in {combined}"
        );
        assert!(
            !combined.contains("CANARY_PATH_555"),
            "leaked canary path in {combined}"
        );
    }

    state_b.shutdown();
    state_c.shutdown();
}

#[tokio::test]
async fn all_weft_error_variants_json_contract_and_backup_roundtrip() {
    // Verify exact serde JSON wire shapes expected by `apps/desktop/src/types/ipc.ts`.
    assert_eq!(
        serde_json::to_string(&StudyMode::Review).unwrap(),
        "\"Review\""
    );
    assert_eq!(
        serde_json::to_string(&StudyMode::SilentMerge).unwrap(),
        "\"SilentMerge\""
    );

    let dir = TempDir::new("weft-desktop-contract");
    let state = AppState::bootstrap(
        dir.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap");

    set_local_profile_impl(&state, "Alice".into()).expect("profile");
    let doc_id = create_document_impl(&state, "Contract Doc".into()).expect("create");
    let n1 = add_node_impl(&state, doc_id, None, "Node".into(), "v1".into(), None).expect("add");

    let snap = get_workspace_snapshot_impl(&state).expect("snapshot");
    let snap_json = serde_json::to_value(&snap).expect("serialize snapshot");
    let obj = snap_json.as_object().expect("snapshot JSON object");
    for key in [
        "local_profile",
        "active_doc_id",
        "projected_tree",
        "review_digest",
        "checkpoint_baseline_heads",
        "study_mode",
        "local_listen_addr",
        "mdns_enabled",
    ] {
        assert!(
            obj.contains_key(key),
            "missing WorkspaceSnapshot key: {key}"
        );
    }
    assert_eq!(obj.len(), 8);

    // Blank rationale note returns EmptyRationaleNote without flushing pending debounced edits.
    edit_node_body_impl(&state, doc_id, n1, "v2 uncommitted".into()).expect("edit");
    let blank_cp = add_rationale_checkpoint_impl(&state, doc_id, None, None, "   \t  ".into())
        .expect_err("blank note rejected");
    assert_eq!(blank_cp.code, "EmptyRationaleNote");
    assert!(
        get_workspace_snapshot_impl(&state)
            .expect("snap")
            .projected_tree
            .expect("tree")
            .has_uncommitted_ops
    );

    // Backup export (`include_last_seen = true`) roundtrips cleanly.
    let backup_path = dir.path().join("backup.weft");
    let backup_str = backup_path.to_string_lossy().to_string();
    export_weft_archive_impl(&state, doc_id, backup_str.clone(), true).expect("backup export");

    let dir_restore = TempDir::new("weft-desktop-restore");
    let restore_state = AppState::bootstrap(
        dir_restore.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap restore");
    set_local_profile_impl(&restore_state, "Alice".into()).expect("restore profile");
    let restored_id = import_weft_archive_impl(&restore_state, backup_str).expect("import backup");
    assert_eq!(restored_id, doc_id);
    let restored_tree = get_workspace_snapshot_impl(&restore_state)
        .expect("restored snap")
        .projected_tree
        .expect("restored tree");
    assert_eq!(restored_tree.nodes[&n1].body, "v2 uncommitted");

    // All WeftError variants map to expected deterministic IpcError codes.
    let doc_uuid = DocumentId::new();
    let node_uuid = weft_core::NodeId::new();
    let all_variants = vec![
        (WeftError::WorkspaceInUse, "WorkspaceInUse", false),
        (WeftError::WorkspaceTooNew, "WorkspaceTooNew", false),
        (
            WeftError::DocumentNotFound(doc_uuid),
            "DocumentNotFound",
            true,
        ),
        (
            WeftError::DocumentAlreadyExists(doc_uuid),
            "DocumentAlreadyExists",
            true,
        ),
        (WeftError::NodeNotFound(node_uuid), "NodeNotFound", true),
        (WeftError::NodeTombstoned(node_uuid), "NodeTombstoned", true),
        (WeftError::InvalidParent(node_uuid), "InvalidParent", true),
        (
            WeftError::InvalidMoveCycle {
                node_id: node_uuid,
                target_parent: node_uuid,
            },
            "InvalidMoveCycle",
            true,
        ),
        (
            WeftError::InvalidOperation("document title cannot be blank".into()),
            "InvalidOperation",
            true,
        ),
        (
            WeftError::InvalidHeads {
                detail: "bad".into(),
            },
            "InvalidHeads",
            true,
        ),
        (WeftError::EmptyRationaleNote, "EmptyRationaleNote", true),
        (WeftError::MissingLocalProfile, "MissingLocalProfile", true),
        (WeftError::CrdtError("boom".into()), "CrdtError", false),
        (
            WeftError::PersistenceError {
                operation: "save_doc_bytes".into(),
                detail: "disk full".into(),
            },
            "PersistenceError",
            true,
        ),
        (
            WeftError::ArchiveDecodeError("corrupt".into()),
            "ArchiveDecodeError",
            true,
        ),
        (
            WeftError::UnsupportedArchiveVersion {
                found: 2,
                supported: 1,
            },
            "UnsupportedArchiveVersion",
            true,
        ),
        (
            WeftError::PeerUnreachable {
                endpoint: "127.0.0.1:9000".into(),
                detail: "refused".into(),
            },
            "PeerUnreachable",
            true,
        ),
        (
            WeftError::TransportInterrupted {
                endpoint: "127.0.0.1:9000".into(),
                partial_state_saved: false,
                detail: "eof".into(),
            },
            "TransportInterrupted",
            true,
        ),
        (
            WeftError::ProtocolError("bad frame".into()),
            "ProtocolError",
            true,
        ),
    ];
    assert_eq!(all_variants.len(), 19);
    for (weft_err, expected_code, expected_recoverable) in all_variants {
        let ipc = IpcError::from(&weft_err);
        assert_eq!(ipc.code, expected_code);
        assert_eq!(ipc.recoverable, expected_recoverable);
        assert!(!ipc.message.is_empty());
    }

    restore_state.shutdown();
    state.shutdown();
}

#[tokio::test]
async fn document_rename_and_local_delete_over_ipc_and_loopback_sync() {
    let dir_a = TempDir::new("weft-desktop-lifecycle-a");
    let dir_b = TempDir::new("weft-desktop-lifecycle-b");
    let loopback = || PeerAddress {
        host: "127.0.0.1".to_string(),
        port: 0,
    };
    let state_a = AppState::bootstrap(dir_a.path().to_path_buf(), loopback())
        .await
        .expect("bootstrap A");
    let state_b = AppState::bootstrap(dir_b.path().to_path_buf(), loopback())
        .await
        .expect("bootstrap B");
    set_local_profile_impl(&state_a, "Alice".into()).expect("profile A");
    set_local_profile_impl(&state_b, "Bob".into()).expect("profile B");
    let addr_a = state_a.listen().expect("listen A");
    let addr_b = state_b.listen().expect("listen B");

    // Rename on A, with a debounced body edit still pending.
    let doc_id = create_document_impl(&state_a, "Draft plan".into()).expect("create");
    let n1 =
        add_node_impl(&state_a, doc_id, None, "Scope".into(), "v1".into(), None).expect("add n1");
    edit_node_body_impl(&state_a, doc_id, n1, "v2 pending".into()).expect("pending edit");
    let stored = rename_document_impl(&state_a, doc_id, "  Final plan ".into()).expect("rename");
    assert_eq!(stored, "Final plan");
    let docs_a = list_documents_impl(&state_a).expect("list A");
    assert_eq!(docs_a[0].title, "Final plan");
    let tree_a = open_document_impl(&state_a, doc_id).expect("open A");
    assert_eq!(tree_a.nodes[&n1].body, "v2 pending");
    assert!(!tree_a.has_uncommitted_ops);

    // Blank titles are refused with a redacted, title-free message.
    let blank = rename_document_impl(&state_a, doc_id, "   ".into()).expect_err("blank");
    assert_eq!(blank.code, "InvalidOperation");
    assert_eq!(blank.message, "Document title cannot be blank.");
    let missing = DocumentId::new();
    let not_found =
        rename_document_impl(&state_a, missing, "Secret title".into()).expect_err("missing");
    assert_eq!(not_found.code, "DocumentNotFound");
    assert!(!not_found.message.contains("Secret title"));

    // The peer catalog and the peer's copy carry the new title.
    set_doc_shared_impl(&state_a, doc_id, true).expect("share A");
    let catalog = fetch_peer_catalog_impl(&state_b, addr_a.clone())
        .await
        .expect("catalog");
    assert_eq!(catalog[0].title, "Final plan");
    sync_with_peer_impl(&state_b, addr_a.clone(), doc_id)
        .await
        .expect("B pulls");
    assert_eq!(
        list_documents_impl(&state_b).unwrap()[0].title,
        "Final plan"
    );

    // Bob renames; Alice reviews it as one unreviewed item.
    rename_document_impl(&state_b, doc_id, "Team plan".into()).expect("B rename");
    set_doc_shared_impl(&state_b, doc_id, true).expect("share B");
    sync_with_peer_impl(&state_a, addr_b.clone(), doc_id)
        .await
        .expect("A pulls rename");
    let summary_a = list_documents_impl(&state_a).unwrap().remove(0);
    assert_eq!(summary_a.title, "Team plan");
    assert_eq!(
        summary_a.review_state,
        ReviewState::Unreviewed {
            unreviewed_change_count: 1
        }
    );
    open_document_impl(&state_a, doc_id).expect("reopen A");
    let digest = get_workspace_snapshot_impl(&state_a)
        .unwrap()
        .review_digest
        .expect("review digest");
    // Alice's frontier is still at creation, so the entry runs from the original title,
    // and both authors wrote the title inside the window.
    let rename = digest.document_rename.expect("document rename entry");
    assert_eq!(
        (rename.old_title.as_str(), rename.new_title.as_str()),
        ("Draft plan", "Team plan")
    );
    let mut labels: Vec<&str> = rename
        .contributors
        .iter()
        .map(|c| c.display_label.as_str())
        .collect();
    labels.sort_unstable();
    assert_eq!(labels, ["Alice", "Bob"]);
    assert!(rename.is_conflict);

    // Delete the open document on A with a debounced edit pending.
    edit_node_body_impl(&state_a, doc_id, n1, "v3 pending at delete".into()).expect("edit");
    delete_document_impl(&state_a, doc_id).expect("delete");
    let snapshot = get_workspace_snapshot_impl(&state_a).expect("snapshot after delete");
    assert_eq!(snapshot.active_doc_id, None);
    assert!(snapshot.projected_tree.is_none());
    assert!(list_documents_impl(&state_a).unwrap().is_empty());
    let doc_dir = dir_a.path().join("docs").join(doc_id.to_string());
    assert!(!doc_dir.exists());
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(
        !doc_dir.exists(),
        "a late debounce flush must not recreate the document"
    );

    // A no longer offers it; B keeps its copy.
    assert!(fetch_peer_catalog_impl(&state_b, addr_a.clone())
        .await
        .expect("catalog after delete")
        .is_empty());
    assert_eq!(list_documents_impl(&state_b).unwrap()[0].title, "Team plan");
    let again = delete_document_impl(&state_a, doc_id).expect_err("already deleted");
    assert_eq!(again.code, "DocumentNotFound");

    // Choosing Sync on it again re-downloads it as a fresh join.
    sync_with_peer_impl(&state_a, addr_b.clone(), doc_id)
        .await
        .expect("re-download");
    let rejoined = list_documents_impl(&state_a).unwrap().remove(0);
    assert_eq!(rejoined.title, "Team plan");
    assert_eq!(rejoined.review_state, ReviewState::Synced);

    state_a.shutdown();
    state_b.shutdown();
}

/// Stage 6e (`FR-035`, `TEST-058`): formatted bodies round-trip over IPC through the same debounced
/// auto-commit, invalid blocks come back as redacted `InvalidOperation` errors that quote nothing,
/// and a plain write cannot drop formatting.
#[tokio::test]
async fn rich_body_blocks_round_trip_with_debounce_and_redacted_errors() {
    let dir = TempDir::new("weft-desktop-rich");
    let state = AppState::bootstrap(
        dir.path().to_path_buf(),
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
    )
    .await
    .expect("bootstrap AppState");
    set_local_profile_impl(&state, "Alice".into()).expect("profile");
    let doc_id = create_document_impl(&state, "Rich".into()).expect("create");
    let n1 =
        add_node_impl(&state, doc_id, None, "Notes".into(), "plain".into(), None).expect("add n1");

    let blocks = vec![
        BodyBlock {
            block_type: BlockType::Heading,
            level: Some(2),
            parents: vec![],
            starts: None,
            spans: vec![InlineSpan {
                text: "Plan".into(),
                marks: InlineMarks::default(),
            }],
        },
        BodyBlock {
            block_type: BlockType::Paragraph,
            level: None,
            parents: vec![],
            starts: None,
            spans: vec![
                InlineSpan {
                    text: "see ".into(),
                    marks: InlineMarks::default(),
                },
                InlineSpan {
                    text: "docs".into(),
                    marks: InlineMarks {
                        bold: true,
                        link: Some("https://example.org/private-path".into()),
                        ..InlineMarks::default()
                    },
                },
            ],
        },
        BodyBlock {
            block_type: BlockType::Paragraph,
            level: None,
            parents: vec![ParentKind::TableCell],
            starts: Some(CellStart::Table),
            spans: vec![InlineSpan {
                text: "cell".into(),
                marks: InlineMarks::default(),
            }],
        },
    ];
    edit_node_body_blocks_impl(&state, doc_id, n1, blocks.clone(), None).expect("blocks");
    let pending = get_workspace_snapshot_impl(&state)
        .expect("snapshot")
        .projected_tree
        .expect("tree");
    assert!(pending.has_uncommitted_ops, "debounced like edit_node_body");
    assert_eq!(pending.nodes[&n1].body, "Plan\nsee docs\ncell");
    assert_eq!(pending.nodes[&n1].body_blocks.as_ref(), Some(&blocks));

    tokio::time::sleep(Duration::from_millis(900)).await;
    let flushed = get_workspace_snapshot_impl(&state)
        .expect("snapshot")
        .projected_tree
        .expect("tree");
    assert!(
        !flushed.has_uncommitted_ops,
        "auto-committed after the debounce"
    );
    assert_eq!(flushed.nodes[&n1].body_blocks.as_ref(), Some(&blocks));

    // The snapshot's JSON carries the blocks the frontend reads.
    let json = serde_json::to_value(&flushed.nodes[&n1]).expect("json");
    assert_eq!(json["body_blocks"][0]["type"], "heading");
    assert_eq!(json["body_blocks"][1]["spans"][1]["marks"]["bold"], true);
    assert_eq!(json["body_blocks"][1].get("starts"), None);
    assert_eq!(json["body_blocks"][2]["parents"][0], "table-cell");
    assert_eq!(json["body_blocks"][2]["starts"], "table");

    // A plain write would drop the formatting, so it is refused.
    let err = edit_node_body_impl(&state, doc_id, n1, "Plan".into()).expect_err("refused");
    assert_eq!(err.code, "InvalidOperation");
    assert!(err.message.contains("formatting"), "{}", err.message);

    // Invalid links and levels are refused with messages that quote nothing the user wrote.
    let mut bad_link = blocks.clone();
    bad_link[1].spans[1].marks.link = Some("javascript:alert('secret-canary')".into());
    let err = edit_node_body_blocks_impl(&state, doc_id, n1, bad_link, None).expect_err("bad link");
    assert_eq!(err.code, "InvalidOperation");
    assert!(err.recoverable);
    assert!(err.message.contains("mailto"), "{}", err.message);
    assert!(!err.message.contains("secret-canary"));
    let mut bad_level = blocks.clone();
    bad_level[0].level = Some(5);
    let err =
        edit_node_body_blocks_impl(&state, doc_id, n1, bad_level, None).expect_err("bad level");
    assert_eq!(err.message, "A heading needs a level from 1 to 3.");

    let after = get_workspace_snapshot_impl(&state)
        .expect("snapshot")
        .projected_tree
        .expect("tree");
    assert_eq!(
        after.nodes[&n1].body_blocks.as_ref(),
        Some(&blocks),
        "refused writes change nothing"
    );
    state.shutdown();
}

/// `FR-053`, `FR-054`, `TEST-075`: two computers change one number apart, the review asks about
/// it, and the version that is kept reaches both.
#[tokio::test]
async fn a_clash_is_reviewed_settled_and_synced_over_ipc() {
    let dir_a = TempDir::new("weft-desktop-clash-a");
    let dir_b = TempDir::new("weft-desktop-clash-b");
    let loopback = || PeerAddress {
        host: "127.0.0.1".to_string(),
        port: 0,
    };
    let state_a = AppState::bootstrap(dir_a.path().to_path_buf(), loopback())
        .await
        .expect("bootstrap A");
    let state_b = AppState::bootstrap(dir_b.path().to_path_buf(), loopback())
        .await
        .expect("bootstrap B");
    set_local_profile_impl(&state_a, "Alice".into()).expect("profile A");
    set_local_profile_impl(&state_b, "Bob".into()).expect("profile B");
    let addr_a = state_a.listen().expect("listen A");
    let addr_b = state_b.listen().expect("listen B");

    let doc_id = create_document_impl(&state_a, "Plan".into()).expect("create");
    let body = "Order 10 chairs.".to_string();
    let node = add_node_impl(&state_a, doc_id, None, "Notes".into(), body, None).expect("node");
    set_doc_shared_impl(&state_a, doc_id, true).expect("share A");
    sync_with_peer_impl(&state_b, addr_a.clone(), doc_id)
        .await
        .expect("B pulls");
    set_doc_shared_impl(&state_b, doc_id, true).expect("share B");
    for state in [&state_a, &state_b] {
        let digest = compute_digest_impl(state, doc_id, None).expect("digest");
        mark_reviewed_impl(state, doc_id, digest.target_heads).expect("reviewed");
    }

    edit_node_body_impl(&state_a, doc_id, node, "Order 15 chairs.".into()).expect("A edits");
    edit_node_body_impl(&state_b, doc_id, node, "Order 20 chairs.".into()).expect("B edits");
    // A digest commits what was typed.
    compute_digest_impl(&state_a, doc_id, None).expect("commit A");
    compute_digest_impl(&state_b, doc_id, None).expect("commit B");
    sync_with_peer_impl(&state_b, addr_a, doc_id)
        .await
        .expect("sync");

    let body = |state: &AppState| {
        let view = get_document_view_impl(state, doc_id).expect("view");
        view.projected_tree.nodes[&node].body.clone()
    };
    assert_eq!(body(&state_b), "Order 25 chairs.");
    let digest = compute_digest_impl(&state_b, doc_id, None).expect("digest");
    let clash = digest.entries[0].clashes[0].clone();
    let json = serde_json::to_value(&clash).expect("json");
    assert_eq!(json["kind"], "number");
    assert_eq!(json["versions"][1]["text"], "20");
    assert_eq!(json["versions"][1]["is_own"], true);
    assert_eq!(
        json["versions"][0]["contributors"][0]["display_label"],
        "Alice"
    );
    assert!(json.get("both").is_none());

    // The choice as the frontend sends it, with typing that still waits to be saved.
    let choice: ClashChoice = serde_json::from_str(r#"{ "Version": 0 }"#).expect("choice");
    let typed = "Order 25 chairs. And a table.".to_string();
    edit_node_body_impl(&state_b, doc_id, node, typed).expect("typing");
    settle_clash_impl(&state_b, doc_id, node, clash.id.clone(), choice).expect("settle");
    assert_eq!(body(&state_b), "Order 15 chairs. And a table.");
    let digest = compute_digest_impl(&state_b, doc_id, None).expect("digest");
    assert!(digest.entries.iter().all(|entry| entry.clashes.is_empty()));

    let again = settle_clash_impl(&state_b, doc_id, node, clash.id, choice).expect_err("settled");
    assert_eq!(again.code, "InvalidOperation");
    assert_eq!(
        again.message,
        "These words have changed since the review opened."
    );

    sync_with_peer_impl(&state_a, addr_b, doc_id)
        .await
        .expect("A pulls");
    assert_eq!(body(&state_a), "Order 15 chairs. And a table.");
    let digest = compute_digest_impl(&state_a, doc_id, None).expect("digest");
    assert!(digest.entries.iter().all(|entry| entry.clashes.is_empty()));

    state_a.shutdown();
    state_b.shutdown();
}
