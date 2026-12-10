use std::collections::BTreeSet;

use automerge::{ActorId, AutoCommit, ChangeHash, ObjType, ReadDoc, ROOT};
use weft_core::{
    DocumentId, JitterSource, NodeId, ProjectedTree, ProjectionAnomaly, WeftDocument, WeftError,
};

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

#[derive(Debug, Clone, Copy)]
struct FixedJitter(u16);

impl JitterSource for FixedJitter {
    fn next_u16(&mut self) -> u16 {
        self.0
    }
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

fn assert_tree_invariants(tree: &ProjectedTree) {
    for id in tree.nodes.keys() {
        assert!(!tree.tombstones.contains_key(id));
    }

    let mut prev_root: Option<(&str, NodeId)> = None;
    for &root_id in &tree.roots {
        let node = &tree.nodes[&root_id];
        assert_eq!(node.parent_id, None);
        if let Some(prev) = prev_root {
            assert!(prev < (node.order_key.as_str(), root_id));
        }
        prev_root = Some((node.order_key.as_str(), root_id));
    }

    let mut reachable = BTreeSet::new();
    let mut stack = tree.roots.clone();
    while let Some(id) = stack.pop() {
        assert!(reachable.insert(id), "duplicate visit to {id}");
        let node = &tree.nodes[&id];
        let mut prev_child: Option<(&str, NodeId)> = None;
        for &cid in &node.children {
            let child = &tree.nodes[&cid];
            assert_eq!(child.parent_id, Some(id));
            if let Some(prev) = prev_child {
                assert!(prev < (child.order_key.as_str(), cid));
            }
            prev_child = Some((child.order_key.as_str(), cid));
            stack.push(cid);
        }
    }

    let all_live: BTreeSet<NodeId> = tree.nodes.keys().copied().collect();
    assert_eq!(reachable, all_live);
}

#[test]
fn create_document_validates_title_and_initializes_genesis_commit() {
    let doc_id = DocumentId::new();
    let err_blank = WeftDocument::create_document(doc_id, actor(0x01), "   \n\t ")
        .expect_err("blank title must fail");
    assert!(matches!(err_blank, WeftError::InvalidOperation(_)));

    let doc = WeftDocument::create_document(doc_id, actor(0x01), "  Architecture Notes  ")
        .expect("create document");
    assert_eq!(doc.doc_id(), doc_id);
    assert_eq!(doc.title().expect("title"), "Architecture Notes");
    assert_eq!(doc.last_committed_heads().len(), 1);

    let tree = doc.project_tree(None).expect("empty projection");
    assert!(!tree.has_uncommitted_ops);
    assert!(tree.roots.is_empty());
    assert!(tree.nodes.is_empty());
    assert!(tree.tombstones.is_empty());
    assert!(tree.anomalies.is_empty());
    assert_eq!(tree.heads.len(), 1);
}

#[test]
fn empty_for_sync_avoids_genesis_root_conflicts_and_open_document_roundtrips() {
    let doc_id = DocumentId::new();
    let mut peer_a =
        WeftDocument::create_document(doc_id, actor(0x11), "Shared Spec").expect("create peer_a");
    let root_a = peer_a
        .add_node(None, "Intro".into(), "Initial text".into(), None)
        .expect("add node on A");
    peer_a.flush_commit().expect("flush A");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor(0x22));
    assert!(peer_b.last_committed_heads().is_empty());
    assert!(
        peer_b.title().is_err(),
        "uninitialized empty_for_sync has no title"
    );

    // Raw Automerge ROOT on empty_for_sync must NOT pre-create `nodes` / `actors` / `checkpoints`.
    let raw_before = AutoCommit::load(&peer_b.save()).expect("load raw empty_for_sync");
    assert_eq!(raw_before.keys(ROOT).count(), 0);

    sync_docs(&mut peer_a, &mut peer_b);
    assert_eq!(peer_b.title().expect("synced title"), "Shared Spec");
    assert_eq!(peer_b.last_committed_heads(), peer_a.last_committed_heads());

    // Both peers add children concurrently after sync without splitting `nodes` ObjId.
    let child_b = peer_b
        .add_node(Some(root_a), "From B".into(), "B body".into(), None)
        .expect("add child on B");
    peer_b.flush_commit().expect("flush B");
    sync_docs(&mut peer_a, &mut peer_b);

    let tree_a = peer_a.project_tree(None).expect("tree A");
    let tree_b = peer_b.project_tree(None).expect("tree B");
    assert_eq!(tree_a, tree_b);
    assert!(tree_a.nodes.contains_key(&root_a));
    assert!(tree_a.nodes.contains_key(&child_b));

    // Persistence roundtrip via save + open_document
    let bytes = peer_a.save();
    let reopened =
        WeftDocument::open_document(doc_id, &bytes, actor(0x33)).expect("open saved doc");
    assert_eq!(
        reopened.last_committed_heads(),
        peer_a.last_committed_heads()
    );
    assert_eq!(reopened.project_tree(None).expect("reopened tree"), tree_a);
}

#[test]
fn upsert_actor_rejects_blank_name_and_preserves_first_seen_ms() {
    let doc_id = DocumentId::new();
    let mut doc = WeftDocument::create_document(doc_id, actor(0xAA), "Actor Doc").expect("create");

    let blank_err = doc
        .upsert_actor("   ", 1000)
        .expect_err("blank display_name rejected");
    assert!(matches!(blank_err, WeftError::InvalidOperation(_)));

    doc.upsert_actor("  Alice  ", 1_000)
        .expect("initial upsert");
    doc.upsert_actor("Alice Chen", 2_500)
        .expect("update display name");
    let bytes = doc.save();

    let raw = AutoCommit::load(&bytes).expect("load raw");
    let actors_obj = match raw.get(ROOT, "actors").expect("get actors") {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("unexpected actors root: {other:?}"),
    };
    let actor_obj = match raw
        .get(&actors_obj, doc.actor_id_hex())
        .expect("get actor entry")
    {
        Some((automerge::Value::Object(ObjType::Map), id)) => id,
        other => panic!("unexpected actor entry: {other:?}"),
    };
    let name = raw
        .get(&actor_obj, "display_name")
        .expect("get display_name")
        .and_then(|(v, _)| v.as_str().map(ToOwned::to_owned));
    let first_seen = raw
        .get(&actor_obj, "first_seen_ms")
        .expect("get first_seen_ms")
        .and_then(|(v, _)| v.as_i64());
    let updated_at = raw
        .get(&actor_obj, "updated_at_ms")
        .expect("get updated_at_ms")
        .and_then(|(v, _)| v.as_i64());

    assert_eq!(name.as_deref(), Some("Alice Chen"));
    assert_eq!(first_seen, Some(1_000));
    assert_eq!(updated_at, Some(2_500));
}

#[test]
fn crud_add_edit_rename_and_delete_subtree_behavior() {
    let doc_id = DocumentId::new();
    let mut doc = WeftDocument::create_document(doc_id, actor(0x01), "CRUD Doc").expect("create");

    let p = doc
        .add_node(None, "Parent".into(), "line1\r\nline2".into(), None)
        .expect("add P");
    let c = doc
        .add_node(Some(p), "Child".into(), "c body".into(), None)
        .expect("add C");
    let g = doc
        .add_node(Some(c), "Grandchild".into(), "g body".into(), None)
        .expect("add G");
    doc.flush_commit().expect("flush");

    let tree = doc.project_tree(None).expect("tree");
    assert_eq!(tree.nodes[&p].body, "line1\nline2");
    assert_eq!(tree.nodes[&p].children, vec![c]);
    assert_eq!(tree.nodes[&c].children, vec![g]);

    // edit_node_body normalizes CRLF -> LF and preserves structural metadata
    doc.edit_node_body(c, "updated\r\ncontent\r\nhere")
        .expect("edit body");
    let tree = doc.project_tree(None).expect("tree after edit");
    assert_eq!(tree.nodes[&c].body, "updated\ncontent\nhere");
    assert_eq!(tree.nodes[&c].title, "Child");
    assert_eq!(tree.nodes[&c].parent_id, Some(p));
    assert_eq!(tree.nodes[&c].children, vec![g]);
    doc.flush_commit().expect("flush edit");

    // rename_node: blank rejected, unchanged skips without pending ops, changed updates title only
    let blank_rename = doc
        .rename_node(p, "   ".into())
        .expect_err("blank rename rejected");
    assert!(matches!(blank_rename, WeftError::InvalidOperation(_)));

    let heads_before_noop = doc.last_committed_heads().to_vec();
    doc.rename_node(p, "  Parent  ".into())
        .expect("unchanged rename is no-op");
    let tree_noop = doc.project_tree(None).expect("tree after noop rename");
    assert!(
        !tree_noop.has_uncommitted_ops,
        "unchanged rename must not mutate CRDT state"
    );
    assert_eq!(doc.last_committed_heads(), heads_before_noop.as_slice());

    doc.rename_node(p, "Renamed Parent".into())
        .expect("rename P");
    let tree_renamed = doc.project_tree(None).expect("tree after rename");
    assert_eq!(tree_renamed.nodes[&p].title, "Renamed Parent");
    assert_eq!(tree_renamed.nodes[&p].body, "line1\nline2");
    assert_eq!(tree_renamed.nodes[&p].children, vec![c]);

    // delete_node_subtree cascades across visible subtree and preserves tombstones
    doc.delete_node_subtree(p).expect("delete P subtree");
    let tree_deleted = doc.project_tree(None).expect("tree after delete");
    assert!(tree_deleted.roots.is_empty());
    assert!(tree_deleted.nodes.is_empty());
    assert!(tree_deleted.tombstones.contains_key(&p));
    assert!(tree_deleted.tombstones.contains_key(&c));
    assert!(tree_deleted.tombstones.contains_key(&g));
    assert_eq!(tree_deleted.tombstones[&c].last_parent_id, Some(p));
    assert_eq!(tree_deleted.tombstones[&g].last_parent_id, Some(c));

    // Mutating a tombstoned or missing node returns NodeTombstoned / NodeNotFound
    assert!(matches!(
        doc.edit_node_body(c, "nope").unwrap_err(),
        WeftError::NodeTombstoned(id) if id == c
    ));
    assert!(matches!(
        doc.rename_node(g, "nope".into()).unwrap_err(),
        WeftError::NodeTombstoned(id) if id == g
    ));
    assert!(matches!(
        doc.delete_node_subtree(p).unwrap_err(),
        WeftError::NodeTombstoned(id) if id == p
    ));
    assert!(matches!(
        doc.add_node(Some(p), "under dead".into(), String::new(), None)
            .unwrap_err(),
        WeftError::NodeTombstoned(id) if id == p
    ));

    let missing = NodeId::new();
    assert!(matches!(
        doc.edit_node_body(missing, "x").unwrap_err(),
        WeftError::NodeNotFound(id) if id == missing
    ));
}

#[test]
fn move_node_guards_cycles_and_normalizes_tied_order_keys() {
    let doc_id = DocumentId::new();
    let mut doc = WeftDocument::create_document(doc_id, actor(0x01), "Move Doc").expect("create");
    let mut fixed = FixedJitter(0);

    let a = doc
        .add_node_with_jitter(None, "A".into(), "body A".into(), None, &mut fixed)
        .expect("add A");
    let a1 = doc
        .add_node_with_jitter(Some(a), "A1".into(), "body A1".into(), None, &mut fixed)
        .expect("add A1");
    let b = doc
        .add_node_with_jitter(None, "B".into(), "body B".into(), Some(a), &mut fixed)
        .expect("add B");
    doc.flush_commit().expect("flush");

    // Local self/descendant cycle guards reject without mutating CRDT
    assert!(matches!(
        doc.move_node(a, Some(a), None).unwrap_err(),
        WeftError::InvalidMoveCycle { node_id, target_parent } if node_id == a && target_parent == a
    ));
    assert!(matches!(
        doc.move_node(a, Some(a1), None).unwrap_err(),
        WeftError::InvalidMoveCycle { node_id, target_parent } if node_id == a && target_parent == a1
    ));
    // after_sibling == node_id rejected with InvalidOperation
    assert!(matches!(
        doc.move_node(a, None, Some(a)).unwrap_err(),
        WeftError::InvalidOperation(_)
    ));
    // after_sibling under wrong parent rejected with InvalidParent
    assert!(matches!(
        doc.move_node(b, None, Some(a1)).unwrap_err(),
        WeftError::InvalidParent(id) if id == a1
    ));
    assert!(!doc.project_tree(None).expect("tree").has_uncommitted_ops);

    // Valid move reparents A (with A1) under B
    doc.move_node(a, Some(b), None).expect("move A under B");
    let moved_tree = doc.project_tree(None).expect("moved tree");
    assert_eq!(moved_tree.roots, vec![b]);
    assert_eq!(moved_tree.nodes[&b].children, vec![a]);
    assert_eq!(moved_tree.nodes[&a].parent_id, Some(b));
    assert_eq!(moved_tree.nodes[&a].children, vec![a1]);

    // Create two tied siblings under B via concurrent offline FixedJitter(0) inserts
    doc.flush_commit().expect("flush before fork");
    let mut peer2 =
        WeftDocument::open_document(doc_id, &doc.save(), actor(0x02)).expect("open peer2");
    let t1 = doc
        .add_node_with_jitter(Some(b), "T1".into(), String::new(), Some(a), &mut fixed)
        .expect("add T1 on peer1");
    let t2 = peer2
        .add_node_with_jitter(Some(b), "T2".into(), String::new(), Some(a), &mut fixed)
        .expect("add T2 on peer2");
    doc.flush_commit().expect("flush peer1");
    peer2.flush_commit().expect("flush peer2");
    sync_docs(&mut doc, &mut peer2);

    let tied_tree = doc.project_tree(None).expect("tied tree");
    assert_eq!(
        tied_tree.nodes[&t1].order_key,
        tied_tree.nodes[&t2].order_key
    );
    let first_tied = tied_tree.nodes[&b].children[1];
    let second_tied = tied_tree.nodes[&b].children[2];

    // Moving A1 under B after first_tied splits the tied run cleanly!
    doc.move_node(a1, Some(b), Some(first_tied))
        .expect("move A1 between tied siblings");
    let normalized = doc.project_tree(None).expect("normalized tree");
    assert_tree_invariants(&normalized);
    assert_eq!(
        normalized.nodes[&b].children,
        vec![a, first_tied, a1, second_tied]
    );
    assert!(normalized.nodes[&first_tied].order_key < normalized.nodes[&a1].order_key);
    assert!(normalized.nodes[&a1].order_key < normalized.nodes[&second_tied].order_key);
}

#[test]
fn reorder_node_guards_invalid_bounds_writes_single_key_and_normalizes_ties() {
    let doc_id = DocumentId::new();
    let mut doc =
        WeftDocument::create_document(doc_id, actor(0x01), "Reorder Doc").expect("create");
    let s1 = doc
        .add_node(None, "S1".into(), String::new(), None)
        .expect("S1");
    let s2 = doc
        .add_node(None, "S2".into(), String::new(), Some(s1))
        .expect("S2");
    let s3 = doc
        .add_node(None, "S3".into(), String::new(), Some(s2))
        .expect("S3");
    let other_parent_child = doc
        .add_node(Some(s1), "Child".into(), String::new(), None)
        .expect("Child");
    doc.flush_commit().expect("flush");

    // Guard invalid bounds
    assert!(matches!(
        doc.reorder_node(s3, Some(s3), None).unwrap_err(),
        WeftError::InvalidOperation(_)
    ));
    assert!(matches!(
        doc.reorder_node(s3, None, Some(s3)).unwrap_err(),
        WeftError::InvalidOperation(_)
    ));
    assert!(matches!(
        doc.reorder_node(s3, Some(s2), Some(s1)).unwrap_err(),
        WeftError::InvalidOperation(_)
    ));
    assert!(matches!(
        doc.reorder_node(s3, Some(s1), Some(s1)).unwrap_err(),
        WeftError::InvalidOperation(_)
    ));
    assert!(matches!(
        doc.reorder_node(s3, Some(other_parent_child), Some(s2))
            .unwrap_err(),
        WeftError::InvalidParent(id) if id == other_parent_child
    ));

    // Normal reorder of S3 between S1 and S2 mutates ONLY S3.order_key (`AC-010`)
    let before = doc.project_tree(None).expect("before");
    let s1_key_before = before.nodes[&s1].order_key.clone();
    let s2_key_before = before.nodes[&s2].order_key.clone();

    doc.reorder_node(s3, Some(s1), Some(s2))
        .expect("reorder S3 between S1 and S2");
    let after = doc.project_tree(None).expect("after");
    assert_eq!(after.roots, vec![s1, s3, s2]);
    assert_eq!(after.nodes[&s1], before.nodes[&s1]);
    assert_eq!(after.nodes[&s2], before.nodes[&s2]);
    assert_eq!(after.nodes[&s1].order_key, s1_key_before);
    assert_eq!(after.nodes[&s2].order_key, s2_key_before);
    assert!(s1_key_before < after.nodes[&s3].order_key);
    assert!(after.nodes[&s3].order_key < s2_key_before);

    // No-op when dropped back into exact current slot
    doc.flush_commit().expect("flush");
    doc.reorder_node(s3, Some(s1), Some(s2))
        .expect("noop reorder");
    assert!(
        !doc.project_tree(None)
            .expect("after noop")
            .has_uncommitted_ops
    );

    // Tied-run normalization in reorder_node (`UC-009` 7a)
    let mut fixed = FixedJitter(0);
    let mut doc_tie =
        WeftDocument::create_document(DocumentId::new(), actor(0x10), "Tie Reorder").expect("doc");
    let x = doc_tie
        .add_node_with_jitter(None, "X".into(), String::new(), None, &mut fixed)
        .expect("add X");
    doc_tie.flush_commit().expect("flush");
    let mut peer_tie =
        WeftDocument::open_document(doc_tie.doc_id(), &doc_tie.save(), actor(0x20)).expect("open");

    let t1 = doc_tie
        .add_node_with_jitter(None, "T1".into(), String::new(), Some(x), &mut fixed)
        .expect("T1");
    let t2 = peer_tie
        .add_node_with_jitter(None, "T2".into(), String::new(), Some(x), &mut fixed)
        .expect("T2");
    doc_tie.flush_commit().expect("flush 1");
    peer_tie.flush_commit().expect("flush 2");
    sync_docs(&mut doc_tie, &mut peer_tie);

    let pre_tie = doc_tie.project_tree(None).expect("pre_tie");
    assert_eq!(pre_tie.nodes[&t1].order_key, pre_tie.nodes[&t2].order_key);
    let first_t = pre_tie.roots[1];
    let second_t = pre_tie.roots[2];

    doc_tie
        .reorder_node(x, Some(first_t), Some(second_t))
        .expect("reorder X between tied siblings");
    let post_tie = doc_tie.project_tree(None).expect("post_tie");
    assert_tree_invariants(&post_tie);
    assert_eq!(post_tie.roots, vec![first_t, x, second_t]);
    assert!(post_tie.nodes[&first_t].order_key < post_tie.nodes[&x].order_key);
    assert!(post_tie.nodes[&x].order_key < post_tie.nodes[&second_t].order_key);
}

#[test]
fn project_tree_none_does_not_flush_pending_ops() {
    let doc_id = DocumentId::new();
    let mut doc =
        WeftDocument::create_document(doc_id, actor(0x01), "Debounce Doc").expect("create");
    let n1 = doc
        .add_node(None, "Section 1".into(), "committed text".into(), None)
        .expect("add n1");
    let committed_heads = doc.flush_commit().expect("flush initial node");
    assert_eq!(doc.last_committed_heads(), committed_heads.as_slice());

    // Mutate without flushing
    doc.edit_node_body(n1, "uncommitted live text")
        .expect("edit without flush");

    // project_tree(None) reflects live uncommitted text WITHOUT flushing pending ops!
    let live_tree = doc.project_tree(None).expect("project live");
    assert_eq!(live_tree.nodes[&n1].body, "uncommitted live text");
    assert!(
        live_tree.has_uncommitted_ops,
        "has_uncommitted_ops must be true while transaction is open"
    );
    assert_eq!(
        doc.last_committed_heads(),
        committed_heads.as_slice(),
        "project_tree(None) must not advance last_committed_heads"
    );
    assert_eq!(
        live_tree.heads,
        committed_heads
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );

    // Calling project_tree(None) a second time still keeps pending ops open
    let live_tree_2 = doc.project_tree(None).expect("project live again");
    assert!(live_tree_2.has_uncommitted_ops);

    // Historical snapshot at committed_heads still reads old text
    let historical = doc
        .project_tree(Some(&committed_heads))
        .expect("historical project");
    assert!(!historical.has_uncommitted_ops);
    assert_eq!(historical.nodes[&n1].body, "committed text");

    // Unknown ChangeHash rejected with InvalidHeads
    let bogus = ChangeHash([0xAB; 32]);
    assert!(matches!(
        doc.project_tree(Some(&[bogus])).unwrap_err(),
        WeftError::InvalidHeads { .. }
    ));

    // Flushing commits the pending ops and advances last_committed_heads
    let new_heads = doc.flush_commit().expect("flush pending edit");
    assert_ne!(new_heads, committed_heads);
    assert_eq!(doc.last_committed_heads(), new_heads.as_slice());

    let post_flush = doc.project_tree(None).expect("post flush project");
    assert!(!post_flush.has_uncommitted_ops);
    assert_eq!(post_flush.nodes[&n1].body, "uncommitted live text");
    assert_eq!(
        post_flush.heads,
        new_heads
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );

    // heads(&mut self) closes pending ops and refreshes last_committed_heads
    doc.edit_node_body(n1, "via heads")
        .expect("edit before heads()");
    assert!(doc.project_tree(None).expect("live").has_uncommitted_ops);
    let closed_heads = doc.heads();
    assert_ne!(closed_heads, new_heads);
    assert_eq!(doc.last_committed_heads(), closed_heads.as_slice());
    assert!(
        !doc.project_tree(None)
            .expect("after heads()")
            .has_uncommitted_ops
    );
}

#[test]
fn add_node_normalizes_tied_order_keys_and_invalid_sync_message_errors() {
    let doc_id = DocumentId::new();
    let mut fixed = FixedJitter(0);
    let mut peer1 = WeftDocument::create_document(doc_id, actor(0x11), "Add Tie").expect("create");
    let anchor = peer1
        .add_node_with_jitter(None, "Anchor".into(), String::new(), None, &mut fixed)
        .expect("anchor");
    peer1.flush_commit().expect("flush");

    let mut peer2 =
        WeftDocument::open_document(doc_id, &peer1.save(), actor(0x22)).expect("open peer2");
    let t1 = peer1
        .add_node_with_jitter(None, "T1".into(), String::new(), Some(anchor), &mut fixed)
        .expect("t1");
    let t2 = peer2
        .add_node_with_jitter(None, "T2".into(), String::new(), Some(anchor), &mut fixed)
        .expect("t2");
    peer1.flush_commit().expect("flush 1");
    peer2.flush_commit().expect("flush 2");
    sync_docs(&mut peer1, &mut peer2);

    let pre = peer1.project_tree(None).expect("pre");
    assert_eq!(pre.nodes[&t1].order_key, pre.nodes[&t2].order_key);
    let first_tied = pre.roots[1];
    let second_tied = pre.roots[2];

    let inserted = peer1
        .add_node(None, "Mid".into(), String::new(), Some(first_tied))
        .expect("add_node into tied run");
    let post = peer1.project_tree(None).expect("post");
    assert_tree_invariants(&post);
    assert_eq!(post.roots, vec![anchor, first_tied, inserted, second_tied]);
    assert!(post.nodes[&first_tied].order_key < post.nodes[&inserted].order_key);
    assert!(post.nodes[&inserted].order_key < post.nodes[&second_tied].order_key);

    // Invalid sync message bytes return WeftError::ProtocolError without mutating heads
    let heads_before = peer1.last_committed_heads().to_vec();
    let mut sync_state = automerge::sync::State::new();
    let err = peer1
        .receive_sync_message(&mut sync_state, b"not-a-valid-sync-frame")
        .expect_err("invalid sync bytes must fail");
    assert!(matches!(err, WeftError::ProtocolError(_)));
    assert_eq!(peer1.last_committed_heads(), heads_before.as_slice());
}

#[test]
fn concurrent_two_node_and_three_node_move_cycles_converge_deterministically() {
    // 2-node cycle: X <-> Y
    let doc_id = DocumentId::new();
    let mut peer_a =
        WeftDocument::create_document(doc_id, actor(0x11), "Cycle 2").expect("create A");
    let x = peer_a
        .add_node(None, "X".into(), "x".into(), None)
        .expect("add X");
    let y = peer_a
        .add_node(None, "Y".into(), "y".into(), Some(x))
        .expect("add Y");
    peer_a.flush_commit().expect("flush A");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor(0x22));
    sync_docs(&mut peer_a, &mut peer_b);

    peer_a.move_node(x, Some(y), None).expect("A moves X -> Y");
    peer_b.move_node(y, Some(x), None).expect("B moves Y -> X");
    peer_a.flush_commit().expect("flush A move");
    peer_b.flush_commit().expect("flush B move");

    sync_docs(&mut peer_a, &mut peer_b);

    let tree_a = peer_a.project_tree(None).expect("tree A");
    let tree_b = peer_b.project_tree(None).expect("tree B");
    assert_eq!(tree_a, tree_b);
    assert_tree_invariants(&tree_a);

    // At equal move_seq=3, actor 0x22 > 0x11 so Y -> X wins and X -> Y breaks to root.
    assert_eq!(tree_a.roots, vec![x]);
    assert_eq!(tree_a.nodes[&x].parent_id, None);
    assert_eq!(tree_a.nodes[&x].raw_parent_id, Some(y));
    assert!(tree_a.nodes[&x].cycle_broken);
    assert_eq!(tree_a.nodes[&y].parent_id, Some(x));
    assert!(!tree_a.nodes[&y].cycle_broken);
    assert!(tree_a.anomalies.contains(&ProjectionAnomaly::CycleBroken {
        node_id: x,
        broken_parent_id: y,
        reassigned_parent_id: None,
    }));

    // 3-node cycle: X -> Y -> Z -> X
    let doc3_id = DocumentId::new();
    let mut r1 = WeftDocument::create_document(doc3_id, actor(0x01), "Cycle 3").expect("create r1");
    let n_x = r1
        .add_node(None, "X".into(), String::new(), None)
        .expect("X");
    let n_y = r1
        .add_node(None, "Y".into(), String::new(), Some(n_x))
        .expect("Y");
    let n_z = r1
        .add_node(None, "Z".into(), String::new(), Some(n_y))
        .expect("Z");
    r1.flush_commit().expect("flush r1");

    let mut r2 = WeftDocument::empty_for_sync(doc3_id, actor(0x02));
    let mut r3 = WeftDocument::empty_for_sync(doc3_id, actor(0x03));
    sync_docs(&mut r1, &mut r2);
    sync_docs(&mut r2, &mut r3);

    r1.move_node(n_x, Some(n_y), None).expect("r1: X -> Y");
    r2.move_node(n_y, Some(n_z), None).expect("r2: Y -> Z");
    r3.move_node(n_z, Some(n_x), None).expect("r3: Z -> X");
    r1.flush_commit().expect("flush r1");
    r2.flush_commit().expect("flush r2");
    r3.flush_commit().expect("flush r3");

    // Converge in two different orders (Forward and reverse) to prove determinism
    sync_docs(&mut r1, &mut r2);
    sync_docs(&mut r2, &mut r3);
    sync_docs(&mut r1, &mut r2);
    sync_docs(&mut r1, &mut r3);

    let v1 = r1.project_tree(None).expect("v1");
    let v2 = r2.project_tree(None).expect("v2");
    let v3 = r3.project_tree(None).expect("v3");
    assert_eq!(v1, v2);
    assert_eq!(v2, v3);
    assert_tree_invariants(&v1);
    assert_eq!(v1.nodes.len(), 3);
    assert_eq!(
        v1.anomalies
            .iter()
            .filter(|a| matches!(a, ProjectionAnomaly::CycleBroken { .. }))
            .count(),
        1
    );
    // Highest actor 0x03 (Z -> X) and 0x02 (Y -> Z) win; lowest actor 0x01 (X -> Y) breaks to root!
    assert_eq!(v1.roots, vec![n_x]);
    assert!(v1.nodes[&n_x].cycle_broken);
    assert_eq!(v1.nodes[&n_z].parent_id, Some(n_x));
    assert_eq!(v1.nodes[&n_y].parent_id, Some(n_z));
}

#[test]
fn concurrent_delete_subtree_rescues_new_children_and_keeps_preexisting_boundary() {
    // 1. Concurrent delete of P + add C_new & move M under P -> rescued to Grandparent / Root
    let doc_id = DocumentId::new();
    let mut peer_a =
        WeftDocument::create_document(doc_id, actor(0x11), "Rescue Doc").expect("create A");
    let gp = peer_a
        .add_node(None, "GP".into(), String::new(), None)
        .expect("GP");
    let p = peer_a
        .add_node(Some(gp), "P".into(), String::new(), None)
        .expect("P");
    let c_old = peer_a
        .add_node(Some(p), "C_old".into(), String::new(), None)
        .expect("C_old");
    let ext_m = peer_a
        .add_node(None, "M".into(), "m0".into(), Some(gp))
        .expect("M");
    let root_p = peer_a
        .add_node(None, "RootP".into(), String::new(), Some(ext_m))
        .expect("RootP");
    peer_a.flush_commit().expect("flush A");

    let mut peer_b = WeftDocument::empty_for_sync(doc_id, actor(0x22));
    sync_docs(&mut peer_a, &mut peer_b);

    peer_a.delete_node_subtree(p).expect("delete P");
    peer_a.delete_node_subtree(root_p).expect("delete RootP");

    let c_new = peer_b
        .add_node(Some(p), "C_new".into(), "new".into(), None)
        .expect("add C_new");
    peer_b
        .move_node(ext_m, Some(p), Some(c_new))
        .expect("move M under P");
    let c_root_new = peer_b
        .add_node(Some(root_p), "C_root_new".into(), String::new(), None)
        .expect("add C_root_new");

    peer_a.flush_commit().expect("flush A");
    peer_b.flush_commit().expect("flush B");
    sync_docs(&mut peer_a, &mut peer_b);

    let ta = peer_a.project_tree(None).expect("tree A");
    let tb = peer_b.project_tree(None).expect("tree B");
    assert_eq!(ta, tb);
    assert_tree_invariants(&ta);

    assert!(ta.tombstones.contains_key(&p));
    assert!(ta.tombstones.contains_key(&c_old));
    assert!(ta.tombstones.contains_key(&root_p));

    assert_eq!(ta.nodes[&c_new].parent_id, Some(gp));
    assert_eq!(ta.nodes[&c_new].raw_parent_id, Some(p));
    assert!(ta.nodes[&c_new].rescued);

    assert_eq!(ta.nodes[&ext_m].parent_id, Some(gp));
    assert_eq!(ta.nodes[&ext_m].raw_parent_id, Some(p));
    assert!(ta.nodes[&ext_m].rescued);

    assert_eq!(ta.nodes[&c_root_new].parent_id, None);
    assert_eq!(ta.nodes[&c_root_new].raw_parent_id, Some(root_p));
    assert!(ta.nodes[&c_root_new].rescued);
    assert!(ta.roots.contains(&c_root_new));

    assert!(ta.anomalies.contains(&ProjectionAnomaly::ChildRescued {
        child_id: c_new,
        deleted_parent_id: p,
        rescued_parent_id: Some(gp),
    }));
    assert!(ta.anomalies.contains(&ProjectionAnomaly::ChildRescued {
        child_id: ext_m,
        deleted_parent_id: p,
        rescued_parent_id: Some(gp),
    }));
    assert!(ta.anomalies.contains(&ProjectionAnomaly::ChildRescued {
        child_id: c_root_new,
        deleted_parent_id: root_p,
        rescued_parent_id: None,
    }));

    // 2. ADR-0003 boundary: concurrent delete_node_subtree(P) vs move_node(pre_existing C_old -> Q)
    let doc2_id = DocumentId::new();
    let mut pa = WeftDocument::create_document(doc2_id, actor(0x11), "Boundary").expect("create");
    let bp = pa
        .add_node(None, "BP".into(), String::new(), None)
        .expect("BP");
    let bc_old = pa
        .add_node(Some(bp), "BC_old".into(), String::new(), None)
        .expect("BC_old");
    let bq = pa
        .add_node(None, "BQ".into(), String::new(), Some(bp))
        .expect("BQ");
    pa.flush_commit().expect("flush");

    let mut pb = WeftDocument::empty_for_sync(doc2_id, actor(0x22));
    sync_docs(&mut pa, &mut pb);

    pa.delete_node_subtree(bp).expect("delete BP");
    pb.move_node(bc_old, Some(bq), None)
        .expect("move BC_old under BQ");
    pa.flush_commit().expect("flush pa");
    pb.flush_commit().expect("flush pb");
    sync_docs(&mut pa, &mut pb);

    let bta = pa.project_tree(None).expect("bta");
    let btb = pb.project_tree(None).expect("btb");
    assert_eq!(bta, btb);
    assert_tree_invariants(&bta);
    assert!(!bta.nodes.contains_key(&bc_old));
    assert!(bta.tombstones.contains_key(&bc_old));
    assert_eq!(bta.tombstones[&bc_old].last_parent_id, Some(bq));
    assert!(bta.nodes[&bq].children.is_empty());
}
