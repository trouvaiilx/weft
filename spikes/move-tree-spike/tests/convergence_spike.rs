use std::collections::BTreeSet;

use automerge::{ActorId, ChangeHash};
use move_tree_spike::{
    sync_pair, NodeId, ProjectedView, ProjectionAnomaly, SpikeDoc, SpikeError,
};
use proptest::prelude::*;

fn actor(byte: u8) -> ActorId {
    ActorId::from([byte; 16])
}

fn assert_valid_acyclic_projection(view: &ProjectedView) {
    // 1. Disjointness between live nodes and tombstones.
    for id in view.nodes.keys() {
        assert!(
            !view.tombstones.contains_key(id),
            "node {id} appeared in both live nodes and tombstones"
        );
    }

    // 2. Roots must be live, have parent_id == None, and be sorted by (order_key, id).
    let mut prev_root_key: Option<(&str, NodeId)> = None;
    for &root_id in &view.roots {
        let node = view
            .nodes
            .get(&root_id)
            .expect("root id must exist in live nodes");
        assert_eq!(
            node.parent_id, None,
            "root node {root_id} must have parent_id == None"
        );
        if let Some((prev_ok, prev_id)) = prev_root_key {
            assert!(
                (prev_ok, prev_id) < (node.order_key.as_str(), root_id),
                "roots not strictly sorted by (order_key, id)"
            );
        }
        prev_root_key = Some((node.order_key.as_str(), root_id));
    }

    // 3. Every live node must have either None (in roots) or a live parent whose children list contains it,
    //    and walking parent_id upward must terminate at None with zero cycles.
    let mut visited_from_roots = BTreeSet::new();
    for (&node_id, node) in &view.nodes {
        match node.parent_id {
            None => {
                assert!(
                    view.roots.contains(&node_id),
                    "node {node_id} with parent_id == None missing from roots"
                );
            }
            Some(pid) => {
                assert!(
                    !view.tombstones.contains_key(&pid),
                    "live node {node_id} points to tombstoned parent {pid}"
                );
                let parent = view
                    .nodes
                    .get(&pid)
                    .expect("live node parent must exist in live nodes");
                assert!(
                    parent.children.contains(&node_id),
                    "parent {pid} missing child {node_id}"
                );
            }
        }

        // Child list strict ordering and parent pointer consistency.
        let mut prev_child_key: Option<(&str, NodeId)> = None;
        for &cid in &node.children {
            let child = view
                .nodes
                .get(&cid)
                .expect("child id must exist in live nodes");
            assert_eq!(
                child.parent_id,
                Some(node_id),
                "child {cid} parent_id disagrees with parent {node_id}"
            );
            if let Some((prev_ok, prev_id)) = prev_child_key {
                assert!(
                    (prev_ok, prev_id) < (child.order_key.as_str(), cid),
                    "children of {node_id} not strictly sorted by (order_key, id)"
                );
            }
            prev_child_key = Some((child.order_key.as_str(), cid));
        }

        // Cycle check upward.
        let mut seen = BTreeSet::new();
        let mut cur = Some(node_id);
        while let Some(id) = cur {
            assert!(
                seen.insert(id),
                "cycle detected in projected tree involving {id}"
            );
            cur = view.nodes.get(&id).and_then(|n| n.parent_id);
        }

        visited_from_roots.insert(node_id);
    }

    // 4. Every live node is reachable from roots via DFS (no disconnected components).
    let mut reachable = BTreeSet::new();
    let mut stack = view.roots.clone();
    while let Some(id) = stack.pop() {
        assert!(reachable.insert(id), "node {id} reached twice in tree DFS");
        if let Some(node) = view.nodes.get(&id) {
            stack.extend(node.children.iter().copied());
        }
    }
    assert_eq!(
        reachable, visited_from_roots,
        "all live nodes must be reachable from roots"
    );
}

#[test]
fn concurrent_two_node_cycle_converges_acyclic() {
    let mut peer_a = SpikeDoc::new(actor(0x11)).expect("create peer_a");
    let x = peer_a
        .add_node(None, "Node X", "body x", None)
        .expect("add X");
    let y = peer_a
        .add_node(None, "Node Y", "body y", Some(x))
        .expect("add Y");
    peer_a.commit();

    let mut peer_b = SpikeDoc::empty_for_sync(actor(0x22));
    sync_pair(&mut peer_a, &mut peer_b).expect("initial sync");

    // Local self-cycle guard must reject moving X under itself without mutating CRDT.
    let err = peer_a
        .move_node(x, Some(x), None)
        .expect_err("self-move must fail");
    assert!(matches!(err, SpikeError::InvalidMoveCycle { .. }));

    // Peer A moves X under Y while Peer B concurrently moves Y under X.
    peer_a
        .move_node(x, Some(y), None)
        .expect("peer_a moves X under Y");
    peer_b
        .move_node(y, Some(x), None)
        .expect("peer_b moves Y under X");

    sync_pair(&mut peer_a, &mut peer_b).expect("converge concurrent cycle");

    let view_a = peer_a.project_tree(None).expect("project peer_a");
    let view_b = peer_b.project_tree(None).expect("project peer_b");

    assert_eq!(view_a, view_b);
    assert_valid_acyclic_projection(&view_a);

    // Peer B's actor (0x22..) > Peer A's actor (0x11..) at equal move_seq = 3,
    // so Y -> X wins and X -> Y is broken to root.
    assert_eq!(view_a.roots, vec![x]);
    assert_eq!(view_a.nodes[&x].parent_id, None);
    assert_eq!(view_a.nodes[&x].raw_parent_id, Some(y));
    assert!(view_a.nodes[&x].cycle_broken);
    assert_eq!(view_a.nodes[&x].children, vec![y]);
    assert_eq!(view_a.nodes[&y].parent_id, Some(x));
    assert!(!view_a.nodes[&y].cycle_broken);

    assert!(view_a.anomalies.contains(&ProjectionAnomaly::CycleBroken {
        node_id: x,
        broken_parent_id: y,
        reassigned_parent_id: None,
    }));
}

#[test]
fn concurrent_delete_parent_rescues_added_and_moved_children() {
    let mut peer_a = SpikeDoc::new(actor(0x11)).expect("create peer_a");
    let grandparent = peer_a
        .add_node(None, "Grandparent", "gp", None)
        .expect("add gp");
    let parent = peer_a
        .add_node(Some(grandparent), "Parent", "p", None)
        .expect("add parent");
    let c_old = peer_a
        .add_node(Some(parent), "Old Child", "old", None)
        .expect("add c_old");
    let g_old = peer_a
        .add_node(Some(c_old), "Old Grandchild", "grandold", None)
        .expect("add g_old");
    let external_m = peer_a
        .add_node(None, "External M", "m initial", Some(grandparent))
        .expect("add external_m");

    // Also test a root-level parent deleted concurrently with a new child.
    let root_parent = peer_a
        .add_node(None, "Root Parent", "rp", Some(external_m))
        .expect("add root_parent");
    peer_a.commit();

    let mut peer_b = SpikeDoc::empty_for_sync(actor(0x22));
    sync_pair(&mut peer_a, &mut peer_b).expect("initial sync");

    // Peer A deletes `parent` (cascading to c_old & g_old) and `root_parent`.
    peer_a.delete_subtree(parent).expect("delete parent");
    peer_a
        .delete_subtree(root_parent)
        .expect("delete root_parent");

    // Peer B concurrently adds `c_new` under `parent`, moves `external_m` under `parent`,
    // edits `external_m` body, and adds `c_root_new` under `root_parent`.
    let c_new = peer_b
        .add_node(Some(parent), "Concurrent New Child", "new body", None)
        .expect("add c_new");
    peer_b
        .move_node(external_m, Some(parent), Some(c_new))
        .expect("move external_m under parent");
    peer_b
        .edit_body(external_m, "concurrent move + edit")
        .expect("edit external_m");
    let c_root_new = peer_b
        .add_node(Some(root_parent), "Root Rescued Child", "root rescue", None)
        .expect("add c_root_new");

    sync_pair(&mut peer_a, &mut peer_b).expect("converge delete vs child add/move");

    let view_a = peer_a.project_tree(None).expect("project peer_a");
    let view_b = peer_b.project_tree(None).expect("project peer_b");

    assert_eq!(view_a, view_b);
    assert_valid_acyclic_projection(&view_a);

    // Pre-existing subtree under `parent` plus `root_parent` are tombstoned and hidden.
    for dead in [parent, c_old, g_old, root_parent] {
        assert!(!view_a.nodes.contains_key(&dead));
        assert!(view_a.tombstones.contains_key(&dead));
    }
    assert_eq!(view_a.tombstones[&c_old].last_parent_id, Some(parent));
    assert_eq!(view_a.tombstones[&g_old].last_parent_id, Some(c_old));

    // Concurrent new/moved children survive and are rescued to nearest live ancestor / root.
    let rescued_c = &view_a.nodes[&c_new];
    assert_eq!(rescued_c.parent_id, Some(grandparent));
    assert_eq!(rescued_c.raw_parent_id, Some(parent));
    assert!(rescued_c.rescued);

    let rescued_m = &view_a.nodes[&external_m];
    assert_eq!(rescued_m.parent_id, Some(grandparent));
    assert_eq!(rescued_m.raw_parent_id, Some(parent));
    assert_eq!(rescued_m.body, "concurrent move + edit");
    assert!(rescued_m.rescued);

    let rescued_root = &view_a.nodes[&c_root_new];
    assert_eq!(rescued_root.parent_id, None);
    assert_eq!(rescued_root.raw_parent_id, Some(root_parent));
    assert!(rescued_root.rescued);
    assert!(view_a.roots.contains(&c_root_new));

    assert!(view_a.anomalies.contains(&ProjectionAnomaly::ChildRescued {
        child_id: c_new,
        deleted_parent_id: parent,
        rescued_parent_id: Some(grandparent),
    }));
    assert!(view_a.anomalies.contains(&ProjectionAnomaly::ChildRescued {
        child_id: external_m,
        deleted_parent_id: parent,
        rescued_parent_id: Some(grandparent),
    }));
    assert!(view_a.anomalies.contains(&ProjectionAnomaly::ChildRescued {
        child_id: c_root_new,
        deleted_parent_id: root_parent,
        rescued_parent_id: None,
    }));
}

#[test]
fn historical_projection_and_checkpoint_rationale_roundtrip() {
    let mut peer_a = SpikeDoc::new(actor(0x11)).expect("create peer_a");
    let sec1 = peer_a
        .add_node(None, "Section 1", "v1", None)
        .expect("add sec1");
    peer_a.commit();
    let start_heads = peer_a.heads();

    // Debounced auto-commit batch 1 (must not fabricate commit messages).
    let sec2 = peer_a
        .add_node(None, "Section 2", "draft 2", Some(sec1))
        .expect("add sec2");
    let c1 = peer_a.commit().expect("batch 1 commit");

    // Debounced auto-commit batch 2.
    peer_a.edit_body(sec1, "v2").expect("edit sec1");
    peer_a
        .rename_node(sec2, "Architecture")
        .expect("rename sec2");
    let c2 = peer_a.commit().expect("batch 2 commit");

    let end_heads = peer_a.heads();
    let batch_changes = peer_a
        .changes_between(&start_heads, &end_heads)
        .expect("changes between start and end");
    assert_eq!(batch_changes.len(), 2);
    assert!(batch_changes.iter().all(|c| c.message().is_none()));
    let batch_hashes: Vec<ChangeHash> = batch_changes.iter().map(|c| c.hash()).collect();
    assert!(batch_hashes.contains(&c1));
    assert!(batch_hashes.contains(&c2));

    // Empty/whitespace rationale note must be rejected without mutating CRDT.
    let empty_err = peer_a
        .add_checkpoint(&start_heads, &end_heads, "   \n\t ", 1_765_000_000_000)
        .expect_err("empty note must fail");
    assert!(matches!(empty_err, SpikeError::EmptyRationaleNote));
    assert_eq!(peer_a.heads(), end_heads);

    let cp_id = peer_a
        .add_checkpoint(
            &start_heads,
            &end_heads,
            "  Reorganized architecture sections  ",
            1_765_000_000_500,
        )
        .expect("add checkpoint");

    // Further edits after the checkpointed batch must NOT leak into historical views or batch span.
    let sec3 = peer_a
        .add_node(None, "Section 3", "post-checkpoint", Some(sec2))
        .expect("add sec3");
    peer_a
        .rename_node(sec1, "Section 1 (Post)")
        .expect("rename sec1 post");
    peer_a.commit();

    let mut peer_b = SpikeDoc::empty_for_sync(actor(0x22));
    sync_pair(&mut peer_a, &mut peer_b).expect("sync checkpointed history");

    // Historical snapshot at start_heads.
    let at_start = peer_b
        .project_tree(Some(&start_heads))
        .expect("project start_heads");
    assert_eq!(at_start.roots, vec![sec1]);
    assert_eq!(at_start.nodes[&sec1].title, "Section 1");
    assert_eq!(at_start.nodes[&sec1].body, "v1");
    assert!(!at_start.nodes.contains_key(&sec2));
    assert!(!at_start.nodes.contains_key(&sec3));

    // Historical snapshot at end_heads.
    let at_end = peer_b
        .project_tree(Some(&end_heads))
        .expect("project end_heads");
    assert_eq!(at_end.roots, vec![sec1, sec2]);
    assert_eq!(at_end.nodes[&sec1].title, "Section 1");
    assert_eq!(at_end.nodes[&sec1].body, "v2");
    assert_eq!(at_end.nodes[&sec2].title, "Architecture");
    assert_eq!(at_end.nodes[&sec2].body, "draft 2");
    assert!(!at_end.nodes.contains_key(&sec3));

    // Latest snapshot includes post-checkpoint mutations.
    let at_latest = peer_b.project_tree(None).expect("project latest");
    assert_eq!(at_latest.roots, vec![sec1, sec2, sec3]);
    assert_eq!(at_latest.nodes[&sec1].title, "Section 1 (Post)");

    // Checkpoints replicated intact on peer_b.
    let checkpoints = peer_b.get_checkpoints(None).expect("read checkpoints");
    assert_eq!(checkpoints.len(), 1);
    assert_eq!(checkpoints[0].id, cp_id);
    assert_eq!(checkpoints[0].author_actor, peer_a.actor_hex());
    assert_eq!(checkpoints[0].start_heads, start_heads);
    assert_eq!(checkpoints[0].end_heads, end_heads);
    assert_eq!(checkpoints[0].note, "Reorganized architecture sections");
    assert_eq!(checkpoints[0].created_at_ms, 1_765_000_000_500);

    // Causal span lookup on peer_b resolves strictly [start_heads..end_heads] (excludes post edits & checkpoint).
    let span_on_b = peer_b
        .changes_between(&checkpoints[0].start_heads, &checkpoints[0].end_heads)
        .expect("changes_between on peer_b");
    let span_hashes: Vec<ChangeHash> = span_on_b.iter().map(|c| c.hash()).collect();
    assert_eq!(span_hashes.len(), 2);
    assert!(span_hashes.contains(&c1));
    assert!(span_hashes.contains(&c2));

    // Unknown ChangeHash must be rejected explicitly (automerge ReadDoc::get_at silently ignores unknown heads).
    let bogus = ChangeHash([0xAB; 32]);
    let bogus_err = peer_b
        .project_tree(Some(&[bogus]))
        .expect_err("unknown head must return InvalidHeads");
    assert!(matches!(bogus_err, SpikeError::InvalidHeads(_)));
}

#[test]
fn concurrent_delete_subtree_vs_move_preexisting_child_out() {
    // Verifies ADR-0003 documented boundary behavior: deleting parent P cascades
    // `deleted = true` to pre-existing child `C_old`, so a concurrent move of
    // `C_old` under surviving `Q` keeps `C_old` tombstoned (delete-wins over
    // pre-existing subtree).
    let mut peer_a = SpikeDoc::new(actor(0x11)).expect("create peer_a");
    let p = peer_a
        .add_node(None, "Parent P", "p", None)
        .expect("add P");
    let c_old = peer_a
        .add_node(Some(p), "Pre-existing Child", "old", None)
        .expect("add c_old");
    let q = peer_a
        .add_node(None, "Surviving Q", "q", Some(p))
        .expect("add Q");
    peer_a.commit();

    let mut peer_b = SpikeDoc::empty_for_sync(actor(0x22));
    sync_pair(&mut peer_a, &mut peer_b).expect("initial sync");

    peer_a.delete_subtree(p).expect("peer_a deletes P subtree");
    peer_b
        .move_node(c_old, Some(q), None)
        .expect("peer_b moves c_old under Q");

    sync_pair(&mut peer_a, &mut peer_b).expect("converge delete vs pre-existing move");

    let view_a = peer_a.project_tree(None).expect("project peer_a");
    let view_b = peer_b.project_tree(None).expect("project peer_b");

    assert_eq!(view_a, view_b);
    assert_valid_acyclic_projection(&view_a);
    assert!(!view_a.nodes.contains_key(&p));
    assert!(!view_a.nodes.contains_key(&c_old));
    assert!(view_a.tombstones.contains_key(&p));
    assert!(view_a.tombstones.contains_key(&c_old));
    assert_eq!(view_a.tombstones[&c_old].last_parent_id, Some(q));
    assert!(view_a.nodes[&q].children.is_empty());
}

#[derive(Debug, Clone)]
enum FuzzOp {
    Add {
        replica: usize,
        parent_slot: Option<usize>,
        after_slot: Option<usize>,
        label: u8,
    },
    Edit {
        replica: usize,
        node_slot: usize,
        label: u8,
    },
    Rename {
        replica: usize,
        node_slot: usize,
        label: u8,
    },
    Delete {
        replica: usize,
        node_slot: usize,
    },
    Move {
        replica: usize,
        node_slot: usize,
        parent_slot: Option<usize>,
        after_slot: Option<usize>,
    },
    Commit {
        replica: usize,
    },
    Sync {
        a: usize,
        b: usize,
    },
}

fn arb_fuzz_op() -> impl Strategy<Value = FuzzOp> {
    prop_oneof![
        4 => (0usize..3, prop::option::of(0usize..16), prop::option::of(0usize..16), any::<u8>())
            .prop_map(|(replica, parent_slot, after_slot, label)| FuzzOp::Add {
                replica,
                parent_slot,
                after_slot,
                label,
            }),
        3 => (0usize..3, 0usize..16, any::<u8>())
            .prop_map(|(replica, node_slot, label)| FuzzOp::Edit {
                replica,
                node_slot,
                label,
            }),
        2 => (0usize..3, 0usize..16, any::<u8>())
            .prop_map(|(replica, node_slot, label)| FuzzOp::Rename {
                replica,
                node_slot,
                label,
            }),
        2 => (0usize..3, 0usize..16)
            .prop_map(|(replica, node_slot)| FuzzOp::Delete { replica, node_slot }),
        4 => (0usize..3, 0usize..16, prop::option::of(0usize..16), prop::option::of(0usize..16))
            .prop_map(|(replica, node_slot, parent_slot, after_slot)| FuzzOp::Move {
                replica,
                node_slot,
                parent_slot,
                after_slot,
            }),
        1 => (0usize..3).prop_map(|replica| FuzzOp::Commit { replica }),
        3 => (0usize..3, 0usize..3).prop_map(|(a, b)| FuzzOp::Sync {
            a,
            b: if a == b { (a + 1) % 3 } else { b },
        }),
    ]
}

fn nth_live_id(view: &ProjectedView, slot: usize) -> Option<NodeId> {
    if view.nodes.is_empty() {
        return None;
    }
    let idx = slot % view.nodes.len();
    view.nodes.keys().nth(idx).copied()
}

fn nth_sibling_under(
    view: &ProjectedView,
    parent: Option<NodeId>,
    slot: Option<usize>,
) -> Option<NodeId> {
    let slot = slot?;
    let siblings: &[NodeId] = match parent {
        None => &view.roots,
        Some(pid) => view.nodes.get(&pid)?.children.as_slice(),
    };
    if siblings.is_empty() {
        None
    } else {
        Some(siblings[slot % siblings.len()])
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::with_cases(256)
    })]

    #[test]
    fn three_replica_random_ops_converge_to_canonical_acyclic_tree(
        ops in prop::collection::vec(arb_fuzz_op(), 1..48)
    ) {
        let mut r0 = SpikeDoc::new(actor(0x01)).expect("r0");
        let seed_a = r0.add_node(None, "Seed A", "alpha", None).expect("seed_a");
        let seed_b = r0.add_node(Some(seed_a), "Seed B", "beta", None).expect("seed_b");
        let _seed_c = r0.add_node(None, "Seed C", "gamma", Some(seed_a)).expect("seed_c");
        r0.commit();

        let mut r1 = SpikeDoc::empty_for_sync(actor(0x02));
        let mut r2 = SpikeDoc::empty_for_sync(actor(0x03));
        sync_pair(&mut r0, &mut r1).expect("init sync r0-r1");
        sync_pair(&mut r1, &mut r2).expect("init sync r1-r2");
        let _ = seed_b;

        let mut replicas = [r0, r1, r2];

        for (step_idx, op) in ops.into_iter().enumerate() {
            match op {
                FuzzOp::Add { replica, parent_slot, after_slot, label } => {
                    let view = replicas[replica].project_tree(None).expect("view");
                    let parent = parent_slot.and_then(|s| nth_live_id(&view, s));
                    let after = nth_sibling_under(&view, parent, after_slot);
                    let title = format!("N-{step_idx}-{label}");
                    let body = format!("Body {step_idx}:{label}");
                    let _ = replicas[replica].add_node(parent, &title, &body, after);
                }
                FuzzOp::Edit { replica, node_slot, label } => {
                    let view = replicas[replica].project_tree(None).expect("view");
                    if let Some(id) = nth_live_id(&view, node_slot) {
                        let body = format!("Edited {step_idx}:{label}");
                        let _ = replicas[replica].edit_body(id, &body);
                    }
                }
                FuzzOp::Rename { replica, node_slot, label } => {
                    let view = replicas[replica].project_tree(None).expect("view");
                    if let Some(id) = nth_live_id(&view, node_slot) {
                        let title = format!("Renamed-{step_idx}-{label}");
                        let _ = replicas[replica].rename_node(id, &title);
                    }
                }
                FuzzOp::Delete { replica, node_slot } => {
                    let view = replicas[replica].project_tree(None).expect("view");
                    if let Some(id) = nth_live_id(&view, node_slot) {
                        let _ = replicas[replica].delete_subtree(id);
                    }
                }
                FuzzOp::Move { replica, node_slot, parent_slot, after_slot } => {
                    let view = replicas[replica].project_tree(None).expect("view");
                    if let Some(id) = nth_live_id(&view, node_slot) {
                        let new_parent = parent_slot.and_then(|s| nth_live_id(&view, s));
                        let after = nth_sibling_under(&view, new_parent, after_slot)
                            .filter(|&sib| sib != id);
                        // Expected local cycle guard errors are ignored; valid moves apply.
                        let _ = replicas[replica].move_node(id, new_parent, after);
                    }
                }
                FuzzOp::Commit { replica } => {
                    replicas[replica].commit();
                }
                FuzzOp::Sync { a, b } => {
                    let (left, right) = if a < b {
                        let (head, tail) = replicas.split_at_mut(b);
                        (&mut head[a], &mut tail[0])
                    } else {
                        let (head, tail) = replicas.split_at_mut(a);
                        (&mut tail[0], &mut head[b])
                    };
                    sync_pair(left, right).expect("intermediate sync");
                }
            }
        }

        // Full convergence sync across all 3 replicas.
        {
            let (first, rest) = replicas.split_at_mut(1);
            let (second, third) = rest.split_at_mut(1);
            sync_pair(&mut first[0], &mut second[0]).expect("final sync 0-1");
            sync_pair(&mut second[0], &mut third[0]).expect("final sync 1-2");
            sync_pair(&mut first[0], &mut second[0]).expect("final sync 0-1 pass 2");
            sync_pair(&mut first[0], &mut third[0]).expect("final sync 0-2");
        }

        let heads0 = replicas[0].heads();
        let heads1 = replicas[1].heads();
        let heads2 = replicas[2].heads();
        prop_assert_eq!(&heads0, &heads1);
        prop_assert_eq!(&heads1, &heads2);

        let v0 = replicas[0].project_tree(None).expect("project r0");
        let v1 = replicas[1].project_tree(None).expect("project r1");
        let v2 = replicas[2].project_tree(None).expect("project r2");

        prop_assert_eq!(&v0, &v1);
        prop_assert_eq!(&v1, &v2);
        assert_valid_acyclic_projection(&v0);

        // Save/load roundtrip preserves exact projection.
        let saved = replicas[0].save();
        let reloaded = SpikeDoc::load(&saved, actor(0x99)).expect("reload");
        let v_reloaded = reloaded.project_tree(None).expect("project reloaded");
        prop_assert_eq!(&v0, &v_reloaded);
    }
}
