//! Continuous structural tree invariants and multi-replica convergence checkers
//! (`Correctness-Evaluation.md` §4).

use std::collections::{BTreeMap, BTreeSet};

use automerge::{ActorId, ChangeHash};
use weft_core::rich_text::{plain_text, BLOCK_PLACEHOLDER, MAX_PARENTS};
use weft_core::{
    is_valid_order_key, BlockType, NodeId, ProjectedTree, ProjectionAnomaly, WeftDocument,
};

/// Enforces all six continuous structural invariants (`NFR-002`, `AC-034`) on a `ProjectedTree`:
/// 1. Disjoint live `nodes` and `tombstones`, plus key-value and sibling-list uniqueness.
/// 2. Strict acyclicity along `parent_id` chains up to `None`.
/// 3. Parent-child symmetry between `roots`, `nodes[pid].children`, and `nodes[cid].parent_id`.
/// 4. Full reachability (every live node reachable exactly once from `roots`, zero orphans).
/// 5. Deterministic sibling ordering by `(order_key, NodeId)` and valid non-`'0'`-terminated base-62 `order_key`s.
/// 6. Bidirectional consistency of `rescued` / `cycle_broken` flags with `anomalies`.
///
/// Stage 6e adds a seventh check on rich bodies (`FR-035`): `body` is the plain projection of
/// `body_blocks`, and the blocks are well formed (see `assert_rich_bodies_well_formed`).
pub fn assert_valid_projected_tree(tree: &ProjectedTree) {
    assert_disjoint_and_unique_sets(tree);
    assert_strict_acyclicity(tree);
    assert_parent_child_symmetry(tree);
    assert_full_reachability(tree);
    assert_sibling_order_and_keys(tree);
    assert_anomaly_consistency(tree);
    assert_rich_bodies_well_formed(tree);
}

/// For every rich body: `body` equals the block texts joined with `\n`; there is at least one
/// block; only headings have a level, within `1..=3`; nesting is at most `MAX_PARENTS`; runs
/// are non-empty, hold no placeholder, and adjacent runs differ in marks.
fn assert_rich_bodies_well_formed(tree: &ProjectedTree) {
    for (id, node) in &tree.nodes {
        let Some(blocks) = &node.body_blocks else {
            continue;
        };
        assert!(!blocks.is_empty(), "rich body of {id} has no block");
        assert_eq!(
            node.body,
            plain_text(blocks),
            "body of {id} is not the plain projection of its blocks"
        );
        for block in blocks {
            match block.block_type {
                BlockType::Heading => assert!(
                    matches!(block.level, Some(1..=3)),
                    "heading in {id} has level {:?}",
                    block.level
                ),
                _ => assert_eq!(block.level, None, "non-heading in {id} has a level"),
            }
            assert!(
                block.parents.len() <= MAX_PARENTS,
                "block in {id} nested too deep"
            );
            for (i, span) in block.spans.iter().enumerate() {
                assert!(!span.text.is_empty(), "empty run in {id}");
                assert!(
                    !span.text.contains(BLOCK_PLACEHOLDER),
                    "placeholder in a run of {id}"
                );
                if i > 0 {
                    assert_ne!(
                        block.spans[i - 1].marks,
                        span.marks,
                        "adjacent runs in {id} share marks"
                    );
                }
            }
        }
    }
}

fn assert_disjoint_and_unique_sets(tree: &ProjectedTree) {
    for (&key_id, node) in &tree.nodes {
        assert_eq!(
            node.id, key_id,
            "ProjectedNode.id {} mismatches map key {}",
            node.id, key_id
        );
        assert!(
            !tree.tombstones.contains_key(&key_id),
            "Invariant 1 violated: node {key_id} appears in both live nodes and tombstones"
        );
    }

    for (&key_id, tomb) in &tree.tombstones {
        assert_eq!(
            tomb.id, key_id,
            "TombstoneRecord.id {} mismatches map key {}",
            tomb.id, key_id
        );
        assert!(
            !tree.nodes.contains_key(&key_id),
            "Invariant 1 violated: tombstone {key_id} appears in live nodes"
        );
    }

    let mut root_seen = BTreeSet::new();
    for &root_id in &tree.roots {
        assert!(
            root_seen.insert(root_id),
            "Invariant 1 violated: duplicate root {root_id} in tree.roots"
        );
    }

    for (&parent_id, node) in &tree.nodes {
        let mut child_seen = BTreeSet::new();
        for &cid in &node.children {
            assert!(
                child_seen.insert(cid),
                "Invariant 1 violated: duplicate child {cid} under parent {parent_id}"
            );
        }
    }
}

fn assert_strict_acyclicity(tree: &ProjectedTree) {
    for &start_id in tree.nodes.keys() {
        let mut visited = BTreeSet::new();
        let mut cur = Some(start_id);
        while let Some(id) = cur {
            assert!(
                visited.insert(id),
                "Invariant 2 violated: cycle detected walking parent_id upward from {start_id} at {id}"
            );
            let node = tree.nodes.get(&id).unwrap_or_else(|| {
                panic!("Invariant 2 violated: ancestor {id} of {start_id} missing from live nodes")
            });
            cur = node.parent_id;
        }
    }
}

fn assert_parent_child_symmetry(tree: &ProjectedTree) {
    let root_set: BTreeSet<NodeId> = tree.roots.iter().copied().collect();

    for &root_id in &tree.roots {
        assert!(
            !tree.tombstones.contains_key(&root_id),
            "Invariant 3 violated: tombstoned node {root_id} appears in roots"
        );
        let root_node = tree.nodes.get(&root_id).unwrap_or_else(|| {
            panic!("Invariant 3 violated: root {root_id} missing from live nodes")
        });
        assert_eq!(
            root_node.parent_id, None,
            "Invariant 3 violated: root node {root_id} has non-None parent_id {:?}",
            root_node.parent_id
        );
    }

    for (&node_id, node) in &tree.nodes {
        match node.parent_id {
            None => {
                assert!(
                    root_set.contains(&node_id),
                    "Invariant 3 violated: live node {node_id} has parent_id == None but is missing from roots"
                );
            }
            Some(pid) => {
                assert_ne!(
                    pid, node_id,
                    "Invariant 3 violated: node {node_id} has self parent_id"
                );
                assert!(
                    !tree.tombstones.contains_key(&pid),
                    "Invariant 3 violated: live node {node_id} references tombstoned parent {pid}"
                );
                let parent = tree.nodes.get(&pid).unwrap_or_else(|| {
                    panic!(
                        "Invariant 3 violated: live node {node_id} references missing parent {pid}"
                    )
                });
                assert!(
                    parent.children.contains(&node_id),
                    "Invariant 3 violated: parent {pid} children list missing live child {node_id}"
                );
            }
        }

        for &cid in &node.children {
            assert!(
                !tree.tombstones.contains_key(&cid),
                "Invariant 3 violated: tombstoned node {cid} listed in children of {node_id}"
            );
            let child = tree.nodes.get(&cid).unwrap_or_else(|| {
                panic!("Invariant 3 violated: child {cid} of {node_id} missing from live nodes")
            });
            assert_eq!(
                child.parent_id,
                Some(node_id),
                "Invariant 3 violated: child {cid} parent_id {:?} != Some({node_id})",
                child.parent_id
            );
        }
    }
}

fn assert_full_reachability(tree: &ProjectedTree) {
    let mut visited = BTreeSet::new();
    let mut stack = tree.roots.clone();
    while let Some(id) = stack.pop() {
        assert!(
            visited.insert(id),
            "Invariant 4 violated: node {id} visited more than once during DFS from roots"
        );
        let node = tree
            .nodes
            .get(&id)
            .unwrap_or_else(|| panic!("Invariant 4 violated: DFS encountered non-live node {id}"));
        stack.extend(node.children.iter().copied());
    }

    let expected: BTreeSet<NodeId> = tree.nodes.keys().copied().collect();
    assert_eq!(
        visited, expected,
        "Invariant 4 violated: live nodes reachable from roots do not match tree.nodes"
    );
}

fn assert_sibling_order_and_keys(tree: &ProjectedTree) {
    for (&id, node) in &tree.nodes {
        assert!(
            is_valid_order_key(&node.order_key),
            "Invariant 5 violated: node {id} has invalid order_key {:?}",
            node.order_key
        );
    }

    assert_strictly_sorted_siblings(tree, &tree.roots, "roots");
    for (&parent_id, node) in &tree.nodes {
        assert_strictly_sorted_siblings(tree, &node.children, &format!("children({parent_id})"));
    }
}

fn assert_strictly_sorted_siblings(tree: &ProjectedTree, ids: &[NodeId], scope: &str) {
    let mut prev: Option<(&str, NodeId)> = None;
    for &id in ids {
        let key = tree.nodes[&id].order_key.as_str();
        if let Some((prev_key, prev_id)) = prev {
            assert!(
                (prev_key, prev_id) < (key, id),
                "Invariant 5 violated in {scope}: ({prev_key:?}, {prev_id}) not < ({key:?}, {id})"
            );
        }
        prev = Some((key, id));
    }
}

fn assert_anomaly_consistency(tree: &ProjectedTree) {
    let mut rescued_anomalies: BTreeMap<NodeId, (NodeId, Option<NodeId>)> = BTreeMap::new();
    let mut cycle_anomalies: BTreeMap<NodeId, (NodeId, Option<NodeId>)> = BTreeMap::new();

    for anomaly in &tree.anomalies {
        match *anomaly {
            ProjectionAnomaly::ChildRescued {
                child_id,
                deleted_parent_id,
                rescued_parent_id,
            } => {
                assert!(
                    rescued_anomalies
                        .insert(child_id, (deleted_parent_id, rescued_parent_id))
                        .is_none(),
                    "Invariant 6 violated: duplicate ChildRescued anomaly for {child_id}"
                );
                let node = tree.nodes.get(&child_id).unwrap_or_else(|| {
                    panic!(
                        "Invariant 6 violated: ChildRescued child {child_id} is not in live nodes"
                    )
                });
                assert!(
                    node.rescued,
                    "Invariant 6 violated: ChildRescued emitted for {child_id} with rescued == false"
                );
                assert_eq!(
                    node.raw_parent_id,
                    Some(deleted_parent_id),
                    "Invariant 6 violated: ChildRescued deleted_parent_id mismatch for {child_id}"
                );
                assert!(
                    deleted_parent_id == child_id || !tree.nodes.contains_key(&deleted_parent_id),
                    "Invariant 6 violated: ChildRescued deleted_parent_id {deleted_parent_id} for {child_id} is still a distinct live node"
                );
                if let Some(rp) = rescued_parent_id {
                    assert_ne!(
                        rp, child_id,
                        "Invariant 6 violated: ChildRescued rescued_parent_id equals child {child_id}"
                    );
                    assert!(
                        tree.nodes.contains_key(&rp),
                        "Invariant 6 violated: ChildRescued rescued_parent_id {rp} is not live"
                    );
                }
                if !node.cycle_broken {
                    assert_eq!(
                        node.parent_id, rescued_parent_id,
                        "Invariant 6 violated: rescued node {child_id} parent_id {:?} != rescued_parent_id {:?}",
                        node.parent_id, rescued_parent_id
                    );
                }
            }
            ProjectionAnomaly::CycleBroken {
                node_id,
                broken_parent_id,
                reassigned_parent_id,
            } => {
                assert!(
                    cycle_anomalies
                        .insert(node_id, (broken_parent_id, reassigned_parent_id))
                        .is_none(),
                    "Invariant 6 violated: duplicate CycleBroken anomaly for {node_id}"
                );
                let node = tree.nodes.get(&node_id).unwrap_or_else(|| {
                    panic!("Invariant 6 violated: CycleBroken node {node_id} is not in live nodes")
                });
                assert!(
                    node.cycle_broken,
                    "Invariant 6 violated: CycleBroken emitted for {node_id} with cycle_broken == false"
                );
                assert_eq!(
                    reassigned_parent_id, None,
                    "Invariant 6 violated: CycleBroken reassigned_parent_id must be None for {node_id}"
                );
                assert_eq!(
                    node.parent_id, None,
                    "Invariant 6 violated: cycle_broken node {node_id} must have parent_id == None"
                );
                assert_ne!(
                    broken_parent_id, node_id,
                    "Invariant 6 violated: CycleBroken broken_parent_id cannot equal {node_id}"
                );
                assert!(
                    tree.nodes.contains_key(&broken_parent_id),
                    "Invariant 6 violated: CycleBroken broken_parent_id {broken_parent_id} is not live"
                );
                if node.rescued {
                    let rescued_target = rescued_anomalies.get(&node_id).and_then(|&(_, rp)| rp);
                    assert_eq!(
                        rescued_target,
                        Some(broken_parent_id),
                        "Invariant 6 violated: rescued+cycle_broken node {node_id} broken_parent_id mismatch"
                    );
                } else {
                    assert_eq!(
                        node.raw_parent_id,
                        Some(broken_parent_id),
                        "Invariant 6 violated: CycleBroken broken_parent_id mismatch with raw_parent_id for {node_id}"
                    );
                }
            }
        }
    }

    for (&node_id, node) in &tree.nodes {
        let expected_rescued = match node.raw_parent_id {
            None => false,
            Some(p) => p == node_id || !tree.nodes.contains_key(&p),
        };
        assert_eq!(
            node.rescued, expected_rescued,
            "Invariant 6 violated: node {node_id} rescued flag ({}) disagrees with raw_parent_id {:?}",
            node.rescued, node.raw_parent_id
        );
        assert_eq!(
            rescued_anomalies.contains_key(&node_id),
            node.rescued,
            "Invariant 6 violated: node {node_id} rescued flag disagrees with ChildRescued anomalies"
        );
        assert_eq!(
            cycle_anomalies.contains_key(&node_id),
            node.cycle_broken,
            "Invariant 6 violated: node {node_id} cycle_broken flag disagrees with CycleBroken anomalies"
        );
        if node.cycle_broken {
            assert_eq!(
                node.parent_id, None,
                "Invariant 6 violated: cycle_broken node {node_id} must have parent_id == None"
            );
        } else if !node.rescued {
            assert_eq!(
                node.parent_id, node.raw_parent_id,
                "Invariant 6 violated: normal node {node_id} parent_id {:?} != raw_parent_id {:?}",
                node.parent_id, node.raw_parent_id
            );
        }
    }
}

/// Projects `doc` twice at `at_heads`, verifies deterministic equality, checks that
/// `project_tree(None)` leaves `last_committed_heads` and `pending_ops` untouched,
/// and validates all six structural invariants on the result.
pub fn assert_deterministic_projection(
    doc: &WeftDocument,
    at_heads: Option<&[ChangeHash]>,
) -> ProjectedTree {
    let heads_before = doc.last_committed_heads().to_vec();
    let pending_before = doc.pending_ops();

    let first = doc
        .project_tree(at_heads)
        .expect("first project_tree call must succeed");
    let second = doc
        .project_tree(at_heads)
        .expect("second project_tree call must succeed");

    assert_eq!(
        first, second,
        "repeated project_tree calls on identical state must be deterministic"
    );
    assert_eq!(
        doc.last_committed_heads(),
        heads_before.as_slice(),
        "project_tree(&self) must never alter last_committed_heads"
    );
    assert_eq!(
        doc.pending_ops(),
        pending_before,
        "project_tree(&self) must never close pending transactions"
    );

    assert_valid_projected_tree(&first);
    first
}

/// Returns `doc.heads()` sorted canonically by `ChangeHash`.
pub fn sorted_heads(doc: &mut WeftDocument) -> Vec<ChangeHash> {
    let mut heads = doc.heads();
    heads.sort();
    heads
}

/// Saves `doc` via `AutoCommit::save()`, reloads via `WeftDocument::open_document`,
/// and asserts identical sorted heads, title, and canonical `ProjectedTree`.
pub fn assert_save_reload_roundtrip(doc: &mut WeftDocument, probe_actor: ActorId) -> ProjectedTree {
    let expected_heads = sorted_heads(doc);
    let expected_tree = assert_deterministic_projection(doc, None);
    let expected_title = doc.title().ok();

    let bytes = doc.save();
    let mut reloaded = WeftDocument::open_document(doc.doc_id(), &bytes, probe_actor)
        .expect("open_document roundtrip must succeed");
    let reloaded_heads = sorted_heads(&mut reloaded);
    let reloaded_tree = assert_deterministic_projection(&reloaded, None);

    assert_eq!(
        reloaded_heads, expected_heads,
        "save/open_document roundtrip must preserve sorted heads"
    );
    assert_eq!(
        reloaded_tree, expected_tree,
        "save/open_document roundtrip must preserve exact ProjectedTree"
    );
    assert_eq!(
        reloaded.title().ok(),
        expected_title,
        "save/open_document roundtrip must preserve document title"
    );
    expected_tree
}

/// Asserts that all replicas in `replicas` have converged to identical sorted `heads`,
/// identical `ProjectedTree`, identical `checkpoints`, and clean `save`/`open_document` roundtrips.
pub fn assert_replicas_converged(replicas: &mut [WeftDocument]) -> ProjectedTree {
    assert!(!replicas.is_empty(), "replicas slice must not be empty");

    let canonical_heads = sorted_heads(&mut replicas[0]);
    let canonical_tree = assert_deterministic_projection(&replicas[0], None);
    assert!(
        !canonical_tree.has_uncommitted_ops,
        "converged replica 0 must not have uncommitted ops"
    );
    let canonical_checkpoints = replicas[0]
        .get_checkpoints(None)
        .expect("read checkpoints on replica 0");

    for (idx, replica) in replicas.iter_mut().enumerate() {
        let heads = sorted_heads(replica);
        assert_eq!(
            heads, canonical_heads,
            "replica {idx} heads differ from replica 0"
        );
        let tree = assert_deterministic_projection(replica, None);
        assert_eq!(
            tree, canonical_tree,
            "replica {idx} ProjectedTree differs from replica 0"
        );
        let cps = replica
            .get_checkpoints(None)
            .expect("read checkpoints on replica");
        assert_eq!(
            cps, canonical_checkpoints,
            "replica {idx} checkpoints differ from replica 0"
        );
    }

    assert_save_reload_roundtrip(&mut replicas[0], ActorId::from([0xE0u8; 16]));

    canonical_tree
}

/// Asserts that an independent Forward sync run and Mirror sync run converged to
/// identical sorted `heads`, identical `ProjectedTree`, and identical checkpoints across all replicas.
pub fn assert_forward_mirror_converged(
    forward: &mut [WeftDocument],
    mirror: &mut [WeftDocument],
) -> ProjectedTree {
    let f_tree = assert_replicas_converged(forward);
    let m_tree = assert_replicas_converged(mirror);

    let f_heads = sorted_heads(&mut forward[0]);
    let m_heads = sorted_heads(&mut mirror[0]);
    assert_eq!(
        f_heads, m_heads,
        "Forward and Mirror full-mesh sync diverged on sorted heads"
    );
    assert_eq!(
        f_tree, m_tree,
        "Forward and Mirror full-mesh sync diverged on ProjectedTree"
    );

    let f_cps = forward[0].get_checkpoints(None).expect("forward cps");
    let m_cps = mirror[0].get_checkpoints(None).expect("mirror cps");
    assert_eq!(
        f_cps, m_cps,
        "Forward and Mirror full-mesh sync diverged on CheckpointRecord list"
    );

    f_tree
}
