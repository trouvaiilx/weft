use automerge::transaction::{CommitOptions, Transactable};
use automerge::{ActorId, Author, AutoCommit, ChangeHash, ObjType, ReadDoc, ROOT};
use weft_core::{DocumentId, WeftDocument, WeftError};

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn actor_with_prefix(b0: u8, b1: u8, b2: u8, b3: u8) -> ActorId {
    let mut bytes = [0x99u8; 16];
    bytes[0] = b0;
    bytes[1] = b1;
    bytes[2] = b2;
    bytes[3] = b3;
    ActorId::from(bytes)
}

fn sync_docs(a: &mut WeftDocument, b: &mut WeftDocument) {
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
    panic!("sync_docs failed to converge within 128 rounds");
}

fn sync_with_raw_automerge(weft: &mut WeftDocument, raw: &mut AutoCommit) {
    use automerge::sync::SyncDoc;
    let mut weft_state = automerge::sync::State::new();
    let mut raw_state = automerge::sync::State::new();
    for _ in 0..128 {
        let msg_w = weft.generate_sync_message(&mut weft_state);
        let sent_w = msg_w.is_some();
        if let Some(bytes) = msg_w {
            let msg = automerge::sync::Message::decode(&bytes).expect("decode sync msg");
            raw.sync()
                .receive_sync_message(&mut raw_state, msg)
                .expect("raw receive");
        }

        let msg_r = raw.sync().generate_sync_message(&mut raw_state);
        let sent_r = msg_r.is_some();
        if let Some(msg) = msg_r {
            weft.receive_sync_message(&mut weft_state, &msg.encode())
                .expect("weft receive");
        }

        if !sent_w && !sent_r {
            return;
        }
    }
    panic!("sync_with_raw_automerge failed to converge");
}

#[test]
fn validate_heads_rejects_unknown_hash_across_all_history_apis() {
    let doc_id = DocumentId::new();
    let mut doc = WeftDocument::create_document(doc_id, actor(0x11), "Head Guard").expect("create");
    let _n1 = doc
        .add_node(None, "Intro".into(), "body".into(), None)
        .expect("add n1");
    let valid_heads = doc.flush_commit().expect("flush");
    let bogus = ChangeHash([0xAB; 32]);
    let mixed = vec![valid_heads[0], bogus];

    assert!(matches!(
        doc.project_tree(Some(&[bogus])).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
    assert!(matches!(
        doc.project_tree(Some(&mixed)).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));

    assert!(matches!(
        doc.get_checkpoints(Some(&[bogus])).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
    assert!(matches!(
        doc.get_checkpoints(Some(&mixed)).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));

    assert!(matches!(
        doc.add_rationale_checkpoint(&[bogus], &valid_heads, "note".into(), 1_000)
            .unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
    assert!(matches!(
        doc.add_rationale_checkpoint(&valid_heads, &[bogus], "note".into(), 1_000)
            .unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));

    assert!(matches!(
        doc.changes_between(&[bogus], &valid_heads).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
    assert!(matches!(
        doc.changes_between(&valid_heads, &[bogus]).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));

    assert!(matches!(
        doc.compute_digest(&[bogus], &valid_heads, &[]).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
    assert!(matches!(
        doc.compute_digest(&valid_heads, &[bogus], &[]).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
    assert!(matches!(
        doc.compute_digest(&valid_heads, &mixed, &[]).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));
}

#[test]
fn rationale_checkpoint_validation_timestamps_and_historical_list_range_at() {
    let doc_id = DocumentId::new();
    let mut doc =
        WeftDocument::create_document(doc_id, actor(0x11), "Checkpoints").expect("create");
    let h0 = doc.last_committed_heads().to_vec();

    let n1 = doc
        .add_node(None, "Section 1".into(), "v1".into(), None)
        .expect("add n1");
    let h1 = doc.flush_commit().expect("flush 1");

    // Reject empty and whitespace-only notes without mutating heads.
    for blank in ["", "   ", "\n\t\r "] {
        let err = doc
            .add_rationale_checkpoint(&h0, &h1, blank.into(), 1_765_000_000_999)
            .expect_err("blank note must fail");
        assert!(matches!(err, WeftError::EmptyRationaleNote));
        assert_eq!(doc.last_committed_heads(), h1.as_slice());
        assert_eq!(doc.heads(), h1);
    }

    // Leave an uncommitted edit pending; add_rationale_checkpoint must flush it cleanly
    // before committing the checkpoint and refresh last_committed_heads afterward.
    doc.edit_node_body(n1, "v2").expect("edit n1 uncommitted");
    assert!(doc.project_tree(None).expect("live").has_uncommitted_ops);

    let created_ms_1 = 1_765_000_001_789i64;
    let cp1 = doc
        .add_rationale_checkpoint(&h0, &h1, "  Added initial section  \n".into(), created_ms_1)
        .expect("add cp1");
    assert!(
        !doc.project_tree(None)
            .expect("post cp1")
            .has_uncommitted_ops,
        "add_rationale_checkpoint must flush and clear pending_ops"
    );
    let h_after_cp1 = doc.last_committed_heads().to_vec();
    assert_eq!(h_after_cp1, doc.heads());
    assert_ne!(h_after_cp1, h1);

    // Verify Automerge Change::timestamp() uses Unix seconds (`created_at_ms / 1000`),
    // while CheckpointRecord retains exact millisecond precision (`created_at_ms`).
    let cp1_changes = doc.changes_between(&h1, &h_after_cp1).expect("cp1 changes");
    let cp1_commit = cp1_changes.last().expect("checkpoint commit");
    assert_eq!(cp1_commit.timestamp(), created_ms_1 / 1000);

    // Second checkpoint later in history.
    doc.rename_node(n1, "Section 1 Final".into())
        .expect("rename n1");
    let h2 = doc.flush_commit().expect("flush 2");
    let created_ms_2 = 1_765_000_010_250i64;
    let cp2 = doc
        .add_rationale_checkpoint(&h1, &h2, "Clarified heading".into(), created_ms_2)
        .expect("add cp2");
    let h_after_cp2 = doc.last_committed_heads().to_vec();

    // get_checkpoints(None) returns both checkpoints sorted by (created_at_ms, id).
    let all_cps = doc.get_checkpoints(None).expect("get_checkpoints(None)");
    assert_eq!(all_cps.len(), 2);
    assert_eq!(all_cps[0].id, cp1);
    assert_eq!(all_cps[0].author_actor, doc.actor_id_hex());
    assert_eq!(all_cps[0].start_heads, h0);
    assert_eq!(all_cps[0].end_heads, h1);
    assert_eq!(all_cps[0].note, "Added initial section");
    assert_eq!(all_cps[0].created_at_ms, created_ms_1);

    assert_eq!(all_cps[1].id, cp2);
    assert_eq!(all_cps[1].start_heads, h1);
    assert_eq!(all_cps[1].end_heads, h2);
    assert_eq!(all_cps[1].note, "Clarified heading");
    assert_eq!(all_cps[1].created_at_ms, created_ms_2);

    // Historical reads via list_range_at respect snapshot bounds.
    let at_h1 = doc
        .get_checkpoints(Some(&h1))
        .expect("checkpoints at h1 (before cp1)");
    assert!(at_h1.is_empty());

    let at_cp1 = doc
        .get_checkpoints(Some(&h_after_cp1))
        .expect("checkpoints at h_after_cp1");
    assert_eq!(at_cp1, vec![all_cps[0].clone()]);

    let at_cp2 = doc
        .get_checkpoints(Some(&h_after_cp2))
        .expect("checkpoints at h_after_cp2");
    assert_eq!(at_cp2, all_cps);

    // Synced peer reproduces exact historical and current checkpoints.
    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor(0x22));
    sync_docs(&mut doc, &mut peer_b);
    assert_eq!(
        peer_b.get_checkpoints(Some(&h_after_cp1)).expect("b cp1"),
        vec![all_cps[0].clone()]
    );
    assert_eq!(peer_b.get_checkpoints(None).expect("b all"), all_cps);
}

#[test]
fn changes_between_across_diverged_branches_returns_strict_set_difference() {
    let doc_id = DocumentId::new();
    let mut peer_a =
        WeftDocument::create_document(doc_id, actor(0x11), "DAG Divergence").expect("create A");
    let root_node = peer_a
        .add_node(None, "Root".into(), "base".into(), None)
        .expect("add root");
    let h0 = peer_a.flush_commit().expect("H0");

    // Peer C branches off H0 before Peer A makes A1, A2.
    let mut peer_c = WeftDocument::empty_for_sync(doc_id, actor(0x33));
    sync_docs(&mut peer_a, &mut peer_c);
    assert_eq!(peer_c.last_committed_heads(), h0.as_slice());

    // Peer A makes A1, A2 -> H_A
    let a_node = peer_a
        .add_node(None, "Peer A Node".into(), "from A".into(), Some(root_node))
        .expect("A1");
    let _a1 = peer_a.flush_commit().expect("flush A1");
    peer_a
        .rename_node(a_node, "Peer A Node v2".into())
        .expect("A2");
    let h_a = peer_a.flush_commit().expect("H_A");

    // Peer B joins from Peer A at H_A.
    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor(0x22));
    sync_docs(&mut peer_a, &mut peer_b);
    assert_eq!(peer_b.last_committed_heads(), h_a.as_slice());

    // Peer C offline creates C1, C2 -> H_C (concurrent with H_A).
    let c_node = peer_c
        .add_node(None, "Peer C Node".into(), "from C".into(), Some(root_node))
        .expect("C1");
    let c1_heads = peer_c.flush_commit().expect("flush C1");
    peer_c.edit_node_body(c_node, "from C updated").expect("C2");
    let h_c = peer_c.flush_commit().expect("H_C");

    // Peer B syncs with Peer C -> merged frontier H_AC = [H_A, H_C] (or merged).
    sync_docs(&mut peer_b, &mut peer_c);
    let h_ac = peer_b.heads();

    // Add a post-target commit on Peer B to confirm upper bound exclusion too.
    peer_b
        .rename_node(root_node, "Post Target".into())
        .expect("post target");
    let _h_latest = peer_b.flush_commit().expect("flush post target");

    let delta = peer_b
        .changes_between(&h_a, &h_ac)
        .expect("changes_between H_A..H_AC");
    let delta_hashes: Vec<ChangeHash> = delta.iter().map(|c| c.hash()).collect();

    // Must contain strictly C1 and C2 (authored by 0x33), zero pre-join H_A commits, zero post-target commits.
    assert_eq!(delta.len(), 2);
    assert!(delta.iter().all(|c| c.actor_id() == &actor(0x33)));
    assert!(delta_hashes.contains(&c1_heads[0]));
    assert!(delta_hashes.contains(&h_c[0]));

    // Identical start and end heads return empty delta.
    let empty_delta = peer_b.changes_between(&h_a, &h_a).expect("same heads");
    assert!(empty_delta.is_empty());
}

#[test]
fn actor_directory_collision_disambiguation_and_unknown_actor_with_synthetic_author() {
    let doc_id = DocumentId::new();
    let local_actor = actor(0x01);
    let sam_1 = actor(0x11);
    let sam_2 = actor(0x22);
    let alice_1 = actor_with_prefix(0xAA, 0xBB, 0xCC, 0x11);
    let alice_2 = actor_with_prefix(0xAA, 0xBB, 0xCC, 0x22);
    let unknown_actor = actor(0x7F);

    let mut doc =
        WeftDocument::create_document(doc_id, local_actor.clone(), "Actors").expect("create");
    doc.upsert_actor("Reviewer", 100).expect("upsert local");
    let n_shared = doc
        .add_node(None, "Shared".into(), "init".into(), None)
        .expect("add shared");
    let n_prefix = doc
        .add_node(None, "Prefix".into(), "init".into(), Some(n_shared))
        .expect("add prefix");
    let n_unknown = doc
        .add_node(None, "Unknown Target".into(), "init".into(), Some(n_prefix))
        .expect("add unknown target");
    let h_seen = doc.flush_commit().expect("flush h_seen");

    // Peer sam_1 ("Sam") and sam_2 ("  sam ") collide after Unicode trim + lowercase normalization.
    let mut r_sam1 =
        WeftDocument::open_document(doc_id, &doc.save(), sam_1.clone()).expect("open sam1");
    r_sam1.upsert_actor("Sam", 1_000).expect("upsert Sam");
    r_sam1
        .edit_node_body(n_shared, "sam1 edit")
        .expect("sam1 edit");
    r_sam1.flush_commit().expect("flush sam1");

    let mut r_sam2 =
        WeftDocument::open_document(doc_id, &doc.save(), sam_2.clone()).expect("open sam2");
    r_sam2
        .upsert_actor("  sam ", 2_000)
        .expect("upsert padded sam");
    r_sam2
        .rename_node(n_shared, "Shared by Sam2".into())
        .expect("sam2 rename");
    r_sam2.flush_commit().expect("flush sam2");

    // Peers alice_1 and alice_2 share their first 6 hex chars (`aabbcc`) and share normalized name `"Alice\u{00A0}Chen"` vs `"alice  chen"`.
    let mut r_alice1 =
        WeftDocument::open_document(doc_id, &doc.save(), alice_1.clone()).expect("open a1");
    r_alice1
        .upsert_actor("Alice\u{00A0}Chen", 3_000)
        .expect("upsert a1");
    r_alice1
        .edit_node_body(n_prefix, "a1 edit")
        .expect("a1 edit");
    r_alice1.flush_commit().expect("flush a1");

    let mut r_alice2 =
        WeftDocument::open_document(doc_id, &doc.save(), alice_2.clone()).expect("open a2");
    r_alice2
        .upsert_actor("alice  chen", 4_000)
        .expect("upsert a2");
    r_alice2
        .rename_node(n_prefix, "Prefix a2".into())
        .expect("a2 rename");
    r_alice2.flush_commit().expect("flush a2");

    // External Automerge peer with NO entry in `actors` AND synthetic `Change::author()` bytes.
    // Note: `.with_author(...)` generates a fresh random actor in automerge 0.12.0, so `.with_actor(...)`
    // is chained afterward to keep `unknown_actor` paired with the synthetic `Author` footer.
    let mut raw_ext = AutoCommit::load(&doc.save())
        .expect("load raw")
        .with_author(Some(Author::from(b"SyntheticAuthorHeader".to_vec())))
        .with_actor(unknown_actor.clone());
    let nodes_obj = match raw_ext.get(ROOT, "nodes").expect("get nodes") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("expected nodes map, got {other:?}"),
    };
    let node_obj = match raw_ext
        .get(&nodes_obj, n_unknown.to_string())
        .expect("get n_unknown")
    {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("expected node map, got {other:?}"),
    };
    raw_ext
        .put(&node_obj, "title", "Updated Externally")
        .expect("put external title");
    raw_ext
        .commit_with(CommitOptions::default().with_time(1_765_000_050))
        .expect("commit raw");
    let ext_change = raw_ext.get_last_local_change().expect("last change");
    assert_eq!(
        ext_change.author().map(|a| a.as_bytes().to_vec()),
        Some(b"SyntheticAuthorHeader".to_vec())
    );

    sync_docs(&mut doc, &mut r_sam1);
    sync_docs(&mut doc, &mut r_sam2);
    sync_docs(&mut doc, &mut r_alice1);
    sync_docs(&mut doc, &mut r_alice2);
    sync_with_raw_automerge(&mut doc, &mut raw_ext);

    let target_heads = doc.heads();
    let digest = doc
        .compute_digest(&h_seen, &target_heads, &[local_actor])
        .expect("compute digest");

    // 1. Check Sam collision disambiguation.
    let shared_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_shared)
        .expect("n_shared entry");
    assert_eq!(shared_entry.contributors.len(), 2);
    let c_sam1 = shared_entry
        .contributors
        .iter()
        .find(|c| c.actor_id_hex == sam_1.to_hex_string())
        .expect("sam1 contributor");
    let c_sam2 = shared_entry
        .contributors
        .iter()
        .find(|c| c.actor_id_hex == sam_2.to_hex_string())
        .expect("sam2 contributor");
    assert!(!c_sam1.is_unknown_actor);
    assert!(!c_sam2.is_unknown_actor);
    assert_eq!(c_sam1.short_id, "111111");
    assert_eq!(c_sam2.short_id, "222222");
    assert_eq!(c_sam1.display_label, "Sam (111111)");
    assert_eq!(c_sam2.display_label, "sam (222222)");

    // 2. Check short_id prefix extension beyond 6 hex chars + whitespace collapse collision.
    let prefix_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_prefix)
        .expect("n_prefix entry");
    assert_eq!(prefix_entry.contributors.len(), 2);
    let c_a1 = prefix_entry
        .contributors
        .iter()
        .find(|c| c.actor_id_hex == alice_1.to_hex_string())
        .expect("alice1");
    let c_a2 = prefix_entry
        .contributors
        .iter()
        .find(|c| c.actor_id_hex == alice_2.to_hex_string())
        .expect("alice2");
    assert_eq!(c_a1.short_id, "aabbcc11");
    assert_eq!(c_a2.short_id, "aabbcc22");
    assert_ne!(c_a1.display_label, c_a2.display_label);
    assert!(c_a1.display_label.ends_with("(aabbcc11)"));
    assert!(c_a2.display_label.ends_with("(aabbcc22)"));

    // 3. Check missing actor fallback ignores synthetic Change::author() bytes.
    let unknown_entry = digest
        .entries
        .iter()
        .find(|e| e.node_id == n_unknown)
        .expect("n_unknown entry");
    assert_eq!(unknown_entry.contributors.len(), 1);
    let c_unk = &unknown_entry.contributors[0];
    assert!(c_unk.is_unknown_actor);
    assert_eq!(c_unk.short_id, "7f7f7f");
    assert_eq!(c_unk.display_label, "Unknown actor (7f7f7f)");
    assert_eq!(c_unk.latest_timestamp_ms, Some(1_765_000_050_000));
    assert!(!c_unk.display_label.contains("SyntheticAuthorHeader"));
}
